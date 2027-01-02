//! The first crabs' network (design `2026-12-19-stage3-patch5-crab-design.md`, section 4): crabs
//! on the written behaviour (`crab::seed_rule`) are watched in a tank, and a network is fitted to
//! what they chose. Run on demand by `reef seed-crab`; the program ships the result
//! (`animals/crab/stock.bin`) and what crabs of another tank chose (`samples.bin`), on which the
//! gate below is checked.

use rayon::prelude::*;

use crate::animal::crab::{self, CIN_ADULT, CIN_CORAL, CIN_LIGHT, CIN_MATE, CIN_PREY, CIN_RESERVE, CIN_SINCE_MEAL, SEED_DAY_LIGHT, SEED_LAMP_H, hours_past, seed_rule};
use crate::animal::crab_net::{self, Genome, Learning, N_CIN, N_OPT, Opt, W_MAX, Weights};
use crate::animal::crab_life::moult_due_s;
use crate::animal::Forager;
use crate::config::DT_S;
use crate::rng::Rng;
use crate::world::World;

/// What a crab sensed and what the written behaviour chooses there.
pub type Sample = ([f32; N_CIN], Opt);

/// The chance the fit leaves to the options the rule does not choose, all together (author's
/// call): without it a crab would never try anything else, and so learn nothing.
const TRIES: f32 = 0.05;
/// How much more a sample counts where the choice matters most (`hard`).
const HARD_WEIGHT: f32 = 3.0;
/// The gate the shipped network must pass (design, section 4).
pub const AGREE: f64 = 0.90;
pub const AGREE_HARD: f64 = 0.80;

/// Sets `crabs` crabs on the written behaviour at shelters all over the rock, females and males
/// in turn, every fourth young (half the size a young one grows to), with reserves from none to
/// full. Every second female moults at a drawn time
/// within the watch, so that males meet receptive females; the others are at drawn times of
/// their cycle. Then steps the world `steps` steps and returns what each sensed and
/// the rule's choice there once a minute.
pub fn record(w: &mut World, crabs: usize, steps: u64) -> Vec<Sample> {
    let sp = w.animals.defs.iter().position(|d| d.crab.is_some()).expect("a crab species");
    let def = w.animals.defs[sp].clone();
    let sites = crab::shelters(w);
    let first = w.animals.next_id;
    let mut rng = Rng::new(0xC4AB, 2, w.cfg.seed);
    for i in 0..crabs {
        let (layer, face, x, y) = sites[(2 * i + 1) * sites.len() / (2 * crabs)];
        let mut f = Forager::of(&def, sp as u16, w.animals.next_id);
        w.animals.next_id += 1;
        (f.a.layer, f.a.on_face, f.a.x, f.a.y) = (layer, face, f32::from(x) + 0.5, f32::from(y) + 0.5);
        if i % 4 == 3 {
            f.a.stage = 0;
            f.a.c = 0.5 * def.stages[0].c_share * def.body.c_adult;
            f.shell_mol = f.a.c * def.body.shell_mol_per_c;
            f.crab.as_mut().expect("a crab").size_c = f.a.c;
        }
        f.a.reserve = i as f64 / crabs as f64 * def.body.reserve_max * f.a.c;
        f.a.female = i % 2 == 0;
        let c = f.crab.as_mut().expect("a crab");
        let due = moult_due_s(&def, def.crab.as_ref().expect("a crab species"), c.size_c);
        let within = if i % 4 == 0 { steps as f64 * DT_S } else { due };
        (c.written, c.moult_s) = (true, due - rng.unit() * within.min(due));
        w.animals.foragers.push(f);
    }
    let mut all = Vec::new();
    for _ in 0..steps {
        w.step();
        if w.step.is_multiple_of(6) {
            let mut seen: Vec<Sample> = crab::sense_all(w).into_iter().filter(|(id, _)| *id >= first).map(|(_, x)| (x, seed_rule(&x))).collect();
            all.append(&mut seen);
        }
    }
    all
}

