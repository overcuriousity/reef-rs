//! Format 23: before the bristle worms (2026-12-11, stage 3 patch 3).
//!
//! Differences from format 24:
//! - `params::AnimalParams` had no `worms_per_l_rock`: the frozen `AnimalParams` here is the
//!   section as formats 14 to 23 stored it, and every older format reads it through this type.
//! - So `params::Params` held that section (`Params` here, the layout of formats 22 and 23).
//!
//! Upgrading format 23 -> 24 gives the tank the program's worm density and puts a few bristle
//! worms into its rock and sand (`World::seed_worms_share` at `MIGRATED_WORM_SHARE` of what a
//! new tank's rock brings, owner 2026-12-11), paid from the dead material in the pores as a new
//! tank's are; they multiply from there. No other animal is added.

use serde::{Deserialize, Serialize};

use crate::animal::Animals;
use crate::config::WorldConfig;
use crate::coral::Corals;
use crate::current::Current;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{N_BANDS, TankClock};
use crate::params::{
    CoralParams, EquipmentParams, Hydro, LightParams, LiveRock, Microbe, Organic, Physics, PlumeParams, Start,
};
use crate::plume::{Plume, PlumeDay};
use crate::strain::Registry;
use crate::world::MIGRATED_WORM_SHARE;

pub const NOTE: &str = "format 23 upgraded to 24: the rock and sand get a few bristle worms (Capitella), a hundredth of what a new tank's rock brings, paid from the dead material in the pores; nothing else changes";

/// The animals' section of the parameters as formats 14 to 23 stored it: today's without
/// `worms_per_l_rock`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnimalParams {
    pub mutation_sigma: f64,
    pub scent_reach_cells: f64,
    pub scent_individual: f64,
    pub copepods_per_l_rock: f64,
    pub max_foragers: usize,
}

impl AnimalParams {
    /// The program's section: the worm density from the program's parameters.
    pub(crate) fn upgrade(self) -> crate::params::AnimalParams {
        crate::params::AnimalParams {
            mutation_sigma: self.mutation_sigma,
            scent_reach_cells: self.scent_reach_cells,
            scent_individual: self.scent_individual,
            copepods_per_l_rock: self.copepods_per_l_rock,
            worms_per_l_rock: crate::params::Params::default_params().animal.worms_per_l_rock,
            max_foragers: self.max_foragers,
        }
    }

    pub(crate) fn from_current(a: &crate::params::AnimalParams) -> AnimalParams {
        AnimalParams {
            mutation_sigma: a.mutation_sigma,
            scent_reach_cells: a.scent_reach_cells,
            scent_individual: a.scent_individual,
            copepods_per_l_rock: a.copepods_per_l_rock,
            max_foragers: a.max_foragers,
        }
    }
}

/// The parameters as formats 22 and 23 stored them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    pub hydro: Hydro,
    pub animal: AnimalParams,
}

impl Params {
    pub(crate) fn upgrade(self) -> crate::params::Params {
        crate::params::Params {
            physics: self.physics,
            organic: self.organic,
            microbe: self.microbe,
            live_rock: self.live_rock,
            start: self.start,
            light: self.light,
            equipment: self.equipment,
            coral: self.coral,
            plume: self.plume,
            hydro: self.hydro,
            animal: self.animal.upgrade(),
        }
    }

    pub(crate) fn from_current(p: &crate::params::Params) -> Params {
        Params {
            physics: p.physics.clone(),
            organic: p.organic.clone(),
            microbe: p.microbe.clone(),
            live_rock: p.live_rock.clone(),
            start: p.start.clone(),
            light: p.light.clone(),
            equipment: p.equipment.clone(),
            coral: p.coral.clone(),
            plume: p.plume.clone(),
            hydro: p.hydro.clone(),
            animal: AnimalParams::from_current(&p.animal),
        }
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
    #[serde(with = "crate::hydro::pending_serde")]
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
    /// The tank as the program holds it, which `save::upgrade_v23_to_v24` writes as format 24:
    /// everything as it is, and a few bristle worms in its rock and sand. The light is not set:
    /// `World::from_bytes` rebuilds it, and the worms' species with it.
    pub fn upgrade(self) -> (crate::world::World, Vec<String>) {
        let mut world = self.into_world();
        world.animals.defs = crate::animal::species::built_in_animals();
        world.seed_worms_share(MIGRATED_WORM_SHARE);
        (world, vec![NOTE.to_string()])
    }

    /// The tank as stored, field for field, with the program's worm density: what the older
    /// formats' upgrades build on.
    pub(crate) fn into_world(self) -> crate::world::World {
        crate::world::World {
            cfg: self.cfg,
            step: self.step,
            clock: self.clock,
            grid: self.grid,
            front: self.front,
            current: self.current,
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
            corals: self.corals,
            animals: self.animals,
            plumes: self.plumes,
            plume: self.plume,
            plume_day: self.plume_day,
            cache: None,
        }
    }

    /// A current tank as format 23 stores it: its worm density left out. The upgrade from 22
    /// writes its result so, and the tests their tanks of format 23.
    pub fn from_world(w: crate::world::World) -> World {
        World {
            cfg: w.cfg,
            step: w.step,
            clock: w.clock,
            grid: w.grid,
            front: w.front,
            current: w.current,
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
            corals: w.corals,
            animals: w.animals,
            plumes: w.plumes,
            plume: w.plume,
            plume_day: w.plume_day,
        }
    }
}
