//! The animal half of an anemone's polyp (design `2026-12-13-stage3-patch4-aiptasia-design.md`,
//! section 1): its place on the rock, its stage, its age, its dials and its rule's state. It
//! holds no matter: its tissue, symbionts and reserve are a colony of its species' `tissue`
//! (`BodyPlan::Anemone`, `coral::anemone`), which the corals' own code runs, so nothing is
//! booked twice. The two halves find each other by the colony's id (`Polyp::colony`,
//! `World::polyp_of_colony`); `World::check_shape` checks that they do.

use serde::{Deserialize, Serialize};

use crate::animal::rule::{AIP_EXT_DARK, AIP_EXT_LIT, AIP_TOUCH_EXT};
use crate::behaviour::Dials;
use crate::config::Layer;
use crate::coral::Colony;
use crate::coral::brain::{COUT_ATTACK, COUT_EXPEL, COUT_EXTEND, COUT_FEED, COUT_MUCUS, log_scaled};
use crate::coral::species::Body;
use crate::net::N_OUT;

/// The stage of a polyp: a piece torn from a foot, without tentacles.
pub const STAGE_PIECE: u8 = 0;
/// A young polyp, with tentacles.
pub const STAGE_YOUNG: u8 = 1;
/// An adult polyp.
pub const STAGE_ADULT: u8 = 2;

/// The outputs of a closed polyp, which a new colony starts with until its polyp's rule first
/// decides: nothing extended, fed, stung, given off or expelled (`coral::brain::COUT_*`).
pub const CLOSED: [f32; N_OUT] = [0.0; N_OUT];

/// What a polyp's rule keeps from step to step; not inherited.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PolypState {
    /// The outputs its rule wrote last, the same that its colony's `CoralBehaviour::Polyp`
    /// holds.
    pub out: [f32; N_OUT],
    /// The direction of the current creep, radians (as `Stalk::angle`: 0 up, positive to the
    /// right).
    pub creep_dir: f32,
    /// Fine cells of the current creep still to go (0: not creeping).
    pub creep_left: f32,
    /// Time since it was last touched, s.
    pub since_touch_s: f64,
}

impl Default for PolypState {
    fn default() -> PolypState {
        PolypState { out: CLOSED, creep_dir: 0.0, creep_left: 0.0, since_touch_s: 0.0 }
    }
}

impl PolypState {
    /// Whether every number is finite and every output in 0 to 1.
    pub fn is_valid(&self) -> bool {
        self.out.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v))
            && self.creep_dir.is_finite()
            && self.creep_left.is_finite()
            && self.creep_left >= 0.0
            && self.since_touch_s.is_finite()
            && self.since_touch_s >= 0.0
    }
}

/// One polyp: the animal half. `species` indexes `Animals::defs` (a species of plan `Polyp`);
/// `colony` is the id of its tissue, a colony in `Corals::colonies` or, while `adrift`, a piece
/// in `Corals::adrift`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Polyp {
    pub id: u64,
    pub species: u16,
    pub colony: u32,
    pub layer: Layer,
    /// The fine cell its foot stands on: its colony's first cell.
    pub foot: (u16, u16),
    /// The rock's outward normal at the foot, radians (0 up, positive to the right): the way
    /// its column stands out (`coral::anemone::body_cells`).
    pub normal: f32,
    /// `STAGE_PIECE`, `STAGE_YOUNG` or `STAGE_ADULT`.
    pub stage: u8,
    pub age_s: f64,
    pub dials: Dials,
    pub state: PolypState,
    /// Let go of the rock and carried by the current as a piece (`coral::drift`).
    pub adrift: bool,
}

