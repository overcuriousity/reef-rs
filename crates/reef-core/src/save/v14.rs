//! The world as format 14 stored it, read only to carry it over to the current format.
//!
//! Format 14 is stage 3's tank with three jets: the return, the overflow and one stream turbine
//! low on the right wall, and the rock solid through the rock layer's whole depth in the
//! water's solve. Format 15 adds a second, upper turbine and the `hydro` parameters
//! `upper_turnover_per_h` and `rock_top_share` (owner, 2026-12-09). The field order here is the
//! order of the file: do not change it. Types stored today as they were then are reused; a type
//! that changes its stored form gets its format 14 copy here. Format 13 stored its `hydro`
//! section as format 14 did, so `v13` uses this copy too. The animal, the forager and the list
//! holding them are stored by formats 14 and 15 alike, without the `on_face` flag format 16
//! added (animals-alive plan, 2026-12-09); `v15` uses these copies too.

use serde::{Deserialize, Serialize};

use crate::save::v17::ForagerBrain;
use crate::animal::rule::Dials;
use crate::animal::species::SCENT_LEN;
use crate::animal::{AnimalDay, Layer3};
use crate::config::WorldConfig;
use crate::save::v19::Corals;
use super::v22::Current;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{LightField, N_BANDS, TankClock};
use super::v13::CoralParams;
use crate::params::{EquipmentParams, LiveRock, Organic, Physics, PlumeParams, Start};
use super::v23::AnimalParams;
use super::v23::Microbe;
use crate::plume::{Plume, PlumeDay};
use crate::save::v21::{LightParams, Registry};

/// What the upgrade says it changed, for `reef migrate`.
pub const NOTE: &str = "format 14 upgraded to 15: a second stream turbine high on the left wall blows across the rock tops (hydro.upper_turnover_per_h from the program's defaults); the water's solve lets water past the rock's narrowing top (hydro.rock_top_share from the program's defaults); the current is solved anew";

/// The `hydro` parameters as formats 13 and 14 held them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hydro {
    pub nu: f64,
    pub kappa: f64,
    pub mix_len_max_m: f64,
    pub return_turnover_per_h: f64,
    pub turbine_turnover_per_h: f64,
    pub nozzle_m: f64,
    pub turbine_m: f64,
    pub coral_cd: f64,
    pub coral_frontal_per_m: f64,
    pub z0_m: f64,
    pub tau_settle_pa: f64,
    pub tau_lift_pa: f64,
    pub lift_rate: f64,
    pub depth_cells: [usize; 3],
    pub cell_merge: usize,
    pub tol: f64,
    pub max_iter: usize,
    pub apply_after_steps: u64,
}

impl Hydro {
    /// The section as format 15 holds it: every value as the tank held it, the new ones from
    /// the program's defaults.
    pub(crate) fn upgrade(self) -> crate::params::Hydro {
        let d = crate::params::Params::default_params().hydro;
        crate::params::Hydro {
            nu: self.nu,
            kappa: self.kappa,
            mix_len_max_m: self.mix_len_max_m,
            return_turnover_per_h: self.return_turnover_per_h,
            turbine_turnover_per_h: self.turbine_turnover_per_h,
            upper_turnover_per_h: d.upper_turnover_per_h,
            nozzle_m: self.nozzle_m,
            turbine_m: self.turbine_m,
            coral_cd: self.coral_cd,
            coral_frontal_per_m: self.coral_frontal_per_m,
            rock_top_share: d.rock_top_share,
            z0_m: self.z0_m,
            tau_settle_pa: self.tau_settle_pa,
            tau_lift_pa: self.tau_lift_pa,
            lift_rate: self.lift_rate,
            depth_cells: self.depth_cells,
            cell_merge: self.cell_merge,
            tol: self.tol,
            max_iter: self.max_iter,
            apply_after_steps: self.apply_after_steps,
        }
    }

    /// The section of a current tank as formats 13 and 14 stored it.
    pub(crate) fn from_current(h: &crate::params::Hydro) -> Hydro {
        Hydro {
            nu: h.nu,
            kappa: h.kappa,
            mix_len_max_m: h.mix_len_max_m,
            return_turnover_per_h: h.return_turnover_per_h,
            turbine_turnover_per_h: h.turbine_turnover_per_h,
            nozzle_m: h.nozzle_m,
            turbine_m: h.turbine_m,
            coral_cd: h.coral_cd,
            coral_frontal_per_m: h.coral_frontal_per_m,
            z0_m: h.z0_m,
            tau_settle_pa: h.tau_settle_pa,
            tau_lift_pa: h.tau_lift_pa,
            lift_rate: h.lift_rate,
            depth_cells: h.depth_cells,
            cell_merge: h.cell_merge,
            tol: h.tol,
            max_iter: h.max_iter,
            apply_after_steps: h.apply_after_steps,
        }
    }
}

