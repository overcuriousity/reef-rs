//! The world as format 11 stored it, read only to carry it over to the current format.
//!
//! Format 11 is the tank whose corals' symbionts always carried their full pigment. Format 12
//! adds photoacclimation: every coral cell's `pigment` and the parameters `coral.acclim_days`,
//! `coral.pigment_min` and `coral.excess_set`, and heat dissipation of excess light,
//! `coral.npq_max` (changelog, 2026-12-09, the corals adapt to light). The field order here is the order of the file: do not change it. Types that are
//! stored today as they were then are reused; a type that changes its stored form gets its
//! format 11 copy here. Formats 9 and 10 stored their corals and coral parameters as format
//! 11 did, so `v9` and `v10` use these copies too. Its physics, organic parameters, equipment
//! and events are format 12's (`v12`).

use serde::{Deserialize, Serialize};

use super::v12::{Equipment, Event, Organic, Physics};
use super::v13::SpeciesDef;
use crate::config::{Layer, WorldConfig};
use crate::save::v19::Piece;
use crate::coral::{DayTotals, Occupancy, Stalk, Tip};
use super::v22::Current;
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{N_BANDS, TankClock};
use crate::net::Net;
use super::v21::{LightParams, Registry};
use crate::params::{EquipmentParams, LiveRock,  PlumeParams, Start};
use super::v23::Microbe;
use crate::plume::{Plume, PlumeDay};

/// What the upgrade says it changed, for `reef migrate`.
pub const NOTE: &str = "format 11 upgraded to 12: the corals' symbionts acclimate their pigment to the light (coral.acclim_days, coral.pigment_min, coral.excess_set from the program's defaults), and dissipate excess light as heat (coral.npq_max from the program's defaults); water runs between a colony's branches (coral.canopy_flow from the program's defaults); every coral cell starts with its full pigment, as it had";

/// The coral parameters as format 11 held them.
#[derive(Clone, Serialize, Deserialize)]
pub struct CoralParams {
    pub max_patches: usize,
    pub uptake_share: f64,
    pub touch_fade_s: f64,
    pub light_memory_h: f64,
    pub disturb_loss: f64,
}

impl CoralParams {
    fn upgrade(self) -> super::v12::CoralParams {
        let d = crate::params::Params::default_params().coral;
        super::v12::CoralParams {
            max_patches: self.max_patches,
            uptake_share: self.uptake_share,
            touch_fade_s: self.touch_fade_s,
            light_memory_h: self.light_memory_h,
            disturb_loss: self.disturb_loss,
            acclim_days: d.acclim_days,
            pigment_min: d.pigment_min,
            excess_set: d.excess_set,
            npq_max: d.npq_max,
            canopy_flow: super::v12::CANOPY_FLOW,
        }
    }

    #[cfg(test)]
    pub(crate) fn from_current(c: &crate::params::CoralParams) -> CoralParams {
        CoralParams {
            max_patches: c.max_patches,
            uptake_share: c.uptake_share,
            touch_fade_s: c.touch_fade_s,
            light_memory_h: c.light_memory_h,
            disturb_loss: c.disturb_loss,
        }
    }
}

/// The parameters as format 11 held them.
#[derive(Clone, Serialize, Deserialize)]
pub struct Params {
    pub physics: Physics,
    pub organic: Organic,
    pub microbe: Microbe,
    pub live_rock: LiveRock,
    pub start: Start,
    pub light: LightParams,
    pub equipment: EquipmentParams,
    pub coral: CoralParams,
    pub plume: PlumeParams,
}

impl Params {
    fn upgrade(self) -> super::v12::Params {
        super::v12::Params {
            physics: self.physics,
            organic: self.organic,
            microbe: self.microbe,
            live_rock: self.live_rock,
            start: self.start,
            light: self.light,
            equipment: self.equipment,
            coral: self.coral.upgrade(),
            plume: self.plume,
        }
    }

