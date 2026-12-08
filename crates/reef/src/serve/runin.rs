//! The run-in's rule: when a new tank counts as run in, and when its run-in has failed.
//!
//! It is the stage 1 gate's rule (`reef-core/tests/gates.rs`, `gate_run_in`; master spec, section 8)
//! without its dose test, and with the algae: run in on the first day, not before `min_days`,
//! on which the daily means of ammonia and nitrite have been below their limits for
//! `need_clear_days` days running and the diatoms' brown film on the rock faces has passed its
//! bloom, down to `bloom_fall` of the most it held (owner, 2026-12-08: the run-in ends only
//! after the algae phase); failed at the end of day `max_days` without that.

use reef_core::config::STEPS_PER_DAY;

use super::lifecycle::RunInState;

/// The rule's numbers. A day's length is one of them so that tests can use short days.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    pub steps_per_day: u64,
    pub min_days: u32,
    pub max_days: u32,
    pub need_clear_days: u32,
    /// mol/m³.
    pub tan_limit: f64,
    /// mol/m³.
    pub no2_limit: f64,
    /// The share of its peak the brown film on the rock faces must have fallen to; infinite
    /// for no condition on the film.
    pub bloom_fall: f64,
}

impl Rule {
    /// Not before day 30, not after day 56, five clear days, ammonia below 3 and nitrite below
    /// 1 µmol/L (what a hobby test kit detects), and the brown film at half its peak or less:
    /// the diatom bloom of a new tank has visibly passed (in the reference tank, seed 7, its
    /// peak of 562 mg C/m² on day 17 is halved on day 30; changelog 2026-12-08).
    pub const STANDARD: Rule = Rule {
        steps_per_day: STEPS_PER_DAY,
        min_days: 30,
        max_days: 56,
        need_clear_days: 5,
        tan_limit: 0.003,
        no2_limit: 0.001,
        bloom_fall: 0.5,
    };
}

/// What the end of a day means for the run-in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    GoOn,
    RunIn,
    Failed,
}

/// Whether the brown film's bloom has passed: at most `bloom_fall` of its peak (a film that
/// never grew has nothing to pass).
pub fn bloom_passed(rule: &Rule, state: &RunInState) -> bool {
    state.brown_peak <= 0.0 || state.brown <= rule.bloom_fall * state.brown_peak
}

/// The day `day` (1 is the first) has ended with these daily means, mol/m³, and the brown film
/// on the rock faces at its end, mg C/m² (`World::face_film_mg_m2`).
pub fn day_ended(rule: &Rule, state: &mut RunInState, day: u32, mean_tan: f64, mean_no2: f64, brown: f64) -> Verdict {
    if brown.is_finite() {
        state.brown = brown;
        state.brown_peak = state.brown_peak.max(brown);
    }
    // NaN compares false, so a reading that is no number is not clear
    if mean_tan < rule.tan_limit && mean_no2 < rule.no2_limit {
        state.clear_days += 1;
    } else {
        state.clear_days = 0;
    }
    if state.clear_days >= rule.need_clear_days && day >= rule.min_days && bloom_passed(rule, state) {
        Verdict::RunIn
    } else if day >= rule.max_days {
        state.failed = true;
        Verdict::Failed
    } else {
        Verdict::GoOn
    }
}

/// A running mean of a day's readings: `add` every step, `take` at the day's end.
#[derive(Clone, Copy, Debug, Default)]
pub struct DayMean {
    tan: f64,
    no2: f64,
    n: u64,
}

impl DayMean {
    pub fn new() -> DayMean {
        DayMean::default()
    }

    pub fn add(&mut self, tan: f64, no2: f64) {
        self.tan += tan;
        self.no2 += no2;
        self.n += 1;
    }

