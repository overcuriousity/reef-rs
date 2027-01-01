//! The side world a starter network is tried in: the smallest tank with one frag, stepped
//! with the corals alone in held water, and one crab beside it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use reef_core::config::{FINE, Layer, STEPS_PER_DAY};
use reef_core::coral::place::{NoonLight, check_place};
use reef_core::equipment::Equipment;
use reef_core::fields::{Field, N_FIELDS};
use reef_core::net::Net;
use reef_core::dynamics::Event;
use reef_core::world::HeldWater;
use reef_core::{Command, Params, World, WorldConfig};

/// The lamp counts as lit above this PAR at the surface (moonlight stays below it).
pub const LIT_ABOVE: f64 = 10.0;
/// A frag's behaviour is read this often over its last day.
const READ_EVERY: u64 = 60;

/// What the hatchery takes from the tank its frags are bred for (spec section 8): the tank's
/// parameters and lamp, and the current and noon light of the place a frag is set at there.
#[derive(Clone, Debug)]
pub struct Tank {
    pub params: Params,
    /// The tank's equipment; the side world takes its lamp, caps, schedule and moonlight.
    pub equip: Equipment,
    /// The species (its index in the tank's species) whose place this is.
    pub species: usize,
    /// The fine cell of the rock layer a frag of the species is set at in the tank.
    pub at: (usize, usize),
    pub flow_m_s: f64,
    pub noon_par: f64,
}

impl Tank {
    /// The conditions of `world` for a frag of `species`: those of the place a frag of it is
    /// set at for the checks (`reef_core::coral::place::check_place`, which `tools/place-frags`
    /// uses too). The checks set one frag of every species in the species' order into a tank
    /// without corals, so the place is found the same way: on a copy of `world` with every
    /// coral taken out, a frag of each species before this one is set first, then this one's
    /// place is read. A polyp's colony is no coral: the polyps stay in the copy, as the tank's
    /// other animals do, and their cells stay taken. A tank that already holds the checks' frags (the water's run) so gives
    /// the place the first of them stands at, not the next free one.
    pub fn of(world: &World, species: usize) -> Result<Tank, String> {
        let mut empty = world.clone();
        let ids: Vec<u32> = empty.corals.colonies.iter().filter(|c| !empty.corals.is_anemone(c)).map(|c| c.id).collect();
        for id in ids {
            empty.apply(Command::RemoveCoral { id }).map_err(|e| e.to_string())?;
        }
        empty.drain_events();
        let none = || "the tank has no place for a frag of this species".to_string();
        let mut taken = Vec::new();
        for before in 0..species {
            let (at, _) = check_place(&empty, before, &taken).ok_or_else(none)?;
            empty.add_shop_frag_with(before, 0, reef_core::coral::brain::naive_net(), Layer::Rock, at.0, at.1)?;
            taken.push(at);
        }
        let (at, flow_m_s) = check_place(&empty, species, &taken).ok_or_else(none)?;
        let noon_par = NoonLight::of(&empty).par_at(&empty, species, Layer::Rock, at.0, at.1).unwrap_or(0.0);
        Ok(Tank { params: world.params.clone(), equip: world.equip.clone(), species, at, flow_m_s, noon_par })
    }
}

/// A place for a frag: its fine cell of the rock layer, the fastest current at its
/// environment cell or beside it (what a patch there meets), and the noon light on the cells
/// a frag would take (`NoonLight::par_at`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    pub at: (usize, usize),
    pub flow_m_s: f64,
    pub noon_par: f64,
}

/// Every place of the rock layer that takes a frag of `species`, row by row from the top.
fn sites(world: &World, noon: &NoonLight, species: usize) -> Vec<Site> {
    let occ = &world.corals.occ[Layer::Rock as usize];
    let (fw, fh) = (occ.w, occ.h);
    let (gw, gh) = (world.grid.w, world.grid.h);
    let speeds = world.speeds();
    let flow_at = |x: usize, y: usize| {
        let (ex, ey) = (x / FINE, y / FINE);
        let mut best = 0.0f32;
        for ny in ey.saturating_sub(1)..=(ey + 1).min(gh - 1) {
            for nx in ex.saturating_sub(1)..=(ex + 1).min(gw - 1) {
                best = best.max(speeds[Layer::Rock as usize].speed[ny * gw + nx]);
            }
        }
        best as f64
    };
    (0..fw * fh)
        .map(|i| (i % fw, i / fw))
        .filter(|(x, y)| {
            world
                .corals
                .can_place_shop([&world.grid, &world.front], species, Layer::Rock, *x, *y, &world.params)
                .is_ok()
        })
        .map(|(x, y)| Site {
            at: (x, y),
            flow_m_s: flow_at(x, y),
            noon_par: noon.par_at(world, species, Layer::Rock, x, y).unwrap_or(0.0),
        })
        .collect()
}

/// Where the hatchery's frags stand in the side world `base`: without a tank the first place
/// from the top; with one, the lit place nearest the tank's place in current and as bright
/// as the side world allows (the logarithm of the current's ratio plus that of the brightest
/// place's noon light to this one's, the first of equals). The rest of the light is matched
/// by the lamp (`side_world_of`): the small tank's rock is lower than a tank's, and no place
/// in it may be as bright as the tank's place. Scaling the lamp moves no frag, as the choice
/// depends on the light's ratios only.
pub fn site_for(base: &World, species: usize, tank: Option<&Tank>) -> Result<Site, String> {
    let all = sites(base, &NoonLight::of(base), species);
    nearest(&all, tank).ok_or_else(|| "the side world has no place for a frag of this species".into())
}

fn nearest(all: &[Site], tank: Option<&Tank>) -> Option<Site> {
    let brightest = all.iter().map(|s| s.noon_par).fold(0.0, f64::max);
    let far = |s: &Site, t: &Tank| {
        if s.flow_m_s <= 0.0 || s.noon_par <= 0.0 {
            return f64::INFINITY;
        }
        (s.flow_m_s / t.flow_m_s).ln().abs() + (brightest / s.noon_par).ln()
    };
    match tank {
        None => all.first().copied(),
        Some(t) => all.iter().min_by(|p, q| far(p, t).total_cmp(&far(q, t))).copied(),
    }
}

