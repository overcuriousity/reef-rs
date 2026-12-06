//! The world as format 6 stored it, read only to carry it over to the current format.
//!
//! Format 6 is the tank of stage 2's plan B2: species whose bodies have no upper limit of the
//! reserve and no remnant of symbionts. Everything else is stored as it is today, so those
//! types are reused. The field order here is the order of the file: do not change it.

use serde::{Deserialize, Serialize};

use crate::config::WorldConfig;
use crate::coral::species::{Body as CurrentBody, BodyPlan, ColourForm, Soft, Stony, built_in};
use crate::coral::{Colony, DayTotals, Occupancy};
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::flow::Flow;
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{LightField, N_BANDS, TankClock};
use crate::net::Net;
use crate::params::Params;
use crate::strain::Registry;

/// What a species saved before format 7 gets for the values format 7 added, unless the
/// program knows a species of its name: the values frozen for the built-in species
/// (changelog, 2026-12-06, "coral physiology against the sources").
pub const RESERVE_MAX: f64 = 1.0;
pub const SYM_REMNANT: f64 = 0.02;

/// What the upgrade says it changed, for `reef migrate`.
pub const NOTE: &str = "format 6 upgraded to 7: the reserve's upper limit and the symbionts' remnant added";

#[derive(Clone, Serialize, Deserialize)]
pub struct Body {
    pub host_c_m2: f64,
    pub sym_c_m2: f64,
    pub sym_c_m2_max: f64,
    pub area_factor: f64,
    pub depth_min_m: f64,
    pub ext_floor: f64,
    pub extend_s: f64,
    pub retract_s: f64,
    pub ext_cost: f64,
    pub pmax: f64,
    pub o2_excess_max: f64,
    pub maint_sym: f64,
    pub sym_growth_max: f64,
    pub k_tan: f64,
    pub k_no3: f64,
    pub k_po4: f64,
    pub ros_k: f64,
    pub repair: f64,
    pub bleach_at: f64,
    pub bleach_rate: f64,
    pub temp_max: f64,
    pub heat_k: f64,
    pub expel_max: f64,
    pub maint_host: f64,
    pub clearance: f64,
    pub assim: f64,
    pub feed_cost: f64,
    pub mucus_max: f64,
    pub reserve_start: f64,
    pub reserve_keep: f64,
    pub cost_tissue_kj: f64,
    pub starve_rate: f64,
    pub dead_below: f64,
    pub reach_cells: f64,
    pub attack_rate: f64,
    pub attack_cost: f64,
    pub sym_loss: f64,
}

/// A body of type `$to` with every value format 5 held taken from `$b`, and `$more` besides.
macro_rules! body {
    ($to:ident, $b:expr, { $($more:tt)* }) => {
        $to {
            host_c_m2: $b.host_c_m2,
            sym_c_m2: $b.sym_c_m2,
            sym_c_m2_max: $b.sym_c_m2_max,
            area_factor: $b.area_factor,
            depth_min_m: $b.depth_min_m,
            ext_floor: $b.ext_floor,
            extend_s: $b.extend_s,
            retract_s: $b.retract_s,
            ext_cost: $b.ext_cost,
            pmax: $b.pmax,
            o2_excess_max: $b.o2_excess_max,
            maint_sym: $b.maint_sym,
            sym_growth_max: $b.sym_growth_max,
            k_tan: $b.k_tan,
            k_no3: $b.k_no3,
            k_po4: $b.k_po4,
            ros_k: $b.ros_k,
            repair: $b.repair,
            bleach_at: $b.bleach_at,
            bleach_rate: $b.bleach_rate,
            temp_max: $b.temp_max,
            heat_k: $b.heat_k,
            expel_max: $b.expel_max,
            maint_host: $b.maint_host,
            clearance: $b.clearance,
            assim: $b.assim,
            feed_cost: $b.feed_cost,
            mucus_max: $b.mucus_max,
            reserve_start: $b.reserve_start,
            reserve_keep: $b.reserve_keep,
            cost_tissue_kj: $b.cost_tissue_kj,
            starve_rate: $b.starve_rate,
            dead_below: $b.dead_below,
            reach_cells: $b.reach_cells,
            attack_rate: $b.attack_rate,
            attack_cost: $b.attack_cost,
            sym_loss: $b.sym_loss,
            $($more)*
        }
    };
}

