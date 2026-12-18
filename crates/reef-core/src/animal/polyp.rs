//! The animal half of an anemone's polyp (design `2026-12-13-stage3-patch4-aiptasia-design.md`,
//! section 1): its place on the rock, its stage, its age, its dials and its rule's state. It
//! holds no matter: its tissue, symbionts and reserve are a colony of its species' `tissue`
//! (`BodyPlan::Anemone`, `coral::anemone`), which the corals' own code runs, so nothing is
//! booked twice. The two halves find each other by the colony's id (`Polyp::colony`,
//! `World::polyp_of_colony`); `World::check_shape` checks that they do.

use serde::{Deserialize, Serialize};

use crate::behaviour::Dials;
use crate::config::Layer;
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
