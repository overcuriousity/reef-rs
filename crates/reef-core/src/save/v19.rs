//! The world as format 19 stored it. Field order is the file's format: do not change it.

use serde::{Deserialize, Serialize};

use crate::config::{Layer, WorldConfig};
use crate::coral::drift;
use crate::coral::species::{BodyPlan, ColourForm, Soft};
use crate::coral::{CoralCell, DayTotals, Occupancy, Stalk, Tip};
use super::v22::Current;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{LightField, N_BANDS};
use crate::net::Net;
use crate::plume::{Plume, PlumeDay};
use crate::save::v21::{Animals, Body, Params, Registry, Stony};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpeciesDef {
    pub name: String,
    pub latin: String,
    pub origin: String,
    pub plan: BodyPlan,
    pub forms: Vec<ColourForm>,
    pub body: Body,
    pub stony: Option<Stony>,
    pub soft: Option<Soft>,
    pub stock: Vec<Net>,
}

impl SpeciesDef {
    fn upgrade(self, known: &[crate::coral::species::SpeciesDef]) -> crate::coral::species::SpeciesDef {
        let model = known
            .iter()
            .find(|d| d.name == self.name)
            .or_else(|| known.iter().find(|d| d.plan == self.plan))
            .expect("a built-in coral body plan");
        let is_xenia = self.name == "pulsing_xenia";
        crate::coral::species::SpeciesDef {
            name: self.name,
            latin: self.latin,
            origin: self.origin,
            plan: self.plan,
            rule: model.rule,
            dials: model.dials.clone(),
            forms: self.forms,
            body: self.body.upgrade(Some(&model.body), is_xenia),
            stony: self.stony.map(|s| s.upgrade(model.stony.as_ref())),
            soft: self.soft,
            anemone: None,
            stock: self.stock,
            sheet: Default::default(),
            scent: Default::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Colony {
    pub id: u32,
    pub species: u16,
    pub form: u8,
    pub parent: Option<u32>,
    pub born_step: u64,
    pub layer: Layer,
    pub net: Net,
    pub cells: Vec<CoralCell>,
    pub tips: Vec<Tip>,
    pub stalks: Vec<Stalk>,
    pub depth_m: f64,
    pub reserve_c: f64,
    pub skeleton_mol: f64,
    pub alive: bool,
}

impl Colony {
    pub fn upgrade(self) -> crate::coral::Colony {
        crate::coral::Colony {
            id: self.id,
            species: self.species,
            form: self.form,
            parent: self.parent,
            born_step: self.born_step,
            layer: self.layer,
            behaviour: crate::coral::controller::CoralBehaviour::Network(self.net),
            cells: self.cells,
            tips: self.tips,
            stalks: self.stalks,
            depth_m: self.depth_m,
            reserve_c: self.reserve_c,
            skeleton_mol: self.skeleton_mol,
            alive: self.alive,
            last_spawn_step: 0,
        }
    }

    pub fn from_current(c: &crate::coral::Colony) -> Colony {
        let crate::coral::controller::CoralBehaviour::Network(net) = &c.behaviour else {
            panic!("legacy coral records store networks only")
        };
        Colony {
            id: c.id,
            species: c.species,
            form: c.form,
            parent: c.parent,
            born_step: c.born_step,
            layer: c.layer,
            net: net.clone(),
            cells: c.cells.clone(),
            tips: c.tips.clone(),
            stalks: c.stalks.clone(),
            depth_m: c.depth_m,
            reserve_c: c.reserve_c,
            skeleton_mol: c.skeleton_mol,
            alive: c.alive,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub id: u32,
    pub species: u16,
    pub form: u8,
    pub parent: Option<u32>,
    pub net: Net,
    pub host_c: f64,
    pub sym_c: f64,
    pub reserve_c: f64,
    pub x: f32,
    pub y: f32,
    pub depth: f32,
    pub since_step: u64,
}

impl Piece {
    pub fn upgrade(self) -> drift::Piece {
        drift::Piece {
            id: self.id,
            species: self.species,
            form: self.form,
            parent: self.parent,
            behaviour: crate::coral::controller::CoralBehaviour::Network(self.net),
            host_c: self.host_c,
            sym_c: self.sym_c,
            reserve_c: self.reserve_c,
            x: self.x,
            y: self.y,
            depth: self.depth,
            since_step: self.since_step,
        }
    }

    pub fn from_current(p: &drift::Piece) -> Piece {
        let crate::coral::controller::CoralBehaviour::Network(net) = &p.behaviour else {
            panic!("legacy coral records store networks only")
        };
        Piece {
            id: p.id,
            species: p.species,
            form: p.form,
            parent: p.parent,
            net: net.clone(),
            host_c: p.host_c,
            sym_c: p.sym_c,
            reserve_c: p.reserve_c,
            x: p.x,
            y: p.y,
            depth: p.depth,
            since_step: p.since_step,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Corals {
    pub species: Vec<SpeciesDef>,
    pub colonies: Vec<Colony>,
    pub next_id: u32,
    pub adrift: Vec<Piece>,
    pub occ: [Occupancy; 2],
    pub today: DayTotals,
    pub yesterday: DayTotals,
}

impl Corals {
    pub fn upgrade(self) -> crate::coral::Corals {
        let known = crate::coral::species::built_in();
        crate::coral::Corals {
            species: self.species.into_iter().map(|d| d.upgrade(&known)).collect(),
            colonies: self.colonies.into_iter().map(|c| crate::coral::Colony {
                id: c.id,
                species: c.species,
                form: c.form,
                parent: c.parent,
                born_step: c.born_step,
                layer: c.layer,
                behaviour: crate::coral::controller::CoralBehaviour::Network(c.net),
                cells: c.cells,
                tips: c.tips,
                stalks: c.stalks,
                depth_m: c.depth_m,
                reserve_c: c.reserve_c,
                skeleton_mol: c.skeleton_mol,
                alive: c.alive,
                last_spawn_step: 0,
            }).collect(),
            next_id: self.next_id,
            adrift: self.adrift.into_iter().map(|p| crate::coral::drift::Piece {
                id: p.id,
                species: p.species,
                form: p.form,
                parent: p.parent,
                behaviour: crate::coral::controller::CoralBehaviour::Network(p.net),
                host_c: p.host_c,
                sym_c: p.sym_c,
                reserve_c: p.reserve_c,
                x: p.x,
                y: p.y,
                depth: p.depth,
                since_step: p.since_step,
            }).collect(),
            occ: self.occ,
            today: self.today,
            yesterday: self.yesterday,
            today_by_species: Vec::new(),
            yesterday_by_species: Vec::new(),
        }
    }

    pub fn from_current(c: &crate::coral::Corals) -> Corals {
        let net = |b: &crate::coral::controller::CoralBehaviour| match b {
            crate::coral::controller::CoralBehaviour::Network(net) => net.clone(),
            crate::coral::controller::CoralBehaviour::Rule(_) | crate::coral::controller::CoralBehaviour::Polyp(_) => {
                panic!("legacy coral records store networks only")
            }
        };
        Corals {
            // (no format before 27 knew an anemone)
            species: c.species.iter().filter(|d| d.plan != crate::coral::species::BodyPlan::Anemone).map(|d| SpeciesDef {
                name: d.name.clone(),
                latin: d.latin.clone(),
                origin: d.origin.clone(),
                plan: d.plan,
                forms: d.forms.clone(),
                body: Body::from_current(&d.body),
                stony: d.stony.as_ref().map(Stony::from_current),
                soft: d.soft.clone(),
                stock: d.stock.clone(),
            }).collect(),
            colonies: c.colonies.iter().map(|c| Colony {
                id: c.id,
                species: c.species,
                form: c.form,
                parent: c.parent,
                born_step: c.born_step,
                layer: c.layer,
                net: net(&c.behaviour),
                cells: c.cells.clone(),
                tips: c.tips.clone(),
                stalks: c.stalks.clone(),
                depth_m: c.depth_m,
                reserve_c: c.reserve_c,
                skeleton_mol: c.skeleton_mol,
                alive: c.alive,
            }).collect(),
            next_id: c.next_id,
            adrift: c.adrift.iter().map(|p| Piece {
                id: p.id,
                species: p.species,
                form: p.form,
                parent: p.parent,
                net: net(&p.behaviour),
                host_c: p.host_c,
                sym_c: p.sym_c,
                reserve_c: p.reserve_c,
                x: p.x,
                y: p.y,
                depth: p.depth,
                since_step: p.since_step,
            }).collect(),
            occ: c.occ.clone(),
            today: c.today,
            yesterday: c.yesterday,
        }
    }
}

pub const NOTE: &str = "format 19 upgraded to 20: every coral colony and drifting piece keeps exactly its network weights as a persisted Network controller; place, bodies, stocks and all matter stay unchanged";

#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    pub cfg: WorldConfig,
    pub step: u64,
    pub clock: crate::light::TankClock,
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
            animals: Animals::from_current(&w.animals),
            plumes: w.plumes,
            plume: w.plume,
            plume_day: w.plume_day,
        }
    }

    pub fn upgrade(self) -> (crate::world::World, Vec<String>) {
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
            animals: self.animals.upgrade_raw(),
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
