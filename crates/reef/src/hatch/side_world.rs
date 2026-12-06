//! The side world a starter network is tried in: the smallest tank with one frag, stepped
//! with the corals alone in held water, and disturbed a few times a day.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use reef_core::config::{Layer, STEPS_PER_DAY};
use reef_core::fields::{Field, N_FIELDS};
use reef_core::net::Net;
use reef_core::rng::hash64;
use reef_core::world::HeldWater;
use reef_core::{Command, Params, World, WorldConfig};

/// A disturbance reaches the patches within this many fine cells of the frag's place.
pub const DISTURB_RADIUS: u8 = 6;
const SALT_DISTURB: u64 = 0x4A7C_0001;

/// What a hatchery run is made of.
#[derive(Clone, Debug)]
pub struct Settings {
    pub species: String,
    pub generations: u32,
    /// Networks per generation.
    pub population: usize,
    /// Tank days every network's frag lives.
    pub days: u32,
    /// Steps a frag lives instead of `days` whole days, for tests.
    pub steps: Option<u64>,
    pub seed: u64,
    /// Worker threads; the result does not depend on them.
    pub threads: usize,
    /// Networks that go on unchanged to the next generation.
    pub keep: usize,
    /// Networks of the last generation that become the stock.
    pub stock: usize,
    pub disturb_per_day: u32,
    pub water: HeldWater,
    /// A run taken up again: the generations already done and the best networks of the last
    /// of them, best first (at least `keep`); the run goes on as if it had never stopped.
    pub resume: Option<(u32, Vec<Net>)>,
}

impl Settings {
    /// Settings with the hatchery's defaults: a quarter of the population is kept (at least
    /// one), the stock is the best 16 (at most the population), three disturbances a day.
    pub fn new(
        species: String,
        generations: u32,
        population: usize,
        days: u32,
        seed: u64,
        threads: usize,
        water: HeldWater,
    ) -> Settings {
        Settings {
            species,
            generations,
            population,
            days,
            steps: None,
            seed,
            threads,
            keep: (population / 4).max(1),
            stock: population.min(16),
            disturb_per_day: 3,
            water,
            resume: None,
        }
    }

    /// The steps every frag lives.
    pub fn frag_steps(&self) -> u64 {
        self.steps.unwrap_or(self.days as u64 * STEPS_PER_DAY)
    }
}

/// The side world all evaluations start from: the smallest tank of `seed` at midnight of
/// its first day, no colony, its water set to `water`.
pub fn side_world(seed: u64, water: &HeldWater) -> World {
    let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed };
    let mut world = World::create(cfg, Params::default_params(), 0).expect("the smallest tank can be made");
    world.hold_water(water);
    world
}

/// The mean concentrations, field by field, of the open water over the last full tank day
/// of the measurement log in `dir`: the mean of that day's `"kind":"chem"` rows, which hold
/// every field under its name (`Field::name`). A day is full when it holds a whole day of
/// chem rows at the log's own spacing (the smallest distance between two of its chem rows);
/// a log that has no such day is refused, and so is one that holds a step's chem row twice
/// (the log writer appends, so two runs into one directory would be averaged together).
pub fn day_mean_of_log(dir: &Path) -> Result<[f64; N_FIELDS], String> {
    let at = |path: &Path, why: String| format!("{}: {why}", path.display());
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| at(dir, e.to_string()))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            name.starts_with("measurements-day-") && name.ends_with(".jsonl")
        })
        .collect();
    files.sort();
    // per tank day: its chem rows' count and the sum of every field
    let mut days: BTreeMap<u64, (u64, [f64; N_FIELDS])> = BTreeMap::new();
    let mut steps = Vec::new();
    let mut seen = BTreeSet::new();
    for path in &files {
        let text = std::fs::read_to_string(path).map_err(|e| at(path, e.to_string()))?;
        for (n, line) in text.lines().enumerate().filter(|(_, l)| l.contains("\"chem\"")) {
            let here = |why: String| at(path, format!("line {}: {why}", n + 1));
            let row: serde_json::Value = serde_json::from_str(line).map_err(|e| here(e.to_string()))?;
            if row["kind"] != "chem" {
                continue;
            }
            let step = row["step"].as_u64().ok_or_else(|| here("a chem row without a step".into()))?;
            let (count, sums) = days.entry(step / STEPS_PER_DAY).or_insert((0, [0.0; N_FIELDS]));
            for f in Field::ALL {
                let v = row[f.name()].as_f64().filter(|v| v.is_finite());
                sums[f as usize] += v.ok_or_else(|| here(format!("a chem row without a number for {}", f.name())))?;
            }
            *count += 1;
            // a directory two runs logged into holds their rows side by side
            if !seen.insert(step) {
                return Err(here(format!(
                    "step {step} has a chem row twice: the log was written by more than one run"
                )));
            }
            steps.push(step);
        }
    }
    steps.sort_unstable();
    let spacing = steps.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 0).min();
    let full = spacing.map(|d| STEPS_PER_DAY.div_ceil(d));
    let last_full = full.and_then(|full| days.iter().rev().find(|(_, (count, _))| *count >= full));
    match last_full {
        Some((_, (count, sums))) => Ok(sums.map(|sum| sum / *count as f64)),
        None => Err(at(dir, "no full tank day of chem rows".into())),
    }
}

