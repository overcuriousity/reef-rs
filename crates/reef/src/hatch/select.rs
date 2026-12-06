//! Selection with mutation: which networks go on to the next generation, and how the rest
//! of it is made from them.

use reef_core::Params;
use reef_core::coral::brain::naive_net;
use reef_core::dynamics::perturb_net;
use reef_core::net::Net;

/// A copy of `parent` with about a fifth of its numbers changed a little, by the seed, the
/// generation and the place the mutant takes in it.
fn mutant(parent: &Net, seed: u64, generation: u64, index: usize, p: &Params) -> Net {
    let mut net = parent.clone();
    perturb_net(&mut net, seed, generation, index as u64, p);
    net
}

/// The first generation: the naive network, the seeded network `seeded` (spec section 7),
/// then mutants of the two in turn, the seeded one's first.
pub fn first_generation(n: usize, seed: u64, p: &Params, seeded: &Net) -> Vec<Net> {
    let naive = naive_net();
    (0..n)
        .map(|i| match i {
            0 => naive.clone(),
            1 => seeded.clone(),
            _ => mutant(if i % 2 == 0 { seeded } else { &naive }, seed, 0, i, p),
        })
        .collect()
}

/// Indices of `fitness` from best to worst; equal fitness keeps the lower index first.
/// A fitness that is not finite counts as 0.
pub fn ranking(fitness: &[f64]) -> Vec<usize> {
    let value = |i: usize| if fitness[i].is_finite() { fitness[i] } else { 0.0 };
    let mut order: Vec<usize> = (0..fitness.len()).collect();
    order.sort_by(|a, b| value(*b).total_cmp(&value(*a)).then(a.cmp(b)));
    order
}

/// The next generation: the best `keep` networks unchanged, in rank order, then mutants
/// of them, taken in turn, until there are as many as before. At least one network is kept.
pub fn next_generation(nets: &[Net], fitness: &[f64], keep: usize, seed: u64, generation: u64, p: &Params) -> Vec<Net> {
    let order = ranking(&fitness[..nets.len().min(fitness.len())]);
    let keep = keep.clamp(1, order.len().max(1)).min(order.len());
    let kept: Vec<Net> = order[..keep].iter().map(|i| nets[*i].clone()).collect();
    from_kept(&kept, order.len(), seed, generation, p)
}

/// A generation of `n` from the networks `kept` of the generation before it (`generation`),
/// best first: those unchanged, then mutants of them, taken in turn. It is all a generation
/// passes on, so a run can be taken up again from them.
pub fn from_kept(kept: &[Net], n: usize, seed: u64, generation: u64, p: &Params) -> Vec<Net> {
    let keep = kept.len();
    (0..n)
        .map(|i| if i < keep { kept[i].clone() } else { mutant(&kept[(i - keep) % keep], seed, generation, i, p) })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use reef_core::coral::brain::seeded_net;

    /// The first generation with a pulsing species' seed.
    fn first_generation(n: usize, seed: u64, p: &Params) -> Vec<Net> {
        super::first_generation(n, seed, p, &seeded_net(true))
    }

    fn weights(n: &Net) -> Vec<f32> {
        n.w1.iter().flatten().chain(&n.b1).chain(n.w2.iter().flatten()).chain(&n.b2).copied().collect()
    }

    fn shared(a: &Net, b: &Net) -> f64 {
        let (a, b) = (weights(a), weights(b));
        a.iter().zip(&b).filter(|(x, y)| x == y).count() as f64 / a.len() as f64
    }

    fn params() -> Params {
        Params::default_params()
    }

    #[test]
    fn the_best_survive_in_order() {
        assert_eq!(ranking(&[1.0, 5.0, f64::NAN, 5.0]), [1, 3, 0, 2]);
        assert_eq!(ranking(&[f64::INFINITY, -1.0, 0.5]), [2, 0, 1], "a fitness that is no number counts as 0");
        assert!(ranking(&[]).is_empty());
        let nets = first_generation(4, 9, &params());
        let next = next_generation(&nets, &[1.0, 5.0, f64::NAN, 5.0], 2, 9, 1, &params());
        assert_eq!(next.len(), 4);
        assert_eq!((&next[0], &next[1]), (&nets[1], &nets[3]));
    }

    #[test]
    fn the_rest_are_mutants_of_the_survivors() {
        let nets = first_generation(8, 3, &params());
        let fitness = [0.0, 7.0, 1.0, 9.0, 2.0, 3.0, 4.0, 5.0];
        let next = next_generation(&nets, &fitness, 2, 3, 1, &params());
        assert_eq!(next.len(), 8);
        let survivors = [&nets[3], &nets[1]];
        assert_eq!([&next[0], &next[1]], survivors);
        for (i, mutant) in next.iter().enumerate().skip(2) {
            // taken in turn: the first mutant of the best, the second of the second, ...
            let parent = survivors[i % 2];
            assert!(shared(mutant, parent) >= 0.5 && shared(mutant, parent) < 1.0, "mutant {i}");
            for (j, other) in next.iter().enumerate() {
                assert!(i == j || mutant != other, "networks {i} and {j} are equal");
            }
        }
        // a keep larger than the generation keeps all, and none keeps one
        assert_eq!(next_generation(&nets, &fitness, 20, 3, 1, &params()).len(), 8);
        assert_eq!(next_generation(&nets, &fitness, 0, 3, 1, &params())[0], nets[3]);
        assert!(next_generation(&[], &[], 2, 3, 1, &params()).is_empty());
    }

    #[test]
    fn selection_repeats_for_a_seed() {
        let p = params();
        let nets = first_generation(6, 4, &p);
        assert_eq!(first_generation(6, 4, &p), nets);
        assert_ne!(first_generation(6, 5, &p), nets);
        let fitness = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let next = next_generation(&nets, &fitness, 2, 4, 1, &p);
        assert_eq!(next_generation(&nets, &fitness, 2, 4, 1, &p), next);
        assert_ne!(next_generation(&nets, &fitness, 2, 5, 1, &p), next, "another seed");
        assert_ne!(next_generation(&nets, &fitness, 2, 4, 2, &p), next, "another generation");
    }

    #[test]
    fn the_first_generation_starts_from_the_naive_and_the_seeded_network() {
        let nets = first_generation(6, 1, &params());
        assert_eq!(nets.len(), 6);
        assert_eq!((&nets[0], &nets[1]), (&naive_net(), &seeded_net(true)));
        for (i, n) in nets.iter().enumerate().skip(2) {
            // mutants of the two in turn, the seeded one's first
            let parent = if i % 2 == 0 { seeded_net(true) } else { naive_net() };
            assert!(shared(n, &parent) >= 0.5 && *n != parent, "network {i}");
            assert!(nets[..i].iter().all(|other| other != n), "network {i} is a copy");
        }
        assert_eq!(first_generation(1, 1, &params()), [naive_net()]);
        assert!(first_generation(0, 1, &params()).is_empty());
    }
}
