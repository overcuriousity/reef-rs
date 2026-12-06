//! Carrying a tank to the current rules and judging whether it settles.

use std::path::Path;

use reef_core::carbonate::solve;
use reef_core::config::STEPS_PER_DAY;
use reef_core::fields::Field;
use reef_core::light::Lamp;
use reef_core::save::{self, SaveError};
use reef_core::{Params, World};

use crate::serve::maintenance;

/// Total ammonia over the last two settle days must stay below this, mol/m³.
const TAN_LIMIT: f64 = 3.0e-3;
/// Nitrite likewise.
const NO2_LIMIT: f64 = 1.0e-3;
const DRIFT_LIMIT: f64 = 1e-9;
/// What the upgrade from format 2 does to a tank's rock; see `World::from_v2`.
const CLEAN_SURFACES: &str = "Rock surfaces start clean: all films, nitrifiers included, were moved to the rock insides. \
     Expect ammonia and nitrite to rise for days to weeks until the surfaces are grown over again from the open water.";
/// What format 4 (stage 2) changed for a tank saved before it.
const STAGE_2_RULES: &str = "no corals yet; cells are 6 mm; the depth is divided into three layers and the front layer \
     has a sand bed; light reaches water in caves; the moonlight follows the moon";

pub struct MigrateOptions {
    pub settle_days: u32,
    pub keep_params: bool,
    pub threads: Option<usize>,
}

/// Water readings of a tank; concentrations in mol/m³.
#[derive(Clone, Debug)]
pub struct Readings {
    pub tan: f64,
    pub no2: f64,
    pub no3: f64,
    pub ph: f64,
    pub strains: usize,
    /// Coral colonies, living or dead.
    pub colonies: usize,
}

#[derive(Clone, Debug)]
pub struct Verdict {
    pub from_version: u32,
    pub settled: bool,
    pub before: Readings,
    pub after: Readings,
    pub drift: f64,
    pub notes: Vec<String>,
}

/// pH on the total scale of the open water.
pub fn ph(world: &World) -> f64 {
    let c = world.conc_pool();
    let p = &world.params.physics;
    solve(c[Field::Dic as usize], c[Field::Alk as usize], c[Field::Ca as usize], world.temp_c, p.salinity, p.rho_sw)
        .ph_total
}

pub fn readings(world: &World) -> Readings {
    let c = world.conc_pool();
    Readings {
        tan: c[Field::Tan as usize],
        no2: c[Field::No2 as usize],
        no3: c[Field::No3 as usize],
        ph: ph(world),
        strains: world.reg.strains.len(),
        colonies: world.corals.colonies.len(),
    }
}

fn load_error(path: &Path, e: SaveError) -> String {
    let name = path.display();
    match e {
        SaveError::UnsupportedVersion(v) if v > save::VERSION => {
            format!("{name}: format {v} is newer than this program's format {}; use a newer reef", save::VERSION)
        }
        SaveError::UnsupportedVersion(v) => {
            format!("{name}: no upgrade from format {v} to format {}", save::VERSION)
        }
        e => format!("{name}: {e}"),
    }
}

/// Carries the tank in `input` to the current format and rules, lets it settle, and writes the
/// result to `out` whether or not it settled. The input file is never changed.
pub fn migrate(input: &Path, out: &Path, opts: MigrateOptions) -> Result<Verdict, String> {
    let steps = opts.settle_days as u64 * STEPS_PER_DAY;
    migrate_steps(input, out, opts, steps)
}

