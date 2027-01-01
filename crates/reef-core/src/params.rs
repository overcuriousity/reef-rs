//! Every tunable number of the simulation, loaded from `params/default.toml`.
//!
//! In the file each entry is `{ value, unit, source }`, so no number exists without saying
//! where it comes from. Loading checks that, strips the annotations, and rejects unknown or
//! missing keys.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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

/// The water's flow: the fluid solve (`crate::hydro`), the pumps that drive it, and how
/// particles settle on and are lifted from the bed by its shear.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hydro {
    /// Kinematic viscosity of seawater, m²/s.
    pub nu: f64,
    /// Von Kármán's constant.
    pub kappa: f64,
    /// The longest mixing length of the turbulence, m.
    pub mix_len_max_m: f64,
    /// The return pump's flow, tank volumes an hour.
    pub return_turnover_per_h: f64,
    /// The stream turbine's flow, tank volumes an hour.
    pub turbine_turnover_per_h: f64,
    /// The upper stream turbine's flow, tank volumes an hour: high on the left wall in the
    /// rock layer, blowing across the rock tops (owner, 2026-12-09).
    pub upper_turnover_per_h: f64,
    /// Width of the return pump's nozzle, m.
    pub nozzle_m: f64,
    /// Width of the stream turbine's outlet, m.
    pub turbine_m: f64,
    /// Drag coefficient of coral branches.
    pub coral_cd: f64,
    /// Frontal area of coral branches per volume, in a cell corals fill entirely, 1/m.
    pub coral_frontal_per_m: f64,
    /// Share of the rock layer's depth the rock fills, as the solve sees it, at the rockscape's
    /// highest row; it fills all of it at the bed and narrows evenly upward (owner, 2026-12-09).
    pub rock_top_share: f64,
    /// Roughness length of the bed, m.
    pub z0_m: f64,
    /// Bed shear stress above which nothing settles, Pa.
    pub tau_settle_pa: f64,
    /// Bed shear stress above which settled particles are lifted, Pa.
    pub tau_lift_pa: f64,
    /// Share of a slot's particles lifted per day at twice `tau_lift_pa`.
    pub lift_rate: f64,
    /// Cells of the solve through the depth of the front, rock and back layer.
    pub depth_cells: [usize; 3],
    /// Environment cells per solve cell along the tank and down (1 or 2).
    pub cell_merge: usize,
    /// The solve has come to rest when no face velocity changes by more than this share of
    /// the fastest jet in one pseudo step.
    pub tol: f64,
    /// The most pseudo steps of one solve.
    pub max_iter: usize,
    /// Steps between the day's snapshot and the new field taking effect.
    pub apply_after_steps: u64,
}

/// What holds for every animal, whatever its species (stage 3). A species' own numbers are in
/// its file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnimalParams {
    /// The spread of the normal draw added to every weight of a young animal's network.
    pub mutation_sigma: f64,
    /// How far an animal's scent reaches, environment cells.
    pub scent_reach_cells: f64,
    /// The spread of the noise a young animal's signature gets on its parent's.
    pub scent_individual: f64,
    /// Real copepods a new tank's live rock brings, per litre of rock in the rock layer (by
    /// volume, so the rock's cut into pieces does not change them; owner, 2026-12-08); their
    /// matter is taken from the rock's dead material, so the tank's organic load is the same.
    pub copepods_per_l_rock: f64,
    /// Real bristle worms (Capitella) a new tank's live rock brings, per litre of rock in the
    /// rock layer, as `copepods_per_l_rock`; they go into the rock's insides and the sand.
    pub worms_per_l_rock: f64,
    /// Real amphipods (Elasmopus) a new tank's live rock brings, per litre of rock in the rock
    /// layer, as `copepods_per_l_rock`; they hide on the rock's surfaces. Format 25.
    pub amphipods_per_l_rock: f64,
    /// From this many simulated foragers on, no larva settles and live rock brings no crabs; the
    /// keeper can buy more.
    pub max_foragers: usize,
}

/// How the plumes of corals are worked out (`crate::plume`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlumeParams {
    /// The small random spreading of the water that has passed a coral, m²/s.
    pub spread_m2_s: f64,
}