    /// The day's means of ammonia and nitrite, and a fresh start; NaN for a day without readings.
    pub fn take(&mut self) -> (f64, f64) {
        let n = self.n as f64;
        let means = (self.tan / n, self.no2 / n);
        *self = DayMean::default();
        means
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEAR: (f64, f64) = (0.001, 0.0005);
    const DIRTY: (f64, f64) = (0.001, 0.0011);

    fn fresh() -> RunInState {
        RunInState { started_step: 0, clear_days: 0, failed: false, brown: 0.0, brown_peak: 0.0 }
    }

    /// The verdicts of days 1 to `days.len()` with these readings.
    fn run(days: &[(f64, f64)]) -> (Vec<Verdict>, RunInState) {
        let mut state = fresh();
        let verdicts = days
            .iter()
            .enumerate()
            .map(|(i, (t, n))| day_ended(&Rule::STANDARD, &mut state, i as u32 + 1, *t, *n, 0.0));
        (verdicts.collect(), state)
    }

    #[test]
    fn standard_rule_needs_thirty_days() {
        let (v, _) = run(&[CLEAR; 30]);
        assert!(v[..29].iter().all(|x| *x == Verdict::GoOn), "five clear days before day 30 wait: {v:?}");
        assert_eq!(v[29], Verdict::RunIn);
    }

    #[test]
    fn a_dirty_day_starts_the_count_again() {
        let mut days = vec![CLEAR; 33];
        days[27] = DIRTY;
        let (v, state) = run(&days);
        assert!(v[..32].iter().all(|x| *x == Verdict::GoOn), "{v:?}");
        assert_eq!(v[32], Verdict::RunIn);
        assert_eq!(state.clear_days, 5);
    }

    #[test]
    fn day_56_without_five_clear_days_fails() {
        let (v, state) = run(&[DIRTY; 56]);
        assert_eq!((v[54], v[55]), (Verdict::GoOn, Verdict::Failed));
        assert!(state.failed);
    }

    #[test]
    fn clear_on_day_56_is_run_in() {
        let mut days = vec![DIRTY; 56];
        for d in &mut days[51..] {
            *d = CLEAR;
        }
        let (v, state) = run(&days);
        assert_eq!(v[55], Verdict::RunIn);
        assert!(!state.failed);
    }

    #[test]
    fn a_reading_that_is_no_number_is_not_clear() {
        let mut state = fresh();
        state.clear_days = 4;
        assert_eq!(day_ended(&Rule::STANDARD, &mut state, 20, f64::NAN, 0.0, 0.0), Verdict::GoOn);
        assert_eq!(state.clear_days, 0);
        // at the limit is not below it
        state.clear_days = 4;
        assert_eq!(day_ended(&Rule::STANDARD, &mut state, 20, 0.003, 0.0, 0.0), Verdict::GoOn);
        assert_eq!(state.clear_days, 0);
    }

    #[test]
    fn the_run_in_waits_for_the_diatom_bloom_to_pass() {
        // clear water from the start; the film rises to 500 by day 17, then falls by 20 a day
        let film = |day: u32| if day <= 17 { 500.0 * day as f64 / 17.0 } else { 500.0 - 20.0 * (day - 17) as f64 };
        let mut state = fresh();
        let verdicts: Vec<Verdict> =
            (1..=40).map(|d| day_ended(&Rule::STANDARD, &mut state, d, CLEAR.0, CLEAR.1, film(d))).collect();
        // half of 500 is reached on day 17 + 250 / 20 = 29.5, so on day 30, the earliest day too
        assert!(verdicts[..29].iter().all(|v| *v == Verdict::GoOn), "{verdicts:?}");
        assert_eq!(verdicts[29], Verdict::RunIn);
        assert_eq!(state.brown_peak, 500.0);
        // a bloom that is still at its height on day 30 holds the run-in back
        let mut state = fresh();
        let late = |day: u32| if day <= 30 { 10.0 * day as f64 } else { 300.0 - 30.0 * (day - 30) as f64 };
        let verdicts: Vec<Verdict> =
            (1..=40).map(|d| day_ended(&Rule::STANDARD, &mut state, d, CLEAR.0, CLEAR.1, late(d))).collect();
        assert!(verdicts[..34].iter().all(|v| *v == Verdict::GoOn), "{verdicts:?}");
        assert_eq!(verdicts[34], Verdict::RunIn, "300 halved on day 35");
        // and one that never passes fails on day 56
        let mut state = fresh();
        let v = (1..=56).map(|d| day_ended(&Rule::STANDARD, &mut state, d, CLEAR.0, CLEAR.1, 10.0 * d as f64)).last();
        assert_eq!(v, Some(Verdict::Failed));
    }

    #[test]
    fn the_days_mean_is_the_mean_of_its_steps() {
        let mut mean = DayMean::new();
        mean.add(1.0, 3.0);
        mean.add(3.0, 5.0);
        assert_eq!(mean.take(), (2.0, 4.0));
        let (t, n) = mean.take();
        assert!(t.is_nan() && n.is_nan());
    }
}
