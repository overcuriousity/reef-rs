//! The forager hatchery (framework design, section 8; patch 2c): a forager species' starter
//! brains selected offline in side worlds. Each candidate net runs a few snails of both sexes
//! in a copy of the small side world, stepped in full (films grow and are grazed, larvae
//! drift and settle) with its dissolved water held and its particles and drifting cells eaten
//! down; its score is the carbon alive at the end in the snails and their young.

use rayon::prelude::*;
use reef_core::World;
use reef_core::animal::forager::{ForagerBrain, ForagerNet};
use reef_core::animal::species::AnimalPlan;
use reef_core::animal::Forager;
use reef_core::config::STEPS_PER_DAY;
use reef_core::coral::body::COR_EVERY;
use reef_core::rng::Rng;
use reef_core::world::HeldWater;

const SALT_MUTANT: u64 = 0xA42D_0001;

/// What a forager hatchery run is made of.
#[derive(Clone, Debug)]
pub struct ForagerSettings {
    pub species: String,
    pub generations: u32,
    /// Nets per generation.
    pub population: usize,
    /// Nets that go on unchanged to the next generation.
    pub keep: usize,
    /// Nets of the last generation that become the stock.
    pub stock: usize,
    /// Tank days every candidate lives (design: a fixed span of 20 to 30 days).
    pub days: f64,
    /// Steps a candidate lives instead of `days`, for tests.
    pub steps: Option<u64>,
    /// Snails per candidate, female and male in turn.
    pub snails: usize,
    pub seed: u64,
}

impl ForagerSettings {
    /// Settings with the hatchery's defaults: a quarter of the population kept (at least one),
    /// a stock of 8 (at most the population), four snails per candidate.
    pub fn new(species: String, generations: u32, population: usize, days: f64, seed: u64) -> ForagerSettings {
        ForagerSettings {
            species,
            generations,
            population,
            keep: (population / 4).max(1),
            stock: population.min(8),
            days,
            steps: None,
            snails: 4,
            seed,
        }
    }

    /// The steps every candidate lives.
    pub fn life_steps(&self) -> u64 {
        self.steps.unwrap_or((self.days * STEPS_PER_DAY as f64).round() as u64)
    }
}

/// The forager hatchery's side world (owner, 2026-12-10: it holds everything that gives the
/// trochus useful information through its life): the coral hatchery's small tank of `seed`
/// with its water set to `water`, its rock bringing copepods at the program's density, which
/// graze the films the trochus grazes, and one colony of every coral species on the lit place
/// the coral hatchery would give it, each running its stock's first net and not evolving: a
/// snail meets them as obstacles, shade and a touch. No snail is in it before the candidates.
pub fn forager_side_world(seed: u64, water: &HeldWater) -> World {
    use reef_core::equipment::{BrainChoice, Command};
    let mut w = super::side_world::side_world_with_copepods(seed, water);
    for k in 0..w.corals.species.len() {
        let Ok(site) = super::side_world::site_for(&w, k, None) else { continue };
        let sp = &w.corals.species[k];
        let brain = if sp.stock.is_empty() { BrainChoice::Naive } else { BrainChoice::Stock(0) };
        let add = Command::AddCoral {
            species: sp.name.clone(),
            form: sp.forms[0].name.clone(),
            brain,
            layer: reef_core::config::Layer::Rock,
            x: site.at.0,
            y: site.at.1,
        };
        let _ = w.apply(add);
    }
    w
}

/// A mutant of `net`: `sigma × gauss` on every inherited number, drawn from (`seed`,
/// `generation`, `i`).
fn mutant(net: &ForagerNet, seed: u64, generation: u64, i: usize, sigma: f32) -> ForagerNet {
    net.mutated(&mut Rng::new(seed ^ SALT_MUTANT, generation, i as u64), sigma)
}

/// The first generation of `n`: the stock's nets, then the naive net, then mutants of the
/// stock's nets in turn (of the naive net when there is no stock).
pub fn first_forager_generation(stock: &[ForagerNet], n: usize, seed: u64, sigma: f32) -> Vec<ForagerNet> {
    let naive = ForagerNet::naive();
    let parents: Vec<&ForagerNet> = if stock.is_empty() { vec![&naive] } else { stock.iter().collect() };
    (0..n)
        .map(|i| match i {
            i if i < stock.len() => stock[i].clone(),
            i if i == stock.len() => naive.clone(),
            _ => mutant(parents[(i - stock.len() - 1) % parents.len()], seed, 0, i, sigma),
        })
        .collect()
}