    #[cfg(test)]
    pub(crate) fn from_current(p: &crate::params::Params) -> Params {
        Params {
            physics: Physics::from_current(&p.physics),
            organic: Organic::from_current(&p.organic),
            microbe: Microbe::from_current(&p.microbe),
            live_rock: p.live_rock.clone(),
            start: p.start.clone(),
            light: LightParams::from_current(&p.light),
            equipment: p.equipment.clone(),
            coral: CoralParams::from_current(&p.coral),
            plume: p.plume.clone(),
        }
    }
}

/// A coral cell as format 11 held it.
#[derive(Clone, Serialize, Deserialize)]
pub struct CoralCell {
    pub x: u16,
    pub y: u16,
    pub host_c: f64,
    pub sym_c: f64,
    pub ext: f32,
    pub touch: f32,
    pub stress: f32,
    pub light_mean: f32,
    pub pulse: f32,
}

impl CoralCell {
    fn upgrade(self) -> crate::coral::CoralCell {
        crate::coral::CoralCell {
            x: self.x,
            y: self.y,
            host_c: self.host_c,
            sym_c: self.sym_c,
            ext: self.ext,
            touch: self.touch,
            stress: self.stress,
            light_mean: self.light_mean,
            pulse: self.pulse,
            pigment: 1.0,
        }
    }

    #[cfg(test)]
    fn from_current(c: &crate::coral::CoralCell) -> CoralCell {
        CoralCell {
            x: c.x,
            y: c.y,
            host_c: c.host_c,
            sym_c: c.sym_c,
            ext: c.ext,
            touch: c.touch,
            stress: c.stress,
            light_mean: c.light_mean,
            pulse: c.pulse,
        }
    }
}

/// A colony as format 11 held it.
#[derive(Clone, Serialize, Deserialize)]
pub struct Colony {
    pub id: u32,
    pub species: u16,
    pub form: u8,
    pub parent: Option<u32>,
    pub born_step: u64,
    pub layer: Layer,
    pub net: Net,
    pub cells: Vec<CoralCell>,
    pub tips: Vec<Tip>,
    pub stalks: Vec<Stalk>,
    pub depth_m: f64,
    pub reserve_c: f64,
    pub skeleton_mol: f64,
    pub alive: bool,
}

impl Colony {
    fn upgrade(self) -> crate::save::v19::Colony {
        crate::save::v19::Colony {
            id: self.id,
            species: self.species,
            form: self.form,
            parent: self.parent,
            born_step: self.born_step,
            layer: self.layer,
            net: self.net,
            cells: self.cells.into_iter().map(CoralCell::upgrade).collect(),
            tips: self.tips,
            stalks: self.stalks,
            depth_m: self.depth_m,
            reserve_c: self.reserve_c,
            skeleton_mol: self.skeleton_mol,
            alive: self.alive,
        }
    }

    #[cfg(test)]
    fn from_current(c: &crate::coral::Colony) -> Colony {
        let c = crate::save::v19::Colony::from_current(c);
        Colony {
            id: c.id,
            species: c.species,
            form: c.form,
            parent: c.parent,
            born_step: c.born_step,
            layer: c.layer,
            net: c.net.clone(),
            cells: c.cells.iter().map(CoralCell::from_current).collect(),
            tips: c.tips.clone(),
            stalks: c.stalks.clone(),
            depth_m: c.depth_m,
            reserve_c: c.reserve_c,
            skeleton_mol: c.skeleton_mol,
            alive: c.alive,
        }
    }
}

/// Every coral of a tank as format 11 held them.
#[derive(Clone, Serialize, Deserialize)]
pub struct Corals {
    pub species: Vec<SpeciesDef>,
    pub colonies: Vec<Colony>,
    pub next_id: u32,
    pub adrift: Vec<Piece>,
    pub occ: [Occupancy; 2],
    pub today: DayTotals,
    pub yesterday: DayTotals,
}

