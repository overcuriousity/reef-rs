//! The world as format 9 stored it, read only to carry it over to the current format.
//!
//! Format 9 is the tank in which carbon fixed by light paid the full cost of building biomass
//! from food, and the corals' symbionts absorbed with the free algae's pigment peak. Format 10
//! adds two parameters: `microbe.cost_photo`, the cost of building biomass from carbon fixed by
//! light, and `light.symbiont_peak`, the symbionts' own absorption (changelog, 2026-12-08, the
//! algae against their culture). The field order here is the order of the file: do not change
//! it. Types that are stored today as they were then are reused; a type that changes its
//! stored form gets its format 9 copy here.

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
use crate::params::{CoralParams, EquipmentParams, Kinetics, LiveRock, Organic, Physics, PlumeParams, Start};
use crate::plume::{Plume, PlumeDay};
use crate::strain::Registry;

/// What the upgrade says it changed, for `reef migrate`.
pub const NOTE: &str = "format 9 upgraded to 10: carbon fixed by light is built in at the cost of growth respiration (microbe.cost_photo), and the corals' symbionts keep their own absorption (light.symbiont_peak, the tank's former light.pigment_peak)";

/// The cost of building biomass from carbon fixed by light that a tank of format 9 gets
/// (changelog, 2026-12-08).
pub const COST_PHOTO: f64 = 144.0;

#[derive(Clone, Serialize, Deserialize)]
pub struct Microbe {
    pub maint: f64,
    pub q10: f64,
    pub carry_frac: f64,
    pub run_frac: f64,
    pub dormant_maint: f64,
    pub cost_het: f64,
    pub cost_auto: f64,
    pub cost_no3: f64,
    pub cost_no2: f64,
    pub cost_nfix: f64,
    pub mortality: f64,
    pub b_max: f64,
    pub k_tan_assim: f64,
    pub k_no3_assim: f64,
    pub k_no2_assim: f64,
    pub k_po4: f64,
    pub k_si: f64,
    pub si_per_c: f64,
    pub shell_saving: f64,
    pub k_attach: f64,
    pub k_detach: f64,
    pub d_bio: f64,
    pub seed_c: f64,
    pub mut_rate: f64,
    pub mut_sigma: f64,
    pub mut_frac: f64,
    pub p_gain: f64,
    pub p_loss: f64,
    pub mutant_share: f64,
    pub extinct_c: f64,
    pub max_strains: usize,
    pub graze_assimilated: f64,
    pub graze_egested: f64,
    pub graze_refuge: f64,
    pub graze_crowding: f64,
    pub kin: Kinetics,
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
    pub back_share: f64,
}

/// The parameters as format 9 held them.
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
        let m = self.microbe;
        let l = self.light;
        crate::params::Params {
            physics: self.physics,
            organic: self.organic,
            microbe: crate::params::Microbe {
                maint: m.maint,
                q10: m.q10,
                carry_frac: m.carry_frac,
                run_frac: m.run_frac,
                dormant_maint: m.dormant_maint,
                cost_het: m.cost_het,
                cost_photo: COST_PHOTO,
                cost_auto: m.cost_auto,
                cost_no3: m.cost_no3,
                cost_no2: m.cost_no2,
                cost_nfix: m.cost_nfix,
                mortality: m.mortality,
                b_max: m.b_max,
                k_tan_assim: m.k_tan_assim,
                k_no3_assim: m.k_no3_assim,
                k_no2_assim: m.k_no2_assim,
                k_po4: m.k_po4,
                k_si: m.k_si,
                si_per_c: m.si_per_c,
                shell_saving: m.shell_saving,
                k_attach: m.k_attach,
                k_detach: m.k_detach,
                d_bio: m.d_bio,
                seed_c: m.seed_c,
                mut_rate: m.mut_rate,
                mut_sigma: m.mut_sigma,
                mut_frac: m.mut_frac,
                p_gain: m.p_gain,
                p_loss: m.p_loss,
                mutant_share: m.mutant_share,
                extinct_c: m.extinct_c,
                max_strains: m.max_strains,
                graze_assimilated: m.graze_assimilated,
                graze_egested: m.graze_egested,
                graze_refuge: m.graze_refuge,
                graze_crowding: m.graze_crowding,
                kin: m.kin,
            },
            live_rock: self.live_rock,
            start: self.start,
            light: crate::params::LightParams {
                scatter: l.scatter,
                scatter_reach: l.scatter_reach,
                pigment_peak: l.pigment_peak,
                // the symbionts go on absorbing as they did
                symbiont_peak: l.pigment_peak,
                cdom_a440: l.cdom_a440,
                cdom_slope: l.cdom_slope,
                pom_atten: l.pom_atten,
                water_abs: l.water_abs,
                quantum_yield: l.quantum_yield,
                photoinhib_beta: l.photoinhib_beta,
                back_share: l.back_share,
            },
            equipment: self.equipment,
            coral: self.coral,
            plume: self.plume,
        }
    }

    #[cfg(test)]
    pub(crate) fn from_current(p: &crate::params::Params) -> Params {
        let m = &p.microbe;
        let l = &p.light;
        Params {
            physics: p.physics.clone(),
            organic: p.organic.clone(),
            microbe: Microbe {
                maint: m.maint,
                q10: m.q10,
                carry_frac: m.carry_frac,
                run_frac: m.run_frac,
                dormant_maint: m.dormant_maint,
                cost_het: m.cost_het,
                cost_auto: m.cost_auto,
                cost_no3: m.cost_no3,
                cost_no2: m.cost_no2,
                cost_nfix: m.cost_nfix,
                mortality: m.mortality,
                b_max: m.b_max,
                k_tan_assim: m.k_tan_assim,
                k_no3_assim: m.k_no3_assim,
                k_no2_assim: m.k_no2_assim,
                k_po4: m.k_po4,
                k_si: m.k_si,
                si_per_c: m.si_per_c,
                shell_saving: m.shell_saving,
                k_attach: m.k_attach,
                k_detach: m.k_detach,
                d_bio: m.d_bio,
                seed_c: m.seed_c,
                mut_rate: m.mut_rate,
                mut_sigma: m.mut_sigma,
                mut_frac: m.mut_frac,
                p_gain: m.p_gain,
                p_loss: m.p_loss,
                mutant_share: m.mutant_share,
                extinct_c: m.extinct_c,
                max_strains: m.max_strains,
                graze_assimilated: m.graze_assimilated,
                graze_egested: m.graze_egested,
                graze_refuge: m.graze_refuge,
                graze_crowding: m.graze_crowding,
                kin: m.kin.clone(),
            },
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
                back_share: l.back_share,
            },
            equipment: p.equipment.clone(),
            coral: p.coral.clone(),
            plume: p.plume.clone(),
        }
    }
}

/// The world as format 9 stored it: the fields `crate::world::World` saves, in its order.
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
    /// The tank in the current format: the same tank, with the two new parameters.
    pub fn upgrade(self) -> (crate::world::World, Vec<String>) {
        let world = crate::world::World {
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
        (world, vec![NOTE.to_string()])
    }

    /// A current world as format 9 would have stored it, for the tests of the upgrade.
    #[cfg(test)]
    pub fn from_current(w: &crate::world::World) -> World {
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
            ledger: w.ledger.clone(),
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
