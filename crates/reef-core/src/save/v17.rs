//! The world as format 17 stored it. Field order is the file's format: do not change it.

use serde::{Deserialize, Serialize};

use crate::animal::species::SCENT_LEN;
use crate::animal::AnimalDay;
use crate::config::WorldConfig;
use crate::save::v18::Corals;
use crate::current::Current;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{LightField, N_BANDS, TankClock};
use crate::params::Params;
use crate::plume::{Plume, PlumeDay};
use crate::strain::Registry;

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
    pub a: crate::animal::Animal,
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
    pub list: Vec<crate::animal::Animal>,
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
        out.list = self.list;
        out.foragers = self
            .foragers
            .into_iter()
            .map(|f| {
                let mut a = f.a;
                a.dials = start(a.species);
                crate::animal::Forager {
                    a,
                    state: crate::animal::rule::RuleState::default(),
                    on_glass: f.on_glass,
                    blocked: f.blocked,
                    female: f.female,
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
            list: a.list,
            foragers: a
                .foragers
                .into_iter()
                .map(|f| Forager {
                    a: f.a,
                    brain: ForagerBrain::new(ForagerNet::naive(), None),
                    on_glass: f.on_glass,
                    gain: 0.0,
                    blocked: f.blocked,
                    female: f.female,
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

pub const NOTE: &str = "format 17 upgraded to 18: every trochus and cohort loses its network, mind and gain and receives its species' starting rule dials; every trochus receives default rule state; place, sex, body, counts and all matter stay unchanged";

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
            corals: Corals::from_current(&w.corals),
            animals: Animals::from_current(w.animals),
            plumes: w.plumes,
            plume: w.plume,
            plume_day: w.plume_day,
        }
    }

    pub fn upgrade(self) -> (crate::world::World, Vec<String>) {
        let defs = crate::animal::species::built_in_animals();
        let world = crate::world::World {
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
            light: LightField::default(),
            light_front: LightField::default(),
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
            corals: self.corals.upgrade(),
            animals: self.animals.upgrade(&defs),
            plumes: self.plumes,
            plume: self.plume,
            plume_day: self.plume_day,
            cache: None,
        };
        (world, vec![NOTE.to_string()])
    }
}