/// A kind of place, by what a crab senses there.
pub type Kind = fn(&[f32; N_CIN]) -> bool;

/// Where the choice matters most: within an hour of the lamp going on or off, prey near, a
/// coral near, a mate near, or a young crab's night.
pub const HARD: [(&str, Kind); 6] = [
    ("lamp going on", |x| hours_past(x, SEED_LAMP_H.0).abs() <= 1.0),
    ("lamp going off", |x| hours_past(x, SEED_LAMP_H.1).abs() <= 1.0),
    ("prey near", |x| x[CIN_PREY] > 0.2),
    ("coral near", |x| x[CIN_CORAL] > 0.5),
    ("mate near", |x| x[CIN_MATE] > 0.0),
    ("young at night", |x| x[CIN_ADULT] < 0.5 && x[CIN_LIGHT] <= SEED_DAY_LIGHT),
];

/// Whether the choice at `x` matters most (`HARD`).
pub fn hard(x: &[f32; N_CIN]) -> bool {
    HARD.iter().any(|(_, is)| is(x))
}

/// `samples`, each followed by the same place met with another reserve and another time since
/// the last meal, one in three with one to five prey animals near, one in five of a grown crab
/// with a mate near, one in four of a young crab, and the rule's choice then: the crabs watched seldom starve, the young tank
/// they live in holds little prey, and a female is receptive for a few hours in two months.
pub fn varied(samples: &[Sample]) -> Vec<Sample> {
    let mut rng = Rng::new(0xC4AB, 1, 0);
    let mut out = Vec::with_capacity(2 * samples.len());
    for &(x, opt) in samples {
        out.push((x, opt));
        let mut y = x;
        (y[CIN_RESERVE], y[CIN_SINCE_MEAL]) = (rng.unit() as f32, rng.unit() as f32);
        if rng.unit() < 1.0 / 3.0 {
            y[CIN_PREY] = (1.0 + (5.0 * rng.unit()).floor() as f32).min(5.0) / 5.0;
        }
        if y[CIN_ADULT] > 0.5 && rng.unit() < 0.2 {
            y[CIN_MATE] = 1.0 - rng.unit() as f32;
        }
        if rng.unit() < 0.25 {
            (y[CIN_ADULT], y[CIN_MATE]) = (0.0, 0.0);
        }
        out.push((y, seed_rule(&y)));
    }
    out
}

/// A network that chooses as `samples` do, by `epochs` steps down the slope of the mean
/// cross-entropy over all of them (Adam, Kingma and Ba 2015), with the learning numbers `learn`.
/// The same samples give the same network on any number of threads. It expects nothing yet.
/// Samples that `hard` takes count `HARD_WEIGHT` times.
pub fn fit(samples: &[Sample], learn: Learning, epochs: usize, hard: Kind) -> Genome {
    let mut g = Genome::random(learn, &mut Rng::new(0xC4AB, 0, 0), 0.1);
    descend(&mut g, samples, epochs, hard, |_| true);
    crab_net::expect_nothing(&mut g.start);
    g
}

/// The network `g` with a new sense, the input `sense`: only what it makes of that is fitted to `samples`, as `fit`
/// does; where the sense reads 0 it chooses as before, to the bit.
pub fn fit_sense(g: &Genome, sense: usize, samples: &[Sample], epochs: usize, hard: Kind) -> Genome {
    let of_sense = |i: usize| i < crab_net::B1 && i % N_CIN == sense;
    let mut g = g.clone();
    (0..g.start.0.len()).filter(|i| of_sense(*i)).for_each(|i| g.start.0[i] = 0.0);
    descend(&mut g, samples, epochs, hard, of_sense);
    g
}

