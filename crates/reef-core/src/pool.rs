//! The open water as one mixed pool: what it starts with, and its exchange with the room air.

use crate::carbonate::{co2_saturation, solve};
use crate::config::DT_S;
use crate::fields::{Field, N_FIELDS, Volumes};
use crate::inventory::{Elements, Ledger, field_elements};
use crate::params::Params;

/// `ln((298.15 - t) / (273.15 + t))`, the temperature variable of the gas solubility fits.
fn scaled_temp(temp_c: f64) -> f64 {
    ((298.15 - temp_c) / (273.15 + temp_c)).ln()
}

/// Oxygen concentration (mol/m³) of water in equilibrium with air.
/// Garcia & Gordon 1992, fit to the data of Benson & Krause, in µmol/kg.
pub fn o2_saturation(temp_c: f64, sal: f64, rho: f64) -> f64 {
    let ts = scaled_temp(temp_c);
    let a = [5.80871, 3.20291, 4.17887, 5.10006, -9.86643e-2, 3.80369];
    let b = [-7.01577e-3, -7.70028e-3, -1.13864e-2, -9.51519e-3];
    let c0 = -2.75915e-7;
    let poly = |k: &[f64]| k.iter().rev().fold(0.0, |acc, x| acc * ts + x);
    (poly(&a) + sal * poly(&b) + c0 * sal * sal).exp() * 1e-6 * rho
}

/// Nitrogen concentration (mol/m³) of water in equilibrium with air.
/// Hamme & Emerson 2004, in µmol/kg.
pub fn n2_saturation(temp_c: f64, sal: f64, rho: f64) -> f64 {
    let ts = scaled_temp(temp_c);
    let a = [6.42931, 2.92704, 4.32531, 4.69149];
    let b = [-7.44129e-3, -8.02566e-3, -1.46775e-2];
    let poly = |k: &[f64]| k.iter().rev().fold(0.0, |acc, x| acc * ts + x);
    (poly(&a) + sal * poly(&b)).exp() * 1e-6 * rho
}

/// Moves `amount` mol of a field across the water surface (positive = into the water) and
/// books it. Never removes more than is there.
fn transfer(pool: &mut [f64; N_FIELDS], f: Field, amount: f64, ledger: &mut Ledger) {
    let amount = amount.max(-pool[f as usize]);
    pool[f as usize] += amount;
    let moved: Elements = field_elements(f).scaled(amount.abs());
    if amount >= 0.0 {
        ledger.imported.add(moved);
    } else {
        ledger.exported.add(moved);
    }
}

/// One step of gas exchange with the room air for oxygen, nitrogen and carbon dioxide.
pub fn gas_exchange(
    pool: &mut [f64; N_FIELDS],
    temp_c: f64,
    surface_m2: f64,
    vol: &Volumes,
    p: &Params,
    ledger: &mut Ledger,
) {
    let (sal, rho) = (p.physics.salinity, p.physics.rho_sw);
    let conc = |pool: &[f64; N_FIELDS], f: Field| pool[f as usize] / vol.pool_m3;
    // mol that cross per unit of concentration difference in one step
    let rate = p.physics.k_gas * surface_m2 * DT_S;

    let o2 = rate * (o2_saturation(temp_c, sal, rho) - conc(pool, Field::O2));
    let n2 = rate * (n2_saturation(temp_c, sal, rho) - conc(pool, Field::N2));
    let carb = solve(conc(pool, Field::Dic), conc(pool, Field::Alk), conc(pool, Field::Ca), temp_c, sal, rho);
    let co2 = rate * (co2_saturation(p.physics.pco2_room, temp_c, sal, rho) - carb.co2);

    transfer(pool, Field::O2, o2, ledger);
    transfer(pool, Field::N2, n2, ledger);
    transfer(pool, Field::Dic, co2, ledger);
}

/// Clean saltwater at the target temperature, in equilibrium with the room air.
pub fn initial_pool(vol: &Volumes, p: &Params) -> [f64; N_FIELDS] {
    let (sal, rho, temp_c) = (p.physics.salinity, p.physics.rho_sw, p.equipment.temp_target);
    let (alk, ca, mg) = (2.5, 10.3, 53.0);
    // Dissolved inorganic carbon whose CO2 matches the room air; CO2 rises steadily with it.
    let target = co2_saturation(p.physics.pco2_room, temp_c, sal, rho);
    let (mut lo, mut hi) = (0.0, 2.0 * alk);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if solve(mid, alk, ca, temp_c, sal, rho).co2 < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let mut conc = [0.0; N_FIELDS];
    conc[Field::Alk as usize] = alk;
    conc[Field::Ca as usize] = ca;
    conc[Field::Mg as usize] = mg;
    conc[Field::Dic as usize] = 0.5 * (lo + hi);
    conc[Field::O2 as usize] = o2_saturation(temp_c, sal, rho);
    conc[Field::N2 as usize] = n2_saturation(temp_c, sal, rho);
    conc[Field::Po4 as usize] = p.start.water_po4;
    conc[Field::Si as usize] = p.start.water_si;
    conc[Field::No3 as usize] = p.start.water_no3;
    conc.map(|c| c * vol.pool_m3)
}

