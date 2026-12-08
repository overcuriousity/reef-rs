//! The world as format 8 stored it, read only to carry it over to the current format.
//!
//! Format 8 is the tank before rock cells had faces: a rock cell had a surface slot (the whole
//! outline of its pieces, drawn as the face) and an inside. Format 9 gives every rock cell a
//! face, the small drawn front face, after the insides; the surface becomes the hidden back,
//! and two parameters come with it (`physics.face_relief`, `light.back_share`). The field
//! order here is the order of the file: do not change it. Types that are stored today as they
//! were then are reused; a type that changes its stored form gets its format 8 copy here.

use serde::{Deserialize, Serialize};

use crate::config::WorldConfig;
use crate::coral::Corals;
use crate::current::Current;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{LightField, N_BANDS, TankClock};
use crate::params::{CoralParams, EquipmentParams, LiveRock, Microbe, Organic, PlumeParams, Start};
use crate::plume::{Plume, PlumeDay};
use crate::strain::Registry;

/// What the upgrade says it changed, for `reef migrate`.
pub const NOTE: &str = "format 8 upgraded to 9: every rock cell has a drawn face, which takes its share of the films and the water from the rock's surface, now its hidden back";

/// The area of a rock cell's drawn face per projected area that a tank of format 8 gets
/// (changelog, 2026-12-08, films on the rock's drawn face).
pub const FACE_RELIEF: f64 = 2.0;
/// The share of the face light the hidden back of the rock gets in a tank of format 8.
pub const BACK_SHARE: f64 = 0.1;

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

#[derive(Clone, Serialize, Deserialize)]
pub struct LightParams {
    pub scatter: f64,
    pub scatter_reach: f64,
    pub pigment_peak: f64,
    pub cdom_a440: f64,
    pub cdom_slope: f64,
    pub pom_atten: f64,
    pub water_abs: [f64; 16],
    pub quantum_yield: f64,
    pub photoinhib_beta: f64,
}

/// The parameters as format 8 held them.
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
    /// The parameters as format 9 holds them: every value as the tank held it, and the face's
    /// relief and the back's share of the light at their frozen values.
    fn upgrade(self) -> crate::params::Params {
        let ph = self.physics;
        let l = self.light;
        crate::params::Params {
            physics: crate::params::Physics {
                rho_sw: ph.rho_sw,
                salinity: ph.salinity,
                porosity_rock: ph.porosity_rock,
                porosity_sand: ph.porosity_sand,
                d_solute: ph.d_solute,
                surface_rock: ph.surface_rock,
                surface_sand: ph.surface_sand,
                flush_rock: ph.flush_rock,
                flush_sand: ph.flush_sand,
                rock_sigma: ph.rock_sigma,
                rock_surface_share: ph.rock_surface_share,
                face_relief: FACE_RELIEF,
                bl_delta0: ph.bl_delta0,
                bl_min: ph.bl_min,
                bl_max: ph.bl_max,
                bl_front: ph.bl_front,
                return_flow: ph.return_flow,
                mean_flow: ph.mean_flow,
                k_gas: ph.k_gas,
                pco2_room: ph.pco2_room,
                room_temp: ph.room_temp,
                thermal_tau_h: ph.thermal_tau_h,
                evap_per_day: ph.evap_per_day,
            },
            organic: self.organic,
            microbe: self.microbe,
            live_rock: self.live_rock,
            start: self.start,
            light: crate::params::LightParams {
                scatter: l.scatter,
                scatter_reach: l.scatter_reach,
                pigment_peak: l.pigment_peak,
                cdom_a440: l.cdom_a440,
                cdom_slope: l.cdom_slope,
                pom_atten: l.pom_atten,
                water_abs: l.water_abs,
                quantum_yield: l.quantum_yield,
                photoinhib_beta: l.photoinhib_beta,
                back_share: BACK_SHARE,
            },
            equipment: self.equipment,
            coral: self.coral,
            plume: self.plume,
        }
    }

    #[cfg(test)]
    pub(crate) fn from_current(p: &crate::params::Params) -> Params {
        let ph = &p.physics;
        let l = &p.light;
        Params {
            physics: Physics {
                rho_sw: ph.rho_sw,
                salinity: ph.salinity,
                porosity_rock: ph.porosity_rock,
                porosity_sand: ph.porosity_sand,
                d_solute: ph.d_solute,
                surface_rock: ph.surface_rock,
                surface_sand: ph.surface_sand,
                flush_rock: ph.flush_rock,
                flush_sand: ph.flush_sand,
                rock_sigma: ph.rock_sigma,
                rock_surface_share: ph.rock_surface_share,
                bl_delta0: ph.bl_delta0,
                bl_min: ph.bl_min,
                bl_max: ph.bl_max,
                bl_front: ph.bl_front,
                return_flow: ph.return_flow,
                mean_flow: ph.mean_flow,
                k_gas: ph.k_gas,
                pco2_room: ph.pco2_room,
                room_temp: ph.room_temp,
                thermal_tau_h: ph.thermal_tau_h,
                evap_per_day: ph.evap_per_day,
            },
            organic: p.organic.clone(),
            microbe: p.microbe.clone(),
            live_rock: p.live_rock.clone(),
            start: p.start.clone(),
            light: LightParams {
                scatter: l.scatter,
                scatter_reach: l.scatter_reach,
                pigment_peak: l.pigment_peak,
                cdom_a440: l.cdom_a440,
                cdom_slope: l.cdom_slope,
                pom_atten: l.pom_atten,
                water_abs: l.water_abs,
                quantum_yield: l.quantum_yield,
                photoinhib_beta: l.photoinhib_beta,
            },
            equipment: p.equipment.clone(),
            coral: p.coral.clone(),
            plume: p.plume.clone(),
        }
    }
}

