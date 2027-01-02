//! Format 24: before the swarm animals climbed the front glass (2026-12-11, stage 3 patch 3).
//!
//! Differences from format 25:
//! - `animal::Animal` had no `on_glass`: the frozen `Animal` here is the animal as formats 22
//!   to 24 stored it.
//! - `animal::Forager` held the flag itself (`on_glass` between `state` and `blocked`), as only
//!   the foragers climbed the glass: the frozen `Forager` here.
//! - So `animal::Animals` held those (`Animals` here, read by formats 22 to 24).
//! - `params::AnimalParams` had no `amphipods_per_l_rock`: the frozen `AnimalParams` here, and
//!   `Params` holding it (the layout of format 24).
//!
//! Upgrading format 24 -> 25 moves each forager's flag onto its animal (no swarm animal is on
//! the glass), gives the tank the program's amphipod density and puts a few amphipods into its
//! rock (`World::seed_amphipods_share` at `MIGRATED_AMPHIPOD_SHARE` of what a new tank's rock
//! brings, paid from the pores' dead material), which then multiply (owner, 2026-12-11, as the
//! worms of format 23). Nothing else changes.

use serde::{Deserialize, Serialize};

use super::v28::{Pool, all};
use crate::animal::rule::{Dials, RuleState};
use crate::animal::species::SCENT_LEN;
use crate::animal::{AnimalDay, EmptyShell, Layer3};
use crate::save::v27::SpawnWater;
use crate::config::WorldConfig;
use super::v25::Corals;
use crate::current::Current;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{N_BANDS, TankClock};
use super::v13::CoralParams;
use crate::params::{EquipmentParams, Hydro, LightParams, LiveRock, Microbe, Organic, Physics, PlumeParams, Start};
use crate::plume::{Plume, PlumeDay};
use crate::strain::Registry;

pub const NOTE: &str = "format 24 upgraded to 25: the glass flag moves from the snails to every animal, so copepods can climb the front glass too; the parameters gain the amphipods' density (animal.amphipods_per_l_rock) from the program's defaults, and a few amphipods (a hundredth of what new live rock brings) go into the rock, paid from its dead material, to multiply; nothing else changes";

/// The animals' section of the parameters as format 24 stored it: today's without
/// `amphipods_per_l_rock`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnimalParams {
    pub mutation_sigma: f64,
    pub scent_reach_cells: f64,
    pub scent_individual: f64,
    pub copepods_per_l_rock: f64,
    pub worms_per_l_rock: f64,
    pub max_foragers: usize,
}

impl AnimalParams {
    /// The program's section: the amphipod density from the program's parameters.
    pub(crate) fn upgrade(self) -> crate::params::AnimalParams {
        crate::params::AnimalParams {
            mutation_sigma: self.mutation_sigma,
            scent_reach_cells: self.scent_reach_cells,
            scent_individual: self.scent_individual,
            copepods_per_l_rock: self.copepods_per_l_rock,
            worms_per_l_rock: self.worms_per_l_rock,
            amphipods_per_l_rock: crate::params::Params::default_params().animal.amphipods_per_l_rock,
            max_foragers: self.max_foragers,
        }
    }

    pub(crate) fn from_current(a: &crate::params::AnimalParams) -> AnimalParams {
        AnimalParams {
            mutation_sigma: a.mutation_sigma,
            scent_reach_cells: a.scent_reach_cells,
            scent_individual: a.scent_individual,
            copepods_per_l_rock: a.copepods_per_l_rock,
            worms_per_l_rock: a.worms_per_l_rock,
            max_foragers: a.max_foragers,
        }
    }
}

/// The parameters as format 24 stored them.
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
            coral: self.coral.upgrade(),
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
            coral: CoralParams::from_current(&p.coral),
            plume: p.plume.clone(),
            hydro: p.hydro.clone(),
            animal: AnimalParams::from_current(&p.animal),
        }
    }
}

/// The animal as formats 22 to 24 stored it: `animal::Animal` without `on_glass`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Animal {
    pub id: u64,
    pub species: u16,
    pub stage: u8,
    pub layer: Layer3,
    pub x: f32,
    pub y: f32,
    pub heading: f32,
    pub c: f64,
    pub reserve: f64,
    pub age_s: f64,
    pub since_meal_s: f64,
    pub brood_s: f64,
    pub harm: f32,
    pub signature: [f32; SCENT_LEN],
    pub dials: Dials,
    pub on_surface: bool,
    pub on_face: bool,
    pub female: bool,
    pub mated_broods: u8,
}

