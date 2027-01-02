//! Format 29: before the nudibranch Berghia (2026-12-30, design 2026-12-30-berghia-design.md).
//!
//! Differences from format 30: `Forager` had no `slug`, `Animals` no `nursery`.
//!
//! Upgrading format 29 -> 30 changes nothing in the tank.

use serde::{Deserialize, Serialize};

use crate::animal::crab::CrabState;
use crate::animal::polyp::Polyp;
use crate::animal::pool::Pool;
use crate::animal::rule::RuleState;
use crate::animal::{Animal, AnimalDay, EmptyShell, SpawnWater};
use crate::config::WorldConfig;
use crate::coral::Corals;
use crate::current::Current;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::food::Food;
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{N_BANDS, TankClock};
use crate::params::Params;
use crate::plume::{Plume, PlumeDay};
use crate::strain::Registry;

use super::v30::FishState;

pub const NOTE: &str = "format 29 upgraded to 30: the program knows the nudibranch Berghia; nothing in the tank changes";

/// A forager as format 29 stored it: today's without a slug's state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Forager {
    pub a: Animal,
    pub state: RuleState,
    pub blocked: bool,
    pub shell_mol: f64,
    pub crab: Option<Box<CrabState>>,
    pub fish: Option<Box<FishState>>,
}

/// Every animal as format 29 stored them: today's with the frozen foragers.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Animals {
    pub list: Vec<Animal>,
    pub foragers: Vec<Forager>,
    pub next_id: u64,
    pub water: SpawnWater,
    pub pools: Vec<Pool>,
    pub shells: Vec<EmptyShell>,
    pub polyps: Vec<Polyp>,
    pub today: AnimalDay,
    pub yesterday: AnimalDay,
}

impl Animals {
    /// The animals as the program holds them. The species are not set: `World::from_bytes`
    /// fills them.
    fn upgrade(self) -> crate::animal::Animals {
        let forager = |f: Forager| crate::animal::Forager {
            a: f.a,
            state: f.state,
            blocked: f.blocked,
            shell_mol: f.shell_mol,
            bone_mol: 0.0,
            crab: f.crab,
            fish: f.fish.map(|c| Box::new((*c).into())),
            slug: None, prey: Default::default(),
        };
        crate::animal::Animals {
            list: self.list,
            foragers: self.foragers.into_iter().map(forager).collect(),
            next_id: self.next_id,
            water: self.water,
            pools: self.pools,
            shells: self.shells,
            polyps: self.polyps,
            today: self.today,
            yesterday: self.yesterday,
            ..Default::default()
        }
    }

    fn from_current(a: crate::animal::Animals) -> Animals {
        let forager = |f: crate::animal::Forager| Forager { a: f.a, state: f.state, blocked: f.blocked, shell_mol: f.shell_mol, crab: f.crab, fish: f.fish.map(|c| Box::new((*c).into())) };
        Animals {
            list: a.list,
            foragers: a.foragers.into_iter().filter(|f| f.slug.is_none()).map(forager).collect(),
            next_id: a.next_id,
            water: a.water,
            pools: a.pools,
            shells: a.shells,
            polyps: a.polyps,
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
    pub food: Food,
}

impl World {
    /// The tank as stored, field for field.
    pub fn into_world(self) -> crate::world::World {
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
            params: self.params,
            growth_c: self.growth_c,
            best_amount: self.best_amount,
            best_slot: self.best_slot,
            events: self.events,
            corals: self.corals,
            animals: self.animals.upgrade(),
            plumes: self.plumes,
            plume: self.plume,
            plume_day: self.plume_day,
            food: self.food,
            keeper: None,
            cache: None,
        }
    }

    /// A current tank as format 29 stores it, without its slugs. The upgrade from 28 writes its result
    /// so, and the tests their tanks of format 29.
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
            params: w.params,
            growth_c: w.growth_c,
            best_amount: w.best_amount,
            best_slot: w.best_slot,
            events: w.events,
            corals: w.corals,
            animals: Animals::from_current(w.animals),
            plumes: w.plumes,
            plume: w.plume,
            plume_day: w.plume_day,
            food: w.food,
        }
    }
}
