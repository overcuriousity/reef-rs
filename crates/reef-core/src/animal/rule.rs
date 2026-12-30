//! How a swarm animal behaves (design `2026-12-08-stage3-swarm-rules-design.md`, section 2): its
//! species' known behaviour written as a rule of what it senses, whose few numbers, the dials,
//! every animal inherits from its parent with mutation, so selection in the tank acts on them.

use serde::{Deserialize, Serialize};

pub use crate::behaviour::{DialDef, Dials, N_DIALS, starting_dials};
use crate::animal::brain::*;
use crate::animal::species::AnimalBody;

/// Persistent state of an animal's rule; not inherited.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleState {
    pub blocked_steps: u32,
}

/// Tisbe's dials, in the order of `Dials` (design 2026-12-09).
pub const DIAL_NIGHT_LIGHT: usize = 0;
pub const DIAL_FOOD_HALF: usize = 1;
pub const DIAL_TURN_MOST: usize = 2;
pub const DIAL_RISE_SPEED: usize = 3;
pub const DIAL_RISE_HEIGHT: usize = 4;
pub const DIAL_BREED_RESERVE: usize = 5;

/// The bristle worm's dials, in the order of `Dials` (design 2026-12-11, section 4). Its
/// `night_light` is read by its pool (`World::pools_turn`: more come out at night, none hide),
/// not by its rule.
pub const CAP_NIGHT_LIGHT: usize = 0;
pub const CAP_FOOD_HALF: usize = 1;
pub const CAP_TURN_MOST: usize = 2;
pub const CAP_LIGHT_SHUN: usize = 3;
pub const CAP_BREED_RESERVE: usize = 4;
/// The amphipod's dials, in the order of `Rule::Amphipod`'s `dial_names`.
pub const AMP_NIGHT_LIGHT: usize = 0;
pub const AMP_FOOD_HALF: usize = 1;
pub const AMP_TURN_MOST: usize = 2;
pub const AMP_LIGHT_SHUN: usize = 3;
pub const AMP_SWIM_SHARE: usize = 4;
pub const AMP_SWIM_HEIGHT: usize = 5;
/// The glass anemone's polyp's dials, in the order of `Rule::Aiptasia`'s `dial_names`
/// (`animals/aiptasia/species.toml`; its rule is `animal::polyp`'s, not `Rule::decide`).
pub const AIP_EXT_LIT: usize = 0;
pub const AIP_EXT_DARK: usize = 1;
pub const AIP_TOUCH_EXT: usize = 2;
pub const AIP_MOVE_PER_H: usize = 3;
pub const AIP_HUNGER_MOVE: usize = 4;
pub const AIP_TEAR_PER_H: usize = 5;
/// The chance per window of its own draw (`senses::CHANCE_WINDOW_STEPS`, a minute) that a
/// swimming amphipod ends its bout and swims down for the window: a bout of about ten minutes
/// (assumption, 2026-12-11: no bout length of a reef amphipod was found).
pub const AMP_P_BACK: f32 = 0.1;
/// The chance per window that a Tisbe carried by the water at night swims down to settle, and that one on a
/// surface at night lets go: an hour each on average. Copepods leaving a seagrass bed's sand and leaves at night,
/// *Tisbe furcata* among them, mostly stay in the water for less than two hours, others leaving all night long
/// (Walters & Bell, "Significance of copepod emergence to benthic, pelagic, and phytal linkages in a subtidal
/// seagrass bed", full text read 2026-12-29); the hour within that is the author's call.
pub const TISBE_P_TURN: f32 = 1.0 / 60.0;

/// How much better, as a share of the food-half saturation `f` (food / (food + `food_half`)), the
/// food of the place in front or behind must be than where it stands for Tisbe to cross there
/// (author's call, 2026-12-09, depth crossing: a margin so that nearly equal places do not draw
/// it back and forth; no source was looked for).
pub const TISBE_CROSS_GAIN: f32 = 0.1;

/// The rule a swarm species behaves by, named in its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Rule {
    Tisbe,
    Trochus,
    Capitella,
    Amphipod,
    /// The glass anemone's polyp (`animal::polyp`): its dials are here, its rule there.
    Aiptasia,
    /// The rubble crab: its network chooses (`animal::crab_net`), so it has no dials here.
    Crab,
    /// The royal gramma: its network chooses (`animal::gramma`), so it has no dials here.
    Gramma,
    /// The nudibranch Berghia: its network chooses (`animal::berghia`), so it has no dials here.
    Berghia,
}

impl Rule {
    /// The names of the rule's dials, in the order of `Dials`; the species file lists them so.
    pub fn dial_names(self) -> &'static [&'static str] {
        match self {
            Rule::Tisbe => &["night_light", "food_half", "turn_most", "rise_speed", "rise_height", "breed_reserve"],
            Rule::Trochus => &["food_half", "least_speed", "gradient_min", "cross_gain", "blocked_escape_steps", "day_speed"],
            Rule::Capitella => &["night_light", "food_half", "turn_most", "light_shun", "breed_reserve"],
            Rule::Amphipod => {
                &["night_light", "food_half", "turn_most", "light_shun", "swim_share", "swim_height"]
            }
            Rule::Aiptasia => &["ext_lit", "ext_dark", "touch_ext", "move_per_h", "hunger_move", "tear_per_h"],
            Rule::Crab | Rule::Gramma | Rule::Berghia => &[],
        }
    }

    /// The animal's outputs (as `move_animal`, `intake` and `breed` read them, each from 0 to 1,
    /// a direction's 0.5 being none) from what it senses, its dials and its species' body.
    pub fn decide(self, x: &[f32; S_IN], d: &Dials, body: &AnimalBody, state: &mut RuleState) -> [f32; S_OUT] {
        match self {
            Rule::Tisbe => tisbe(x, d, body),
            Rule::Trochus => trochus(x, d, body, state),
            Rule::Capitella => capitella(x, d, body),
            Rule::Amphipod => amphipod(x, d, body),
            Rule::Aiptasia | Rule::Crab | Rule::Gramma | Rule::Berghia => still(),
        }
    }
}

/// What a polyp, a crab or a gramma would answer as a rule: hold on, no move, no meal, no brood. Neither is
/// run by `decide` (`animal::polyp` and the crab's network do that); this only keeps it total.
fn still() -> [f32; S_OUT] {
    let mut o = [0.5f32; S_OUT];
    o[SOUT_SPEED] = 0.0;
    o[SOUT_EAT] = 0.0;
    o[SOUT_HOLD] = 1.0;
    o[SOUT_BREED] = 0.0;
    o[SOUT_JUMP] = 0.0;
    o
}

