//! The world as format 5 stored it, read only to carry it over to the current format.
//!
//! Format 5 is the tank of stage 2's plan B: the equipment's parameters without the lamp's
//! height, and species whose bodies have no daily loss of symbionts. Everything else is
//! stored as it is today, so those types are reused. The field order here is the order of the
//! file: do not change it.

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
use crate::params::{CoralParams, LightParams, LiveRock, Microbe, Organic, Physics, Start};
use crate::strain::Registry;

/// What a tank saved before format 6 gets for the values format 6 added: the values frozen
/// for the defaults and the built-in species (changelog, Stage 2 Plan B2, Task 1). The lamp's
/// strength is not among them: a tank keeps the `surface_par` and the lamp it was saved with.
pub const LAMP_HEIGHT_M: f64 = 0.21;
pub const SYM_LOSS: f64 = 0.01;
pub const FEED_SHARE_PER_DAY: f64 = 0.02;

/// What the upgrade says it changed, for `reef migrate`.
pub const NOTE: &str =
    "format 5 upgraded to 6: the lamp's height, the symbionts' daily loss and the corals' feeding share added";

#[derive(Clone, Serialize, Deserialize)]
pub struct EquipmentParams {
    pub change_every_days: f64,
    pub change_fraction: f64,
    pub surface_par: f64,
    pub skim_pom: f64,
    pub skim_dom: f64,
    pub skim_cells: f64,
    pub alk_target: f64,
    pub ca_target: f64,
    pub temp_target: f64,
    pub feed_g_per_100l_day: f64,
    pub food_c: f64,
    pub food_n: f64,
    pub food_p: f64,
}

impl EquipmentParams {
    /// The current parameters of the equipment: these values, the frozen height of the lamp
    /// and the frozen share of their tissue the corals are fed a day.
    pub(crate) fn upgrade(self) -> crate::params::EquipmentParams {
        crate::params::EquipmentParams {
            change_every_days: self.change_every_days,
            change_fraction: self.change_fraction,
            surface_par: self.surface_par,
            lamp_height_m: LAMP_HEIGHT_M,
            skim_pom: self.skim_pom,
            skim_dom: self.skim_dom,
            skim_cells: self.skim_cells,
            alk_target: self.alk_target,
            ca_target: self.ca_target,
            temp_target: self.temp_target,
            feed_g_per_100l_day: self.feed_g_per_100l_day,
            feed_share_per_day: FEED_SHARE_PER_DAY,
            food_c: self.food_c,
            food_n: self.food_n,
            food_p: self.food_p,
        }
    }

    /// Current parameters of the equipment as format 5 stored them, dropping the lamp's height
    /// and the corals' feeding share.
    pub(crate) fn from_current(e: &crate::params::EquipmentParams) -> EquipmentParams {
        EquipmentParams {
            change_every_days: e.change_every_days,
            change_fraction: e.change_fraction,
            surface_par: e.surface_par,
            skim_pom: e.skim_pom,
            skim_dom: e.skim_dom,
            skim_cells: e.skim_cells,
            alk_target: e.alk_target,
            ca_target: e.ca_target,
            temp_target: e.temp_target,
            feed_g_per_100l_day: e.feed_g_per_100l_day,
            food_c: e.food_c,
            food_n: e.food_n,
            food_p: e.food_p,
        }
    }
}

/// The parameters as format 4 and 5 stored them.
#[derive(Clone, Serialize, Deserialize)]
pub struct Params {
    pub physics: Physics,
    pub organic: Organic,
    pub microbe: Microbe,
    pub live_rock: LiveRock,
    pub start: Start,
    pub light: LightParams,
    pub equipment: EquipmentParams,
    pub coral: CoralParams,
}

impl Params {
    pub(crate) fn upgrade(self) -> crate::params::Params {
        crate::params::Params {
            physics: self.physics,
            organic: self.organic,
            microbe: self.microbe,
            live_rock: self.live_rock,
            start: self.start,
            light: self.light,
            equipment: self.equipment.upgrade(),
            coral: self.coral,
        }
    }

    pub(crate) fn from_current(p: &crate::params::Params) -> Params {
        Params {
            physics: p.physics.clone(),
            organic: p.organic.clone(),
            microbe: p.microbe.clone(),
            live_rock: p.live_rock.clone(),
            start: p.start.clone(),
            light: p.light.clone(),
            equipment: EquipmentParams::from_current(&p.equipment),
            coral: p.coral.clone(),
        }
    }
}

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
    /// The species as format 6 holds it: every value as the tank held it, and the daily loss
    /// of symbionts of the built-in species of the same name, or the frozen one.
    pub(crate) fn upgrade(self, built_in: &[crate::coral::species::SpeciesDef]) -> crate::coral::species::SpeciesDef {
        let sym_loss = built_in.iter().find(|b| b.name == self.name).map_or(SYM_LOSS, |b| b.body.sym_loss);
        let b = self.body;
        crate::coral::species::SpeciesDef {
            name: self.name,
            latin: self.latin,
            origin: self.origin,
            plan: self.plan,
            forms: self.forms,
            body: body!(CurrentBody, b, { sym_loss, reserve_max: super::v6::RESERVE_MAX, sym_remnant: super::v6::SYM_REMNANT }),
            stony: self.stony,
            soft: self.soft,
            stock: self.stock,
            // not saved: the program's sheet comes when the tank is read
            sheet: Default::default(),
        }
    }

    /// A current species as format 5 stored it, dropping the daily loss of symbionts.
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

/// The saved fields of a format 5 world, in the file's order (the light and the cache were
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
    /// The tank in the current format: everything as it is, the lamp and its strength
    /// included, with the lamp's height and every species' loss of symbionts added. The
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
                today: c.today,
                yesterday: c.yesterday,
            },
            cache: None,
        }
    }

    /// A current tank as format 5 stored it. What format 6 added is dropped: the lamp's
    /// height and the species' loss of symbionts.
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
                today: w.corals.today,
                yesterday: w.corals.yesterday,
            },
        }
    }
}
