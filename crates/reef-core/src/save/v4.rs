//! The world as format 4 stored it, read only to carry it over to the current format.
//!
//! Format 4 is the tank of stage 2's plan A: corals with species records that hold no stock
//! and none of the values for breeding and attack, and no totals of the day. Everything else
//! is stored as it is today, so those types are reused. The field order here is the order of
//! the file: do not change it.

use serde::{Deserialize, Serialize};

use super::v5::{Params, SYM_LOSS};
use crate::config::WorldConfig;
use crate::coral::species::{BodyPlan, ColourForm, Soft, built_in};
use crate::coral::{Colony, DayTotals, Occupancy};
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::flow::Flow;
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{LightField, N_BANDS, TankClock};
use crate::strain::Registry;

/// What a species gets for the values format 5 added when the program has no species of its
/// name: the values frozen for the built-in ones (changelog, Stage 2 Plan B, Task 2).
pub const MATURE_CELLS: f64 = 60.0;
pub const ATTACK_RATE: f64 = 0.2;
pub const ATTACK_COST: f64 = 2.0e-7;

/// What the upgrade says it changed, for `reef migrate`.
pub const NOTE: &str = "species values replaced by the program's; the stock of starter networks added";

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
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Stony {
    pub calc_k: f64,
    pub calc_n: f64,
    pub calc_dark: f64,
    pub calc_light_half: f64,
    pub cost_calc_kj: f64,
    pub skel_density: f64,
    pub skel_fill: f64,
    pub branch_radius_cells: f64,
    pub fork_every_cells: f64,
    pub fork_half_angle_deg: f64,
    pub phototropism_deg: f64,
    pub light_gain: f64,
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
}

impl SpeciesDef {
    /// The species as format 5 holds it: the built-in species of the same name if there is
    /// one, otherwise these values with the frozen ones for what is new and an empty stock.
    pub(crate) fn upgrade(self, built_in: &[crate::coral::species::SpeciesDef]) -> crate::coral::species::SpeciesDef {
        if let Some(known) = built_in.iter().find(|b| b.name == self.name) {
            return known.clone();
        }
        let b = self.body;
        crate::coral::species::SpeciesDef {
            name: self.name,
            latin: self.latin,
            origin: self.origin,
            plan: self.plan,
            forms: self.forms,
            body: crate::coral::species::Body {
                host_c_m2: b.host_c_m2,
                sym_c_m2: b.sym_c_m2,
                sym_c_m2_max: b.sym_c_m2_max,
                area_factor: b.area_factor,
                depth_min_m: b.depth_min_m,
                ext_floor: b.ext_floor,
                extend_s: b.extend_s,
                retract_s: b.retract_s,
                ext_cost: b.ext_cost,
                pmax: b.pmax,
                o2_excess_max: b.o2_excess_max,
                maint_sym: b.maint_sym,
                sym_growth_max: b.sym_growth_max,
                k_tan: b.k_tan,
                k_no3: b.k_no3,
                k_po4: b.k_po4,
                ros_k: b.ros_k,
                repair: b.repair,
                bleach_at: b.bleach_at,
                bleach_rate: b.bleach_rate,
                temp_max: b.temp_max,
                heat_k: b.heat_k,
                expel_max: b.expel_max,
                maint_host: b.maint_host,
                clearance: b.clearance,
                assim: b.assim,
                feed_cost: b.feed_cost,
                mucus_max: b.mucus_max,
                reserve_start: b.reserve_start,
                reserve_keep: b.reserve_keep,
                cost_tissue_kj: b.cost_tissue_kj,
                starve_rate: b.starve_rate,
                dead_below: b.dead_below,
                reach_cells: b.reach_cells,
                attack_rate: ATTACK_RATE,
                attack_cost: ATTACK_COST,
                sym_loss: SYM_LOSS,
                reserve_max: super::v6::RESERVE_MAX,
                sym_remnant: super::v6::SYM_REMNANT,
            },
            stony: self.stony.map(|s| crate::coral::species::Stony {
                calc_k: s.calc_k,
                calc_n: s.calc_n,
                calc_dark: s.calc_dark,
                calc_light_half: s.calc_light_half,
                cost_calc_kj: s.cost_calc_kj,
                skel_density: s.skel_density,
                skel_fill: s.skel_fill,
                branch_radius_cells: s.branch_radius_cells,
                fork_every_cells: s.fork_every_cells,
                fork_half_angle_deg: s.fork_half_angle_deg,
                phototropism_deg: s.phototropism_deg,
                light_gain: s.light_gain,
                mature_cells: MATURE_CELLS,
            }),
            soft: self.soft,
            stock: Vec::new(),
            // not saved: the program's sheet comes when the tank is read
            sheet: Default::default(),
        }
    }

