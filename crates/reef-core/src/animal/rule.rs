//! How a swarm animal behaves (design `2026-12-08-stage3-swarm-rules-design.md`, section 2): its
//! species' known behaviour written as a rule of what it senses, whose few numbers, the dials,
//! every animal inherits from its parent with mutation, so selection in the tank acts on them.

use serde::{Deserialize, Serialize};

use crate::animal::brain::*;
use crate::animal::species::AnimalBody;
use crate::rng::Rng;

/// How many dials an animal carries; a species whose rule has fewer leaves the rest at 0.
pub const N_DIALS: usize = 5;
/// Tisbe's dials, in the order of `Dials`.
pub const DIAL_NIGHT_LIGHT: usize = 0;
pub const DIAL_TASTE_STEP: usize = 1;
pub const DIAL_FOLLOW_GAIN: usize = 2;
pub const DIAL_RISE_SPEED: usize = 3;
pub const DIAL_BREED_RESERVE: usize = 4;

/// An animal's dials: the numbers its species' rule runs on, inherited with mutation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dials(pub [f32; N_DIALS]);

/// One dial of a species: its name, the value a new tank's animals start with, and the range
/// mutation keeps it in (the species file, with sources).
#[derive(Clone, Debug, PartialEq)]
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

/// The rule a swarm species behaves by, named in its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Rule {
    Tisbe,
}

impl Rule {
    /// The names of the rule's dials, in the order of `Dials`; the species file lists them so.
    pub fn dial_names(self) -> &'static [&'static str] {
        match self {
            Rule::Tisbe => &["night_light", "taste_step", "follow_gain", "rise_speed", "breed_reserve"],
        }
    }

    /// The animal's outputs (as `move_animal`, `intake` and `breed` read them, each from 0 to 1,
    /// a direction's 0.5 being none) from what it senses, its dials and its species' body.
    pub fn decide(self, x: &[f32; S_IN], d: &Dials, body: &AnimalBody) -> [f32; S_OUT] {
        match self {
            Rule::Tisbe => tisbe(x, d, body),
        }
    }
}

