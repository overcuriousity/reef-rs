//! The world as format 12 stored it, read only to carry it over to format 13 (`v13`).
//!
//! Format 12 is the tank whose current came from a push-and-pressure model of two pumps
//! (`physics.return_flow`, `physics.mean_flow`), whose particles settled the slower the faster
//! the water (`organic.u_settle`), and whose corals met a share of the current between their
//! branches (`coral.canopy_flow`). Format 13 solves the water (`crate::hydro`): the pumps are
//! jets, the `hydro` parameters are new, and a day's solve may be pending when the tank is
//! saved (changelog, 2026-12-09, the tank's flow). The field order here is the order of the
//! file: do not change it. Types that are stored today as they were then are reused; a type
//! that changes its stored form gets its format 12 copy here. Formats 9 to 11 stored these
//! types as format 12 did, so `v9`, `v10` and `v11` use these copies too.

use serde::{Deserialize, Serialize};

use super::v13::Corals;
use crate::config::{Layer, WorldConfig};
use super::v22::Current;
use crate::dynamics::Lost;
use crate::equipment::{Doser, Feeder, Heater, Skimmer, WaterChanger};
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{Lamp, LightField, Moonlight, N_BANDS, Schedule, TankClock};
use super::v21::{LightParams, Registry};
use crate::params::{EquipmentParams, LiveRock,  PlumeParams, Start};
use super::v23::Microbe;
use crate::plume::{Plume, PlumeDay};

/// What the upgrade says it changed, for `reef migrate`.
pub const NOTE: &str = "format 12 upgraded to 13: the water is solved as a fluid (the hydro parameters from the program's defaults; physics.return_flow, physics.mean_flow, organic.u_settle and coral.canopy_flow are gone); the pumps are the program's three jets (return, overflow, wavemaker) where the program places them; the current is solved anew with the tank's corals in it; particles settle and lift by the shear at the bed";

/// `coral.canopy_flow` as the program of format 12 set it by default: the value an upgrade
/// from an older format gave it.
pub const CANOPY_FLOW: f64 = 0.1;

/// The physical parameters as format 12 held them.
#[derive(Clone, Serialize, Deserialize)]
pub struct Physics {
    pub rho_sw: f64,
    pub salinity: f64,
    pub porosity_rock: f64,
    pub porosity_sand: f64,
    pub d_solute: f64,
    pub surface_rock: f64,
    pub surface_sand: f64,
    pub flush_rock: f64,
    pub flush_sand: f64,
    pub rock_sigma: f64,
    pub rock_surface_share: f64,
    pub face_relief: f64,
    pub bl_delta0: f64,
    pub bl_min: f64,
    pub bl_max: f64,
    pub bl_front: f64,
    pub return_flow: f64,
    pub mean_flow: f64,
    pub k_gas: f64,
    pub pco2_room: f64,
    pub room_temp: f64,
    pub thermal_tau_h: f64,
    pub evap_per_day: f64,
}

impl Physics {
    fn upgrade(self) -> crate::params::Physics {
        crate::params::Physics {
            rho_sw: self.rho_sw,
            salinity: self.salinity,
            porosity_rock: self.porosity_rock,
            porosity_sand: self.porosity_sand,
            d_solute: self.d_solute,
            surface_rock: self.surface_rock,
            surface_sand: self.surface_sand,
            flush_rock: self.flush_rock,
            flush_sand: self.flush_sand,
            rock_sigma: self.rock_sigma,
            rock_surface_share: self.rock_surface_share,
            face_relief: self.face_relief,
            bl_delta0: self.bl_delta0,
            bl_min: self.bl_min,
            bl_max: self.bl_max,
            bl_front: self.bl_front,
            k_gas: self.k_gas,
            pco2_room: self.pco2_room,
            room_temp: self.room_temp,
            thermal_tau_h: self.thermal_tau_h,
            evap_per_day: self.evap_per_day,
        }
    }

