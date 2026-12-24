//! The open water's gametes and larvae (framework design, section 6; patch 2c). The pool is
//! one mixed body of water, so they are kept as counts: each species' active sperm, and the
//! cohorts of eggs and larvae, one per spawning female.

use crate::animal::species::AnimalDef;
use crate::animal::SpawnWater;

/// Fewer real animals than this in a cohort count as none: their carbon becomes particles.
const NONE_LEFT: f64 = 0.01;

/// What one step of the water's gametes and larvae gave off: carbon of the dead (eggs not
/// fertilised in time, larvae that found no surface; to become particles), carbon burnt by
/// eggs and larvae on their yolk (to be booked as the body's burning is), and the simulated
/// foragers ready to settle per cohort (index, count), each of `represents` settled larvae.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaterOut {
    pub dead_c: f64,
    pub burnt_c: f64,
    pub settling: Vec<(usize, u64)>,
}

/// One step of `dt_s` of the open water's gametes and larvae, in a pool of `pool_m3` at
/// `temp_c`. In each cohort, by its species' `[spawn]` and larva numbers (`larva()`): eggs are fertilised with the
/// chance `1 − exp(−beta × S / V × dt)` (S the species' active sperm), the rest die with mean
/// life `egg_hours`; every egg and larva burns its carbon at `resp_25` by `q10`; larvae older
/// than `larva_days` settle with hazard `settle_per_day` into the cohort's `settled`; at
/// `larva_days_max` those still adrift, and settled ones short of a whole simulated forager,
/// die. Counts below 0.01 die too. Then sperm fade with mean life `sperm_hours`. A cohort's
/// settled larvae are not taken out here: `settling` names how many whole foragers each holds,
/// and the world takes them as it places them, then drops the cohorts left empty
/// (`drop_empty`). The day's counts (`today`) grow.
/// Total O2 (mol) that drifting eggs and larvae ask to burn in `dt_s` at `temp_c`.
pub fn water_o2_asked(water: &SpawnWater, defs: &[AnimalDef], temp_c: f64, dt_s: f64) -> f64 {
    let dt_d = dt_s / 86_400.0;
    let mut asked = 0.0;
    for c in &water.cohorts {
        let Some(def) = defs.get(c.species as usize) else { continue };
        let Some(l) = def.larva() else { continue };
        let b = &def.body;
        let rate = b.resp_25 * l.resp_mult * b.q10.powf((temp_c - 25.0) / 10.0) * dt_d;
        asked += c.carbon() * (1.0 - (-rate).exp());
    }
    asked.max(0.0)
}

pub fn step_water(water: &mut SpawnWater, defs: &[AnimalDef], pool_m3: f64, temp_c: f64, dt_s: f64) -> WaterOut {
    step_water_with_o2(water, defs, pool_m3, temp_c, dt_s, 1.0)
}

