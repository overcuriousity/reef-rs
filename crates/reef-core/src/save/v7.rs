//! The world as format 7 stored it, read only to carry it over to the current format.
//!
//! Format 7 is the tank before the completion of stage 2: a flat current kept as a speed per
//! cell of the slice, recomputed at the end of a day in which a coral's shape changed. Format
//! 8 holds the current in three dimensions, computed once (`crate::current`). The field
//! order here is the order of the file: do not change it. Types that are stored today as they
//! were then are reused; a type that changes its stored form gets its format 7 copy here.

use serde::{Deserialize, Serialize};

use crate::config::WorldConfig;
use crate::coral::species::SpeciesDef;
use crate::coral::{Colony, DayTotals, Occupancy};
use crate::current::compute_current;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{LightField, N_BANDS, TankClock};
use crate::params::Params;
use crate::strain::Registry;

/// What the upgrade says it changed, for `reef migrate`.
pub const NOTE: &str = "format 7 upgraded to 8: the current computed in three dimensions, once";

/// The flat current of format 7: the speed in m/s of every cell of the slice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flow {
    pub speed: Vec<f32>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Corals {
    pub species: Vec<SpeciesDef>,
    pub colonies: Vec<Colony>,
    pub next_id: u32,
    pub flow_stale: bool,
    pub occ: [Occupancy; 2],
    pub today: DayTotals,
    pub yesterday: DayTotals,
}

/// The saved fields of a format 7 world, in the file's order (the light, the current's
/// direction and the cache were never saved).
#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    pub cfg: WorldConfig,
    pub step: u64,
    pub clock: TankClock,
    pub grid: Grid,
    pub front: Grid,
    pub flow: Flow,
    pub pool: [f64; N_FIELDS],
    pub pore: PoreFields,
    pub temp_c: f64,
    pub volume_factor: f64,
    pub reg: Registry,
    pub equip: Equipment,
    pub ledger: Ledger,
    pub light_profile: Vec<[f32; N_BANDS]>,
    pub params: Params,
    pub(crate) growth_c: Vec<f64>,
    pub(crate) best_amount: Vec<f64>,
    pub(crate) best_slot: Vec<Option<usize>>,
    pub(crate) events: Vec<Event>,
    pub corals: Corals,
}

impl World {
    /// What must hold before the upgrade can compute on the tank: grids that fit their own
    /// size and each other.
    pub(crate) fn check(&self) -> Result<(), String> {
        self.grid.check()?;
        self.front.check()?;
        if self.front.w != self.grid.w || self.front.h != self.grid.h {
            return Err("the front layer's grid is not the slice's size".into());
        }
        if !(self.cfg.depth_m.is_finite() && self.cfg.depth_m > 0.0) {
            return Err("the tank's depth is not a positive number".into());
        }
        if self.equip.pumps.iter().any(|p| p.x >= self.grid.w || p.y >= self.grid.h) {
            return Err("a pump stands outside the tank".into());
        }
        Ok(())
    }

    /// The tank in the current format: everything as it is, and the current computed from
    /// rock and sand alone. The light is not set: `World::from_bytes` rebuilds it from the row
    /// profile.
    pub(crate) fn upgrade(self) -> crate::world::World {
        let ph = &self.params.physics;
        let current =
            compute_current(&self.grid, &self.front, self.cfg.depth_m, &self.equip.pumps, ph.return_flow, ph.mean_flow);
        let c = self.corals;
        crate::world::World {
            cfg: self.cfg,
            step: self.step,
            clock: self.clock,
            grid: self.grid,
            front: self.front,
            current,
            pool: self.pool,
            pore: self.pore,
            temp_c: self.temp_c,
            volume_factor: self.volume_factor,
            reg: self.reg,
            equip: self.equip,
            ledger: self.ledger,
            light: LightField::default(),
            light_front: LightField::default(),
            light_profile: self.light_profile,
            params: self.params,
            growth_c: self.growth_c,
            best_amount: self.best_amount,
            best_slot: self.best_slot,
            events: self.events,
            corals: crate::coral::Corals {
                species: c.species,
                colonies: c.colonies,
                next_id: c.next_id,
                occ: c.occ,
                today: c.today,
                yesterday: c.yesterday,
            },
            cache: None,
        }
    }

    /// A current tank as format 7 stored it, for tests of the upgrade: the flat speeds are
    /// left at nothing (the upgrade does not read them) and no shape counts as changed.
    #[cfg(test)]
    pub(crate) fn from_current(w: &crate::world::World) -> World {
        World {
            cfg: w.cfg.clone(),
            step: w.step,
            clock: w.clock.clone(),
            grid: w.grid.clone(),
            front: w.front.clone(),
            flow: Flow { speed: vec![0.0; w.grid.w * w.grid.h] },
            pool: w.pool,
            pore: w.pore.clone(),
            temp_c: w.temp_c,
            volume_factor: w.volume_factor,
            reg: w.reg.clone(),
            equip: w.equip.clone(),
            ledger: w.ledger,
            light_profile: w.light_profile.clone(),
            params: w.params.clone(),
            growth_c: w.growth_c.clone(),
            best_amount: w.best_amount.clone(),
            best_slot: w.best_slot.clone(),
            events: w.events.clone(),
            corals: Corals {
                species: w.corals.species.clone(),
                colonies: w.corals.colonies.clone(),
                next_id: w.corals.next_id,
                flow_stale: false,
                occ: w.corals.occ.clone(),
                today: w.corals.today,
                yesterday: w.corals.yesterday,
            },
        }
    }
}
