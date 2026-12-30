//! The world as format 15 stored it, read only to carry it over to the current format.
//!
//! Format 15 is stage 3's tank with two stream turbines (`v14`). Format 16 adds a flag per
//! animal, `on_face`: standing on the rock's front face (animals-alive plan, 2026-12-09). The
//! field order here is the order of the file: do not change it. Types stored today as they were
//! then are reused; the animal, the forager and the list holding them are format 14's copies
//! (`v14::Animals`), which format 15 stored alike.

use serde::{Deserialize, Serialize};

use super::v14::Animals;
use crate::config::WorldConfig;
use crate::save::v19::Corals;
use super::v22::Current;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{LightField, N_BANDS, TankClock};
use crate::plume::{Plume, PlumeDay};
use crate::save::v21::{Params, Registry};

/// What the upgrade says it changed, for `reef migrate`.
pub const NOTE: &str = "format 15 upgraded to 16: every animal stands where it stood, none on the rock's face";

/// The world as format 15 stored it: the fields `crate::world::World` saves, in its order.
#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    pub cfg: WorldConfig,
    pub step: u64,
    pub clock: TankClock,
    pub grid: Grid,
    pub front: Grid,
    pub current: Current,
    #[serde(with = "super::v22::pending_serde")]
    pub pending_flow: Option<crate::hydro::PendingFlow>,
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
    pub animals: Animals,
    pub plumes: bool,
    pub plume: Plume,
    pub plume_day: PlumeDay,
}

impl World {
    /// The tank in format 16: everything as it is, no animal on the rock's face. The light is
    /// not set: `World::from_bytes` rebuilds it.
    pub fn upgrade(self) -> (crate::world::World, Vec<String>) {
        let world = crate::world::World {
            cfg: self.cfg,
            step: self.step,
            clock: self.clock,
            grid: self.grid,
            front: self.front,
            current: self.current.upgrade(),
            pending_flow: self.pending_flow,
            pool: self.pool,
            pore: self.pore,
            temp_c: self.temp_c,
            volume_factor: self.volume_factor,
            reg: self.reg.upgrade(),
            equip: self.equip,
            ledger: self.ledger,
            light: LightField::default(),
            light_front: LightField::default(),
            faces: Default::default(),
            direct: Default::default(),
            light_epoch: 0,
            glass_epoch: 0,
            light_profile: self.light_profile,
            params: self.params.upgrade(),
            growth_c: self.growth_c,
            best_amount: self.best_amount,
            best_slot: self.best_slot,
            events: self.events,
            corals: self.corals.upgrade(),
            animals: self.animals.upgrade(),
            plumes: self.plumes,
            plume: self.plume,
            plume_day: self.plume_day,
            food: Default::default(),
            keeper: None,
            cache: None,
        };
        (world, vec![NOTE.to_string()])
    }

    /// A current tank as format 15 stores it: the animals without `on_face`. `save` writes the
    /// upgrade of format 14 so, and the tests their tanks of format 15.
    pub fn from_world(mut w: crate::world::World) -> World {
        super::v21::drop_shells_into_ledger(&w.animals, &mut w.ledger);
        World {
            cfg: w.cfg,
            step: w.step,
            clock: w.clock,
            grid: w.grid,
            front: w.front,
            current: Current::from_current(w.current),
            pending_flow: w.pending_flow,
            pool: w.pool,
            pore: w.pore,
            temp_c: w.temp_c,
            volume_factor: w.volume_factor,
            reg: Registry::from_current(&w.reg),
            equip: w.equip,
            ledger: w.ledger,
            light_profile: w.light_profile,
            params: Params::from_current(&w.params),
            growth_c: w.growth_c,
            best_amount: w.best_amount,
            best_slot: w.best_slot,
            events: w.events,
            corals: Corals::from_current(&w.corals),
            animals: Animals::from_current(w.animals),
            plumes: w.plumes,
            plume: w.plume,
            plume_day: w.plume_day,
        }
    }
}
