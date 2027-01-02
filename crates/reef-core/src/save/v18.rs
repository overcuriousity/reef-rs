//! The world as format 18 stored it, read only to carry it over to the current format.
//!
//! Format 18 is stage 3's tank with its hidden copepods in pools (`v17`), its trochus and their
//! cohorts still on networks, its corals without controllers. Format 19 runs the trochus by its
//! rule: every trochus and cohort gets its species' starting rule dials (trochus behaviour
//! rules, 2026-12-10). The field order here is the order of the file: do not change it. The
//! forager, cohort and water types are format 17's (`v17`), the corals format 19's (`v19`).

use serde::{Deserialize, Serialize};

use super::v17::{Forager, SpawnWater};
use crate::animal::AnimalDay;
use crate::config::WorldConfig;
use super::v22::Current;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{LightField, N_BANDS, TankClock};
use crate::plume::{Plume, PlumeDay};
use crate::save::v19::Corals;
use crate::save::v21::{Animal, Params, Registry};

/// What the upgrade says it changed, for `reef migrate`.
pub const NOTE: &str = "format 18 upgraded to 19: every trochus and cohort loses its network, mind and gain and receives its species' starting rule dials; every trochus receives default rule state; place, sex, body, counts and all matter stay unchanged";

/// The animals as format 18 stored them (the species are not stored): format 17's, with the
/// pools after the water.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Animals {
    #[serde(skip)]
    pub defs: Vec<crate::animal::species::AnimalDef>,
    pub list: Vec<Animal>,
    pub foragers: Vec<Forager>,
    pub next_id: u64,
    pub water: SpawnWater,
    pub pools: Vec<super::v28::Pool>,
    pub today: AnimalDay,
    pub yesterday: AnimalDay,
}

impl Animals {
    /// The animals as the program holds them: as `v17::Animals::upgrade` (starting dials), the
    /// pools kept.
    pub fn upgrade(self, defs: &[crate::animal::species::AnimalDef]) -> crate::animal::Animals {
        let as17 = super::v17::Animals {
            defs: Vec::new(),
            list: self.list,
            foragers: self.foragers,
            next_id: self.next_id,
            water: self.water,
            today: self.today,
            yesterday: self.yesterday,
        };
        let mut out = as17.upgrade(defs);
        out.pools = super::v28::all(self.pools);
        out
    }

    /// The program's animals as format 18 stores them: naive networks for the trochus and their
    /// cohorts (as `v17::Animals::from_current`), the pools kept.
    pub fn from_current(mut a: crate::animal::Animals) -> Animals {
        let pools = std::mem::take(&mut a.pools);
        let as17 = super::v17::Animals::from_current(a);
        Animals {
            defs: as17.defs,
            list: as17.list,
            foragers: as17.foragers,
            next_id: as17.next_id,
            water: as17.water,
            pools: super::v28::all(pools),
            today: as17.today,
            yesterday: as17.yesterday,
        }
    }
}

/// The world as format 18 stored it: the fields `crate::world::World` saves, in its order.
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

    /// The tank as the program holds it: its trochus and cohorts on their species' starting
    /// rule dials; on the way its corals get controllers, which `v19::World::from_world` writes
    /// back as format 19 stores them. The light is not set: `World::from_bytes` rebuilds it.
    pub fn upgrade(self) -> (crate::world::World, Vec<String>) {
        let defs = crate::animal::species::built_in_animals();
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
            animals: self.animals.upgrade(&defs),
            plumes: self.plumes,
            plume: self.plume,
            plume_day: self.plume_day,
            food: Default::default(),
            keeper: None,
            cache: None,
        };
        (world, vec![NOTE.to_string()])
    }
}
