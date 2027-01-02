//! The world as format 17 stored it, read only to carry it over to the current format.
//!
//! Format 17 is stage 3's tank with trochus sexes and the open water's gametes and larvae
//! (`v16`): its copepods representatives of ten, its trochus and their cohorts on networks, its
//! corals without controllers. Format 18 keeps the hidden copepods in pools (`Animals::pools`) and
//! one simulated copepod is one real copepod (design 2026-12-10-copepod-pools-design.md). The
//! field order here is the order of the file: do not change it. Its forager, cohort and water
//! types are copied here, and `v18` stores them alike.

use serde::{Deserialize, Serialize};

use crate::animal::species::SCENT_LEN;
use crate::animal::AnimalDay;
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

pub const F_IN: usize = 32;
pub const F_HID: usize = 16;
pub const F_OUT: usize = 7;
const W_IN: usize = 0;
const W_REC: usize = W_IN + F_HID * F_IN;
const W_OUT: usize = W_REC + F_HID * F_HID;
const W_BIAS: usize = W_OUT + F_OUT * F_HID;
pub const N_W: usize = W_BIAS + F_OUT;
pub const N_PLASTIC: usize = N_W - F_OUT;
const FOUT_EAT: usize = 3;
const FOUT_HOLD: usize = 4;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForagerNet {
    pub w: Vec<f32>,
    pub plast: Vec<[f32; 4]>,
    pub eta: f32,
    pub modw: [f32; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForagerMind {
    pub learned: Vec<f32>,
    pub hidden: [f32; F_HID],
    pub trace: Vec<f32>,
    pub traced: u32,
    pub last_m: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForagerBrain {
    pub net: ForagerNet,
    pub mind: ForagerMind,
    pub from_stock: Option<u32>,
}

impl ForagerNet {
    pub fn naive() -> ForagerNet {
        let mut w = vec![0.0; N_W];
        w[W_BIAS + FOUT_HOLD] = 3.0;
        w[W_BIAS + FOUT_EAT] = 3.0;
        ForagerNet { w, plast: vec![[0.0; 4]; N_PLASTIC], eta: 0.0, modw: [0.0; 3] }
    }
}

impl ForagerBrain {
    pub fn new(net: ForagerNet, from_stock: Option<u32>) -> ForagerBrain {
        let mind = ForagerMind {
            learned: net.w.clone(),
            hidden: [0.0; F_HID],
            trace: vec![0.0; N_PLASTIC],
            traced: 0,
            last_m: 0.0,
        };
        ForagerBrain { net, mind, from_stock }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Forager {
    pub a: Animal,
    pub brain: ForagerBrain,
    pub on_glass: bool,
    pub gain: f32,
    pub blocked: bool,
    pub female: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cohort {
    pub species: u16,
    pub mother: u64,
    pub net: ForagerNet,
    pub signature: [f32; SCENT_LEN],
    pub eggs: f64,
    pub larvae: f64,
    pub c_each: f64,
    pub age_s: f64,
    pub settled: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpawnWater {
    pub sperm: Vec<f64>,
    pub cohorts: Vec<Cohort>,
    pub today: crate::animal::SpawnDay,
    pub yesterday: crate::animal::SpawnDay,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Animals {
    #[serde(skip)]
    pub defs: Vec<crate::animal::species::AnimalDef>,
    pub list: Vec<Animal>,
    pub foragers: Vec<Forager>,
    pub next_id: u64,
    pub water: SpawnWater,
    pub today: AnimalDay,
    pub yesterday: AnimalDay,
}

impl Animals {
    pub fn upgrade(self, defs: &[crate::animal::species::AnimalDef]) -> crate::animal::Animals {
        let start = |species: u16| {
            crate::behaviour::starting_dials(&defs.get(species as usize).map_or(&[][..], |d| &d.dials))
        };
        let mut out = crate::animal::Animals::new();
        out.list = self.list.into_iter().map(Animal::upgrade_raw).collect();
        out.foragers = self
            .foragers
            .into_iter()
            .map(|f| {
                let mut a = f.a.upgrade_raw();
                a.female = f.female;
                a.dials = start(a.species);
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
        out.water = crate::animal::SpawnWater {
            sperm: self.water.sperm,
            cohorts: self
                .water
                .cohorts
                .into_iter()
                .map(|c| crate::animal::Cohort {
                    species: c.species,
                    mother: c.mother,
                    dials: start(c.species),
                    signature: c.signature,
                    eggs: c.eggs,
                    larvae: c.larvae,
                    c_each: c.c_each,
                    age_s: c.age_s,
                    settled: c.settled,
                    parents: None,
                })
                .collect(),
            today: self.water.today,
            yesterday: self.water.yesterday,
        };
        out.today = self.today;
        out.yesterday = self.yesterday;
        out
    }

    pub fn from_current(a: crate::animal::Animals) -> Animals {
        Animals {
            defs: a.defs,
            list: a.list.iter().map(Animal::from_current).collect(),
            foragers: a
                .foragers
                .into_iter()
                .map(|f| {
                    let female = f.a.female;
                    Forager {
                        a: Animal::from_current(&f.a),
                        brain: ForagerBrain::new(ForagerNet::naive(), None),
                        on_glass: f.a.on_glass,
                        gain: 0.0,
                        blocked: f.blocked,
                        female,
                    }
                })
                .collect(),
            next_id: a.next_id,
            water: SpawnWater {
                sperm: a.water.sperm,
                cohorts: a
                    .water
                    .cohorts
                    .into_iter()
                    .map(|c| Cohort {
                        species: c.species,
                        mother: c.mother,
                        net: ForagerNet::naive(),
                        signature: c.signature,
                        eggs: c.eggs,
                        larvae: c.larvae,
                        c_each: c.c_each,
                        age_s: c.age_s,
                        settled: c.settled,
                    })
                    .collect(),
                today: a.water.today,
                yesterday: a.water.yesterday,
            },
            today: a.today,
            yesterday: a.yesterday,
        }
    }
}

/// How many real copepods one simulated copepod of format 17 stood for.
pub const REPRESENTS: u32 = 10;

/// What the upgrade says it changed, for `reef migrate`.
pub const NOTE: &str = "format 17 upgraded to 18: every copepod went into the pool of the nearest rock or sand surface as the ten copepods it stood for; one simulated copepod is now one real copepod";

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

    /// The tank as the program holds it, which `save::upgrade_v17_to_v18` writes as format 18:
    /// its copepods put into pools (`pool::merge_world`). On the way through the program's
    /// world its trochus get starting rule dials and its corals controllers; `v18::World::
    /// from_world` writes them back as format 18 stores them, and the later upgrades make the
    /// same change again. The light is not set: `World::from_bytes` rebuilds it.
    pub fn upgrade(self) -> (crate::world::World, Vec<String>) {
        let defs = crate::animal::species::built_in_animals();
        let mut world = crate::world::World {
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
        crate::animal::pool::merge_world(&mut world, REPRESENTS);
        (world, vec![NOTE.to_string()])
    }
}
