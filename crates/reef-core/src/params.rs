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
    pub u_settle: f64,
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
    pub scatter_reach: f64,
    pub pigment_peak: f64,
    pub cdom_a440: f64,
    pub cdom_slope: f64,
    pub pom_atten: f64,
    /// Absorption of pure water per band, 1/m. Band `b` covers `380 + 20 b .. 400 + 20 b` nm.
    pub water_abs: [f64; 16],
    pub quantum_yield: f64,
    pub photoinhib_beta: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EquipmentParams {
    pub change_every_days: f64,
    pub change_fraction: f64,
    pub surface_par: f64,
    pub skim_pom: f64,
    pub skim_dom: f64,
    pub skim_cells: f64,
    pub alk_target: f64,
    pub ca_target: f64,
    pub temp_target: f64,
    pub feed_g_per_100l_day: f64,
    pub food_c: f64,
    pub food_n: f64,
    pub food_p: f64,
}

/// Replaces every `{ value, unit, source }` entry by its value, checking the annotations.
fn strip_annotations(v: &toml::Value, path: &str) -> Result<toml::Value, String> {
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

    pub fn from_toml(s: &str) -> Result<Params, String> {
        let table: toml::Table = s.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let plain = strip_annotations(&toml::Value::Table(table), "")?;
        plain.try_into::<Params>().map_err(|e| e.to_string())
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

    #[test]
    fn kinetics_are_addressed_by_ability_index() {
        let p = Params::default_params();
        assert_eq!(p.microbe.kin(1).k0, 1.3e-4); // ammonia oxidation, Martens-Habbena et al. 2009
        assert_eq!(p.microbe.kin(3).ki_o2, 0.005); // nitrate breathing is inhibited by oxygen
    }
}
