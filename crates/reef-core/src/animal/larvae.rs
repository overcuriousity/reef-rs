//! The open water's gametes and larvae (framework design, section 6; patch 2c). The pool is
//! one mixed body of water, so they are kept as counts: each species' active sperm, and the
//! cohorts of eggs and larvae, one per spawning female.

use crate::animal::SpawnWater;
use crate::animal::body::{AnimalOut, Intake, add_at, digest};
use crate::animal::species::AnimalDef;
use crate::fields::{Field, N_FIELDS};
use crate::world::World;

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
        // settling, once able: old enough, and a larva that feeds grown enough
        // (water.today.settled is booked when settlers actually place)
        if c.age_s >= l.days * 86_400.0 && l.feeding.is_none_or(|f| c.c_each >= f.settle_c) {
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

/// The water a larva of `c_each` carbon clears, m³/s, of a species whose larva of an egg's carbon
/// `c_egg` clears `at_egg`. Its breathing grows with its carbon too; a clearance that did not would
/// cap its size.
fn clears(at_egg: f64, c_each: f64, c_egg: f64) -> f64 {
    at_egg * if c_egg > 0.0 { (c_each / c_egg).max(0.0) } else { 1.0 }
}

/// One step of `dt_s` of the feeding larvae's meals (the crab's zoeae) in an open water of
/// `pool_m3`: one of an egg's carbon clears `clearance_m3_s` of drifting cells, every strain alike,
/// and of particles, a larger one more by its carbon (as its breathing grows; `clears`); all cohorts together take `1 - exp(-share)` of what is there, by the water each
/// clears, and none more than `ration_per_day` of its carbon a day. What they eat is digested as
/// any animal's (`body::digest`) and grows the larvae, those settled and still waiting
/// (`Cohort::settled`) as well.
pub(crate) fn larvae_feed(w: &mut World, pool_m3: f64, dt_s: f64) {
    if pool_m3.is_nan() || pool_m3 <= 0.0 {
        return;
    }
    // (cohort, larvae, the share of the water they clear, the most they eat, mol C)
    let mut eaters: Vec<(usize, f64, f64, f64)> = Vec::new();
    for (i, c) in w.animals.water.cohorts.iter().enumerate() {
        let n = c.larvae + c.settled;
        let Some(def) = w.animals.defs.get(c.species as usize) else { continue };
        if let (Some(f), true) = (def.larva().and_then(|l| l.feeding), n > 0.0) {
            eaters.push((i, n, clears(f.clearance_m3_s, c.c_each, def.body.c_egg) * n * dt_s / pool_m3, f.ration_per_day * dt_s / 86_400.0 * n * c.c_each));
        }
    }
    let cleared: f64 = eaters.iter().map(|e| e.2).sum();
    if cleared <= 0.0 {
        return;
    }
    let taken = (1.0 - (-cleared).exp()) / cleared;
    let cells: Vec<f64> = w.reg.strains.iter().map(|s| s.pool_c.max(0.0)).collect();
    let particles = [Field::PomC, Field::PomN, Field::PomP].map(|f| w.pool[f as usize].max(0.0));
    let there: f64 = cells.iter().sum::<f64>() + particles[0];
    for (i, n, share, most) in eaters {
        let mut part = share * taken;
        if there * part > most {
            part = most / there;
        }
        let ate = Intake {
            cells: cells.iter().enumerate().map(|(k, c)| (k, c * part)).filter(|(_, c)| *c > 0.0).collect(),
            particles: vec![(None, particles.map(|v| v * part))],
            ..Intake::default()
        };
        let species = w.animals.water.cohorts[i].species;
        let assim = w.animals.defs[species as usize].body.assim;
        let (mut out, mut here) = (AnimalOut::default(), [0.0; N_FIELDS]);
        let built = digest(&ate, assim, &mut out, &mut here);
        add_at(&mut out, None, &here);
        w.book_animal_out(&out);
        w.animals.water.cohorts[i].c_each += built / n;
        w.animals.today.ate(species, out.ate_c);
        w.animals.species_today_mut(species).eaten_c += out.ate_c;
    }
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

    /// The trochus's larvae after a day, to the last digit as before larvae could feed (plan
    /// 5b): the numbers were taken from the program of commit 2fa41eb.
    #[test]
    fn trochus_larvae_live_as_before() {
        let defs = built_in_animals();
        let mut w = SpawnWater {
            sperm: vec![0.0, 1e9],
            cohorts: vec![cohort(50_000.0, 0.0, c_each()), Cohort { age_s: 3.4 * DAY, ..cohort(10.0, 40_000.0, c_each()) }],
            ..SpawnWater::default()
        };
        let (dead, burnt, settled) = run(&mut w, &defs, 1.0 * DAY);
        let c = &w.cohorts;
        let got = [c[0].eggs, c[0].larvae, c[0].c_each, c[1].larvae, c[1].settled, w.sperm[1], dead, burnt, settled];
        let want = [
            0.15637041971948495, 10458.561368717816, 4.680400483078482e-9, 1473.6241925167233, 0.5483841077823253,
            6144.212353328258, 0.00037367633070230926, 0.00010113612702868945, 0.00011740883667058546,
        ];
        assert_eq!(got, want);
    }

    /// A small world with `n` zoeae of `c_each` mol C, `age` days old, and nothing else in its
    /// open water's animals; `food` mol C per m³ of particles of living composition.
    fn with_zoeae(n: f64, c_each: f64, age: f64, food: f64) -> (World, f64) {
        let mut w = crate::testutil::small_world(3);
        w.animals.foragers.clear();
        w.animals.list.clear();
        w.temp_c = 25.0;
        let pool_m3 = w.build_cache().vol.pool_m3;
        for s in &mut w.reg.strains {
            s.pool_c = 0.0;
        }
        w.pool[Field::PomC as usize] = food * pool_m3;
        w.pool[Field::PomN as usize] = food * pool_m3 * crate::inventory::BIOMASS_N_PER_C;
        w.pool[Field::PomP as usize] = food * pool_m3 * crate::inventory::BIOMASS_P_PER_C;
        let def = &w.animals.defs[5];
        let g = crate::animal::crab::starting_genome(def, def.crab.as_ref().unwrap().seed);
        let mut father = g.clone();
        father.start.0.iter_mut().for_each(|v| *v = 0.5 * *v + 0.01);
        father.diet.fill(0.25);
        w.animals.water.cohorts = vec![Cohort {
            species: 5,
            age_s: age * DAY,
            parents: Some(Box::new((g, father))),
            ..cohort(0.0, n, c_each)
        }];
        (w, pool_m3)
    }

    const EGG: f64 = 2.5e-7;

    #[test]
    fn zoeae_grow_on_what_they_eat() {
        // a thin soup: what they clear is far below their ration
        let (mut w, pool_m3) = with_zoeae(1300.0, EGG, 1.0, 1.0e-3);
        w.reg.strains[0].pool_c = 1.0e-3 * pool_m3;
        w.animals.water.cohorts[0].settled = 0.5;
        let before = w.inventory();
        larvae_feed(&mut w, pool_m3, 60.0);
        assert!(w.drift_since(before) < 1e-12, "{:e}", w.drift_since(before));
        let share = 1.0 - (-2.3e-10 * 1300.5 * 60.0 / pool_m3).exp();
        let ate = share * 2.0e-3 * pool_m3;
        assert!((w.animals.today.eaten_c - ate).abs() < 1e-9 * ate, "{} {ate}", w.animals.today.eaten_c);
        let grew = (w.animals.water.cohorts[0].c_each - EGG) * 1300.5;
        assert!((grew - 0.7 * ate).abs() < 1e-6 * ate, "{grew}");
        assert!((w.reg.strains[0].pool_c / (1.0e-3 * pool_m3) - (1.0 - share)).abs() < 1e-12);
        // a snail's larvae live on their yolk
        w.animals.water.cohorts = vec![cohort(0.0, 1000.0, 1.0e-9)];
        larvae_feed(&mut w, pool_m3, 60.0);
        assert_eq!(w.animals.water.cohorts[0].c_each, 1.0e-9);
    }

    /// What one larva of `c_each` takes in a minute from thin soup, mol C.
    fn takes(c_each: f64) -> f64 {
        let (mut w, pool_m3) = with_zoeae(1.0, c_each, 1.0, 1.0e-3);
        larvae_feed(&mut w, pool_m3, 60.0);
        w.animals.today.eaten_c
    }

    #[test]
    fn a_larger_larva_clears_more() {
        // the water it cleared: what it took is a hair less than in proportion, as food runs down
        let there = {
            let (w, _) = with_zoeae(1.0, EGG, 1.0, 1.0e-3);
            w.pool[Field::PomC as usize]
        };
        let cleared = |c_each: f64| -(-takes(c_each) / there).ln_1p();
        assert!((cleared(4.0 * EGG) / cleared(EGG) - 4.0).abs() < 4.0e-9);
    }

    #[test]
    fn at_egg_size_nothing_changes() {
        let (_, pool_m3) = with_zoeae(1.0, EGG, 1.0, 1.0e-3);
        let share = 1.0 - (-2.3e-10 * 60.0 / pool_m3).exp();
        assert!((takes(EGG) / (share * 1.0e-3 * pool_m3) - 1.0).abs() < 1e-9);
    }

    /// Whether a larva in food held at `food` mol C per m³ is grown enough to settle by `days`.
    fn grows_up(food: f64, days: u32) -> bool {
        let (mut w, pool_m3) = with_zoeae(1300.0, EGG, 0.0, food);
        let (defs, held) = (w.animals.defs.clone(), w.pool.clone());
        let enough = defs[5].larva().unwrap().feeding.unwrap().settle_c;
        for _ in 0..24 * days {
            w.pool.clone_from(&held);
            larvae_feed(&mut w, pool_m3, 3600.0);
            step_water(&mut w.animals.water, &defs, pool_m3, 25.0, 3600.0);
            match w.animals.water.cohorts.first() {
                Some(c) if c.c_each >= enough => return true,
                Some(_) => {}
                None => return false,
            }
        }
        false
    }

    #[test]
    fn a_larva_grows_up_where_there_is_food_enough() {
        assert!(grows_up(8.0e-3, 15));
        assert!(!grows_up(5.0e-3, 30));
    }

    #[test]
    fn two_broods_share_the_food() {
        let (mut w, pool_m3) = with_zoeae(1000.0, EGG, 1.0, 1.0e-3);
        // so many that they clear the whole water several times a step
        let mut more = w.animals.water.cohorts[0].clone();
        more.larvae = 3.0e12;
        w.animals.water.cohorts[0].larvae = 1.0e12;
        w.animals.water.cohorts.push(more);
        w.pool[Field::PomC as usize] = 1.0;
        let before = w.inventory();
        larvae_feed(&mut w, pool_m3, 60.0);
        assert!(w.pool[Field::PomC as usize] >= 0.0 && w.animals.today.eaten_c <= 1.0);
        assert!(w.drift_since(before) < 1e-9);
        let c = &w.animals.water.cohorts;
        assert!((c[0].c_each - c[1].c_each).abs() < 1e-15, "each larva the same");
    }

    #[test]
    fn a_full_ration_is_not_exceeded() {
        let (mut w, pool_m3) = with_zoeae(1300.0, EGG, 1.0, 10.0);
        larvae_feed(&mut w, pool_m3, 60.0);
        let ration = 1300.0 * EGG * 60.0 / DAY;
        assert!((w.animals.today.eaten_c - ration).abs() < 1e-9 * ration, "{} {ration}", w.animals.today.eaten_c);
        assert!((w.animals.water.cohorts[0].c_each / EGG - 1.0 - 0.7 * 60.0 / DAY).abs() < 1e-9);
    }

    #[test]
    fn zoeae_without_food_never_settle() {
        let (mut w, pool_m3) = with_zoeae(1300.0, EGG, 0.0, 0.0);
        let defs = w.animals.defs.clone();
        let mut last = EGG;
        for day in 1..=30 {
            larvae_feed(&mut w, pool_m3, DAY);
            let out = step_water(&mut w.animals.water, &defs, pool_m3, 25.0, DAY);
            assert!(out.settling.is_empty() && out.dead_c.is_finite() && out.burnt_c.is_finite());
            let c = &w.animals.water.cohorts[0];
            assert!(c.c_each > 0.0 && c.c_each < last && c.settled == 0.0, "day {day}: {}", c.c_each);
            assert_eq!(c.larvae > 0.0, day < 30, "day {day}");
            last = c.c_each;
        }
        drop_empty(&mut w.animals.water);
        assert!(w.animals.water.cohorts.is_empty());
        // grown and old enough they settle; grown but young they do not
        let settles = |c_each: f64, age: f64| {
            let (mut w, pool_m3) = with_zoeae(1300.0, c_each, age, 0.0);
            step_water(&mut w.animals.water, &defs, pool_m3, 25.0, 60.0);
            w.animals.water.cohorts[0].settled > 0.0
        };
        assert!(settles(1.3e-6, 15.0) && !settles(1.3e-6, 14.0) && !settles(1.1e-6, 15.0));
    }

    #[test]
    fn a_settler_is_a_young_crab_of_both_parents() {
        let (mut w, _) = with_zoeae(0.0, 1.3e-6, 15.0, 0.0);
        w.params.animal.mutation_sigma = 0.0;
        w.animals.water.cohorts[0].settled = 12.0;
        let (mother, father) = *w.animals.water.cohorts[0].parents.clone().unwrap();
        let before = w.inventory();
        while w.animals.foragers.is_empty() {
            w.step();
            assert!(w.step < 20);
        }
        assert_eq!(w.animals.foragers.len(), 12);
        assert!(w.drift_since(before) < 1e-12, "{:e}", w.drift_since(before));
        w.animals.check().unwrap();
        for f in &w.animals.foragers {
            let c = f.crab.as_ref().unwrap();
            let g = &c.genome;
            assert!((0..g.start.0.len()).all(|i| [mother.start.0[i], father.start.0[i]].contains(&g.start.0[i])));
            assert!(g.start != mother.start && g.start != father.start, "of both");
            assert_eq!(c.mind.now, g.start, "nothing learned yet");
            assert_eq!((f.a.species, f.a.stage, f.shell_mol, c.size_c, c.soft_s), (5, 0, 0.0, f.a.c, 0.0));
            let crate::animal::senses::Spot::Surface { slot } = crate::animal::senses::spot_of_animal(&w, &f.a) else {
                panic!("not on a surface")
            };
            assert!(crate::animal::crab::is_rock(&w, slot as u32), "on rock");
        }
        let g = |k: usize| &w.animals.foragers[k].crab.as_ref().unwrap().genome;
        assert!(g(0) != g(1), "each its own mix");
        assert!((0..12).any(|k| w.animals.foragers[k].a.female) && (0..12).any(|k| !w.animals.foragers[k].a.female));
    }
}
