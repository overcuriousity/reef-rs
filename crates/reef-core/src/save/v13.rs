//! The world as format 13 stored it, read only to carry it over to the current format.
//!
//! Format 13 is the tank of stage 2's end with its water solved as a fluid: no animals, the
//! parameters without the animals' section, a coral's body without its catch of copepods.
//! Format 14 (stage 3) adds them. The field order here is the order of the file: do not change
//! it. Types that are stored today as they were then are reused; a type that changes its stored
//! form gets its format 13 copy here. Formats 9 to 12 stored their coral species as format 13
//! did, so `v9` to `v12` use this copy too.

use serde::{Deserialize, Serialize};

use crate::config::WorldConfig;
use crate::coral::species::{BodyPlan, ColourForm, Soft, built_in};
use crate::coral::{DayTotals, Occupancy};
use crate::save::v19::{Colony, Piece};
use crate::save::v21::{LightParams, Registry, Stony};
use super::v22::Current;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{LightField, N_BANDS, TankClock};
use crate::net::Net;
use crate::params::{EquipmentParams, LiveRock, Organic, Physics, PlumeParams, Start};
use super::v23::Microbe;
use crate::plume::{Plume, PlumeDay};

use super::v14::Hydro;

/// What the upgrade says it changed, for `reef migrate`.
pub const NOTE: &str = "format 13 upgraded to 14: the tank holds animals, none yet; Pocillopora catches copepods; the parameters gain the animals' section; the front glass gains its tiles of film, bare, their water taken from the open water";

/// What holds for every coral, as formats 13 to 26 held it: without `touch_close_at`
/// (stage 3, patch 4, 2026-12-19), which a tank carried over gets as the program's default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CoralParams {
    pub max_patches: usize,
    pub uptake_share: f64,
    pub touch_fade_s: f64,
    pub light_memory_h: f64,
    pub disturb_loss: f64,
    pub acclim_days: f64,
    pub pigment_min: f64,
    pub excess_set: f64,
    pub npq_max: f64,
}

impl CoralParams {
    pub(crate) fn upgrade(self) -> crate::params::CoralParams {
        crate::params::CoralParams {
            max_patches: self.max_patches,
            uptake_share: self.uptake_share,
            touch_fade_s: self.touch_fade_s,
            touch_close_at: crate::params::Params::default_params().coral.touch_close_at,
            light_memory_h: self.light_memory_h,
            disturb_loss: self.disturb_loss,
            acclim_days: self.acclim_days,
            pigment_min: self.pigment_min,
            excess_set: self.excess_set,
            npq_max: self.npq_max,
        }
    }

    pub(crate) fn from_current(c: &crate::params::CoralParams) -> CoralParams {
        CoralParams {
            max_patches: c.max_patches,
            uptake_share: c.uptake_share,
            touch_fade_s: c.touch_fade_s,
            light_memory_h: c.light_memory_h,
            disturb_loss: c.disturb_loss,
            acclim_days: c.acclim_days,
            pigment_min: c.pigment_min,
            excess_set: c.excess_set,
            npq_max: c.npq_max,
        }
    }
}

/// The parameters as format 13 held them: every section of today but the animals'.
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
    pub plume: PlumeParams,
    pub hydro: Hydro,
}

impl Params {
    /// The parameters as format 14 holds them: every value as the tank held it, and the
    /// animals' section as the program's defaults (a tank carried over gets no copepods from
    /// it: they are seeded only when a tank is made).
    fn upgrade(self) -> crate::params::Params {
        let d = crate::params::Params::default_params();
        crate::params::Params {
            physics: self.physics,
            organic: self.organic,
            microbe: self.microbe.upgrade(),
            live_rock: self.live_rock,
            start: self.start,
            light: self.light.upgrade(),
            equipment: self.equipment,
            coral: self.coral.upgrade(),
            plume: self.plume,
            hydro: self.hydro.upgrade(),
            animal: d.animal,
        }
    }

    /// The parameters of a current tank as format 13 stored them.
    pub(crate) fn from_current(p: &crate::params::Params) -> Params {
        Params {
            physics: p.physics.clone(),
            organic: p.organic.clone(),
            microbe: Microbe::from_current(&p.microbe),
            live_rock: p.live_rock.clone(),
            start: p.start.clone(),
            light: LightParams::from_current(&p.light),
            equipment: p.equipment.clone(),
            coral: CoralParams::from_current(&p.coral),
            plume: p.plume.clone(),
            hydro: Hydro::from_current(&p.hydro),
        }
    }
}