    /// The current physics with format 12's defaults for what it no longer has.
    #[cfg(test)]
    pub(crate) fn from_current(p: &crate::params::Physics) -> Physics {
        Physics {
            rho_sw: p.rho_sw,
            salinity: p.salinity,
            porosity_rock: p.porosity_rock,
            porosity_sand: p.porosity_sand,
            d_solute: p.d_solute,
            surface_rock: p.surface_rock,
            surface_sand: p.surface_sand,
            flush_rock: p.flush_rock,
            flush_sand: p.flush_sand,
            rock_sigma: p.rock_sigma,
            rock_surface_share: p.rock_surface_share,
            face_relief: p.face_relief,
            bl_delta0: p.bl_delta0,
            bl_min: p.bl_min,
            bl_max: p.bl_max,
            bl_front: p.bl_front,
            return_flow: 0.01,
            mean_flow: 0.10,
            k_gas: p.k_gas,
            pco2_room: p.pco2_room,
            room_temp: p.room_temp,
            thermal_tau_h: p.thermal_tau_h,
            evap_per_day: p.evap_per_day,
        }
    }
}

/// The organic parameters as format 12 held them.
#[derive(Clone, Serialize, Deserialize)]
pub struct Organic {
    pub k_hyd_pom: f64,
    pub k_domr: f64,
    pub k_opal: f64,
    pub lysis_pom: f64,
    pub lysis_labile: f64,
    pub lysis_refractory: f64,
    pub v_settle: f64,
    pub u_settle: f64,
    pub k_trap: f64,
    pub d_mix_sand: f64,
}

impl Organic {
    fn upgrade(self) -> crate::params::Organic {
        crate::params::Organic {
            k_hyd_pom: self.k_hyd_pom,
            k_domr: self.k_domr,
            k_opal: self.k_opal,
            lysis_pom: self.lysis_pom,
            lysis_labile: self.lysis_labile,
            lysis_refractory: self.lysis_refractory,
            v_settle: self.v_settle,
            k_trap: self.k_trap,
            d_mix_sand: self.d_mix_sand,
        }
    }

    #[cfg(test)]
    pub(crate) fn from_current(o: &crate::params::Organic) -> Organic {
        Organic {
            k_hyd_pom: o.k_hyd_pom,
            k_domr: o.k_domr,
            k_opal: o.k_opal,
            lysis_pom: o.lysis_pom,
            lysis_labile: o.lysis_labile,
            lysis_refractory: o.lysis_refractory,
            v_settle: o.v_settle,
            u_settle: 0.05,
            k_trap: o.k_trap,
            d_mix_sand: o.d_mix_sand,
        }
    }
}

/// The coral parameters as format 12 held them.
#[derive(Clone, Serialize, Deserialize)]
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
    pub canopy_flow: f64,
}

impl CoralParams {
    fn upgrade(self) -> crate::params::CoralParams {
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

    #[cfg(test)]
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
            canopy_flow: CANOPY_FLOW,
        }
    }
}

/// The parameters as format 12 held them.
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
}

impl Params {
    fn upgrade(self) -> crate::params::Params {
        crate::params::Params {
            physics: self.physics.upgrade(),
            organic: self.organic.upgrade(),
            microbe: self.microbe.upgrade(),
            live_rock: self.live_rock,
            start: self.start,
            light: self.light.upgrade(),
            equipment: self.equipment,
            coral: self.coral.upgrade(),
            plume: self.plume,
            hydro: crate::params::Params::default_params().hydro,
            animal: crate::params::Params::default_params().animal,
        }
    }

    #[cfg(test)]
    pub(crate) fn from_current(p: &crate::params::Params) -> Params {
        Params {
            physics: Physics::from_current(&p.physics),
            organic: Organic::from_current(&p.organic),
            microbe: Microbe::from_current(&p.microbe),
            live_rock: p.live_rock.clone(),
            start: p.start.clone(),
            light: LightParams::from_current(&p.light),
            equipment: p.equipment.clone(),
            coral: CoralParams::from_current(&p.coral),
            plume: p.plume.clone(),
        }
    }
}

/// A pump as format 12 held it: a point where water entered (positive strength) or left.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pump {
    pub x: usize,
    pub y: usize,
    pub strength: f64,
}

/// The equipment as format 12 held it.
#[derive(Clone, Serialize, Deserialize)]
pub struct Equipment {
    pub lamp: Lamp,
    pub lamp_caps: Vec<f64>,
    pub schedule: Schedule,
    pub heater: Heater,
    pub skimmer: Skimmer,
    pub doser: Doser,
    pub feeder: Feeder,
    pub changer: WaterChanger,
    pub pumps: Vec<Pump>,
    pub moon: Moonlight,
}

