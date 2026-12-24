//! The crab's network and how it learns in life (design
//! `2026-12-19-stage3-patch5-crab-design.md`, sections 3 and 4). Pure functions: no `World`.

use serde::{Deserialize, Serialize};

/// The numbers a crab learns by and what drives it, inherited with mutation. The species file's
/// `[crab.seed]` holds the first crabs'.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Learning {
    /// How far one surprise moves the policy and the value estimate.
    pub lr_policy: f32,
    pub lr_value: f32,
    /// What a reward one day away is worth against one now.
    pub discount_per_day: f32,
    /// How much of a choice's credit is left at the next choice.
    pub trace_decay: f32,
    /// How much it tries what it does not prefer (1: by its preferences, below: less).
    pub temperature: f32,
    /// The drives: what a unit of harm, a day at full stress and a mating are worth, in days of
    /// resting upkeep.
    pub w_harm: f32,
    pub w_stress: f32,
    pub w_mate: f32,
}