/// Tisbe's behaviour as a rule of what it senses (design 2026-12-09):
/// - By day it holds surfaces and grazes their films (Bergmans 1981, J. Mar. Biol. Ass. U.K.
///   61:691, read 2026-12-07: Tisbe feeds on the bacteria and algae of surface films). It searches
///   by staying: with `f` = food / (food + `food_half`) where it stands, it crawls at 1 - `f` of
///   its crawling speed and turns from its heading by up to `turn_most` × `f` at random, so it is
///   fast and straight where there is little and slow and turning where there is much
///   (area-restricted search, shorter moves and larger turns in a patch: Leising 2000 and
///   Tiselius 1992 on *Acartia*, as cited by Bochdansky & Bollens 2004, Limnol. Oceanogr. 49:625;
///   no harpacticoid source was found; author's call).
/// - By day in open water it swims down to settle again (author's call: harpacticoids are
///   bottom-living, Bergmans 1981).
/// - Below `night_light` it swims in bouts of about an hour (`TISBE_P_TURN` a minute, by its own draw
///   `SIN_CHANCE`), between them grazing as by day: it lets go and swims up at `rise_speed` until it is
///   `rise_height` above the surface below, then lets the water carry it, eating what drifts (demersal reef
///   zooplankton leave the surfaces at night, copepods dominating: Alldredge & King 1977, Mar.
///   Biol. 41:317, abstract read 2026-12-09; at least 85 % of emerging copepods stay within
///   30 cm of the bottom: Alldredge & King 1985, Mar. Biol. 84:253, read 2026-12-09).
/// - Touching a coral, it jumps away from it, by day and by night (copepods escape by jumps
///   whose direction they control: Kiørboe et al. 2010, J. R. Soc. Interface 7:1591, read
///   2026-12-09; the polyps catch it: Hoogenboom et al. 2015, J. Exp. Biol. 218:3866, read
///   2026-12-06).
/// - Sensing an animal that eats it (`SIN_PREDATOR`, a species whose file names Tisbe among
///   the animals it eats), it jumps away from it as from a coral (owner, 2026-12-09: the same
///   escape, Kiørboe et al. 2010). No species of the tank eats Tisbe yet.
/// - It breeds when its reserve reaches `breed_reserve` of its structural carbon (the body
///   checks the rest).
/// - On a surface by day it crosses to the place in front or behind (the other layer's surface
///   at its place, or the rock's face) where the food is better by more than
///   `TISBE_CROSS_GAIN` of its saturation (design 2026-12-09, depth crossing: an animal crosses
///   because it is better there; the same comparison as its search by staying).
/// - Escaping an animal that eats it in the layer before or behind, it also crosses away from it
///   (`SIN_PREDATOR_Z`).
fn tisbe(x: &[f32; S_IN], d: &Dials, body: &AnimalBody) -> [f32; S_OUT] {
    let d = &d.0;
    let mut o = [0.5f32; S_OUT];
    o[SOUT_EAT] = 1.0;
    o[SOUT_CROSS] = 0.5;
    // the share arrives rounded to f32: a reserve within 1e-4 of the body below the dial counts,
    // so that a full reserve breeds at the top of the dial's range
    o[SOUT_BREED] = if x[SIN_RESERVE] * body.reserve_max as f32 >= d[DIAL_BREED_RESERVE] - 1.0e-4 { 1.0 } else { 0.0 };
    if x[SIN_TOUCH_CORAL] > 0.5 {
        // away from the coral, in one jump
        o[SOUT_HOLD] = 0.0;
        o[SOUT_JUMP] = 1.0;
        o[SOUT_DIR_X] = 0.5 + 0.5 * x[SIN_CORAL_X];
        o[SOUT_DIR_Y] = 0.5 + 0.5 * x[SIN_CORAL_Y];
        return o;
    }
    if x[SIN_PREDATOR] > 0.5 {
        // away from an animal that eats it, in one jump, as from a coral
        o[SOUT_HOLD] = 0.0;
        o[SOUT_JUMP] = 1.0;
        o[SOUT_DIR_X] = 0.5 + 0.5 * x[SIN_PREDATOR_X];
        o[SOUT_DIR_Y] = 0.5 + 0.5 * x[SIN_PREDATOR_Y];
        if x[SIN_PREDATOR_Z] > 0.5 {
            o[SOUT_CROSS] = 1.0;
        } else if x[SIN_PREDATOR_Z] < -0.5 {
            o[SOUT_CROSS] = 0.0;
        }
        return o;
    }
    // (two ranges of the draw, so that one touching down in the window of its return stays)
    let swims = if x[SIN_TOUCH_SOLID] > 0.5 {
        (TISBE_P_TURN..2.0 * TISBE_P_TURN).contains(&x[SIN_CHANCE])
    } else {
        x[SIN_CHANCE] >= TISBE_P_TURN
    };
    if x[SIN_LIGHT] < d[DIAL_NIGHT_LIGHT] && swims {
        // up into the water to its height, holding nothing, then carried
        o[SOUT_HOLD] = 0.0;
        o[SOUT_DIR_X] = 0.5;
        o[SOUT_DIR_Y] = 0.0;
        o[SOUT_SPEED] = if x[SIN_HEIGHT] < d[DIAL_RISE_HEIGHT] { d[DIAL_RISE_SPEED] } else { 0.0 };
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
    // searching by staying, on the surface
    let food = x[SIN_FOOD_HERE].max(0.0);
    let f = food / (food + d[DIAL_FOOD_HALF]);
    let heading = x[SIN_HEADING] + d[DIAL_TURN_MOST] * f * x[SIN_TURN];
    o[SOUT_DIR_X] = 0.5 + 0.5 * heading.cos();
    o[SOUT_DIR_Y] = 0.5 + 0.5 * heading.sin();
    o[SOUT_SPEED] = 1.0 - f;
    // across in depth, where the food is clearly better
    let sat = |taste: f32| {
        let there = (food + taste).max(0.0);
        there / (there + d[DIAL_FOOD_HALF])
    };
    let (front, back) = (sat(x[SIN_TASTE_FRONT]), sat(x[SIN_TASTE_BACK]));
    if front.max(back) > f + TISBE_CROSS_GAIN {
        o[SOUT_CROSS] = if front >= back { 1.0 } else { 0.0 };
    }
    o
}

/// The amphipod's behaviour outside the rock, as a rule of what it senses (plan
/// 2026-12-11-stage3-patch3b-amphipods.md, Task 4). It reads Tisbe's senses and its own draw
/// `SIN_CHANCE`, in this order:
/// 1. It breeds when its reserve reaches its body's `brood_reserve` of its structural carbon (a
///    fixed number, as the trochus's: the saved dials hold six, `behaviour::N_DIALS`).
/// 2. Touching a coral it jumps away, as Tisbe (gammarids escape by a flick of the tail: an
///    assumption).
/// 3. Sensing an animal that eats it, it jumps away and crosses away in depth, as Tisbe.
/// 4. At night (`SIN_LIGHT` below `night_light`) it swims in bouts (amphipods hide by day and
///    swim over the reef at night: Alldredge & King 1977, Mar. Biol. 41:317, snippet; keepers see
///    them after lights out: Kurtz 2014, reefbuilders.com, read 2026-12-11). Its draw holds for a
///    window of a minute, so a choice lasts the window. A bout ends with the chance `AMP_P_BACK`
///    a window (about ten minutes, assumption): its draw below it. One begins on a surface with
///    `AMP_P_BACK` × `swim_share` / (1 − `swim_share`) a window, its draw in the range just
///    above, apart from the return's so that one touching down in its return window stays; it
///    swims `swim_share` of a night out (author's call). On a surface it then lets go and swims
///    up at full speed, or else searches as by day (7, without shunning the light). In the water
///    it swims down holding through a window that ends its bout; below `swim_height` it swims up, at or above it level along its heading
///    turned by `turn_most` × its turn, at full speed (larger demersal forms swim higher:
///    Alldredge & King 1985, Mar. Biol. 84:253, snippet).
/// 5. By day off every surface it swims down to settle, holding, as Tisbe.
/// 6. By day on the front glass above `light_shun` it steps back off the pane (author's call: the
///    pane has no shelter).
/// 7. By day on a surface above `light_shun` it crawls down, away from the lamp, as the worm
///    (amphipods hide by day, Kurtz 2014); below it, Tisbe's search by staying and its crossing in
///    depth where the food is clearly better (`TISBE_CROSS_GAIN`), onto the pane among others.
fn amphipod(x: &[f32; S_IN], d: &Dials, body: &AnimalBody) -> [f32; S_OUT] {
    let d = &d.0;
    let mut o = [0.5f32; S_OUT];
    o[SOUT_EAT] = 1.0;
    o[SOUT_CROSS] = 0.5;
    o[SOUT_BREED] =
        if x[SIN_RESERVE] * body.reserve_max as f32 >= body.brood_reserve as f32 - 1.0e-4 { 1.0 } else { 0.0 };
    if x[SIN_TOUCH_CORAL] > 0.5 {
        o[SOUT_HOLD] = 0.0;
        o[SOUT_JUMP] = 1.0;
        o[SOUT_DIR_X] = 0.5 + 0.5 * x[SIN_CORAL_X];
        o[SOUT_DIR_Y] = 0.5 + 0.5 * x[SIN_CORAL_Y];
        return o;
    }
    if x[SIN_PREDATOR] > 0.5 {
        o[SOUT_HOLD] = 0.0;
        o[SOUT_JUMP] = 1.0;
        o[SOUT_DIR_X] = 0.5 + 0.5 * x[SIN_PREDATOR_X];
        o[SOUT_DIR_Y] = 0.5 + 0.5 * x[SIN_PREDATOR_Y];
        if x[SIN_PREDATOR_Z] > 0.5 {
            o[SOUT_CROSS] = 1.0;
        } else if x[SIN_PREDATOR_Z] < -0.5 {
            o[SOUT_CROSS] = 0.0;
        }
        return o;
    }
    let on_surface = x[SIN_TOUCH_SOLID] > 0.5;
    let night = x[SIN_LIGHT] < d[AMP_NIGHT_LIGHT];
    if night {
        let share = d[AMP_SWIM_SHARE].clamp(0.0, 0.9);
        let p_off = AMP_P_BACK * share / (1.0 - share);
        if on_surface {
            if (AMP_P_BACK..AMP_P_BACK + p_off).contains(&x[SIN_CHANCE]) {
                o[SOUT_HOLD] = 0.0;
                o[SOUT_DIR_Y] = 0.0;
                o[SOUT_SPEED] = 1.0;
                return o;
            }
            return amphipod_search(x, d, o);
        }
        o[SOUT_SPEED] = 1.0;
        if x[SIN_CHANCE] < AMP_P_BACK {
            o[SOUT_HOLD] = 1.0;
            o[SOUT_DIR_Y] = 1.0;
            return o;
        }
        o[SOUT_HOLD] = 0.0;
        if x[SIN_HEIGHT] < d[AMP_SWIM_HEIGHT] {
            o[SOUT_DIR_Y] = 0.0;
        } else {
            let heading = x[SIN_HEADING] + d[AMP_TURN_MOST] * x[SIN_TURN];
            o[SOUT_DIR_X] = 0.5 + 0.5 * heading.cos();
        }
        return o;
    }
    o[SOUT_HOLD] = 1.0;
    if !on_surface {
        o[SOUT_DIR_Y] = 1.0;
        o[SOUT_SPEED] = 1.0;
        return o;
    }
    if x[SIN_LIGHT] > d[AMP_LIGHT_SHUN] {
        if x[SIN_ON_GLASS] > 0.5 {
            o[SOUT_CROSS] = 0.0;
            return o;
        }
        o[SOUT_DIR_Y] = 1.0;
        o[SOUT_SPEED] = 1.0;
        return o;
    }
    amphipod_search(x, d, o)
}

/// The amphipod's search on a surface by staying, and its crossing in depth, as Tisbe's
/// (`tisbe`, steps after the night), with its own dials; `o` holds on.
fn amphipod_search(x: &[f32; S_IN], d: &[f32; N_DIALS], mut o: [f32; S_OUT]) -> [f32; S_OUT] {
    o[SOUT_HOLD] = 1.0;
    let food = x[SIN_FOOD_HERE].max(0.0);
    let f = food / (food + d[AMP_FOOD_HALF]);
    let heading = x[SIN_HEADING] + d[AMP_TURN_MOST] * f * x[SIN_TURN];
    o[SOUT_DIR_X] = 0.5 + 0.5 * heading.cos();
    o[SOUT_DIR_Y] = 0.5 + 0.5 * heading.sin();
    o[SOUT_SPEED] = 1.0 - f;
    let sat = |taste: f32| {
        let there = (food + taste).max(0.0);
        there / (there + d[AMP_FOOD_HALF])
    };
    let (front, back) = (sat(x[SIN_TASTE_FRONT]), sat(x[SIN_TASTE_BACK]));
    if front.max(back) > f + TISBE_CROSS_GAIN {
        o[SOUT_CROSS] = if front >= back { 1.0 } else { 0.0 };
    }
    o
}

/// The bristle worm's behaviour outside its burrow, as a rule of what it senses (design
/// 2026-12-11, section 4). It reads Tisbe's senses (`senses::sense_rule`).
/// - Off every surface it lets go and sinks: it cannot swim (only the larvae swim, Gamenick et al.
///   1998, Mar. Ecol. Prog. Ser. 175:155; Meyer et al. 2015, Front. Zool. 12:15, read 2026-12-11).
/// - Touching a coral it crawls away from it, holding on (author's call: a worm does not jump).
/// - Where the light is above `light_shun` it crawls down, away from the lamp (author's call:
///   capitellids live in burrows in the sediment, Linton & Taghon 2000, Mar. Ecol. Prog. Ser.
///   205:229, read 2026-12-11; no light response of Capitella was found).
/// - Otherwise it searches the surface by staying, as Tisbe does: with `f` = food / (food +
///   `food_half`) where it stands, it crawls at 1 − `f` of its speed and turns by up to
///   `turn_most` × `f` (author's call, from Tisbe's rule; no search behaviour of Capitella was
///   found). It does not cross in depth.
/// - It eats wherever it stands and breeds when its reserve reaches `breed_reserve` of its
///   structural carbon (the body checks the rest).
fn capitella(x: &[f32; S_IN], d: &Dials, body: &AnimalBody) -> [f32; S_OUT] {
    let d = &d.0;
    let mut o = [0.5f32; S_OUT];
    o[SOUT_EAT] = 1.0;
    o[SOUT_BREED] = if x[SIN_RESERVE] * body.reserve_max as f32 >= d[CAP_BREED_RESERVE] - 1.0e-4 { 1.0 } else { 0.0 };
    if x[SIN_TOUCH_SOLID] <= 0.5 {
        o[SOUT_HOLD] = 0.0;
        o[SOUT_SPEED] = 0.0;
        return o;
    }
    o[SOUT_HOLD] = 1.0;
    o[SOUT_SPEED] = 1.0;
    if x[SIN_TOUCH_CORAL] > 0.5 {
        o[SOUT_DIR_X] = 0.5 + 0.5 * x[SIN_CORAL_X];
        o[SOUT_DIR_Y] = 0.5 + 0.5 * x[SIN_CORAL_Y];
        return o;
    }
    if x[SIN_LIGHT] > d[CAP_LIGHT_SHUN] {
        o[SOUT_DIR_X] = 0.5;
        o[SOUT_DIR_Y] = 1.0;
        return o;
    }
    let food = x[SIN_FOOD_HERE].max(0.0);
    let f = food / (food + d[CAP_FOOD_HALF]);
    let heading = x[SIN_HEADING] + d[CAP_TURN_MOST] * f * x[SIN_TURN];
    o[SOUT_DIR_X] = 0.5 + 0.5 * heading.cos();
    o[SOUT_DIR_Y] = 0.5 + 0.5 * heading.sin();
    o[SOUT_SPEED] = 1.0 - f;
    o
}

/// The trochus's grazing, escape, depth-crossing, surface avoidance, rest and spawning rule.
/// Its six dials and the fixed author's calls are frozen in `docs/params-changelog.md`.
fn trochus(x: &[f32; S_IN], d: &Dials, body: &AnimalBody, state: &mut RuleState) -> [f32; S_OUT] {
    const FOOD_HALF: usize = 0;
    const LEAST_SPEED: usize = 1;
    const GRADIENT_MIN: usize = 2;
    const CROSS_GAIN: usize = 3;
    const BLOCKED_ESCAPE_STEPS: usize = 4;
    const DAY_SPEED: usize = 5;
    let d = &d.0;
    let mut o = [0.5f32; S_OUT];
    o[SOUT_HOLD] = 1.0;
    o[SOUT_EAT] = 1.0;
    o[SOUT_JUMP] = 0.0;
    o[SOUT_BREED] = if x[SIN_STAGE] >= 1.0
        && x[SIN_RESERVE] * body.reserve_max as f32 >= body.brood_reserve as f32 - 1.0e-4
        && x[SIN_LIGHT] < 0.05
        && x[SIN_MOON_LIT] <= 0.05
    {
        1.0
    } else {
        0.0
    };
    if x[SIN_BLOCKED] > 0.5 {
        state.blocked_steps = state.blocked_steps.saturating_add(1);
    } else {
        state.blocked_steps = 0;
    }
    if state.blocked_steps >= d[BLOCKED_ESCAPE_STEPS].round().max(1.0) as u32 {
        state.blocked_steps = 0;
        o[SOUT_HOLD] = 0.0;
        o[SOUT_SPEED] = 0.0;
        return o;
    }
    let base = (1.0 / (1.0 + x[SIN_FOOD_HERE].max(0.0) / d[FOOD_HALF])).max(d[LEAST_SPEED]);
    o[SOUT_SPEED] = if x[SIN_LIGHT] >= 0.05 { base * d[DAY_SPEED] } else { base };
    let (gx, gy) = (x[SIN_TASTE_RIGHT] - x[SIN_TASTE_LEFT], x[SIN_TASTE_DOWN] - x[SIN_TASTE_UP]);
    let len = (gx * gx + gy * gy).sqrt();
    let (hx, hy) = (x[SIN_HEADING_X], x[SIN_HEADING_Y]);
    let (dx, dy) = if x[SIN_AT_WATER_SURFACE] > 0.5 {
        (0.0, 1.0)
    } else if len > d[GRADIENT_MIN] {
        (gx / len, gy / len)
    } else if x[SIN_BLOCKED] > 0.5 {
        (-hy, hx)
    } else {
        (hx, hy)
    };
    o[SOUT_DIR_X] = (0.5 + 0.5 * dx).clamp(0.0, 1.0);
    o[SOUT_DIR_Y] = (0.5 + 0.5 * dy).clamp(0.0, 1.0);
    let front_ok = x[SIN_TASTE_FRONT] > d[CROSS_GAIN];
    let back_ok = x[SIN_TASTE_BACK] > d[CROSS_GAIN];
    o[SOUT_CROSS] = if front_ok && back_ok {
        if x[SIN_TASTE_FRONT] >= x[SIN_TASTE_BACK] { 1.0 } else { 0.0 }
    } else if front_ok {
        1.0
    } else if back_ok {
        0.0
    } else {
        0.5
    };
    if x[SIN_ON_GLASS] > 0.5 && x[SIN_FOOD_HERE] < 0.01 && x[SIN_SINCE_MEAL] >= 7.0f32.ln() {
        o[SOUT_CROSS] = 0.0;
    }
    if x[SIN_HARM] >= 0.1 {
        o[SOUT_SPEED] = 0.0;
        o[SOUT_CROSS] = 0.5;
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::species::built_in_animals;

    const START: Dials = Dials([0.05, 9.2e-3, std::f32::consts::FRAC_PI_2, 0.3, 0.15, 0.35]);

    fn amp_def() -> crate::animal::species::AnimalDef {
        built_in_animals().into_iter().find(|d| d.name == "elasmopus").expect("the amphipod is built in")
    }

    fn amp_start() -> Dials {
        starting_dials(&amp_def().dials)
    }

    fn amp(x: &[f32; S_IN], d: &Dials) -> [f32; S_OUT] {
        Rule::Amphipod.decide(x, d, &amp_def().body, &mut RuleState::default())
    }

    /// The chance per window that an amphipod on a surface at night sets off swimming.
    fn p_off(d: &Dials) -> f32 {
        let s = d.0[AMP_SWIM_SHARE];
        AMP_P_BACK * s / (1.0 - s)
    }

    /// An amphipod's senses at night on a surface, its own draw in the middle.
    fn amp_night_on_surface() -> [f32; S_IN] {
        let mut x = day_on_surface();
        x[SIN_LIGHT] = 0.0;
        x[SIN_CHANCE] = 0.5;
        x
    }

    /// The same in the open water.
    fn amp_night_adrift() -> [f32; S_IN] {
        let mut x = amp_night_on_surface();
        x[SIN_TOUCH_SOLID] = 0.0;
        x
    }

    #[test]
    fn amphipod_hides_from_light_by_day() {
        let o = amp(&day_on_surface(), &amp_start());
        assert_eq!((o[SOUT_HOLD], o[SOUT_DIR_X], o[SOUT_DIR_Y], o[SOUT_SPEED], o[SOUT_EAT]), (1.0, 0.5, 1.0, 1.0, 1.0));
        assert_eq!(o[SOUT_CROSS], 0.5, "it does not cross while fleeing the light");
    }

    #[test]
    fn amphipod_searches_by_staying_in_dim_light() {
        let d = amp_start();
        let mut x = day_on_surface();
        x[SIN_LIGHT] = 0.1;
        x[SIN_HEADING] = 0.3;
        x[SIN_TURN] = 1.0;
        x[SIN_FOOD_HERE] = d.0[AMP_FOOD_HALF];
        let o = amp(&x, &d);
        assert_eq!(o[SOUT_HOLD], 1.0);
        assert!((o[SOUT_SPEED] - 0.5).abs() < 1e-6, "{}", o[SOUT_SPEED]);
        assert!((angle(&o) - (0.3 + d.0[AMP_TURN_MOST] / 2.0)).abs() < 1e-5, "{}", angle(&o));
        // and crosses where the food is clearly better, onto the pane among them
        x[SIN_TASTE_FRONT] = 2.0 * d.0[AMP_FOOD_HALF];
        assert_eq!(amp(&x, &d)[SOUT_CROSS], 1.0);
    }

    #[test]
    fn amphipod_sets_off_at_night_by_its_swim_share() {
        let d = amp_start();
        let mut x = amp_night_on_surface();
        x[SIN_CHANCE] = AMP_P_BACK + 0.99 * p_off(&d);
        let o = amp(&x, &d);
        assert_eq!((o[SOUT_HOLD], o[SOUT_DIR_X], o[SOUT_DIR_Y], o[SOUT_SPEED]), (0.0, 0.5, 0.0, 1.0), "lets go, up");
        x[SIN_CHANCE] = AMP_P_BACK + 1.01 * p_off(&d);
        let o = amp(&x, &d);
        assert_eq!((o[SOUT_HOLD], o[SOUT_EAT]), (1.0, 1.0), "stays and grazes");
        assert_eq!(o[SOUT_SPEED], 1.0, "no food: fast and straight");
    }

    #[test]
    fn amphipod_back_on_a_surface_in_its_return_window_stays() {
        // the draw that brought it down lasts the window: touching down, it does not let go again
        let d = amp_start();
        let mut x = amp_night_on_surface();
        x[SIN_CHANCE] = 0.99 * AMP_P_BACK;
        assert!(0.99 * AMP_P_BACK < p_off(&d), "the test needs a share at which the ranges would overlap");
        assert_eq!(amp(&x, &d)[SOUT_HOLD], 1.0);
        x[SIN_TOUCH_SOLID] = 0.0;
        assert_eq!((amp(&x, &d)[SOUT_HOLD], amp(&x, &d)[SOUT_DIR_Y]), (1.0, 1.0), "adrift in the same window: down");
    }

    #[test]
    fn amphipod_swims_level_at_its_height() {
        let d = amp_start();
        let mut x = amp_night_adrift();
        x[SIN_HEIGHT] = 0.5 * d.0[AMP_SWIM_HEIGHT];
        let o = amp(&x, &d);
        assert_eq!((o[SOUT_HOLD], o[SOUT_DIR_X], o[SOUT_DIR_Y], o[SOUT_SPEED]), (0.0, 0.5, 0.0, 1.0), "up to its height");
        x[SIN_HEIGHT] = d.0[AMP_SWIM_HEIGHT];
        (x[SIN_HEADING], x[SIN_TURN]) = (0.0, 0.0);
        let o = amp(&x, &d);
        assert_eq!((o[SOUT_HOLD], o[SOUT_SPEED]), (0.0, 1.0));
        assert!((o[SOUT_DIR_X] - 1.0).abs() < 1e-6 && (o[SOUT_DIR_Y] - 0.5).abs() < 1e-6, "level, along its heading");
        // its turn turns the heading; level, only the part along the tank is left
        x[SIN_TURN] = 1.0;
        let o = amp(&x, &d);
        assert!((o[SOUT_DIR_X] - (0.5 + 0.5 * d.0[AMP_TURN_MOST].cos())).abs() < 1e-6, "{}", o[SOUT_DIR_X]);
        assert_eq!(o[SOUT_DIR_Y], 0.5, "level");
        (x[SIN_HEADING], x[SIN_TURN]) = (std::f32::consts::PI, 0.0);
        assert!(amp(&x, &d)[SOUT_DIR_X] < 1e-6, "the other way along its heading");
    }

    #[test]
    fn amphipod_returns_by_its_bout() {
        let d = amp_start();
        let mut x = amp_night_adrift();
        x[SIN_CHANCE] = 0.99 * AMP_P_BACK;
        let o = amp(&x, &d);
        assert_eq!((o[SOUT_HOLD], o[SOUT_DIR_X], o[SOUT_DIR_Y], o[SOUT_SPEED]), (1.0, 0.5, 1.0, 1.0), "down, holding");
        // by day adrift it settles as Tisbe does
        let mut day = x;
        (day[SIN_LIGHT], day[SIN_CHANCE]) = (1.0, 0.5);
        let o = amp(&day, &d);
        assert_eq!((o[SOUT_HOLD], o[SOUT_DIR_Y], o[SOUT_SPEED]), (1.0, 1.0, 1.0));
    }

    #[test]
    fn amphipod_leaves_the_glass_by_day() {
        let d = amp_start();
        let mut x = day_on_surface();
        x[SIN_ON_GLASS] = 1.0;
        x[SIN_LIGHT] = 2.0 * d.0[AMP_LIGHT_SHUN];
        let o = amp(&x, &d);
        assert_eq!((o[SOUT_CROSS], o[SOUT_HOLD]), (0.0, 1.0), "off the pane, back into the front layer");
        // in dim light it grazes the pane as any surface
        x[SIN_LIGHT] = 0.5 * d.0[AMP_LIGHT_SHUN];
        assert_eq!((amp(&x, &d)[SOUT_CROSS], amp(&x, &d)[SOUT_HOLD]), (0.5, 1.0));
        // at night on the pane: grazes, or sets off by its draw
        let mut n = amp_night_on_surface();
        n[SIN_ON_GLASS] = 1.0;
        assert_eq!((amp(&n, &d)[SOUT_HOLD], amp(&n, &d)[SOUT_CROSS]), (1.0, 0.5));
        n[SIN_CHANCE] = AMP_P_BACK + 0.5 * p_off(&d);
        assert_eq!(amp(&n, &d)[SOUT_HOLD], 0.0);
    }

    #[test]
    fn amphipod_jumps_from_coral_and_predator() {
        let d = amp_start();
        let mut x = day_on_surface();
        x[SIN_TOUCH_CORAL] = 1.0;
        (x[SIN_CORAL_X], x[SIN_CORAL_Y]) = (-1.0, 0.0);
        let o = amp(&x, &d);
        assert_eq!((o[SOUT_JUMP], o[SOUT_HOLD], o[SOUT_DIR_X], o[SOUT_DIR_Y]), (1.0, 0.0, 0.0, 0.5), "left");
        let mut y = amp_night_adrift();
        y[SIN_PREDATOR] = 1.0;
        (y[SIN_PREDATOR_X], y[SIN_PREDATOR_Y], y[SIN_PREDATOR_Z]) = (0.0, -1.0, -1.0);
        let o = amp(&y, &d);
        assert_eq!((o[SOUT_JUMP], o[SOUT_HOLD], o[SOUT_DIR_Y], o[SOUT_CROSS]), (1.0, 0.0, 0.0, 0.0), "up and back");
    }

    #[test]
    fn each_amphipod_dial_moves_its_behaviour() {
        let start = amp_start();
        let with = |k: usize, v: f32| {
            let mut d = start;
            d.0[k] = v;
            d
        };
        // night_light: dim adrift is day at the start (settles), night above it (rises)
        let mut dim = amp_night_adrift();
        (dim[SIN_LIGHT], dim[SIN_HEIGHT]) = (0.1, 0.0);
        assert_eq!(amp(&dim, &start)[SOUT_HOLD], 1.0);
        assert_eq!(amp(&dim, &with(AMP_NIGHT_LIGHT, 0.2))[SOUT_HOLD], 0.0);
        // food_half and turn_most, in dim light on a surface
        let mut fed = day_on_surface();
        (fed[SIN_LIGHT], fed[SIN_FOOD_HERE], fed[SIN_TURN]) = (0.1, 9.2e-3, 1.0);
        assert!((amp(&fed, &with(AMP_FOOD_HALF, 2.76e-2))[SOUT_SPEED] - 0.75).abs() < 1e-5, "a higher half: faster");
        assert!((angle(&amp(&fed, &with(AMP_TURN_MOST, 1.0))) - 0.5).abs() < 1e-5);
        // light_shun: a lower one sends it down in the same light
        assert_eq!(amp(&fed, &with(AMP_LIGHT_SHUN, 0.05))[SOUT_DIR_Y], 1.0);
        assert!(amp(&fed, &start)[SOUT_SPEED] < 1.0, "searching at the start");
        // swim_share: a higher one sets off on the same draw
        let night = amp_night_on_surface();
        assert_eq!(amp(&night, &start)[SOUT_HOLD], 1.0);
        assert_eq!(amp(&night, &with(AMP_SWIM_SHARE, 0.99))[SOUT_HOLD], 0.0);
        // swim_height: a lower one levels off sooner
        let mut up = amp_night_adrift();
        up[SIN_HEIGHT] = 0.1;
        assert_eq!(amp(&up, &start)[SOUT_DIR_Y], 0.0);
        assert_eq!(amp(&up, &with(AMP_SWIM_HEIGHT, 0.05))[SOUT_DIR_Y], 0.5);
        // it breeds at its body's brood_reserve (0.1 of its structure), not by a dial
        let mut full = day_on_surface();
        (full[SIN_LIGHT], full[SIN_RESERVE]) = (0.1, 0.5);
        assert_eq!(amp(&full, &start)[SOUT_BREED], 1.0, "0.5 x 0.3 is above 0.1");
        full[SIN_RESERVE] = 0.2;
        assert_eq!(amp(&full, &start)[SOUT_BREED], 0.0, "0.2 x 0.3 is below");
    }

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
        x[SIN_CHANCE] = 1.5 * TISBE_P_TURN; // (at night it lets go)
        x
    }

    fn decide(x: &[f32; S_IN], d: &Dials) -> [f32; S_OUT] {
        Rule::Tisbe.decide(x, d, &body(), &mut RuleState::default())
    }

    /// Its direction as an angle (x along the tank, y down) from outputs 0 and 1.
    fn angle(o: &[f32; S_OUT]) -> f32 {
        (2.0 * o[SOUT_DIR_Y] - 1.0).atan2(2.0 * o[SOUT_DIR_X] - 1.0)
    }

    #[test]
    fn tisbe_crawls_fast_and_straight_where_there_is_no_food() {
        let mut x = day_on_surface();
        x[SIN_HEADING] = 0.0;
        x[SIN_TURN] = 1.0;
        let o = decide(&x, &START);
        assert_eq!((o[SOUT_SPEED], o[SOUT_HOLD], o[SOUT_EAT], o[SOUT_JUMP]), (1.0, 1.0, 1.0, 0.5));
        assert!((o[SOUT_DIR_X] - 1.0).abs() < 1e-6 && (o[SOUT_DIR_Y] - 0.5).abs() < 1e-6, "right, along its heading");
    }

    #[test]
    fn tisbe_slows_and_turns_in_food() {
        let mut x = day_on_surface();
        x[SIN_HEADING] = 0.3;
        x[SIN_TURN] = 1.0;
        x[SIN_FOOD_HERE] = START.0[DIAL_FOOD_HALF];
        let o = decide(&x, &START);
        assert!((o[SOUT_SPEED] - 0.5).abs() < 1e-6, "{}", o[SOUT_SPEED]);
        assert!((angle(&o) - (0.3 + START.0[DIAL_TURN_MOST] / 2.0)).abs() < 1e-5, "{}", angle(&o));
        x[SIN_TURN] = -1.0;
        assert!((angle(&decide(&x, &START)) - (0.3 - START.0[DIAL_TURN_MOST] / 2.0)).abs() < 1e-5, "and the other way");
        x[SIN_FOOD_HERE] = 100.0 * START.0[DIAL_FOOD_HALF];
        let o = decide(&x, &START);
        assert!(o[SOUT_SPEED] < 0.01 && o.iter().all(|v| v.is_finite()), "{:?}", o);
    }

    #[test]
    fn tisbe_rises_at_night_only_to_its_height() {
        let mut night = day_on_surface();
        night[SIN_LIGHT] = 0.0;
        night[SIN_HEIGHT] = 0.1;
        let o = decide(&night, &START);
        assert_eq!((o[SOUT_HOLD], o[SOUT_DIR_X], o[SOUT_DIR_Y], o[SOUT_SPEED], o[SOUT_EAT]), (0.0, 0.5, 0.0, 0.3, 1.0));
        night[SIN_HEIGHT] = 0.2;
        let o = decide(&night, &START);
        assert_eq!((o[SOUT_HOLD], o[SOUT_SPEED], o[SOUT_JUMP]), (0.0, 0.0, 0.5), "high enough: carried");
        // between its swims it grazes on as by day, and a swim ends downwards
        night[SIN_CHANCE] = 0.5;
        assert_eq!(decide(&night, &START)[SOUT_HOLD], 1.0);
        night[SIN_TOUCH_SOLID] = 0.0;
        assert_eq!(decide(&night, &START)[SOUT_HOLD], 0.0, "still swimming");
        night[SIN_CHANCE] = 0.5 * TISBE_P_TURN;
        let o = decide(&night, &START);
        assert_eq!((o[SOUT_HOLD], o[SOUT_DIR_Y], o[SOUT_SPEED]), (1.0, 1.0, 1.0));
        night[SIN_TOUCH_SOLID] = 1.0;
        assert_eq!(decide(&night, &START)[SOUT_HOLD], 1.0, "and touching down it stays");
        // by day off a surface it swims down to settle
        let mut adrift = day_on_surface();
        adrift[SIN_TOUCH_SOLID] = 0.0;
        let o = decide(&adrift, &START);
        assert_eq!((o[SOUT_HOLD], o[SOUT_DIR_Y], o[SOUT_SPEED]), (1.0, 1.0, 1.0));
    }

    #[test]
    fn tisbe_crosses_where_the_food_is_clearly_better() {
        let half = START.0[DIAL_FOOD_HALF];
        let mut x = day_on_surface();
        x[SIN_FOOD_HERE] = half;
        assert_eq!(decide(&x, &START)[SOUT_CROSS], 0.5, "nothing better: it stays");
        // f here 0.5; in front 3 halves: f 0.75
        x[SIN_TASTE_FRONT] = 2.0 * half;
        assert_eq!(decide(&x, &START)[SOUT_CROSS], 1.0, "frontwards");
        x[SIN_TASTE_BACK] = 4.0 * half;
        assert_eq!(decide(&x, &START)[SOUT_CROSS], 0.0, "backwards, better still");
        // f 0.5 against 0.55: within the margin
        x[SIN_TASTE_FRONT] = 0.22 * half;
        x[SIN_TASTE_BACK] = -half;
        assert_eq!(decide(&x, &START)[SOUT_CROSS], 0.5, "not clearly better");
        // not off a surface, nor letting go at night
        x[SIN_TASTE_FRONT] = 4.0 * half;
        x[SIN_TOUCH_SOLID] = 0.0;
        assert_eq!(decide(&x, &START)[SOUT_CROSS], 0.5);
        x[SIN_TOUCH_SOLID] = 1.0;
        x[SIN_LIGHT] = 0.0;
        assert_eq!(decide(&x, &START)[SOUT_CROSS], 0.5);
    }

    #[test]
    fn tisbe_crosses_away_from_an_eater_in_depth() {
        let mut x = day_on_surface();
        x[SIN_PREDATOR] = 1.0;
        x[SIN_PREDATOR_Z] = -1.0;
        let o = decide(&x, &START);
        assert_eq!((o[SOUT_JUMP], o[SOUT_CROSS]), (1.0, 0.0));
        x[SIN_PREDATOR_Z] = 1.0;
        assert_eq!(decide(&x, &START)[SOUT_CROSS], 1.0);
        x[SIN_PREDATOR_Z] = 0.0;
        assert_eq!(decide(&x, &START)[SOUT_CROSS], 0.5, "in its own layer: only the jump");
    }

    #[test]
    fn tisbe_jumps_away_from_an_animal_that_eats_it() {
        let mut x = day_on_surface();
        x[SIN_PREDATOR] = 1.0;
        (x[SIN_PREDATOR_X], x[SIN_PREDATOR_Y]) = (0.0, -1.0);
        let o = decide(&x, &START);
        assert_eq!((o[SOUT_JUMP], o[SOUT_HOLD], o[SOUT_DIR_X], o[SOUT_DIR_Y]), (1.0, 0.0, 0.5, 0.0), "up, away");
        x[SIN_LIGHT] = 0.0;
        assert_eq!(decide(&x, &START)[SOUT_JUMP], 1.0, "at night as by day");
        // a coral it touches comes first: it is held already
        x[SIN_TOUCH_CORAL] = 1.0;
        (x[SIN_CORAL_X], x[SIN_CORAL_Y]) = (1.0, 0.0);
        assert_eq!(decide(&x, &START)[SOUT_DIR_X], 1.0);
    }

    #[test]
    fn tisbe_jumps_away_from_a_coral() {
        let mut x = day_on_surface();
        x[SIN_TOUCH_CORAL] = 1.0;
        (x[SIN_CORAL_X], x[SIN_CORAL_Y]) = (-1.0, 0.0);
        let o = decide(&x, &START);
        assert_eq!((o[SOUT_JUMP], o[SOUT_HOLD], o[SOUT_DIR_X], o[SOUT_DIR_Y]), (1.0, 0.0, 0.0, 0.5), "left");
        (x[SIN_CORAL_X], x[SIN_CORAL_Y]) = (0.0, -1.0);
        let o = decide(&x, &START);
        assert_eq!((o[SOUT_JUMP], o[SOUT_DIR_X], o[SOUT_DIR_Y]), (1.0, 0.5, 0.0), "up");
        // at night as by day
        x[SIN_LIGHT] = 0.0;
        assert_eq!(decide(&x, &START)[SOUT_JUMP], 1.0);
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
        let mut fed = day_on_surface();
        fed[SIN_FOOD_HERE] = 9.2e-3;
        fed[SIN_TURN] = 1.0;
        assert!(
            (decide(&fed, &with(DIAL_FOOD_HALF, 2.76e-2))[SOUT_SPEED] - 0.75).abs() < 1e-5,
            "a higher half: faster"
        );
        assert!((angle(&decide(&fed, &with(DIAL_TURN_MOST, 1.0))) - 0.5).abs() < 1e-5, "half of the most at the half");
        let mut night = day_on_surface();
        night[SIN_LIGHT] = 0.0;
        night[SIN_HEIGHT] = 0.1;
        assert_eq!(decide(&night, &with(DIAL_RISE_SPEED, 0.8))[SOUT_SPEED], 0.8);
        assert_eq!(decide(&night, &with(DIAL_RISE_HEIGHT, 0.05))[SOUT_SPEED], 0.0, "a lower height: stops sooner");
        let mut full = day_on_surface();
        full[SIN_RESERVE] = 0.59;
        assert_eq!(decide(&full, &with(DIAL_BREED_RESERVE, 0.5))[SOUT_BREED], 0.0, "a higher threshold: no brood yet");
    }

    fn worm() -> crate::animal::species::AnimalDef {
        built_in_animals().into_iter().find(|d| d.name == "capitella").expect("the bristle worm is built in")
    }

    fn worm_decide(x: &[f32; S_IN], d: &Dials) -> [f32; S_OUT] {
        Rule::Capitella.decide(x, d, &worm().body, &mut RuleState::default())
    }

    /// A worm outside at night on a surface with no food around it.
    fn worm_night() -> [f32; S_IN] {
        let mut x = day_on_surface();
        x[SIN_LIGHT] = 0.0;
        x
    }

    #[test]
    fn capitella_crawls_slowly_and_turns_in_food() {
        let d = starting_dials(&worm().dials);
        let mut x = worm_night();
        x[SIN_TURN] = 1.0;
        let o = worm_decide(&x, &d);
        assert_eq!((o[SOUT_HOLD], o[SOUT_SPEED], o[SOUT_EAT]), (1.0, 1.0, 1.0), "fast and straight without food");
        assert!(angle(&o).abs() < 1e-5);
        x[SIN_FOOD_HERE] = d.0[CAP_FOOD_HALF];
        let o = worm_decide(&x, &d);
        assert!((o[SOUT_SPEED] - 0.5).abs() < 1e-5, "half speed at the half");
        assert!((angle(&o) - 0.5 * d.0[CAP_TURN_MOST]).abs() < 1e-5, "half its most turn");
    }

    #[test]
    fn capitella_turns_down_from_light() {
        let d = starting_dials(&worm().dials);
        let mut x = worm_night();
        x[SIN_LIGHT] = d.0[CAP_LIGHT_SHUN] + 0.1;
        x[SIN_FOOD_HERE] = 1.0;
        let o = worm_decide(&x, &d);
        assert_eq!((o[SOUT_HOLD], o[SOUT_DIR_X], o[SOUT_DIR_Y], o[SOUT_SPEED]), (1.0, 0.5, 1.0, 1.0));
    }

    #[test]
    fn capitella_never_swims_up() {
        let d = starting_dials(&worm().dials);
        let mut off = worm_night();
        off[SIN_TOUCH_SOLID] = 0.0;
        let o = worm_decide(&off, &d);
        assert_eq!((o[SOUT_HOLD], o[SOUT_SPEED], o[SOUT_JUMP]), (0.0, 0.0, 0.5), "off every surface it lets go and sinks");
        let mut coral = worm_night();
        coral[SIN_TOUCH_CORAL] = 1.0;
        (coral[SIN_CORAL_X], coral[SIN_CORAL_Y]) = (1.0, 0.0);
        let o = worm_decide(&coral, &d);
        assert_eq!((o[SOUT_HOLD], o[SOUT_JUMP], o[SOUT_DIR_X], o[SOUT_SPEED]), (1.0, 0.5, 1.0, 1.0), "it crawls away");
        assert_eq!(worm().body.speed_swim, 0.0);
    }

    #[test]
    fn each_capitella_dial_moves_its_behaviour() {
        let start = starting_dials(&worm().dials);
        let with = |k: usize, v: f32| {
            let mut d = start;
            d.0[k] = v;
            d
        };
        let mut fed = worm_night();
        fed[SIN_FOOD_HERE] = start.0[CAP_FOOD_HALF];
        fed[SIN_TURN] = 1.0;
        let base = worm_decide(&fed, &start);
        assert!(worm_decide(&fed, &with(CAP_FOOD_HALF, 3.0 * start.0[CAP_FOOD_HALF]))[SOUT_SPEED] > base[SOUT_SPEED]);
        assert!(angle(&worm_decide(&fed, &with(CAP_TURN_MOST, 0.2))) < angle(&base));
        let mut lit = worm_night();
        lit[SIN_LIGHT] = 0.5;
        assert_eq!(worm_decide(&lit, &with(CAP_LIGHT_SHUN, 0.4))[SOUT_DIR_Y], 1.0, "above its shun: down");
        assert!(worm_decide(&lit, &with(CAP_LIGHT_SHUN, 0.6))[SOUT_DIR_Y] < 1.0, "below: it searches");
        let mut full = worm_night();
        full[SIN_RESERVE] = 0.9;
        let at = 0.9 * worm().body.reserve_max as f32;
        assert_eq!(worm_decide(&full, &with(CAP_BREED_RESERVE, at - 0.01))[SOUT_BREED], 1.0);
        assert_eq!(worm_decide(&full, &with(CAP_BREED_RESERVE, at + 0.01))[SOUT_BREED], 0.0);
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

    fn trochus(x: &mut [f32; S_IN], state: &mut RuleState) -> [f32; S_OUT] {
        let def = built_in_animals().remove(1);
        Rule::Trochus.decide(x, &starting_dials(&def.dials), &def.body, state)
    }

    #[test]
    fn trochus_holds_eats_and_grazes_slowly_in_food_and_by_day() {
        let (mut x, mut state) = ([0.0; S_IN], RuleState::default());
        let o = trochus(&mut x, &mut state);
        assert_eq!((o[SOUT_HOLD], o[SOUT_EAT], o[SOUT_JUMP], o[SOUT_BREED], o[SOUT_SPEED]), (1.0, 1.0, 0.0, 0.0, 1.0));
        x[SIN_LIGHT] = 1.0;
        assert_eq!(trochus(&mut x, &mut state)[SOUT_SPEED], 0.65);
        x[SIN_FOOD_HERE] = 0.5;
        assert!((trochus(&mut x, &mut state)[SOUT_SPEED] - 0.325).abs() < 1e-6);
        x[SIN_LIGHT] = 0.0;
        assert!((trochus(&mut x, &mut state)[SOUT_SPEED] - 0.5).abs() < 1e-6);
        x[SIN_FOOD_HERE] = 1.0e6;
        assert_eq!(trochus(&mut x, &mut state)[SOUT_SPEED], 0.2);
    }

    #[test]
    fn trochus_follows_taste_heading_and_a_right_turn_when_blocked() {
        let (mut x, mut state) = ([0.0; S_IN], RuleState::default());
        (x[SIN_HEADING_X], x[SIN_HEADING_Y]) = (0.6, -0.8);
        let o = trochus(&mut x, &mut state);
        assert!((o[SOUT_DIR_X] - 0.8).abs() < 1e-6 && (o[SOUT_DIR_Y] - 0.1).abs() < 1e-6);
        x[SIN_TASTE_DOWN] = 0.3;
        let o = trochus(&mut x, &mut state);
        assert_eq!((o[SOUT_DIR_X], o[SOUT_DIR_Y]), (0.5, 1.0), "down the taste gradient");
        x[SIN_TASTE_DOWN] = 0.0;
        x[SIN_BLOCKED] = 1.0;
        let o = trochus(&mut x, &mut state);
        assert!((o[SOUT_DIR_X] - 0.9).abs() < 1e-6 && (o[SOUT_DIR_Y] - 0.8).abs() < 1e-6);
        assert_eq!((o[SOUT_HOLD], state.blocked_steps), (1.0, 1), "one blockage turns, not drops");
    }

    #[test]
    fn trochus_drops_only_after_a_persistent_blockage() {
        let (mut x, mut state) = ([0.0; S_IN], RuleState::default());
        x[SIN_BLOCKED] = 1.0;
        state.blocked_steps = 10;
        assert_eq!(trochus(&mut x, &mut state)[SOUT_HOLD], 1.0);
        assert_eq!(state.blocked_steps, 11);
        let o = trochus(&mut x, &mut state);
        assert_eq!((o[SOUT_HOLD], o[SOUT_SPEED], o[SOUT_CROSS], state.blocked_steps), (0.0, 0.0, 0.5, 0));
        x[SIN_BLOCKED] = 0.0;
        state.blocked_steps = 8;
        trochus(&mut x, &mut state);
        assert_eq!(state.blocked_steps, 0);
    }

    #[test]
    fn trochus_crosses_towards_a_clear_depth_advantage_and_leaves_bare_hungry_glass() {
        let (mut x, mut state) = ([0.0; S_IN], RuleState::default());
        assert_eq!(trochus(&mut x, &mut state)[SOUT_CROSS], 0.5);
        x[SIN_TASTE_FRONT] = 0.1001;
        assert_eq!(trochus(&mut x, &mut state)[SOUT_CROSS], 1.0);
        x[SIN_TASTE_FRONT] = 0.0;
        x[SIN_TASTE_BACK] = 0.1001;
        assert_eq!(trochus(&mut x, &mut state)[SOUT_CROSS], 0.0);
        x[SIN_TASTE_BACK] = 0.0;
        x[SIN_ON_GLASS] = 1.0;
        x[SIN_SINCE_MEAL] = 7.0f32.ln();
        assert_eq!(trochus(&mut x, &mut state)[SOUT_CROSS], 0.0);
        x[SIN_FOOD_HERE] = 0.02;
        assert_eq!(trochus(&mut x, &mut state)[SOUT_CROSS], 0.5);
        x[SIN_FOOD_HERE] = 0.0;
        x[SIN_SINCE_MEAL] = 6.0f32.ln();
        assert_eq!(trochus(&mut x, &mut state)[SOUT_CROSS], 0.5);
    }

    #[test]
    fn trochus_leaves_the_surface_and_rests_when_harmed() {
        let (mut x, mut state) = ([0.0; S_IN], RuleState::default());
        x[SIN_AT_WATER_SURFACE] = 1.0;
        let o = trochus(&mut x, &mut state);
        assert_eq!((o[SOUT_DIR_X], o[SOUT_DIR_Y]), (0.5, 1.0));
        x[SIN_HARM] = 0.1;
        x[SIN_TASTE_FRONT] = 1.0;
        let o = trochus(&mut x, &mut state);
        assert_eq!((o[SOUT_SPEED], o[SOUT_HOLD], o[SOUT_CROSS]), (0.0, 1.0, 0.5));
    }

    #[test]
    fn trochus_requests_spawning_only_for_a_dark_rested_adult_under_a_dim_moon() {
        let (mut x, mut state) = ([0.0; S_IN], RuleState::default());
        x[SIN_STAGE] = 1.0;
        x[SIN_RESERVE] = 0.74;
        assert_eq!(trochus(&mut x, &mut state)[SOUT_BREED], 1.0);
        for (stage, reserve, light, moon) in [(0.0, 0.74, 0.0, 0.0), (1.0, 0.70, 0.0, 0.0), (1.0, 0.74, 0.05, 0.0), (1.0, 0.74, 0.0, 0.0501)] {
            (x[SIN_STAGE], x[SIN_RESERVE], x[SIN_LIGHT], x[SIN_MOON_LIT]) = (stage, reserve, light, moon);
            assert_eq!(trochus(&mut x, &mut state)[SOUT_BREED], 0.0);
        }
    }

    #[test]
    fn trochus_decisions_and_state_are_deterministic() {
        let mut x = [0.0; S_IN];
        x[SIN_BLOCKED] = 1.0;
        let (mut a, mut b) = (RuleState { blocked_steps: 4 }, RuleState { blocked_steps: 4 });
        assert_eq!(trochus(&mut x, &mut a), trochus(&mut x, &mut b));
        assert_eq!(a, b);
    }

    #[test]
    fn trochus_rule_prefers_richer_depth_direction_and_leaves_near_bare_glass() {
        let (mut x, mut state) = ([0.0; S_IN], RuleState::default());
        x[SIN_TASTE_FRONT] = 0.2;
        x[SIN_TASTE_BACK] = 0.8; // backward is much richer than frontward
        let o = trochus(&mut x, &mut state);
        assert_eq!(o[SOUT_CROSS], 0.0, "should cross toward richer backward food, got {}", o[SOUT_CROSS]);

        let (mut g, mut st2) = ([0.0; S_IN], RuleState::default());
        g[SIN_ON_GLASS] = 1.0;
        g[SIN_FOOD_HERE] = 0.002; // near-bare glass (not exact 0.0)
        g[SIN_SINCE_MEAL] = 8.0f32.ln(); // 7 hours since meal (> 6 h)
        let og = trochus(&mut g, &mut st2);
        assert_eq!(og[SOUT_CROSS], 0.0, "should leave near-bare glass after 6h without meal");
    }
}
