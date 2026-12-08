//! The animal hatchery (design section 8): starter networks for a swarm species, found offline
//! by selection with mutation in one side world per generation. The side world is the smallest
//! tank stepping fully, its dissolved water held to a reference, its particles following the
//! tank's day, with a Pocillopora frag on its built-in stock as the predator (it does not
//! evolve). Every animal is an individual (owner, 2026-12-07): a founder is one animal, and its
//! lineage is every animal descended from it.

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

use reef_core::animal::Animal;
use reef_core::animal::brain::{S_IN, SwarmNet, read_swarm_stock, write_swarm_stock};
use reef_core::animal::seed::{fit_seed, mismatch, scripted_tisbe, widen};
use reef_core::config::STEPS_PER_DAY;
use reef_core::fields::Field;
use reef_core::rng::Rng;
use reef_core::world::HeldWater;
use reef_core::{Params, World, WorldConfig};

use super::side_world::DayCourse;

/// A stock still has the seeded behaviour when its best network differs from the scripted rule
/// by at most this mean squared difference per output (author's call: an rms of about 0.14 on
/// outputs from 0 to 1).
pub const KEPT_BELOW: f64 = 0.02;

const SALT_FOUNDERS: u64 = 0xA41E_0001;
const SALT_MUTANT: u64 = 0xA41E_0002;
const SALT_SAMPLES: u64 = 0xA41E_0003;

/// What an animal hatchery run is made of.
#[derive(Clone, Debug)]
pub struct AnimalSettings {
    pub species: String,
    pub generations: u32,
    /// Founders per generation, each one animal with its own network.
    pub founders: usize,
    /// Founders whose networks go on unchanged to the next generation; also the stock's size.
    pub keep: usize,
    /// Tank days a generation lives.
    pub days: u32,
    /// Steps a generation lives instead of `days` whole days, for tests.
    pub steps: Option<u64>,
    pub seed: u64,
    /// Rounds of the seed's fit (`fit_seed`).
    pub fit_iters: u32,
    pub water: HeldWater,
    /// The particles' course over the tank's day; without one the side world's particles are
    /// its own.
    pub course: Option<DayCourse>,
}

impl AnimalSettings {
    /// Settings with the hatchery's defaults (author's call): 24 founders, the best 6 kept,
    /// 14 tank days a generation, 2000 rounds of the seed's fit.
    pub fn new(species: String, generations: u32, seed: u64, water: HeldWater) -> AnimalSettings {
        AnimalSettings {
            species,
            generations,
            founders: 24,
            keep: 6,
            days: 14,
            steps: None,
            seed,
            fit_iters: 2000,
            water,
            course: None,
        }
    }

    /// The steps a generation lives.
    pub fn generation_steps(&self) -> u64 {
        self.steps.unwrap_or(u64::from(self.days) * STEPS_PER_DAY)
    }
}

/// Which founder each animal descends from, by id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lineages {
    pub of: HashMap<u64, usize>,
}

impl Lineages {
    /// Takes in the animals born since the last look: a young animal comes straight after its
    /// parent and its siblings in the tank's list, so it is of the lineage of the nearest animal
    /// before it that is known. An unknown animal with none known before it is of no lineage.
    pub fn update(&mut self, list: &[Animal]) {
        let mut carry = None;
        for a in list {
            match self.of.get(&a.id) {
                Some(&l) => carry = Some(l),
                None => {
                    if let Some(l) = carry {
                        self.of.insert(a.id, l);
                    }
                }
            }
        }
    }

    /// The carbon alive in each of `n` lineages, mol C (structure and reserve).
    pub fn scores(&self, list: &[Animal], n: usize) -> Vec<f64> {
        let mut s = vec![0.0; n];
        for a in list {
            if let Some(&l) = self.of.get(&a.id)
                && l < n
            {
                s[l] += a.carbon();
            }
        }
        s
    }
}