/// A coral's body as format 13 held it: without its catch of copepods.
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
    pub reserve_max: f64,
    pub sym_remnant: f64,
    pub dom_uptake_m_per_day: f64,
    pub po4_reach: f64,
}

impl Body {
    /// The body as format 14 holds it: every value as the tank held it, and its catch of
    /// copepods.
    fn upgrade(self, catch_copepods: f64) -> crate::coral::species::Body {
        crate::coral::species::Body {
            host_c_m2: self.host_c_m2,
            sym_c_m2: self.sym_c_m2,
            sym_c_m2_max: self.sym_c_m2_max,
            area_factor: self.area_factor,
            depth_min_m: self.depth_min_m,
            ext_floor: self.ext_floor,
            extend_s: self.extend_s,
            retract_s: self.retract_s,
            ext_cost: self.ext_cost,
            pmax: self.pmax,
            o2_excess_max: self.o2_excess_max,
            maint_sym: self.maint_sym,
            sym_growth_max: self.sym_growth_max,
            ros_k: self.ros_k,
            repair: self.repair,
            bleach_at: self.bleach_at,
            bleach_rate: self.bleach_rate,
            temp_min: 18.0,
            temp_max: self.temp_max,
            heat_k: self.heat_k,
            expel_max: self.expel_max,
            maint_host: self.maint_host,
            clearance: self.clearance,
            assim: self.assim,
            feed_cost: self.feed_cost,
            mucus_max: self.mucus_max,
            reserve_start: self.reserve_start,
            reserve_keep: self.reserve_keep,
            cost_tissue_kj: self.cost_tissue_kj,
            starve_rate: self.starve_rate,
            dead_below: self.dead_below,
            reach_cells: self.reach_cells,
            attack_rate: self.attack_rate,
            attack_cost: self.attack_cost,
            sym_loss: self.sym_loss,
            reserve_max: self.reserve_max,
            sym_remnant: self.sym_remnant,
            dom_uptake_m_per_day: self.dom_uptake_m_per_day,
            po4_reach: self.po4_reach,
            catch_copepods,
        }
    }

    fn from_current(b: &crate::coral::species::Body) -> Body {
        Body {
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
            k_tan: 1.0e-3,
            k_no3: 2.0e-3,
            k_po4: 1.0e-4,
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
            attack_rate: b.attack_rate,
            attack_cost: b.attack_cost,
            sym_loss: b.sym_loss,
            reserve_max: b.reserve_max,
            sym_remnant: b.sym_remnant,
            dom_uptake_m_per_day: b.dom_uptake_m_per_day,
            po4_reach: b.po4_reach,
        }
    }
}

/// A coral species as format 13 held it.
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
    /// The species as format 14 holds it: every value as the tank held it, and the catch of
    /// copepods of the built-in species of the same name; a species the program does not know
    /// catches none.
    fn upgrade(self, built_in: &[crate::coral::species::SpeciesDef]) -> crate::coral::species::SpeciesDef {
        let model = built_in.iter().find(|b| b.name == self.name).or_else(|| built_in.iter().find(|b| b.plan == self.plan)).expect("a built-in coral body plan");
        let catch = model.body.catch_copepods;
        let (rule, dials) = (model.rule, model.dials.clone());
        crate::coral::species::SpeciesDef {
            name: self.name,
            latin: self.latin,
            origin: self.origin,
            plan: self.plan,
            rule,
            dials,
            forms: self.forms,
            body: self.body.upgrade(catch),
            stony: self.stony.map(|s| s.upgrade(model.stony.as_ref())),
            soft: self.soft,
            anemone: None,
            stock: self.stock,
            sheet: Default::default(),
            scent: Default::default(),
        }
    }

    pub(crate) fn from_current(d: &crate::coral::species::SpeciesDef) -> SpeciesDef {
        SpeciesDef {
            name: d.name.clone(),
            latin: d.latin.clone(),
            origin: d.origin.clone(),
            plan: d.plan,
            forms: d.forms.clone(),
            body: Body::from_current(&d.body),
            stony: d.stony.as_ref().map(Stony::from_current),
            soft: d.soft.clone(),
            stock: d.stock.clone(),
        }
    }
}