/// What a polyp's rule reads, from its colony's cells and place (`World::polyp_senses`;
/// design section 4, "Senses").
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PolypSenses {
    /// The light on its crown now, the crown cells' mean of the corals' light input
    /// (`CIN_LIGHT`: `ln(1 + PAR / 10 µmol photons per m² per s)`).
    pub light: f32,
    /// The light its crown remembers, the crown cells' mean of the corals' remembered-light
    /// input (`CIN_LIGHT_MEAN`: `ln(1 + light_mean / 100)`).
    pub light_mean: f32,
    /// The share of the crown's light (photons, all bands) in the bands below 500 nm.
    pub blue_share: f32,
    /// How hungry it is, 0 to 1 (`hunger`).
    pub hunger: f32,
    /// The highest stress of its cells.
    pub stress: f32,
    /// The strongest touch of its cells.
    pub touch: f32,
    /// Whether a living coral's patch stands within its reach (`Corals::foreign`: polyps are
    /// not felt by polyps).
    pub coral_in_reach: bool,
}

/// How hungry a polyp is whose tissue is `colony` of a species with `body`:
/// `1 − reserve / (reserve_max × tissue)`, held to 0 to 1 (a full reserve 0, an empty one or
/// no tissue 1). The rule's extension reads it here; the moving and tearing chances read it too
/// (plan, Task 5).
pub fn hunger(colony: &Colony, body: &Body) -> f32 {
    let full = body.reserve_max * colony.tissue_c();
    if full <= 0.0 {
        return 1.0;
    }
    (1.0 - colony.reserve_c / full).clamp(0.0, 1.0) as f32
}

