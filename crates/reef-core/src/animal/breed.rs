//! Life stages and broods (design section 6): an adult that wants to breed and has the reserve
//! for it carries a brood, and after the brood's time releases its young as single animals at
//! its place, each with the parent's dials mutated once for the brood and a signature near
//! the parent's. Young become adults after their stage's time.

use std::collections::HashSet;

use crate::animal::Animal;
use crate::animal::brain::{S_OUT, SOUT_BREED};
use crate::animal::species::AnimalDef;
use crate::rng::Rng;

/// Number of broods one mating (spermatophore transfer) fertilizes for swarm females (Tisbe).
pub const SPERMATOPHORE_BROODS: u8 = 4;

/// Matches breeding adult males and unmated adult females sharing a 3x3 fine-cell neighborhood
/// of the same layer and species, granting each mated female her species' broods per mating
/// (`AnimalBody::broods_per_mating`).
pub fn mate_swarm(defs: &[AnimalDef], list: &mut [Animal]) {
    let mut males: HashSet<(u16, u8, i32, i32)> = HashSet::new();
    for a in list.iter() {
        let breeds = defs
            .get(a.species as usize)
            .and_then(|d| d.stages.get(a.stage as usize))
            .is_some_and(|s| s.breeds);
        if breeds && !a.female {
            males.insert((a.species, a.layer as u8, a.x as i32, a.y as i32));
        }
    }
    if males.is_empty() {
        return;
    }
    for a in list.iter_mut() {
        if !a.female || a.mated_broods > 0 {
            continue;
        }
        let breeds = defs
            .get(a.species as usize)
            .and_then(|d| d.stages.get(a.stage as usize))
            .is_some_and(|s| s.breeds);
        if !breeds {
            continue;
        }
        let (fx, fy) = (a.x as i32, a.y as i32);
        'search: for dy in -1..=1 {
            for dx in -1..=1 {
                if males.contains(&(a.species, a.layer as u8, fx + dx, fy + dy)) {
                    a.mated_broods = defs.get(usize::from(a.species)).map_or(SPERMATOPHORE_BROODS, |d| d.body.broods_per_mating);
                    break 'search;
                }
            }
        }
    }
}

/// Moves `a` to its next life stage once its age passes the days of its stages so far (scaled
/// by Q10 at `temp_c` relative to 25 °C); the last stage lasts until death.
pub fn advance_stage_at(def: &AnimalDef, a: &mut Animal, temp_c: f64) {
    const DAY_S: f64 = 86_400.0;
    let last = def.stages.len().saturating_sub(1);
    let temp = def.body.q10.powf((temp_c - 25.0) / 10.0).max(1e-6);
    let stage_end: f64 =
        def.stages.iter().take(a.stage as usize + 1).map(|s| s.days).sum::<f64>() * DAY_S / temp;
    if (a.stage as usize) < last && a.age_s >= stage_end {
        a.stage += 1;
    }
}

/// Moves `a` to its next life stage at 25 °C; the last stage lasts until death.
pub fn advance_stage(def: &AnimalDef, a: &mut Animal) {
    advance_stage_at(def, a, 25.0);
}

