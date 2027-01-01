//! What a hunter has learned of its prey: for each species that brought it less than the meal it saw, how much less, in
//! days of its upkeep. It learns from the difference between what it expected and what it got (Rescorla and Wagner), and
//! forgets over days. Of prey that never disappoints it there is nothing to remember. Pure functions: no `World`.

use serde::{Deserialize, Serialize};

/// The share of a surprise it learns from one try (assumption: animals learn to leave noxious food within one to a few
/// tries, *Pleurobranchaea* within about five, J. Exp. Biol. 216:3231).
const RATE: f32 = 0.5;
/// What it has learned halves in so long, s (assumption, as the slug's memory of stings).
const HALF_S: f64 = 3.0 * 86_400.0;
/// Less than this it does not remember, days of upkeep.
const LEAST: f32 = 1e-3;

/// By species, how much better (above 0) or worse its tries ended than a whole meal.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PreyMemory(Vec<(u16, f32)>);

impl PreyMemory {
    fn learned(&self, species: u16) -> f32 {
        self.0.iter().find(|(s, _)| *s == species).map_or(0.0, |(_, v)| *v)
    }

    /// What it expects of seizing one of `species` that would be a meal of `meal` days of upkeep.
    pub fn expects(&self, species: u16, meal: f32) -> f32 {
        meal + self.learned(species)
    }

    /// It seized one of `species` that looked like a meal of `meal`, and it was worth `worth`.
    pub fn met(&mut self, species: u16, meal: f32, worth: f32) {
        let now = self.learned(species);
        let next = now + RATE * (worth - (meal + now));
        self.0.retain(|(s, _)| *s != species);
        if next.is_finite() && next.abs() >= LEAST {
            self.0.push((species, next));
        }
    }

    /// `dt_s` go by.
    pub fn fade(&mut self, dt_s: f64) {
        if self.0.is_empty() {
            return;
        }
        let left = (-std::f64::consts::LN_2 * dt_s / HALF_S).exp() as f32;
        self.0.iter_mut().for_each(|(_, v)| *v *= left);
        self.0.retain(|(_, v)| v.abs() >= LEAST);
    }

    pub fn is_valid(&self, species: usize) -> bool {
        self.0.iter().all(|(s, v)| usize::from(*s) < species && v.is_finite())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_learns_to_leave_what_hurts_and_forgets() {
        let mut m = PreyMemory::default();
        m.met(1, 0.9, 0.9);
        assert_eq!(m, PreyMemory::default(), "a meal as expected teaches nothing");
        assert_eq!(m.expects(1, 0.9), 0.9);
        m.met(7, 0.9, -0.5);
        assert!((m.expects(7, 0.9) - 0.2).abs() < 1e-6, "one bad try of a good meal: once more");
        m.met(7, 0.9, -0.4);
        assert!(m.expects(7, 0.9) < 0.0 && m.expects(7, 2.0) > 0.0, "a larger one may still be worth it");
        assert_eq!(m.expects(1, 0.9), 0.9, "other prey is as before");
        m.fade(HALF_S);
        assert!(m.expects(7, 0.9) > 0.0);
        m.fade(20.0 * HALF_S);
        assert!(m == PreyMemory::default() && m.is_valid(0));
        m.met(7, 0.9, 0.0);
        assert!(m.is_valid(8) && !m.is_valid(7));
    }
}