/// Tisbe's behaviour as a rule of what it senses:
/// - By day it holds surfaces and grazes their films (Bergmans 1981, J. Mar. Biol. Ass. U.K.
///   61:691, read 2026-12-07: Tisbe feeds on the bacteria and algae of surface films), crawling
///   toward where the taste of food is stronger by more than `taste_step`, at `follow_gain`
///   times the gradient's steepness (author's call).
/// - By day in open water it swims down to settle again (author's call: harpacticoids are
///   bottom-living, Bergmans 1981).
/// - Below `night_light` it lets go of the surface and swims up into the water at `rise_speed`,
///   where it eats what drifts (demersal zooplankton leave the reef's surfaces at night:
///   Alldredge & King 1977, Mar. Biol. 41:317; cited from memory, not checked).
/// - It lets go and swims up away from a coral it touches, at full speed (author's call: the
///   polyps catch it; Hoogenboom et al. 2015, J. Exp. Biol. 218:3866, read 2026-12-06).
/// - It breeds when its reserve reaches `breed_reserve` of its structural carbon (the body
///   checks the rest).
/// - It stays in its layer.
fn tisbe(x: &[f32; S_IN], d: &Dials, body: &AnimalBody) -> [f32; S_OUT] {
    let d = &d.0;
    let mut o = [0.5f32; S_OUT];
    o[SOUT_EAT] = 1.0;
    o[SOUT_CROSS] = 0.5;
    // the share arrives rounded to f32: a reserve within 1e-4 of the body below the dial counts,
    // so that a full reserve breeds at the top of the dial's range
    o[SOUT_BREED] = if x[SIN_RESERVE] * body.reserve_max as f32 >= d[DIAL_BREED_RESERVE] - 1.0e-4 { 1.0 } else { 0.0 };
    let touched = x[SIN_TOUCH_CORAL] > 0.5;
    if touched || x[SIN_LIGHT] < d[DIAL_NIGHT_LIGHT] {
        // up into the water, holding nothing
        o[SOUT_HOLD] = 0.0;
        o[SOUT_DIR_X] = 0.5;
        o[SOUT_DIR_Y] = 0.0;
        o[SOUT_SPEED] = if touched { 1.0 } else { d[DIAL_RISE_SPEED] };
        return o;
    }
    o[SOUT_HOLD] = 1.0;
    if x[SIN_TOUCH_SOLID] <= 0.5 {
        // down to a surface
        o[SOUT_DIR_X] = 0.5;
        o[SOUT_DIR_Y] = 1.0;
        o[SOUT_SPEED] = 1.0;
        return o;
    }
    // up the taste of food, on the surface
    let gx = x[SIN_TASTE_RIGHT] - x[SIN_TASTE_LEFT];
    let gy = x[SIN_TASTE_DOWN] - x[SIN_TASTE_UP];
    let len = (gx * gx + gy * gy).sqrt();
    if len > d[DIAL_TASTE_STEP] {
        o[SOUT_DIR_X] = 0.5 + 0.5 * gx / len;
        o[SOUT_DIR_Y] = 0.5 + 0.5 * gy / len;
        o[SOUT_SPEED] = (d[DIAL_FOLLOW_GAIN] * len).clamp(0.2, 1.0);
    } else {
        o[SOUT_SPEED] = 0.0;
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::species::built_in_animals;

    const START: Dials = Dials([0.05, 0.01, 10.0, 0.3, 0.35]);

    fn body() -> crate::animal::species::AnimalBody {
        let mut b = built_in_animals()[0].body.clone();
        b.reserve_max = 0.6;
        b
    }

    /// A copepod's senses by day on a surface with no taste of food around it.
    fn day_on_surface() -> [f32; S_IN] {
        let mut x = [0.0f32; S_IN];
        x[SIN_ONE] = 1.0;
        x[SIN_LIGHT] = 1.0;
        x[SIN_TOUCH_SOLID] = 1.0;
        x[SIN_RESERVE] = 0.2;
        x
    }

    fn decide(x: &[f32; S_IN], d: &Dials) -> [f32; S_OUT] {
        Rule::Tisbe.decide(x, d, &body())
    }

    #[test]
    fn tisbe_at_its_starting_dials_moves_as_the_old_rule() {
        // night: up into the water, holding nothing
        let mut night = day_on_surface();
        night[SIN_LIGHT] = 0.0;
        let o = decide(&night, &START);
        assert_eq!((o[SOUT_HOLD], o[SOUT_DIR_Y], o[SOUT_SPEED], o[SOUT_EAT]), (0.0, 0.0, 0.3, 1.0));
        // a touched coral: away at full speed
        let mut coral = day_on_surface();
        coral[SIN_TOUCH_CORAL] = 1.0;
        let o = decide(&coral, &START);
        assert_eq!((o[SOUT_HOLD], o[SOUT_DIR_Y], o[SOUT_SPEED]), (0.0, 0.0, 1.0));
        // off a surface by day: down to settle
        let mut adrift = day_on_surface();
        adrift[SIN_TOUCH_SOLID] = 0.0;
        let o = decide(&adrift, &START);
        assert_eq!((o[SOUT_HOLD], o[SOUT_DIR_Y], o[SOUT_SPEED]), (1.0, 1.0, 1.0));
        // a gradient of 0.05 to the right: that way at 10 x 0.05
        let mut right = day_on_surface();
        right[SIN_TASTE_RIGHT] = 0.05;
        let o = decide(&right, &START);
        assert_eq!((o[SOUT_DIR_X], o[SOUT_DIR_Y], o[SOUT_HOLD], o[SOUT_EAT]), (1.0, 0.5, 1.0, 1.0));
        assert!((o[SOUT_SPEED] - 0.5).abs() < 1e-6, "{}", o[SOUT_SPEED]);
        // no taste of food anywhere: it stays
        let o = decide(&day_on_surface(), &START);
        assert_eq!((o[SOUT_SPEED], o[SOUT_EAT], o[SOUT_CROSS]), (0.0, 1.0, 0.5));
    }

    #[test]
    fn each_dial_moves_its_behaviour() {
        let with = |k: usize, v: f32| {
            let mut d = START;
            d.0[k] = v;
            d
        };
        let mut dim = day_on_surface();
        dim[SIN_LIGHT] = 0.1;
        assert_eq!(decide(&dim, &START)[SOUT_HOLD], 1.0, "0.1 is day at the start");
        assert_eq!(decide(&dim, &with(DIAL_NIGHT_LIGHT, 0.2))[SOUT_HOLD], 0.0, "and night below 0.2");
        let mut right = day_on_surface();
        right[SIN_TASTE_RIGHT] = 0.05;
        assert_eq!(decide(&right, &with(DIAL_TASTE_STEP, 0.1))[SOUT_SPEED], 0.0, "too small a difference");
        assert!((decide(&right, &with(DIAL_FOLLOW_GAIN, 4.0))[SOUT_SPEED] - 0.2).abs() < 1e-6);
        let mut night = day_on_surface();
        night[SIN_LIGHT] = 0.0;
        assert_eq!(decide(&night, &with(DIAL_RISE_SPEED, 0.8))[SOUT_SPEED], 0.8);
    }

    #[test]
    fn breeding_follows_the_reserve_on_the_body_scale() {
        // reserve_max 0.6: a reserve share of 0.58 is 0.348 of the body, 0.59 is 0.354
        let mut x = day_on_surface();
        x[SIN_RESERVE] = 0.58;
        assert_eq!(decide(&x, &START)[SOUT_BREED], 0.0);
        x[SIN_RESERVE] = 0.59;
        assert_eq!(decide(&x, &START)[SOUT_BREED], 1.0);
        // at the top of its range a full reserve still breeds, whatever the rounding of the share
        let mut top = START;
        top.0[DIAL_BREED_RESERVE] = 0.6;
        let room = 0.6f64 * 2.0e-6;
        x[SIN_RESERVE] = ((0.6f64 * 2.0e-6) / room) as f32 - f32::EPSILON;
        assert_eq!(decide(&x, &top)[SOUT_BREED], 1.0, "a full reserve breeds at the top of the range");
    }

    #[test]
    fn mutated_dials_stay_in_range_over_many_broods() {
        let defs: Vec<DialDef> = Rule::Tisbe
            .dial_names()
            .iter()
            .zip([(0.5, 0.005, 0.5), (0.01, 0.001, 0.1), (10.0, 1.0, 100.0), (0.3, 0.05, 1.0), (0.35, 0.35, 0.6)])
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
    }
}