/// `migrate` with the settling run given in steps, `opts.settle_days` whole days of them in a
/// migration; the tests settle a few steps, as days of steps are too long for a unit test. The
/// clock goes back by the time run, and the last two days are judged (all of a shorter run).
fn migrate_steps(input: &Path, out: &Path, opts: MigrateOptions, steps: u64) -> Result<Verdict, String> {
    let mut pool = rayon::ThreadPoolBuilder::new();
    if let Some(n) = opts.threads {
        if n == 0 {
            return Err("--threads must be at least 1".into());
        }
        pool = pool.num_threads(n);
    }
    let pool = pool.build().map_err(|e| format!("cannot start worker threads: {e}"))?;
    if let (Ok(a), Some(name)) = (input.canonicalize(), out.file_name()) {
        let dir = match out.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => ".".into(),
        };
        if dir.canonicalize().is_ok_and(|d| d.join(name) == a) {
            return Err("--out must not be the input file; a migration never changes its input".into());
        }
    }
    let (mut world, from_version, upgrade_notes) = save::load_noted(input).map_err(|e| load_error(input, e))?;
    let mut notes = Vec::new();
    if from_version != save::VERSION {
        notes.push(format!("file format {from_version} upgraded to {}", save::VERSION));
    }
    if from_version == 2 {
        notes.push(CLEAN_SURFACES.into());
    }
    if from_version <= 3 {
        notes.push(STAGE_2_RULES.into());
    }
    notes.extend(upgrade_notes);
    // A tank carries the stock it was made with; the program's may be newer (hatched since).
    let restocked = world.refresh_stock();
    if !restocked.is_empty() {
        notes.push(format!("stock of starter networks replaced by the program's: {}", restocked.join(", ")));
    }
    let before = readings(&world);
    if !opts.keep_params {
        // The lamp is equipment, sized from the parameters when the tank was made. A tank that
        // still has the default lamp of its own parameters gets the default lamp of the new
        // ones; its caps, schedule and moonlight are the key holder's and stay.
        let was = world.params.equipment.surface_par;
        let had_default_lamp = world.equip.lamp == Lamp::default_lamp(was);
        world.replace_params(Params::default_params()).map_err(|e| format!("the current parameters: {e}"))?;
        notes.push("parameters replaced by the current defaults".into());
        // A species' values are parameters too: a tank made before one changed still holds
        // the old value.
        let renewed = world.refresh_species();
        if !renewed.is_empty() {
            notes.push(format!("species values replaced by the program's: {}", renewed.join(", ")));
        }
        let now = world.params.equipment.surface_par;
        if !had_default_lamp {
            notes.push("the lamp is not the default one of the tank's parameters: kept as it is".into());
        } else if now != was {
            world.equip.lamp = Lamp::default_lamp(now);
            notes.push(format!("lamp replaced by the default one: {now} µmol photons at the surface, was {was}"));
        }
    }

    // Settle under the fast-forward rules; the key holder's own settings come back after.
    // They are set directly, not through commands, so no action the key holder never took is
    // recorded.
    let own = maintenance::fast_forward_rules(&mut world);
    let start = world.inventory();
    // The last two tank days, each judged by its mean: [the last day, the day before].
    let mut days = [DayMean::default(); 2];
    pool.install(|| {
        for i in 0..steps {
            maintenance::before_step(&mut world);
            world.step();
            let day = ((steps - 1 - i) / STEPS_PER_DAY) as usize;
            if day < days.len() {
                let c = world.conc_pool();
                days[day].add(c[Field::Tan as usize], c[Field::No2 as usize]);
            }
        }
    });
    let max_tan = days.iter().map(|d| d.mean().0).fold(0.0, f64::max);
    let max_no2 = days.iter().map(|d| d.mean().1).fold(0.0, f64::max);
    maintenance::restore(&mut world, own);
    // As a fast forward does: the clock goes back by the days run, so the tank sits at the
    // input's tank time and the time of day is unchanged.
    world.shift_clock(-(steps as i64) * 86400 / STEPS_PER_DAY as i64);
    notes.push(format!(
        "{} settle days run under the fast-forward rules, not logged; clock moved back {} days",
        opts.settle_days, opts.settle_days
    ));

    let finite = world.check_finite();
    let drift = world.drift_since(start);
    let after = readings(&world);
    let (settled, judged) = judge(finite, drift, after.strains, steps, max_tan, max_no2);
    notes.extend(judged);

    save::save(&world, out).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(Verdict { from_version, settled, before, after, drift, notes })
}

/// The readings of one tank day of the settling run, added up for their mean.
#[derive(Clone, Copy, Default)]
struct DayMean {
    tan: f64,
    no2: f64,
    n: u64,
}

impl DayMean {
    fn add(&mut self, tan: f64, no2: f64) {
        self.tan += tan;
        self.no2 += no2;
        self.n += 1;
    }

    /// Mean ammonia and nitrite of the day; nothing for a day that was not run.
    fn mean(&self) -> (f64, f64) {
        if self.n == 0 { (0.0, 0.0) } else { (self.tan / self.n as f64, self.no2 / self.n as f64) }
    }
}

