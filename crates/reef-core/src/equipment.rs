//! The tank's equipment, which runs by itself, and the commands a key holder can give.
//!
//! Everything that adds matter to the tank or takes it out is booked in the ledger, so the
//! element inventory stays closed.

use serde::{Deserialize, Serialize};

use crate::config::{DT_S, WorldConfig};
use crate::fields::{Field, N_FIELDS, Volumes};
use crate::flow::{Pump, default_pumps};
use crate::grid::Grid;
use crate::inventory::{Ledger, biomass_elements, field_elements};
use crate::light::{Lamp, N_BANDS, Schedule, TankClock, default_schedule};
use crate::params::Params;
use crate::pool::{evaporate, initial_pool};
use crate::strain::Registry;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Heater {
    pub target_c: f64,
    pub watts: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Skimmer {
    pub on: bool,
}

/// Holds alkalinity and calcium at their targets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Doser {
    /// eq/m³
    pub alk_target: f64,
    /// mol/m³
    pub ca_target: f64,
    /// The most it adds in a day, of either.
    pub max_eq_per_day: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feeder {
    /// Seconds of the day at which it drops food.
    pub times_s: Vec<u32>,
    /// Dry food per meal.
    pub grams: f64,
}

/// Replaces part of the open water with fresh saltwater at regular intervals.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WaterChanger {
    /// Days between changes; 0 switches it off.
    pub every_days: f64,
    /// Share of the open water replaced each time.
    pub fraction: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Equipment {
    pub lamp: Lamp,
    /// Per channel, a ceiling on the scheduled level (1.0 = as scheduled).
    pub lamp_caps: Vec<f64>,
    pub schedule: Schedule,
    pub heater: Heater,
    pub skimmer: Skimmer,
    pub doser: Doser,
    pub feeder: Feeder,
    pub changer: WaterChanger,
    pub pumps: Vec<Pump>,
}

/// The most food one command or one meal may add, in grams per litre of tank.
const MAX_FEED_G_PER_LITRE: f64 = 0.05;
const DAY_S: f64 = 86400.0;
/// Joules to warm one cubic metre of seawater by one kelvin.
const HEAT_CAPACITY: f64 = 4.0e6;
/// The top-up switches on when the water level falls below this share of full.
const TOP_UP_BELOW: f64 = 0.995;

impl Equipment {
    /// Equipment sized for a tank: heating, feeding and dosing grow with its volume, the lamp
    /// gives every tank the same light per area.
    pub fn sized_for(cfg: &WorldConfig, grid: &Grid, p: &Params) -> Equipment {
        let litres = cfg.gross_litres();
        let lamp = Lamp::default_lamp(p.equipment.surface_par);
        let pool_m3 = crate::fields::full_pool_m3(cfg, grid, crate::layout::front_bed(grid).n_porous());
        Equipment {
            lamp_caps: vec![1.0; lamp.channels.len()],
            lamp,
            schedule: default_schedule(),
            heater: Heater { target_c: p.equipment.temp_target, watts: litres },
            skimmer: Skimmer { on: true },
            doser: Doser {
                alk_target: p.equipment.alk_target,
                ca_target: p.equipment.ca_target,
                max_eq_per_day: 0.5 * pool_m3,
            },
            // A tank without animals is not fed: the feeder is sized but has no meal times.
            feeder: Feeder { times_s: Vec::new(), grams: p.equipment.feed_g_per_100l_day * litres / 200.0 },
            changer: WaterChanger { every_days: p.equipment.change_every_days, fraction: p.equipment.change_fraction },
            pumps: default_pumps(grid),
        }
    }

    /// Photon flux per band at the water surface at a time of day.
    pub fn lamp_output(&self, second_of_day: u32) -> [f64; N_BANDS] {
        let levels: Vec<f64> =
            self.schedule.levels(second_of_day).iter().zip(&self.lamp_caps).map(|(level, cap)| level * cap).collect();
        self.lamp.output(&levels)
    }
}

/// What a key holder can ask for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Command {
    /// Drop food in now.
    Feed {
        grams: f64,
    },
    SetLampLevelCap {
        channel: usize,
        cap: f64,
    },
    SetSchedule(Schedule),
    SetAlkTarget {
        eq_m3: f64,
    },
    SetCaTarget {
        mol_m3: f64,
    },
    SetTempTarget {
        celsius: f64,
    },
    SetFeeder {
        times_s: Vec<u32>,
        grams: f64,
    },
    SetSkimmer {
        on: bool,
    },
    /// Automatic water changes: every so many days (0 for none, else at least an hour), this
    /// share of the water (at most half).
    SetWaterChanger {
        every_days: f64,
        fraction: f64,
    },
    /// Replace this share of the open water with clean saltwater.
    WaterChange {
        fraction: f64,
    },
    SetUtcOffset {
        minutes: i32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum CommandError {
    OutOfRange { what: &'static str, min: f64, max: f64 },
    NotFinite { what: &'static str },
    BadSchedule(&'static str),
    TooOften { what: &'static str },
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CommandError::OutOfRange { what, min, max } => write!(f, "{what} must be between {min} and {max}"),
            CommandError::NotFinite { what } => write!(f, "{what} is not a number"),
            CommandError::BadSchedule(why) => write!(f, "schedule rejected: {why}"),
            CommandError::TooOften { what } => write!(f, "{what} must be 0 (off) or at least one hour (1/24)"),
        }
    }
}

impl std::error::Error for CommandError {}

/// `lo..=hi`, or `lo < v <= hi` when `above` is set.
fn check(what: &'static str, v: f64, lo: f64, hi: f64, above: bool) -> Result<(), CommandError> {
    if !v.is_finite() {
        return Err(CommandError::NotFinite { what });
    }
    let low_ok = if above { v > lo } else { v >= lo };
    if low_ok && v <= hi { Ok(()) } else { Err(CommandError::OutOfRange { what, min: lo, max: hi }) }
}

/// The automatic water changer runs at most once an hour (or not at all, at 0 days) ...
pub const MIN_CHANGE_EVERY_DAYS: f64 = 1.0 / 24.0;
/// ... and replaces at most half of the open water each time.
pub const MAX_CHANGE_FRACTION: f64 = 0.5;

/// The limits on the automatic water changer; also applied to its parameters.
pub fn check_water_changer(every_days: f64, fraction: f64) -> Result<(), CommandError> {
    let what = "days between water changes";
    check(what, every_days, 0.0, 365.0, false)?;
    if every_days != 0.0 && every_days < MIN_CHANGE_EVERY_DAYS {
        return Err(CommandError::TooOften { what });
    }
    check("automatic water change fraction", fraction, 0.0, MAX_CHANGE_FRACTION, false)
}

/// Checks a command against the limits of this tank. A rejected command changes nothing.
pub fn validate(cmd: &Command, cfg: &WorldConfig, n_channels: usize) -> Result<(), CommandError> {
    let max_feed = MAX_FEED_G_PER_LITRE * cfg.gross_litres();
    match cmd {
        Command::Feed { grams } => check("feed grams", *grams, 0.0, max_feed, true),
        Command::SetLampLevelCap { channel, cap } => {
            if *channel >= n_channels {
                return Err(CommandError::OutOfRange { what: "lamp channel", min: 0.0, max: n_channels as f64 - 1.0 });
            }
            check("lamp cap", *cap, 0.0, 1.0, false)
        }
        Command::SetSchedule(schedule) => {
            if schedule.points.is_empty() {
                return Err(CommandError::BadSchedule("it has no points"));
            }
            let mut last: Option<u32> = None;
            for (time, levels) in &schedule.points {
                if *time >= 86400 {
                    return Err(CommandError::BadSchedule("a time is past the end of the day"));
                }
                if last.is_some_and(|t| *time <= t) {
                    return Err(CommandError::BadSchedule("times must increase"));
                }
                last = Some(*time);
                if levels.len() != n_channels {
                    return Err(CommandError::BadSchedule("each point needs one level per lamp channel"));
                }
                if levels.iter().any(|l| !l.is_finite() || !(0.0..=1.0).contains(l)) {
                    return Err(CommandError::BadSchedule("levels must be between 0 and 1"));
                }
            }
            Ok(())
        }
        Command::SetAlkTarget { eq_m3 } => check("alkalinity target", *eq_m3, 1.0, 5.0, false),
        Command::SetCaTarget { mol_m3 } => check("calcium target", *mol_m3, 8.0, 13.0, false),
        Command::SetTempTarget { celsius } => check("temperature target", *celsius, 18.0, 32.0, false),
        Command::SetFeeder { times_s, grams } => {
            check("feeder grams", *grams, 0.0, max_feed, false)?;
            if times_s.len() > 12 {
                return Err(CommandError::OutOfRange { what: "feeder meals per day", min: 0.0, max: 12.0 });
            }
            if times_s.iter().any(|t| *t >= 86400) {
                return Err(CommandError::OutOfRange { what: "feeder time", min: 0.0, max: 86399.0 });
            }
            Ok(())
        }
        Command::SetSkimmer { .. } => Ok(()),
        Command::SetWaterChanger { every_days, fraction } => check_water_changer(*every_days, *fraction),
        Command::WaterChange { fraction } => check("water change fraction", *fraction, 0.0, 1.0, true),
        Command::SetUtcOffset { minutes } => check("UTC offset minutes", *minutes as f64, -720.0, 840.0, false),
    }
}

/// Adds `amount` of a field to the pool and books it as imported.
fn import(pool: &mut [f64; N_FIELDS], f: Field, amount: f64, ledger: &mut Ledger) {
    pool[f as usize] += amount;
    ledger.imported.add(field_elements(f).scaled(amount));
}

/// Removes `share` of a field from the pool and books it as exported.
fn export_share(pool: &mut [f64; N_FIELDS], f: Field, share: f64, ledger: &mut Ledger) {
    let amount = pool[f as usize] * share;
    pool[f as usize] -= amount;
    ledger.exported.add(field_elements(f).scaled(amount));
}

const ORGANIC_DISSOLVED: [Field; 6] =
    [Field::DomLC, Field::DomLN, Field::DomLP, Field::DomRC, Field::DomRN, Field::DomRP];
const PARTICULATE: [Field; 4] = [Field::PomC, Field::PomN, Field::PomP, Field::Opal];

/// Drops dry food into the open water: four fifths as particles, one fifth dissolving.
pub fn feed(grams: f64, pool: &mut [f64; N_FIELDS], ledger: &mut Ledger, p: &Params) {
    let e = &p.equipment;
    for (per_gram, particles, dissolved) in [
        (e.food_c, Field::PomC, Field::DomLC),
        (e.food_n, Field::PomN, Field::DomLN),
        (e.food_p, Field::PomP, Field::DomLP),
    ] {
        import(pool, particles, 0.8 * grams * per_gram, ledger);
        import(pool, dissolved, 0.2 * grams * per_gram, ledger);
    }
}

/// Replaces `fraction` of the open water, and the microbes drifting in it, with `fresh` water.
pub fn water_change(
    fraction: f64,
    pool: &mut [f64; N_FIELDS],
    fresh: &[f64; N_FIELDS],
    reg: &mut Registry,
    ledger: &mut Ledger,
) {
    for f in Field::ALL {
        export_share(pool, f, fraction, ledger);
        import(pool, f, fraction * fresh[f as usize], ledger);
    }
    for strain in &mut reg.strains {
        let lost = strain.pool_c * fraction;
        strain.pool_c -= lost;
        ledger.exported.add(biomass_elements().scaled(lost));
    }
}

/// One step of everything that runs by itself: feeder, water changer, heater, top-up,
/// skimmer and doser.
#[allow(clippy::too_many_arguments)]
pub fn run_devices(
    step: u64,
    clock: &TankClock,
    equip: &Equipment,
    pool: &mut [f64; N_FIELDS],
    reg: &mut Registry,
    temp_c: &mut f64,
    volume_factor: &mut f64,
    vol: &Volumes,
    ledger: &mut Ledger,
    p: &Params,
) {
    let dt_days = DT_S / DAY_S;

    // Feeder: a meal falls in the step during which its time of day passes.
    let now = clock.second_of_day(step) as f64;
    for time in &equip.feeder.times_s {
        let since = (*time as f64 - now).rem_euclid(DAY_S);
        if since < DT_S && equip.feeder.grams > 0.0 {
            feed(equip.feeder.grams, pool, ledger, p);
        }
    }

    // Automatic water change, at the end of every interval.
    let every = (equip.changer.every_days * DAY_S / DT_S).round() as u64;
    if every > 0 && step > 0 && step.is_multiple_of(every) && equip.changer.fraction > 0.0 {
        let fresh = initial_pool(vol, p);
        water_change(equip.changer.fraction, pool, &fresh, reg, ledger);
    }

    // Heat: the tank drifts towards room temperature; the heater works against that.
    *temp_c += (p.physics.room_temp - *temp_c) * DT_S / (p.physics.thermal_tau_h * 3600.0);
    if *temp_c < equip.heater.target_c - 0.2 && vol.pool_m3 > 0.0 {
        *temp_c += equip.heater.watts * DT_S / (HEAT_CAPACITY * vol.pool_m3);
    }

    // Evaporation takes water but nothing dissolved in it; the top-up refills with fresh water.
    evaporate(volume_factor, p);
    if *volume_factor < TOP_UP_BELOW {
        *volume_factor = 1.0;
    }

    // Skimmer: foams out particles, some dissolved organics, and cells drifting in the water.
    if equip.skimmer.on {
        let e = &p.equipment;
        for f in PARTICULATE {
            export_share(pool, f, e.skim_pom * dt_days, ledger);
        }
        for f in ORGANIC_DISSOLVED {
            export_share(pool, f, e.skim_dom * dt_days, ledger);
        }
        for strain in &mut reg.strains {
            let lost = strain.pool_c * e.skim_cells * dt_days;
            strain.pool_c -= lost;
            ledger.exported.add(biomass_elements().scaled(lost));
        }
    }

    // Doser: sodium bicarbonate for alkalinity (one carbon per equivalent), and calcium.
    let most = equip.doser.max_eq_per_day * dt_days;
    let alk_short = equip.doser.alk_target * vol.pool_m3 - pool[Field::Alk as usize];
    if alk_short > 0.0 {
        let dose = alk_short.min(most);
        import(pool, Field::Alk, dose, ledger);
        import(pool, Field::Dic, dose, ledger);
    }
    let ca_short = equip.doser.ca_target * vol.pool_m3 - pool[Field::Ca as usize];
    if ca_short > 0.0 {
        import(pool, Field::Ca, ca_short.min(most), ledger);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::WorldConfig;
    use crate::fields::{Field, Volumes};
    use crate::inventory::{Elements, Ledger, amounts_elements, biomass_elements};
    use crate::layout::generate_layout;
    use crate::light::TankClock;
    use crate::params::Params;
    use crate::pool::initial_pool;
    use crate::strain::{Registry, seed_registry};
    use crate::testutil::fixture;

    #[test]
    fn command_round_trips_through_json() {
        let all = vec![
            Command::Feed { grams: 1.0 },
            Command::SetLampLevelCap { channel: 2, cap: 0.5 },
            Command::SetSchedule(Schedule { points: vec![(0, vec![0.0, 0.5]), (43200, vec![1.0, 0.25])] }),
            Command::SetAlkTarget { eq_m3: 2.5 },
            Command::SetCaTarget { mol_m3: 10.0 },
            Command::SetTempTarget { celsius: 25.5 },
            Command::SetFeeder { times_s: vec![3600, 7200], grams: 0.5 },
            Command::SetSkimmer { on: true },
            Command::SetWaterChanger { every_days: 7.0, fraction: 0.1 },
            Command::WaterChange { fraction: 0.2 },
            Command::SetUtcOffset { minutes: -90 },
        ];
        for c in all {
            let text = serde_json::to_string(&c).unwrap();
            assert_eq!(serde_json::from_str::<Command>(&text).unwrap(), c);
        }
        assert_eq!(serde_json::to_string(&Command::Feed { grams: 1.0 }).unwrap(), r#"{"Feed":{"grams":1.0}}"#);
    }

    struct Rig {
        equip: Equipment,
        pool: [f64; N_FIELDS],
        reg: Registry,
        temp_c: f64,
        level: f64,
        vol: Volumes,
        ledger: Ledger,
        p: Params,
        clock: TankClock,
    }

    fn rig() -> Rig {
        let fx = fixture();
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 1 };
        let equip = Equipment::sized_for(&cfg, &fx.grid, &fx.p);
        let pool = initial_pool(&fx.vol, &fx.p);
        let reg = seed_registry(fx.grid.n_porous(), fx.vol.pool_m3, &fx.p);
        Rig {
            equip,
            pool,
            reg,
            temp_c: 25.0,
            level: 1.0,
            vol: fx.vol,
            ledger: Ledger::default(),
            p: fx.p,
            clock: TankClock { start_unix_s: 0, utc_offset_min: 0 },
        }
    }

    fn run(r: &mut Rig, step: u64) {
        run_devices(
            step,
            &r.clock,
            &r.equip,
            &mut r.pool,
            &mut r.reg,
            &mut r.temp_c,
            &mut r.level,
            &r.vol,
            &mut r.ledger,
            &r.p,
        );
    }

    /// Elements in the pool water plus the strains drifting in it.
    fn in_tank(r: &Rig) -> Elements {
        let mut e = amounts_elements(&r.pool);
        for s in &r.reg.strains {
            e.add(biomass_elements().scaled(s.pool_c));
        }
        e
    }

    fn books_close(before: Elements, r: &Rig) {
        let mut expected = before;
        expected.add(r.ledger.imported);
        expected.add(r.ledger.exported.scaled(-1.0));
        assert!(in_tank(r).rel_diff(expected) < 1e-12, "{:?} vs {:?}", in_tank(r), expected);
    }

    #[test]
    fn absurd_commands_are_rejected() {
        let cfg = WorldConfig::reference(1);
        for bad in [
            Command::Feed { grams: 1.0e6 },
            Command::Feed { grams: -1.0 },
            Command::Feed { grams: 0.0 },
            Command::Feed { grams: f64::NAN },
            Command::Feed { grams: f64::INFINITY },
            Command::WaterChange { fraction: 5.0 },
            Command::WaterChange { fraction: 0.0 },
            Command::WaterChange { fraction: f64::NAN },
            Command::SetAlkTarget { eq_m3: -2.0 },
            Command::SetAlkTarget { eq_m3: 9.0 },
            Command::SetCaTarget { mol_m3: 2.0 },
            Command::SetTempTarget { celsius: 80.0 },
            Command::SetTempTarget { celsius: f64::NAN },
            Command::SetLampLevelCap { channel: 9, cap: 0.5 },
            Command::SetLampLevelCap { channel: 0, cap: 1.5 },
            Command::SetUtcOffset { minutes: 5000 },
            Command::SetFeeder { times_s: vec![90_000], grams: 1.0 },
            Command::SetFeeder { times_s: vec![0; 13], grams: 1.0 },
            Command::SetFeeder { times_s: vec![3600], grams: 1.0e6 },
            Command::SetWaterChanger { every_days: 0.0001, fraction: 1.0 },
            Command::SetWaterChanger { every_days: 0.0001, fraction: 0.1 },
            Command::SetWaterChanger { every_days: 0.04, fraction: 0.1 },
            Command::SetWaterChanger { every_days: 7.0, fraction: 0.51 },
            Command::SetWaterChanger { every_days: -1.0, fraction: 0.1 },
        ] {
            assert!(validate(&bad, &cfg, 4).is_err(), "{bad:?} was accepted");
        }
        for good in [
            Command::Feed { grams: 2.0 },
            Command::WaterChange { fraction: 1.0 },
            Command::SetAlkTarget { eq_m3: 3.0 },
            Command::SetLampLevelCap { channel: 3, cap: 0.0 },
            Command::SetSkimmer { on: false },
            Command::SetUtcOffset { minutes: -300 },
            Command::SetFeeder { times_s: vec![], grams: 0.0 },
            Command::SetSchedule(crate::light::default_schedule()),
            Command::SetWaterChanger { every_days: 7.0, fraction: 0.1 },
            Command::SetWaterChanger { every_days: 1.0 / 24.0, fraction: 0.1 },
            Command::SetWaterChanger { every_days: 3.0, fraction: 0.05 },
            Command::SetWaterChanger { every_days: 0.0, fraction: 0.3 },
            Command::SetWaterChanger { every_days: 0.0, fraction: 0.0 },
            Command::SetWaterChanger { every_days: 365.0, fraction: 0.5 },
        ] {
            assert!(validate(&good, &cfg, 4).is_ok(), "{good:?} was rejected");
        }
    }

    #[test]
    fn feed_limit_scales_with_the_tank() {
        let small = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 1 }; // 45 cm long, 72.9 litres
        assert!(validate(&Command::Feed { grams: 3.6 }, &small, 4).is_ok());
        assert_eq!(
            validate(&Command::Feed { grams: 3.7 }, &small, 4),
            Err(CommandError::OutOfRange { what: "feed grams", min: 0.0, max: 0.05 * small.gross_litres() })
        );
    }

    #[test]
    fn broken_schedules_are_rejected() {
        let cfg = WorldConfig::reference(1);
        let sched = |points: Vec<(u32, Vec<f64>)>| Command::SetSchedule(crate::light::Schedule { points });
        assert!(validate(&sched(vec![]), &cfg, 4).is_err(), "empty");
        assert!(validate(&sched(vec![(10, vec![0.5; 3])]), &cfg, 4).is_err(), "wrong channel count");
        assert!(validate(&sched(vec![(10, vec![0.5; 4]), (5, vec![0.5; 4])]), &cfg, 4).is_err(), "unsorted");
        assert!(validate(&sched(vec![(10, vec![1.5; 4])]), &cfg, 4).is_err(), "level above 1");
        assert!(validate(&sched(vec![(90_000, vec![0.5; 4])]), &cfg, 4).is_err(), "time past midnight");
        assert!(validate(&sched(vec![(10, vec![f64::NAN; 4])]), &cfg, 4).is_err(), "not a number");
    }

    #[test]
    fn feeding_imports_exactly_what_it_adds() {
        let mut r = rig();
        let before = in_tank(&r);
        feed(1.0, &mut r.pool, &mut r.ledger, &r.p);
        let added = |f: Field| r.pool[f as usize] - initial_pool(&r.vol, &r.p)[f as usize];
        assert!((added(Field::PomC) + added(Field::DomLC) - 0.0375).abs() < 1e-15);
        assert!((added(Field::PomN) + added(Field::DomLN) - 0.0057).abs() < 1e-15);
        assert!((added(Field::PomP) + added(Field::DomLP) - 0.00032).abs() < 1e-15);
        assert!((added(Field::PomC) - 0.8 * 0.0375).abs() < 1e-15, "four fifths arrive as particles");
        assert!((r.ledger.imported.c - 0.0375).abs() < 1e-15);
        books_close(before, &r);
    }

    #[test]
    fn half_water_change_halves_nitrate_and_books_both_ways() {
        let mut r = rig();
        r.pool[Field::No3 as usize] = 2.0;
        let before = in_tank(&r);
        let fresh = initial_pool(&r.vol, &r.p);
        let drifting = r.reg.strains[0].pool_c;
        water_change(0.5, &mut r.pool, &fresh, &mut r.reg, &mut r.ledger);
        let half = 1.0 + 0.5 * fresh[Field::No3 as usize];
        assert!((r.pool[Field::No3 as usize] - half).abs() < 1e-12);
        assert!((r.pool[Field::Alk as usize] - fresh[Field::Alk as usize]).abs() < 1e-12, "same water in as out");
        assert!((r.reg.strains[0].pool_c - 0.5 * drifting).abs() < 1e-20, "drifting microbes leave with the water");
        assert!(r.ledger.exported.n > 0.0 && r.ledger.imported.c > 0.0);
        books_close(before, &r);
    }

    #[test]
    fn doser_lifts_alkalinity_with_bicarbonate() {
        let mut r = rig();
        r.pool[Field::Alk as usize] *= 0.5;
        let (alk0, dic0) = (r.pool[Field::Alk as usize], r.pool[Field::Dic as usize]);
        r.equip.feeder.times_s.clear();
        r.equip.skimmer.on = false;
        let before = in_tank(&r);
        for step in 0..8640 {
            run(&mut r, step);
        }
        let (d_alk, d_dic) = (r.pool[Field::Alk as usize] - alk0, r.pool[Field::Dic as usize] - dic0);
        assert!(d_alk > 0.0 && (d_alk - d_dic).abs() < 1e-9, "one carbon per equivalent");
        assert!(d_alk <= r.equip.doser.max_eq_per_day * (1.0 + 1e-9), "{d_alk} in one day");
        books_close(before, &r);
    }

    #[test]
    fn doser_stops_at_its_target() {
        let mut r = rig();
        r.equip.feeder.times_s.clear();
        r.equip.skimmer.on = false;
        let alk0 = r.pool[Field::Alk as usize];
        for step in 0..100 {
            run(&mut r, step);
        }
        assert_eq!(r.pool[Field::Alk as usize], alk0, "water at the target gets nothing");
    }

    #[test]
    fn heater_holds_temperature() {
        let mut r = rig();
        for step in 0..8640 {
            run(&mut r, step);
            assert!((24.7..=25.3).contains(&r.temp_c), "step {step}: {}", r.temp_c);
        }
        r.equip.heater.watts = 0.0;
        for step in 8640..17280 {
            run(&mut r, step);
        }
        assert!(r.temp_c < 24.0, "without a heater the tank cools towards the room");
    }

    #[test]
    fn evaporation_is_topped_up() {
        let mut r = rig();
        let mut lowest: f64 = 1.0;
        for step in 0..3 * 8640 {
            run(&mut r, step);
            lowest = lowest.min(r.level);
            assert!(r.level <= 1.0);
        }
        assert!((0.994..0.996).contains(&lowest), "level fell to {lowest}");
    }

    #[test]
    fn skimmer_exports_organics_and_drifting_cells() {
        let mut r = rig();
        r.equip.feeder.times_s.clear();
        r.pool[Field::PomC as usize] = 1.0;
        r.pool[Field::DomLC as usize] = 1.0;
        r.pool[Field::No3 as usize] = 1.0;
        let cells = r.reg.strains[0].pool_c;
        let before = in_tank(&r);
        for step in 0..8640 {
            run(&mut r, step);
        }
        assert!((r.pool[Field::PomC as usize] - (-0.5f64).exp()).abs() < 1e-3);
        assert!((r.pool[Field::DomLC as usize] - (-0.05f64).exp()).abs() < 1e-3);
        assert_eq!(r.pool[Field::No3 as usize], 1.0, "a skimmer does not remove nitrate");
        assert!((r.reg.strains[0].pool_c / cells - (-0.2f64).exp()).abs() < 1e-3);
        assert!(r.ledger.exported.c > 0.0);
        books_close(before, &r);
        // switched off, it removes nothing
        let mut off = rig();
        off.equip.feeder.times_s.clear();
        off.equip.skimmer.on = false;
        off.pool[Field::PomC as usize] = 1.0;
        run(&mut off, 0);
        assert_eq!(off.pool[Field::PomC as usize], 1.0);
    }

    #[test]
    fn the_water_changer_swaps_a_tenth_every_week() {
        let mut r = rig();
        r.equip.skimmer.on = false;
        assert_eq!(r.equip.changer, WaterChanger { every_days: 7.0, fraction: 0.1 });
        let fresh_no3 = initial_pool(&r.vol, &r.p)[Field::No3 as usize];
        r.pool[Field::No3 as usize] = fresh_no3 + 1.0;
        let extra = |r: &Rig| r.pool[Field::No3 as usize] - fresh_no3;
        for step in 0..7 * 8640 {
            run(&mut r, step);
        }
        assert!((extra(&r) - 1.0).abs() < 1e-9, "nothing before the week is over");
        run(&mut r, 7 * 8640);
        assert!((extra(&r) - 0.9).abs() < 1e-9, "a tenth replaced, got {}", extra(&r));
        r.equip.changer.every_days = 0.0;
        for step in 7 * 8640 + 1..=14 * 8640 {
            run(&mut r, step);
        }
        assert!((extra(&r) - 0.9).abs() < 1e-9, "switched off");
    }

    #[test]
    fn feeder_fires_once_at_each_of_its_times() {
        let mut r = rig();
        r.equip.skimmer.on = false;
        assert!(r.equip.feeder.times_s.is_empty(), "a tank without animals is not fed");
        r.equip.feeder.times_s = vec![9 * 3600, 17 * 3600];
        let grams = r.equip.feeder.grams;
        for step in 0..8640 {
            run(&mut r, step);
        }
        let fed_c = r.ledger.imported.c;
        // the doser also imports carbon, so compare with a run that has no feeder
        let mut quiet = rig();
        quiet.equip.skimmer.on = false;
        quiet.equip.feeder.times_s.clear();
        for step in 0..8640 {
            run(&mut quiet, step);
        }
        let from_food = fed_c - quiet.ledger.imported.c;
        assert!((from_food - 2.0 * grams * 0.0375).abs() < 1e-9, "two meals a day, got {from_food}");
    }

    #[test]
    fn equipment_scales_with_volume() {
        let p = Params::default_params();
        let at = |len: usize| {
            let cfg = WorldConfig { length_cells: len, depth_m: 0.5, seed: 4 };
            let grid = generate_layout(&cfg);
            (Equipment::sized_for(&cfg, &grid, &p), cfg)
        };
        let (reference, cfg) = at(216);
        let (large, _) = at(417);
        let ratio = 417.0 / 216.0;
        assert!((large.heater.watts / reference.heater.watts - ratio).abs() < 1e-9);
        assert!((large.feeder.grams / reference.feeder.grams - ratio).abs() < 1e-9);
        assert!((reference.heater.watts - cfg.gross_litres()).abs() < 1e-9, "one watt per litre");
        assert!((reference.feeder.grams - 0.5 * cfg.gross_litres() / 200.0).abs() < 1e-12);
        assert_eq!(reference.lamp, large.lamp, "the same light per area for every tank");
        assert_eq!(reference.lamp_caps, vec![1.0; 4]);
        assert!(large.doser.max_eq_per_day > reference.doser.max_eq_per_day);
    }

    #[test]
    fn lamp_follows_schedule_and_caps() {
        let mut r = rig();
        assert_eq!(r.equip.lamp_output(3 * 3600), [0.0; crate::light::N_BANDS]);
        let noon: f64 = r.equip.lamp_output(12 * 3600).iter().sum();
        assert!((noon - 300.0).abs() < 1e-9);
        r.equip.lamp_caps = vec![0.5; 4];
        let capped: f64 = r.equip.lamp_output(12 * 3600).iter().sum();
        assert!((capped - 150.0).abs() < 1e-9);
    }
}
