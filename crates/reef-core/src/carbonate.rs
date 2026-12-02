//! The carbonate system of seawater: from dissolved inorganic carbon and alkalinity to pH,
//! the carbonate species and the aragonite saturation state.
//!
//! Alkalinity is modelled as `[HCO3-] + 2[CO3--] + [B(OH)4-] + [OH-] - [H+]` on the total pH
//! scale. Constants follow Dickson, Sabine & Christian 2007, "Guide to Best Practices for
//! Ocean CO2 Measurements", chapter 5. The tests compare the result with PyCO2SYS.

/// Equilibrium constants on the total scale, in mol/kg of seawater.
struct Constants {
    k0: f64,
    k1: f64,
    k2: f64,
    kb: f64,
    kw: f64,
    ksp_arag: f64,
    total_boron: f64,
}

fn constants(temp_c: f64, sal: f64) -> Constants {
    let t = temp_c + 273.15;
    let (ln_t, sqrt_s) = (t.ln(), sal.sqrt());
    let t100 = t / 100.0;
    // Weiss 1974: solubility of CO2, mol/(kg atm).
    let k0 = (93.4517 / t100 - 60.2409
        + 23.3585 * t100.ln()
        + sal * (0.023517 - 0.023656 * t100 + 0.0047036 * t100 * t100))
        .exp();
    // Lueker, Dickson & Keeling 2000: carbonic acid.
    let k1 = 10f64
        .powf(-3633.86 / t + 61.2172 - 9.67770 * ln_t + 0.011555 * sal - 0.0001152 * sal * sal);
    let k2 = 10f64
        .powf(-471.78 / t - 25.9290 + 3.16967 * ln_t + 0.01781 * sal - 0.0001122 * sal * sal);
    // Dickson 1990: boric acid.
    let kb = ((-8966.90 - 2890.53 * sqrt_s - 77.942 * sal + 1.728 * sal * sqrt_s
        - 0.0996 * sal * sal)
        / t
        + 148.0248
        + 137.1942 * sqrt_s
        + 1.62142 * sal
        + (-24.4344 - 25.085 * sqrt_s - 0.2474 * sal) * ln_t
        + 0.053105 * sqrt_s * t)
        .exp();
    // Millero 1995: water.
    let kw = (148.9652 - 13847.26 / t - 23.6521 * ln_t
        + (118.67 / t - 5.977 + 1.0495 * ln_t) * sqrt_s
        - 0.01615 * sal)
        .exp();
    // Mucci 1983: aragonite solubility product, (mol/kg)^2.
    let ksp_arag = 10f64.powf(
        -171.945 - 0.077993 * t
            + 2903.293 / t
            + 71.595 * t.log10()
            + (-0.068393 + 0.0017276 * t + 88.135 / t) * sqrt_s
            - 0.10018 * sal
            + 0.0059415 * sal * sqrt_s,
    );
    // Uppström 1974: total boron, mol/kg.
    let total_boron = 0.0004157 * sal / 35.0;
    Constants { k0, k1, k2, kb, kw, ksp_arag, total_boron }
}

/// The carbonate system at equilibrium. Concentrations in mol/m³.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarbState {
    pub ph_total: f64,
    /// Dissolved CO2 (including carbonic acid).
    pub co2: f64,
    pub hco3: f64,
    pub co3: f64,
    /// Aragonite saturation state: above 1, aragonite can precipitate.
    pub omega_arag: f64,
    /// Partial pressure of CO2 the water is in equilibrium with.
    pub pco2_atm: f64,
}

