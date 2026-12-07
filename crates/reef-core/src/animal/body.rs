//! An animal's body: what it can reach to eat, its stresses, and (Task 6) eating, breathing,
//! excretion and death, booked against the pool and the pores.

use crate::animal::species::{AnimalDef, Diet, Food};
use crate::strain::Strain;
use crate::world::{Cache, World};

/// The weight a diet gives a strain in a film (`Food::Strains` of an ability it carries), the
/// largest of those that match; 0 if none does.
pub fn film_weight(diet: &Diet, strain: &Strain) -> f64 {
    diet.foods
        .iter()
        .filter_map(|(food, w)| match food {
            Food::Strains { ability } if strain.has(*ability) => Some(*w),
            _ => None,
        })
        .fold(0.0, f64::max)
}

/// The weight a diet gives a strain adrift: as in a film, or `Food::DriftingCells`, the larger.
pub fn drift_weight(diet: &Diet, strain: &Strain) -> f64 {
    let drifting = diet.foods.iter().filter(|(f, _)| *f == Food::DriftingCells).map(|(_, w)| *w).fold(0.0, f64::max);
    film_weight(diet, strain).max(drifting)
}

/// The weight a diet gives particulate organic matter: `Food::Particles` or
/// `Food::KeeperFood` (keeper food arrives as particles), the larger.
pub fn particle_weight(diet: &Diet) -> f64 {
    diet.foods
        .iter()
        .filter(|(f, _)| matches!(f, Food::Particles | Food::KeeperFood))
        .map(|(_, w)| *w)
        .fold(0.0, f64::max)
}

/// What an animal grazing `slot` can reach of each strain its diet eats there (weight above
/// 0), mol C: the biomass above the film's refuge share, times (1 − attach) as the grazer
/// strains meet it (master spec 6.4). A strain whose attach wish was not evaluated this step
/// counts as firm and is spared. One function for the senses and for eating.
// called from `World::step` once animals take part in it (patch 1, Task 9)
#[allow(dead_code)]
pub(crate) fn reachable_c(w: &World, cache: &Cache, slot: usize, diet: &Diet) -> Vec<(usize, f64)> {
    let strains = &w.reg.strains;
    let total: f64 = strains.iter().map(|s| s.pore_c.get(slot).copied().unwrap_or(0.0).max(0.0)).sum();
    let Some(&crowd_m3) = cache.vol.crowd_m3.get(slot) else { return Vec::new() };
    if total <= 0.0 {
        return Vec::new();
    }
    // the film keeps `graze_refuge` per m³ of its water out of reach, as for the grazer strains
    let open = (total - w.params.microbe.graze_refuge * crowd_m3).max(0.0) / total;
    strains
        .iter()
        .enumerate()
        .filter(|(_, s)| film_weight(diet, s) > 0.0)
        .filter_map(|(i, s)| {
            let bio = s.pore_c.get(slot).copied().unwrap_or(0.0).max(0.0);
            if bio <= 0.0 {
                return None;
            }
            let attach = cache.attach_slot.get(i).and_then(|v| v.get(slot)).copied().unwrap_or(f32::NAN);
            let attach = if attach.is_nan() { 1.0 } else { attach.clamp(0.0, 1.0) as f64 };
            Some((i, bio * (1.0 - attach) * open))
        })
        .collect()
}

/// Oxygen stress from 0 to 1: none at twice `o2_min` and above, full at `o2_min` and below.
pub fn o2_stress(def: &AnimalDef, o2: f64) -> f64 {
    let m = def.body.o2_min;
    if o2.is_nan() {
        return 1.0;
    }
    if m <= 0.0 {
        return if o2 <= 0.0 { 1.0 } else { 0.0 };
    }
    ((2.0 * m - o2) / m).clamp(0.0, 1.0)
}

/// Ammonia stress from 0 to 1: total ammonia over `tan_tol`.
pub fn tan_stress(def: &AnimalDef, tan: f64) -> f64 {
    if tan.is_nan() { 1.0 } else { (tan / def.body.tan_tol).clamp(0.0, 1.0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::species::built_in_animals;
    use crate::strain::Ability;

    /// A small world, its cache with every attach wish evaluated at `attach`, and a surface
    /// slot of the rock layer where a strain the copepod eats has grown to ten times the
    /// film's refuge (a new tank's films are all below it).
    fn film_world(attach: f32) -> (World, Box<Cache>, usize) {
        let mut w = crate::testutil::small_world(5);
        let mut cache = Box::new(w.build_cache());
        let diet = &built_in_animals()[0].diet;
        cache.attach_slot = vec![vec![attach; w.n_slots()]; w.reg.strains.len()];
        let slot = (0..w.grid.n_porous())
            .find(|&slot| w.reg.strains.iter().any(|s| s.pore_c[slot] > 1e-9 && film_weight(diet, s) > 0.0))
            .expect("some film the copepod eats");
        let i = w.reg.strains.iter().position(|s| s.pore_c[slot] > 1e-9 && film_weight(diet, s) > 0.0).unwrap();
        w.reg.strains[i].pore_c[slot] = 10.0 * w.params.microbe.graze_refuge * cache.vol.crowd_m3[slot];
        (w, cache, slot)
    }

    #[test]
    fn firm_films_are_spared() {
        let diet = built_in_animals()[0].diet.clone();
        let (w, cache, slot) = film_world(1.0);
        assert!(reachable_c(&w, &cache, slot, &diet).iter().all(|(_, c)| *c == 0.0));
        let (w, cache, slot) = film_world(0.0);
        let loose = reachable_c(&w, &cache, slot, &diet);
        assert!(loose.iter().any(|(_, c)| *c > 0.0));
        for (i, c) in &loose {
            assert!(*c <= w.reg.strains[*i].pore_c[slot] + 1e-18, "never more than is there");
            assert!(film_weight(&diet, &w.reg.strains[*i]) > 0.0, "only strains the diet eats");
        }
        let mut unevaluated = cache.clone();
        unevaluated.attach_slot.clear();
        assert!(reachable_c(&w, &unevaluated, slot, &diet).iter().all(|(_, c)| *c == 0.0));
    }

    #[test]
    fn the_diet_weighs_strains_by_ability() {
        let diet = Diet { foods: vec![(Food::Strains { ability: Ability::Photo }, 0.8), (Food::DriftingCells, 0.3)] };
        let w = crate::testutil::small_world(5);
        for s in &w.reg.strains {
            let want = if s.has(Ability::Photo) { 0.8 } else { 0.0 };
            assert_eq!(film_weight(&diet, s), want);
            assert_eq!(drift_weight(&diet, s), want.max(0.3));
        }
        assert_eq!(particle_weight(&diet), 0.0);
        assert_eq!(particle_weight(&built_in_animals()[0].diet), 0.5);
    }

    #[test]
    fn stresses_run_from_none_to_full() {
        let def = &built_in_animals()[0];
        let m = def.body.o2_min;
        assert_eq!(o2_stress(def, 3.0 * m), 0.0);
        assert_eq!(o2_stress(def, 0.5 * m), 1.0);
        assert!((o2_stress(def, 1.5 * m) - 0.5).abs() < 1e-12);
        assert_eq!(tan_stress(def, 0.0), 0.0);
        assert_eq!(tan_stress(def, 9.0 * def.body.tan_tol), 1.0);
        assert!(o2_stress(def, f64::NAN).is_finite() && tan_stress(def, -1.0) == 0.0);
    }
}
