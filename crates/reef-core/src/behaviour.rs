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

/// How readily an animal hides (stage 4 design, section 5), as multiples of its species' rates: how readily a
/// hidden one comes out (`HIDING_OUT`, of `emerge_per_day`) and how quickly one outside goes in by day
/// (`HIDING_IN`, of `hide_per_day`). Every line starts at 1, today's rates.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hiding(pub [f32; 2]);

pub const HIDING_OUT: usize = 0;
pub const HIDING_IN: usize = 1;
/// The range mutation keeps the multiples in (author's call: a tenth to ten times the start, as other dials).
pub const HIDING_RANGE: (f32, f32) = (0.1, 10.0);

impl Default for Hiding {
    fn default() -> Hiding {
        Hiding([1.0; 2])
    }
}

impl Hiding {
    /// A new single animal's: each multiplied by `exp(sigma x gauss)` within `HIDING_RANGE`. The draws come from
    /// a stream of their own beside `rng`, for `id`, so that nothing else drawn from `rng` changes.
    pub fn mutated(&self, rng: &Rng, id: u64, sigma: f32) -> Hiding {
        let mut own = own_stream(rng, id);
        Hiding(self.0.map(|v| (v * (sigma * own.gauss() as f32).exp()).clamp(HIDING_RANGE.0, HIDING_RANGE.1)))
    }
}

fn own_stream(rng: &Rng, id: u64) -> Rng {
    const SALT_HIDING: u64 = 0xF154_0010;
    Rng::new(rng.clone().next_u64() ^ SALT_HIDING, id, 0)
}

/// How readily the animals of one hiding place hide: the mean and the variance of the logarithm of each multiple
/// of `Hiding`, by carbon. Animals are only counted there, but their differences stay, so that the bolder can
/// come out, and be caught, more often than the shyer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HidingSpread {
    pub mean: [f64; 2],
    pub var: [f64; 2],
}

impl HidingSpread {
    /// Those of `self` that weigh `c` together with those of `b` that weigh `cb`.
    pub fn mixed(&self, c: f64, b: &HidingSpread, cb: f64) -> HidingSpread {
        if c + cb <= 0.0 {
            return *self;
        }
        let q = cb / (c + cb);
        let mean = std::array::from_fn(|k| self.mean[k] + q * (b.mean[k] - self.mean[k]));
        let var = std::array::from_fn(|k| {
            (1.0 - q) * self.var[k] + q * b.var[k] + q * (1.0 - q) * (b.mean[k] - self.mean[k]).powi(2)
        });
        HidingSpread { mean, var }
    }

    /// One animal's, without a spread.
    pub fn of(h: &Hiding) -> HidingSpread {
        HidingSpread { mean: h.0.map(|v| f64::from(v.max(HIDING_RANGE.0)).ln()), var: [0.0; 2] }
    }

    /// How much more, or less, comes out than of animals all at the start: the mean multiple.
    pub fn comes_out(&self) -> f64 {
        (self.mean[HIDING_OUT] + 0.5 * self.var[HIDING_OUT]).exp()
    }

    /// How those of these hide that come out: the larger its multiple the likelier an animal is among them. Those
    /// left behind are the shyer for it (`left_behind`).
    pub fn bolder(&self) -> HidingSpread {
        let mut out = *self;
        out.mean[HIDING_OUT] += self.var[HIDING_OUT];
        out
    }

    /// Lowers how readily these come out by `excess`: what those that came out took with them above the mean, times
    /// their carbon, over the carbon of all left. The mean of all animals is kept. They also differ less, by the
    /// share `less`: without it coming out and going in again would by itself make the differences grow for ever.
    pub fn left_behind(&mut self, excess: f64, less: f64) {
        self.mean[HIDING_OUT] -= excess;
        self.var[HIDING_OUT] *= 1.0 - less.clamp(0.0, 1.0);
    }

    /// The share `q` of the animals was just born, with mutations of `sigma`.
    pub fn births(&mut self, q: f64, sigma: f64) {
        self.var = self.var.map(|v| v + q * sigma * sigma);
    }

    /// One animal of these. Its draws come from a stream of their own, as `Hiding::mutated`.
    pub fn one(&self, rng: &Rng, id: u64) -> Hiding {
        let mut own = own_stream(rng, id);
        Hiding(std::array::from_fn(|k| {
            let ln = self.mean[k] + self.var[k].max(0.0).sqrt() * own.gauss();
            (ln.exp() as f32).clamp(HIDING_RANGE.0, HIDING_RANGE.1)
        }))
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
    fn how_readily_it_hides_mutates_beside_the_other_draws() {
        use crate::behaviour::{HIDING_RANGE, Hiding};
        let rng = Rng::new(1, 2, 3);
        let start = Hiding::default();
        let a = start.mutated(&rng, 7, 0.05);
        assert!(a != start && a == start.mutated(&rng, 7, 0.05) && a != start.mutated(&rng, 8, 0.05));
        assert_eq!(rng.clone().next_u64(), Rng::new(1, 2, 3).next_u64(), "nothing is drawn from it");
        assert_eq!(start.mutated(&rng, 7, 0.0), start);
        let far = (0..5000).fold(start, |h, k| h.mutated(&rng, k, 0.5));
        assert!(far.0.iter().all(|v| (HIDING_RANGE.0..=HIDING_RANGE.1).contains(v)));
        let mean = (0..4000).map(|k| f64::from(start.mutated(&rng, k, 0.05).0[0]).ln()).sum::<f64>() / 4000.0;
        assert!(mean.abs() < 0.003, "neither way is favoured: {mean}");
    }

    #[test]
    fn a_hiding_place_keeps_the_differences_and_lets_the_bolder_out() {
        use crate::behaviour::{HIDING_IN, HIDING_OUT, Hiding, HidingSpread};
        let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-12, "{a} {b}");
        // two kinds in equal parts: the mean between them, and their distance as a spread
        let (shy, bold) = (HidingSpread::of(&Hiding([0.5, 1.0])), HidingSpread::of(&Hiding([2.0, 1.0])));
        let mut both = shy.mixed(3.0, &bold, 3.0);
        close(both.mean[HIDING_OUT], 0.0);
        close(both.var[HIDING_OUT], 2f64.ln().powi(2));
        assert_eq!((both.mean[HIDING_IN], both.var[HIDING_IN]), (0.0, 0.0));
        // those that come out are bolder, by what the spread says; without differences they are as the others
        let out = both.bolder();
        close(out.mean[HIDING_OUT], both.var[HIDING_OUT]);
        assert_eq!(shy.bolder(), shy);
        // a tenth of nine tenths came out: the rest is shyer, and all together as before
        both.left_behind(0.1 * out.mean[HIDING_OUT] / 0.9, 0.0);
        close(0.1 * out.mean[HIDING_OUT] + 0.9 * both.mean[HIDING_OUT], 0.0);
        // half newborn, with mutations
        let mut h = HidingSpread::default();
        h.births(0.5, 0.2);
        close(h.var[HIDING_IN], 0.02);
        // those drawn from it are spread as it is
        let rng = Rng::new(1, 2, 3);
        let of = HidingSpread { mean: [-0.3; 2], var: [0.09; 2] };
        let n = 4000;
        let all = (0..n).fold(HidingSpread::default(), |s, k| s.mixed(k as f64, &HidingSpread::of(&of.one(&rng, k)), 1.0));
        assert!((all.mean[0] + 0.3).abs() < 0.02 && (all.var[0] - 0.09).abs() < 0.01, "{all:?}");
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