#[derive(Clone, Serialize, Deserialize)]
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
    /// The species as format 7 holds it: every value as the tank held it, and the reserve's
    /// limit and the symbionts' remnant of the built-in species of the same name, or the
    /// frozen ones.
    pub(crate) fn upgrade(self, built_in: &[crate::coral::species::SpeciesDef]) -> crate::coral::species::SpeciesDef {
        let known = built_in.iter().find(|b| b.name == self.name);
        let reserve_max = known.map_or(RESERVE_MAX, |b| b.body.reserve_max);
        let sym_remnant = known.map_or(SYM_REMNANT, |b| b.body.sym_remnant);
        let b = self.body;
        crate::coral::species::SpeciesDef {
            name: self.name,
            latin: self.latin,
            origin: self.origin,
            plan: self.plan,
            forms: self.forms,
            body: body!(CurrentBody, b, { reserve_max, sym_remnant }),
            stony: self.stony,
            soft: self.soft,
            stock: self.stock,
            // not saved: the program's sheet comes when the tank is read
            sheet: Default::default(),
        }
    }

    /// A current species as format 6 stored it, dropping what format 7 added.
    pub(crate) fn from_current(d: &crate::coral::species::SpeciesDef) -> SpeciesDef {
        let b = &d.body;
        SpeciesDef {
            name: d.name.clone(),
            latin: d.latin.clone(),
            origin: d.origin.clone(),
            plan: d.plan,
            forms: d.forms.clone(),
            body: body!(Body, b, {}),
            stony: d.stony.clone(),
            soft: d.soft.clone(),
            stock: d.stock.clone(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Corals {
    pub species: Vec<SpeciesDef>,
    pub colonies: Vec<Colony>,
    pub next_id: u32,
    pub flow_stale: bool,
    pub occ: [Occupancy; 2],
    pub today: DayTotals,
    pub yesterday: DayTotals,
}

/// The saved fields of a format 6 world, in the file's order (the light and the cache were
/// never saved).
#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    pub cfg: WorldConfig,
    pub step: u64,
    pub clock: TankClock,
    pub grid: Grid,
    pub front: Grid,
    pub flow: Flow,
    pub pool: [f64; N_FIELDS],
    pub pore: PoreFields,
    pub temp_c: f64,
    pub volume_factor: f64,
    pub reg: Registry,
    pub equip: Equipment,
    pub ledger: Ledger,
    pub light_profile: Vec<[f32; N_BANDS]>,
    pub params: Params,
    pub(crate) growth_c: Vec<f64>,
    pub(crate) best_amount: Vec<f64>,
    pub(crate) best_slot: Vec<Option<usize>>,
    pub(crate) events: Vec<Event>,
    pub corals: Corals,
}

impl World {
    /// The tank in the current format: everything as it is, with every species' limit of the
    /// reserve and remnant of symbionts added. The light is not set: `World::from_bytes`
    /// rebuilds it from the row profile.
    pub(crate) fn upgrade(self) -> crate::world::World {
        let known = built_in();
        let c = self.corals;
        crate::world::World {
            cfg: self.cfg,
            step: self.step,
            clock: self.clock,
            grid: self.grid,
            front: self.front,
            flow: self.flow,
            // not saved: filled at the first flow refresh or on demand
            current: Vec::new(),
            pool: self.pool,
            pore: self.pore,
            temp_c: self.temp_c,
            volume_factor: self.volume_factor,
            reg: self.reg,
            equip: self.equip,
            ledger: self.ledger,
            light: LightField::default(),
            light_front: LightField::default(),
            light_profile: self.light_profile,
            params: self.params,
            growth_c: self.growth_c,
            best_amount: self.best_amount,
            best_slot: self.best_slot,
            events: self.events,
            corals: crate::coral::Corals {
                species: c.species.into_iter().map(|s| s.upgrade(&known)).collect(),
                colonies: c.colonies,
                next_id: c.next_id,
                flow_stale: c.flow_stale,
                occ: c.occ,
                today: c.today,
                yesterday: c.yesterday,
            },
            cache: None,
        }
    }

    /// A current tank as format 6 stored it. What format 7 added is dropped.
    pub fn from_current(w: &crate::world::World) -> World {
        World {
            cfg: w.cfg.clone(),
            step: w.step,
            clock: w.clock.clone(),
            grid: w.grid.clone(),
            front: w.front.clone(),
            flow: w.flow.clone(),
            pool: w.pool,
            pore: w.pore.clone(),
            temp_c: w.temp_c,
            volume_factor: w.volume_factor,
            reg: w.reg.clone(),
            equip: w.equip.clone(),
            ledger: w.ledger,
            light_profile: w.light_profile.clone(),
            params: w.params.clone(),
            growth_c: w.growth_c.clone(),
            best_amount: w.best_amount.clone(),
            best_slot: w.best_slot.clone(),
            events: w.events.clone(),
            corals: Corals {
                species: w.corals.species.iter().map(SpeciesDef::from_current).collect(),
                colonies: w.corals.colonies.clone(),
                next_id: w.corals.next_id,
                flow_stale: w.corals.flow_stale,
                occ: w.corals.occ.clone(),
                today: w.corals.today,
                yesterday: w.corals.yesterday,
            },
        }
    }
}
