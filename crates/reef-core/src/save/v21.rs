//! Format 21 (identical wire layout to format 20): before the 2026-12-10 species audit fixes.
//!
//! Differences from format 22:
//! - `LightParams` had `scatter_reach: f64` (dropped in v22).
//! - `Strain` had no `pool_si` or `pore_si`.
//! - `coral::Colony` had no `last_spawn_step`.
//! - `coral::species::Body` had `k_tan`, `k_no3`, `k_po4` (dropped) and no `temp_min`.
//! - `coral::species::Stony` had no `brood_cooldown_days`.
//! - `animal::Animal` had no `female` or `mated_broods`.
//! - `animal::Forager` had `female: bool` (moved to `Animal`) and no `shell_mol`.
//! - `animal::Animals` had no `shells: Vec<EmptyShell>`.
//!
//! Upgrading format 21 -> 22 also heals legacy prod state:
//! - strips doubled `def.scent` from `Animal::signature` and `Cohort::signature`,
//! - resets bogus accumulated `harm` to `0.0` across `list`, `foragers`, and `pools`,
//! - initializes `Forager::shell_mol` (booking `shell_elements` in `ledger.imported`),
//! - assigns deterministic sex & `mated_broods` on swarm copepods,
//! - sheds hostless bare-skeleton coral symbionts (`host_c == 0 && sym_c > 0`) to open-water
//!   `PomC/PomN/PomP` (preserving exact 6-element stoichiometry),
//! - refreshes coral species attack/dial defaults for `pulsing_xenia` and new fields.

use serde::{Deserialize, Serialize};

use super::v28::{Pool, all};
use crate::animal::rule::RuleState;
use crate::animal::species::{SCENT_LEN, built_in_animals};
use crate::animal::{AnimalDay, Layer3, shell_elements};
use crate::save::v27::SpawnWater;
use crate::behaviour::{DialDef, Dials};
use crate::config::{Layer, WorldConfig};
use crate::coral::controller::CoralBehaviour;
use crate::coral::drift;
use crate::coral::rule::CoralRule;
use crate::coral::species::{BodyPlan, ColourForm, Soft, built_in};
use crate::coral::{CoralCell, DayTotals, Occupancy, Stalk, Tip};
use super::v22::Current;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::light::{N_BANDS, TankClock};
use crate::fields::{Field, N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C, Ledger};
use crate::net::Net;
use super::v13::CoralParams;
use crate::params::{EquipmentParams, Hydro, LiveRock, Organic, Physics, PlumeParams, Start};
use super::v23::AnimalParams;
use super::v23::Microbe;
use crate::plume::{Plume, PlumeDay};
use crate::strain::{Ability, LineageRecord, Pigment};

pub const NOTE: &str = "format 21 upgraded to 22: stripped doubled scent signatures, reset legacy harm, initialized Trochus shells and Tisbe sex/mating, shed hostless coral symbionts into detritus, initialized diatom silica fields, and updated species/light parameters";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LightParams {
    pub scatter: f64,
    pub scatter_reach: f64,
    pub pigment_peak: f64,
    pub symbiont_peak: f64,
    pub cdom_a440: f64,
    pub cdom_slope: f64,
    pub pom_atten: f64,
    pub water_abs: [f64; 16],
    pub quantum_yield: f64,
    pub photoinhib_beta: f64,
    pub back_share: f64,
}

impl LightParams {
    pub(crate) fn upgrade(self) -> crate::params::LightParams {
        crate::params::LightParams {
            scatter: self.scatter,
            pigment_peak: self.pigment_peak,
            symbiont_peak: self.symbiont_peak,
            cdom_a440: self.cdom_a440,
            cdom_slope: self.cdom_slope,
            pom_atten: self.pom_atten,
            water_abs: self.water_abs,
            quantum_yield: self.quantum_yield,
            photoinhib_beta: self.photoinhib_beta,
            back_share: self.back_share,
        }
    }

