//! Format 28: before the royal gramma (2026-12-28, stage 4, design
//! 2026-12-27-stage4-royal-gramma-design.md).
//!
//! Differences from format 29:
//! - `World` had no `food`: meals went into the open water at once.
//! - `Forager` had no `fish`.
//!
//! Upgrading format 28 -> 29 hangs up the feeding ring (`food::ring_place`) and changes nothing else.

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
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{N_BANDS, TankClock};
use crate::params::Params;
use crate::plume::{Plume, PlumeDay};
use crate::strain::Registry;

pub const NOTE: &str = "format 28 upgraded to 29: food now enters at a feeding ring at the water's surface, sinks from there and crumbles over some minutes, where it was mixed into all the water at once; nothing else changes";

/// A forager as format 28 stored it: today's without a fish's state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Forager {
    pub a: Animal,
    pub state: RuleState,
    pub blocked: bool,
    pub shell_mol: f64,
    pub crab: Option<Box<CrabState>>,
}

/// Every animal as format 28 stored them: today's with the frozen foragers.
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
            crab: f.crab,
            fish: None,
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
        let forager = |f: crate::animal::Forager| Forager { a: f.a, state: f.state, blocked: f.blocked, shell_mol: f.shell_mol, crab: f.crab };
        Animals {
            list: a.list,
            foragers: a.foragers.into_iter().filter(|f| f.fish.is_none()).map(forager).collect(),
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
}

impl World {
    /// The tank as the program holds it, with its feeding ring (`save::upgrade_v28_to_v29`).
    pub fn upgrade(self) -> crate::world::World {
        let mut world = self.into_world();
        world.food.ring = crate::food::ring_place(&world);
        world
    }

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
            food: Default::default(),
            cache: None,
        }
    }

    /// A current tank as format 28 stores it, without its fish and the food in the water. The
    /// upgrade from 27 writes its result so, and the tests their tanks of format 28.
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
        }
    }
}