/// The steps of `fit`, for the weights that `free` takes.
fn descend(g: &mut Genome, samples: &[Sample], epochs: usize, hard: Kind, free: impl Fn(usize) -> bool) {
    const RATE: f32 = 0.02;
    const PART: usize = 512;
    let weight = |x: &[f32; N_CIN]| if hard(x) { HARD_WEIGHT } else { 1.0 };
    let total: f32 = samples.iter().map(|(x, _)| weight(x)).sum();
    let n = g.start.0.len();
    let (mut m, mut v) = (vec![0.0f32; n], vec![0.0f32; n]);
    for epoch in 1..=epochs {
        let parts: Vec<Weights> = samples
            .par_chunks(PART)
            .map(|part| {
                let mut slope = Weights::zero();
                for (x, opt) in part {
                    let mut want = [TRIES / (N_OPT - 1) as f32; N_OPT];
                    want[*opt as usize] = 1.0 - TRIES;
                    crab_net::add_fit_slope(&mut slope, &g.start, x, &want, weight(x) / total);
                }
                slope
            })
            .collect();
        let rate = RATE * (1.0 - epoch as f32 / (epochs + 1) as f32);
        let (c1, c2) = (1.0 - 0.9f32.powi(epoch as i32), 1.0 - 0.999f32.powi(epoch as i32));
        for i in (0..n).filter(|i| free(*i)) {
            let s: f32 = parts.iter().map(|p| p.0[i]).sum();
            m[i] = 0.9 * m[i] + 0.1 * s;
            v[i] = 0.999 * v[i] + 0.001 * s * s;
            let w = &mut g.start.0[i];
            *w = (*w - rate * (m[i] / c1) / ((v[i] / c2).sqrt() + 1e-8)).clamp(-W_MAX, W_MAX);
        }
    }
}

/// The share of `samples` where the network's most likely option is the sample's.
pub fn agreement(g: &Genome, samples: &[Sample]) -> f64 {
    let likely = |x: &[f32; N_CIN]| {
        let (_, p, _) = crab_net::forward(&g.start, x, 1.0);
        Opt::ALL[(0..N_OPT).max_by(|&a, &b| p[a].total_cmp(&p[b])).expect("options")]
    };
    samples.iter().filter(|(x, opt)| likely(x) == *opt).count() as f64 / samples.len().max(1) as f64
}

/// The network's starting weights as the program reads them.
pub fn stored(g: &Genome) -> Vec<u8> {
    postcard::to_allocvec(&g.start).expect("weights always serialise")
}