/// The water the hatchery holds its frags in: the open water of `world`, with the
/// concentrations replaced by the mean of the last full tank day of `log` if one is given
/// (`day_mean_of_log`). The temperature and the drifting cells stay the world's.
pub fn held_water_of(world: &World, log: Option<&Path>) -> Result<HeldWater, String> {
    let mut held = world.held_water();
    if let Some(dir) = log {
        held.conc = day_mean_of_log(dir)?;
    }
    Ok(held)
}

/// The steps of day `day` at which the frag is disturbed, sorted: `per_day` of them, by
/// hash of (seed, day), never the same step twice.
pub fn disturbances(seed: u64, day: u32, per_day: u32) -> Vec<u64> {
    let wanted = (per_day as u64).min(STEPS_PER_DAY) as usize;
    let mut steps = BTreeSet::new();
    let mut k = 0;
    while steps.len() < wanted {
        steps.insert(hash64(seed ^ SALT_DISTURB, day as u64, k, 0) % STEPS_PER_DAY);
        k += 1;
    }
    steps.into_iter().collect()
}

/// Sets a frag of `species` (its first colour form) with `net` on the first fine cell of
/// the rock layer, row by row from the top, that takes one. Returns the colony's id and
/// the place.
pub fn place(world: &mut World, species: usize, net: &Net) -> Result<(u32, (usize, usize)), String> {
    let occ = &world.corals.occ[Layer::Rock as usize];
    let (fw, fh) = (occ.w, occ.h);
    let site = (0..fw * fh).map(|i| (i % fw, i / fw)).find(|(x, y)| {
        world.corals.can_place([&world.grid, &world.front], species, Layer::Rock, *x, *y, &world.params).is_ok()
    });
    let Some((x, y)) = site else {
        return Err("the side world has no place for a frag of this species".into());
    };
    let id = world.add_frag_with(species, 0, net.clone(), Layer::Rock, x, y)?;
    Ok((id, (x, y)))
}

/// Runs `steps` with the corals alone in the held water, the frag at `site` disturbed at the
/// day's disturbances, and returns the tissue carbon plus reserve, in mol C, of all that
/// lives in the side world then (the frag, and whatever it bred); 0 if nothing does.
pub fn run_frag(world: &mut World, site: (usize, usize), steps: u64, s: &Settings) -> f64 {
    let mut today: (u64, Vec<u64>) = (u64::MAX, Vec::new());
    for _ in 0..steps {
        let (day, of_day) = (world.step / STEPS_PER_DAY, world.step % STEPS_PER_DAY);
        if today.0 != day {
            today = (day, disturbances(s.seed, day as u32, s.disturb_per_day));
        }
        if today.1.binary_search(&of_day).is_ok() {
            let touch = Command::Disturb { layer: Layer::Rock, x: site.0, y: site.1, radius_cells: DISTURB_RADIUS };
            world.apply(touch).expect("a disturbance within the tank is a valid command");
            // the commands are not kept: a run of days would collect thousands
            world.drain_events();
        }
        world.step_corals_only(&s.water);
    }
    world.corals.colonies.iter().filter(|c| c.alive).map(|c| c.tissue_c() + c.reserve_c).sum()
}