/// One step of evaporation: the water level drops, the dissolved matter stays.
pub fn evaporate(volume_factor: &mut f64, p: &Params) {
    *volume_factor -= p.physics.evap_per_day * DT_S / 86400.0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fields::{Field, Volumes};
    use crate::inventory::{Ledger, amounts_elements};
    use crate::params::Params;

    fn test_volumes() -> (Volumes, Params) {
        let vol = Volumes {
            cell_m3: 5.85e-6,
            face_m2: 0.00195,
            pool_m3: 0.3,
            pore_water_m3: vec![],
            crowd_m3: vec![],
            face_m2_of_cell: 7.2e-5,
        };
        (vol, Params::default_params())
    }

    #[test]
    fn saturations() {
        assert!((0.205..0.217).contains(&o2_saturation(25.0, 35.0, 1025.0)));
        assert!((0.37..0.41).contains(&n2_saturation(25.0, 35.0, 1025.0)));
        assert!(o2_saturation(20.0, 35.0, 1025.0) > o2_saturation(28.0, 35.0, 1025.0));
        assert!(o2_saturation(25.0, 0.0, 1000.0) > o2_saturation(25.0, 35.0, 1025.0));
    }

    #[test]
    fn initial_water_is_seawater() {
        let (vol, p) = test_volumes();
        let pool = initial_pool(&vol, &p);
        let conc = |f: Field| pool[f as usize] / vol.pool_m3;
        assert!((conc(Field::Alk) - 2.5).abs() < 1e-12);
        assert!((conc(Field::Ca) - 10.3).abs() < 1e-12);
        assert!((conc(Field::Mg) - 53.0).abs() < 1e-12);
        assert!((1.9..2.4).contains(&conc(Field::Dic)), "DIC {}", conc(Field::Dic));
        for f in [Field::Tan, Field::No2, Field::DomLC, Field::PomC] {
            assert_eq!(conc(f), 0.0);
        }
        // a fresh salt mix carries traces of nitrate and phosphate
        assert!((conc(Field::No3) - p.start.water_no3).abs() < 1e-15);
        assert!((conc(Field::Po4) - p.start.water_po4).abs() < 1e-15);
    }

    #[test]
    fn exchange_conserves_through_the_ledger() {
        let (vol, p) = test_volumes();
        let mut pool = initial_pool(&vol, &p);
        let mut led = Ledger::default();
        pool[Field::O2 as usize] *= 0.5;
        let half = pool[Field::O2 as usize];
        let before = amounts_elements(&pool);
        gas_exchange(&mut pool, 25.0, 1.0, &vol, &p, &mut led);
        let after = amounts_elements(&pool);
        assert!(pool[Field::O2 as usize] > half, "oxygen must dissolve into depleted water");
        assert!(led.imported.o > 0.0);
        assert!((after.o - before.o - (led.imported.o - led.exported.o)).abs() < 1e-12);
        assert!((after.c - before.c - (led.imported.c - led.exported.c)).abs() < 1e-12);
        assert!((after.n - before.n - (led.imported.n - led.exported.n)).abs() < 1e-12);
    }

    #[test]
    fn supersaturated_gas_escapes() {
        let (vol, p) = test_volumes();
        let mut pool = initial_pool(&vol, &p);
        let mut led = Ledger::default();
        pool[Field::O2 as usize] *= 1.5;
        let high = pool[Field::O2 as usize];
        gas_exchange(&mut pool, 25.0, 1.0, &vol, &p, &mut led);
        assert!(pool[Field::O2 as usize] < high && led.exported.o > 0.0);
    }

    #[test]
    fn fresh_pool_is_at_equilibrium() {
        let (vol, p) = test_volumes();
        let mut pool = initial_pool(&vol, &p);
        let start = pool;
        let mut led = Ledger::default();
        for _ in 0..100 {
            gas_exchange(&mut pool, 25.0, 1.0, &vol, &p, &mut led);
        }
        for f in [Field::O2, Field::N2, Field::Dic] {
            assert!((pool[f as usize] / start[f as usize] - 1.0).abs() < 1e-6, "{f:?} drifted");
        }
    }

    #[test]
    fn evaporation_lowers_the_level_by_one_percent_a_day() {
        let (_, p) = test_volumes();
        let mut level = 1.0;
        for _ in 0..8640 {
            evaporate(&mut level, &p);
        }
        assert!((level - 0.99).abs() < 1e-9);
    }
}
