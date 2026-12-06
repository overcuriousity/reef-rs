//! The world as format 2 stored it, read only to carry it over to the current format.
//!
//! Format 2 had one slot per rock or sand cell and no rock insides, and its parameters lacked
//! `physics.rock_sigma`, `physics.rock_surface_share`, `physics.bl_front`, `organic.k_trap` and
//! `organic.d_mix_sand`. Everything else is stored as it is today, so those types are reused.
//! The field order here is the order of the file: do not change it.

use serde::{Deserialize, Serialize};

use super::v3::Equipment;
use super::v5::EquipmentParams;
use crate::config::WorldConfig;
use crate::dynamics::Event;
use crate::fields::{N_FIELDS, PoreFields};
use crate::flow::Flow;
use crate::inventory::Ledger;
use crate::light::{LightField, TankClock};
use crate::params::{LightParams, LiveRock, Microbe, Start};
use crate::strain::Registry;

#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    pub cfg: WorldConfig,
    pub step: u64,
    pub clock: TankClock,
    pub grid: Grid,
    pub flow: Flow,
    pub pool: [f64; N_FIELDS],
    /// One entry per porous cell.
    pub pore: PoreFields,
    pub temp_c: f64,
    pub volume_factor: f64,
    /// Every strain's `pore_c` has one entry per porous cell, `active` one per block of them.
    pub reg: Registry,
    pub equip: Equipment,
    pub ledger: Ledger,
    pub light: LightField,
    pub params: Params,
    pub growth_c: Vec<f64>,
    pub best_amount: Vec<f64>,
    pub best_slot: Vec<Option<usize>>,
    pub events: Vec<Event>,
}

/// The grid without its list of rock insides.
#[derive(Clone, Serialize, Deserialize)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    pub kinds: Vec<u8>,
    pub slot_of_cell: Vec<u32>,
    pub cell_of_slot: Vec<u32>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Params {
    pub physics: Physics,
    pub organic: Organic,
    pub microbe: Microbe,
    pub live_rock: LiveRock,
    pub start: Start,
    pub light: LightParams,
    pub equipment: EquipmentParams,
}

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
    pub bl_delta0: f64,
    pub bl_min: f64,
    pub bl_max: f64,
    pub return_flow: f64,
    pub mean_flow: f64,
    pub k_gas: f64,
    pub pco2_room: f64,
    pub room_temp: f64,
    pub thermal_tau_h: f64,
    pub evap_per_day: f64,
}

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
}

impl World {
    /// Checks what `World::from_v2` relies on: a grid whose numbering fits its cells, and pore
    /// water, strains and blocks sized for its porous cells. The upgraded world is checked in
    /// full when it is loaded.
    pub(crate) fn check(&self) -> Result<(), String> {
        let g = &self.grid;
        crate::grid::Grid::from_v2(g.w, g.h, g.kinds.clone(), g.slot_of_cell.clone(), g.cell_of_slot.clone())?;
        let n = g.cell_of_slot.len();
        for (f, field) in self.pore.f.iter().enumerate() {
            if field.len() != n {
                return Err(format!("pore water field {f} has {} entries, not {n}", field.len()));
            }
        }
        for s in &self.reg.strains {
            if s.pore_c.len() != n {
                return Err(format!("strain {} in rock and sand has {} entries, not {n}", s.id, s.pore_c.len()));
            }
        }
        if let Some(slot) = self.best_slot.iter().flatten().find(|slot| **slot >= n) {
            return Err(format!("best growth is recorded in slot {slot} of {n}"));
        }
        Ok(())
    }
}

impl Params {
    /// The current parameters: these values, and the defaults for those format 2 lacked.
    pub(crate) fn upgrade(self) -> crate::params::Params {
        let d = crate::params::Params::default_params();
        let (p, o) = (self.physics, self.organic);
        crate::params::Params {
            physics: crate::params::Physics {
                rho_sw: p.rho_sw,
                salinity: p.salinity,
                porosity_rock: p.porosity_rock,
                porosity_sand: p.porosity_sand,
                d_solute: p.d_solute,
                surface_rock: p.surface_rock,
                surface_sand: p.surface_sand,
                flush_rock: p.flush_rock,
                flush_sand: p.flush_sand,
                rock_sigma: d.physics.rock_sigma,
                rock_surface_share: d.physics.rock_surface_share,
                bl_delta0: p.bl_delta0,
                bl_min: p.bl_min,
                bl_max: p.bl_max,
                bl_front: d.physics.bl_front,
                return_flow: p.return_flow,
                mean_flow: p.mean_flow,
                k_gas: p.k_gas,
                pco2_room: p.pco2_room,
                room_temp: p.room_temp,
                thermal_tau_h: p.thermal_tau_h,
                evap_per_day: p.evap_per_day,
            },
            organic: crate::params::Organic {
                k_hyd_pom: o.k_hyd_pom,
                k_domr: o.k_domr,
                k_opal: o.k_opal,
                lysis_pom: o.lysis_pom,
                lysis_labile: o.lysis_labile,
                lysis_refractory: o.lysis_refractory,
                v_settle: o.v_settle,
                u_settle: o.u_settle,
                k_trap: d.organic.k_trap,
                d_mix_sand: d.organic.d_mix_sand,
            },
            microbe: self.microbe,
            live_rock: self.live_rock,
            start: self.start,
            light: self.light,
            equipment: self.equipment.upgrade(),
            coral: d.coral,
        }
    }
}

/// Format 2 parameters from current ones, dropping what format 2 lacked. Tests write format 2
/// files with it.
#[cfg(test)]
impl From<&crate::params::Params> for Params {
    fn from(n: &crate::params::Params) -> Params {
        let (p, o) = (&n.physics, &n.organic);
        Params {
            physics: Physics {
                rho_sw: p.rho_sw,
                salinity: p.salinity,
                porosity_rock: p.porosity_rock,
                porosity_sand: p.porosity_sand,
                d_solute: p.d_solute,
                surface_rock: p.surface_rock,
                surface_sand: p.surface_sand,
                flush_rock: p.flush_rock,
                flush_sand: p.flush_sand,
                bl_delta0: p.bl_delta0,
                bl_min: p.bl_min,
                bl_max: p.bl_max,
                return_flow: p.return_flow,
                mean_flow: p.mean_flow,
                k_gas: p.k_gas,
                pco2_room: p.pco2_room,
                room_temp: p.room_temp,
                thermal_tau_h: p.thermal_tau_h,
                evap_per_day: p.evap_per_day,
            },
            organic: Organic {
                k_hyd_pom: o.k_hyd_pom,
                k_domr: o.k_domr,
                k_opal: o.k_opal,
                lysis_pom: o.lysis_pom,
                lysis_labile: o.lysis_labile,
                lysis_refractory: o.lysis_refractory,
                v_settle: o.v_settle,
                u_settle: o.u_settle,
            },
            microbe: n.microbe.clone(),
            live_rock: n.live_rock.clone(),
            start: n.start.clone(),
            light: n.light.clone(),
            equipment: EquipmentParams::from_current(&n.equipment),
        }
    }
}
