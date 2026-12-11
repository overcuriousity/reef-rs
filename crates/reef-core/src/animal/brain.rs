//! What a swarm animal senses and what it decides, as arrays in a fixed order: the senses a
//! rule reads (`senses::sense_rule`) and the outputs it gives (`rule::Rule::decide`), which
//! `motion`, `body` and `breed` act on. (Until 2026-12-08 these were a network's inputs and
//! outputs.)

pub const S_IN: usize = 45;
pub const S_OUT: usize = 8;

/// What an animal can sense, in this order; `senses::sense_rule` fills only those its rule reads.
pub const SIN_LIGHT: usize = 0;
pub const SIN_LIGHT_AHEAD: usize = 1;
pub const SIN_TASTE_UP: usize = 2;
pub const SIN_TASTE_RIGHT: usize = 3;
pub const SIN_TASTE_DOWN: usize = 4;
pub const SIN_TASTE_LEFT: usize = 5;
pub const SIN_FOOD_HERE: usize = 6;
pub const SIN_TOUCH_SOLID: usize = 7;
pub const SIN_TOUCH_CORAL: usize = 8;
pub const SIN_CROWD: usize = 9;
pub const SIN_CURRENT: usize = 10;
pub const SIN_CURRENT_X: usize = 11;
pub const SIN_CURRENT_Y: usize = 12;
pub const SIN_RESERVE: usize = 13;
pub const SIN_HARM: usize = 14;
pub const SIN_O2_STRESS: usize = 15;
pub const SIN_TAN_STRESS: usize = 16;
pub const SIN_SINCE_MEAL: usize = 17;
pub const SIN_STAGE: usize = 18;
/// The first of `SCENT_LEN` scent inputs (19 to 22).
pub const SIN_SCENT: usize = 19;
pub const SIN_ONE: usize = 23;
/// The animal's heading, radians (as `Animal::heading`).
pub const SIN_HEADING: usize = 24;
/// A turn of its own for this step, from -1 to 1, the same on any thread count.
pub const SIN_TURN: usize = 25;
/// Its height above the nearest rock, sand or coral below it in its layer, metres, at most
/// `senses::HEIGHT_CAP_M`.
pub const SIN_HEIGHT: usize = 26;
/// The way away from the coral beside it, a unit vector (x along the tank, y down): straight up
/// when corals on opposite sides cancel, 0 with no coral beside it.
pub const SIN_CORAL_X: usize = 27;
pub const SIN_CORAL_Y: usize = 28;
/// 1 when an animal of a species that eats its species (`AnimalDef::eats_animals`) is within
/// `senses::PREDATOR_REACH_FINE` of it in its layer, else 0 (owner, 2026-12-09).
pub const SIN_PREDATOR: usize = 29;
/// The way away from the nearest such animal, a unit vector (x along the tank, y down); 0 with
/// none near.
pub const SIN_PREDATOR_X: usize = 30;
pub const SIN_PREDATOR_Y: usize = 31;
/// The depth axis (owner, 2026-12-09: every animal that moves senses x, y and depth). Frontwards
/// and backwards mean the place at its x and y it could cross to (`senses::depth_place`: the
/// other layer's water or surface, or the rock's face); 0 where there is none.
/// The food there less the food where it stands (as `SIN_FOOD_HERE`).
pub const SIN_TASTE_FRONT: usize = 32;
pub const SIN_TASTE_BACK: usize = 33;
/// The light there (as `SIN_LIGHT`).
pub const SIN_LIGHT_FRONT: usize = 34;
pub const SIN_LIGHT_BACK: usize = 35;
/// The depth part of the way away from the nearest animal that eats it (`SIN_PREDATOR_X`,
/// `SIN_PREDATOR_Y`): +1 frontwards, -1 backwards, 0 in its own layer or with none near.
pub const SIN_PREDATOR_Z: usize = 36;
/// A forager stands on the front glass.
pub const SIN_ON_GLASS: usize = 37;
/// A forager's heading as a unit vector (x along the tank, y down).
pub const SIN_HEADING_X: usize = 38;
pub const SIN_HEADING_Y: usize = 39;
/// Its last move asked for speed and it stayed.
pub const SIN_BLOCKED: usize = 40;
/// Rock or face 0, front layer 0.5, front glass 1.
pub const SIN_DEPTH: usize = 41;
/// It is in fine row 0, at the water's surface.
pub const SIN_AT_WATER_SURFACE: usize = 42;
/// The lunar cycle's lit share.
pub const SIN_MOON_LIT: usize = 43;
/// A draw of its own for the step, 0 to 1 (`senses::sense_rule`, swarm rules): the same on any
/// thread count. Read by the amphipod's bouts.
pub const SIN_CHANCE: usize = 44;

/// What an animal's rule asks for, each from 0 to 1.
pub const SOUT_DIR_X: usize = 0;
pub const SOUT_DIR_Y: usize = 1;
pub const SOUT_SPEED: usize = 2;
pub const SOUT_EAT: usize = 3;
pub const SOUT_HOLD: usize = 4;
pub const SOUT_BREED: usize = 5;
/// Above 0.75 the animal crosses one layer frontwards, below 0.25 one backwards.
pub const SOUT_CROSS: usize = 6;
/// Above 0.5 the animal jumps: one move of its species' `jump_mm` in the direction of outputs 0
/// and 1, letting go of any surface (design 2026-12-09, section 3).
pub const SOUT_JUMP: usize = 7;