/// What holds for every coral, whatever its species. A species' own numbers are in its file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoralParams {
    /// The most coral patches a tank may hold.
    pub max_patches: usize,
    /// The largest share of an open-water field all corals together may take in one coral step.
    pub uptake_share: f64,
    /// How long a touch is felt, s.
    pub touch_fade_s: f64,
    /// The touch above which a coral's or an anemone's polyps stay drawn in
    /// (`coral::rule::touched`); below it they reopen. A touch of 1 fades below it after
    /// `ln(1 / touch_close_at) × touch_fade_s`.
    pub touch_close_at: f64,
    /// Over how long a patch averages the light it remembers, h.
    pub light_memory_h: f64,
    /// Share of its tissue a fully extended patch loses when it is disturbed.
    pub disturb_loss: f64,
    /// Photoacclimation: the time over which a patch's symbionts change their pigment, days of
    /// light: the rule acts only while the patch is lit (`body`, rule 4b).
    pub acclim_days: f64,
    /// The least pigment the symbionts keep, as a share of their full pigment.
    pub pigment_min: f64,
    /// The share of absorbed photons going unused at which the pigment holds: more unused
    /// lowers it, fewer raises it.
    pub excess_set: f64,
    /// Heat dissipation of excess light (non-photochemical quenching): the share of absorbed
    /// photons that may go unused without harm. Only the unused share above it raises the
    /// stress, scaled so that every photon unused still raises it by the full `ros_k`
    /// (`body`, rule 4).
    pub npq_max: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Physics {
    pub rho_sw: f64,
    pub salinity: f64,
    pub porosity_rock: f64,
    pub porosity_sand: f64,
    pub d_solute: f64,
    /// Exchanging surface per unit of cell face: rock and sand are rough at scales far below a cell.
    pub surface_rock: f64,
    pub surface_sand: f64,
    /// Mixing of pore water by the water that moves through the pores, as a multiple of
    /// molecular diffusion.
    pub flush_rock: f64,
    pub flush_sand: f64,
    /// Outline area of the real rock pieces per volume of rock cell, m²/m³.
    pub rock_sigma: f64,
    /// Share of a rock cell's pore water in its surface slot; the rest is its inside.
    pub rock_surface_share: f64,
    /// Area of a rock cell's drawn face per projected area of the cell (`CELL_M²`).
    pub face_relief: f64,
    pub bl_delta0: f64,
    pub bl_min: f64,
    pub bl_max: f64,
    /// Boundary layer over the front and back faces of a rock surface, m.
    pub bl_front: f64,
    pub k_gas: f64,
    pub pco2_room: f64,
    pub room_temp: f64,
    pub thermal_tau_h: f64,
    pub evap_per_day: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Organic {
    pub k_hyd_pom: f64,
    pub k_domr: f64,
    pub k_opal: f64,
    pub lysis_pom: f64,
    pub lysis_labile: f64,
    pub lysis_refractory: f64,
    pub v_settle: f64,
    /// Particles moving from a rock surface into its inside, 1/day.
    pub k_trap: f64,
    /// Mixing of particles between sand cells, m²/s.
    pub d_mix_sand: f64,
}

/// Rate constants of one ability.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbilityKin {
    /// Mol substrate per C-mol biomass per day.
    pub vmax: f64,
    /// Half-saturation constant of the first substrate, mol/m³.
    pub k0: f64,
    /// Half-saturation constant of the second substrate, mol/m³.
    pub k1: f64,
    /// Oxygen concentration that halves the rate; 0 if oxygen does not inhibit.
    pub ki_o2: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kinetics {
    pub aerobic_het: AbilityKin,
    pub amm_ox: AbilityKin,
    pub nit_ox: AbilityKin,
    pub denit: AbilityKin,
    pub photo: AbilityKin,
    pub nfix: AbilityKin,
    pub graze: AbilityKin,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Microbe {
    /// Upkeep of bacteria and every strain that cannot photosynthesise, kJ per C-mol per hour at 25 °C.
    pub maint: f64,
    /// Upkeep of a strain that carries photosynthesis (algae and cyanobacteria), kJ per C-mol
    /// per hour at 25 °C.
    pub maint_photo: f64,
    pub q10: f64,
    pub carry_frac: f64,
    pub run_frac: f64,
    pub dormant_maint: f64,
    pub cost_het: f64,
    /// Energy to build one C-mol of biomass from carbon fixed by light, kJ: growth
    /// respiration only, nitrogen assimilation included (the light reactions supply the rest).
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
    pub kin: Kinetics,
}

/// What the water, the rock and the sand hold on day 0 besides plain seawater.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Start {
    /// Phosphate and nitrate in freshly mixed saltwater, mol/m³.
    pub water_po4: f64,
    pub water_no3: f64,
    /// Phosphate in the pore water of new rock and sand, mol/m³. It leaches out over weeks.
    pub rock_po4: f64,
    pub sand_po4: f64,
    /// Silicate in fresh saltwater and in the pore water of new rock and sand, mol/m³.
    pub water_si: f64,
    pub rock_si: f64,
    pub sand_si: f64,
}

/// What live rock carries when the tank is set up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveRock {
    /// How many cells deep into the rock the films reach.
    pub depth: usize,
    /// Biomass of each seed strain, in the order of `strain::seed_registry`.
    pub c: [f64; 8],
    /// Dead material the rock brings along, as particles, mol C per m³ of pore water.
    pub dead_c: f64,
}

