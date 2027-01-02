//! Format 27: before the rubble crab (2026-12-24, stage 3 patch 5, design
//! 2026-12-19-stage3-patch5-crab-design.md).
//!
//! Differences from format 28:
//! - `animal::Forager` had no `crab`: the frozen `Forager` here (read by formats 25 to 27) and
//!   the `Animals` holding those.
//! - `animal::Cohort` had no `parents`: the frozen `Cohort` and `SpawnWater` here (read by
//!   formats 19 to 27).
//! - `Event::CoralNipped`, appended last, reads old data unchanged; the animal species are not
//!   saved, nor are the coral species' scents (`World::from_bytes` fills both).
//!
//! Upgrading format 27 -> 28 puts the pair of crabs into the live rock that a new tank's brings
//! (`World::seed_rock_crabs`), and changes nothing else.

use serde::{Deserialize, Serialize};

use crate::animal::rule::RuleState;
use crate::animal::species::SCENT_LEN;
use super::v28::{Animal, Pool, all};
use crate::animal::{AnimalDay, EmptyShell, SpawnDay, polyp::Polyp};
use crate::behaviour::Dials;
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

pub const NOTE: &str = "format 27 upgraded to 28: the tank can hold crabs, which learn in life and keep what they learned; one female and one male crab hide in the live rock, paid from its dead material, what that cannot pay booked as imported; nothing else changes";
/// The note of a tank that has no room for the pair.
pub const NOTE_NO_ROOM: &str = "format 27 upgraded to 28: the tank can hold crabs, which learn in life and keep what they learned; no crabs were put in, because the live rock has no two free shelters or the tank holds as many foragers as it takes; nothing else changes";

/// A forager as formats 25 to 27 stored it: today's without a crab's state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Forager {
    pub a: Animal,
    pub state: RuleState,
    pub blocked: bool,
    pub shell_mol: f64,
}

impl Forager {
    pub(crate) fn upgrade(self) -> crate::animal::Forager {
        crate::animal::Forager { a: self.a.into(), state: self.state, blocked: self.blocked, shell_mol: self.shell_mol, bone_mol: 0.0, crab: None, fish: None, slug: None, prey: Default::default() }
    }

    /// Current foragers as these formats store them, the crabs left out.
    pub(crate) fn all_from_current(all: Vec<crate::animal::Forager>) -> Vec<Forager> {
        all.into_iter()
            .filter(|f| f.crab.is_none() && f.fish.is_none() && f.slug.is_none())
            .map(|f| Forager { a: f.a.into(), state: f.state, blocked: f.blocked, shell_mol: f.shell_mol })
            .collect()
    }
}

/// A cohort as formats 19 to 27 stored it: today's without parents.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cohort {
    pub species: u16,
    pub mother: u64,
    pub dials: Dials,
    pub signature: [f32; SCENT_LEN],
    pub eggs: f64,
    pub larvae: f64,
    pub c_each: f64,
    pub age_s: f64,
    pub settled: f64,
}

/// The open water's gametes and larvae as formats 19 to 27 stored them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpawnWater {
    pub sperm: Vec<f64>,
    pub cohorts: Vec<Cohort>,
    pub today: SpawnDay,
    pub yesterday: SpawnDay,
}

impl SpawnWater {
    pub(crate) fn upgrade(self) -> crate::animal::SpawnWater {
        let cohort = |c: Cohort| crate::animal::Cohort {
            species: c.species,
            mother: c.mother,
            dials: c.dials,
            signature: c.signature,
            eggs: c.eggs,
            larvae: c.larvae,
            c_each: c.c_each,
            age_s: c.age_s,
            settled: c.settled,
            parents: None,
        };
        crate::animal::SpawnWater {
            sperm: self.sperm,
            cohorts: self.cohorts.into_iter().map(cohort).collect(),
            today: self.today,
            yesterday: self.yesterday,
        }
    }

    /// Today's as these formats store them, the crabs' young left out.
    pub(crate) fn from_current(w: crate::animal::SpawnWater) -> SpawnWater {
        let cohort = |c: crate::animal::Cohort| Cohort {
            species: c.species,
            mother: c.mother,
            dials: c.dials,
            signature: c.signature,
            eggs: c.eggs,
            larvae: c.larvae,
            c_each: c.c_each,
            age_s: c.age_s,
            settled: c.settled,
        };
        SpawnWater {
            sperm: w.sperm,
            cohorts: w.cohorts.into_iter().filter(|c| c.parents.is_none()).map(cohort).collect(),
            today: w.today,
            yesterday: w.yesterday,
        }
    }
}

/// Every animal as format 27 stored them: today's with the frozen foragers and water.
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
        crate::animal::Animals {
            list: all(self.list),
            foragers: self.foragers.into_iter().map(Forager::upgrade).collect(),
            next_id: self.next_id,
            water: self.water.upgrade(),
            pools: all(self.pools),
            shells: self.shells,
            polyps: self.polyps,
            today: self.today,
            yesterday: self.yesterday,
            ..Default::default()
        }
    }

    fn from_current(a: crate::animal::Animals) -> Animals {
        Animals {
            list: all(a.list),
            foragers: Forager::all_from_current(a.foragers),
            next_id: a.next_id,
            water: SpawnWater::from_current(a.water),
            pools: all(a.pools),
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
    /// The tank as the program holds it, with the rock's pair of crabs, and the note that says so
    /// or why none came (`save::upgrade_v27_to_v28`). The light is not set: `World::from_bytes`
    /// rebuilds it.
    pub fn upgrade(self) -> (crate::world::World, String) {
        let mut world = self.into_world();
        // (the species are the program's, as `World::from_bytes` sets them)
        world.animals.defs = crate::animal::species::built_in_animals();
        let note = if world.seed_rock_crabs() { NOTE } else { NOTE_NO_ROOM };
        (world, note.to_string())
    }

    /// The tank as stored, field for field.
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
            keeper: None,
            cache: None,
        }
    }

    /// A current tank as format 27 stores it: without its crabs, which no format before 28
    /// knew. The upgrade from 26 writes its result so, and the tests their tanks of format 27.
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
