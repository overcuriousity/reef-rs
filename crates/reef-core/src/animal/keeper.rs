//! The person at the glass (design 2026-12-27-stage4-royal-gramma-design.md, section 6): where a key
//! holder stands, and what a fish makes of the sight. Pure functions: no `World`.
//!
//! A fish is shy of the person at first and gets used to them sight by sight; and it learns how often
//! food follows the sight. Nothing tells it either: a person who never feeds stays someone who
//! means nothing.

use serde::{Deserialize, Serialize};

/// How long a person counts as standing there after the last word of them, steps (author's call: a
/// minute; the page sends word more often while the pointer moves).
pub const STAYS_STEPS: u64 = 6;
/// How long after the sight food still belongs to it, s: cod tie a light to food a minute later, and at two
/// minutes only some do (Nilsson et al. 2008, Animal Cognition).
const TRACE_S: f64 = 60.0;
/// The share of the way to certainty that one visit with food moves what a fish expects of the next:
/// after six it waits for food (`gramma::SEED_EXPECT`). Cod needed five to eight pairings (the same paper).
const LEARN: f32 = 0.06;
/// The share of it that a visit without food takes (author's call: slower than learning, as what
/// is only sometimes rewarded lasts; a person who feeds at one visit of ten is still worth a quarter).
const UNLEARN: f32 = 0.02;
/// What is left of its shyness after each visit it saw, and again after one with food (author's
/// call from owners' reports: a new gramma hides from who walks by for some days to three weeks).
const CALMS: f32 = 0.9;
/// How shy a hand in the water leaves it at least (author's call).
const HAND: f32 = 0.5;

/// Where a person stands: the fine cell of the front glass they are before, and the last step they
/// count as there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keeper {
    pub x: u16,
    pub y: u16,
    pub until: u64,
}

/// One visit as a fish sees it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Visit {
    /// Where it saw the person last, fine cells, and how long ago, s.
    pub x: f32,
    pub y: f32,
    pub since_s: f64,
    /// Whether food came.
    pub fed: bool,
}

/// What a fish knows of the person at the glass. Format 30.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeeperMemory {
    /// How surely it expects food when it sees them, 0 to 1.
    pub trust: f32,
    /// The chance that the sight of them sends it to its hole, 0 to 1.
    pub shy: f32,
    pub visit: Option<Visit>,
}

impl Default for KeeperMemory {
    fn default() -> Self {
        KeeperMemory { trust: 0.0, shy: 1.0, visit: None }
    }
}

impl KeeperMemory {
    /// Another `dt_s` seconds: the fish sees the person before `seen`, or not, and new food comes into its sight
    /// or not. Whether the sight startles it, with `luck` from 0 to 1.
    pub fn pass(&mut self, seen: Option<(f32, f32)>, new_food: bool, luck: f64, dt_s: f64) -> bool {
        let mut startled = false;
        if let Some((x, y)) = seen {
            startled = self.visit.is_none() && luck < f64::from(self.shy);
            if self.visit.is_none() {
                self.shy *= CALMS;
            }
            let fed = self.visit.is_some_and(|v| v.fed);
            self.visit = Some(Visit { x, y, since_s: 0.0, fed });
        } else if let Some(v) = &mut self.visit {
            v.since_s += dt_s;
        }
        if let Some(v) = &mut self.visit {
            if new_food && !v.fed && v.since_s <= TRACE_S {
                v.fed = true;
                self.trust += LEARN * (1.0 - self.trust);
                self.shy *= CALMS;
            }
            if v.since_s > TRACE_S {
                if !v.fed {
                    self.trust *= 1.0 - UNLEARN;
                }
                self.visit = None;
            }
        }
        startled
    }

    /// A hand came into the water.
    pub fn hand(&mut self) {
        self.shy = self.shy.max(HAND);
    }

    /// Where it expects food for the sight of the person, and how surely; `None` with nobody there.
    pub fn expects(&self) -> Option<((f32, f32), f32)> {
        self.visit.filter(|_| self.trust > 0.0).map(|v| ((v.x, v.y), self.trust))
    }

    /// Whether its numbers are in their range.
    pub fn check(&self) -> Result<(), String> {
        let visit = self.visit.is_none_or(|v| v.x.is_finite() && v.y.is_finite() && v.since_s.is_finite() && v.since_s >= 0.0);
        if !visit || !(0.0..=1.0).contains(&self.trust) || !(0.0..=1.0).contains(&self.shy) {
            return Err("what a fish knows of the person at the glass is out of range".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One visit of a minute, with food after `food` steps, and the time until it is over.
    fn visit(m: &mut KeeperMemory, food: Option<usize>) {
        for i in 0..14 {
            m.pass((i < 6).then_some((50.0, 20.0)), Some(i) == food, 1.0, 10.0);
        }
        assert!(m.visit.is_none());
    }

    #[test]
    fn six_visits_with_food_make_it_wait_and_five_do_not() {
        let mut m = KeeperMemory::default();
        (0..5).for_each(|_| visit(&mut m, Some(3)));
        assert!(m.trust < crate::animal::gramma::SEED_EXPECT, "{}", m.trust);
        visit(&mut m, Some(3));
        assert!(m.trust > crate::animal::gramma::SEED_EXPECT, "{}", m.trust);
    }

    #[test]
    fn food_counts_up_to_a_minute_after_the_sight_and_once_a_visit() {
        let mut m = KeeperMemory::default();
        visit(&mut m, Some(11));
        assert_eq!(m.trust, LEARN);
        let mut late = KeeperMemory::default();
        visit(&mut late, Some(13));
        assert_eq!(late.trust, 0.0);
        let mut twice = KeeperMemory::default();
        (0..6).for_each(|_| _ = twice.pass(Some((1.0, 1.0)), true, 1.0, 10.0));
        assert_eq!(twice.trust, LEARN);
    }

    #[test]
    fn who_never_feeds_stays_nobody_and_who_stops_is_slowly_forgotten() {
        let mut m = KeeperMemory::default();
        (0..50).for_each(|_| visit(&mut m, None));
        assert_eq!((m.trust, m.expects()), (0.0, None));
        m.trust = 0.8;
        (0..20).for_each(|_| visit(&mut m, None));
        assert!(m.trust > 0.5 && m.trust < 0.6, "{}", m.trust);
    }

    #[test]
    fn it_is_startled_once_a_visit_and_gets_used_to_them() {
        let mut m = KeeperMemory::default();
        assert!(m.pass(Some((1.0, 1.0)), false, 0.5, 10.0), "a new fish always is");
        assert!(!m.pass(Some((1.0, 1.0)), false, 0.5, 10.0), "not again at the same visit");
        m.visit = None;
        (0..9).for_each(|_| visit(&mut m, None));
        assert!(m.shy < 0.36 && !m.pass(Some((1.0, 1.0)), false, 0.5, 10.0), "{}", m.shy);
        m.hand();
        assert_eq!(m.shy, HAND);
    }
}