impl Equipment {
    /// The equipment with `pumps` in place of the old ones.
    fn upgrade(self, pumps: Vec<crate::flow::Pump>) -> crate::equipment::Equipment {
        crate::equipment::Equipment {
            lamp: self.lamp,
            lamp_caps: self.lamp_caps,
            schedule: self.schedule,
            heater: self.heater,
            skimmer: self.skimmer,
            doser: self.doser,
            feeder: self.feeder,
            changer: self.changer,
            pumps,
            moon: self.moon,
        }
    }

    #[cfg(test)]
    pub(crate) fn from_current(e: &crate::equipment::Equipment) -> Equipment {
        Equipment {
            lamp: e.lamp.clone(),
            lamp_caps: e.lamp_caps.clone(),
            schedule: e.schedule.clone(),
            heater: e.heater.clone(),
            skimmer: e.skimmer.clone(),
            doser: e.doser.clone(),
            feeder: e.feeder.clone(),
            changer: e.changer.clone(),
            pumps: e.pumps.iter().map(|p| Pump { x: p.x, y: p.y, strength: p.rate_m3_s }).collect(),
            moon: e.moon.clone(),
        }
    }
}

/// An event as format 12 held it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    Born { id: u32, parent: u32, step: u64, abilities: u8 },
    Extinct { id: u32, step: u64 },
    Culled { id: u32, step: u64 },
    Command { step: u64, text: String },
    FlowRefreshed { step: u64 },
    CoralDied { id: u32, step: u64, cause: String },
    CoralGrew { id: u32, step: u64, cells: u32 },
    CoralShrank { id: u32, step: u64, cells: u32 },
    SkeletonBecameRock { step: u64, layer: Layer, cells: u32 },
    CoralAdded { id: u32, step: u64, species: String },
    CoralRemoved { id: u32, step: u64 },
    CoralSpawned { parent: u32, child: u32, step: u64 },
    CoralSplit { parent: u32, child: u32, step: u64 },
    CoralAttacked { attacker: u32, victim: u32, step: u64, lost_c: f64 },
    PieceLetGo { parent: u32, piece: u32, step: u64 },
    PieceAttached { id: u32, step: u64, layer: Layer, x: u16, y: u16 },
    PieceLost { id: u32, step: u64, how: Lost },
}

impl Event {
    /// The event today. A refresh of the old current tells nothing of a solve: it reads as
    /// one that came to rest in no steps.
    pub(crate) fn upgrade(self) -> crate::dynamics::Event {
        use crate::dynamics::Event as E;
        match self {
            Event::Born { id, parent, step, abilities } => E::Born { id, parent, step, abilities },
            Event::Extinct { id, step } => E::Extinct { id, step },
            Event::Culled { id, step } => E::Culled { id, step },
            Event::Command { step, text } => E::Command { step, text },
            Event::FlowRefreshed { step } => E::FlowRefreshed { step, iterations: 0, converged: true },
            Event::CoralDied { id, step, cause } => E::CoralDied { id, step, cause },
            Event::CoralGrew { id, step, cells } => E::CoralGrew { id, step, cells },
            Event::CoralShrank { id, step, cells } => E::CoralShrank { id, step, cells },
            Event::SkeletonBecameRock { step, layer, cells } => E::SkeletonBecameRock { step, layer, cells },
            Event::CoralAdded { id, step, species } => E::CoralAdded { id, step, species },
            Event::CoralRemoved { id, step } => E::CoralRemoved { id, step },
            Event::CoralSpawned { parent, child, step } => E::CoralSpawned { parent, child, step },
            Event::CoralSplit { parent, child, step } => E::CoralSplit { parent, child, step },
            Event::CoralAttacked { attacker, victim, step, lost_c } => {
                E::CoralAttacked { attacker, victim, step, lost_c }
            }
            Event::PieceLetGo { parent, piece, step } => E::PieceLetGo { parent, piece, step },
            Event::PieceAttached { id, step, layer, x, y } => E::PieceAttached { id, step, layer, x, y },
            Event::PieceLost { id, step, how } => E::PieceLost { id, step, how },
        }
    }