/// What a frag did over its last day: how far its polyps were out and how strongly it
/// pulsed, each a mean over its patches, under the lamp and in the dark. 0 where there was
/// no such hour or nothing lived.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Behaviour {
    pub ext_lit: f64,
    pub ext_dark: f64,
    pub pulse_lit: f64,
    pub pulse_dark: f64,
}

impl Behaviour {
    pub const NAMES: [&'static str; 4] = ["ext_lit", "ext_dark", "pulse_lit", "pulse_dark"];

    pub fn values(&self) -> [f64; 4] {
        [self.ext_lit, self.ext_dark, self.pulse_lit, self.pulse_dark]
    }
}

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
    /// Whether a crab lives beside the frag (`World::add_hatchery_crab`), kept fed and well.
    pub crab: bool,
    pub water: HeldWater,
    /// The food's course over the tank's day; without one the held water's particles and
    /// drifting cells are there at all hours.
    pub course: Option<DayCourse>,
    /// A run taken up again: the generations already done and the best networks of the last
    /// of them, best first (at least `keep`); the run goes on as if it had never stopped.
    pub resume: Option<(u32, Vec<Net>)>,
    /// The tank the frags are bred for; without one the side world is a new small tank's.
    pub tank: Option<Tank>,
}

impl Settings {
    /// Settings with the hatchery's defaults: a quarter of the population is kept (at least
    /// one), the stock is the best 16 (at most the population), a crab beside the frag.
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
            crab: true,
            water,
            course: None,
            resume: None,
            tank: None,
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
    side_world_of(seed, water, None)
}

/// As `side_world`, with the parameters and the lamp (its channels, caps, schedule and
/// moonlight) of `tank` if one is given; the lamp's channels are then scaled together so
/// that the frag's place (`site_for`) gets the noon light of the tank's place (light is
/// linear in the lamp's output; the spectrum is the tank's). In either the corals meet the open water without plumes.
pub fn side_world_of(seed: u64, water: &HeldWater, tank: Option<&Tank>) -> World {
    side_world_built(seed, water, tank, false)
}

/// As `side_world`, its rock bringing copepods at the program's density (the forager
/// hatchery's side world: the trochus grazes the films the copepods graze).
pub fn side_world_with_copepods(seed: u64, water: &HeldWater) -> World {
    side_world_built(seed, water, None, true)
}

fn side_world_built(seed: u64, water: &HeldWater, tank: Option<&Tank>, copepods: bool) -> World {
    let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed };
    let mut params = tank.map_or_else(Params::default_params, |t| t.params.clone());
    // The corals' side worlds hold no animals of their own: their rock brings no copepods, no
    // worms, no amphipods, no young trochus and no pair of crabs (the copepods the corals catch
    // come with the held water, `HeldWater::prey_c`). The one crab beside the frag comes with it (`run_frag`).
    if !copepods {
        params.animal.copepods_per_l_rock = 0.0;
        params.animal.worms_per_l_rock = 0.0;
        params.animal.amphipods_per_l_rock = 0.0;
    }
    let mut world = World::create_without_rock_foragers(cfg, params, 0).expect("the smallest tank can be made");
    if let Some(t) = tank {
        world.equip.lamp = t.equip.lamp.clone();
        world.equip.lamp_caps = t.equip.lamp_caps.clone();
        world.equip.schedule = t.equip.schedule.clone();
        world.equip.moon = t.equip.moon.clone();
    }
    // The hatchery works out no plumes (spec 4.5 of the completion of stage 2, the owner).
    world.plumes = false;
    world.hold_water(water);
    if let Some(t) = tank {
        let all = sites(&world, &NoonLight::of(&world), t.species);
        if let Some(site) = nearest(&all, Some(t)).filter(|s| s.noon_par > 0.0 && t.noon_par > 0.0) {
            let scale = t.noon_par / site.noon_par;
            for channel in &mut world.equip.lamp.channels {
                channel.max_umol *= scale;
            }
        }
    }
    world
}

/// The mean concentrations, field by field, of the open water over the last full tank day
/// of the measurement log in `dir`: the mean of that day's `"kind":"chem"` rows, which hold
/// every field under its name (`Field::name`). A day is full when it holds a whole day of
/// chem rows at the log's own spacing (the smallest distance between two of its chem rows);
/// a log that has no such day is refused, and so is one that holds a step's chem row twice
/// (the log writer appends, so two runs into one directory would be averaged together).
pub fn day_mean_of_log(dir: &Path) -> Result<[f64; N_FIELDS], String> {
    last_full_day(dir).map(|(_, mean)| mean)
}

/// The measurement files of the log in `dir`, in the order of their days.
fn log_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            name.starts_with("measurements-day-") && name.ends_with(".jsonl")
        })
        .collect();
    files.sort();
    Ok(files)
}

/// The last full tank day of the log in `dir` (`day_mean_of_log`) and its mean concentrations.
fn last_full_day(dir: &Path) -> Result<(u64, [f64; N_FIELDS]), String> {
    let days = full_days(dir)?;
    days.last().copied().ok_or_else(|| format!("{}: no full tank day of chem rows", dir.display()))
}

/// A day's mean of nitrate or phosphate may be above that of the day before by this share of
/// it, or by `LEVEL_FLOOR` mol per m³ if that is more, and the water still counts as level
/// (the author's tolerances).
pub const LEVEL_SHARE: f64 = 0.02;
pub const LEVEL_FLOOR: f64 = 5e-5;

/// Whether `now` is level against `before` (`LEVEL_SHARE`, `LEVEL_FLOOR`): not risen by more.
pub fn is_level(before: f64, now: f64) -> bool {
    now - before <= (LEVEL_SHARE * before).max(LEVEL_FLOOR)
}