/// One coral step of `dt_s` of an animal's life stage and brood, by its outputs `out`. Returns
/// the young it released, in the order they are to stand after it in the list; their carbon is
/// taken from its reserve.
///
/// A stage ends when the animal's age passes the days of the stages so far. An adult of a
/// breeding stage whose output 5 is above 0.5 and whose reserve is at least `brood_reserve`
/// of its body starts a brood; after `brood_days` it releases `brood_size` young (the
/// fraction by chance), or as many eggs of `c_egg` as its reserve still pays for.
#[allow(clippy::too_many_arguments)]
pub fn breed(
    def: &AnimalDef,
    a: &mut Animal,
    out: &[f32; S_OUT],
    dt_s: f64,
    rng: &mut Rng,
    next_id: &mut u64,
    sigma: f32,
    scent_sigma: f32,
) -> Vec<Animal> {
    const DAY_S: f64 = 86_400.0;
    let b = &def.body;
    advance_stage(def, a);
    let breeds = def.stages.get(a.stage as usize).is_some_and(|s| s.breeds);
    if !breeds || !a.female {
        a.brood_s = 0.0;
        return Vec::new();
    }
    if a.brood_s <= 0.0 {
        let has_reserve = a.c > 0.0 && a.reserve >= b.brood_reserve * a.c;
        if out[SOUT_BREED] > 0.5 && has_reserve && a.mated_broods > 0 {
            a.brood_s = dt_s;
        }
        return Vec::new();
    }
    a.brood_s += dt_s;
    if a.brood_s < b.brood_days * DAY_S {
        return Vec::new();
    }
    a.brood_s = 0.0;
    a.mated_broods = a.mated_broods.saturating_sub(1);
    let whole = b.brood_size.floor();
    let wanted = whole as u64 + u64::from(rng.unit() < b.brood_size - whole);
    let paid = ((a.reserve / b.c_egg).floor().max(0.0) as u64).min(wanted);
    if paid == 0 {
        return Vec::new();
    }
    a.reserve = (a.reserve - paid as f64 * b.c_egg).max(0.0);
    let evolves = def.pool.as_ref().is_some_and(|p| p.first_spread > 0.0);
    let hiding = if evolves { a.hiding.mutated(rng, *next_id, sigma) } else { a.hiding };
    let dials = a.dials.mutated(&def.dials, rng, sigma);
    (0..paid)
        .map(|_| {
            let id = *next_id;
            *next_id += 1;
            let signature = std::array::from_fn(|k| a.signature[k] + scent_sigma * rng.gauss() as f32);
            let female = rng.unit() < b.female_share;
            Animal {
                id,
                species: a.species,
                stage: 0,
                layer: a.layer,
                x: a.x,
                y: a.y,
                heading: a.heading,
                c: b.c_egg,
                reserve: 0.0,
                age_s: 0.0,
                since_meal_s: 0.0,
                brood_s: 0.0,
                harm: 0.0,
                signature,
                dials,
                hiding,
                on_surface: a.on_surface,
                on_face: a.on_face,
                female,
                mated_broods: 0,
                on_glass: a.on_glass,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::Stage;
    use crate::animal::species::built_in_animals;
    use crate::animal::tests::animal;

    const COR_S: f64 = 60.0;
    const DAY: f64 = 86_400.0;

    fn wants(breed: f32) -> [f32; S_OUT] {
        let mut o = [0.5; S_OUT];
        o[SOUT_BREED] = breed;
        o
    }

    fn well_fed(def: &AnimalDef) -> Animal {
        Animal { reserve: 0.6 * def.body.c_adult, age_s: 10.0 * DAY, ..animal(0, 4.0, 5.0) }
    }

    /// Steps `a` until it releases young or `days` pass: (steps taken, young).
    fn until_young(
        def: &AnimalDef,
        a: &mut Animal,
        out: &[f32; S_OUT],
        days: f64,
        next_id: &mut u64,
    ) -> (usize, Vec<Animal>) {
        let mut rng = Rng::new(1, 2, 3);
        for step in 0..(days * DAY / COR_S) as usize {
            a.age_s += COR_S;
            let young = breed(def, a, out, COR_S, &mut rng, next_id, 0.05, 0.05);
            if !young.is_empty() {
                return (step, young);
            }
        }
        (usize::MAX, Vec::new())
    }

    #[test]
    fn a_well_fed_adult_that_wants_to_breed_releases_young_after_its_brood_time() {
        let def = &built_in_animals()[0];
        let mut a = well_fed(def);
        let mut next_id = 10;
        let (step, young) = until_young(def, &mut a, &wants(1.0), 5.0, &mut next_id);
        let brood_steps = (def.body.brood_days * DAY / COR_S) as usize;
        assert!(step + 1 >= brood_steps && step <= brood_steps + 1, "released at step {step}, brood {brood_steps}");
        assert_eq!(young.len(), def.body.brood_size.floor() as usize);
        let ids: Vec<u64> = young.iter().map(|y| y.id).collect();
        assert_eq!(ids, (10..10 + young.len() as u64).collect::<Vec<_>>());
        assert_eq!(next_id, 10 + young.len() as u64);
        for y in &young {
            assert_eq!((y.stage, y.layer, y.x, y.y, y.species), (Stage::Young as u8, a.layer, a.x, a.y, a.species));
            assert_eq!((y.c, y.reserve, y.age_s, y.brood_s, y.harm), (def.body.c_egg, 0.0, 0.0, 0.0, 0.0));
        }
        assert_eq!(a.brood_s, 0.0, "the brood is over");
        // one that does not want to, or has not the reserve, carries none
        let mut idle = well_fed(def);
        assert!(until_young(def, &mut idle, &wants(0.4), 5.0, &mut next_id).1.is_empty());
        assert_eq!(idle.brood_s, 0.0);
        let mut thin = Animal { reserve: 0.5 * def.body.brood_reserve * def.body.c_adult, ..well_fed(def) };
        assert!(until_young(def, &mut thin, &wants(1.0), 5.0, &mut next_id).1.is_empty());
    }

    #[test]
    fn breeding_conserves_matter() {
        let def = &built_in_animals()[0];
        let mut a = well_fed(def);
        let before = a.carbon();
        let (_, young) = until_young(def, &mut a, &wants(1.0), 5.0, &mut 1);
        let after = a.carbon() + young.iter().map(Animal::carbon).sum::<f64>();
        assert!(!young.is_empty());
        assert!((after - before).abs() < 1e-12 * before);
        assert!(a.reserve >= 0.0);
        // a parent whose reserve fell while it carried the brood releases only what it can pay
        let mut b = well_fed(def);
        let mut rng = Rng::new(9, 9, 9);
        breed(def, &mut b, &wants(1.0), COR_S, &mut rng, &mut 1, 0.05, 0.05);
        assert!(b.brood_s > 0.0, "the brood started");
        b.reserve = 3.5 * def.body.c_egg;
        b.brood_s = def.body.brood_days * DAY;
        let before = b.carbon();
        let young = breed(def, &mut b, &wants(1.0), COR_S, &mut rng, &mut 1, 0.05, 0.05);
        assert_eq!(young.len(), 3);
        assert!((b.carbon() + young.iter().map(Animal::carbon).sum::<f64>() - before).abs() < 1e-12 * before);
    }

    #[test]
    fn young_do_not_breed() {
        let def = &built_in_animals()[0];
        let mut y =
            Animal { stage: Stage::Young as u8, age_s: 0.0, reserve: 0.5 * def.body.c_adult, ..animal(0, 1.0, 1.0) };
        let (_, young) = until_young(def, &mut y, &wants(1.0), 2.0, &mut 1);
        assert!(young.is_empty());
        assert_eq!(y.brood_s, 0.0);
    }

    #[test]
    fn the_young_carry_mutated_dials_and_a_kin_signature() {
        let def = &built_in_animals()[0];
        let mut a = well_fed(def);
        a.signature = [0.1, -0.2, 0.3, 0.0];
        let stranger = [0.9, 0.7, -0.8, 0.6];
        let (_, young) = until_young(def, &mut a, &wants(1.0), 5.0, &mut 1);
        let dist = |p: [f32; 4], q: [f32; 4]| p.iter().zip(q).map(|(x, y)| (x - y).powi(2)).sum::<f32>().sqrt();
        assert!(!young.is_empty());
        for y in &young {
            assert_ne!(y.dials, a.dials, "mutated");
            assert_eq!(y.dials, young[0].dials, "once for the brood: siblings share them");
            for (v, d) in y.dials.0.iter().zip(&def.dials) {
                assert!(*v >= d.min && *v <= d.max, "{} = {v}", d.name);
            }
            assert!(dist(y.signature, a.signature) < dist(y.signature, stranger));
            assert_ne!(y.signature, a.signature);
        }
    }

    #[test]
    fn young_grow_up() {
        let def = &built_in_animals()[0];
        let days = def.stages[0].days;
        let mut y = Animal { stage: Stage::Young as u8, age_s: days * DAY - 2.5 * COR_S, ..animal(0, 1.0, 1.0) };
        let mut rng = Rng::new(1, 1, 1);
        breed(def, &mut y, &wants(0.0), COR_S, &mut rng, &mut 1, 0.05, 0.05);
        assert_eq!(y.stage, Stage::Young as u8);
        y.age_s = days * DAY;
        breed(def, &mut y, &wants(0.0), COR_S, &mut rng, &mut 1, 0.05, 0.05);
        assert_eq!(y.stage, Stage::Adult as u8);
        y.age_s = 1e9;
        breed(def, &mut y, &wants(0.0), COR_S, &mut rng, &mut 1, 0.05, 0.05);
        assert_eq!(y.stage, Stage::Adult as u8, "the last stage lasts until death");
    }

    #[test]
    fn a_thin_representative_pays_only_the_eggs_it_can() {
        let def = &crate::animal::species::tisbe_of(10);
        let head = crate::animal::species::tisbe_of(1);
        let mut b = well_fed(def);
        let mut rng = Rng::new(4, 4, 4);
        breed(def, &mut b, &wants(1.0), COR_S, &mut rng, &mut 1, 0.05, 0.05);
        b.reserve = 3.5 * def.body.c_egg;
        b.brood_s = def.body.brood_days * DAY;
        let young = breed(def, &mut b, &wants(1.0), COR_S, &mut rng, &mut 1, 0.05, 0.05);
        assert_eq!(young.len(), 3);
        for y in &young {
            assert!((y.c - 10.0 * head.body.c_egg).abs() <= 1e-12 * y.c, "ten eggs in each young");
        }
        assert!(b.reserve >= 0.0);
    }

    #[test]
    fn a_mating_gives_the_species_broods() {
        let defs = built_in_animals();
        for (name, broods) in [("elasmopus", 1), ("tisbe", SPERMATOPHORE_BROODS)] {
            let sp = defs.iter().position(|d| d.name == name).unwrap();
            let def = &defs[sp];
            let adult = (def.stages.len() - 1) as u8;
            let at = |female| Animal {
                species: sp as u16,
                stage: adult,
                female,
                mated_broods: 0,
                ..well_fed(def)
            };
            let mut list = vec![at(false), at(true)];
            mate_swarm(&defs, &mut list);
            assert_eq!(list[1].mated_broods, broods, "{name}");
        }
    }

    #[test]
    fn unmated_or_male_tisbe_cannot_brood_while_mated_female_broods_four_times() {
        let defs = built_in_animals();
        let def = &defs[0];
        let mut male = Animal { female: false, mated_broods: 4, reserve: 0.6 * def.body.c_adult, ..well_fed(def) };
        let mut unmated = Animal { female: true, mated_broods: 0, reserve: 0.6 * def.body.c_adult, ..well_fed(def) };
        let mut rng = Rng::new(7, 7, 7);
        let mut next_id = 10;
        assert!(breed(def, &mut male, &wants(1.0), COR_S, &mut rng, &mut next_id, 0.05, 0.05).is_empty());
        assert_eq!(male.brood_s, 0.0, "males never brood");
        assert!(breed(def, &mut unmated, &wants(1.0), COR_S, &mut rng, &mut next_id, 0.05, 0.05).is_empty());
        assert_eq!(unmated.brood_s, 0.0, "unmated females cannot brood");

        // Mating in same neighborhood grants 4 spermatophore broods
        let mut list = vec![male, unmated];
        mate_swarm(&defs, &mut list);
        assert_eq!(list[1].mated_broods, SPERMATOPHORE_BROODS);
        let mut f = list.remove(1);
        for k in 0..4 {
            f.reserve = 0.6 * def.body.c_adult;
            let (_, young) = until_young(def, &mut f, &wants(1.0), 5.0, &mut next_id);
            assert!(young.len() >= 40, "brood {k} should produce ~45 young, got {}", young.len());
        }
        assert_eq!(f.mated_broods, 0);
        f.reserve = 0.6 * def.body.c_adult;
        assert!(breed(def, &mut f, &wants(1.0), COR_S, &mut rng, &mut next_id, 0.05, 0.05).is_empty());
        assert_eq!(f.brood_s, 0.0, "must re-mate after 4 broods");
    }
}
