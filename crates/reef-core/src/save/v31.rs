//! Format 31: before grammas fought (2027-01-02, design 2027-01-02-fighting-design.md).
//!
//! Differences from format 32: `FishState` had no `contest`: a fish knew nothing of other fish.
//!
//! Upgrading format 31 -> 32 gives every fish what one starts with that never met another; it changes nothing else.

use serde::{Deserialize, Serialize};

use crate::animal::berghia::SlugState;
use crate::animal::crab::CrabState;
use crate::animal::crab_net::{Genome, Mind};
use crate::animal::food_memory::FoodMemory;
use crate::animal::gramma::{self, Cell, Doing};
use crate::animal::keeper::KeeperMemory;
use crate::animal::nursery::Nursery;
use crate::animal::pool::Pool;
use crate::animal::polyp::Polyp;
use crate::animal::prey_memory::PreyMemory;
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

pub const NOTE: &str = "format 31 upgraded to 32: grammas now threaten, chase and bite each other over food and holes; those there have met no rival yet; nothing else changes";

/// A gramma beyond a forager's body as format 31 stored it: today's without what it knows of its rivals.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FishState {
    pub genome: Genome,
    pub mind: Mind,
    pub memory: FoodMemory,
    pub doing: Doing,
    pub doing_s: f64,
    pub lack_s: f64,
    pub done: bool,
    pub to: Option<Cell>,
    pub unseen_s: f64,
    pub seen_s: f64,
    pub harm_before: f32,
    pub light_before: Option<f32>,
    pub startled_s: f64,
    pub home: Option<u32>,
    pub hidden: bool,
    pub gut: [f64; 3],
    pub learning: bool,
    pub remembers: bool,
    pub keeper: KeeperMemory,
}

impl From<FishState> for gramma::FishState {
    fn from(c: FishState) -> Self {
        Self { genome: c.genome, mind: c.mind, memory: c.memory, doing: c.doing, doing_s: c.doing_s, lack_s: c.lack_s, done: c.done, to: c.to, unseen_s: c.unseen_s, seen_s: c.seen_s, harm_before: c.harm_before, light_before: c.light_before, startled_s: c.startled_s, home: c.home, hidden: c.hidden, gut: c.gut, learning: c.learning, remembers: c.remembers, keeper: c.keeper, contest: Default::default(), written: false }
    }
}

impl From<gramma::FishState> for FishState {
    fn from(c: gramma::FishState) -> Self {
        Self { genome: c.genome, mind: c.mind, memory: c.memory, doing: c.doing, doing_s: c.doing_s, lack_s: c.lack_s, done: c.done, to: c.to, unseen_s: c.unseen_s, seen_s: c.seen_s, harm_before: c.harm_before, light_before: c.light_before, startled_s: c.startled_s, home: c.home, hidden: c.hidden, gut: c.gut, learning: c.learning, remembers: c.remembers, keeper: c.keeper }
    }
}

/// A forager as format 31 stored it: today's with the frozen fish.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Forager {
    pub a: Animal,
    pub state: RuleState,
    pub blocked: bool,
    pub shell_mol: f64,
    pub crab: Option<Box<CrabState>>,
    pub fish: Option<Box<FishState>>,
    pub slug: Option<Box<SlugState>>,
    pub prey: PreyMemory,
}

/// Every animal as format 31 stored them: today's with the frozen foragers.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Animals {
    pub list: Vec<Animal>,
    pub foragers: Vec<Forager>,
    pub next_id: u64,
    pub water: SpawnWater,
    pub pools: Vec<Pool>,
    pub shells: Vec<EmptyShell>,
    pub polyps: Vec<Polyp>,
    pub nursery: Nursery,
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
            slug: f.slug,
            prey: f.prey,
        };
        crate::animal::Animals {
            list: self.list,
            foragers: self.foragers.into_iter().map(forager).collect(),
            next_id: self.next_id,
            water: self.water,
            pools: self.pools,
            shells: self.shells,
            polyps: self.polyps,
            nursery: self.nursery,
            today: self.today,
            yesterday: self.yesterday,
            ..Default::default()
        }
    }

    fn from_current(a: crate::animal::Animals) -> Animals {
        let forager = |f: crate::animal::Forager| Forager { a: f.a, state: f.state, blocked: f.blocked, shell_mol: f.shell_mol, crab: f.crab, fish: f.fish.map(|c| Box::new((*c).into())), slug: f.slug, prey: f.prey };
        Animals {
            list: a.list,
            foragers: a.foragers.into_iter().map(forager).collect(),
            next_id: a.next_id,
            water: a.water,
            pools: a.pools,
            shells: a.shells,
            polyps: a.polyps,
            nursery: a.nursery,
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
    pub food: crate::food::Food,
    pub keeper: Option<crate::animal::keeper::Keeper>,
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
            keeper: self.keeper,
            cache: None,
        }
    }

    /// A current tank as format 31 stores it, without what its fish know of each other.
    /// The upgrade from 30 writes its result so, and the tests their tanks of format 31.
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
            keeper: w.keeper,
        }
    }
}