/// Refuses the log in `dir` as the hatchery's water if its tank was still filling up with
/// nutrients (spec section 8, decided by the owner on 2026-12-07): the mean nitrate or
/// phosphate of its last full tank day is above that of the full day before it by more than
/// `is_level` allows. A log with fewer than two full days following each other is refused
/// too, as nothing can be said of it.
pub fn level_of_log(dir: &Path) -> Result<(), String> {
    let days = full_days(dir)?;
    let [.., (d0, before), (d1, now)] = days.as_slice() else {
        return Err(format!(
            "{}: fewer than two full tank days, so whether the water is level cannot be said",
            dir.display()
        ));
    };
    if d0 + 1 != *d1 {
        return Err(format!("{}: the last two full tank days do not follow each other", dir.display()));
    }
    for f in [Field::No3, Field::Po4] {
        let (a, b) = (before[f as usize], now[f as usize]);
        if !is_level(a, b) {
            return Err(format!(
                "{}: the water is still filling up: {} rose from {:.2} to {:.2} µmol/L in the mean of the last day (run the tank on until it is level, or pass --rising-water)",
                dir.display(),
                f.name(),
                a * 1e3,
                b * 1e3
            ));
        }
    }
    Ok(())
}

/// Every full tank day of the log in `dir` with its mean concentrations, in the days' order.
fn full_days(dir: &Path) -> Result<Vec<(u64, [f64; N_FIELDS])>, String> {
    let at = |path: &Path, why: String| format!("{}: {why}", path.display());
    let files = log_files(dir)?;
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
    let Some(full) = full else { return Ok(Vec::new()) };
    Ok(days
        .iter()
        .filter(|(_, (count, _))| *count >= full)
        .map(|(day, (count, sums))| (*day, sums.map(|sum| sum / *count as f64)))
        .collect())
}

/// The parts of a tank day the food's course is kept in: ten minutes each.
pub const COURSE_PARTS: usize = 144;

/// The course of the food over a tank day (spec section 8, decided by the owner on
/// 2026-12-07): for each ten minutes of the local day, the particles of the open water
/// (carbon, nitrogen, phosphorus; mol per m³), the drifting cells as a share of those the
/// held water has, and the animals the corals catch (`World::coral_prey_c_m3`; mol C per m³ at
/// their polyps, with their own rhythm: copepods come out at night). In the tank the food is a pulse at the feeder's hour, not a level.
#[derive(Clone, Debug, PartialEq)]
pub struct DayCourse {
    pub pom: Vec<[f64; 3]>,
    pub drift: Vec<f64>,
    pub prey: Vec<f64>,
}

const POM: [Field; 3] = [Field::PomC, Field::PomN, Field::PomP];

impl DayCourse {
    /// `held` with the particles and the drifting cells of the part of the day that
    /// `second_of_day` lies in; every other field as held.
    pub fn water_at(&self, held: &HeldWater, second_of_day: u32) -> HeldWater {
        let part = (second_of_day as usize * COURSE_PARTS / 86400).min(COURSE_PARTS - 1);
        let mut water = held.clone();
        for (f, v) in POM.iter().zip(self.pom[part]) {
            water.conc[*f as usize] = v;
        }
        water.drift_c = held.drift_c * self.drift[part];
        water.prey_c = self.prey[part];
        water
    }

    /// The mean over the day of the particles' carbon, mol per m³.
    pub fn mean_pom_c(&self) -> f64 {
        self.pom.iter().map(|p| p[0]).sum::<f64>() / self.pom.len() as f64
    }

    /// The mean over the day of the prey, mol C per m³.
    pub fn mean_prey_c(&self) -> f64 {
        self.prey.iter().sum::<f64>() / self.prey.len() as f64
    }
}