/// The animal side world of these settings: the smallest tank of the seed, without the
/// copepods its rock would bring, in the held water, without plumes, with a Pocillopora frag on
/// the first network of its built-in stock (the naive network without one) where one first
/// stands.
pub fn animal_side_world(s: &AnimalSettings) -> Result<World, String> {
    let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: s.seed };
    let mut params = Params::default_params();
    params.animal.copepods_per_m2_rock = 0.0;
    let mut world = World::create(cfg, params, 0).map_err(|e| e.to_string())?;
    world.plumes = false;
    world.hold_water(&s.water);
    let poc = world
        .corals
        .species
        .iter()
        .position(|d| d.name == "pocillopora_damicornis")
        .ok_or("the side world has no Pocillopora")?;
    let net = world.corals.species[poc].stock.first().cloned().unwrap_or_else(reef_core::coral::brain::naive_net);
    super::side_world::place(&mut world, poc, &net)?;
    Ok(world)
}

/// The fitted seed of the species (`fit_seed` on the scripted rule), over the senses of the
/// copepods a new small tank of the seed holds, widened (`widen`).
pub fn fitted_seed(seed: u64, iters: u32) -> Result<SwarmNet, String> {
    let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed };
    let world = World::create(cfg, Params::default_params(), 0).map_err(|e| e.to_string())?;
    let samples = seed_samples(&world, seed);
    Ok(fit_seed(scripted_tisbe, &samples, seed, iters))
}

fn seed_samples(world: &World, seed: u64) -> Vec<[f32; S_IN]> {
    widen(&world.animal_senses(), seed ^ SALT_SAMPLES)
}

/// One generation lived: founders `nets` put into a copy of `base`, `steps` stepped fully,
/// the dissolved water held on every step and the particles set to the day's course, if any.
/// Returns each founder's score (the carbon alive in its lineage at the end, mol C) and the
/// world as it ended.
pub fn live(
    base: &World,
    species: usize,
    nets: &[SwarmNet],
    steps: u64,
    s: &AnimalSettings,
    generation: u32,
) -> (Vec<f64>, World) {
    let mut world = base.clone();
    let ids = world.add_animals(species, nets, s.seed ^ SALT_FOUNDERS ^ u64::from(generation));
    let mut lineages = Lineages { of: ids.iter().enumerate().map(|(k, id)| (*id, k)).collect() };
    for _ in 0..steps {
        match &s.course {
            Some(course) => {
                let water = course.water_at(&s.water, world.clock.second_of_day(world.step));
                world.hold_dissolved(&water);
                world.hold_fields(&water, &[Field::PomC, Field::PomN, Field::PomP]);
            }
            None => world.hold_dissolved(&s.water),
        }
        world.step();
        lineages.update(&world.animals.list);
    }
    (lineages.scores(&world.animals.list, nets.len()), world)
}

/// What one generation came to.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimalGeneration {
    pub generation: u32,
    /// The best and the median founder's score, mol C.
    pub best: f64,
    pub median: f64,
    /// Lineages with an animal alive at the end, and the animals alive.
    pub lineages_alive: usize,
    pub animals: usize,
    /// The best network's mean squared difference from the scripted rule.
    pub best_mismatch: f64,
    /// The best networks, best first, as many as are kept.
    pub stock: Vec<SwarmNet>,
}