/// Solves the carbonate system from dissolved inorganic carbon, alkalinity and calcium
/// (all mol/m³; alkalinity in eq/m³), temperature, salinity and seawater density (kg/m³).
pub fn solve(dic: f64, alk: f64, ca: f64, temp_c: f64, sal: f64, rho: f64) -> CarbState {
    let c = constants(temp_c, sal);
    let (dic_kg, alk_kg) = (dic.max(0.0) / rho, alk / rho);
    // Alkalinity implied by a hydrogen ion concentration; falls steadily as `h` rises.
    let alk_at = |h: f64| {
        let denom = h * h + c.k1 * h + c.k1 * c.k2;
        dic_kg * (c.k1 * h + 2.0 * c.k1 * c.k2) / denom + c.total_boron * c.kb / (c.kb + h)
            + c.kw / h
            - h
    };
    // Bisection on pH: at low pH the implied alkalinity is too small, at high pH too large.
    let (mut lo, mut hi) = (2.0f64, 12.0f64);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if alk_at(10f64.powf(-mid)) < alk_kg {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let ph_total = 0.5 * (lo + hi);
    let h = 10f64.powf(-ph_total);
    let denom = h * h + c.k1 * h + c.k1 * c.k2;
    let co2_kg = dic_kg * h * h / denom;
    let hco3_kg = dic_kg * c.k1 * h / denom;
    let co3_kg = dic_kg * c.k1 * c.k2 / denom;
    CarbState {
        ph_total,
        co2: co2_kg * rho,
        hco3: hco3_kg * rho,
        co3: co3_kg * rho,
        omega_arag: (ca / rho) * co3_kg / c.ksp_arag,
        pco2_atm: co2_kg / c.k0,
    }
}

/// Dissolved CO2 (mol/m³) in equilibrium with air of the given CO2 partial pressure.
pub fn co2_saturation(pco2_atm: f64, temp_c: f64, sal: f64, rho: f64) -> f64 {
    constants(temp_c, sal).k0 * pco2_atm * rho
}

#[cfg(test)]
mod tests {
    use super::*;

    const RHO: f64 = 1025.0;

    #[derive(Debug)]
    struct Row {
        temp_c: f64,
        sal: f64,
        ta: f64,
        dic: f64,
        ph_total: f64,
        pco2_uatm: f64,
        omega_arag: f64,
    }

    /// Reference values computed with PyCO2SYS (see tools/gen_carbonate_vectors.py).
    fn reference_rows() -> Vec<Row> {
        include_str!("../tests/data/carbonate_vectors.csv")
            .lines()
            .skip(1)
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                let v: Vec<f64> = l.split(',').map(|x| x.trim().parse().unwrap()).collect();
                Row { temp_c: v[0], sal: v[1], ta: v[2], dic: v[3], ph_total: v[4], pco2_uatm: v[5], omega_arag: v[6] }
            })
            .collect()
    }

    #[test]
    fn matches_reference_vectors() {
        let rows = reference_rows();
        assert_eq!(rows.len(), 36);
        for row in rows {
            let k = RHO * 1e-6; // µmol/kg -> mol/m³
            let ca = 0.01028 * row.sal / 35.0 * RHO;
            let s = solve(row.dic * k, row.ta * k, ca, row.temp_c, row.sal, RHO);
            assert!((s.ph_total - row.ph_total).abs() < 0.005, "pH {} for {row:?}", s.ph_total);
            assert!((s.pco2_atm * 1e6 / row.pco2_uatm - 1.0).abs() < 0.02, "pCO2 {} for {row:?}", s.pco2_atm * 1e6);
            assert!((s.omega_arag / row.omega_arag - 1.0).abs() < 0.02, "omega {} for {row:?}", s.omega_arag);
        }
    }

    #[test]
    fn species_sum_to_dic() {
        let s = solve(2.05, 2.36, 10.5, 25.0, 35.0, RHO);
        assert!((s.co2 + s.hco3 + s.co3 - 2.05).abs() < 1e-10);
        assert!((8.0..8.2).contains(&s.ph_total), "pH {}", s.ph_total);
        assert!((2.8..4.0).contains(&s.omega_arag), "omega {}", s.omega_arag);
    }

    #[test]
    fn saturation_round_trip() {
        let s = solve(2.0, 2.36, 10.5, 25.0, 35.0, RHO);
        assert!((co2_saturation(s.pco2_atm, 25.0, 35.0, RHO) / s.co2 - 1.0).abs() < 1e-6);
    }

    #[test]
    fn more_carbon_at_fixed_alkalinity_means_lower_ph() {
        let a = solve(1.9, 2.36, 10.5, 25.0, 35.0, RHO);
        let b = solve(2.2, 2.36, 10.5, 25.0, 35.0, RHO);
        assert!(b.ph_total < a.ph_total && b.pco2_atm > a.pco2_atm && b.omega_arag < a.omega_arag);
    }

    #[test]
    fn extreme_inputs_stay_finite() {
        for (dic, alk) in [(0.0, 2.3), (1e-9, 1e-9), (5.0, 0.5), (0.5, 5.0)] {
            let s = solve(dic, alk, 10.5, 25.0, 35.0, RHO);
            for v in [s.ph_total, s.co2, s.hco3, s.co3, s.omega_arag, s.pco2_atm] {
                assert!(v.is_finite() && v >= 0.0, "dic {dic} alk {alk}: {s:?}");
            }
        }
    }
}
