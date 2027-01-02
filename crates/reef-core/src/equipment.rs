//! The tank's equipment, which runs by itself, and the commands a key holder can give.
//!
//! Everything that adds matter to the tank or takes it out is booked in the ledger, so the
//! element inventory stays closed.

use serde::{Deserialize, Serialize};

use crate::config::{DT_S, FINE, HEIGHT_FINE, Layer, WorldConfig};
use crate::fields::{Field, N_FIELDS, Volumes};
use crate::flow::{Pump, default_pumps};
use crate::food::Food;
use crate::grid::Grid;
use crate::inventory::{Ledger, biomass_elements, field_elements};
use crate::light::{Lamp, Moonlight, N_BANDS, Schedule, TankClock, default_schedule, moon_lit};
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
    /// The lamp's moonlight by night, on top of the schedule.
    pub moon: Moonlight,
}

/// A moon lit less than this share gives no moonlight: the lamp is off, and the step skips
/// the light as in any dark night. (About eight hours either side of new moon.)
pub const MOON_DARK_BELOW: f64 = 1.0e-3;

/// The largest level a channel may have as moonlight.
pub const MAX_MOON_LEVEL: f64 = 0.2;

/// The moonlight a new tank's lamp gives: the three blue channels at 2% at full moon, the
/// white and warm channels off, from seven in the evening to six in the morning, following
/// the moon.
pub fn default_moonlight() -> Moonlight {
    Moonlight { lunar: true, levels: vec![0.02, 0.02, 0.02, 0.0, 0.0], start_s: 19 * 3600, end_s: 6 * 3600 }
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
            pumps: default_pumps(grid, &crate::layout::front_bed(grid), cfg, &p.hydro),
            moon: default_moonlight(),
        }
    }

    /// A tank made with the four-channel lamp gains the warm channel (`light::warm_channel`)
    /// switched off everywhere: at level 0 in every point of its programme and in its
    /// moonlight, with no cap, so that the tank's light is unchanged until the keeper gives it
    /// a programme that uses the channel. Any other lamp is left as it is.
    pub fn gain_warm_channel(&mut self, surface_par: f64) {
        if !self.lamp.is_four_channel_default() {
            return;
        }
        self.lamp.channels.push(crate::light::warm_channel(surface_par));
        self.lamp_caps.push(1.0);
        for (_, levels) in &mut self.schedule.points {
            levels.push(0.0);
        }
        self.moon.levels.push(0.0);
    }

    /// The level of every lamp channel at a second of the local day and a real time
    /// (`TankClock::unix_s`): the larger of the scheduled level and, while the moon shines,
    /// the moonlight's level times the moon's lit share (times 1 if it does not follow the
    /// moon); then the cap. A moon lit less than `MOON_DARK_BELOW` gives nothing.
    pub fn lamp_levels(&self, second_of_day: u32, unix_s: i64) -> Vec<f64> {
        let moon = if !self.moon.shines(second_of_day) {
            0.0
        } else if !self.moon.lunar {
            1.0
        } else {
            let lit = moon_lit(unix_s);
            if lit < MOON_DARK_BELOW { 0.0 } else { lit }
        };
        self.schedule
            .levels(second_of_day)
            .iter()
            .zip(&self.lamp_caps)
            .enumerate()
            .map(|(c, (level, cap))| level.max(self.moon.levels.get(c).copied().unwrap_or(0.0) * moon) * cap)
            .collect()
    }

    /// Photon flux per band at the water surface at a second of the local day and a real time.
    pub fn lamp_output(&self, second_of_day: u32, unix_s: i64) -> [f64; N_BANDS] {
        self.lamp.output(&self.lamp_levels(second_of_day, unix_s))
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
    /// The lamp's strength, µmol photons/m²/s at the surface at full power
    /// (`light::LAMP_STRENGTH_MIN` to `LAMP_STRENGTH_MAX`): every channel scaled alike.
    SetLampStrength {
        surface_par: f64,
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
    /// The lamp's moonlight: whether it follows the moon, the level of each channel at full
    /// moon (0 to 0.2), and the seconds of the local day between which it shines.
    SetMoonlight {
        lunar: bool,
        levels: Vec<f64>,
        start_s: u32,
        end_s: u32,
    },
    /// Set a frag of a species (by its name) in one of its colour forms (by its name) at
    /// fine cell (x, y) of a layer: a stony frag's middle, a soft frag's left foot.
    AddCoral {
        species: String,
        form: String,
        brain: BrainChoice,
        layer: Layer,
        x: usize,
        y: usize,
    },
    /// Set a stream turbine's flow, tank volumes an hour (0, off, to `MAX_TURBINE_TURNOVER`):
    /// `turbine` counts the tank's turbines in the order of its pumps (0 the low one on the
    /// right wall, 1 the upper one on the left in a tank of format 15). The water is solved
    /// anew with it.
    SetTurbine {
        turbine: usize,
        turnover_per_h: f64,
    },
    /// Wipe the inside of the front glass clean: its film goes into the open water as
    /// particles; its water stays.
    WipeGlass {},
    /// Take a colony out, living or dead: all it is made of leaves the tank.
    RemoveCoral {
        id: u32,
    },
    /// Brush the corals of a layer within `radius_cells` (1 to 20) fine cells of (x, y).
    Disturb {
        layer: Layer,
        x: usize,
        y: usize,
        radius_cells: u8,
    },
    /// The key holder stands before the front glass at fine cell (x, y), for a minute unless told again
    /// (`animal::keeper`): the fish see someone there.
    Presence {
        x: usize,
        y: usize,
    },
    /// Cut one stalk off a soft colony (the index into its stalks): what the stalk is made of
    /// leaves the tank. Cutting a colony's last stalk takes the colony out.
    CutStalk {
        id: u32,
        stalk: u16,
    },
    /// Buy a forager of a species sold in the shop (by its name): one simulated adult, standing
    /// for its species' `represents` real animals, set at the nearest fine cell within 4 fine
    /// cells of (x, y) where it can stand: a surface of `layer` (`Rock` or `Front`), or with
    /// `glass` (front layer only) the inside of the front glass. `brain` is kept for client
    /// compatibility and ignored; the animal starts with its species' rule dials. Its matter
    /// comes in from outside the tank.
    AddAnimal {
        species: String,
        brain: BrainChoice,
        layer: crate::animal::Layer3,
        glass: bool,
        x: usize,
        y: usize,
    },
    /// Take a forager out of the tank: all it is made of leaves. A swarm animal cannot be
    /// taken out singly.
    RemoveAnimal {
        id: u64,
    },
}

/// The network a new coral frag comes with. For `AddAnimal` the choice is ignored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum BrainChoice {
    /// A coral that has learnt nothing (`coral::brain::naive_net`).
    Naive,
    /// Coral network `n` of the species' stock (from the hatchery, `SpeciesDef::stock`; best
    /// first); refused if the stock holds no such network.
    Stock(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub enum CommandError {
    OutOfRange {
        what: &'static str,
        min: f64,
        max: f64,
    },
    NotFinite {
        what: &'static str,
    },
    BadSchedule(&'static str),
    TooOften {
        what: &'static str,
    },
    /// The tank as it stands does not allow it; the text says why.
    Refused(String),
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CommandError::OutOfRange { what, min, max } => write!(f, "{what} must be between {min} and {max}"),
            CommandError::NotFinite { what } => write!(f, "{what} is not a number"),
            CommandError::BadSchedule(why) => write!(f, "schedule rejected: {why}"),
            CommandError::TooOften { what } => write!(f, "{what} must be 0 (off) or at least one hour (1/24)"),
            CommandError::Refused(why) => write!(f, "refused: {why}"),
        }
    }
}

impl std::error::Error for CommandError {}

/// The most a stream turbine may move, tank volumes an hour. Author's call: twice the most
/// that reef texts give for a tank's whole circulation (about 50, `hydro.turbine_turnover_per_h`),
/// room for a keeper of stony corals without letting a jet run far past what the solve was
/// built for.
pub const MAX_TURBINE_TURNOVER: f64 = 100.0;

/// Whether (x, y) is a fine cell of the tank.
fn in_fine_grid(cfg: &WorldConfig, x: usize, y: usize) -> Result<(), CommandError> {
    check("fine column", x as f64, 0.0, (cfg.length_cells * FINE - 1) as f64, false)?;
    check("fine row", y as f64, 0.0, (HEIGHT_FINE - 1) as f64, false)
}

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
        Command::SetLampStrength { surface_par } => check(
            "lamp strength",
            *surface_par,
            crate::light::LAMP_STRENGTH_MIN,
            crate::light::LAMP_STRENGTH_MAX,
            false,
        ),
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
        Command::SetMoonlight { levels, start_s, end_s, .. } => {
            if levels.len() != n_channels {
                return Err(CommandError::OutOfRange {
                    what: "moonlight levels (one per lamp channel)",
                    min: n_channels as f64,
                    max: n_channels as f64,
                });
            }
            for level in levels {
                check("moonlight level", *level, 0.0, MAX_MOON_LEVEL, false)?;
            }
            check("moonlight start", *start_s as f64, 0.0, 86399.0, false)?;
            check("moonlight end", *end_s as f64, 0.0, 86399.0, false)
        }
        Command::SetTurbine { turnover_per_h, .. } => {
            check("turbine turnover per hour", *turnover_per_h, 0.0, MAX_TURBINE_TURNOVER, false)
        }
        Command::AddCoral { x, y, .. } | Command::Presence { x, y } => in_fine_grid(cfg, *x, *y),
        Command::RemoveCoral { .. } | Command::CutStalk { .. } | Command::WipeGlass {} => Ok(()),
        // (where the animal can stand, and whether the tank takes it, the world says)
        Command::AddAnimal { .. } | Command::RemoveAnimal { .. } => Ok(()),
        Command::Disturb { x, y, radius_cells, .. } => {
            in_fine_grid(cfg, *x, *y)?;
            check("disturbance radius in fine cells", *radius_cells as f64, 1.0, 20.0, false)
        }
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

/// Drops dry food into the tank: one fifth dissolves in the open water, four fifths fall as morsels
/// from the feeding ring (`crate::food`), by the draws of `seed` and `step`.
#[allow(clippy::too_many_arguments)]
pub fn feed(
    grams: f64,
    pool: &mut [f64; N_FIELDS],
    food: &mut Food,
    seed: u64,
    step: u64,
    ledger: &mut Ledger,
    p: &Params,
) {
    let e = &p.equipment;
    let mut whole = [0.0; 3];
    let mut k = 0;
    for (per_gram, particles, dissolved) in [
        (e.food_c, Field::PomC, Field::DomLC),
        (e.food_n, Field::PomN, Field::DomLN),
        (e.food_p, Field::PomP, Field::DomLP),
    ] {
        whole[k] = 0.8 * grams * per_gram;
        ledger.imported.add(field_elements(particles).scaled(whole[k]));
        import(pool, dissolved, 0.2 * grams * per_gram, ledger);
        k += 1;
    }
    food.drop_in(grams, whole, seed, step);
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
        let (lost, lost_si) = strain.take_pool_c(strain.pool_c * fraction);
        ledger.exported.add(biomass_elements().scaled(lost));
        if lost_si > 0.0 {
            ledger.exported.add(field_elements(Field::Opal).scaled(lost_si));
        }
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
    food: &mut Food,
    seed: u64,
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
            feed(equip.feeder.grams, pool, food, seed, step, ledger, p);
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
            let (lost, lost_si) = strain.take_pool_c(strain.pool_c * e.skim_cells * dt_days);
            ledger.exported.add(biomass_elements().scaled(lost));
            if lost_si > 0.0 {
                ledger.exported.add(field_elements(Field::Opal).scaled(lost_si));
            }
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

    /// The equipment of the small test tank, and real times of a full and of a new moon.
    fn moonlit() -> (Equipment, i64, i64) {
        let fx = fixture();
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 1 };
        let equip = Equipment::sized_for(&cfg, &fx.grid, &fx.p);
        let new = crate::light::NEW_MOON_UNIX_S;
        let full = new + (crate::light::SYNODIC_DAYS * 43_200.0) as i64;
        (equip, full, new)
    }

    const H: u32 = 3600;

    #[test]
    fn moonlight_fills_the_night_at_full_moon_and_is_gone_at_new() {
        let (equip, full, new) = moonlit();
        let at_full = equip.lamp_levels(2 * H, full);
        for (got, want) in at_full.iter().zip(&equip.moon.levels) {
            assert!((got - want).abs() < 1e-9, "{at_full:?}");
        }
        assert_eq!(at_full[3], 0.0, "the white channel has no moonlight");
        assert_eq!(at_full[4], 0.0, "nor the warm one");
        assert_eq!(equip.lamp_levels(2 * H, new), vec![0.0; 5]);
        assert_eq!(equip.lamp_output(2 * H, new), [0.0; N_BANDS], "the lamp is off, exactly");
        // a quarter moon gives half
        let quarter = new + (crate::light::SYNODIC_DAYS * 21_600.0) as i64;
        assert!((equip.lamp_levels(2 * H, quarter)[0] - 0.01).abs() < 1e-6);
        // the cap holds for the moonlight too
        let mut capped = equip.clone();
        capped.lamp_caps[0] = 0.5;
        assert!((capped.lamp_levels(2 * H, full)[0] - 0.01).abs() < 1e-9);
    }

    #[test]
    fn a_moon_lit_less_than_a_thousandth_gives_no_light() {
        let (equip, _, new) = moonlit();
        // six hours after new moon the lit share is about 0.0007, twelve hours after 0.0028
        assert_eq!(equip.lamp_levels(2 * H, new + 6 * 3600), vec![0.0; 5]);
        let later = equip.lamp_levels(2 * H, new + 12 * 3600);
        assert!(later[0] > 0.0 && later[0] < 0.02 * 0.004, "{later:?}");
    }

    #[test]
    fn the_day_programme_wins_where_it_is_brighter() {
        let (mut equip, full, _) = moonlit();
        // a moon that is up all day: at noon the programme's full level stands
        equip.moon.start_s = 0;
        equip.moon.end_s = 86_399;
        assert_eq!(equip.lamp_levels(12 * H, full), equip.schedule.levels(12 * H));
        // early in the sunrise ramp the moon is the brighter one on the blue channels
        let dawn = 8 * H + 60;
        let day = equip.schedule.levels(dawn);
        let both = equip.lamp_levels(dawn, full);
        assert!(day[0] < 0.02, "the ramp has only begun: {day:?}");
        assert!((both[0] - 0.02).abs() < 1e-9 && both[3] == day[3], "{both:?}");
    }

    #[test]
    fn outside_its_window_the_moon_adds_nothing() {
        let (mut equip, full, _) = moonlit();
        // the default window is 19 h to 6 h; the programme is dark until 8 h
        assert_eq!(equip.schedule.levels(7 * H), vec![0.0; 5]);
        assert_eq!(equip.lamp_levels(7 * H, full), vec![0.0; 5]);
        assert_eq!(equip.lamp_levels(6 * H, full), vec![0.0; 5]);
        assert!(equip.lamp_levels(6 * H - 1, full)[0] > 0.0);
        assert!(equip.lamp_levels(19 * H, full)[0] > 0.0);
        // a window that does not wrap
        equip.moon.start_s = H;
        equip.moon.end_s = 2 * H;
        assert_eq!(equip.lamp_levels(3 * H, full), vec![0.0; 5]);
        assert!(equip.lamp_levels(H + 1, full)[0] > 0.0);
    }

    #[test]
    fn lunar_off_gives_the_full_level_every_night() {
        let (mut equip, full, new) = moonlit();
        equip.moon.lunar = false;
        assert_eq!(equip.lamp_levels(2 * H, new), equip.moon.levels);
        assert_eq!(equip.lamp_levels(2 * H, full), equip.moon.levels);
    }

    #[test]
    fn the_default_schedule_ends_in_darkness() {
        let s = default_schedule();
        let (last_s, last) = s.points.last().unwrap();
        assert_eq!(*last_s, 19 * H);
        assert_eq!(last, &vec![0.0; 5]);
        for t in [19 * H, 21 * H, 23 * H + 59 * 60, 0, 3 * H] {
            assert_eq!(s.levels(t), vec![0.0; 5], "second {t}");
        }
    }

    #[test]
    fn set_moonlight_is_validated() {
        let mut w = crate::testutil::small_world(2);
        let before = w.equip.moon.clone();
        let events = w.events.len();
        for bad in [
            Command::SetMoonlight { lunar: true, levels: vec![0.3, 0.0, 0.0, 0.0, 0.0], start_s: 0, end_s: 0 },
            Command::SetMoonlight { lunar: true, levels: vec![0.1; 4], start_s: 0, end_s: 0 },
            Command::SetMoonlight { lunar: true, levels: vec![0.1; 6], start_s: 0, end_s: 0 },
            Command::SetMoonlight { lunar: true, levels: vec![0.1; 5], start_s: 86_400, end_s: 0 },
        ] {
            assert!(w.apply(bad.clone()).is_err(), "{bad:?} was accepted");
            assert_eq!(w.equip.moon, before);
            assert_eq!(w.events.len(), events);
        }
        w.apply(Command::SetMoonlight {
            lunar: false,
            levels: vec![0.05, 0.0, 0.0, 0.0, 0.0],
            start_s: 100,
            end_s: 50,
        })
        .unwrap();
        assert_eq!(
            w.equip.moon,
            Moonlight { lunar: false, levels: vec![0.05, 0.0, 0.0, 0.0, 0.0], start_s: 100, end_s: 50 }
        );
        assert_eq!(w.events.len(), events + 1);
    }

    #[test]
    fn command_round_trips_through_json() {
        let all = vec![
            Command::Feed { grams: 1.0 },
            Command::SetMoonlight { lunar: true, levels: vec![0.02, 0.0, 0.1, 0.0], start_s: 68_400, end_s: 21_600 },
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

    #[test]
    fn the_new_commands_round_trip_through_json() {
        let all = vec![
            Command::AddCoral {
                species: "pulsing_xenia".into(),
                form: "cream".into(),
                brain: BrainChoice::Naive,
                layer: Layer::Front,
                x: 31,
                y: 150,
            },
            Command::AddCoral {
                species: "pocillopora_damicornis".into(),
                form: "pink".into(),
                brain: BrainChoice::Stock(4),
                layer: Layer::Rock,
                x: 0,
                y: 0,
            },
            Command::RemoveCoral { id: 3 },
            Command::Disturb { layer: Layer::Rock, x: 12, y: 40, radius_cells: 5 },
            Command::CutStalk { id: 3, stalk: 1 },
        ];
        for c in all {
            let text = serde_json::to_string(&c).unwrap();
            assert_eq!(serde_json::from_str::<Command>(&text).unwrap(), c);
        }
        assert_eq!(
            serde_json::to_string(&Command::Disturb { layer: Layer::Front, x: 1, y: 2, radius_cells: 3 }).unwrap(),
            r#"{"Disturb":{"layer":"Front","x":1,"y":2,"radius_cells":3}}"#
        );
        assert_eq!(serde_json::to_string(&BrainChoice::Naive).unwrap(), r#""Naive""#);
        // the places must lie in the tank's fine grid, the radius between 1 and 20
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 1 };
        assert!(validate(&Command::Presence { x: 149, y: 179 }, &cfg, 4).is_ok());
        assert!(validate(&Command::Presence { x: 150, y: 0 }, &cfg, 4).is_err());
        let disturb = |x, y, radius_cells| Command::Disturb { layer: Layer::Rock, x, y, radius_cells };
        assert!(validate(&disturb(149, 179, 20), &cfg, 4).is_ok());
        assert!(validate(&disturb(150, 0, 1), &cfg, 4).is_err());
        assert!(validate(&disturb(0, 180, 1), &cfg, 4).is_err());
        assert!(validate(&disturb(0, 0, 0), &cfg, 4).is_err());
        assert!(validate(&disturb(0, 0, 21), &cfg, 4).is_err());
        let add = |x, y| Command::AddCoral {
            species: "x".into(),
            form: "y".into(),
            brain: BrainChoice::Naive,
            layer: Layer::Rock,
            x,
            y,
        };
        assert!(validate(&add(149, 179), &cfg, 4).is_ok(), "the species is the tank's to judge");
        assert!(validate(&add(150, 0), &cfg, 4).is_err());
        assert_eq!(CommandError::Refused("no room".into()).to_string(), "refused: no room");
    }

    struct Rig {
        equip: Equipment,
        pool: [f64; N_FIELDS],
        food: Food,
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
            food: Food::default(),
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
            &mut r.food,
            1,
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
        e.add(r.food.elements());
        for s in &r.reg.strains {
            e.add(biomass_elements().scaled(s.pool_c));
            if s.pool_si > 0.0 {
                e.add(field_elements(Field::Opal).scaled(s.pool_si));
            }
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
            Command::SetMoonlight { lunar: true, levels: vec![0.0, 0.0, 0.3, 0.0], start_s: 0, end_s: 0 },
            Command::SetMoonlight { lunar: true, levels: vec![0.1; 3], start_s: 0, end_s: 0 },
            Command::SetMoonlight { lunar: true, levels: vec![0.1; 4], start_s: 86_400, end_s: 0 },
            Command::SetMoonlight { lunar: false, levels: vec![0.1; 4], start_s: 0, end_s: 86_400 },
            Command::SetMoonlight { lunar: false, levels: vec![f64::NAN; 4], start_s: 0, end_s: 0 },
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
            Command::SetMoonlight {
                lunar: false,
                levels: vec![0.2, 0.0, 0.2, 0.0, 0.0],
                start_s: 79_200,
                end_s: 86_399,
            },
            Command::SetFeeder { times_s: vec![], grams: 0.0 },
            Command::SetSchedule(crate::light::default_schedule()),
            Command::SetWaterChanger { every_days: 7.0, fraction: 0.1 },
            Command::SetWaterChanger { every_days: 1.0 / 24.0, fraction: 0.1 },
            Command::SetWaterChanger { every_days: 3.0, fraction: 0.05 },
            Command::SetWaterChanger { every_days: 0.0, fraction: 0.3 },
            Command::SetWaterChanger { every_days: 0.0, fraction: 0.0 },
            Command::SetWaterChanger { every_days: 365.0, fraction: 0.5 },
        ] {
            assert!(validate(&good, &cfg, 5).is_ok(), "{good:?} was rejected");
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
        feed(1.0, &mut r.pool, &mut r.food, 1, 0, &mut r.ledger, &r.p);
        let added = |f: Field| r.pool[f as usize] - initial_pool(&r.vol, &r.p)[f as usize];
        let whole = r.food.elements();
        assert!((whole.c + added(Field::DomLC) - 0.0375).abs() < 1e-15);
        assert!((whole.n + added(Field::DomLN) - 0.0057).abs() < 1e-15);
        assert!((whole.p + added(Field::DomLP) - 0.00032).abs() < 1e-15);
        assert!((whole.c - 0.8 * 0.0375).abs() < 1e-15, "four fifths fall as morsels");
        assert_eq!(added(Field::PomC), 0.0);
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
        assert_eq!(reference.lamp_caps, vec![1.0; 5]);
        assert!(large.doser.max_eq_per_day > reference.doser.max_eq_per_day);
    }

    #[test]
    fn a_four_channel_lamp_gains_the_warm_channel_switched_off() {
        let (mut equip, full, _) = moonlit();
        // the lamp as tanks were made before the warm channel
        equip.lamp.channels.pop();
        equip.lamp_caps.pop();
        equip.moon.levels.pop();
        equip.schedule = Schedule { points: vec![(8 * H, vec![0.0; 4]), (12 * H, vec![1.0, 1.0, 1.0, 0.5])] };
        assert!(equip.lamp.is_four_channel_default());
        let before: Vec<[f64; N_BANDS]> = [2 * H, 10 * H, 12 * H].iter().map(|t| equip.lamp_output(*t, full)).collect();
        equip.gain_warm_channel(500.0);
        assert_eq!(equip.lamp.channels.len(), 5);
        assert_eq!(equip.lamp.channels[4], crate::light::warm_channel(500.0));
        assert_eq!(equip.lamp_caps, vec![1.0; 5]);
        assert_eq!(equip.moon.levels[4], 0.0);
        assert!(equip.schedule.points.iter().all(|(_, l)| l.len() == 5 && l[4] == 0.0));
        let after: Vec<[f64; N_BANDS]> = [2 * H, 10 * H, 12 * H].iter().map(|t| equip.lamp_output(*t, full)).collect();
        assert_eq!(before, after, "the light is unchanged");
        // a second time, or any other lamp, changes nothing
        let once = equip.clone();
        equip.gain_warm_channel(500.0);
        assert_eq!(equip, once);
    }

    #[test]
    fn lamp_follows_schedule_and_caps() {
        let mut r = rig();
        assert_eq!(r.equip.lamp_output(3 * 3600, crate::light::NEW_MOON_UNIX_S), [0.0; crate::light::N_BANDS]);
        let noon: f64 = r.equip.lamp_output(12 * 3600, 0).iter().sum();
        // the four daylight channels' 1000 and the warm channel's 5 % of it
        assert!((noon - 1050.0).abs() < 1e-9, "{noon}");
        r.equip.lamp_caps = vec![0.5; 5];
        let capped: f64 = r.equip.lamp_output(12 * 3600, 0).iter().sum();
        assert!((capped - 525.0).abs() < 1e-9);
    }
}