/// Runs the hatchery; calls `report` after every generation. Returns the stock (the best
/// `keep` networks of the last generation, best first) and the fitted seed's mismatch.
pub fn run(s: &AnimalSettings, report: &mut dyn FnMut(&AnimalGeneration)) -> Result<(Vec<SwarmNet>, f64), String> {
    if s.generations == 0 || s.founders == 0 || s.generation_steps() == 0 {
        return Err("generations, founders and the days (or steps) must each be at least 1".into());
    }
    let base = animal_side_world(s)?;
    let species = base
        .animals
        .defs
        .iter()
        .position(|d| d.name == s.species)
        .ok_or_else(|| format!("there is no animal species {:?}", s.species))?;
    if s.species != "tisbe" {
        return Err(format!("no scripted rule for {:?} yet: only tisbe has one", s.species));
    }
    let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: s.seed };
    let samples_world = World::create(cfg, Params::default_params(), 0).map_err(|e| e.to_string())?;
    let samples = seed_samples(&samples_world, s.seed);
    let seed_net = fit_seed(scripted_tisbe, &samples, s.seed, s.fit_iters);
    let seed_mismatch = mismatch(&seed_net, scripted_tisbe, &samples);
    let sigma = base.params.animal.mutation_sigma as f32;
    let keep = s.keep.clamp(1, s.founders);
    // the first generation: the seed, the flat network, then mutants of the seed
    let mut nets: Vec<SwarmNet> = (0..s.founders)
        .map(|i| match i {
            0 => seed_net.clone(),
            1 => SwarmNet::flat([0.5; reef_core::animal::brain::S_OUT]),
            _ => seed_net.mutated(&mut Rng::new(s.seed ^ SALT_MUTANT, 0, i as u64), sigma),
        })
        .collect();
    for generation in 1..=s.generations {
        let (scores, end) = live(&base, species, &nets, s.generation_steps(), s, generation);
        let order = super::select::ranking(&scores);
        let ranked: Vec<f64> = order.iter().map(|i| if scores[*i].is_finite() { scores[*i] } else { 0.0 }).collect();
        let n = ranked.len();
        let stock: Vec<SwarmNet> = order.iter().take(keep).map(|i| nets[*i].clone()).collect();
        report(&AnimalGeneration {
            generation,
            best: ranked[0],
            median: 0.5 * (ranked[(n - 1) / 2] + ranked[n / 2]),
            lineages_alive: ranked.iter().filter(|v| **v > 0.0).count(),
            animals: end.animals.list.len(),
            best_mismatch: mismatch(&stock[0], scripted_tisbe, &samples),
            stock: stock.clone(),
        });
        if generation == s.generations {
            return Ok((stock, seed_mismatch));
        }
        nets = (0..s.founders)
            .map(|i| {
                if i < keep {
                    stock[i].clone()
                } else {
                    let rng = &mut Rng::new(s.seed ^ SALT_MUTANT, u64::from(generation), i as u64);
                    stock[(i - keep) % keep].mutated(rng, sigma)
                }
            })
            .collect();
    }
    unreachable!("the last generation returns")
}