/// The parameters as format 14 held them.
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
    pub animal: AnimalParams,
}

impl Params {
    fn upgrade(self) -> crate::params::Params {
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
            animal: self.animal.upgrade(),
        }
    }

    fn from_current(p: &crate::params::Params) -> Params {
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
            animal: AnimalParams::from_current(&p.animal),
        }
    }
}

/// An animal as formats 14 and 15 stored it: today's without `on_face`.
#[derive(Clone, Serialize, Deserialize)]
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
}

impl Animal {
    pub(crate) fn upgrade(self) -> crate::animal::Animal {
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
            on_face: false,
            female: true,
            mated_broods: crate::animal::breed::SPERMATOPHORE_BROODS,
            on_glass: false,
        }
    }

    pub(crate) fn from_current(a: crate::animal::Animal) -> Animal {
        Animal {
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
            harm: a.harm,
            signature: a.signature,
            dials: a.dials,
            on_surface: a.on_surface,
        }
    }
}

/// A forager as formats 14 and 15 stored it.
#[derive(Clone, Serialize, Deserialize)]
pub struct Forager {
    pub a: Animal,
    pub brain: ForagerBrain,
    pub on_glass: bool,
    pub gain: f32,
    pub blocked: bool,
}

/// The animals as formats 14 and 15 stored them (the species are not stored).
#[derive(Clone, Serialize, Deserialize)]
pub struct Animals {
    pub list: Vec<Animal>,
    pub foragers: Vec<Forager>,
    pub next_id: u64,
    pub today: AnimalDay,
    pub yesterday: AnimalDay,
}

impl Animals {
    pub(crate) fn upgrade(self) -> crate::animal::Animals {
        let mut out = crate::animal::Animals::new();
        out.list = self.list.into_iter().map(Animal::upgrade).collect();
        let defs = crate::animal::species::built_in_animals();
        out.foragers = self
            .foragers
            .into_iter()
            .map(|f| {
                let mut a = f.a.upgrade();
                a.dials = crate::behaviour::starting_dials(&defs.get(a.species as usize).map_or(&[][..], |d| &d.dials));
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
        out.today = self.today;
        out.yesterday = self.yesterday;
        out
    }

    pub(crate) fn from_current(a: crate::animal::Animals) -> Animals {
        Animals {
            list: a.list.into_iter().map(Animal::from_current).collect(),
            foragers: a
                .foragers
                .into_iter()
                .map(|f| Forager {
                    on_glass: f.a.on_glass,
                    a: Animal::from_current(f.a),
                    brain: ForagerBrain::new(crate::save::v17::ForagerNet::naive(), None),
                    gain: 0.0,
                    blocked: f.blocked,
                })
                .collect(),
            next_id: a.next_id,
            today: a.today,
            yesterday: a.yesterday,
        }
    }
}

/// The world as format 14 stored it: the fields `crate::world::World` saves, in its order.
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
    /// The tank as the program holds it, which `save::upgrade_v14_to_v15` writes as format 15:
    /// everything as it is, the new `hydro` parameters from the
    /// program's defaults, the upper turbine added where the program places it (unless the tank
    /// has two turbines already), no solve pending, and its water solved anew. The light is not
    /// set: `World::from_bytes` rebuilds it.
    pub fn upgrade(self) -> (crate::world::World, Vec<String>) {
        let mut world = crate::world::World {
            cfg: self.cfg,
            step: self.step,
            clock: self.clock,
            grid: self.grid,
            front: self.front,
            current: self.current.upgrade(),
            pending_flow: None,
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
            animals: self.animals.upgrade(),
            plumes: self.plumes,
            plume: self.plume,
            plume_day: self.plume_day,
            food: Default::default(),
            keeper: None,
            cache: None,
        };
        let turbines = world.equip.pumps.iter().filter(|p| p.kind == crate::flow::PumpKind::Turbine).count();
        if turbines < 2 {
            let upper = crate::flow::upper_turbine(&world.grid, &world.cfg, &world.params.hydro);
            world.equip.pumps.push(upper);
        }
        let (current, _, _) = crate::hydro::solve_flow(&world.flow_input(), &world.params.hydro, None);
        world.current = current;
        (world, vec![NOTE.to_string()])
    }

    /// A current tank as format 14 stores it: the `hydro` values format 15 added left out. `v13`
    /// writes its upgrade so, and the tests their tanks of format 14.
    pub fn from_world(mut w: crate::world::World) -> World {
        super::v21::drop_shells_into_ledger(&w.animals, &mut w.ledger);
        World {
            params: Params::from_current(&w.params),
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
            corals: Corals::from_current(&w.corals),
            animals: Animals::from_current(w.animals),
            plumes: w.plumes,
            plume: w.plume,
            plume_day: w.plume_day,
        }
    }
}