impl Animal {
    pub(crate) fn upgrade(self, on_glass: bool) -> crate::animal::Animal {
        crate::animal::Animal {
            hiding: Default::default(),
            id: self.id,
            species: self.species,
            stage: self.stage,
            layer: self.layer,
            x: self.x,
            y: self.y,
            heading: self.heading,
            c: self.c,
            reserve: self.reserve,
            age_s: self.age_s,
            since_meal_s: self.since_meal_s,
            brood_s: self.brood_s,
            harm: self.harm,
            signature: self.signature,
            dials: self.dials,
            on_surface: self.on_surface,
            on_face: self.on_face,
            female: self.female,
            mated_broods: self.mated_broods,
            on_glass,
        }
    }

    pub(crate) fn from_current(a: crate::animal::Animal) -> Animal {
        Animal {
            id: a.id,
            species: a.species,
            stage: a.stage,
            layer: a.layer,
            x: a.x,
            y: a.y,
            heading: a.heading,
            c: a.c,
            reserve: a.reserve,
            age_s: a.age_s,
            since_meal_s: a.since_meal_s,
            brood_s: a.brood_s,
            harm: a.harm,
            signature: a.signature,
            dials: a.dials,
            on_surface: a.on_surface,
            on_face: a.on_face,
            female: a.female,
            mated_broods: a.mated_broods,
        }
    }
}

/// The forager as formats 22 to 24 stored it, the glass flag its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Forager {
    pub a: Animal,
    pub state: RuleState,
    pub on_glass: bool,
    pub blocked: bool,
    pub shell_mol: f64,
}

/// Every animal as formats 22 to 24 stored them.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Animals {
    pub list: Vec<Animal>,
    pub foragers: Vec<Forager>,
    pub next_id: u64,
    pub water: SpawnWater,
    pub pools: Vec<Pool>,
    pub shells: Vec<EmptyShell>,
    pub today: AnimalDay,
    pub yesterday: AnimalDay,
}

impl Animals {
    /// The animals as the program holds them: each forager's glass flag on its animal, no swarm
    /// animal on the glass. The species are not set: `World::from_bytes` fills them.
    pub(crate) fn upgrade(self) -> crate::animal::Animals {
        crate::animal::Animals {
            list: self.list.into_iter().map(|a| a.upgrade(false)).collect(),
            foragers: self
                .foragers
                .into_iter()
                .map(|f| crate::animal::Forager {
                    a: f.a.upgrade(f.on_glass),
                    state: f.state,
                    blocked: f.blocked,
                    shell_mol: f.shell_mol,
                    bone_mol: 0.0,
                    crab: None,
                    fish: None,
                    slug: None, prey: Default::default(),
                })
                .collect(),
            next_id: self.next_id,
            water: self.water.upgrade(),
            pools: all(self.pools),
            shells: self.shells,
            today: self.today,
            yesterday: self.yesterday,
            ..Default::default()
        }
    }

    /// Current animals as formats 22 to 24 store them; a swarm animal on the glass is written
    /// as in the front water, where it stands.
    pub(crate) fn from_current(a: crate::animal::Animals) -> Animals {
        Animals {
            list: a.list.into_iter().map(Animal::from_current).collect(),
            foragers: a
                .foragers
                .into_iter()
                .map(|f| Forager {
                    on_glass: f.a.on_glass,
                    a: Animal::from_current(f.a),
                    state: f.state,
                    blocked: f.blocked,
                    shell_mol: f.shell_mol,
                })
                .collect(),
            next_id: a.next_id,
            water: SpawnWater::from_current(a.water),
            pools: all(a.pools),
            shells: a.shells,
            today: a.today,
            yesterday: a.yesterday,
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
    /// The tank as the program holds it, which `save::upgrade_v24_to_v25` writes as format 25:
    /// everything as it is, and a few amphipods in its rock. The light is not set:
    /// `World::from_bytes` rebuilds it, and the species with it.
    pub fn upgrade(self) -> (crate::world::World, Vec<String>) {
        let mut world = self.into_world();
        world.animals.defs = crate::animal::species::built_in_animals();
        world.seed_amphipods_share(crate::world::MIGRATED_AMPHIPOD_SHARE);
        (world, vec![NOTE.to_string()])
    }

    /// The tank as stored, field for field, with the program's amphipod density: what the older
    /// formats' upgrades build on. The light
    /// is not set: `World::from_bytes` rebuilds it, and the species.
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

    /// A current tank as format 24 stores it. The upgrade from 23 writes its result so, and the
    /// tests their tanks of format 24.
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
            corals: Corals::from_current(w.corals),
            animals: Animals::from_current(w.animals),
            plumes: w.plumes,
            plume: w.plume,
            plume_day: w.plume_day,
        }
    }
}
