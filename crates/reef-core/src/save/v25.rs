//! Format 25: before the plating Montipora (2026-12-12, design 2026-12-12-montipora-design.md).
//!
//! Differences from format 26:
//! - `coral::species::Stony` had no `level_deg` and no `plate_rise_deg`: the frozen `Stony`
//!   here, the `SpeciesDef` holding it and the `Corals` holding those (read by formats 22 to 25).
//! - The animals and the parameters as format 26 stored them (`v26::Animals`, `v26::Params`).
//!
//! Upgrading format 25 -> 26 gives every stony species of the tank `level_deg` and
//! `plate_rise_deg` 0, so its colonies grow as they did, and adds the program's species the
//! tank does not hold (the plating Montipora) after its own, so they can be bought; no colony
//! of them is placed. Nothing else changes.

use serde::{Deserialize, Serialize};

use super::v26::{Animals, Params};
use crate::behaviour::DialDef;
use crate::config::WorldConfig;
use crate::coral::rule::CoralRule;
use crate::coral::species::{Body, BodyPlan, ColourForm, Soft, built_in};
use crate::coral::{Colony, DayTotals, Occupancy, drift};
use crate::current::Current;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{N_BANDS, TankClock};
use crate::net::Net;
use crate::plume::{Plume, PlumeDay};
use crate::strain::Registry;

pub const NOTE: &str = "format 25 upgraded to 26: the stony corals gain the numbers of a plate's levelling (0 for a branching coral, which grows as before); the program's plating Montipora (montipora_capricornis) joins the tank's species and can be bought; nothing else changes";

/// A stony coral's numbers as formats 22 to 25 stored them: today's without the plate's.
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
    pub brood_cooldown_days: f64,
}

impl Stony {
    /// Today's numbers, the plate's taken from `known` (the program's species of the same name)
    /// or 0 (a branching coral, which does not level out).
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
            brood_cooldown_days: self.brood_cooldown_days,
            level_deg: known.map_or(0.0, |k| k.level_deg),
            plate_rise_deg: known.map_or(0.0, |k| k.plate_rise_deg),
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
            brood_cooldown_days: s.brood_cooldown_days,
        }
    }
}

/// A coral species as formats 22 to 25 stored it.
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
    pub(crate) fn upgrade(self, known: &[crate::coral::species::SpeciesDef]) -> crate::coral::species::SpeciesDef {
        let hit = known.iter().find(|d| d.name == self.name && d.plan == self.plan).and_then(|d| d.stony.as_ref());
        crate::coral::species::SpeciesDef {
            name: self.name,
            latin: self.latin,
            origin: self.origin,
            plan: self.plan,
            rule: self.rule,
            dials: self.dials,
            forms: self.forms,
            body: self.body,
            stony: self.stony.map(|s| s.upgrade(hit)),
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
            rule: d.rule,
            dials: d.dials.clone(),
            forms: d.forms.clone(),
            body: d.body.clone(),
            stony: d.stony.as_ref().map(Stony::from_current),
            soft: d.soft.clone(),
            stock: d.stock.clone(),
        }
    }
}

/// The corals as formats 22 to 25 stored them.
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
    /// The corals as the program holds them, their species as stored (no species added); a
    /// species of the program's name and plan takes the program's plate numbers.
    pub(crate) fn upgrade(self) -> crate::coral::Corals {
        let known = built_in();
        crate::coral::Corals {
            species: self.species.into_iter().map(|s| s.upgrade(&known)).collect(),
            colonies: self.colonies,
            next_id: self.next_id,
            adrift: self.adrift,
            occ: self.occ,
            today: self.today,
            yesterday: self.yesterday,
            today_by_species: Vec::new(),
            yesterday_by_species: Vec::new(),
        }
    }

    pub(crate) fn from_current(c: crate::coral::Corals) -> Corals {
        Corals {
            // (no format before 27 knew an anemone)
            species: c.species.iter().filter(|d| d.plan != crate::coral::species::BodyPlan::Anemone).map(SpeciesDef::from_current).collect(),
            colonies: c.colonies,
            next_id: c.next_id,
            adrift: c.adrift,
            occ: c.occ,
            today: c.today,
            yesterday: c.yesterday,
        }
    }
}

/// The species of the program that `species` does not hold, by name, in the program's order,
/// but the anemones: format 26 knew none (format 27 adds them, `v26`).
pub(crate) fn missing_species(species: &[crate::coral::species::SpeciesDef]) -> Vec<crate::coral::species::SpeciesDef> {
    built_in()
        .into_iter()
        .filter(|p| p.plan != BodyPlan::Anemone && !species.iter().any(|s| s.name == p.name))
        .collect()
}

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
    /// The tank as the program holds it, which `save::upgrade_v25_to_v26` writes as format 26
    /// (`v26::World::from_world`):
    /// everything as it is, and the program's species it lacks added after its own. The light
    /// is not set: `World::from_bytes` rebuilds it, and the sheets with it.
    pub fn upgrade(self) -> (crate::world::World, Vec<String>) {
        let mut world = self.into_world();
        let added = missing_species(&world.corals.species);
        world.corals.species.extend(added);
        (world, vec![NOTE.to_string()])
    }

    /// The tank as stored, field for field: what the older formats' upgrades build on.
    pub(crate) fn into_world(self) -> crate::world::World {
        crate::world::World {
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
            corals: self.corals.upgrade(),
            animals: self.animals.upgrade(),
            plumes: self.plumes,
            plume: self.plume,
            plume_day: self.plume_day,
            food: Default::default(),
            keeper: None,
            cache: None,
        }
    }

    /// A current tank as format 25 stores it, its stony species without the plate's numbers.
    /// The upgrade from 24 writes its result so, and the tests their tanks of format 25.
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
            params: Params::from_current(&w.params),
            growth_c: w.growth_c,
            best_amount: w.best_amount,
            best_slot: w.best_slot,
            events: w.events,
            corals: Corals::from_current(w.corals),
            animals: Animals::from_current(w.animals),
            plumes: w.plumes,
            plume: w.plume,
            plume_day: w.plume_day,
        }
    }
}