/// The polyp's rule (design section 4): its outputs, one set for the whole polyp, from what it
/// senses (`s`), its dials (`d`, in the order of `Rule::Aiptasia`'s `dial_names`) and its
/// tissue's `body`. Pure.
///
/// - Extension: `ext_lit` when its crown is lit (`light >= 0.05`, the corals' threshold in
///   `CoralRule::decide`), else `ext_dark`: "partly closed in the dark when fed" (design
///   section 4, accepted by the owner). Hunger opens it toward full, `max(base, hunger)`
///   (author's call, plan Task 4): a starved polyp keeps its tentacles out to catch. While
///   touched (a touch above `touch_close_at`, `coral.touch_close_at`, as the corals:
///   `coral::rule::touched`) or stressed (`stress >= 0.5`, as the corals) it closes to
///   `touch_ext`: touched,
///   the column contracts "into a ball-like shape" in two to three seconds (Lam et al. 2017,
///   PeerJ 5:e2996, read 2026-12-18). How fast it closes and reopens is its tissue's
///   `retract_s` and `extend_s`, which the corals' step applies (`Corals::sense`).
/// - Feeding follows the extension: an open crown feeds as far as it is open.
/// - Attack: full while a coral stands within its reach and it is open (extension above
///   0.05, the least the corals' attack step lets sting). It stings soft and stony corals,
///   "leading to tissue damage, and sometimes death" (keepers; TFH, read 2026-12-18); the
///   corals' attack step takes the tissue (`body.attack_rate`, `reach_cells`) and the polyp
///   pays `attack_cost`. Polyps do not feel polyps, so it never stings one.
/// - Mucus and expulsion (bleaching) as the corals' rule (`coral::rule::mucus`, `expel`): its
///   tissue bleaches by the corals' own rules (design section 3).
/// - It neither spawns as a coral nor pulses: it breeds by tearing pieces (plan, Task 5).
pub fn decide(s: &PolypSenses, d: &Dials, body: &Body, touch_close_at: f32) -> [f32; N_OUT] {
    let d = &d.0;
    let mut o = [0.0; N_OUT];
    let base = if s.light >= 0.05 { d[AIP_EXT_LIT] } else { d[AIP_EXT_DARK] };
    let mut extend = base.max(s.hunger);
    if crate::coral::rule::touched(s.touch, touch_close_at) || s.stress >= 0.5 {
        extend = d[AIP_TOUCH_EXT];
    }
    let extend = extend.clamp(0.0, 1.0);
    o[COUT_EXTEND] = extend;
    o[COUT_FEED] = extend;
    o[COUT_ATTACK] = if s.coral_in_reach && extend > 0.05 { 1.0 } else { 0.0 };
    // the corals' reserve input (`CIN_RESERVE`) of the reserve that the hunger leaves
    let reserve = log_scaled((1.0 - s.hunger as f64) * body.reserve_max, 0.1);
    o[COUT_MUCUS] = crate::coral::rule::mucus(reserve, s.stress);
    o[COUT_EXPEL] = crate::coral::rule::expel(s.stress, body);
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::species::built_in_animals;
    use crate::behaviour::starting_dials;
    use crate::coral::BodyPlan;
    use crate::coral::brain::{CIN_LIGHT, CIN_RESERVE, CIN_STRESS, COUT_PULSE, COUT_SPAWN};
    use crate::coral::rule::CoralRule;
    use crate::coral::species::built_in;
    use crate::net::N_IN;

    fn dials() -> Dials {
        let def = built_in_animals().into_iter().find(|d| d.name == "aiptasia").unwrap();
        starting_dials(&def.dials)
    }

    /// The default `coral.touch_close_at`.
    fn close_at() -> f32 {
        crate::params::Params::default_params().coral.touch_close_at as f32
    }

    fn body() -> Body {
        built_in().into_iter().find(|d| d.plan == BodyPlan::Anemone).unwrap().body
    }

    /// A fed polyp in the dark, untouched and calm, with no coral in reach.
    fn calm() -> PolypSenses {
        PolypSenses {
            light: 0.0,
            light_mean: 0.0,
            blue_share: 0.0,
            hunger: 0.0,
            stress: 0.0,
            touch: 0.0,
            coral_in_reach: false,
        }
    }

    #[test]
    fn a_polyp_opens_in_light_and_when_hungry() {
        let (d, b) = (dials(), body());
        let lit = PolypSenses { light: 0.05, ..calm() };
        assert_eq!(decide(&lit, &d, &b, close_at())[COUT_EXTEND], d.0[AIP_EXT_LIT]);
        assert_eq!(decide(&PolypSenses { light: 0.049, ..calm() }, &d, &b, close_at())[COUT_EXTEND], d.0[AIP_EXT_DARK]);
        assert_eq!(decide(&calm(), &d, &b, close_at())[COUT_EXTEND], d.0[AIP_EXT_DARK]);
        assert_eq!(decide(&PolypSenses { hunger: 1.0, ..calm() }, &d, &b, close_at())[COUT_EXTEND], 1.0);
        // half hungry: as open as the hunger, where that is more than the dark's dial
        assert_eq!(decide(&PolypSenses { hunger: 0.7, ..calm() }, &d, &b, close_at())[COUT_EXTEND], 0.7);
        assert_eq!(decide(&PolypSenses { hunger: 0.3, ..calm() }, &d, &b, close_at())[COUT_EXTEND], d.0[AIP_EXT_DARK]);
        // it feeds as far as it is open, and neither spawns nor pulses
        for s in [lit, calm(), PolypSenses { hunger: 0.7, ..calm() }] {
            let o = decide(&s, &d, &b, close_at());
            assert_eq!(o[COUT_FEED], o[COUT_EXTEND]);
            assert_eq!((o[COUT_SPAWN], o[COUT_PULSE]), (0.0, 0.0));
            assert!(o[7..].iter().all(|&v| v == 0.0));
        }
    }

    #[test]
    fn a_touch_closes_it_to_touch_ext() {
        let (d, b) = (dials(), body());
        let touch_ext = d.0[AIP_TOUCH_EXT];
        for s in [
            PolypSenses { touch: 1.0, light: 2.0, ..calm() },
            PolypSenses { touch: close_at() + 1e-3, hunger: 1.0, ..calm() },
            PolypSenses { stress: 0.5, light: 2.0, ..calm() },
        ] {
            let o = decide(&s, &d, &b, close_at());
            assert_eq!((o[COUT_EXTEND], o[COUT_FEED]), (touch_ext, touch_ext), "{s:?}");
        }
        assert_eq!(decide(&PolypSenses { stress: 0.49, light: 2.0, ..calm() }, &d, &b, close_at())[COUT_EXTEND], d.0[AIP_EXT_LIT]);
    }

    #[test]
    fn it_stings_only_a_coral_in_reach_and_only_when_open() {
        let (mut d, b) = (dials(), body());
        let near = PolypSenses { coral_in_reach: true, ..calm() };
        assert_eq!(decide(&near, &d, &b, close_at())[COUT_ATTACK], 1.0);
        assert_eq!(decide(&calm(), &d, &b, close_at())[COUT_ATTACK], 0.0, "nothing in reach");
        // closed by a touch to 0.05: no sting
        assert_eq!(decide(&PolypSenses { touch: 1.0, ..near }, &d, &b, close_at())[COUT_ATTACK], 0.0);
        // open just above 0.05: it stings
        d.0[AIP_TOUCH_EXT] = 0.06;
        assert_eq!(decide(&PolypSenses { touch: 1.0, ..near }, &d, &b, close_at())[COUT_ATTACK], 1.0);
    }

    #[test]
    fn it_bleaches_as_a_coral_does() {
        let (d, b) = (dials(), body());
        let poc = built_in().into_iter().find(|s| s.rule == CoralRule::Pocillopora).unwrap();
        let poc_dials = starting_dials(&poc.dials);
        for stress in [0.0f32, 0.2, 0.49, 0.5, 0.8, 1.4] {
            for hunger in [0.0f32, 0.5, 0.999, 1.0] {
                let s = PolypSenses { stress, hunger, ..calm() };
                let o = decide(&s, &d, &b, close_at());
                let mut x = [0.0; N_IN];
                x[CIN_STRESS] = stress;
                x[CIN_LIGHT] = 1.0;
                x[CIN_RESERVE] = log_scaled((1.0 - hunger as f64) * b.reserve_max, 0.1);
                let coral = CoralRule::Pocillopora.decide(&x, &poc_dials, &poc.body, close_at());
                assert_eq!(o[COUT_EXPEL], coral[COUT_EXPEL], "stress {stress}");
                assert_eq!(o[COUT_MUCUS], coral[COUT_MUCUS], "stress {stress}, hunger {hunger}");
            }
        }
        assert_eq!(decide(&PolypSenses { stress: 0.8, ..calm() }, &d, &b, close_at())[COUT_EXPEL], 0.8);
    }

    #[test]
    fn hunger_is_the_reserve_against_full() {
        let b = body();
        let mut corals = crate::coral::Corals {
            species: built_in(),
            colonies: Vec::new(),
            next_id: 1,
            adrift: Vec::new(),
            occ: [crate::coral::Occupancy::new(1, 1), crate::coral::Occupancy::new(1, 1)],
            today: Default::default(),
            yesterday: Default::default(),
            today_by_species: Vec::new(),
            yesterday_by_species: Vec::new(),
        };
        let mut c = crate::coral::testutil::bare_colony(&mut corals, Layer::Rock);
        c.cells = vec![crate::coral::testutil::cell(0, 0, 3e-4, 1e-4)];
        c.reserve_c = 0.0;
        assert_eq!(hunger(&c, &b), 1.0);
        c.reserve_c = 0.25 * b.reserve_max * 4e-4;
        assert!((hunger(&c, &b) - 0.75).abs() < 1e-6);
        c.reserve_c = 2.0 * b.reserve_max * 4e-4;
        assert_eq!(hunger(&c, &b), 0.0, "held to 0");
        c.cells.clear();
        assert_eq!(hunger(&c, &b), 1.0, "no tissue");
    }
}