/// Writes the network's starting weights and the gate's samples where the program reads them.
pub fn write(dir: &std::path::Path, g: &Genome, samples: &[Sample]) -> std::io::Result<()> {
    std::fs::write(dir.join("stock.bin"), stored(g))?;
    std::fs::write(dir.join("samples.bin"), postcard::to_allocvec(samples).expect("samples always serialise"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::crab::{CIN_CLOCK_COS, CIN_CLOCK_SIN, starting_genome};

    fn learn_numbers() -> Learning {
        crate::animal::species::built_in_animals()[5].crab.as_ref().unwrap().seed
    }

    #[test]
    fn the_fit_learns_a_simple_rule() {
        let mut rng = Rng::new(5, 0, 0);
        let mut draw = |n: usize| -> Vec<Sample> {
            (0..n)
                .map(|_| {
                    let mut x = [0.0; N_CIN];
                    x[0] = rng.unit() as f32;
                    (x, if x[0] > 0.4 { Opt::Shelter } else { Opt::Graze })
                })
                .collect()
        };
        let (seen, new) = (draw(400), draw(400));
        let g = fit(&seen, learn_numbers(), 500, hard);
        assert!(agreement(&g, &new) > 0.98, "{}", agreement(&g, &new));
        assert_eq!(crab_net::forward(&g.start, &new[0].0, 1.0).2, 0.0, "it expects nothing yet");
        // the other options keep a small chance
        let (_, p, _) = crab_net::forward(&g.start, &new[0].0, 1.0);
        assert!(p.iter().all(|p| *p > 1e-4), "{p:?}");
    }

    #[test]
    fn a_new_sense_is_fitted_and_nothing_else_changes() {
        let mut rng = Rng::new(6, 0, 0);
        let old = Genome::random(learn_numbers(), &mut rng, 0.5);
        let samples: Vec<Sample> = (0..200).map(|i| {
            let mut x = [0.0; N_CIN];
            (x[0], x[20]) = (rng.unit() as f32, (i % 2) as f32);
            let first = if agreement(&old, &[(x, Opt::Graze)]) > 0.5 { Opt::Graze } else { Opt::Shelter };
            (x, if i % 2 == 1 { Opt::Hunt } else { first })
        }).collect();
        let new = fit_sense(&old, 20, &samples, 300, |_| false);
        let with: Vec<Sample> = samples.iter().copied().filter(|s| s.0[20] > 0.0).collect();
        assert!(agreement(&new, &with) > 0.9, "{}", agreement(&new, &with));
        for (x, _) in samples.iter().filter(|s| s.0[20] == 0.0) {
            assert_eq!(crab_net::forward(&new.start, x, 1.0), crab_net::forward(&old.start, x, 1.0));
        }
    }

    #[test]
    fn a_choice_is_hard_at_dusk_near_prey_a_coral_and_a_mate() {
        let at = |h: f64| {
            let mut x = [0.0f32; N_CIN];
            let a = h / 12.0 * std::f64::consts::PI;
            (x[CIN_CLOCK_SIN], x[CIN_CLOCK_COS]) = (a.sin() as f32, a.cos() as f32);
            x[CIN_ADULT] = 1.0;
            x
        };
        assert!(hard(&at(7.5)) && hard(&at(19.5)) && !hard(&at(1.0)) && !hard(&at(13.0)));
        for (i, v) in [(CIN_PREY, 0.4), (CIN_CORAL, 1.0), (CIN_MATE, 0.1)] {
            let mut x = at(1.0);
            x[i] = v;
            assert!(hard(&x));
        }
        let mut young = at(1.0);
        young[CIN_ADULT] = 0.0;
        assert!(hard(&young));
        young[CIN_LIGHT] = 0.4;
        assert!(!hard(&young), "by day it hides as the grown ones do");
    }

    #[test]
    fn every_fourth_crab_watched_is_young() {
        let mut w = crate::testutil::small_world(3);
        record(&mut w, 4, 6);
        assert_eq!([0, 1, 2, 3].map(|k| w.animals.foragers[k].a.stage), [1, 1, 1, 0]);
        let x = { let mut x = [0.0; N_CIN]; x[CIN_ADULT] = 1.0; x };
        let more = varied(&[(x, seed_rule(&x)); 200]);
        let young = more.iter().filter(|(x, _)| x[CIN_ADULT] < 0.5).count();
        assert!((30..70).contains(&young) && more.iter().all(|(x, _)| x[CIN_ADULT] > 0.5 || x[CIN_MATE] == 0.0), "{young}");
    }

    /// By night a young crab with reserve enough stays in, or goes home.
    #[test]
    fn the_shipped_network_hides_the_young() {
        use crate::animal::crab::*;
        let g = starting_genome(&crate::animal::species::built_in_animals()[5], learn_numbers());
        for hour in [22.0f64, 0.0, 3.0] {
            for (hidden, doing, home) in [(1.0, Opt::Shelter, 0.0), (0.0, Opt::Explore, 0.2)] {
                let mut x = [0.0f32; N_CIN];
                let a = hour / 12.0 * std::f64::consts::PI;
                (x[CIN_CLOCK_SIN], x[CIN_CLOCK_COS]) = (a.sin() as f32, a.cos() as f32);
                (x[CIN_ONE], x[CIN_RESERVE], x[CIN_SINCE_MEAL], x[CIN_FOOD_HERE]) = (1.0, 0.7, 0.1, 0.3);
                (x[CIN_HIDDEN], x[CIN_HOME_DISTANCE]) = (hidden, home);
                x[CIN_DOING + doing as usize] = 1.0;
                assert_eq!(seed_rule(&x), Opt::Shelter);
                assert_eq!(agreement(&g, &[(x, Opt::Shelter)]), 1.0, "{hour} h, hidden {hidden}");
            }
        }
    }

    #[test]
    fn watched_crabs_follow_the_rule() {
        let mut w = crate::testutil::small_world(3);
        let all = record(&mut w, 2, 12);
        assert_eq!(all.len(), 4, "two crabs, two minutes");
        assert!(all.iter().all(|(x, opt)| seed_rule(x) == *opt));
        assert_eq!(varied(&all).len(), 8);
        assert_eq!(w.animals.foragers.len(), 2);
        assert_eq!([0, 1].map(|k| w.animals.foragers[k].a.female), [true, false]);
        // the first female moulted within the two minutes; the varied samples meet mates
        assert!(w.animals.foragers[0].crab.as_ref().unwrap().soft_s > 0.0);
        let more = varied(&[all[0]; 200]);
        let met = more.iter().filter(|(x, _)| x[CIN_MATE] > 0.0).count();
        assert!((20..60).contains(&met) && more.iter().all(|(x, opt)| seed_rule(x) == *opt), "{met} of 200");
    }

    /// The gate of the shipped network (design, section 4), on crabs it was not fitted to.
    #[test]
    fn the_shipped_network_agrees_with_the_written_behaviour() {
        let samples: Vec<Sample> = postcard::from_bytes(include_bytes!("../../animals/crab/samples.bin")).unwrap();
        assert!(samples.len() >= 2_000 && samples.iter().all(|(x, opt)| seed_rule(x) == *opt), "{}", samples.len());
        let g = starting_genome(&crate::animal::species::built_in_animals()[5], learn_numbers());
        let of_hard: Vec<Sample> = samples.iter().copied().filter(|(x, _)| hard(x)).collect();
        assert!(of_hard.len() >= 200, "{}", of_hard.len());
        let (all, hard) = (agreement(&g, &samples), agreement(&g, &of_hard));
        assert!(all >= AGREE && hard >= AGREE_HARD, "{all:.3} of all, {hard:.3} of the hard ones");
    }

    /// By night a grown male goes to a receptive female he smells.
    #[test]
    fn the_shipped_network_seeks_a_mate() {
        use crate::animal::crab::*;
        let g = starting_genome(&crate::animal::species::built_in_animals()[5], learn_numbers());
        for hour in [22.0f64, 0.0, 3.0] {
            for (hidden, doing, home) in [(1.0, Opt::Shelter, 0.0), (0.0, Opt::Graze, 0.2), (0.0, Opt::Explore, 0.4)] {
                let mut x = [0.0f32; N_CIN];
                let a = hour / 12.0 * std::f64::consts::PI;
                (x[CIN_CLOCK_SIN], x[CIN_CLOCK_COS]) = (a.sin() as f32, a.cos() as f32);
                (x[CIN_ONE], x[CIN_ADULT], x[CIN_MATE], x[CIN_RESERVE], x[CIN_SINCE_MEAL]) = (1.0, 1.0, 0.5, 0.6, 0.1);
                (x[CIN_HIDDEN], x[CIN_HOME_DISTANCE], x[CIN_FOOD_HERE]) = (hidden, home, 0.05);
                x[CIN_DOING + doing as usize] = 1.0;
                assert_eq!(seed_rule(&x), Opt::Mate);
                assert_eq!(agreement(&g, &[(x, Opt::Mate)]), 1.0, "{hour} h, doing {doing:?}");
            }
        }
    }
}