impl Microbe {
    /// Kinetics by ability index, in the order of `strain::Ability`.
    pub fn kin(&self, ability: usize) -> &AbilityKin {
        match ability {
            0 => &self.kin.aerobic_het,
            1 => &self.kin.amm_ox,
            2 => &self.kin.nit_ox,
            3 => &self.kin.denit,
            4 => &self.kin.photo,
            5 => &self.kin.nfix,
            6 => &self.kin.graze,
            _ => panic!("no ability with index {ability}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightParams {
    pub scatter: f64,
    pub pigment_peak: f64,
    /// The peak of the coral symbionts' absorption per mol C, m²: packed in the host's tissue,
    /// they absorb less per carbon than free cells.
    pub symbiont_peak: f64,
    pub cdom_a440: f64,
    pub cdom_slope: f64,
    pub pom_atten: f64,
    /// Absorption of pure water per band, 1/m. Band `b` covers `380 + 20 b .. 400 + 20 b` nm.
    pub water_abs: [f64; 16],
    pub quantum_yield: f64,
    pub photoinhib_beta: f64,
    /// Share of a rock face's light that the hidden back of the rock receives.
    pub back_share: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EquipmentParams {
    pub change_every_days: f64,
    pub change_fraction: f64,
    pub surface_par: f64,
    /// How far above the water the lamp hangs, m: its light thins with the distance from it.
    pub lamp_height_m: f64,
    pub skim_pom: f64,
    pub skim_dom: f64,
    pub skim_cells: f64,
    pub alk_target: f64,
    pub ca_target: f64,
    pub temp_target: f64,
    pub feed_g_per_100l_day: f64,
    /// The food automatic feeding gives the corals in a day, as carbon, per carbon of their
    /// living tissue.
    pub feed_share_per_day: f64,
    pub food_c: f64,
    pub food_n: f64,
    pub food_p: f64,
}

/// Replaces every `{ value, unit, source }` entry by its value, checking the annotations.
pub fn strip_annotations(v: &toml::Value, path: &str) -> Result<toml::Value, String> {
    let toml::Value::Table(t) = v else {
        return Err(format!("{path} must be an entry with value, unit and source"));
    };
    if let Some(value) = t.get("value") {
        for key in ["unit", "source"] {
            let text = t.get(key).and_then(|x| x.as_str()).unwrap_or("");
            if text.trim().is_empty() {
                return Err(format!("{path} has no {key}"));
            }
        }
        if let Some(extra) = t.keys().find(|k| !["value", "unit", "source"].contains(&k.as_str())) {
            return Err(format!("{path} has an unexpected key `{extra}`"));
        }
        return Ok(value.clone());
    }
    let mut out = toml::Table::new();
    for (k, child) in t {
        let child_path = if path.is_empty() { k.clone() } else { format!("{path}.{k}") };
        out.insert(k.clone(), strip_annotations(child, &child_path)?);
    }
    Ok(toml::Value::Table(out))
}

impl Params {
    /// The parameters built into the program.
    pub fn default_params() -> Params {
        Params::from_toml(include_str!("../params/default.toml")).expect("the built-in parameter file is valid")
    }

    /// Parameters from the text of a parameter file; checked with `validate`.
    pub fn from_toml(s: &str) -> Result<Params, String> {
        let table: toml::Table = s.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let plain = strip_annotations(&toml::Value::Table(table), "")?;
        let params = plain.try_into::<Params>().map_err(|e| e.to_string())?;
        params.validate()?;
        Ok(params)
    }

    /// Checks that the simulation can run on these values: every number is finite, shares lie
    /// between 0 and 1, and whatever the code divides by is above 0. Names the first parameter
    /// that is wrong, with its value.
    pub fn validate(&self) -> Result<(), String> {
        let finite = |name: &str, v: f64| {
            if v.is_finite() { Ok(()) } else { Err(format!("{name} must be a finite number, got {v}")) }
        };
        let positive = |name: &str, v: f64| {
            finite(name, v)?;
            if v > 0.0 { Ok(()) } else { Err(format!("{name} must be above 0, got {v}")) }
        };
        let non_negative = |name: &str, v: f64| {
            finite(name, v)?;
            if v >= 0.0 { Ok(()) } else { Err(format!("{name} must not be negative, got {v}")) }
        };
        let share = |name: &str, v: f64| {
            finite(name, v)?;
            if (0.0..=1.0).contains(&v) { Ok(()) } else { Err(format!("{name} must be between 0 and 1, got {v}")) }
        };
        let c = &self.coral;
        if c.max_patches == 0 {
            return Err("coral.max_patches must be above 0".into());
        }
        positive("coral.uptake_share", c.uptake_share)?;
        share("coral.uptake_share", c.uptake_share)?;
        positive("coral.touch_fade_s", c.touch_fade_s)?;
        positive("coral.touch_close_at", c.touch_close_at)?;
        share("coral.touch_close_at", c.touch_close_at)?;
        positive("coral.light_memory_h", c.light_memory_h)?;
        positive("coral.acclim_days", c.acclim_days)?;
        if !(c.pigment_min > 0.0 && c.pigment_min <= 1.0) {
            return Err("coral.pigment_min must be above 0 and at most 1".into());
        }
        if !(0.0..1.0).contains(&c.excess_set) {
            return Err("coral.excess_set must be at least 0 and below 1".into());
        }
        if !(0.0..1.0).contains(&c.npq_max) {
            return Err("coral.npq_max must be at least 0 and below 1".into());
        }
        share("coral.disturb_loss", c.disturb_loss)?;
        non_negative("plume.spread_m2_s", self.plume.spread_m2_s)?;
        let a = &self.animal;
        non_negative("animal.mutation_sigma", a.mutation_sigma)?;
        non_negative("animal.scent_reach_cells", a.scent_reach_cells)?;
        non_negative("animal.scent_individual", a.scent_individual)?;
        non_negative("animal.copepods_per_l_rock", a.copepods_per_l_rock)?;
        non_negative("animal.worms_per_l_rock", a.worms_per_l_rock)?;
        non_negative("animal.amphipods_per_l_rock", a.amphipods_per_l_rock)?;
        if a.max_foragers == 0 {
            return Err("animal.max_foragers must be at least 1".into());
        }
        let porosity = |name: &str, v: f64| {
            finite(name, v)?;
            if v > 0.0 && v < 1.0 { Ok(()) } else { Err(format!("{name} must be above 0 and below 1, got {v}")) }
        };

        let ph = &self.physics;
        // divided by
        positive("physics.rho_sw", ph.rho_sw)?;
        positive("physics.salinity", ph.salinity)?;
        positive("physics.bl_min", ph.bl_min)?;
        positive("physics.thermal_tau_h", ph.thermal_tau_h)?;
        porosity("physics.porosity_rock", ph.porosity_rock)?;
        porosity("physics.porosity_sand", ph.porosity_sand)?;
        finite("physics.bl_max", ph.bl_max)?;
        if ph.bl_max < ph.bl_min {
            return Err(format!("physics.bl_max must be at least physics.bl_min ({}), got {}", ph.bl_min, ph.bl_max));
        }
        finite("physics.bl_front", ph.bl_front)?;
        if !(ph.bl_min..=ph.bl_max).contains(&ph.bl_front) {
            return Err(format!(
                "physics.bl_front must lie between physics.bl_min ({}) and physics.bl_max ({}), got {}",
                ph.bl_min, ph.bl_max, ph.bl_front
            ));
        }
        positive("physics.rock_sigma", ph.rock_sigma)?;
        porosity("physics.rock_surface_share", ph.rock_surface_share)?;
        positive("physics.face_relief", ph.face_relief)?;
        for (name, v) in [
            ("physics.d_solute", ph.d_solute),
            ("physics.surface_rock", ph.surface_rock),
            ("physics.surface_sand", ph.surface_sand),
            ("physics.flush_rock", ph.flush_rock),
            ("physics.flush_sand", ph.flush_sand),
            ("physics.bl_delta0", ph.bl_delta0),
            ("physics.k_gas", ph.k_gas),
            ("physics.pco2_room", ph.pco2_room),
        ] {
            non_negative(name, v)?;
        }
        finite("physics.room_temp", ph.room_temp)?;
        share("physics.evap_per_day", ph.evap_per_day)?;

        let hy = &self.hydro;
        for (name, v) in [
            ("hydro.nu", hy.nu),
            ("hydro.kappa", hy.kappa),
            ("hydro.mix_len_max_m", hy.mix_len_max_m),
            ("hydro.nozzle_m", hy.nozzle_m),
            ("hydro.turbine_m", hy.turbine_m),
            ("hydro.z0_m", hy.z0_m),
            ("hydro.tau_settle_pa", hy.tau_settle_pa),
            ("hydro.tol", hy.tol),
        ] {
            positive(name, v)?;
        }
        for (name, v) in [
            ("hydro.return_turnover_per_h", hy.return_turnover_per_h),
            ("hydro.turbine_turnover_per_h", hy.turbine_turnover_per_h),
            ("hydro.upper_turnover_per_h", hy.upper_turnover_per_h),
            ("hydro.coral_cd", hy.coral_cd),
            ("hydro.coral_frontal_per_m", hy.coral_frontal_per_m),
            ("hydro.lift_rate", hy.lift_rate),
        ] {
            non_negative(name, v)?;
        }
        if !(hy.rock_top_share > 0.0 && hy.rock_top_share <= 1.0) {
            return Err(format!("hydro.rock_top_share must be above 0 and at most 1, got {}", hy.rock_top_share));
        }
        finite("hydro.tau_lift_pa", hy.tau_lift_pa)?;
        if hy.tau_lift_pa <= hy.tau_settle_pa {
            return Err(format!(
                "hydro.tau_lift_pa must be above hydro.tau_settle_pa ({}), got {}",
                hy.tau_settle_pa, hy.tau_lift_pa
            ));
        }
        if hy.depth_cells.contains(&0) {
            return Err(format!("hydro.depth_cells must all be above 0, got {:?}", hy.depth_cells));
        }
        if !(1..=2).contains(&hy.cell_merge) {
            return Err(format!("hydro.cell_merge must be 1 or 2, got {}", hy.cell_merge));
        }
        if hy.max_iter == 0 {
            return Err("hydro.max_iter must be above 0".into());
        }
        if hy.apply_after_steps == 0 || hy.apply_after_steps >= crate::config::STEPS_PER_DAY {
            return Err(format!(
                "hydro.apply_after_steps must be above 0 and below a day's steps, got {}",
                hy.apply_after_steps
            ));
        }

        let o = &self.organic;
        for (name, v) in
            [("organic.k_hyd_pom", o.k_hyd_pom), ("organic.k_domr", o.k_domr), ("organic.k_opal", o.k_opal)]
        {
            non_negative(name, v)?;
        }
        non_negative("organic.v_settle", o.v_settle)?;
        non_negative("organic.k_trap", o.k_trap)?;
        non_negative("organic.d_mix_sand", o.d_mix_sand)?;
        share("organic.lysis_pom", o.lysis_pom)?;
        share("organic.lysis_labile", o.lysis_labile)?;
        share("organic.lysis_refractory", o.lysis_refractory)?;
        let lysis = o.lysis_pom + o.lysis_labile + o.lysis_refractory;
        if (lysis - 1.0).abs() > 1e-12 {
            return Err(format!(
                "the lysis shares (organic.lysis_pom + organic.lysis_labile + organic.lysis_refractory) must sum to 1, got {lysis}"
            ));
        }

        let mb = &self.microbe;
        positive("microbe.q10", mb.q10)?;
        positive("microbe.b_max", mb.b_max)?;
        positive("microbe.cost_het", mb.cost_het)?;
        positive("microbe.cost_photo", mb.cost_photo)?;
        positive("microbe.cost_auto", mb.cost_auto)?;
        for (name, v) in [
            ("microbe.maint", mb.maint),
            ("microbe.maint_photo", mb.maint_photo),
            ("microbe.carry_frac", mb.carry_frac),
            ("microbe.run_frac", mb.run_frac),
            ("microbe.cost_no3", mb.cost_no3),
            ("microbe.cost_no2", mb.cost_no2),
            ("microbe.cost_nfix", mb.cost_nfix),
            ("microbe.mortality", mb.mortality),
            ("microbe.k_tan_assim", mb.k_tan_assim),
            ("microbe.k_no3_assim", mb.k_no3_assim),
            ("microbe.k_no2_assim", mb.k_no2_assim),
            ("microbe.k_po4", mb.k_po4),
            ("microbe.k_si", mb.k_si),
            ("microbe.si_per_c", mb.si_per_c),
            ("microbe.k_attach", mb.k_attach),
            ("microbe.k_detach", mb.k_detach),
            ("microbe.d_bio", mb.d_bio),
            ("microbe.seed_c", mb.seed_c),
            ("microbe.mut_rate", mb.mut_rate),
            ("microbe.mut_sigma", mb.mut_sigma),
            ("microbe.extinct_c", mb.extinct_c),
            ("microbe.graze_refuge", mb.graze_refuge),
        ] {
            non_negative(name, v)?;
        }
        for (name, v) in [
            ("microbe.dormant_maint", mb.dormant_maint),
            ("microbe.shell_saving", mb.shell_saving),
            ("microbe.mut_frac", mb.mut_frac),
            ("microbe.p_gain", mb.p_gain),
            ("microbe.p_loss", mb.p_loss),
            ("microbe.mutant_share", mb.mutant_share),
            ("microbe.graze_assimilated", mb.graze_assimilated),
            ("microbe.graze_egested", mb.graze_egested),
        ] {
            share(name, v)?;
        }
        let eaten = mb.graze_assimilated + mb.graze_egested;
        if eaten > 1.0 {
            return Err(format!("microbe.graze_assimilated + microbe.graze_egested must be at most 1, got {eaten}"));
        }
        let k = &mb.kin;
        for (ability, kin) in [
            ("aerobic_het", &k.aerobic_het),
            ("amm_ox", &k.amm_ox),
            ("nit_ox", &k.nit_ox),
            ("denit", &k.denit),
            ("photo", &k.photo),
            ("nfix", &k.nfix),
            ("graze", &k.graze),
        ] {
            for (what, v) in [("vmax", kin.vmax), ("k0", kin.k0), ("k1", kin.k1), ("ki_o2", kin.ki_o2)] {
                non_negative(&format!("microbe.kin.{ability}.{what}"), v)?;
            }
        }
        // the oxygen block of nitrate breathing, ki / (ki + O2), and light-limited growth
        // relative to the most photosynthesis can fix
        positive("microbe.kin.denit.ki_o2", k.denit.ki_o2)?;
        positive("microbe.kin.photo.vmax", k.photo.vmax)?;

        let lr = &self.live_rock;
        for (i, v) in lr.c.iter().enumerate() {
            non_negative(&format!("live_rock.c[{i}]"), *v)?;
        }
        non_negative("live_rock.dead_c", lr.dead_c)?;

        let st = &self.start;
        for (name, v) in [
            ("start.water_po4", st.water_po4),
            ("start.water_no3", st.water_no3),
            ("start.rock_po4", st.rock_po4),
            ("start.sand_po4", st.sand_po4),
            ("start.water_si", st.water_si),
            ("start.rock_si", st.rock_si),
            ("start.sand_si", st.sand_si),
        ] {
            non_negative(name, v)?;
        }

        let l = &self.light;
        share("light.scatter", l.scatter)?;
        share("light.back_share", l.back_share)?;
        for (name, v) in [
            ("light.pigment_peak", l.pigment_peak),
            ("light.symbiont_peak", l.symbiont_peak),
            ("light.cdom_a440", l.cdom_a440),
            ("light.cdom_slope", l.cdom_slope),
            ("light.pom_atten", l.pom_atten),
            ("light.quantum_yield", l.quantum_yield),
            ("light.photoinhib_beta", l.photoinhib_beta),
        ] {
            non_negative(name, v)?;
        }
        for (b, v) in l.water_abs.iter().enumerate() {
            non_negative(&format!("light.water_abs[{b}]"), *v)?;
        }

        let e = &self.equipment;
        positive("equipment.lamp_height_m", e.lamp_height_m)?;
        for (name, v) in [
            ("equipment.surface_par", e.surface_par),
            ("equipment.skim_pom", e.skim_pom),
            ("equipment.skim_dom", e.skim_dom),
            ("equipment.skim_cells", e.skim_cells),
            ("equipment.alk_target", e.alk_target),
            ("equipment.ca_target", e.ca_target),
            ("equipment.feed_g_per_100l_day", e.feed_g_per_100l_day),
            ("equipment.feed_share_per_day", e.feed_share_per_day),
            ("equipment.food_c", e.food_c),
            ("equipment.food_n", e.food_n),
            ("equipment.food_p", e.food_p),
        ] {
            non_negative(name, v)?;
        }
        finite("equipment.temp_target", e.temp_target)?;
        // the automatic water changer is set from these, within the limits of its command
        finite("equipment.change_every_days", e.change_every_days)?;
        finite("equipment.change_fraction", e.change_fraction)?;
        if crate::equipment::check_water_changer(e.change_every_days, 0.0).is_err() {
            return Err(format!(
                "equipment.change_every_days must be 0 (off) or from 1/24 to 365, got {}",
                e.change_every_days
            ));
        }
        if !(0.0..=crate::equipment::MAX_CHANGE_FRACTION).contains(&e.change_fraction) {
            return Err(format!(
                "equipment.change_fraction must be between 0 and {}, got {}",
                crate::equipment::MAX_CHANGE_FRACTION,
                e.change_fraction
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULTS: &str = include_str!("../params/default.toml");

    /// Visits every entry, i.e. every table that has a `value` key.
    fn for_each_entry(v: &toml::Value, path: &str, f: &mut dyn FnMut(&str, &toml::Table)) {
        if let toml::Value::Table(t) = v {
            if t.contains_key("value") {
                f(path, t);
            } else {
                for (k, child) in t {
                    for_each_entry(child, &format!("{path}.{k}"), f);
                }
            }
        }
    }

    #[test]
    fn defaults_load_and_every_entry_has_a_source() {
        let raw: toml::Value = DEFAULTS.parse::<toml::Table>().unwrap().into();
        let mut count = 0;
        for_each_entry(&raw, "", &mut |path, t| {
            count += 1;
            for key in ["unit", "source"] {
                let text = t.get(key).and_then(|v| v.as_str()).unwrap_or("");
                assert!(!text.trim().is_empty(), "{path} has no {key}");
            }
        });
        assert!(count >= 55, "only {count} entries");
        let p = Params::default_params();
        assert_eq!(p.microbe.cost_auto, 3500.0);
        assert_eq!(p.microbe.max_strains, 200);
    }

    #[test]
    fn water_absorbs_red_far_more_than_blue() {
        let a = Params::default_params().light.water_abs; // band b is centred at 390 + 20 b nm
        assert!((0.004..=0.012).contains(&a[3])); // 450 nm
        assert!((0.40..=0.65).contains(&a[15])); // 690 nm
        assert!(a[15] > 40.0 * a[3]);
    }

    #[test]
    fn water_absorption_is_the_band_mean_of_the_pope_and_fry_table() {
        let table: Vec<(f64, f64)> = include_str!("../params/pope_fry_1997.txt")
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .map(|l| {
                let mut it = l.split_whitespace().map(|x| x.parse::<f64>().unwrap());
                (it.next().unwrap(), it.next().unwrap() * 100.0) // 1/cm -> 1/m
            })
            .collect();
        assert_eq!(table.len(), 129);
        let a = Params::default_params().light.water_abs;
        for b in 0..16 {
            // 20 nm band = 8 intervals of 2.5 nm, trapezoid rule
            let rows = &table[b * 8..b * 8 + 9];
            assert_eq!(rows[0].0, 380.0 + 20.0 * b as f64);
            let mean = rows.windows(2).map(|w| (w[0].1 + w[1].1) / 2.0).sum::<f64>() / 8.0;
            assert!((a[b] - mean).abs() < 1e-5, "band {b}: {} vs table {mean}", a[b]);
        }
    }

    #[test]
    fn unknown_key_is_an_error() {
        let s = DEFAULTS.replacen("[physics]", "[physics]\nbogus = { value = 1.0, unit = \"-\", source = \"x\" }", 1);
        let err = Params::from_toml(&s).unwrap_err();
        assert!(err.contains("bogus"), "{err}");
    }

    #[test]
    fn missing_key_is_an_error() {
        let s: String = DEFAULTS.lines().filter(|l| !l.starts_with("rho_sw")).collect::<Vec<_>>().join("\n");
        let err = Params::from_toml(&s).unwrap_err();
        assert!(err.contains("rho_sw"), "{err}");
    }

    #[test]
    fn entry_without_source_is_an_error() {
        let s = DEFAULTS.replacen("[physics]", "[physics]\nextra = { value = 1.0, unit = \"-\" }", 1);
        assert!(Params::from_toml(&s).unwrap_err().contains("source"));
    }

    /// Decided by the owner on 2026-12-06: the corals were hatched and checked at this share.
    #[test]
    fn default_feed_share_is_three_tenths() {
        assert_eq!(Params::default_params().equipment.feed_share_per_day, 0.02);
    }

    #[test]
    fn the_defaults_are_valid() {
        Params::default_params().validate().unwrap();
    }

    #[test]
    fn each_rule_of_validation_rejects_and_names_the_parameter() {
        type Edit = fn(&mut Params);
        let cases: &[(Edit, &str)] = &[
            // the lysis shares sum to 1
            (|p| p.organic.lysis_pom = 0.9, "lysis shares"),
            // porosities in (0, 1)
            (|p| p.physics.porosity_rock = 1.0, "physics.porosity_rock"),
            (|p| p.physics.porosity_sand = 0.0, "physics.porosity_sand"),
            // positive where the code divides by them
            (|p| p.physics.rho_sw = 0.0, "physics.rho_sw"),
            (|p| p.physics.salinity = 0.0, "physics.salinity"),
            (|p| p.physics.bl_min = 0.0, "physics.bl_min"),
            (|p| p.physics.bl_max = 5.0e-5, "physics.bl_max"),
            (|p| p.physics.rock_sigma = 0.0, "physics.rock_sigma"),
            // the inside slot's share
            (|p| p.physics.rock_surface_share = 0.0, "physics.rock_surface_share"),
            (|p| p.physics.rock_surface_share = 1.0, "physics.rock_surface_share"),
            // the drawn face of a rock cell has an area
            (|p| p.physics.face_relief = 0.0, "physics.face_relief"),
            (|p| p.physics.face_relief = f64::NAN, "physics.face_relief"),
            (|p| p.light.back_share = 1.5, "light.back_share"),
            (|p| p.light.back_share = -0.1, "light.back_share"),
            // the front boundary layer within the limits of the others
            (|p| p.physics.bl_front = 5.0e-5, "physics.bl_front"),
            (|p| p.physics.bl_front = 6.0e-3, "physics.bl_front"),
            (|p| p.physics.bl_front = f64::NAN, "physics.bl_front"),
            (|p| p.organic.k_trap = -0.01, "organic.k_trap"),
            (|p| p.organic.d_mix_sand = -1e-10, "organic.d_mix_sand"),
            (|p| p.physics.thermal_tau_h = 0.0, "physics.thermal_tau_h"),
            // the water's flow: what the solve divides by, and thresholds in order
            (|p| p.hydro.nu = 0.0, "hydro.nu"),
            (|p| p.hydro.tol = 0.0, "hydro.tol"),
            (|p| p.hydro.max_iter = 0, "hydro.max_iter"),
            (|p| p.hydro.apply_after_steps = 0, "hydro.apply_after_steps"),
            (|p| p.hydro.apply_after_steps = 8640, "hydro.apply_after_steps"),
            (|p| p.hydro.depth_cells[1] = 0, "hydro.depth_cells"),
            (|p| p.hydro.tau_lift_pa = p.hydro.tau_settle_pa, "hydro.tau_lift_pa"),
            (|p| p.hydro.cell_merge = 3, "hydro.cell_merge"),
            (|p| p.hydro.turbine_m = 0.0, "hydro.turbine_m"),
            (|p| p.hydro.z0_m = -1.0, "hydro.z0_m"),
            (|p| p.microbe.q10 = 0.0, "microbe.q10"),
            (|p| p.microbe.b_max = 0.0, "microbe.b_max"),
            (|p| p.microbe.cost_het = 0.0, "microbe.cost_het"),
            (|p| p.microbe.cost_auto = -1.0, "microbe.cost_auto"),
            (|p| p.microbe.kin.denit.ki_o2 = 0.0, "microbe.kin.denit.ki_o2"),
            (|p| p.microbe.kin.photo.vmax = 0.0, "microbe.kin.photo.vmax"),
            // what grazers eat is at most all assimilated or egested
            (|p| p.microbe.graze_egested = 0.8, "microbe.graze_assimilated + microbe.graze_egested"),
            // fractions in [0, 1]
            (|p| p.microbe.mut_frac = 1.5, "microbe.mut_frac"),
            (|p| p.microbe.dormant_maint = -0.1, "microbe.dormant_maint"),
            (|p| p.light.scatter = 2.0, "light.scatter"),
            // rates, constants and amounts are not negative
            (|p| p.microbe.mortality = -1.0, "microbe.mortality"),
            (|p| p.microbe.kin.amm_ox.k0 = -1e-4, "microbe.kin.amm_ox.k0"),
            (|p| p.live_rock.c[2] = -1.0, "live_rock.c[2]"),
            (|p| p.light.water_abs[3] = -0.1, "light.water_abs[3]"),
            // every number is a number
            (|p| p.physics.room_temp = f64::NAN, "physics.room_temp"),
            (|p| p.equipment.temp_target = f64::INFINITY, "equipment.temp_target"),
            // the automatic water changer within the limits of its command
            (|p| p.equipment.change_every_days = 0.001, "equipment.change_every_days"),
            (|p| p.equipment.change_fraction = 0.9, "equipment.change_fraction"),
            // the corals' daily food is a share of their tissue, not negative
            (|p| p.equipment.feed_share_per_day = -0.01, "equipment.feed_share_per_day"),
            (|p| p.equipment.feed_share_per_day = f64::NAN, "equipment.feed_share_per_day"),
            // the plumes' spreading is a rate, not negative
            (|p| p.plume.spread_m2_s = -1e-4, "plume.spread_m2_s"),
            // the animals' spreads are not negative
            (|p| p.animal.mutation_sigma = -0.1, "animal.mutation_sigma"),
            (|p| p.animal.scent_reach_cells = f64::NAN, "animal.scent_reach_cells"),
            (|p| p.animal.copepods_per_l_rock = f64::NAN, "animal.copepods_per_l_rock"),
            (|p| p.animal.worms_per_l_rock = f64::NAN, "animal.worms_per_l_rock"),
            (|p| p.animal.amphipods_per_l_rock = f64::NAN, "animal.amphipods_per_l_rock"),
            (|p| p.animal.scent_individual = -1.0, "animal.scent_individual"),
        ];
        for (edit, name) in cases {
            let mut p = Params::default_params();
            edit(&mut p);
            let err = p.validate().expect_err(name);
            assert!(err.contains(name), "expected {name} in: {err}");
        }
        // the value is in the message
        let mut p = Params::default_params();
        p.microbe.kin.photo.vmax = -2.5;
        assert!(p.validate().unwrap_err().contains("-2.5"));
    }

    #[test]
    fn lamp_height_must_be_positive() {
        assert_eq!(Params::default_params().equipment.lamp_height_m, 0.21);
        for bad in [0.0, -0.1, f64::NAN] {
            let mut p = Params::default_params();
            p.equipment.lamp_height_m = bad;
            let err = p.validate().unwrap_err();
            assert!(err.contains("equipment.lamp_height_m"), "{err}");
        }
    }

    #[test]
    fn the_default_lamp_is_a_high_end_fixture() {
        assert_eq!(Params::default_params().equipment.surface_par, 1000.0);
    }

    #[test]
    fn a_parameter_file_with_a_bad_value_is_refused() {
        let s = DEFAULTS.replacen("porosity_rock = { value = 0.40", "porosity_rock = { value = 1.40", 1);
        assert_ne!(s, DEFAULTS);
        let err = Params::from_toml(&s).unwrap_err();
        assert!(err.contains("physics.porosity_rock") && err.contains("1.4"), "{err}");
    }

    #[test]
    fn kinetics_are_addressed_by_ability_index() {
        let p = Params::default_params();
        assert_eq!(p.microbe.kin(1).k0, 1.3e-4); // ammonia oxidation, Martens-Habbena et al. 2009
        assert_eq!(p.microbe.kin(3).ki_o2, 0.005); // nitrate breathing is inhibited by oxygen
    }
}
