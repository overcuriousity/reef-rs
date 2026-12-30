//! Format 23: before the bristle worms (2026-12-11, stage 3 patch 3).
//!
//! Differences from format 24:
//! - `params::AnimalParams` had no `worms_per_l_rock`: the frozen `AnimalParams` here is the
//!   section as formats 14 to 23 stored it, and every older format reads it through this type.
//! - `params::Microbe` had `graze_crowding`, the grazers' stand-in death, removed everywhere in
//!   format 24 (owner, 2026-12-11): the frozen `Microbe` here, read by formats 11 to 23.
//! - So `params::Params` held those sections (`Params` here, the layout of formats 22 and 23).
//!
//! Upgrading format 23 -> 24 gives the tank the program's worm density and puts a few bristle
//! worms into its rock and sand (`World::seed_worms_share` at `MIGRATED_WORM_SHARE` of what a
//! new tank's rock brings, owner 2026-12-11), paid from the dead material in the pores as a new
//! tank's are; they multiply from there. No other animal is added.

use serde::{Deserialize, Serialize};

use super::v24::Animals;
use crate::config::WorldConfig;
use super::v25::Corals;
use crate::current::Current;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{N_BANDS, TankClock};
use super::v13::CoralParams;
use crate::params::{EquipmentParams, Hydro, Kinetics, LightParams, LiveRock, Organic, Physics, PlumeParams, Start};
use crate::plume::{Plume, PlumeDay};
use crate::strain::Registry;
use crate::world::MIGRATED_WORM_SHARE;

pub const NOTE: &str = "format 23 upgraded to 24: the rock and sand get a few bristle worms (Capitella), a hundredth of what a new tank's rock brings, paid from the dead material in the pores, and grazers no longer die of their own crowding (microbe.graze_crowding is gone); nothing else changes";

/// The grazers' crowding death rate formats 9 to 23 held (`microbe.graze_crowding`, m³ per
/// mol C per day), which a tank of the current format no longer has: what a current tank is
/// written with in those formats.
pub const GRAZE_CROWDING: f64 = 0.1;

/// The microbes' section of the parameters as formats 11 to 23 stored it: today's with
/// `graze_crowding`, the stand-in death of grazers removed in format 24.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Microbe {
    pub maint: f64,
    pub maint_photo: f64,
    pub q10: f64,
    pub carry_frac: f64,
    pub run_frac: f64,
    pub dormant_maint: f64,
    pub cost_het: f64,
    pub cost_photo: f64,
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

impl Microbe {
    /// The program's section: the crowding death dropped.
    pub(crate) fn upgrade(self) -> crate::params::Microbe {
        crate::params::Microbe {
            maint: self.maint,
            maint_photo: self.maint_photo,
            q10: self.q10,
            carry_frac: self.carry_frac,
            run_frac: self.run_frac,
            dormant_maint: self.dormant_maint,
            cost_het: self.cost_het,
            cost_photo: self.cost_photo,
            cost_auto: self.cost_auto,
            cost_no3: self.cost_no3,
            cost_no2: self.cost_no2,
            cost_nfix: self.cost_nfix,
            mortality: self.mortality,
            b_max: self.b_max,
            k_tan_assim: self.k_tan_assim,
            k_no3_assim: self.k_no3_assim,
            k_no2_assim: self.k_no2_assim,
            k_po4: self.k_po4,
            k_si: self.k_si,
            si_per_c: self.si_per_c,
            shell_saving: self.shell_saving,
            k_attach: self.k_attach,
            k_detach: self.k_detach,
            d_bio: self.d_bio,
            seed_c: self.seed_c,
            mut_rate: self.mut_rate,
            mut_sigma: self.mut_sigma,
            mut_frac: self.mut_frac,
            p_gain: self.p_gain,
            p_loss: self.p_loss,
            mutant_share: self.mutant_share,
            extinct_c: self.extinct_c,
            max_strains: self.max_strains,
            graze_assimilated: self.graze_assimilated,
            graze_egested: self.graze_egested,
            graze_refuge: self.graze_refuge,
            kin: self.kin,
        }
    }

    pub(crate) fn from_current(m: &crate::params::Microbe) -> Microbe {
        Microbe {
            maint: m.maint,
            maint_photo: m.maint_photo,
            q10: m.q10,
            carry_frac: m.carry_frac,
            run_frac: m.run_frac,
            dormant_maint: m.dormant_maint,
            cost_het: m.cost_het,
            cost_photo: m.cost_photo,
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
            graze_crowding: GRAZE_CROWDING,
            kin: m.kin.clone(),
        }
    }
}

/// The animals' section of the parameters as formats 14 to 23 stored it: today's without
/// `worms_per_l_rock`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnimalParams {
    pub mutation_sigma: f64,
    pub scent_reach_cells: f64,
    pub scent_individual: f64,
    pub copepods_per_l_rock: f64,
    pub max_foragers: usize,
}

impl AnimalParams {
    /// The program's section: the worm density from the program's parameters.
    pub(crate) fn upgrade(self) -> crate::params::AnimalParams {
        crate::params::AnimalParams {
            mutation_sigma: self.mutation_sigma,
            scent_reach_cells: self.scent_reach_cells,
            scent_individual: self.scent_individual,
            copepods_per_l_rock: self.copepods_per_l_rock,
            worms_per_l_rock: crate::params::Params::default_params().animal.worms_per_l_rock,
            amphipods_per_l_rock: crate::params::Params::default_params().animal.amphipods_per_l_rock,
            max_foragers: self.max_foragers,
        }
    }

    pub(crate) fn from_current(a: &crate::params::AnimalParams) -> AnimalParams {
        AnimalParams {
            mutation_sigma: a.mutation_sigma,
            scent_reach_cells: a.scent_reach_cells,
            scent_individual: a.scent_individual,
            copepods_per_l_rock: a.copepods_per_l_rock,
            max_foragers: a.max_foragers,
        }
    }
}

/// The parameters as formats 22 and 23 stored them.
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
            light: self.light,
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
            light: p.light.clone(),
            equipment: p.equipment.clone(),
            coral: CoralParams::from_current(&p.coral),
            plume: p.plume.clone(),
            hydro: p.hydro.clone(),
            animal: AnimalParams::from_current(&p.animal),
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

impl World {
    /// The tank as the program holds it, which `save::upgrade_v23_to_v24` writes as format 24:
    /// everything as it is, and a few bristle worms in its rock and sand. The light is not set:
    /// `World::from_bytes` rebuilds it, and the worms' species with it.
    pub fn upgrade(self) -> (crate::world::World, Vec<String>) {
        let mut world = self.into_world();
        world.animals.defs = crate::animal::species::built_in_animals();
        world.seed_worms_share(MIGRATED_WORM_SHARE);
        (world, vec![NOTE.to_string()])
    }

    /// The tank as stored, field for field, with the program's worm density: what the older
    /// formats' upgrades build on.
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

    /// A current tank as format 23 stores it: its worm density left out. The upgrade from 22
    /// writes its result so, and the tests their tanks of format 23.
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