/// The saved fields of a format 8 world, in the file's order. Its per-slot stores hold, per
/// layer, the porous slots and then the insides, and no faces.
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
    pub(crate) growth_c: Vec<f64>,
    pub(crate) best_amount: Vec<f64>,
    pub(crate) best_slot: Vec<Option<usize>>,
    pub(crate) events: Vec<Event>,
    pub corals: Corals,
    pub plumes: bool,
    pub plume: Plume,
    pub(crate) plume_day: PlumeDay,
}

impl World {
    /// What must hold before faces can be added: every per-slot store as long as the layers'
    /// porous slots and insides together.
    pub(crate) fn check_slots(&self) -> Result<(), String> {
        let n = |g: &Grid| g.n_porous() + g.n_inside();
        let want = n(&self.grid) + n(&self.front);
        if self.pore.f.iter().any(|f| f.len() != want) || self.reg.strains.iter().any(|s| s.pore_c.len() != want) {
            return Err(format!("a store per slot does not hold the {want} slots of a format 8 tank"));
        }
        if self.best_slot.iter().flatten().any(|s| *s >= want) {
            return Err(format!("best growth is recorded in a slot beyond the {want} of a format 8 tank"));
        }
        Ok(())
    }

    /// The tank in the current format: everything as it was, and every rock cell a face that
    /// takes its share of its back's water and films (`World::add_faces`); with what the
    /// upgrade says it changed (`NOTE`). The light is not set: `World::from_bytes` rebuilds it.
    pub(crate) fn upgrade(self) -> (crate::world::World, Vec<String>) {
        let mut world = crate::world::World {
            cfg: self.cfg,
            step: self.step,
            clock: self.clock,
            grid: self.grid,
            front: self.front,
            current: self.current,
            pool: self.pool,
            pore: self.pore,
            temp_c: self.temp_c,
            volume_factor: self.volume_factor,
            reg: self.reg,
            equip: self.equip,
            ledger: self.ledger,
            light: LightField::default(),
            light_front: LightField::default(),
            faces: Default::default(),
            direct: Default::default(),
            light_epoch: 0,
            light_profile: self.light_profile,
            params: self.params.upgrade(),
            growth_c: self.growth_c,
            best_amount: self.best_amount,
            best_slot: self.best_slot,
            events: self.events,
            corals: self.corals,
            plumes: self.plumes,
            plume: self.plume,
            plume_day: self.plume_day,
            cache: None,
        };
        world.add_faces();
        (world, vec![NOTE.to_string()])
    }

    /// A current tank as format 8 stored it, for tests of the upgrade: each face's water and
    /// films go back to its back, and the faces' slots are dropped.
    #[cfg(test)]
    pub(crate) fn from_current(w: &crate::world::World) -> World {
        let mut w = w.clone();
        w.remove_faces();
        World {
            cfg: w.cfg.clone(),
            step: w.step,
            clock: w.clock.clone(),
            grid: w.grid.clone(),
            front: w.front.clone(),
            current: w.current.clone(),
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
            corals: w.corals.clone(),
            plumes: w.plumes,
            plume: w.plume.clone(),
            plume_day: w.plume_day.clone(),
        }
    }
}