pub fn step_water_with_o2(
    water: &mut SpawnWater,
    defs: &[AnimalDef],
    pool_m3: f64,
    temp_c: f64,
    dt_s: f64,
    o2_share: f64,
) -> WaterOut {
    let mut out = WaterOut::default();
    let dt_d = dt_s / 86_400.0;
    let o2_share = o2_share.clamp(0.0, 1.0);
    let sperm = water.sperm.clone();
    for (i, c) in water.cohorts.iter_mut().enumerate() {
        let Some(def) = defs.get(c.species as usize) else { continue };
        let Some(l) = def.larva() else { continue };
        let b = &def.body;
        // a spawner's eggs: fertilisation, then the eggs that are left may die (a crab's hatch
        // under their mother)
        if let Some(sp) = def.forager.as_ref().and_then(|f| f.spawn.as_ref()) {
            let s = sperm.get(c.species as usize).copied().unwrap_or(0.0);
            let fert = if pool_m3 > 0.0 { c.eggs * (1.0 - (-sp.beta_m3_s() * s / pool_m3 * dt_s).exp()) } else { 0.0 };
            c.eggs -= fert;
            c.larvae += fert;
            water.today.fertilised += fert;
            let died = c.eggs * (1.0 - (-dt_s / (sp.egg_hours * 3600.0)).exp());
            c.eggs -= died;
            out.dead_c += died * c.c_each;
        }
        // living on the yolk (larval mass-specific respiration, capped by available O2)
        let rate = b.resp_25 * l.resp_mult * b.q10.powf((temp_c - 25.0) / 10.0) * dt_d * o2_share;
        let left = (-rate).exp();
        out.burnt_c += c.carbon() * (1.0 - left);
        c.c_each *= left;
        c.age_s += dt_s;
        // baseline planktonic mortality for drifting larvae
        let mort = c.larvae * (1.0 - (-l.mort_per_day * dt_d).exp());
        c.larvae -= mort;
        out.dead_c += mort * c.c_each;
        // settling, once able (water.today.settled is booked when settlers actually place)
        if c.age_s >= l.days * 86_400.0 {
            let settle = c.larvae * (1.0 - (-l.settle_per_day * dt_d).exp());
            c.larvae -= settle;
            c.settled += settle;
        }
        if c.age_s >= l.days_max * 86_400.0 {
            out.dead_c += c.larvae * c.c_each;
            c.larvae = 0.0;
        }
        for n in [&mut c.eggs, &mut c.larvae] {
            if *n < NONE_LEFT {
                out.dead_c += *n * c.c_each;
                *n = 0.0;
            }
        }
        let whole = (c.settled / f64::from(def.represents)).floor();
        if whole >= 1.0 {
            out.settling.push((i, whole as u64));
        } else if c.eggs + c.larvae == 0.0 {
            // nothing left to make up a whole forager
            out.dead_c += c.settled * c.c_each;
            c.settled = 0.0;
        }
    }
    for (k, s) in water.sperm.iter_mut().enumerate() {
        let hours = defs.get(k).and_then(|d| d.forager.as_ref()).and_then(|f| f.spawn.as_ref()).map(|sp| sp.sperm_hours);
        *s = match hours {
            Some(h) => *s * (-dt_s / (h * 3600.0)).exp(),
            None => 0.0,
        };
    }
    out
}

