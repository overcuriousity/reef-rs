//! The world as format 16 stored it, read only to carry it over to the current format.
//!
//! Format 16 is stage 3's tank with animals on the rock's face (`v15`). Format 17 adds a sex to
//! every forager and the open water's gametes and larvae (`Animals::water`; patch 2c,
//! 2026-12-09). The field order here is the order of the file: do not change it. Types stored
//! today as they were then are reused; the forager and the list holding the animals are
//! format 16's copies here.

use serde::{Deserialize, Serialize};

use crate::save::v17::ForagerBrain;
use crate::animal::{AnimalDay, SpawnWater};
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
use crate::save::v21::{Animal, Params, Registry};

/// A forager as format 16 stored it: today's without its sex.
#[derive(Clone, Serialize, Deserialize)]
pub struct Forager {
    pub a: Animal,
    pub brain: ForagerBrain,
    pub on_glass: bool,
    pub gain: f32,
    pub blocked: bool,
}

/// The animals as format 16 stored them (the species are not stored): no gametes or larvae.
#[derive(Clone, Serialize, Deserialize)]
pub struct Animals {
    pub list: Vec<Animal>,
    pub foragers: Vec<Forager>,
    pub next_id: u64,
    pub today: AnimalDay,
    pub yesterday: AnimalDay,
}

impl Animals {
    /// The animals in format 17: each forager of the sex the tank's `seed` and its id draw
    /// (`spawn::female_of`), the water empty.
    pub(crate) fn upgrade(self, seed: u64) -> crate::animal::Animals {
        let mut out = crate::animal::Animals::new();
        let defs = out.defs.clone();
        out.list = self.list.into_iter().map(Animal::upgrade_raw).collect();
        out.foragers = self
            .foragers
            .into_iter()
            .map(|f| {
                let female = defs
                    .get(f.a.species as usize)
                    .map_or(true, |d| crate::animal::spawn::female_of(d, seed, f.a.id));
                let mut a = f.a.upgrade_raw();
                a.female = female;
                a.dials = crate::behaviour::starting_dials(&defs.get(a.species as usize).map_or(&[][..], |d| &d.dials));
                crate::animal::Forager {
                    a: crate::animal::Animal { on_glass: f.on_glass, ..a },
                    state: crate::animal::rule::RuleState::default(),
                    blocked: f.blocked,
                    shell_mol: 0.0,
                    bone_mol: 0.0,
                    crab: None,
                    fish: None,
                    slug: None, prey: Default::default(),
                }
            })
            .collect();
        out.next_id = self.next_id;
        out.today = self.today;
        out.yesterday = self.yesterday;
        out.water = SpawnWater::default();
        out
    }

    pub(crate) fn from_current(a: crate::animal::Animals) -> Animals {
        Animals {
            list: a.list.iter().map(Animal::from_current).collect(),
            foragers: a
                .foragers
                .into_iter()
                .map(|f| Forager {
                    a: Animal::from_current(&f.a),
                    brain: ForagerBrain::new(crate::save::v17::ForagerNet::naive(), None),
                    on_glass: f.a.on_glass,
                    gain: 0.0,
                    blocked: f.blocked,
                })
                .collect(),
            next_id: a.next_id,
            today: a.today,
            yesterday: a.yesterday,
        }
    }
}

/// What the upgrade says it changed, for `reef migrate`.
pub const NOTE: &str = "format 16 upgraded to 17: every forager is female or male, drawn from the tank's seed and its id; no gametes or larvae in the water";

/// The world as format 16 stored it: the fields `crate::world::World` saves, in its order.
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
    /// The tank in format 17: everything as it is, its foragers given a sex. The light is not
    /// set: `World::from_bytes` rebuilds it.
    pub fn upgrade(self) -> (crate::world::World, Vec<String>) {
        let seed = self.cfg.seed;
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
            animals: self.animals.upgrade(seed),
            plumes: self.plumes,
            plume: self.plume,
            plume_day: self.plume_day,
            food: Default::default(),
            keeper: None,
            cache: None,
        };
        (world, vec![NOTE.to_string()])
    }

    /// A current tank as format 16 stores it: the foragers without a sex, no water. `save`
    /// writes the upgrade of format 15 so, and the tests their tanks of format 16.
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
