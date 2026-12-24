//! Spawning (framework design, section 6; patch 2c): a forager is female or male, and a
//! spawning female's eggs and a male's sperm go into the open water.

use crate::animal::species::AnimalDef;
use crate::animal::{Cohort, Forager};
use crate::rng::Rng;

/// What a spawning forager gives the open water.
#[derive(Clone, Debug, PartialEq)]
pub enum Release {
    /// A female's eggs, as a new cohort.
    Eggs(Cohort),
    /// A male's sperm: `count` real sperm of carbon `c`, mol C.
    Sperm { species: u16, count: f64, c: f64 },
}

/// One body step's spawning of forager `f` of species `def` by its breeding output `breed`.
/// It spawns when `breed` is above 0.5, its stage breeds, it is not resting (`brood_s` is the
/// time left before it can spawn again, s), and its reserve is at least `brood_reserve` of its
/// structure. A female releases `represents × brood_size / female_share` eggs of
/// `c_egg / represents` each, a male the same carbon as sperm; either pays from its reserve, as
/// much as the reserve holds. Then it rests `brood_days`. The eggs' cohort carries its dials
/// mutated once by `sigma` and its signature (`scent_sigma` noise is each settler's own).
pub fn spawn(def: &AnimalDef, f: &mut Forager, breed: f32, rng: &mut Rng, sigma: f32, _scent_sigma: f32) -> Option<Release> {
    let sp = def.forager.as_ref()?.spawn.as_ref()?;
    let b = &def.body;
    let breeds = def.stages.get(f.a.stage as usize).is_some_and(|s| s.breeds);
    let mature_size = f.a.c >= 0.5 * b.c_adult;
    let ready = breeds && mature_size && f.a.brood_s <= 0.0 && f.a.reserve >= b.brood_reserve * f.a.c;
    if breed <= 0.5 || !ready {
        return None;
    }
    let represents = f64::from(def.represents);
    let c_each = b.c_egg / represents;
    let full = represents * b.brood_size / sp.female_share;
    let eggs = full.min((f.a.reserve / c_each).floor()).max(0.0);
    if eggs <= 0.0 {
        return None;
    }
    f.a.brood_s = b.brood_days * 86_400.0;
    if f.a.female {
        f.a.reserve = (f.a.reserve - eggs * c_each).max(0.0);
        Some(Release::Eggs(Cohort {
            species: f.a.species,
            mother: f.a.id,
            dials: f.a.dials.mutated(&def.dials, rng, sigma),
            signature: f.a.signature,
            eggs,
            larvae: 0.0,
            c_each,
            age_s: 0.0,
            settled: 0.0,
            parents: None,
        }))
    } else {
        let c = (full * c_each).min(f.a.reserve);
        f.a.reserve = (f.a.reserve - c).max(0.0);
        Some(Release::Sperm { species: f.a.species, count: c / sp.c_sperm, c })
    }
}

const SALT_SEX: u64 = 0xA42C_0001;

/// Whether the forager `id` of the tank of `seed` is female, with chance `female_share`. The
/// same tank and id always draw the same sex.
pub fn draw_female(seed: u64, id: u64, female_share: f64) -> bool {
    Rng::new(seed ^ SALT_SEX, 0, id).unit() < female_share
}