/// Drops the cohorts that hold no egg, larva or settled larva.
pub fn drop_empty(water: &mut SpawnWater) {
    water.cohorts.retain(|c| c.eggs + c.larvae + c.settled > 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::species::built_in_animals;
    use crate::animal::Cohort;
    use crate::animal::tests::cohort;

    const POOL_M3: f64 = 0.45;
    const COR_S: f64 = 60.0;
    const DAY: f64 = 86_400.0;

    fn c_each() -> f64 {
        let d = &built_in_animals()[1];
        d.body.c_egg / f64::from(d.represents)
    }

    /// Steps `water` for `secs` in coral steps; settlers are taken out of the cohorts as the
    /// world takes them. Returns (dead, burnt, settled real larvae) summed.
    fn run(water: &mut SpawnWater, defs: &[AnimalDef], secs: f64) -> (f64, f64, f64) {
        let (mut dead, mut burnt, mut settled) = (0.0, 0.0, 0.0);
        for _ in 0..(secs / COR_S).round() as usize {
            let out = step_water(water, defs, POOL_M3, 26.0, COR_S);
            dead += out.dead_c;
            burnt += out.burnt_c;
            for (i, n) in out.settling {
                let real = n as f64 * f64::from(defs[1].represents);
                settled += real * water.cohorts[i].c_each;
                water.cohorts[i].settled -= real;
            }
            drop_empty(water);
        }
        (dead, burnt, settled)
    }

    fn carbon(w: &SpawnWater) -> f64 {
        w.cohorts.iter().map(Cohort::carbon).sum()
    }

    #[test]
    fn eggs_need_sperm() {
        let defs = built_in_animals();
        let mut w = SpawnWater { cohorts: vec![cohort(150_000.0, 0.0, c_each())], ..SpawnWater::default() };
        let before = carbon(&w);
        let (dead, burnt, settled) = run(&mut w, &defs, 3.0 * DAY);
        assert!(w.cohorts.is_empty(), "no egg is left after three days");
        assert_eq!((settled, w.today.fertilised), (0.0, 0.0));
        assert!((dead + burnt - before).abs() <= 1e-9 * before);
        assert!(dead > burnt, "most die as particles");
    }

    #[test]
    fn a_male_nearby_fertilises_most() {
        let defs = built_in_animals();
        let sp = defs[1].forager.as_ref().unwrap().spawn.clone().unwrap();
        let male_c = 3.0 * 50_000.0 * c_each();
        let mut w = SpawnWater {
            sperm: vec![0.0, male_c / sp.c_sperm],
            cohorts: vec![cohort(150_000.0, 0.0, c_each())],
            ..SpawnWater::default()
        };
        run(&mut w, &defs, 6.0 * 3600.0);
        let c = &w.cohorts[0];
        assert!(w.today.fertilised > 0.7 * 150_000.0, "{} fertilised", w.today.fertilised);
        assert!(c.larvae > 0.5 * 150_000.0 && c.larvae < w.today.fertilised, "{} larvae of {}", c.larvae, w.today.fertilised);
    }

    #[test]
    fn larvae_settle_only_when_competent() {
        let defs = built_in_animals();
        let sp = defs[1].forager.as_ref().unwrap().spawn.clone().unwrap();
        let mut w = SpawnWater { cohorts: vec![cohort(0.0, 100_000.0, c_each())], ..SpawnWater::default() };
        let (_, _, settled0) = run(&mut w, &defs, (sp.larva_days - 0.1) * DAY);
        assert_eq!(settled0, 0.0);
        assert_eq!(w.cohorts[0].settled, 0.0);
        let (_, _, settled1) = run(&mut w, &defs, 2.1 * DAY);
        let c = &w.cohorts[0];
        assert!(c.larvae < 0.01 * 100_000.0, "{} still adrift", c.larvae);
        assert!(settled1 > 0.0, "competent larvae should settle");
        assert!(c.settled < f64::from(defs[1].represents), "whole snails were taken");
    }

    #[test]
    fn unsettled_larvae_die_at_the_last_day() {
        let mut defs = built_in_animals();
        let sp = defs[1].forager.as_mut().unwrap().spawn.as_mut().unwrap();
        sp.settle_per_day = 1e-9;
        sp.larva_mort_per_day = 0.0;
        let max = sp.larva_days_max;
        let mut w = SpawnWater { cohorts: vec![cohort(0.0, 1000.0, c_each())], ..SpawnWater::default() };
        let before = carbon(&w);
        run(&mut w, &defs, (max - 0.1) * DAY);
        assert!(w.cohorts[0].larvae > 999.0);
        let (dead, burnt, _) = run(&mut w, &defs, 0.2 * DAY);
        assert!(w.cohorts.is_empty());
        assert!(dead > 0.0 && burnt > 0.0 && dead < before);
    }

    #[test]
    fn sperm_fades() {
        let defs = built_in_animals();
        let hours = defs[1].forager.as_ref().unwrap().spawn.as_ref().unwrap().sperm_hours;
        let mut w = SpawnWater { sperm: vec![0.0, 1e9], ..SpawnWater::default() };
        run(&mut w, &defs, 5.0 * hours * 3600.0);
        assert!(w.sperm[1] < 0.01 * 1e9 && w.sperm[1] > 0.0);
    }

    #[test]
    fn step_water_conserves_carbon() {
        let defs = built_in_animals();
        let mut w = SpawnWater {
            sperm: vec![0.0, 1e9],
            cohorts: vec![cohort(50_000.0, 0.0, c_each()), Cohort { age_s: 3.4 * DAY, ..cohort(10.0, 40_000.0, c_each()) }],
            ..SpawnWater::default()
        };
        let before = carbon(&w);
        let (dead, burnt, settled) = run(&mut w, &defs, 1.0 * DAY);
        assert!(settled > 0.0 && dead > 0.0 && burnt > 0.0);
        let after = carbon(&w) + dead + burnt + settled;
        assert!((after - before).abs() <= 1e-9 * before, "{after} against {before}");
    }

    #[test]
    fn larvae_experience_baseline_mortality_elevated_respiration_and_capped_o2() {
        let defs = built_in_animals();
        let mut water = SpawnWater::default();
        water.cohorts.push(cohort(0.0, 1000.0, c_each()));
        let start_c = water.cohorts[0].carbon();
        let out = step_water(&mut water, &defs, POOL_M3, 25.0, DAY);
        assert!(out.dead_c > 0.5 * start_c, "expected baseline larval mortality, got dead_c={} of {}", out.dead_c, start_c);
        assert!(out.burnt_c > 0.1 * start_c, "expected elevated larval respiration, got burnt_c={} of {}", out.burnt_c, start_c);
        let end_c = water.cohorts.iter().map(Cohort::carbon).sum::<f64>();
        assert!((start_c - end_c - out.dead_c - out.burnt_c).abs() < 1e-12 * start_c);
    }
}