/// The food's course over the last full tank day of the log in `dir` (the day
/// `day_mean_of_log` takes), by the local time of day of `clock`, the clock of the tank that
/// wrote the log: per ten minutes the mean of the chem rows' particles, and the strains rows'
/// drifting cells (the sum of their `pool_c`) as a share of the day's last such row, which is
/// the nearest to the water the log's run ended with. A part of the day without a row takes
/// the part before it (the last one's, for the first); a log without strains rows gives the
/// held drifting cells at all hours. The prey is the mean of the coral_prey rows of each hour,
/// as single animals make each row uneven; a log without such rows gives none.
pub fn day_course_of_log(dir: &Path, clock: &reef_core::light::TankClock) -> Result<DayCourse, String> {
    let (day, _) = last_full_day(dir)?;
    let at = |path: &Path, why: String| format!("{}: {why}", path.display());
    let mut pom = vec![([0.0f64; 3], 0u32); COURSE_PARTS];
    let mut drift = vec![(0.0f64, 0u32); COURSE_PARTS];
    let mut last_drift: Option<(u64, f64)> = None;
    const PER_HOUR: usize = COURSE_PARTS / 24;
    let mut prey = vec![(0.0f64, 0u32); 24];
    for path in &log_files(dir)? {
        let text = std::fs::read_to_string(path).map_err(|e| at(path, e.to_string()))?;
        for (n, line) in text.lines().enumerate().filter(|(_, l)| ["\"chem\"", "\"strains\"", "\"coral_prey\""].iter().any(|k| l.contains(k))) {
            let here = |why: String| at(path, format!("line {}: {why}", n + 1));
            let row: serde_json::Value = serde_json::from_str(line).map_err(|e| here(e.to_string()))?;
            let Some(step) = row["step"].as_u64().filter(|s| s / STEPS_PER_DAY == day) else { continue };
            let part = (clock.second_of_day(step) as usize * COURSE_PARTS / 86400).min(COURSE_PARTS - 1);
            if row["kind"] == "chem" {
                for (k, f) in POM.iter().enumerate() {
                    let v = row[f.name()].as_f64().filter(|v| v.is_finite());
                    pom[part].0[k] += v.ok_or_else(|| here(format!("a chem row without a number for {}", f.name())))?;
                }
                pom[part].1 += 1;
            } else if row["kind"] == "coral_prey" {
                let v = row["c_m3"].as_f64().filter(|v| v.is_finite());
                prey[part / PER_HOUR].0 += v.ok_or_else(|| here("a coral_prey row without its number".into()))?;
                prey[part / PER_HOUR].1 += 1;
            } else if row["kind"] == "strains" {
                let rows = row["strains"].as_array().ok_or_else(|| here("a strains row without strains".into()))?;
                let total: f64 = rows.iter().filter_map(|s| s["pool_c"].as_f64()).sum();
                drift[part].0 += total;
                drift[part].1 += 1;
                if last_drift.is_none_or(|(s, _)| step >= s) {
                    last_drift = Some((step, total));
                }
            }
        }
    }
    // a part without a row takes the part before it, round the day
    let filled = |have: Vec<Option<[f64; 3]>>| -> Option<Vec<[f64; 3]>> {
        let last = have.iter().rev().flatten().next().copied()?;
        let mut before = last;
        Some(
            have.into_iter()
                .map(|v| {
                    before = v.unwrap_or(before);
                    before
                })
                .collect(),
        )
    };
    let pom = filled(pom.iter().map(|(sum, n)| (*n > 0).then(|| sum.map(|v| v / *n as f64))).collect())
        .ok_or_else(|| at(dir, "no chem row in the last full tank day".into()))?;
    let end = last_drift.map(|(_, total)| total).filter(|t| *t > 0.0);
    let drift = match end {
        None => vec![1.0; COURSE_PARTS],
        Some(end) => filled(drift.iter().map(|(sum, n)| (*n > 0).then(|| [sum / *n as f64 / end; 3])).collect())
            .map(|v| v.into_iter().map(|x| x[0]).collect())
            .unwrap_or_else(|| vec![1.0; COURSE_PARTS]),
    };
    let prey = filled(prey.iter().map(|(sum, n)| (*n > 0).then(|| [sum / *n as f64; 3])).collect())
        .map_or_else(|| vec![0.0; COURSE_PARTS], |hours| (0..COURSE_PARTS).map(|part| hours[part / PER_HOUR][0]).collect());
    Ok(DayCourse { pom, drift, prey })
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

/// Sets a frag of `species` (its first colour form) with `net` on the first fine cell of
/// the rock layer, row by row from the top, that takes one. Returns the colony's id and
/// the place.
pub fn place(world: &mut World, species: usize, net: &Net) -> Result<(u32, (usize, usize)), String> {
    let occ = &world.corals.occ[Layer::Rock as usize];
    let (fw, fh) = (occ.w, occ.h);
    let site = (0..fw * fh).map(|i| (i % fw, i / fw)).find(|(x, y)| {
        world.corals.can_place_shop([&world.grid, &world.front], species, Layer::Rock, *x, *y, &world.params).is_ok()
    });
    let Some((x, y)) = site else {
        return Err("the side world has no place for a frag of this species".into());
    };
    let id = world.add_shop_frag_with(species, 0, net.clone(), Layer::Rock, x, y)?;
    Ok((id, (x, y)))
}

/// Sets a frag of `species` (its first colour form) with `net` at the fine cell `at` of the
/// rock layer. Returns the colony's id.
pub fn place_at(world: &mut World, species: usize, net: &Net, at: (usize, usize)) -> Result<u32, String> {
    world.add_shop_frag_with(species, 0, net.clone(), Layer::Rock, at.0, at.1)
}

/// What a frag came to in its side world: its score, the skeleton laid down that the score
/// holds, and what the living did over the last day of the run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lived {
    /// The score (`score`), mol C; 0 if nothing lives.
    pub score: f64,
    /// Skeleton laid down since the frag was set, mol CaCO3, by all that lives.
    pub skeleton_gained: f64,
    pub did: Behaviour,
    /// How often the crab bit coral in the whole run.
    pub nips: u32,
}

/// The hatchery's score (spec section 8, ruled by the owner on 2026-12-07): the carbon of all
/// that lives in the side world, in mol C. That is the tissue with its symbionts, the reserve,
/// and the skeleton laid down since the frag was set, one carbon per CaCO3 (`skeleton_at_start`
/// is the frag's skeleton when it was set, mol). Growth counts: a stony coral that stops
/// calcifying scores less than one that goes on. 0 if nothing lives. Returns the score and the
/// skeleton gained.
pub fn score(world: &World, skeleton_at_start: f64) -> (f64, f64) {
    let alive = || world.corals.colonies.iter().filter(|c| c.alive);
    if alive().next().is_none() {
        return (0.0, 0.0);
    }
    let gained = (alive().map(|c| c.skeleton_mol).sum::<f64>() - skeleton_at_start).max(0.0);
    (alive().map(|c| c.tissue_c() + c.reserve_c).sum::<f64>() + gained, gained)
}

/// Runs `steps` with the corals in the held water and, with `s.crab`, one crab in the hole
/// nearest the frag at `site`, put back to its first reserve and to no harm before every step (the
/// side world's films do not regrow, and a starved crab would stop nipping); returns the score of all that lives in the side world then (the
/// frag, and whatever it bred; `score`), the skeleton it laid down, and what the living did
/// over the last day of the run (`Behaviour`, read every minute).
pub fn run_frag(world: &mut World, site: (usize, usize), steps: u64, s: &Settings) -> Lived {
    let skeleton_at_start: f64 = world.corals.colonies.iter().filter(|c| c.alive).map(|c| c.skeleton_mol).sum();
    if s.crab && world.animals.foragers.is_empty() {
        world.add_hatchery_crab(site);
    }
    // sums of extension and pulsing and the count of patches read: lit, dark
    let mut read = [[0.0f64; 3]; 2];
    let mut nips = 0;
    for done in 0..steps {
        if s.crab {
            world.keep_hatchery_crab();
            // its events are not kept: a run of days would collect thousands
            nips += world.drain_events().iter().filter(|e| matches!(e, Event::CoralNipped { .. })).count() as u32;
        }
        match &s.course {
            // the food of this time of the side world's day, as the tank had it
            Some(course) => world.step_corals_only(&course.water_at(&s.water, world.clock.second_of_day(world.step))),
            None => world.step_corals_only(&s.water),
        }
        if steps - done <= STEPS_PER_DAY && done % READ_EVERY == 0 {
            let lit = world.lamp_at(world.step).iter().sum::<f64>() > LIT_ABOVE;
            let sums = &mut read[if lit { 0 } else { 1 }];
            for cell in world.corals.colonies.iter().filter(|c| c.alive).flat_map(|c| &c.cells) {
                sums[0] += cell.ext as f64;
                sums[1] += cell.pulse as f64;
                sums[2] += 1.0;
            }
        }
    }
    let mean = |sums: [f64; 3], k: usize| if sums[2] > 0.0 { sums[k] / sums[2] } else { 0.0 };
    let did = Behaviour {
        ext_lit: mean(read[0], 0),
        ext_dark: mean(read[1], 0),
        pulse_lit: mean(read[0], 1),
        pulse_dark: mean(read[1], 1),
    };
    let (score, skeleton_gained) = score(world, skeleton_at_start);
    Lived { score, skeleton_gained, did, nips }
}