/// Whether the tank settled, and the reasons it did not, from what the settling run measured.
/// `max_tan` and `max_no2` are the higher of the last two tank days' means: a tank's nitrite
/// swings through the day (the microbes' loop), and a keeper's kit reads once a day.
fn judge(
    finite: Result<(), String>,
    drift: f64,
    strains: usize,
    steps: u64,
    max_tan: f64,
    max_no2: f64,
) -> (bool, Vec<String>) {
    let mut notes = Vec::new();
    if let Err(problem) = finite {
        notes.push(format!("not finite: {problem}"));
    }
    if !(drift < DRIFT_LIMIT) {
        notes.push(format!("matter drifted by {drift:.3e}"));
    }
    if strains == 0 {
        notes.push("no strain is alive".into());
    }
    if steps == 0 {
        notes.push("no settle days were run".into());
    }
    if !(max_tan < TAN_LIMIT) {
        notes.push(format!("ammonia's daily mean reached {:.2} µmol/L in the last two days", max_tan * 1000.0));
    }
    if !(max_no2 < NO2_LIMIT) {
        notes.push(format!("nitrite's daily mean reached {:.2} µmol/L in the last two days", max_no2 * 1000.0));
    }
    (notes.is_empty(), notes)
}

/// The verdict as a before/after table, ending with the plain answer.
pub fn table(v: &Verdict) -> String {
    let row = |name: &str, b: f64, a: f64| format!("{name:<10}{b:>12.2}{a:>12.2}\n");
    let mut s = format!("{:<10}{:>12}{:>12}\n", "", "before", "after");
    s += &row("ammonia", v.before.tan * 1000.0, v.after.tan * 1000.0);
    s += &row("nitrite", v.before.no2 * 1000.0, v.after.no2 * 1000.0);
    s += &row("nitrate", v.before.no3 * 1000.0, v.after.no3 * 1000.0);
    s += &row("pH", v.before.ph, v.after.ph);
    s += &format!("{:<10}{:>12}{:>12}\n", "strains", v.before.strains, v.after.strains);
    s += &format!("{:<10}{:>12}{:>12}\n", "colonies", v.before.colonies, v.after.colonies);
    s += "(ammonia, nitrite, nitrate in µmol/L)\n";
    for n in &v.notes {
        s += &format!("note: {n}\n");
    }
    s += if v.settled {
        "settled: the tank recovered under the current rules\n"
    } else {
        "NOT SETTLED: the tank is lost or still unsettled\n"
    };
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    use reef_core::dynamics::Event;
    use reef_core::load;

    /// Steps settled where a migration settles days: enough to judge, few enough for a unit test.
    const FEW: u64 = 6;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("reef-migrate-unit-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fresh() -> World {
        crate::test_world::small(7, 0)
    }

    /// A tank that is run in: a fresh tank is not, so the ammonia, nitrite and dead material it
    /// starts with are removed, in the water and in the pores.
    fn calm() -> World {
        let mut w = fresh();
        use Field::*;
        for f in [Tan, No2, DomLC, DomLN, DomLP, DomRC, DomRN, DomRP, PomC, PomN, PomP] {
            w.pool[f as usize] = 0.0;
            w.pore.f[f as usize].fill(0.0);
        }
        w
    }

    fn opts(settle_days: u32, keep_params: bool) -> MigrateOptions {
        MigrateOptions { settle_days, keep_params, threads: Some(2) }
    }

    /// Migrates `dir/a.reef` to `dir/b.reef`, settling `FEW` steps.
    fn settle_few(dir: &Path, keep_params: bool) -> Verdict {
        migrate_steps(&dir.join("a.reef"), &dir.join("b.reef"), opts(0, keep_params), FEW).unwrap()
    }

    fn add_ammonia(w: &mut World, mol_m3: f64) {
        let volume = w.volumes().pool_m3;
        w.pool[Field::Tan as usize] += mol_m3 * volume;
    }

    fn commands(w: &mut World) -> Vec<String> {
        w.drain_events()
            .into_iter()
            .filter_map(|e| match e {
                Event::Command { text, .. } => Some(text),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_clock_goes_back_by_the_time_settled() {
        let dir = temp_dir("clock");
        let w = calm();
        save::save(&w, &dir.join("a.reef")).unwrap();
        settle_few(&dir, false);
        let b = load(&dir.join("b.reef")).unwrap();
        assert_eq!(b.step, w.step + FEW);
        // as after a fast forward: the output sits at the input's tank time
        assert_eq!(b.clock.start_unix_s, w.clock.start_unix_s - FEW as i64 * 10);
        let tank_time = |w: &World| w.clock.start_unix_s + w.step as i64 * 10;
        assert_eq!(tank_time(&b), tank_time(&w));
        // whole days, through `migrate`: none here, and the notes say so
        let v = migrate(&dir.join("a.reef"), &dir.join("c.reef"), opts(0, false)).unwrap();
        let c = load(&dir.join("c.reef")).unwrap();
        assert_eq!((c.step, c.clock.start_unix_s), (w.step, w.clock.start_unix_s));
        assert!(!v.settled);
        assert!(v.notes.iter().any(|n| n == "no settle days were run"), "{:?}", v.notes);
        assert!(v.notes.iter().any(|n| n.ends_with("not logged; clock moved back 0 days")), "{:?}", v.notes);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_input_file_is_never_changed() {
        let dir = temp_dir("input");
        save::save(&calm(), &dir.join("a.reef")).unwrap();
        let before = std::fs::read(dir.join("a.reef")).unwrap();
        settle_few(&dir, false);
        assert_eq!(std::fs::read(dir.join("a.reef")).unwrap(), before);
        let e = migrate(&dir.join("a.reef"), &dir.join("a.reef"), opts(1, false)).unwrap_err();
        assert!(e.contains("--out must not be the input file"), "{e}");
        assert_eq!(std::fs::read(dir.join("a.reef")).unwrap(), before);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// `dir/v.reef`: a fresh tank whose header claims format `version`.
    fn with_version(dir: &Path, version: u32) {
        save::save(&fresh(), &dir.join("a.reef")).unwrap();
        let mut bytes = std::fs::read(dir.join("a.reef")).unwrap();
        bytes[8..12].copy_from_slice(&version.to_le_bytes());
        std::fs::write(dir.join("v.reef"), bytes).unwrap();
    }

    #[test]
    fn a_newer_format_is_refused() {
        let dir = temp_dir("newer");
        let newer = save::VERSION + 1;
        with_version(&dir, newer);
        let e = migrate(&dir.join("v.reef"), &dir.join("b.reef"), opts(1, false)).unwrap_err();
        assert!(e.contains(&newer.to_string()) && e.contains(&save::VERSION.to_string()), "{e}");
        assert!(!dir.join("b.reef").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_older_format_without_a_step_is_refused() {
        let dir = temp_dir("older");
        with_version(&dir, 1);
        let e = migrate(&dir.join("v.reef"), &dir.join("b.reef"), opts(1, false)).unwrap_err();
        assert!(e.contains("no upgrade from format 1"), "{e}");
        assert!(!dir.join("b.reef").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A tank whose parameters and lamp are those of the defaults before Plan B2.
    fn under_the_old_lamp() -> World {
        let mut w = calm();
        let mut p = Params::default_params();
        p.equipment.surface_par = 300.0;
        w.replace_params(p).unwrap();
        w.equip.lamp = Lamp::default_lamp(300.0);
        w.equip.lamp_caps[1] = 0.5;
        w
    }

    #[test]
    fn the_default_lamp_follows_the_new_parameters() {
        let dir = temp_dir("lamp");
        let w = under_the_old_lamp();
        save::save(&w, &dir.join("a.reef")).unwrap();
        let v = settle_few(&dir, false);
        let b = load(&dir.join("b.reef")).unwrap();
        let now = Params::default_params().equipment.surface_par;
        assert_eq!(b.equip.lamp, Lamp::default_lamp(now));
        assert_eq!(b.equip.lamp_caps, w.equip.lamp_caps, "the key holder's caps stay");
        assert!(
            v.notes
                .iter()
                .any(|n| n == &format!("lamp replaced by the default one: {now} µmol photons at the surface, was 300")),
            "{:?}",
            v.notes
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn keeping_the_parameters_keeps_the_lamp() {
        let dir = temp_dir("lamp-kept");
        let w = under_the_old_lamp();
        save::save(&w, &dir.join("a.reef")).unwrap();
        let v = settle_few(&dir, true);
        let b = load(&dir.join("b.reef")).unwrap();
        assert_eq!(b.equip.lamp, w.equip.lamp);
        assert_eq!(b.params.equipment.surface_par, 300.0);
        assert!(!v.notes.iter().any(|n| n.contains("lamp")), "{:?}", v.notes);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_lamp_that_is_not_the_default_one_is_kept() {
        let dir = temp_dir("lamp-own");
        let mut w = under_the_old_lamp();
        w.equip.lamp.channels[0].max_umol = 77.0;
        save::save(&w, &dir.join("a.reef")).unwrap();
        let v = settle_few(&dir, false);
        let b = load(&dir.join("b.reef")).unwrap();
        assert_eq!(b.equip.lamp, w.equip.lamp);
        assert!(
            v.notes.iter().any(|n| n == "the lamp is not the default one of the tank's parameters: kept as it is"),
            "{:?}",
            v.notes
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn keep_params_keeps_them() {
        let dir = temp_dir("params");
        let mut w = calm();
        let mut p = Params::default_params();
        p.physics.surface_rock = 7.0;
        w.replace_params(p).unwrap();
        save::save(&w, &dir.join("a.reef")).unwrap();
        settle_few(&dir, true);
        assert_eq!(load(&dir.join("b.reef")).unwrap().params.physics.surface_rock, 7.0);
        settle_few(&dir, false);
        let reset = load(&dir.join("b.reef")).unwrap();
        assert_eq!(reset.params.physics.surface_rock, Params::default_params().physics.surface_rock);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_key_holders_water_changer_and_feeder_are_put_back() {
        let dir = temp_dir("changer");
        let mut w = calm();
        w.equip.changer.every_days = 3.0;
        w.equip.changer.fraction = 0.25;
        w.equip.feeder.times_s = vec![3600];
        let own = w.equip.changer.clone();
        let own_feeder = w.equip.feeder.clone();
        save::save(&w, &dir.join("a.reef")).unwrap();
        settle_few(&dir, false);
        let b = load(&dir.join("b.reef")).unwrap();
        assert_eq!(b.equip.changer, own);
        assert_eq!(b.equip.feeder, own_feeder);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_tank_that_cannot_settle_says_so() {
        let dir = temp_dir("lost");
        let mut w = calm();
        w.reg.strains.clear();
        add_ammonia(&mut w, 1.0);
        save::save(&w, &dir.join("a.reef")).unwrap();
        let v = settle_few(&dir, false);
        assert!(!v.settled);
        let text = table(&v);
        assert!(text.contains("NOT SETTLED"), "{text}");
        assert!(text.contains("note: no strain is alive"), "{text}");
        assert!(text.contains("note: ammonia's daily mean reached"), "{text}");
        assert!(dir.join("b.reef").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_ammonia_excess_alone_is_named() {
        let dir = temp_dir("ammonia");
        let mut w = calm();
        add_ammonia(&mut w, 1.0);
        save::save(&w, &dir.join("a.reef")).unwrap();
        let v = settle_few(&dir, false);
        let text = table(&v);
        assert!(!v.settled, "{text}");
        assert!(text.contains("note: ammonia's daily mean reached"), "{text}");
        assert!(!text.contains("no strain"), "{text}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_output_carries_no_command_the_key_holder_did_not_give() {
        let dir = temp_dir("events");
        save::save(&calm(), &dir.join("a.reef")).unwrap();
        settle_few(&dir, false);
        assert_eq!(commands(&mut load(&dir.join("b.reef")).unwrap()), Vec::<String>::new());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn zero_threads_is_refused_before_the_file_is_read() {
        let dir = temp_dir("threads");
        let opts = MigrateOptions { settle_days: 1, keep_params: false, threads: Some(0) };
        let e = migrate(&dir.join("missing.reef"), &dir.join("b.reef"), opts).unwrap_err();
        assert_eq!(e, "--threads must be at least 1");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_event_pending_in_the_input_survives() {
        let dir = temp_dir("pending");
        let mut w = calm();
        w.apply(reef_core::Command::Feed { grams: 0.1 }).unwrap();
        save::save(&w, &dir.join("a.reef")).unwrap();
        settle_few(&dir, false);
        let texts = commands(&mut load(&dir.join("b.reef")).unwrap());
        assert_eq!(texts.len(), 1, "{texts:?}");
        assert!(texts[0].contains("Feed"), "{texts:?}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_bad_parameter_set_is_an_error_before_anything_is_written() {
        let dir = temp_dir("bad-params");
        let mut w = calm();
        w.params.organic.lysis_pom = 0.5; // the lysis shares no longer sum to 1
        save::save(&w, &dir.join("a.reef")).unwrap();
        let e = migrate(&dir.join("a.reef"), &dir.join("b.reef"), opts(1, true)).unwrap_err();
        assert!(e.contains("organic.lysis_pom"), "{e}");
        assert!(!dir.join("b.reef").exists(), "nothing is written");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn migrating_a_format_3_tank_notes_the_new_rules() {
        let dir = temp_dir("format3");
        let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../worlds/reference-seed7-migrated-day96.reef");
        assert_eq!(
            std::fs::read(&input).unwrap()[8..12],
            3u32.to_le_bytes(),
            "the migrated reference tank is format 3"
        );
        // no settle days: the tank is loaded, upgraded and saved, never stepped
        let v = migrate(&input, &dir.join("b.reef"), opts(0, true)).unwrap();
        let text = table(&v);
        assert!(text.contains("file format 3 upgraded to 7"), "{text}");
        assert!(text.contains("cells of 3 mm merged into cells of 6 mm"), "{text}");
        assert!(text.contains("the tank's depth is now divided"), "{text}");
        assert!(
            text.contains(
                "note: no corals yet; cells are 6 mm; the depth is divided into three layers and the front layer \
                 has a sand bed; light reaches water in caves; the moonlight follows the moon"
            ),
            "{text}"
        );
        assert_eq!((v.before.colonies, v.after.colonies), (0, 0));
        assert!(text.contains("colonies"), "{text}");
        assert!(!text.to_lowercase().contains("rock surfaces start clean"), "{text}");
        let b = load(&dir.join("b.reef")).unwrap();
        assert_eq!((b.grid.w, b.grid.h), (216, 90), "the reference tank on cells of 6 mm");
        // the reference tank ran the default lamp programme: it gets the lunar moonlight
        assert!(!text.contains("lamp schedule was changed"), "{text}");
        assert_eq!(b.equip.moon, reef_core::equipment::default_moonlight());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn migrating_a_format_4_tank_notes_the_species_and_the_stock() {
        let dir = temp_dir("format4");
        std::fs::write(dir.join("a.reef"), save::format_4_file(&calm())).unwrap();
        let v = migrate(&dir.join("a.reef"), &dir.join("b.reef"), opts(0, true)).unwrap();
        let text = table(&v);
        assert_eq!(v.from_version, 4);
        assert!(text.contains("file format 4 upgraded to 7"), "{text}");
        assert!(
            text.contains("note: species values replaced by the program's; the stock of starter networks added"),
            "{text}"
        );
        assert!(
            text.contains("note: format 5 upgraded to 6: the lamp's height, the symbionts' daily loss and the corals' feeding share added"),
            "{text}"
        );
        assert!(!text.contains("no corals yet"), "the stage 2 rules are not new to a format 4 tank: {text}");
        // a current file gets no such note
        save::save(&calm(), &dir.join("c.reef")).unwrap();
        let v = migrate(&dir.join("c.reef"), &dir.join("d.reef"), opts(0, true)).unwrap();
        assert!(!table(&v).contains("species values replaced"), "{}", table(&v));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_migration_brings_the_programs_species_values_unless_the_parameters_are_kept() {
        let dir = temp_dir("species-values");
        let mut w = calm();
        w.corals.species[0].body.pmax *= 2.0;
        save::save(&w, &dir.join("a.reef")).unwrap();
        let v = migrate(&dir.join("a.reef"), &dir.join("b.reef"), opts(0, true)).unwrap();
        assert!(!table(&v).contains("species values replaced"), "{}", table(&v));
        assert_eq!(load(&dir.join("b.reef")).unwrap().corals.species[0], w.corals.species[0]);
        let v = migrate(&dir.join("a.reef"), &dir.join("c.reef"), opts(0, false)).unwrap();
        let name = &w.corals.species[0].name;
        assert!(
            table(&v).contains(&format!("note: species values replaced by the program's: {name}")),
            "{}",
            table(&v)
        );
        assert_eq!(load(&dir.join("c.reef")).unwrap().corals.species, reef_core::coral::species::built_in());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_migration_brings_the_programs_stock() {
        let dir = temp_dir("stock");
        let mut w = calm();
        w.corals.species[0].stock.push(reef_core::coral::brain::naive_net());
        save::save(&w, &dir.join("a.reef")).unwrap();
        let v = migrate(&dir.join("a.reef"), &dir.join("b.reef"), opts(0, true)).unwrap();
        let text = table(&v);
        assert!(
            text.contains("note: stock of starter networks replaced by the program's: pocillopora_damicornis"),
            "{text}"
        );
        let out = save::load(&dir.join("b.reef")).unwrap();
        assert_eq!(out.corals.species[0].stock, reef_core::coral::species::built_in()[0].stock);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn migrating_a_format_2_tank_warns_about_clean_surfaces() {
        let dir = temp_dir("format2");
        let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../worlds/reference-seed7-run-in-day22.reef");
        assert_eq!(std::fs::read(&input).unwrap()[8..12], 2u32.to_le_bytes(), "the saved reference tank is format 2");
        // no settle days, so the tank is loaded and saved, never stepped: the verdict is "not
        // settled", but its notes are what this test reads
        let v = migrate(&input, &dir.join("b.reef"), opts(0, false)).unwrap();
        assert!(!v.settled);
        let text = table(&v);
        assert!(text.contains("file format 2 upgraded to 7"), "{text}");
        assert!(text.to_lowercase().contains("rock surfaces start clean"), "{text}");
        assert!(text.contains("ammonia and nitrite to rise"), "{text}");
        let b = load(&dir.join("b.reef")).unwrap();
        assert!(b.grid.n_slots() > b.grid.n_porous());
        // a current file gets no such note
        save::save(&calm(), &dir.join("c.reef")).unwrap();
        let v = migrate(&dir.join("c.reef"), &dir.join("d.reef"), opts(0, false)).unwrap();
        assert!(!table(&v).to_lowercase().contains("rock surfaces start clean"), "{}", table(&v));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_day_is_judged_by_its_mean_not_its_peak() {
        let mut day = DayMean::default();
        assert_eq!(day.mean(), (0.0, 0.0));
        // a nightly nitrite peak over the limit in a day whose mean is under it
        for no2 in [0.5e-3, 1.2e-3, 0.6e-3, 0.5e-3] {
            day.add(1.0e-4, no2);
        }
        let (tan, no2) = day.mean();
        assert!((tan - 1.0e-4).abs() < 1e-12 && (no2 - 0.7e-3).abs() < 1e-12);
        assert_eq!(judge(Ok(()), 0.0, 3, 10, tan, no2), (true, vec![]));
    }

    fn ok() -> (bool, Vec<String>) {
        judge(Ok(()), 0.0, 3, 10, 1.0e-3, 1.0e-4)
    }

    #[test]
    fn a_quiet_tank_settles() {
        assert_eq!(ok(), (true, vec![]));
    }

    #[test]
    fn drift_over_the_limit_fails() {
        let (settled, notes) = judge(Ok(()), 1e-6, 3, 10, 1.0e-3, 1.0e-4);
        assert!(!settled && notes.len() == 1 && notes[0].contains("drifted"), "{notes:?}");
    }

    #[test]
    fn nan_readings_fail() {
        for (drift, tan, no2) in [(f64::NAN, 0.0, 0.0), (0.0, f64::NAN, 0.0), (0.0, 0.0, f64::NAN)] {
            assert!(!judge(Ok(()), drift, 3, 10, tan, no2).0);
        }
        let (settled, notes) = judge(Err("pool".into()), 0.0, 3, 10, 0.0, 0.0);
        assert!(!settled && notes[0].contains("not finite"), "{notes:?}");
    }

    #[test]
    fn nitrite_over_the_limit_names_nitrite_only() {
        let (settled, notes) = judge(Ok(()), 0.0, 3, 10, 1.0e-3, 2.0e-3);
        assert!(!settled && notes.len() == 1 && notes[0].contains("nitrite"), "{notes:?}");
    }

    #[test]
    fn ammonia_over_the_limit_names_ammonia_only() {
        let (settled, notes) = judge(Ok(()), 0.0, 3, 10, 5.0e-3, 0.0);
        assert!(!settled && notes.len() == 1 && notes[0].contains("ammonia"), "{notes:?}");
    }

    #[test]
    fn zero_steps_fail() {
        let (settled, notes) = judge(Ok(()), 0.0, 3, 0, 0.0, 0.0);
        assert!(!settled && notes.iter().any(|n| n.contains("no settle days")), "{notes:?}");
    }

    #[test]
    fn no_strain_fails() {
        let (settled, notes) = judge(Ok(()), 0.0, 0, 10, 0.0, 0.0);
        assert!(!settled && notes.iter().any(|n| n.contains("no strain")), "{notes:?}");
    }
}