    /// A current event as format 12 would have stored it; `None` for a kind it did not have.
    #[cfg(test)]
    pub(crate) fn from_current(e: &crate::dynamics::Event) -> Option<Event> {
        use crate::dynamics::Event as E;
        Some(match e.clone() {
            E::Born { id, parent, step, abilities } => Event::Born { id, parent, step, abilities },
            E::Extinct { id, step } => Event::Extinct { id, step },
            E::Culled { id, step } => Event::Culled { id, step },
            E::Command { step, text } => Event::Command { step, text },
            E::FlowRefreshed { step, .. } => Event::FlowRefreshed { step },
            E::CoralDied { id, step, cause } => Event::CoralDied { id, step, cause },
            E::CoralGrew { id, step, cells } => Event::CoralGrew { id, step, cells },
            E::CoralShrank { id, step, cells } => Event::CoralShrank { id, step, cells },
            E::SkeletonBecameRock { step, layer, cells } => Event::SkeletonBecameRock { step, layer, cells },
            E::CoralAdded { id, step, species } => Event::CoralAdded { id, step, species },
            E::CoralRemoved { id, step } => Event::CoralRemoved { id, step },
            E::CoralSpawned { parent, child, step } => Event::CoralSpawned { parent, child, step },
            E::CoralSplit { parent, child, step } => Event::CoralSplit { parent, child, step },
            E::CoralAttacked { attacker, victim, step, lost_c } => {
                Event::CoralAttacked { attacker, victim, step, lost_c }
            }
            E::PieceLetGo { parent, piece, step } => Event::PieceLetGo { parent, piece, step },
            E::PieceAttached { id, step, layer, x, y } => Event::PieceAttached { id, step, layer, x, y },
            E::PieceLost { id, step, how } => Event::PieceLost { id, step, how },
            E::PumpMoved { .. }
            | E::AnimalAdded { .. }
            | E::AnimalRemoved { .. }
            | E::PolypTorn { .. }
            | E::PolypDied { .. }
            | E::CoralNipped { .. } => return None,
        })
    }
}

/// The world as format 12 stored it: the fields `crate::world::World` saves, in its order.
#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    pub cfg: WorldConfig,
    pub step: u64,
    pub clock: TankClock,
    pub grid: Grid,
    pub front: Grid,
    pub current: Current,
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
    /// The tank in format 13: the same tank with the program's pumps, the `hydro` defaults,
    /// and its water solved anew with its corals in it; no solve pending. The solve needs the
    /// program's world, so the tank is built as one and written as format 13 stores it.
    pub fn upgrade(self) -> (super::v13::World, Vec<String>) {
        let params = self.params.upgrade();
        // format 13's pumps: the three jets
        let pumps = crate::flow::three_jets(&self.grid, &self.front, &self.cfg, &params.hydro);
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
            equip: self.equip.upgrade(pumps),
            ledger: self.ledger,
            light: LightField::default(),
            light_front: LightField::default(),
            faces: Default::default(),
            direct: Default::default(),
            light_epoch: 0,
            glass_epoch: 0,
            light_profile: self.light_profile,
            params,
            growth_c: self.growth_c,
            best_amount: self.best_amount,
            best_slot: self.best_slot,
            events: self.events.into_iter().map(Event::upgrade).collect(),
            corals: self.corals.upgrade(),
            animals: crate::animal::Animals::new(),
            plumes: self.plumes,
            plume: self.plume,
            plume_day: self.plume_day,
            food: Default::default(),
            keeper: None,
            cache: None,
        };
        let (current, _, _) = crate::hydro::solve_flow(&world.flow_input(), &world.params.hydro, None);
        world.current = current;
        (super::v13::World::from_world(world), vec![NOTE.to_string()])
    }

    /// A current world as format 12 would have stored it, for the tests of the upgrade.
    #[cfg(test)]
    pub fn from_current(w: &crate::world::World) -> World {
        // no format before 14 holds the glass
        let w = &super::v13::without_glass(w.clone());
        World {
            cfg: w.cfg.clone(),
            step: w.step,
            clock: w.clock.clone(),
            grid: w.grid.clone(),
            front: w.front.clone(),
            current: Current::from_current(w.current.clone()),
            pool: w.pool,
            pore: w.pore.clone(),
            temp_c: w.temp_c,
            volume_factor: w.volume_factor,
            reg: Registry::from_current(&w.reg),
            equip: Equipment::from_current(&w.equip),
            ledger: w.ledger,
            light_profile: w.light_profile.clone(),
            params: Params::from_current(&w.params),
            growth_c: w.growth_c.clone(),
            best_amount: w.best_amount.clone(),
            best_slot: w.best_slot.clone(),
            events: w.events.iter().filter_map(Event::from_current).collect(),
            corals: Corals::from_current(&w.corals),
            plumes: w.plumes,
            plume: w.plume.clone(),
            plume_day: w.plume_day.clone(),
        }
    }
}