/// The carbon alive of species `species` in `w`, mol C: its foragers and its cohorts' eggs and
/// larvae.
pub fn forager_score(w: &World, species: u16) -> f64 {
    let snails: f64 = w.animals.foragers.iter().filter(|f| f.a.species == species).map(|f| f.a.carbon()).sum();
    let young: f64 = w.animals.water.cohorts.iter().filter(|c| c.species == species).map(|c| c.carbon()).sum();
    snails + young
}

/// Puts `snails` adults of `species` run by `net` on the side world's rock, spread over its
/// rock sites, female and male in turn, their reserve half full.
fn place_snails(w: &mut World, species: usize, net: &ForagerNet, snails: usize) -> Result<(), String> {
    let sites = w.rock_sites();
    if sites.is_empty() {
        return Err("the side world has no rock to put snails on".into());
    }
    let def = w.animals.defs[species].clone();
    for k in 0..snails {
        let (fx, fy) = sites[k * sites.len() / snails.max(1)];
        let id = w.animals.next_id;
        w.animals.next_id += 1;
        let mut f = Forager::of(&def, species as u16, id, ForagerBrain::new(net.clone(), None));
        (f.a.x, f.a.y) = (fx as f32 + 0.5, fy as f32 + 0.5);
        f.a.reserve = 0.5 * def.body.reserve_max * def.body.c_adult;
        f.female = k % 2 == 0 || def.forager.as_ref().and_then(|d| d.spawn.as_ref()).is_none();
        w.animals.foragers.push(f);
    }
    Ok(())
}

/// The score of `net`: its snails' life in a copy of `base` for the settings' steps, the
/// dissolved water held to `water` on every body step.
fn live(base: &World, water: &HeldWater, species: usize, net: &ForagerNet, s: &ForagerSettings) -> Result<f64, String> {
    let mut w = base.clone();
    place_snails(&mut w, species, net, s.snails)?;
    for _ in 0..s.life_steps() {
        w.step();
        if w.step % COR_EVERY == 0 {
            w.hold_dissolved(water);
        }
    }
    Ok(forager_score(&w, species as u16))
}

/// Runs the forager hatchery in copies of `base` with its dissolved water held to `water`;
/// calls `report(generation, best, median)` after every generation. Returns the best
/// `s.stock` nets of the last generation, best first. Candidates are run side by side; the
/// result does not depend on the threads.
pub fn run_forager_hatch(
    base: &World,
    water: &HeldWater,
    s: &ForagerSettings,
    report: &mut dyn FnMut(u32, f64, f64),
) -> Result<Vec<ForagerNet>, String> {
    let Some(species) = base.animals.defs.iter().position(|d| d.name == s.species) else {
        return Err(format!("there is no animal species {:?}", s.species));
    };
    let def = &base.animals.defs[species];
    if def.plan != AnimalPlan::Forager {
        return Err(format!("{} is not a forager: only foragers are hatched here", s.species));
    }
    if s.population == 0 || s.generations == 0 || s.snails == 0 {
        return Err("population, generations and snails must each be at least 1".into());
    }
    let sigma = base.params.animal.mutation_sigma as f32;
    let stock = def.forager.as_ref().map_or(Vec::new(), |f| f.stock.clone());
    let mut nets = first_forager_generation(&stock, s.population, s.seed, sigma);
    for g in 0..s.generations {
        let fitness: Vec<f64> =
            nets.par_iter().map(|n| live(base, water, species, n, s)).collect::<Result<Vec<_>, String>>()?;
        let order = super::select::ranking(&fitness);
        let best = fitness[order[0]];
        let median = fitness[order[order.len() / 2]];
        report(g, best, median);
        if g + 1 == s.generations {
            return Ok(order.iter().take(s.stock.max(1)).map(|&i| nets[i].clone()).collect());
        }
        let keep = s.keep.clamp(1, nets.len());
        let kept: Vec<ForagerNet> = order[..keep].iter().map(|&i| nets[i].clone()).collect();
        nets = (0..s.population)
            .map(|i| if i < keep { kept[i].clone() } else { mutant(&kept[(i - keep) % keep], s.seed, u64::from(g) + 1, i, sigma) })
            .collect();
    }
    unreachable!("the last generation returns")
}