/// Runs the hatchery and writes `out/stock.bin` and `out/hatch-log.jsonl`: a first line with
/// the settings and the program's version, one line per generation (best and median score,
/// lineages and animals alive, the best network's mismatch to the scripted rule), and a last
/// line with the seed's mismatch and the verdict, "kept the seeded behaviour" or "left it"
/// (`KEPT_BELOW`; master spec 7). The stock is read back before it counts as written.
pub fn hatch(
    s: &AnimalSettings,
    water_from: &str,
    out: &Path,
    report: &mut dyn FnMut(&AnimalGeneration),
) -> Result<Vec<SwarmNet>, String> {
    let at = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    std::fs::create_dir_all(out).map_err(|e| at(out, e))?;
    let log_path = out.join("hatch-log.jsonl");
    let mut log = std::fs::File::create(&log_path).map_err(|e| at(&log_path, e))?;
    let settings = serde_json::json!({
        "species": s.species,
        "generations": s.generations,
        "founders": s.founders,
        "keep": s.keep,
        "days": s.days,
        "steps": s.generation_steps(),
        "seed": s.seed,
        "fit_iters": s.fit_iters,
        "water": water_from,
        "conc": s.water.conc.to_vec(),
        "drift_c": s.water.drift_c,
        "temp_c": s.water.temp_c,
        "pom_c_course": s.course.as_ref().map(|c| c.pom.iter().map(|p| p[0]).collect::<Vec<_>>()),
        "version": env!("CARGO_PKG_VERSION"),
    });
    writeln!(log, "{settings}").map_err(|e| at(&log_path, e))?;
    let mut failed = None;
    let mut last_mismatch = f64::NAN;
    let (nets, seed_mismatch) = run(s, &mut |g| {
        last_mismatch = g.best_mismatch;
        let line = serde_json::json!({
            "generation": g.generation, "best": g.best, "median": g.median,
            "lineages_alive": g.lineages_alive, "animals": g.animals, "best_mismatch": g.best_mismatch,
        });
        if let Err(e) = writeln!(log, "{line}").and_then(|_| log.flush()) {
            failed.get_or_insert(e);
        }
        report(g);
    })?;
    if let Some(e) = failed {
        return Err(at(&log_path, e));
    }
    let kept = last_mismatch <= KEPT_BELOW;
    let line = serde_json::json!({
        "seed_mismatch": seed_mismatch, "stock_mismatch": last_mismatch, "kept_below": KEPT_BELOW,
        "verdict": if kept { "kept the seeded behaviour" } else { "left it" },
    });
    writeln!(log, "{line}").and_then(|_| log.flush()).map_err(|e| at(&log_path, e))?;
    let bytes = write_swarm_stock(&nets);
    if read_swarm_stock(&s.species, &bytes)? != nets {
        return Err(format!("{}: the stock does not read back as it was written", s.species));
    }
    let stock_path = out.join("stock.bin");
    std::fs::write(&stock_path, &bytes).map_err(|e| at(&stock_path, e))?;
    let back = std::fs::read(&stock_path).map_err(|e| at(&stock_path, e))?;
    if read_swarm_stock(&s.species, &back)? != nets {
        return Err(format!("{}: the file does not read back as the stock written", stock_path.display()));
    }
    Ok(nets)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> AnimalSettings {
        let fresh = crate::test_world::small(3, 0);
        let mut s = AnimalSettings::new("tisbe".into(), 1, 3, fresh.held_water());
        s.founders = 2;
        s.keep = 1;
        s.steps = Some(60);
        s.fit_iters = 5;
        s
    }

    #[test]
    fn lineage_score_counts_descendants() {
        let w = crate::test_world::small(3, 0);
        let one = w.animals.list[0].clone();
        let a = Animal { id: 10, ..one.clone() };
        let b = Animal { id: 20, ..one.clone() };
        let mut lineages = Lineages { of: [(10, 0), (20, 1)].into_iter().collect() };
        // founder 0 bred two young, which come straight after it
        let list = vec![a.clone(), Animal { id: 21, ..one.clone() }, Animal { id: 22, ..one.clone() }, b.clone()];
        lineages.update(&list);
        assert_eq!((lineages.of[&21], lineages.of[&22]), (0, 0));
        let scores = lineages.scores(&list, 2);
        assert_eq!(scores, vec![3.0 * one.carbon(), one.carbon()]);
        // the founder died; its young still count for it
        let list = vec![list[1].clone(), list[2].clone(), b];
        assert_eq!(lineages.scores(&list, 2)[0], 2.0 * one.carbon());
    }

    #[test]
    fn the_side_world_holds_chemistry_but_not_food() {
        let s = settings();
        let base = animal_side_world(&s).unwrap();
        assert!(base.animals.list.is_empty(), "the rock brings no copepods here");
        assert_eq!(base.corals.colonies.len(), 1, "a Pocillopora frag");
        let nets = vec![SwarmNet::flat([0.5, 0.5, 0.3, 1.0, 1.0, 1.0, 0.5]); 2];
        let (scores, end) = live(&base, 0, &nets, 60, &s, 1);
        assert_eq!(scores.len(), 2);
        assert!(scores.iter().all(|v| *v > 0.0), "{scores:?}");
        let held = end.held_water();
        let o2 = Field::O2 as usize;
        // the last step's breathing comes after the hold: equal within what a step takes
        assert!(
            (held.conc[o2] / s.water.conc[o2] - 1.0).abs() < 1e-3,
            "{} against {}",
            held.conc[o2],
            s.water.conc[o2]
        );
        assert_ne!(held.drift_c, s.water.drift_c, "drifting cells are not held");
        assert!(end.check_finite().is_ok());
    }

    #[test]
    fn the_hatch_writes_a_stock_that_reads_back() {
        let s = settings();
        let out = std::env::temp_dir().join(format!("reef-animal-hatch-{}", std::process::id()));
        let mut seen = Vec::new();
        let stock = hatch(&s, "a test", &out, &mut |g| seen.push(g.generation)).unwrap();
        assert_eq!(seen, vec![1]);
        assert_eq!(stock.len(), 1);
        let back = read_swarm_stock("tisbe", &std::fs::read(out.join("stock.bin")).unwrap()).unwrap();
        assert_eq!(back, stock);
        let log = std::fs::read_to_string(out.join("hatch-log.jsonl")).unwrap();
        let lines: Vec<serde_json::Value> = log.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0]["founders"], 2);
        assert_eq!(lines[1]["generation"], 1);
        assert!(["kept the seeded behaviour", "left it"].contains(&lines[2]["verdict"].as_str().unwrap()));
        std::fs::remove_dir_all(out).unwrap();
    }
}