/// The sex of a new forager `id` of species `def` in the tank of `seed`: drawn by its species'
/// `female_share` (the crab's is its body's); female for a species that does not spawn.
pub fn female_of(def: &AnimalDef, seed: u64, id: u64) -> bool {
    if def.crab.is_some() {
        return draw_female(seed, id, def.body.female_share);
    }
    match def.forager.as_ref().and_then(|f| f.spawn.as_ref()) {
        Some(sp) => draw_female(seed, id, sp.female_share),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::species::built_in_animals;
    use crate::animal::{Forager, tests::forager};

    const DAY: f64 = 86_400.0;

    /// An adult trochus with a full reserve, ready to spawn, of the given sex.
    fn ready(female: bool) -> (AnimalDef, Forager) {
        let def = built_in_animals().remove(1);
        let mut f = forager(3, 4.0, 4.0);
        f.a.female = female;
        f.a.stage = (def.stages.len() - 1) as u8;
        f.a.reserve = def.body.reserve_max * f.a.c;
        (def, f)
    }

    fn eggs_full(def: &AnimalDef) -> f64 {
        let sp = def.forager.as_ref().unwrap().spawn.as_ref().unwrap();
        f64::from(def.represents) * def.body.brood_size / sp.female_share
    }

    #[test]
    fn a_ready_female_releases_her_eggs() {
        let (def, mut f) = ready(true);
        let before = f.a.reserve;
        let mut rng = Rng::new(1, 2, 3);
        let Some(Release::Eggs(c)) = spawn(&def, &mut f, 0.9, &mut rng, 0.05, 0.05) else { panic!("no eggs") };
        let c_each = def.body.c_egg / f64::from(def.represents);
        assert!((c.c_each - c_each).abs() <= 1e-15 * c_each);
        assert_eq!((c.eggs, c.larvae, c.settled, c.age_s, c.mother, c.species), (eggs_full(&def), 0.0, 0.0, 0.0, 3, 1));
        assert!((before - f.a.reserve - c.eggs * c.c_each).abs() <= 1e-12 * before);
        assert_eq!(f.a.brood_s, def.body.brood_days * DAY);
        // resting now: no second spawning
        assert!(spawn(&def, &mut f, 0.9, &mut rng, 0.05, 0.05).is_none());
    }

    #[test]
    fn a_male_releases_the_same_carbon_as_sperm() {
        let (def, mut f) = ready(false);
        let before = f.a.reserve;
        let sp = def.forager.as_ref().unwrap().spawn.clone().unwrap();
        let c_each = def.body.c_egg / f64::from(def.represents);
        let Some(Release::Sperm { species, count, c }) = spawn(&def, &mut f, 0.9, &mut Rng::new(1, 2, 3), 0.05, 0.05)
        else {
            panic!("no sperm")
        };
        assert_eq!(species, 1);
        assert!((c - eggs_full(&def) * c_each).abs() <= 1e-12 * c);
        assert!((count - c / sp.c_sperm).abs() <= 1e-9 * count);
        assert!((before - f.a.reserve - c).abs() <= 1e-12 * before);
    }

    #[test]
    fn no_spawn_while_resting_young_thin_or_unwilling() {
        let (def, f) = ready(true);
        let cases: [(&str, Box<dyn Fn(&mut Forager)>, f32); 4] = [
            ("resting", Box::new(|f: &mut Forager| f.a.brood_s = 5.0 * DAY), 0.9),
            ("young", Box::new(|f: &mut Forager| f.a.stage = 0), 0.9),
            ("thin", Box::new(|f: &mut Forager| f.a.reserve = 0.5 * 0.15 * f.a.c), 0.9),
            ("unwilling", Box::new(|_: &mut Forager| {}), 0.5),
        ];
        for (what, edit, out) in cases {
            let mut g = f.clone();
            edit(&mut g);
            let reserve = g.a.reserve;
            assert!(spawn(&def, &mut g, out, &mut Rng::new(1, 2, 3), 0.05, 0.05).is_none(), "{what}");
            assert_eq!(g.a.reserve, reserve, "{what}");
        }
    }

    #[test]
    fn a_thin_female_releases_what_her_reserve_pays() {
        let (mut def, mut f) = ready(true);
        def.body.brood_reserve = 0.0;
        let c_each = def.body.c_egg / f64::from(def.represents);
        f.a.reserve = 3.5 * c_each;
        let Some(Release::Eggs(c)) = spawn(&def, &mut f, 0.9, &mut Rng::new(1, 2, 3), 0.05, 0.05) else { panic!() };
        assert_eq!(c.eggs, 3.0);
        assert!(f.a.reserve >= 0.0 && (f.a.reserve - 0.5 * c_each).abs() < 1e-6 * c_each);
    }

    #[test]
    fn the_cohort_carries_her_dials_mutated() {
        let (def, f) = ready(true);
        let eggs = |seed: u64| {
            let mut g = f.clone();
            match spawn(&def, &mut g, 0.9, &mut Rng::new(seed, 2, 3), 0.05, 0.05) {
                Some(Release::Eggs(c)) => c,
                _ => panic!(),
            }
        };
        let (a, b) = (eggs(1), eggs(1));
        assert_ne!(a.dials, f.a.dials, "mutated");
        for (v, d) in a.dials.0.iter().zip(&def.dials) {
            assert!(v.is_finite() && *v >= d.min && *v <= d.max, "{} = {v}", d.name);
        }
        assert_eq!(a.dials, b.dials, "the same draws, the same dials");
        assert_ne!(eggs(2).dials, a.dials);
        assert_eq!(a.signature, f.a.signature);
    }

    #[test]
    fn crabs_are_of_both_sexes() {
        let defs = built_in_animals();
        let females = (0..200).filter(|&id| female_of(&defs[5], 7, id)).count();
        assert!((70..=130).contains(&females), "{females} of 200");
        let share = defs[1].forager.as_ref().unwrap().spawn.as_ref().unwrap().female_share;
        assert!((0..200).all(|id| female_of(&defs[1], 7, id) == draw_female(7, id, share)), "the trochus's as before");
    }

    #[test]
    fn sexes_are_drawn_evenly_and_repeatably() {
        let females = (0..2000).filter(|&id| draw_female(7, id, 0.5)).count();
        assert!((900..=1100).contains(&females), "{females} of 2000");
        assert!((0..50).all(|id| draw_female(7, id, 0.5) == draw_female(7, id, 0.5)));
        assert_ne!(
            (0..64).map(|id| draw_female(7, id, 0.5)).collect::<Vec<_>>(),
            (0..64).map(|id| draw_female(8, id, 0.5)).collect::<Vec<_>>(),
            "another tank, other sexes"
        );
    }

    #[test]
    fn spawning_female_trochus_does_not_starve_and_juvenile_cannot_spawn() {
        let (def, mut f) = ready(true);
        // At exactly brood_reserve * c_adult, spawning a full clutch leaves reserve > 0
        f.a.reserve = def.body.brood_reserve * f.a.c;
        let Some(Release::Eggs(_)) = spawn(&def, &mut f, 0.9, &mut Rng::new(1, 2, 3), 0.05, 0.05) else {
            panic!("mature female at brood_reserve should spawn")
        };
        assert!(f.a.reserve > 0.0, "spawning at brood_reserve should not drain reserve to 0: {}", f.a.reserve);
        // A 5mm juvenile (2% of adult mass) cannot spawn even if stage == 1
        let (_, mut juv) = ready(true);
        juv.a.c = 0.02 * def.body.c_adult;
        juv.a.reserve = def.body.reserve_max * juv.a.c;
        assert!(spawn(&def, &mut juv, 0.9, &mut Rng::new(1, 2, 3), 0.05, 0.05).is_none());
    }
}
