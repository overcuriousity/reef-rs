//! Spawning (framework design, section 6; patch 2c): a forager is female or male, and a
//! spawning female's eggs and a male's sperm go into the open water.

use crate::animal::species::AnimalDef;
use crate::rng::Rng;

const SALT_SEX: u64 = 0xA42C_0001;

/// Whether the forager `id` of the tank of `seed` is female, with chance `female_share`. The
/// same tank and id always draw the same sex.
pub fn draw_female(seed: u64, id: u64, female_share: f64) -> bool {
    Rng::new(seed ^ SALT_SEX, 0, id).unit() < female_share
}

/// The sex of a new forager `id` of species `def` in the tank of `seed`: drawn by its species'
/// `female_share`; female for a species that does not spawn.
pub fn female_of(def: &AnimalDef, seed: u64, id: u64) -> bool {
    match def.forager.as_ref().and_then(|f| f.spawn.as_ref()) {
        Some(sp) => draw_female(seed, id, sp.female_share),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