#[cfg(test)]
mod tests {
    use super::*;
    use reef_core::animal::forager::{ForagerBrain, ForagerNet};
    use reef_core::config::WorldConfig;
    use reef_core::params::Params;

    fn small_world() -> World {
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 3 };
        World::create(cfg, Params::default_params(), 0).unwrap()
    }

    fn net(v: f32) -> ForagerNet {
        let mut n = ForagerNet::naive();
        n.w[0] = v;
        n
    }

    #[test]
    fn the_first_generation_holds_the_stock_and_the_naive_net() {
        let stock = [net(1.0), net(2.0)];
        let g = first_forager_generation(&stock, 5, 1, 0.05);
        assert_eq!(g.len(), 5);
        assert_eq!((&g[0], &g[1], &g[2]), (&stock[0], &stock[1], &ForagerNet::naive()));
        for m in &g[3..] {
            assert!(m.is_valid() && !stock.contains(m) && *m != ForagerNet::naive());
        }
        assert_eq!(first_forager_generation(&stock, 5, 1, 0.05), g, "the same seed, the same generation");
        assert_eq!(first_forager_generation(&[], 3, 1, 0.05)[0], ForagerNet::naive(), "no stock: the naive net first");
    }

    #[test]
    fn the_score_counts_snails_and_larvae() {
        let mut w = small_world();
        w.animals.foragers.clear();
        assert_eq!(forager_score(&w, 1), 0.0);
        let def = &w.animals.defs[1];
        let f = reef_core::animal::Forager::of(def, 1, 9, ForagerBrain::new(ForagerNet::naive(), None));
        let c = f.a.carbon();
        w.animals.foragers.push(f);
        let mut cohort = reef_core::animal::Cohort {
            species: 1,
            mother: 9,
            net: ForagerNet::naive(),
            signature: [0.0; 4],
            eggs: 10.0,
            larvae: 90.0,
            c_each: 1e-9,
            age_s: 0.0,
            settled: 0.0,
        };
        w.animals.water.cohorts.push(cohort.clone());
        cohort.species = 0;
        w.animals.water.cohorts.push(cohort);
        assert!((forager_score(&w, 1) - (c + 100.0 * 1e-9)).abs() < 1e-15);
    }

    #[test]
    fn a_tiny_forager_hatch_runs() {
        let water = small_world().held_water();
        let base = forager_side_world(5, &water);
        let mut s = ForagerSettings::new("trochus".into(), 1, 2, 25.0, 4);
        (s.steps, s.snails, s.stock) = (Some(12), 2, 1);
        let mut reports = Vec::new();
        let nets = run_forager_hatch(&base, &water, &s, &mut |g, best, median| reports.push((g, best, median))).unwrap();
        assert_eq!(nets.len(), 1);
        assert!(nets[0].is_valid());
        assert_eq!(reports.len(), 1);
        assert!(reports[0].1 > 0.0 && reports[0].1 >= reports[0].2, "{reports:?}");
        let again = run_forager_hatch(&base, &water, &s, &mut |_, _, _| {}).unwrap();
        assert_eq!(again, nets, "the same seed, the same stock");
        let bad = ForagerSettings::new("tisbe".into(), 1, 2, 25.0, 4);
        assert!(run_forager_hatch(&base, &water, &bad, &mut |_, _, _| {}).unwrap_err().contains("forager"));
    }

    /// The side world holds what a trochus meets in a tank (owner, 2026-12-10: everything that
    /// gives it useful information through its life): copepods at the tank's density, grazing
    /// the same films, and a colony of every coral species, running its stock and not evolving.
    #[test]
    fn the_side_world_holds_copepods_and_a_colony_of_every_coral_species() {
        let base = forager_side_world(5, &small_world().held_water());
        assert!(base.animals.list.len() as f64 + base.animals.pools.iter().map(|p| p.heads()).sum::<f64>() > 0.0, "copepods, out or hidden in pools");
        assert!(base.animals.foragers.is_empty(), "no snail before the candidates");
        for (k, sp) in base.corals.species.iter().enumerate() {
            assert!(
                base.corals.colonies.iter().any(|c| c.species as usize == k && !c.cells.is_empty()),
                "a living colony of {}",
                sp.name
            );
        }
    }
}