impl Corals {
    fn upgrade(self) -> super::v13::Corals {
        super::v13::Corals {
            species: self.species,
            colonies: self.colonies.into_iter().map(Colony::upgrade).collect(),
            next_id: self.next_id,
            adrift: self.adrift,
            occ: self.occ,
            today: self.today,
            yesterday: self.yesterday,
        }
    }

    #[cfg(test)]
    pub(crate) fn from_current(c: &crate::coral::Corals) -> Corals {
        Corals {
            // (no format before 27 knew an anemone)
            species: c.species.iter().filter(|d| d.plan != crate::coral::species::BodyPlan::Anemone).map(SpeciesDef::from_current).collect(),
            colonies: c.colonies.iter().map(Colony::from_current).collect(),
            next_id: c.next_id,
            adrift: c.adrift.iter().map(Piece::from_current).collect(),
            occ: c.occ.clone(),
            today: c.today,
            yesterday: c.yesterday,
        }
    }
}

/// The world as format 11 stored it: the fields `crate::world::World` saves, in its order.
#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    pub cfg: WorldConfig,
    pub step: u64,
    pub clock: TankClock,
    pub grid: Grid,
    pub front: Grid,
    pub current: Current,
    pub pool: [f64; N_FIELDS],
    pub pore: PoreFields,
    pub temp_c: f64,
    pub volume_factor: f64,
    pub reg: Registry,
    pub equip: Equipment,
    pub ledger: Ledger,
    pub light_profile: Vec<[f32; N_BANDS]>,
    pub params: Params,
    pub growth_c: Vec<f64>,
    pub best_amount: Vec<f64>,
    pub best_slot: Vec<Option<usize>>,
    pub events: Vec<Event>,
    pub corals: Corals,
    pub plumes: bool,
    pub plume: Plume,
    pub plume_day: PlumeDay,
}

impl World {
    /// The tank in format 12: the same tank, its symbionts at full pigment.
    pub fn upgrade(self) -> (super::v12::World, Vec<String>) {
        let world = super::v12::World {
            cfg: self.cfg,
            step: self.step,
            clock: self.clock,
            grid: self.grid,
            front: self.front,
            current: self.current,
            pool: self.pool,
            pore: self.pore,
            temp_c: self.temp_c,
            volume_factor: self.volume_factor,
            reg: self.reg,
            equip: self.equip,
            ledger: self.ledger,
            light_profile: self.light_profile,
            params: self.params.upgrade(),
            growth_c: self.growth_c,
            best_amount: self.best_amount,
            best_slot: self.best_slot,
            events: self.events,
            corals: self.corals.upgrade(),
            plumes: self.plumes,
            plume: self.plume,
            plume_day: self.plume_day,
        };
        (world, vec![NOTE.to_string()])
    }

    /// A current world as format 11 would have stored it, for the tests of the upgrade.
    #[cfg(test)]
    pub fn from_current(w: &crate::world::World) -> World {
        // no format before 14 holds the glass
        let w = &super::v13::without_glass(w.clone());
        World {
            cfg: w.cfg.clone(),
            step: w.step,
            clock: w.clock.clone(),
            grid: w.grid.clone(),
            front: w.front.clone(),
            current: Current::from_current(w.current.clone()),
            pool: w.pool,
            pore: w.pore.clone(),
            temp_c: w.temp_c,
            volume_factor: w.volume_factor,
            reg: Registry::from_current(&w.reg),
            equip: Equipment::from_current(&w.equip),
            ledger: w.ledger,
            light_profile: w.light_profile.clone(),
            params: Params::from_current(&w.params),
            growth_c: w.growth_c.clone(),
            best_amount: w.best_amount.clone(),
            best_slot: w.best_slot.clone(),
            events: w.events.iter().filter_map(Event::from_current).collect(),
            corals: Corals::from_current(&w.corals),
            plumes: w.plumes,
            plume: w.plume.clone(),
            plume_day: w.plume_day.clone(),
        }
    }
}
