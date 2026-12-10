//! Behaviour shared by rules: inherited dials and their bounded, deterministic mutation.

use serde::{Deserialize, Serialize};

use crate::rng::Rng;

/// How many dials a rule carries; a species whose rule has fewer leaves the rest at 0.
pub const N_DIALS: usize = 6;

/// A rule's dials: the numbers it runs on, inherited with mutation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dials(pub [f32; N_DIALS]);

/// One dial of a species: its name, the value a new tank's animals start with, and the range
/// mutation keeps it in (the species file, with sources).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DialDef {
    pub name: String,
    pub start: f32,
    pub min: f32,
    pub max: f32,
}

/// The dials a new tank's animals of a species start with.
pub fn starting_dials(defs: &[DialDef]) -> Dials {
    let mut d = [0.0; N_DIALS];
    for (v, def) in d.iter_mut().zip(defs) {
        *v = def.start;
    }
    Dials(d)
}

impl Dials {
    /// Whether every dial is a number.
    pub fn is_finite(&self) -> bool {
        self.0.iter().all(|v| v.is_finite())
    }

    /// A young animal's dials: each of the species' dials multiplied by `exp(sigma × gauss)`
    /// from `rng` and kept within its range (author's call, 2026-12-08). Dials the species does
    /// not have stay as they are.
    pub fn mutated(&self, defs: &[DialDef], rng: &mut Rng, sigma: f32) -> Dials {
        let mut d = *self;
        for (v, def) in d.0.iter_mut().zip(defs) {
            let moved = *v * (sigma * rng.gauss() as f32).exp();
            *v = if moved.is_finite() { moved.clamp(def.min, def.max) } else { def.start };
        }
        d
    }
}


#[cfg(test)]
mod tests {
    use crate::animal::rule::{DIAL_NIGHT_LIGHT, Rule};
    use crate::behaviour::{DialDef, Dials, starting_dials};
    use crate::rng::Rng;

    #[test]
    fn animal_and_shared_dials_are_the_same_type() {
        let shared: crate::behaviour::Dials = starting_dials(&[]);
        let animal: crate::animal::rule::Dials = shared;
        assert_eq!(animal, Dials([0.0; 6]));
    }

    #[test]
    fn mutated_dials_stay_in_range_over_many_broods() {
        let defs: Vec<DialDef> = Rule::Tisbe
            .dial_names()
            .iter()
            .zip([
                (0.5, 0.005, 0.5),
                (9.2e-3, 9.2e-4, 9.2e-2),
                (1.5, 0.2, 3.14),
                (0.3, 0.05, 1.0),
                (0.15, 0.05, 1.0),
                (0.35, 0.35, 0.6),
            ])
            .map(|(name, (start, min, max))| DialDef { name: name.to_string(), start, min, max })
            .collect();
        let start = starting_dials(&defs);
        assert_eq!(start.0[DIAL_NIGHT_LIGHT], 0.5, "a dial may start at its bound");
        let mut d = start;
        for k in 0..10_000u64 {
            d = d.mutated(&defs, &mut Rng::new(1, k, 0), 0.5);
            for (v, def) in d.0.iter().zip(&defs) {
                assert!(v.is_finite() && *v >= def.min && *v <= def.max, "{} = {v}", def.name);
            }
        }
        let again = |k| start.mutated(&defs, &mut Rng::new(1, k, 0), 0.5);
        assert_eq!(again(3), again(3), "the same draw, the same dials");
        assert_ne!(again(3), start);
        assert_eq!(start.mutated(&defs, &mut Rng::new(1, 3, 0), 0.0), start, "no spread, no change");
        assert!(start.is_finite());
    }
}
