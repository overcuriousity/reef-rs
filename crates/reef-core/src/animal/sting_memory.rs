//! What a slug remembers of the anemones it ate at (design 2026-12-30-berghia-design.md, section
//! 3): for small, middle and large ones how much it was hurt and how much it got. Both fade over
//! days. Pure functions: no `World`.

use serde::{Deserialize, Serialize};

/// The tissue of an anemone from which it is a middle and a large one, mol C (author's calls: a
/// sixth and two thirds of a grown one).
pub const MIDDLE_C: f64 = 1.0e-4;
pub const LARGE_C: f64 = 4.0e-4;
/// What it remembers halves in so long, s (*Pleurobranchaea* still knew after one to three days,
/// J. Exp. Biol. 216:3231).
const HALF_S: f64 = 3.0 * 86_400.0;
/// Harm per day's upkeep eaten that is read as half (`hurt`; author's call), and upkeep, days, added to what it
/// got: what it takes an unknown anemone for, so that one sting at the first bites does not decide (author's call).
const HURT_HALF: f32 = 0.003;
const GOT_LEAST: f32 = 1.0;

/// The three sizes an anemone can have for it.
pub const SIZES: usize = 3;

/// Harm taken and food got, days of its upkeep, at small, middle and large anemones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StingMemory {
    pub harm: [f32; SIZES],
    pub got: [f32; SIZES],
}

/// Which of the sizes an anemone of `tissue_c` mol C has.
pub fn size_of(tissue_c: f64) -> usize {
    usize::from(tissue_c >= MIDDLE_C) + usize::from(tissue_c >= LARGE_C)
}

impl StingMemory {
    /// It got `got` days of upkeep at an anemone of `size` and was hurt by `harm`.
    pub fn met(&mut self, size: usize, harm: f32, got: f32) {
        self.harm[size] += harm;
        self.got[size] += got;
    }

    /// `dt_s` go by.
    pub fn fade(&mut self, dt_s: f64) {
        let left = (-std::f64::consts::LN_2 * dt_s / HALF_S).exp() as f32;
        self.harm.iter_mut().chain(&mut self.got).for_each(|v| *v *= left);
    }

    /// How much a meal at an anemone of `size` hurts for what it brings, 0 (no sting known) to 1.
    pub fn hurt(&self, size: usize) -> f32 {
        let r = self.harm[size] / (self.got[size] + GOT_LEAST);
        r / (r + HURT_HALF)
    }

    /// How well it knows an anemone of `size`, 0 (not at all) to 1.
    pub fn known(&self, size: usize) -> f32 {
        self.got[size] / (self.got[size] + 1.0)
    }

    pub fn is_valid(&self) -> bool {
        self.harm.iter().chain(&self.got).all(|v| v.is_finite() && *v >= 0.0)
    }
}

/// Whether what it expects of an anemone (`StingMemory::hurt`) is worth it for a slug of `hunger`, 0 to 1: a starved
/// one takes any (author's numbers; hungry slugs stand more stinging, SICB abstract 91-4).
pub fn worth(hurt: f32, hunger: f32) -> bool {
    hurt <= 0.3 + 0.7 * hunger
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_learns_within_a_meal_that_large_ones_hurt_more_and_forgets_over_days() {
        let mut m = StingMemory::default();
        assert_eq!((m.hurt(0), m.hurt(2), m.known(1)), (0.0, 0.0, 0.0));
        // two stings and an hour's food each, of the harm a 12 mm slug takes at each size
        for (size, harm) in [(0, 0.0015), (1, 0.0052), (2, 0.0132)] {
            m.met(size, harm, 2.0);
        }
        assert!(worth(m.hurt(0), 0.0) && !worth(m.hurt(2), 0.4), "{:?}", [m.hurt(0), m.hurt(1), m.hurt(2)]);
        assert!(m.hurt(0) < m.hurt(1) && m.hurt(1) < m.hurt(2));
        assert!(worth(m.hurt(2), 1.0) && worth(1.0, 1.0), "hunger overrides it");
        let before = m;
        m.fade(HALF_S);
        assert!((m.harm[2] / before.harm[2] - 0.5).abs() < 1e-6 && m.hurt(2) < before.hurt(2));
        for _ in 0..10 {
            m.fade(HALF_S);
        }
        assert!(m.hurt(2) < 0.1);
    }

    #[test]
    fn a_meal_without_stings_makes_up_for_one() {
        let mut m = StingMemory::default();
        m.met(1, 0.0026, 0.1);
        let bad = m.hurt(1);
        assert!(worth(bad, 0.5), "one sting at the first bites does not decide");
        m.met(1, 0.0, 3.0);
        assert!(m.hurt(1) < 0.6 * bad);
        assert_eq!([size_of(5e-6), size_of(1e-4), size_of(3.9e-4), size_of(6.3e-4)], [0, 1, 1, 2]);
    }
}