/// Every coral of a tank as format 13 held them.
#[derive(Clone, Serialize, Deserialize)]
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
    /// The corals as format 14 holds them: each species with the catch of copepods of the
    /// built-in species of the same name.
    pub(crate) fn upgrade(self) -> crate::coral::Corals {
        let known = built_in();
        crate::coral::Corals {
            species: self.species.into_iter().map(|s| s.upgrade(&known)).collect(),
            colonies: self.colonies.into_iter().map(Colony::upgrade).collect(),
            next_id: self.next_id,
            adrift: self.adrift.into_iter().map(Piece::upgrade).collect(),
            occ: self.occ,
            today: self.today,
            yesterday: self.yesterday,
            today_by_species: Vec::new(),
            yesterday_by_species: Vec::new(),
        }
    }

    pub(crate) fn from_current(c: &crate::coral::Corals) -> Corals {
        Corals {
            // (no format before 27 knew an anemone)
            species: c.species.iter().filter(|d| d.plan != crate::coral::species::BodyPlan::Anemone).map(SpeciesDef::from_current).collect(),
            colonies: c.colonies.iter().map(Colony::from_current).collect(),
            next_id: c.next_id,
            adrift: c.adrift.iter().map(Piece::from_current).collect(),
            occ: c.occ.clone(),
            today: c.today,
            yesterday: c.yesterday,
        }
    }
}

/// The world as format 13 stored it: the fields `crate::world::World` saves, in its order.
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
    pub plumes: bool,
    pub plume: Plume,
    pub plume_day: PlumeDay,
}

impl World {
    /// The tank in format 14: everything as it is, and no animals; with what the upgrade says
    /// it changed (`NOTE`). The light is not set: `World::from_bytes` rebuilds it.
    pub fn upgrade(self) -> (super::v14::World, Vec<String>) {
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
            animals: crate::animal::Animals::new(),
            plumes: self.plumes,
            plume: self.plume,
            plume_day: self.plume_day,
            food: Default::default(),
            keeper: None,
            cache: None,
        };
        (super::v14::World::from_world(with_bare_glass(world)), vec![NOTE.to_string()])
    }

    /// A current tank as format 13 stores it: its animals and the values format 14 added left
    /// out. `v12` writes its upgrade so, and the tests their tanks of format 13.
    pub fn from_world(w: crate::world::World) -> World {
        let w = without_glass(w);
        World {
            params: Params::from_current(&w.params),
            corals: Corals::from_current(&w.corals),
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
            growth_c: w.growth_c,
            best_amount: w.best_amount,
            best_slot: w.best_slot,
            events: w.events,
            plumes: w.plumes,
            plume: w.plume,
            plume_day: w.plume_day,
        }
    }
}

/// A tank of format 13 with the glass of format 14 added after both layers' slots: one bare tile
/// of film per `crate::glass` tile, its pore water the open water's, taken from the open water.
fn with_bare_glass(mut w: crate::world::World) -> crate::world::World {
    let (from, n) = (w.glass_base(), w.n_slots());
    for f in w.pore.f.iter_mut() {
        f.resize(n, 0.0);
    }
    for s in &mut w.reg.strains {
        s.pore_c.resize(n, 0.0);
        if !s.pore_si.is_empty() {
            s.pore_si.resize(n, 0.0);
        }
        s.active.resize(n.div_ceil(crate::net::BLOCK), false);
    }
    let vol = w.volumes();
    // the glass's water is the open water's: shared so that both hold the same concentration
    let glass_m3: f64 = vol.pore_water_m3[from..n].iter().sum();
    for f in 0..N_FIELDS {
        let conc = w.pool[f] / (vol.pool_m3 + glass_m3);
        for slot in from..n {
            let amount = conc * vol.pore_water_m3[slot];
            w.pore.f[f][slot] = amount;
            w.pool[f] -= amount;
        }
    }
    w
}

/// A current tank without its glass, as format 13 holds it: the glass's pore water goes to the
/// open water, and its film to the open water as particles (as `dynamics::bury` books a
/// strain's biomass).
pub(crate) fn without_glass(mut w: crate::world::World) -> crate::world::World {
    use crate::fields::Field;
    use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
    let from = w.glass_base();
    for f in 0..N_FIELDS {
        w.pool[f] += w.pore.f[f][from..].iter().sum::<f64>();
        w.pore.f[f].truncate(from);
    }
    for s in &mut w.reg.strains {
        let c: f64 = s.pore_c[from..].iter().sum();
        w.pool[Field::PomC as usize] += c;
        w.pool[Field::PomN as usize] += c * BIOMASS_N_PER_C;
        w.pool[Field::PomP as usize] += c * BIOMASS_P_PER_C;
        if s.pore_si.len() > from {
            w.pool[Field::Opal as usize] += s.pore_si[from..].iter().sum::<f64>();
            s.pore_si.truncate(from);
        }
        s.pore_c.truncate(from);
        s.active.truncate(from.div_ceil(crate::net::BLOCK));
    }
    for slot in w.best_slot.iter_mut() {
        if slot.is_some_and(|s| s >= from) {
            *slot = None;
        }
    }
    w
}
