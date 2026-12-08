//! The run-in's rule: when a new tank counts as run in, and when its run-in has failed.
//!
//! It is the stage 1 gate's rule (`docs/gates-stage1.md`, "What the run-in gate checks")
//! without its dose test: run in on the first day, not before `min_days`, on which the daily
//! means of ammonia and nitrite have been below their limits for `need_clear_days` days
//! running; failed at the end of day `max_days` without that.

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
}

impl Rule {
    /// Not before day 30, not after day 56, five clear days, ammonia below 3 and nitrite below
    /// 1 µmol/L (what a hobby test kit detects).
    pub const STANDARD: Rule = Rule {
        steps_per_day: STEPS_PER_DAY,
        min_days: 30,
        max_days: 56,
        need_clear_days: 5,
        tan_limit: 0.003,
        no2_limit: 0.001,
    };
}

/// What the end of a day means for the run-in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    GoOn,
    RunIn,
    Failed,
}

/// The day `day` (1 is the first) has ended with these daily means, mol/m³.
pub fn day_ended(rule: &Rule, state: &mut RunInState, day: u32, mean_tan: f64, mean_no2: f64) -> Verdict {
    // NaN compares false, so a reading that is no number is not clear
    if mean_tan < rule.tan_limit && mean_no2 < rule.no2_limit {
        state.clear_days += 1;
    } else {
        state.clear_days = 0;
    }
    if state.clear_days >= rule.need_clear_days && day >= rule.min_days {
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
        RunInState { started_step: 0, clear_days: 0, failed: false }
    }

    /// The verdicts of days 1 to `days.len()` with these readings.
    fn run(days: &[(f64, f64)]) -> (Vec<Verdict>, RunInState) {
        let mut state = fresh();
        let verdicts =
            days.iter().enumerate().map(|(i, (t, n))| day_ended(&Rule::STANDARD, &mut state, i as u32 + 1, *t, *n));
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
        assert_eq!(day_ended(&Rule::STANDARD, &mut state, 20, f64::NAN, 0.0), Verdict::GoOn);
        assert_eq!(state.clear_days, 0);
        // at the limit is not below it
        state.clear_days = 4;
        assert_eq!(day_ended(&Rule::STANDARD, &mut state, 20, 0.003, 0.0), Verdict::GoOn);
        assert_eq!(state.clear_days, 0);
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