    /// A current species as format 4 stored it, dropping what format 5 added.
    pub(crate) fn from_current(d: &crate::coral::species::SpeciesDef) -> SpeciesDef {
        let b = &d.body;
        SpeciesDef {
            name: d.name.clone(),
            latin: d.latin.clone(),
            origin: d.origin.clone(),
            plan: d.plan,
            forms: d.forms.clone(),
            body: Body {
                host_c_m2: b.host_c_m2,
                sym_c_m2: b.sym_c_m2,
                sym_c_m2_max: b.sym_c_m2_max,
                area_factor: b.area_factor,
                depth_min_m: b.depth_min_m,
                ext_floor: b.ext_floor,
                extend_s: b.extend_s,
                retract_s: b.retract_s,
                ext_cost: b.ext_cost,
                pmax: b.pmax,
                o2_excess_max: b.o2_excess_max,
                maint_sym: b.maint_sym,
                sym_growth_max: b.sym_growth_max,
                k_tan: b.k_tan,
                k_no3: b.k_no3,
                k_po4: b.k_po4,
                ros_k: b.ros_k,
                repair: b.repair,
                bleach_at: b.bleach_at,
                bleach_rate: b.bleach_rate,
                temp_max: b.temp_max,
                heat_k: b.heat_k,
                expel_max: b.expel_max,
                maint_host: b.maint_host,
                clearance: b.clearance,
                assim: b.assim,
                feed_cost: b.feed_cost,
                mucus_max: b.mucus_max,
                reserve_start: b.reserve_start,
                reserve_keep: b.reserve_keep,
                cost_tissue_kj: b.cost_tissue_kj,
                starve_rate: b.starve_rate,
                dead_below: b.dead_below,
                reach_cells: b.reach_cells,
            },
            stony: d.stony.as_ref().map(|s| Stony {
                calc_k: s.calc_k,
                calc_n: s.calc_n,
                calc_dark: s.calc_dark,
                calc_light_half: s.calc_light_half,
                cost_calc_kj: s.cost_calc_kj,
                skel_density: s.skel_density,
                skel_fill: s.skel_fill,
                branch_radius_cells: s.branch_radius_cells,
                fork_every_cells: s.fork_every_cells,
                fork_half_angle_deg: s.fork_half_angle_deg,
                phototropism_deg: s.phototropism_deg,
                light_gain: s.light_gain,
            }),
            soft: d.soft.clone(),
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
}

/// The saved fields of a format 4 world, in the file's order (the light and the cache were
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
    /// The tank in the current format: every colony as it is, every species replaced by the
    /// program's of the same name (`SpeciesDef::upgrade`), the day's totals at zero. The
    /// light is not set: `World::from_bytes` rebuilds it from the row profile.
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
            params: self.params.upgrade(),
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
                today: DayTotals::default(),
                yesterday: DayTotals::default(),
            },
            cache: None,
        }
    }

    /// A current tank as format 4 stored it. What format 5 added is dropped: the species'
    /// stock and their values for breeding and attack, and the day's totals.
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
            ledger: w.ledger.clone(),
            light_profile: w.light_profile.clone(),
            params: Params::from_current(&w.params),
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
            },
        }
    }
}