    pub(crate) fn from_current(l: &crate::params::LightParams) -> LightParams {
        LightParams {
            scatter: l.scatter,
            scatter_reach: 0.0,
            pigment_peak: l.pigment_peak,
            symbiont_peak: l.symbiont_peak,
            cdom_a440: l.cdom_a440,
            cdom_slope: l.cdom_slope,
            pom_atten: l.pom_atten,
            water_abs: l.water_abs,
            quantum_yield: l.quantum_yield,
            photoinhib_beta: l.photoinhib_beta,
            back_share: l.back_share,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    pub animal: AnimalParams,
}

impl Params {
    pub(crate) fn upgrade(self) -> crate::params::Params {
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
            hydro: self.hydro,
            animal: self.animal.upgrade(),
        }
    }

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
            hydro: p.hydro.clone(),
            animal: AnimalParams::from_current(&p.animal),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Strain {
    pub id: u32,
    pub parent: Option<u32>,
    pub born_step: u64,
    pub abilities: u8,
    pub pigment: Pigment,
    pub net: Net,
    pub pool_c: f64,
    pub pore_c: Vec<f64>,
    pub active: Vec<bool>,
}

impl Strain {
    fn upgrade(self) -> crate::strain::Strain {
        let pore_si = if self.abilities & Ability::Shell.bit() != 0 {
            vec![0.0; self.pore_c.len()]
        } else {
            Vec::new()
        };
        crate::strain::Strain {
            id: self.id,
            parent: self.parent,
            born_step: self.born_step,
            abilities: self.abilities,
            pigment: self.pigment,
            net: self.net,
            pool_c: self.pool_c,
            pore_c: self.pore_c,
            pool_si: 0.0,
            pore_si,
            active: self.active,
        }
    }

    fn from_current(s: &crate::strain::Strain) -> Strain {
        Strain {
            id: s.id,
            parent: s.parent,
            born_step: s.born_step,
            abilities: s.abilities,
            pigment: s.pigment,
            net: s.net.clone(),
            pool_c: s.pool_c,
            pore_c: s.pore_c.clone(),
            active: s.active.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Registry {
    pub strains: Vec<Strain>,
    pub next_id: u32,
    pub ancestors: Vec<LineageRecord>,
}

impl Registry {
    pub(crate) fn upgrade(self) -> crate::strain::Registry {
        crate::strain::Registry {
            strains: self.strains.into_iter().map(Strain::upgrade).collect(),
            next_id: self.next_id,
            ancestors: self.ancestors,
        }
    }

    pub(crate) fn from_current(r: &crate::strain::Registry) -> Registry {
        Registry {
            strains: r.strains.iter().map(Strain::from_current).collect(),
            next_id: r.next_id,
            ancestors: r.ancestors.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    pub catch_copepods: f64,
}

impl Body {
    pub(crate) fn upgrade(self, known: Option<&crate::coral::species::Body>, is_xenia: bool) -> crate::coral::species::Body {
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
            temp_min: known.map_or(18.0, |k| k.temp_min),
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
            reach_cells: if is_xenia { 0.0 } else { self.reach_cells },
            attack_rate: if is_xenia { 0.0 } else { self.attack_rate },
            attack_cost: if is_xenia { 0.0 } else { self.attack_cost },
            sym_loss: self.sym_loss,
            reserve_max: self.reserve_max,
            sym_remnant: self.sym_remnant,
            dom_uptake_m_per_day: self.dom_uptake_m_per_day,
            po4_reach: self.po4_reach,
            catch_copepods: self.catch_copepods,
        }
    }

    pub(crate) fn from_current(b: &crate::coral::species::Body) -> Body {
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
            k_tan: 1e-4,
            k_no3: 1e-4,
            k_po4: 1e-5,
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
            catch_copepods: b.catch_copepods,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    pub mature_cells: f64,
}

impl Stony {
    pub(crate) fn upgrade(self, known: Option<&crate::coral::species::Stony>) -> crate::coral::species::Stony {
        crate::coral::species::Stony {
            calc_k: self.calc_k,
            calc_n: self.calc_n,
            calc_dark: self.calc_dark,
            calc_light_half: self.calc_light_half,
            cost_calc_kj: self.cost_calc_kj,
            skel_density: self.skel_density,
            skel_fill: self.skel_fill,
            branch_radius_cells: self.branch_radius_cells,
            fork_every_cells: self.fork_every_cells,
            fork_half_angle_deg: self.fork_half_angle_deg,
            phototropism_deg: self.phototropism_deg,
            light_gain: self.light_gain,
            mature_cells: self.mature_cells,
            brood_cooldown_days: known.map_or(29.5, |k| k.brood_cooldown_days),
            level_deg: 0.0,
            plate_rise_deg: 0.0,
        }
    }

    pub(crate) fn from_current(s: &crate::coral::species::Stony) -> Stony {
        Stony {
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
            mature_cells: s.mature_cells,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpeciesDef {
    pub name: String,
    pub latin: String,
    pub origin: String,
    pub plan: BodyPlan,
    pub rule: CoralRule,
    pub dials: Vec<DialDef>,
    pub forms: Vec<ColourForm>,
    pub body: Body,
    pub stony: Option<Stony>,
    pub soft: Option<Soft>,
    pub stock: Vec<Net>,
}

impl SpeciesDef {
    fn upgrade(mut self, known: &[crate::coral::species::SpeciesDef]) -> crate::coral::species::SpeciesDef {
        let hit = known.iter().find(|d| d.name == self.name);
        let is_xenia = self.name == "pulsing_xenia";
        if is_xenia {
            for d in &mut self.dials {
                if d.name == "pulse_dark" && (d.start - 0.95).abs() < 1e-6 {
                    d.start = 0.05;
                }
            }
        }
        crate::coral::species::SpeciesDef {
            name: self.name,
            latin: self.latin,
            origin: self.origin,
            plan: self.plan,
            rule: self.rule,
            dials: self.dials,
            forms: self.forms,
            body: self.body.upgrade(hit.map(|h| &h.body), is_xenia),
            stony: self.stony.map(|s| s.upgrade(hit.and_then(|h| h.stony.as_ref()))),
            soft: self.soft,
            anemone: None,
            stock: self.stock,
            sheet: Default::default(),
            scent: Default::default(),
        }
    }

    fn from_current(d: &crate::coral::species::SpeciesDef) -> SpeciesDef {
        SpeciesDef {
            name: d.name.clone(),
            latin: d.latin.clone(),
            origin: d.origin.clone(),
            plan: d.plan,
            rule: d.rule,
            dials: d.dials.clone(),
            forms: d.forms.clone(),
            body: Body::from_current(&d.body),
            stony: d.stony.as_ref().map(Stony::from_current),
            soft: d.soft.clone(),
            stock: d.stock.clone(),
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
    pub behaviour: CoralBehaviour,
    pub cells: Vec<CoralCell>,
    pub tips: Vec<Tip>,
    pub stalks: Vec<Stalk>,
    pub depth_m: f64,
    pub reserve_c: f64,
    pub skeleton_mol: f64,
    pub alive: bool,
}

impl Colony {
    fn upgrade(mut self, shed_c: &mut f64) -> crate::coral::Colony {
        // Heal hostless bare-skeleton cells (`host_c == 0.0 && sym_c > 0.0`) by shedding
        // orphaned symbionts into open-water detritus (exact 6-element conservation).
        for cell in &mut self.cells {
            if cell.host_c == 0.0 && cell.sym_c > 0.0 {
                *shed_c += cell.sym_c;
                cell.sym_c = 0.0;
            }
        }
        crate::coral::Colony {
            id: self.id,
            species: self.species,
            form: self.form,
            parent: self.parent,
            born_step: self.born_step,
            layer: self.layer,
            behaviour: self.behaviour,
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

    fn from_current(c: &crate::coral::Colony) -> Colony {
        Colony {
            id: c.id,
            species: c.species,
            form: c.form,
            parent: c.parent,
            born_step: c.born_step,
            layer: c.layer,
            behaviour: c.behaviour.clone(),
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
pub struct Corals {
    pub species: Vec<SpeciesDef>,
    pub colonies: Vec<Colony>,
    pub next_id: u32,
    pub adrift: Vec<drift::Piece>,
    pub occ: [Occupancy; 2],
    pub today: DayTotals,
    pub yesterday: DayTotals,
}

impl Corals {
    fn upgrade(self, shed_c: &mut f64) -> crate::coral::Corals {
        let known = built_in();
        crate::coral::Corals {
            species: self.species.into_iter().map(|s| s.upgrade(&known)).collect(),
            colonies: self.colonies.into_iter().map(|c| c.upgrade(shed_c)).collect(),
            next_id: self.next_id,
            adrift: self.adrift,
            occ: self.occ,
            today: self.today,
            yesterday: self.yesterday,
            today_by_species: Vec::new(),
            yesterday_by_species: Vec::new(),
        }
    }

    fn from_current(c: &crate::coral::Corals) -> Corals {
        Corals {
            // (no format before 27 knew an anemone)
            species: c.species.iter().filter(|d| d.plan != crate::coral::species::BodyPlan::Anemone).map(SpeciesDef::from_current).collect(),
            colonies: c.colonies.iter().map(Colony::from_current).collect(),
            next_id: c.next_id,
            adrift: c.adrift.clone(),
            occ: c.occ.clone(),
            today: c.today,
            yesterday: c.yesterday,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Animal {
    pub id: u64,
    pub species: u16,
    pub stage: u8,
    pub layer: Layer3,
    pub x: f32,
    pub y: f32,
    pub heading: f32,
    pub c: f64,
    pub reserve: f64,
    pub age_s: f64,
    pub since_meal_s: f64,
    pub brood_s: f64,
    pub harm: f32,
    pub signature: [f32; SCENT_LEN],
    pub dials: Dials,
    pub on_surface: bool,
    pub on_face: bool,
}

impl Animal {
    pub fn carbon(&self) -> f64 {
        self.c + self.reserve
    }

    pub(crate) fn upgrade_raw(self) -> crate::animal::Animal {
        crate::animal::Animal {
            hiding: Default::default(),
            id: self.id,
            species: self.species,
            stage: self.stage,
            layer: self.layer,
            x: self.x,
            y: self.y,
            heading: self.heading,
            c: self.c,
            reserve: self.reserve,
            age_s: self.age_s,
            since_meal_s: self.since_meal_s,
            brood_s: self.brood_s,
            harm: self.harm,
            signature: self.signature,
            dials: self.dials,
            on_surface: self.on_surface,
            on_face: self.on_face,
            female: true,
            mated_broods: 0,
            on_glass: false,
        }
    }

    pub(crate) fn from_current(x: &crate::animal::Animal) -> Animal {
        Animal {
            id: x.id,
            species: x.species,
            stage: x.stage,
            layer: x.layer,
            x: x.x,
            y: x.y,
            heading: x.heading,
            c: x.c,
            reserve: x.reserve,
            age_s: x.age_s,
            since_meal_s: x.since_meal_s,
            brood_s: x.brood_s,
            harm: x.harm,
            signature: x.signature,
            dials: x.dials,
            on_surface: x.on_surface,
            on_face: x.on_face,
        }
    }
}

/// Balances dropped format-22 shell CaCO3 against `ledger.imported` when converting a
/// current-format `World` down into an older save format that does not carry `shell_mol`.
pub(crate) fn drop_shells_into_ledger(animals: &crate::animal::Animals, ledger: &mut Ledger) {
    let mut mol = 0.0;
    for f in &animals.foragers {
        mol += f.shell_mol;
    }
    for s in &animals.shells {
        mol += s.shell_mol;
    }
    if mol > 0.0 {
        ledger.imported.add(shell_elements(mol).scaled(-1.0));
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Forager {
    pub a: Animal,
    pub state: RuleState,
    pub on_glass: bool,
    pub blocked: bool,
    pub female: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Animals {
    pub list: Vec<Animal>,
    pub foragers: Vec<Forager>,
    pub next_id: u64,
    pub water: SpawnWater,
    pub pools: Vec<Pool>,
    pub today: AnimalDay,
    pub yesterday: AnimalDay,
}

/// Strips a doubled `def.scent` prefix from a legacy `signature` when the signature carries
/// `def.scent` baked in (dot(sig, scent) / ||scent||^2 > 0.5). Zero-mean signatures stay intact.
fn strip_doubled_scent(sig: &mut [f32; SCENT_LEN], scent: &[f32; SCENT_LEN]) {
    let norm2: f32 = scent.iter().map(|&s| s * s).sum();
    if norm2 <= 0.0 {
        return;
    }
    let dot: f32 = sig.iter().zip(scent).map(|(&a, &b)| a * b).sum();
    if dot / norm2 > 0.5 {
        for (a, &b) in sig.iter_mut().zip(scent) {
            *a -= b;
        }
    }
}

impl Animals {
    pub(crate) fn upgrade_raw(self) -> crate::animal::Animals {
        let defs = built_in_animals();
        crate::animal::Animals {
            nursery: Default::default(),
            defs,
            list: self.list.into_iter().map(Animal::upgrade_raw).collect(),
            foragers: self
                .foragers
                .into_iter()
                .map(|f| {
                    let mut a = f.a.upgrade_raw();
                    a.female = f.female;
                    crate::animal::Forager {
                        a: crate::animal::Animal { on_glass: f.on_glass, ..a },
                        state: f.state,
                        blocked: f.blocked,
                        shell_mol: 0.0,
                        bone_mol: 0.0,
                        crab: None,
                        fish: None,
                        slug: None, prey: Default::default(),
                    }
                })
                .collect(),
            next_id: self.next_id,
            water: self.water.upgrade(),
            pools: all(self.pools),
            shells: Vec::new(),
            corpses: Vec::new(),
            polyps: Vec::new(),
            today: self.today,
            yesterday: self.yesterday,
            today_by_species: Vec::new(),
            yesterday_by_species: Vec::new(),
        }
    }

    pub(crate) fn upgrade(self, seed: u64, ledger: &mut Ledger) -> crate::animal::Animals {
        let defs = built_in_animals();
        let list = self
            .list
            .into_iter()
            .map(|mut a| {
                let def = defs.get(a.species as usize);
                if let Some(d) = def {
                    strip_doubled_scent(&mut a.signature, &d.scent);
                }
                let female_share = def.map_or(0.5, |d| d.body.female_share);
                let female = crate::animal::spawn::draw_female(seed, a.id, female_share);
                let adult = def.and_then(|d| d.stages.get(a.stage as usize)).is_some_and(|s| s.breeds);
                let mated_broods = if female && adult { crate::animal::breed::SPERMATOPHORE_BROODS } else { 0 };
                crate::animal::Animal {
                    hiding: Default::default(),
                    id: a.id,
                    species: a.species,
                    stage: a.stage,
                    layer: a.layer,
                    x: a.x,
                    y: a.y,
                    heading: a.heading,
                    c: a.c,
                    reserve: a.reserve,
                    age_s: a.age_s,
                    since_meal_s: a.since_meal_s,
                    brood_s: a.brood_s,
                    harm: 0.0,
                    signature: a.signature,
                    dials: a.dials,
                    on_surface: a.on_surface,
                    on_face: a.on_face,
                    female,
                    mated_broods,
                    on_glass: false,
                }
            })
            .collect();

        let foragers = self
            .foragers
            .into_iter()
            .map(|mut f| {
                let def = defs.get(f.a.species as usize);
                if let Some(d) = def {
                    strip_doubled_scent(&mut f.a.signature, &d.scent);
                }
                let shell_mol = def.map_or(0.0, |d| f.a.c.max(0.0) * d.body.shell_mol_per_c);
                if shell_mol > 0.0 {
                    ledger.imported.add(shell_elements(shell_mol));
                }
                crate::animal::Forager {
                    a: crate::animal::Animal {
                        hiding: Default::default(),
                        id: f.a.id,
                        species: f.a.species,
                        stage: f.a.stage,
                        layer: f.a.layer,
                        x: f.a.x,
                        y: f.a.y,
                        heading: f.a.heading,
                        c: f.a.c,
                        reserve: f.a.reserve,
                        age_s: f.a.age_s,
                        since_meal_s: f.a.since_meal_s,
                        brood_s: f.a.brood_s,
                        harm: 0.0,
                        signature: f.a.signature,
                        dials: f.a.dials,
                        on_surface: f.a.on_surface,
                        on_face: f.a.on_face,
                        female: f.female,
                        mated_broods: 0,
                        on_glass: f.on_glass,
                    },
                    state: f.state,
                    blocked: f.blocked,
                    shell_mol,
                    bone_mol: 0.0,
                    crab: None,
                    fish: None,
                    slug: None, prey: Default::default(),
                }
            })
            .collect();

        let mut water = self.water.upgrade();
        for c in &mut water.cohorts {
            if let Some(d) = defs.get(c.species as usize) {
                strip_doubled_scent(&mut c.signature, &d.scent);
            }
        }

        let mut pools = self.pools;
        for p in &mut pools {
            p.young.harm = 0.0;
            p.adult.harm = 0.0;
        }

        crate::animal::Animals {
            nursery: Default::default(),
            defs,
            list,
            foragers,
            next_id: self.next_id,
            water,
            pools: all(pools),
            shells: Vec::new(),
            corpses: Vec::new(),
            polyps: Vec::new(),
            today: self.today,
            yesterday: self.yesterday,
            today_by_species: Vec::new(),
            yesterday_by_species: Vec::new(),
        }
    }

    pub(crate) fn from_current(a: &crate::animal::Animals) -> Animals {
        let to_animal = |x: &crate::animal::Animal| Animal {
            id: x.id,
            species: x.species,
            stage: x.stage,
            layer: x.layer,
            x: x.x,
            y: x.y,
            heading: x.heading,
            c: x.c,
            reserve: x.reserve,
            age_s: x.age_s,
            since_meal_s: x.since_meal_s,
            brood_s: x.brood_s,
            harm: x.harm,
            signature: x.signature,
            dials: x.dials,
            on_surface: x.on_surface,
            on_face: x.on_face,
        };
        Animals {
            list: a.list.iter().map(to_animal).collect(),
            foragers: a
                .foragers
                .iter()
                .map(|f| Forager {
                    a: to_animal(&f.a),
                    state: f.state,
                    on_glass: f.a.on_glass,
                    blocked: f.blocked,
                    female: f.a.female,
                })
                .collect(),
            next_id: a.next_id,
            water: SpawnWater::from_current(a.water.clone()),
            pools: all(a.pools.clone()),
            today: a.today.clone(),
            yesterday: a.yesterday.clone(),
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
    pub fn upgrade(mut self) -> (crate::world::World, Vec<String>) {
        let mut shed_c = 0.0;
        let corals = self.corals.upgrade(&mut shed_c);
        if shed_c > 0.0 {
            self.pool[Field::PomC as usize] += shed_c;
            self.pool[Field::PomN as usize] += shed_c * BIOMASS_N_PER_C;
            self.pool[Field::PomP as usize] += shed_c * BIOMASS_P_PER_C;
        }
        let animals = self.animals.upgrade(self.cfg.seed, &mut self.ledger);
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
            light: Default::default(),
            light_front: Default::default(),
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
            corals,
            animals,
            plumes: self.plumes,
            plume: self.plume,
            plume_day: self.plume_day,
            food: Default::default(),
            keeper: None,
            cache: None,
        };
        (world, vec![NOTE.to_string()])
    }

    pub fn from_world(mut w: crate::world::World) -> World {
        drop_shells_into_ledger(&w.animals, &mut w.ledger);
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
}
