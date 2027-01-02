//! Format 22: before the current carried the eddy viscosity of its solve (2026-12-11, swimmers
//! carried by the water).
//!
//! Differences from format 23:
//! - `current::Current` had no `nu_t`: the frozen `Current` here is `{ w, h, v }`. Every older
//!   format stored the same shape, and reads it through this type.
//! - The pending solve (`World::pending_flow`) stored that same `Current` (`pending_serde`).
//!
//! Upgrading format 22 -> 23 solves the tank's water anew (`hydro::solve_flow`), as the upgrade
//! to 15 did, so the current carries its eddy viscosity at once; a pending solve is dropped,
//! the fresh solve standing in for it, and the next day's snapshot is taken as always.

use serde::{Deserialize, Serialize};

use super::v24::Animals;
use crate::config::WorldConfig;
use super::v25::Corals;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{N_BANDS, TankClock};
use super::v23::Params;
use crate::plume::{Plume, PlumeDay};
use crate::strain::Registry;

pub const NOTE: &str = "format 22 upgraded to 23: the current is solved anew and keeps its turbulent eddy viscosity; nothing else changes";

/// The current as formats up to 22 stored it: a vector in m/s for every cell of every slab.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Current {
    pub w: usize,
    pub h: usize,
    pub v: Vec<[f32; 3]>,
}

impl Current {
    /// The program's current, with no eddy viscosity (zero everywhere) until it is solved again.
    pub fn upgrade(self) -> crate::current::Current {
        let n = self.v.len();
        crate::current::Current { w: self.w, h: self.h, v: self.v, nu_t: vec![0.0; n] }
    }

    /// The program's current as formats up to 22 stored it: its eddy viscosity left out.
    pub fn from_current(c: crate::current::Current) -> Current {
        Current { w: c.w, h: c.h, v: c.v }
    }
}

/// The stored form of a pending solve in formats 13 to 22, as `hydro::pending_serde` with the
/// frozen `Current`.
pub mod pending_serde {
    use super::Current;
    use crate::hydro::{PendingFlow, Report};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(p: &Option<PendingFlow>, s: S) -> Result<S::Ok, S::Error> {
        let settled = p
            .as_ref()
            .and_then(|p| p.result.as_ref().map(|(c, r)| (p.apply_at, Current::from_current(c.clone()), r)));
        settled.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<PendingFlow>, D::Error> {
        let settled: Option<(u64, Current, Report)> = Deserialize::deserialize(d)?;
        Ok(settled.map(|(apply_at, c, r)| PendingFlow { apply_at, input: None, result: Some((c.upgrade(), r)) }))
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    pub cfg: WorldConfig,
    pub step: u64,
    pub clock: TankClock,
    pub grid: Grid,
    pub front: Grid,
    pub current: Current,
    #[serde(with = "pending_serde")]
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
    /// The tank as the program holds it, which `save::upgrade_v22_to_v23` writes as format 23:
    /// everything as it is, no solve pending, and its water solved anew, eddy viscosity
    /// included. The light is not set: `World::from_bytes` rebuilds it.
    pub fn upgrade(self) -> (crate::world::World, Vec<String>) {
        let mut world = self.into_world();
        world.pending_flow = None;
        let (current, _, _) = crate::hydro::solve_flow(&world.flow_input(), &world.params.hydro, None);
        world.current = current;
        (world, vec![NOTE.to_string()])
    }

    /// The tank as stored, field for field, its current without eddy viscosity (zero) and its
    /// pending solve kept: what the older formats' upgrades build on.
    pub(crate) fn into_world(self) -> crate::world::World {
        crate::world::World {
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
            reg: self.reg,
            equip: self.equip,
            ledger: self.ledger,
            light: Default::default(),
            light_front: Default::default(),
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
        }
    }

    /// A current tank as format 22 stores it: the current's eddy viscosity left out. The
    /// upgrade from 21 writes its result so, and the tests their tanks of format 22.
    pub fn from_world(w: crate::world::World) -> World {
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
            reg: w.reg,
            equip: w.equip,
            ledger: w.ledger,
            light_profile: w.light_profile,
            params: Params::from_current(&w.params),
            growth_c: w.growth_c,
            best_amount: w.best_amount,
            best_slot: w.best_slot,
            events: w.events,
            corals: Corals::from_current(w.corals),
            animals: Animals::from_current(w.animals),
            plumes: w.plumes,
            plume: w.plume,
            plume_day: w.plume_day,
        }
    }
}
