//! Format 26: before Aiptasia (2026-12-19, stage 3 patch 4, design
//! 2026-12-13-stage3-patch4-aiptasia-design.md).
//!
//! Differences from format 27:
//! - `coral::species::SpeciesDef` had no `anemone`: the frozen `SpeciesDef` here, and the
//!   `Corals` holding those (read by format 26).
//! - `animal::Animals` had no `polyps`: the frozen `Animals` here (read by formats 25 and 26).
//! - `params::CoralParams` had no `touch_close_at`: `Params` here holds `v13::CoralParams`, the
//!   coral section as formats 13 to 26 stored it (the layout of formats 25 and 26).
//! - Enum variants appended last (`BodyPlan::Anemone`, `CoralRule::Anemone`,
//!   `CoralBehaviour::Polyp`, `Event::PolypTorn`, `Event::PolypDied`) read old data unchanged;
//!   the animal species are not saved (`World::from_bytes` fills them), so the polyp's species
//!   and the new animal fields need no upgrade.
//!
//! Upgrading format 26 -> 27 gives the coral section the program's `touch_close_at`, adds the
//! program's anemone species after the tank's own (as the plating Montipora was added by
//! format 26) and puts one adult polyp on lit live rock (`World::seed_rock_polyps`), paid from
//! the pores' dead material, as an established tank gets Aiptasia: one hitchhiker (owner,
//! 2026-12-13). A tank with too little dead material gets none. Nothing else changes.

use serde::{Deserialize, Serialize};

use super::v28::{Animal, Pool, all};
use crate::animal::{AnimalDay, EmptyShell};
use crate::save::v27::SpawnWater;
use crate::behaviour::DialDef;
use crate::config::WorldConfig;
use crate::coral::rule::CoralRule;
use crate::coral::species::{Body, BodyPlan, ColourForm, Soft, Stony, built_in};
use crate::coral::{Colony, DayTotals, Occupancy, drift};
use crate::current::Current;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{N_BANDS, TankClock};
use crate::net::Net;
use crate::params::{AnimalParams, EquipmentParams, Hydro, LightParams, LiveRock, Microbe, Organic, Physics, PlumeParams, Start};
use crate::plume::{Plume, PlumeDay};
use crate::strain::Registry;

use super::v13::CoralParams;
use super::v27::Forager;

pub const NOTE: &str = "format 26 upgraded to 27: Aiptasia joins the tank (the anemone coral species and the polyp animal); one adult polyp is put on lit live rock, paid from the rock's dead material, and none where too little dead material lies; nothing else changes";

/// The parameters as formats 25 and 26 stored them: today's without `coral.touch_close_at`.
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
    /// Today's parameters: `touch_close_at` from the program's defaults.
    pub(crate) fn upgrade(self) -> crate::params::Params {
        crate::params::Params {
            physics: self.physics,
            organic: self.organic,
            microbe: self.microbe,
            live_rock: self.live_rock,
            start: self.start,
            light: self.light,
            equipment: self.equipment,
            coral: self.coral.upgrade(),
            plume: self.plume,
            hydro: self.hydro,
            animal: self.animal,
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
            equipment: p.equipment.clone(),
            coral: CoralParams::from_current(&p.coral),
            plume: p.plume.clone(),
            hydro: p.hydro.clone(),
            animal: p.animal.clone(),
        }
    }
}

/// A coral species as format 26 stored it: today's without `anemone`.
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
    pub(crate) fn upgrade(self) -> crate::coral::species::SpeciesDef {
        crate::coral::species::SpeciesDef {
            name: self.name,
            latin: self.latin,
            origin: self.origin,
            plan: self.plan,
            rule: self.rule,
            dials: self.dials,
            forms: self.forms,
            body: self.body,
            stony: self.stony,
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
            stony: d.stony.clone(),
            soft: d.soft.clone(),
            stock: d.stock.clone(),
        }
    }
}

/// The corals as format 26 stored them.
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
    /// The corals as the program holds them, their species as stored (no species added).
    pub(crate) fn upgrade(self) -> crate::coral::Corals {
        crate::coral::Corals {
            species: self.species.into_iter().map(SpeciesDef::upgrade).collect(),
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
            species: c.species.iter().filter(|d| d.plan != BodyPlan::Anemone).map(SpeciesDef::from_current).collect(),
            colonies: c.colonies,
            next_id: c.next_id,
            adrift: c.adrift,
            occ: c.occ,
            today: c.today,
            yesterday: c.yesterday,
        }
    }
}

/// Every animal as formats 25 and 26 stored them: today's without `polyps`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Animals {
    pub list: Vec<Animal>,
    pub foragers: Vec<Forager>,
    pub next_id: u64,
    pub water: SpawnWater,
    pub pools: Vec<Pool>,
    pub shells: Vec<EmptyShell>,
    pub today: AnimalDay,
    pub yesterday: AnimalDay,
}

impl Animals {
    /// The animals as the program holds them, no polyp among them. The species are not set:
    /// `World::from_bytes` fills them.
    pub(crate) fn upgrade(self) -> crate::animal::Animals {
        crate::animal::Animals {
            list: all(self.list),
            foragers: self.foragers.into_iter().map(Forager::upgrade).collect(),
            next_id: self.next_id,
            water: self.water.upgrade(),
            pools: all(self.pools),
            shells: self.shells,
            polyps: Vec::new(),
            today: self.today,
            yesterday: self.yesterday,
            ..Default::default()
        }
    }

    /// Current animals as formats 25 and 26 store them: without the polyps (no format before
    /// 27 knew one).
    pub(crate) fn from_current(a: crate::animal::Animals) -> Animals {
        Animals {
            list: all(a.list),
            foragers: Forager::all_from_current(a.foragers),
            next_id: a.next_id,
            water: SpawnWater::from_current(a.water),
            pools: all(a.pools),
            shells: a.shells,
            today: a.today,
            yesterday: a.yesterday,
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

/// The tank as format 27 holds it (`save::upgrade_v26_to_v27`): the program's `touch_close_at`,
/// the program's anemone species after the tank's own, and one adult polyp on lit live rock,
/// paid from the pores' dead material, or none where too little lies. The light is not set:
/// `World::from_bytes` rebuilds it.
pub fn upgrade(old: World) -> crate::world::World {
    let mut world = old.into_world();
    let added: Vec<_> = built_in()
        .into_iter()
        .filter(|p| p.plan == BodyPlan::Anemone && !world.corals.species.iter().any(|s| s.name == p.name))
        .collect();
    world.corals.species.extend(added);
    // (the polyp's species is the program's, as `World::from_bytes` sets them)
    world.animals.defs = crate::animal::species::built_in_animals();
    world.seed_rock_polyps(1, true);
    world
}

impl World {
    /// The tank as stored, field for field, with today's parameters: what the older formats'
    /// upgrades build on.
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

    /// A current tank as format 26 stores it: no anemone species, no polyp, the coral section
    /// without `touch_close_at`. The upgrade from 25 writes its result so, and the tests their
    /// tanks of format 26.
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