/// Puts one frag with `net` at `at` into a copy of `base`, runs `steps` with the corals
/// and the crab beside it, and returns its score, the
/// skeleton it laid down and what it did (`run_frag`); a score of 0 if it died or could not stand.
pub fn evaluate(base: &World, species: usize, net: &Net, steps: u64, s: &Settings, at: (usize, usize)) -> Lived {
    evaluate_behaviour(base, species, &reef_core::coral::controller::CoralBehaviour::Network(net.clone()), steps, s, at)
}

/// As `evaluate`, with either persisted behaviour controller. The side world, scoring and
/// behaviour measurements are the hatchery's unchanged `run_frag` path.
pub fn evaluate_behaviour(
    base: &World,
    species: usize,
    behaviour: &reef_core::coral::controller::CoralBehaviour,
    steps: u64,
    s: &Settings,
    at: (usize, usize),
) -> Lived {
    let mut world = base.clone();
    let placeholder = match behaviour {
        reef_core::coral::controller::CoralBehaviour::Network(net) => net.clone(),
        reef_core::coral::controller::CoralBehaviour::Rule(_)
        | reef_core::coral::controller::CoralBehaviour::Polyp(_) => reef_core::coral::brain::naive_net(),
    };
    match place_at(&mut world, species, &placeholder, at) {
        Ok(id) => {
            let colony = world.corals.colonies.iter_mut().find(|c| c.id == id).expect("the frag just placed");
            colony.behaviour = behaviour.clone();
            run_frag(&mut world, at, steps, s)
        }
        Err(_) => Lived::default(),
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
            crab: true,
            water: w.held_water(),
            course: None,
            resume: None,
            tank: None,
        };
        (w.clone(), s)
    }

    #[test]
    fn a_side_world_is_the_small_tank_at_midnight_without_a_colony() {
        let (w, s) = base();
        assert_eq!((w.cfg.length_cells, w.cfg.seed, w.step), (75, 3, 0));
        assert!(!w.plumes, "the hatchery works out no plumes");
        assert_eq!(w.clock.second_of_day(0), 0);
        assert!(w.corals.colonies.is_empty());
        assert_eq!(w.held_water().conc, s.water.conc);
    }

    #[test]
    fn a_side_world_holds_no_animals_even_where_its_rock_would_bring_a_trochus() {
        let (_, s) = base();
        // seed 7's live rock brings a young trochus and the pair of crabs in a new tank
        let cfg = reef_core::WorldConfig { length_cells: 75, depth_m: 0.3, seed: 7 };
        assert_eq!(World::create(cfg, reef_core::Params::default_params(), 0).unwrap().animals.foragers.len(), 3);
        let side = side_world(7, &s.water);
        assert!(side.animals.foragers.is_empty() && side.animals.list.is_empty() && side.animals.pools.is_empty());
        // and its rock keeps the dead material the snail would have been paid from
        let pom = |w: &World| w.pore.f[reef_core::fields::Field::PomC as usize].iter().sum::<f64>();
        let mut bare = reef_core::Params::default_params();
        bare.animal.copepods_per_l_rock = 0.0;
        bare.animal.worms_per_l_rock = 0.0;
        bare.animal.amphipods_per_l_rock = 0.0;
        let cfg = reef_core::WorldConfig { length_cells: 75, depth_m: 0.3, seed: 7 };
        let made = World::create(cfg, bare, 0).unwrap();
        assert!(pom(&side) > pom(&made), "nothing was taken out for the snail");
    }

    #[test]
    fn a_side_world_conserves_with_a_frag() {
        let (mut w, s) = base();
        // by day, with the crab beside it
        w.shift_clock(12 * 3600);
        let (id, site) = place(&mut w, 0, &naive_net()).unwrap();
        let start = w.inventory();
        let score = run_frag(&mut w, site, 200, &s).score;
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        let c = w.corals.colonies.iter().find(|c| c.id == id).unwrap();
        assert!(c.alive && score > 0.0);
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

    /// The food follows the tank's day (the owner, 2026-12-07): the particles of each part of
    /// the last full day, by the tank's own time of day, and the drifting cells against the
    /// day's last row; the other fields as held.
    #[test]
    fn the_food_follows_the_last_full_days_course() {
        use reef_core::light::TankClock;
        let dir = temp_dir("course");
        let strains = |step: u64, pool_c: f64| {
            serde_json::json!({ "step": step, "kind": "strains", "strains": [{ "pool_c": pool_c }, { "pool_c": pool_c }] })
                .to_string()
        };
        let prey = |step: u64, c: f64| serde_json::json!({ "step": step, "kind": "coral_prey", "c_m3": c }).to_string();
        // day 3, two rows a day: nothing in its first half, a pulse of 6 in its second
        write_day(&dir, 2, &[chem_row(2 * DAY, 9.0, 50.0), chem_row(2 * DAY + DAY / 2, 9.0, 70.0)]);
        write_day(
            &dir,
            3,
            &[
                chem_row(3 * DAY, 1.0, 0.0),
                strains(3 * DAY, 1.0),
                prey(3 * DAY, 1.0),
                prey(3 * DAY + 6, 3.0),
                prey(3 * DAY + DAY / 2, 8.0),
                chem_row(3 * DAY + DAY / 2, 1.0, 6.0),
                strains(3 * DAY + DAY / 2, 0.5),
            ],
        );
        // a tank whose local day begins six hours after its step 0
        let clock = TankClock { start_unix_s: 0, utc_offset_min: 6 * 60 };
        let course = day_course_of_log(&dir, &clock).unwrap();
        assert_eq!((course.pom.len(), course.drift.len()), (COURSE_PARTS, COURSE_PARTS));
        // the day's first row stands at 06:00 local, the second at 18:00; a part without a row
        // takes the one before it, round the day
        let part = |hour: usize| hour * COURSE_PARTS / 24;
        assert_eq!(course.pom[part(6)], [0.0, 1.0, 1.0]);
        assert_eq!(course.pom[part(17)], [0.0, 1.0, 1.0]);
        assert_eq!(course.pom[part(18)], [6.0, 1.0, 1.0]);
        assert_eq!(course.pom[part(23)], [6.0, 1.0, 1.0]);
        assert_eq!(course.pom[part(0)], [6.0, 1.0, 1.0], "before the first row: the last one's");
        assert_eq!(course.mean_pom_c(), 3.0, "the day's mean is that of the held water");
        // drifting cells as a share of the day's last row
        assert_eq!((course.drift[part(6)], course.drift[part(18)]), (2.0, 1.0));
        let (world, _) = base();
        let held = world.held_water();
        let noon = course.water_at(&held, 12 * 3600);
        let night = course.water_at(&held, 20 * 3600);
        assert_eq!(noon.conc[Field::PomC as usize], 0.0);
        assert_eq!(night.conc[Field::PomC as usize], 6.0);
        assert_eq!((noon.drift_c, night.drift_c), (2.0 * held.drift_c, held.drift_c));
        assert_eq!((noon.prey_c, night.prey_c, course.mean_prey_c()), (2.0, 8.0, 5.0), "each hour's mean");
        for f in Field::ALL {
            if !POM.contains(&f) {
                assert_eq!(noon.conc[f as usize], held.conc[f as usize], "{} stays as held", f.name());
            }
        }
        assert_eq!(noon.temp_c, held.temp_c);
        // a log without strains rows: the held drifting cells at all hours
        write_day(&dir, 3, &[chem_row(3 * DAY, 1.0, 0.0), chem_row(3 * DAY + DAY / 2, 1.0, 6.0)]);
        let bare = day_course_of_log(&dir, &clock).unwrap();
        assert!(bare.drift.iter().all(|d| *d == 1.0) && bare.mean_prey_c() == 0.0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// With a course the frag meets the food of the side world's hour: where the day's food
    /// comes at another hour, a frag in its first steps eats nothing of it.
    #[test]
    fn a_frag_meets_the_food_of_its_hour() {
        let (base, mut s) = base();
        let at = site_for(&base, 0, None).unwrap().at;
        let eaten = |s: &Settings| {
            let mut w = base.clone();
            place_at(&mut w, 0, &naive_net(), at).unwrap();
            run_frag(&mut w, at, 12, s);
            w.corals.today.eaten_c
        };
        assert!(eaten(&s) > 0.0, "in the held water the frag eats at once");
        let hour = base.clock.second_of_day(base.step) as usize / 3600;
        let fed_at = |hour: usize| {
            let mut pom = vec![[0.0; 3]; COURSE_PARTS];
            for part in &mut pom[hour * COURSE_PARTS / 24..(hour + 1) * COURSE_PARTS / 24] {
                *part = [0.05, 0.0075, 0.0005];
            }
            DayCourse { pom, drift: vec![0.0; COURSE_PARTS], prey: vec![0.0; COURSE_PARTS] }
        };
        s.course = Some(fed_at((hour + 12) % 24));
        assert_eq!(eaten(&s), 0.0, "the food comes twelve hours later");
        s.course = Some(fed_at(hour));
        assert!(eaten(&s) > 0.0, "the food comes now");
    }

    /// The hatchery's water is that of a tank that is not filling up: nitrate and phosphate may
    /// not rise from the full day before to the last full day by more than the tolerance.
    #[test]
    fn water_that_is_still_filling_up_is_refused() {
        assert!(is_level(1.0, 1.0) && is_level(1.0, 0.5) && is_level(1.0, 1.019));
        assert!(!is_level(1.0, 1.03));
        assert!(is_level(0.0, LEVEL_FLOOR) && !is_level(0.0, 2.0 * LEVEL_FLOOR), "near nothing the floor counts");
        let dir = temp_dir("level");
        let day = |d: u64, level: f64| {
            write_day(&dir, d, &[chem_row(d * DAY, level, 1.0), chem_row(d * DAY + DAY / 2, level, 1.0)])
        };
        day(3, 1.0);
        let why = level_of_log(&dir).unwrap_err();
        assert!(why.contains("fewer than two full tank days"), "{why}");
        day(4, 1.01);
        level_of_log(&dir).unwrap();
        day(4, 1.2);
        let why = level_of_log(&dir).unwrap_err();
        assert!(why.contains("still filling up") && why.contains("No3") && why.contains("--rising-water"), "{why}");
        // a gap between the two days says nothing about one day's rise
        std::fs::remove_file(dir.join("measurements-day-000003.jsonl")).unwrap();
        day(2, 1.2);
        assert!(level_of_log(&dir).unwrap_err().contains("do not follow each other"));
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

    /// A side world with a frag and its crab, the frag's id and place, and the settings.
    fn with_crab() -> (World, u32, (usize, usize), Settings) {
        let (mut w, s) = base();
        let (id, site) = place(&mut w, 0, &naive_net()).unwrap();
        run_frag(&mut w, site, 1, &s);
        (w, id, site, s)
    }

    #[test]
    fn the_side_world_has_one_crab_near_the_frag() {
        let (mut w, _, site, mut s) = with_crab();
        assert_eq!((w.animals.foragers.len(), w.animals.list.len()), (1, 0));
        let f = &w.animals.foragers[0];
        let c = f.crab.as_ref().expect("a crab");
        assert!(!f.a.female && c.learning && c.mind.now == c.genome.start, "a male with the starting network");
        let far = |x: f32, y: f32| (x - site.0 as f32).hypot(y - site.1 as f32);
        assert!(far(f.a.x, f.a.y) < 40.0, "{}", far(f.a.x, f.a.y));
        run_frag(&mut w, site, 5, &s);
        assert_eq!(w.animals.foragers.len(), 1, "a run taken on brings no second");
        let (mut bare, _) = base();
        s.crab = false;
        let (_, site) = place(&mut bare, 0, &naive_net()).unwrap();
        run_frag(&mut bare, site, 1, &s);
        assert!(bare.animals.foragers.is_empty());
    }

    #[test]
    fn its_nip_takes_tissue() {
        use reef_core::animal::crab_net::Opt;
        let (mut w, id, _, s) = with_crab();
        let host = |w: &World| -> f64 {
            w.corals.colonies.iter().find(|c| c.id == id).unwrap().cells.iter().map(|k| k.host_c).sum()
        };
        // beside the frag's first cell, set on nipping whatever its network says
        let (x, y) = w.corals.colonies[0].cells.first().map(|k| (f32::from(k.x) + 0.5, f32::from(k.y) + 0.5)).unwrap();
        let mut alone = w.clone();
        alone.animals.foragers.clear();
        for _ in 0..60 {
            let f = &mut w.animals.foragers[0];
            (f.a.x, f.a.y, f.a.on_face) = (x, y, false);
            let c = f.crab.as_mut().unwrap();
            (c.opt, c.opt_s, c.done, c.hidden) = (Opt::Nip, 0.0, false, false);
            w.step_corals_only(&s.water);
            alone.step_corals_only(&s.water);
        }
        assert!(host(&w) < host(&alone), "{} {}", host(&w), host(&alone));
    }

    #[test]
    fn the_crab_does_not_starve() {
        let (mut w, _, site, s) = with_crab();
        let full = w.animals.foragers[0].a.reserve;
        assert!(full > 0.0);
        let f = &mut w.animals.foragers[0];
        (f.a.reserve, f.a.harm) = (1e-3 * full, 0.9);
        let start = w.inventory();
        run_frag(&mut w, site, 6, &s);
        let a = &w.animals.foragers[0].a;
        assert!(a.reserve > 0.9 * full && a.harm < 0.1, "{} of {full}, harm {}", a.reserve, a.harm);
        assert!(w.drift_since(start) < 1e-12, "what it is given is booked: {}", w.drift_since(start));
    }

    #[test]
    fn the_same_seed_scores_the_same() {
        let (w, s) = base();
        let at = site_for(&w, 0, None).unwrap().at;
        let once = || evaluate(&w, 0, &naive_net(), 60, &s, at);
        assert_eq!(once(), once());
    }

    #[test]
    fn a_dead_colony_scores_nothing() {
        let (mut w, s) = base();
        let (_, site) = place(&mut w, 0, &naive_net()).unwrap();
        for cell in &mut w.corals.colonies[0].cells {
            cell.host_c = 0.0;
            cell.sym_c = 0.0;
        }
        assert_eq!(run_frag(&mut w, site, 12, &s).score, 0.0);
        assert!(!w.corals.colonies[0].alive);
    }

    #[test]
    fn a_frag_scores_its_tissue_its_reserve_and_the_skeleton_it_laid_down() {
        let (base, s) = base();
        for species in [0, 1] {
            let at = site_for(&base, species, None).unwrap().at;
            let Lived { score, did, skeleton_gained, .. } = evaluate(&base, species, &naive_net(), 12, &s, at);
            // 12 steps from midnight: all dark, the polyps where the frag came with them
            assert_eq!((did.ext_lit, did.pulse_lit), (0.0, 0.0));
            assert!(did.ext_dark > 0.0 && did.ext_dark <= 1.0, "{did:?}");
            // the same by hand
            let mut w = base.clone();
            let (_, site) = place(&mut w, species, &naive_net()).unwrap();
            assert_eq!(site, at, "without a tank the frag stands on the first place from the top");
            let before = w.corals.colonies[0].tissue_c() + w.corals.colonies[0].reserve_c;
            let skeleton_before = w.corals.colonies[0].skeleton_mol;
            run_frag(&mut w, site, 12, &s);
            let c = &w.corals.colonies[0];
            let laid = c.skeleton_mol - skeleton_before;
            assert_eq!(skeleton_gained, laid);
            assert_eq!(score, c.tissue_c() + c.reserve_c + laid);
            assert_eq!(laid > 0.0, species == 0, "the stony coral lays down skeleton, the soft one has none");
            assert!(score > 0.0 && score != before, "it lived 12 steps");
            assert_eq!(w.step, 12);
        }
        assert_eq!(base.step, 0, "the base is not changed");
    }

    /// The owner's ruling of 2026-12-07: growth counts. Of two stony frags alike in tissue and
    /// reserve, the one that laid down skeleton scores higher by that skeleton's carbon; the
    /// skeleton a frag was set with counts for nothing; nothing alive scores 0.
    #[test]
    fn the_score_counts_the_skeleton_laid_down() {
        let (base, _) = base();
        let at = site_for(&base, 0, None).unwrap().at;
        let mut w = base.clone();
        place_at(&mut w, 0, &naive_net(), at).unwrap();
        let start = w.corals.colonies[0].skeleton_mol;
        assert!(start > 0.0);
        let soft = w.corals.colonies[0].tissue_c() + w.corals.colonies[0].reserve_c;
        assert_eq!(score(&w, start), (soft, 0.0), "a frag that stopped calcifying: tissue and reserve only");
        w.corals.colonies[0].skeleton_mol += 2e-3;
        let (grown, gained) = score(&w, start);
        assert!((gained - 2e-3).abs() < 1e-15 && (grown - soft - 2e-3).abs() < 1e-15, "{grown} {gained}");
        // skeleton lost counts as none gained, never against the tissue
        w.corals.colonies[0].skeleton_mol = 0.5 * start;
        assert_eq!(score(&w, start), (soft, 0.0));
        w.corals.colonies[0].alive = false;
        assert_eq!(score(&w, start), (0.0, 0.0));
    }

    /// The hatchery breeds for the place the checks set a frag at: in a tank that already
    /// holds the checks' frags, that is where the frag of the species stands, with its current,
    /// not the next free place.
    #[test]
    fn the_tanks_place_is_where_the_checks_set_the_frag() {
        use reef_core::coral::place::CHECK_APART;
        let (empty, _) = base();
        let mut w = empty.clone();
        let mut set = Vec::new();
        for species in [0, 1] {
            let (at, flow) = check_place(&w, species, &set).unwrap();
            place_at(&mut w, species, &naive_net(), at).unwrap();
            set.push(at);
            let tank = Tank::of(&empty, species).unwrap();
            assert_eq!((tank.at, tank.flow_m_s), (at, flow), "species {species}, the tank without corals");
        }
        assert!(set[0].0.abs_diff(set[1].0) + set[0].1.abs_diff(set[1].1) >= CHECK_APART);
        for species in [0, 1] {
            let tank = Tank::of(&w, species).unwrap();
            assert_eq!(tank.at, set[species], "species {species}, the tank with the checks' frags in it");
            assert_eq!(tank.flow_m_s, Tank::of(&empty, species).unwrap().flow_m_s);
        }
        assert_eq!(w.corals.colonies.len(), 2, "the tank itself is not changed");
    }

    /// A tank's polyps stay in the copy the place is found on, as its other animals do: their
    /// colonies are not corals to take out, and the place found keeps off them.
    #[test]
    fn the_tanks_place_is_found_in_a_tank_with_a_polyp() {
        let w = crate::test_world::with_polyp(3);
        let polyp = w.animals.polyps[0].colony;
        assert!(w.corals.colonies.iter().any(|c| c.id == polyp && w.corals.is_anemone(c)));
        let cells: Vec<(usize, usize)> = w.corals.colonies.iter().find(|c| c.id == polyp).unwrap().cells.iter()
            .map(|k| (usize::from(k.x), usize::from(k.y))).collect();
        for species in [0, 1] {
            let tank = Tank::of(&w, species).unwrap();
            assert!(!cells.contains(&tank.at), "species {species}: the place is not the polyp's cell");
        }
        assert_eq!(w.animals.polyps.len(), 1, "the tank itself is not changed");
    }

    /// With a tank the side world has its parameters and its lamp's spectrum, the frag stands
    /// where the current is nearest that of the tank's place, and the lamp is scaled so that
    /// the frag there gets the tank's place's noon light, even where the small tank has no
    /// place as bright.
    #[test]
    fn with_a_tank_the_frag_stands_in_its_current_and_light() {
        let (w, s) = base();
        let noon = NoonLight::of(&w);
        let all = sites(&w, &noon, 1);
        // a "tank" whose place has the current of one of the side world's own, far down the
        // list, and twice the light of the brightest
        let wanted = all[all.len() * 2 / 3];
        let brightest = all.iter().map(|s| s.noon_par).fold(0.0, f64::max);
        let mut tank = Tank::of(&w, 1).unwrap();
        assert!(tank.flow_m_s > 0.0 && tank.noon_par > 0.0, "{tank:?}");
        (tank.flow_m_s, tank.noon_par) = (wanted.flow_m_s, 2.0 * brightest);
        let found = site_for(&w, 1, Some(&tank)).unwrap();
        let far = |s: &Site| (s.flow_m_s / tank.flow_m_s).ln().abs() + (brightest / s.noon_par).ln();
        let best = all.iter().filter(|s| s.flow_m_s > 0.0 && s.noon_par > 0.0).map(far).fold(f64::INFINITY, f64::min);
        assert_eq!(far(&found), best, "near in current, as bright as the side world allows");
        assert!(far(&found) <= far(&wanted));
        tank.params.coral.touch_fade_s *= 2.0;
        let side = side_world_of(s.seed, &s.water, Some(&tank));
        assert_eq!(side.params.coral.touch_fade_s, tank.params.coral.touch_fade_s);
        let there = site_for(&side, 1, Some(&tank)).unwrap();
        assert_eq!((there.at, there.flow_m_s), (found.at, found.flow_m_s), "the lamp moves no frag");
        assert!((there.noon_par / tank.noon_par - 1.0).abs() < 1e-6, "{} against {}", there.noon_par, tank.noon_par);
        // the lamp's channels are scaled together: the spectrum is the tank's
        let scale = side.equip.lamp.channels[0].max_umol / tank.equip.lamp.channels[0].max_umol;
        assert!(scale > 1.0, "{scale}");
        for (a, b) in side.equip.lamp.channels.iter().zip(&tank.equip.lamp.channels) {
            assert!((a.max_umol / b.max_umol / scale - 1.0).abs() < 1e-12);
            assert_eq!(a.spectrum, b.spectrum);
        }
    }

    /// A frag's behaviour is the mean of its patches over the last day, lit and dark apart.
    #[test]
    fn a_frags_behaviour_is_read_lit_and_dark() {
        let (mut w, s) = base();
        // an hour before the lamp's brightest step, for 10 minutes; then at midnight
        let at = site_for(&w, 1, None).unwrap().at;
        let seeded = reef_core::coral::brain::seeded_net(true);
        let dark = evaluate(&w, 1, &seeded, 100, &s, at).did;
        assert_eq!((dark.ext_lit, dark.pulse_lit), (0.0, 0.0));
        assert!(dark.pulse_dark > 0.0, "{dark:?}");
        w.shift_clock(12 * 3600);
        let lit = evaluate(&w, 1, &seeded, 100, &s, at).did;
        assert_eq!((lit.ext_dark, lit.pulse_dark), (0.0, 0.0));
        assert!(lit.ext_lit > 0.0 && lit.pulse_lit > 0.0, "{lit:?}");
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