/// Puts one frag with `net` into a copy of `base`, runs `steps` with the corals alone and
/// the day's disturbances (radius 6 fine cells, at the frag), and returns its tissue
/// carbon plus reserve in mol C (`run_frag`); 0 if it died or found no place.
pub fn evaluate(base: &World, species: usize, net: &Net, steps: u64, s: &Settings) -> f64 {
    let mut world = base.clone();
    match place(&mut world, species, net) {
        Ok((_, site)) => run_frag(&mut world, site, steps, s),
        Err(_) => 0.0,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use reef_core::coral::brain::naive_net;

    /// A side world of seed 3 in its own fresh water, made once, and settings to match.
    pub(crate) fn base() -> (World, Settings) {
        static MADE: std::sync::OnceLock<World> = std::sync::OnceLock::new();
        let w = MADE.get_or_init(|| {
            let fresh = crate::test_world::small(3, 0);
            side_world(3, &fresh.held_water())
        });
        let s = Settings {
            species: "pocillopora_damicornis".into(),
            generations: 2,
            population: 4,
            days: 1,
            steps: Some(12),
            seed: 3,
            threads: 1,
            keep: 1,
            stock: 2,
            disturb_per_day: 3,
            water: w.held_water(),
            resume: None,
        };
        (w.clone(), s)
    }

    #[test]
    fn a_side_world_is_the_small_tank_at_midnight_without_a_colony() {
        let (w, s) = base();
        assert_eq!((w.cfg.length_cells, w.cfg.seed, w.step), (75, 3, 0));
        assert_eq!(w.clock.second_of_day(0), 0);
        assert!(w.corals.colonies.is_empty());
        assert_eq!(w.held_water().conc, s.water.conc);
    }

    #[test]
    fn a_side_world_conserves_with_a_frag() {
        let (mut w, mut s) = base();
        // by day, with a disturbance among the steps
        w.shift_clock(12 * 3600);
        s.disturb_per_day = 2000;
        let (id, site) = place(&mut w, 0, &naive_net()).unwrap();
        let start = w.inventory();
        let score = run_frag(&mut w, site, 200, &s);
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        let c = w.corals.colonies.iter().find(|c| c.id == id).unwrap();
        assert!(c.alive && score > 0.0);
        assert!(c.cells.iter().any(|k| k.touch > 0.0), "it was disturbed");
        w.check_shape().unwrap();
        w.check_finite().unwrap();
    }

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("reef-hatch-unit-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A chem row as the measurement log writes it: every field at `base`, `PomC` at `pom_c`.
    fn chem_row(step: u64, base: f64, pom_c: f64) -> String {
        let mut row = serde_json::Map::new();
        row.insert("step".into(), serde_json::json!(step));
        row.insert("kind".into(), serde_json::json!("chem"));
        for f in Field::ALL {
            row.insert(f.name().into(), serde_json::json!(if f == Field::PomC { pom_c } else { base }));
        }
        row.insert("ph".into(), serde_json::json!(8.1));
        serde_json::Value::Object(row).to_string()
    }

    /// Writes rows into the log's file of tank day `day`.
    fn write_day(dir: &Path, day: u64, rows: &[String]) {
        std::fs::write(dir.join(format!("measurements-day-{day:06}.jsonl")), rows.join("\n") + "\n").unwrap();
    }

    const DAY: u64 = STEPS_PER_DAY;

    #[test]
    fn the_held_water_is_the_last_full_days_mean() {
        let dir = temp_dir("day-mean");
        // day 2: full, but not the last full one; day 3: full; day 4: cut short
        write_day(&dir, 2, &[chem_row(2 * DAY, 9.0, 50.0), chem_row(2 * DAY + DAY / 2, 9.0, 70.0)]);
        let other = serde_json::json!({ "step": 3 * DAY + 60, "kind": "strains", "strains": [] }).to_string();
        write_day(&dir, 3, &[chem_row(3 * DAY, 0.5, 1.0), other, chem_row(3 * DAY + DAY / 2, 1.5, 3.0)]);
        write_day(&dir, 4, &[chem_row(4 * DAY, 7.0, 100.0)]);
        std::fs::write(dir.join("notes.txt"), "not a log file").unwrap();
        let mean = day_mean_of_log(&dir).unwrap();
        assert_eq!(mean[Field::PomC as usize], 2.0);
        assert_eq!(mean[Field::Po4 as usize], 1.0);
        assert!(Field::ALL.iter().all(|f| *f == Field::PomC || mean[*f as usize] == 1.0));
        // temperature and drifting cells stay those of the world the water is taken from
        let (world, _) = base();
        let own = world.held_water();
        let held = held_water_of(&world, Some(&dir)).unwrap();
        assert_eq!((held.conc, held.drift_c, held.temp_c), (mean, own.drift_c, own.temp_c));
        assert_eq!(held_water_of(&world, None).unwrap().conc, own.conc);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_log_without_a_full_day_is_refused() {
        let dir = temp_dir("no-full-day");
        let refused = |dir: &Path| {
            let why = day_mean_of_log(dir).unwrap_err();
            assert_eq!(why, format!("{}: no full tank day of chem rows", dir.display()));
        };
        // an empty directory, a log with one chem row, and one whose only day is cut short
        refused(&dir);
        write_day(&dir, 4, &[chem_row(4 * DAY, 7.0, 100.0)]);
        refused(&dir);
        write_day(
            &dir,
            4,
            &[chem_row(4 * DAY, 7.0, 1.0), chem_row(4 * DAY + 6, 7.0, 1.0), chem_row(4 * DAY + 12, 7.0, 1.0)],
        );
        refused(&dir);
        // a directory that is not there
        let why = day_mean_of_log(&dir.join("missing")).unwrap_err();
        assert!(why.contains("missing"), "{why}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A log directory written by two runs holds two rows for a step: their mean would mix
    /// the runs, so the log is refused.
    #[test]
    fn a_log_written_twice_is_refused() {
        let dir = temp_dir("twice");
        let rows = [chem_row(3 * DAY, 1.0, 1.0), chem_row(3 * DAY + DAY / 2, 1.0, 3.0)];
        let again = [chem_row(3 * DAY, 1.0, 5.0), chem_row(3 * DAY + DAY / 2, 1.0, 7.0)];
        write_day(&dir, 3, &[&rows[..], &again[..]].concat());
        let why = day_mean_of_log(&dir).unwrap_err();
        assert!(why.contains("measurements-day-000003.jsonl") && why.contains("twice"), "{why}");
        assert!(why.contains(&format!("step {}", 3 * DAY)), "{why}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_chem_row_that_lacks_a_field_is_refused() {
        let dir = temp_dir("lacks-field");
        let broken = chem_row(3 * DAY + DAY / 2, 1.0, 1.0).replace("\"Po4\":1.0", "\"Po4\":null");
        write_day(&dir, 3, &[chem_row(3 * DAY, 1.0, 1.0), broken]);
        let why = day_mean_of_log(&dir).unwrap_err();
        assert!(why.contains("Po4") && why.contains("measurements-day-000003.jsonl"), "{why}");
        write_day(&dir, 3, &[chem_row(3 * DAY, 1.0, 1.0), "{\"kind\":\"chem\", cut sho".into()]);
        let why = day_mean_of_log(&dir).unwrap_err();
        assert!(why.contains("measurements-day-000003.jsonl"), "{why}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_disturbances_repeat_and_differ_by_day() {
        let a = disturbances(7, 2, 3);
        assert_eq!(a, disturbances(7, 2, 3));
        assert_eq!(a.len(), 3);
        assert!(a.windows(2).all(|w| w[0] < w[1]), "sorted, none twice: {a:?}");
        assert!(a.iter().all(|s| *s < STEPS_PER_DAY));
        assert_ne!(a, disturbances(7, 3, 3), "another day");
        assert_ne!(a, disturbances(8, 2, 3), "another seed");
        assert!(disturbances(7, 2, 0).is_empty());
        // more than a day has steps: every step once
        let all = disturbances(7, 2, 20_000);
        assert_eq!(all.len() as u64, STEPS_PER_DAY);
        assert!(all.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn a_dead_colony_scores_nothing() {
        let (mut w, s) = base();
        let (_, site) = place(&mut w, 0, &naive_net()).unwrap();
        for cell in &mut w.corals.colonies[0].cells {
            cell.host_c = 0.0;
            cell.sym_c = 0.0;
        }
        assert_eq!(run_frag(&mut w, site, 12, &s), 0.0);
        assert!(!w.corals.colonies[0].alive);
    }

    #[test]
    fn a_frag_scores_its_tissue_and_reserve() {
        let (base, s) = base();
        for species in [0, 1] {
            let score = evaluate(&base, species, &naive_net(), 12, &s);
            // the same by hand
            let mut w = base.clone();
            let (_, site) = place(&mut w, species, &naive_net()).unwrap();
            let before = w.corals.colonies[0].tissue_c() + w.corals.colonies[0].reserve_c;
            run_frag(&mut w, site, 12, &s);
            let c = &w.corals.colonies[0];
            assert_eq!(score, c.tissue_c() + c.reserve_c);
            assert!(score > 0.0 && score != before, "it lived 12 steps");
            assert_eq!(w.step, 12);
        }
        assert_eq!(base.step, 0, "the base is not changed");
    }

    #[test]
    fn the_frag_stands_on_the_first_place_from_the_top() {
        let (mut w, _) = base();
        let (id, (x, y)) = place(&mut w, 0, &naive_net()).unwrap();
        assert_eq!(w.corals.colonies[0].id, id);
        assert_eq!(w.corals.colonies[0].layer, reef_core::config::Layer::Rock);
        assert!(w.corals.colonies[0].cells.iter().any(|c| (c.x as usize, c.y as usize) == (x, y)));
        // no place above it takes a frag
        let fw = w.corals.occ[0].w;
        let (fresh, _) = base();
        for i in 0..y * fw + x {
            assert!(
                fresh
                    .corals
                    .can_place(
                        [&fresh.grid, &fresh.front],
                        0,
                        reef_core::config::Layer::Rock,
                        i % fw,
                        i / fw,
                        &fresh.params
                    )
                    .is_err()
            );
        }
    }
}
