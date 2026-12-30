//! The keeper's advice: how much to feed, whether a water change is due and how much of the
//! water it should replace. Computed from the tank as it stands and its measurement log; the
//! page only shows it.
//!
//! The limits are the server's own parameters (`params/advice.toml`, `{ value, unit, source }`
//! like the simulation's), built into the binary and not saved with tanks: the simulation never
//! reads them.

use std::path::Path;
use std::sync::OnceLock;

use reef_core::World;
use reef_core::config::{DT_S, STEPS_PER_DAY};
use reef_core::fields::Field;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const DAY_S: f64 = 86_400.0;

/// The advice's parameters. Concentrations in mol/m³, as the wire has them.
#[derive(Clone, Debug, PartialEq)]
pub struct AdviceParams {
    pub no3_limit: f64,
    pub po4_limit: f64,
    pub tan_limit: f64,
    pub no2_limit: f64,
    /// The share of its limit a suggested change brings the worst reading back to.
    pub target_share: f64,
    /// The least and the largest share of the open water a suggested change replaces.
    pub min_change: f64,
    pub max_change: f64,
    /// Tank days over which a reading's trend is taken.
    pub trend_days: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    limits: RawLimits,
    change: RawChange,
    trend: RawTrend,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLimits {
    no3: f64,
    po4: f64,
    tan: f64,
    no2: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawChange {
    target_share: f64,
    min: f64,
    max: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTrend {
    days: u64,
}

impl AdviceParams {
    /// The parameters built into the program.
    pub fn builtin() -> &'static AdviceParams {
        static BUILTIN: OnceLock<AdviceParams> = OnceLock::new();
        BUILTIN.get_or_init(|| {
            AdviceParams::from_toml(include_str!("../../params/advice.toml"))
                .expect("the built-in advice file is valid")
        })
    }

    /// Parameters from the text of an advice file: every entry annotated, no key missing or
    /// unknown, and every value in its range.
    pub fn from_toml(s: &str) -> Result<AdviceParams, String> {
        let table: toml::Table = s.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let plain = reef_core::params::strip_annotations(&toml::Value::Table(table), "")?;
        let raw: Raw = plain.try_into().map_err(|e: toml::de::Error| e.to_string())?;
        let p = AdviceParams {
            no3_limit: raw.limits.no3,
            po4_limit: raw.limits.po4,
            tan_limit: raw.limits.tan,
            no2_limit: raw.limits.no2,
            target_share: raw.change.target_share,
            min_change: raw.change.min,
            max_change: raw.change.max,
            trend_days: raw.trend.days,
        };
        for (name, v) in [
            ("limits.no3", p.no3_limit),
            ("limits.po4", p.po4_limit),
            ("limits.tan", p.tan_limit),
            ("limits.no2", p.no2_limit),
        ] {
            if !(v.is_finite() && v > 0.0) {
                return Err(format!("{name} must be above 0, not {v}"));
            }
        }
        if !(p.target_share > 0.0 && p.target_share < 1.0) {
            return Err(format!("change.target_share must lie between 0 and 1, not {}", p.target_share));
        }
        if !(p.min_change > 0.0 && p.min_change <= p.max_change && p.max_change <= 0.5) {
            return Err(format!(
                "change.min ({}) and change.max ({}) must satisfy 0 < min <= max <= 0.5",
                p.min_change, p.max_change
            ));
        }
        if p.trend_days == 0 {
            return Err("trend.days must be at least 1".into());
        }
        Ok(p)
    }
}

/// The readings advice watches, in this order.
pub const WATCHED: [Field; 4] = [Field::No3, Field::Po4, Field::Tan, Field::No2];

/// A watched reading against its limit. Concentrations in mol/m³; the trend in mol/m³ per
/// tank day.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Reading {
    /// `Field::name()`: "No3", "Po4", "Tan", "No2".
    pub field: &'static str,
    /// None for what is no finite number.
    pub now: Option<f64>,
    pub limit: f64,
    pub over: bool,
    pub trend_per_day: Option<f64>,
}

impl AdviceParams {
    /// The limit of a watched field.
    pub fn limit(&self, field: Field) -> f64 {
        match field {
            Field::No3 => self.no3_limit,
            Field::Po4 => self.po4_limit,
            Field::Tan => self.tan_limit,
            Field::No2 => self.no2_limit,
            other => unreachable!("{} is not watched", other.name()),
        }
    }
}

/// The least-squares slope of `points` (step, value), per tank day; None with fewer than two
/// points or no spread in time.
pub fn slope_per_day(points: &[(u64, f64)]) -> Option<f64> {
    if points.len() < 2 {
        return None;
    }
    let n = points.len() as f64;
    let x = |step: u64| step as f64 / STEPS_PER_DAY as f64;
    let mx = points.iter().map(|&(s, _)| x(s)).sum::<f64>() / n;
    let my = points.iter().map(|&(_, v)| v).sum::<f64>() / n;
    let sxx: f64 = points.iter().map(|&(s, _)| (x(s) - mx).powi(2)).sum();
    if sxx <= 0.0 {
        return None;
    }
    let sxy: f64 = points.iter().map(|&(s, v)| (x(s) - mx) * (v - my)).sum();
    let slope = sxy / sxx;
    slope.is_finite().then_some(slope)
}

/// The trend of each `WATCHED` reading over the last `days` tank days up to `current_step`, from
/// the chem rows of the measurement log in `log_dir`, in one pass. Missing day files are
/// skipped; rows after `current_step` belong to a timeline that no longer holds.
pub fn trends(log_dir: &Path, current_step: u64, days: u64) -> Result<[Option<f64>; 4], String> {
    let from_step = current_step.saturating_sub(days * STEPS_PER_DAY);
    let mut points: [Vec<(u64, f64)>; 4] = Default::default();
    crate::serve::inspect::chem_rows(log_dir, from_step / STEPS_PER_DAY, current_step / STEPS_PER_DAY, |row| {
        let Some(step) = row["step"].as_u64() else { return };
        if step < from_step || step > current_step {
            return;
        }
        for (i, f) in WATCHED.iter().enumerate() {
            if let Some(v) = row[f.name()].as_f64().filter(|v| v.is_finite()) {
                points[i].push((step, v));
            }
        }
    })?;
    Ok(points.map(|p| slope_per_day(&p)))
}

/// The share of the water a change should replace: none when no reading is over its limit;
/// else the share that brings the worst one back to `target_share` of its limit, assuming fresh
/// saltwater holds none of it, rounded up to whole percent, within `min_change..=max_change`.
pub fn suggested_fraction(readings: &[Reading], p: &AdviceParams) -> Option<f64> {
    let worst = readings
        .iter()
        .filter(|r| r.over)
        .filter_map(|r| r.now.map(|now| 1.0 - p.target_share * r.limit / now))
        .fold(None, |most: Option<f64>, f| Some(most.map_or(f, |m| m.max(f))))?;
    let rounded = (worst * 100.0 - 1e-9).ceil() / 100.0;
    Some(rounded.clamp(p.min_change, p.max_change))
}

/// The watched readings of the tank now, without their trend.
pub fn readings_now(world: &World, p: &AdviceParams) -> [Reading; 4] {
    let conc = world.conc_pool();
    WATCHED.map(|f| {
        let v = conc[f as usize];
        let now = v.is_finite().then_some(v);
        let limit = p.limit(f);
        Reading { field: f.name(), now, limit, over: now.is_some_and(|v| v > limit), trend_per_day: None }
    })
}

/// The step of the automatic water changer's next change, as `run_devices` makes it; None when
/// it is off.
pub fn next_change_step(world: &World) -> Option<u64> {
    let changer = &world.equip.changer;
    let every = (changer.every_days * DAY_S / DT_S).round();
    if !(every >= 1.0 && changer.fraction > 0.0) {
        return None;
    }
    let every = every as u64;
    // the change at the end of an interval falls in the step that starts there (never step 0)
    Some(world.step.div_ceil(every).max(1) * every)
}

/// Whether a failure that repeats should be told: once, and again only after a success.
#[derive(Default)]
pub struct OnceLog {
    told: std::sync::atomic::AtomicBool,
}

impl OnceLog {
    pub const fn new() -> OnceLog {
        OnceLog { told: std::sync::atomic::AtomicBool::new(false) }
    }

    /// A failure: true when it is the first since the last success.
    pub fn failed(&self) -> bool {
        !self.told.swap(true, std::sync::atomic::Ordering::Relaxed)
    }

    pub fn succeeded(&self) {
        self.told.store(false, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The advice as the tank stands, without the trends (they come from the log, `with_trends`):
/// the feeding groups and their sum, and the water against its limits. During a fast forward
/// the changer is the run's, so no next change is named.
pub fn world_part(world: &World, fast_forward: bool) -> Value {
    let p = AdviceParams::builtin();
    let groups: Vec<Value> = crate::serve::maintenance::feeding_groups(world)
        .into_iter()
        .map(|g| {
            json!({ "group": g.group, "count": g.count, "suggested_g_day": g.suggested_g_day,
                    "eaten_yesterday_g": g.eaten_yesterday_g })
        })
        .collect();
    let readings = readings_now(world, p);
    let fraction = suggested_fraction(&readings, p);
    json!({
        "feeding": {
            "suggested_g_day": crate::serve::maintenance::suggested_feed_g(world),
            "times_s": crate::serve::maintenance::meal_times(world),
            "cap_g_day": crate::serve::maintenance::feed_cap_g(world),
            "groups": groups,
        },
        "water": {
            "due": fraction.is_some(),
            "suggested_fraction": fraction,
            "next_change_step": if fast_forward { None } else { next_change_step(world) },
            "trend_days": p.trend_days,
            "readings": readings,
        },
        "step": world.step,
    })
}

/// Puts the trends of the `WATCHED` readings (or null for each when the log could not be read)
/// into an answer of `world_part`.
pub fn with_trends(mut advice: Value, trends: Option<[Option<f64>; 4]>) -> Value {
    if let Some(readings) = advice["water"]["readings"].as_array_mut() {
        for (i, r) in readings.iter_mut().enumerate() {
            r["trend_per_day"] = json!(trends.and_then(|t| t.get(i).copied().flatten()));
        }
    }
    advice
}

#[cfg(test)]
mod tests {
    use super::*;
    use reef_core::config::STEPS_PER_DAY;
    use reef_core::equipment::WaterChanger;

    const FILE: &str = include_str!("../../params/advice.toml");

    #[test]
    fn builtin_parameters_load() {
        let p = AdviceParams::builtin();
        for v in [p.no3_limit, p.po4_limit, p.tan_limit, p.no2_limit] {
            assert!(v.is_finite() && v > 0.0, "{p:?}");
        }
        assert!(p.target_share > 0.0 && p.target_share < 1.0);
        assert!(p.min_change <= p.max_change && p.max_change <= 0.5);
        assert_eq!(p.trend_days, 3);
        assert_eq!((p.target_share, p.min_change, p.max_change), (0.8, 0.05, 0.25));
    }

    #[test]
    fn an_entry_without_a_source_is_refused() {
        let broken =
            FILE.replacen("source = \"decided in the keeper panels design, 2026-12-07 (author's call)\"", "x = 1", 1);
        assert_ne!(broken, FILE);
        let err = AdviceParams::from_toml(&broken).unwrap_err();
        assert!(err.contains("source") || err.contains("unexpected"), "{err}");
    }

    #[test]
    fn an_unknown_key_is_refused() {
        let extra = format!("{FILE}\n[more]\nthing = {{ value = 1.0, unit = \"u\", source = \"s\" }}\n");
        assert!(AdviceParams::from_toml(&extra).is_err());
    }

    #[test]
    fn a_limit_of_zero_is_refused() {
        let zero = FILE.replacen("no3 = { value = 0.16,", "no3 = { value = 0.0,", 1);
        assert_ne!(zero, FILE);
        assert!(AdviceParams::from_toml(&zero).unwrap_err().contains("limits.no3"));
    }

    fn params() -> AdviceParams {
        AdviceParams::builtin().clone()
    }

    fn reading(field: &'static str, now: f64, limit: f64) -> Reading {
        Reading { field, now: Some(now), limit, over: now > limit, trend_per_day: None }
    }

    #[test]
    fn slope_of_a_straight_line() {
        let s = slope_per_day(&[(0, 1.0), (8640, 3.0), (17280, 5.0)]).unwrap();
        assert!((s - 2.0).abs() < 1e-12, "{s}");
    }

    #[test]
    fn slope_needs_two_points() {
        assert_eq!(slope_per_day(&[]), None);
        assert_eq!(slope_per_day(&[(5, 1.0)]), None);
        assert_eq!(slope_per_day(&[(5, 1.0), (5, 2.0)]), None, "no spread in time");
    }

    #[test]
    fn nothing_over_suggests_no_change() {
        let p = params();
        assert_eq!(suggested_fraction(&[reading("No3", 0.1, 0.16), reading("Po4", 0.0005, 0.00105)], &p), None);
    }

    #[test]
    fn the_worst_reading_sets_the_change() {
        let p = params();
        let f = |now: f64| suggested_fraction(&[reading("No3", now, 0.16)], &p);
        assert_eq!(f(0.20), Some(0.25), "0.36 is more than the largest change");
        assert_eq!(f(0.165), Some(0.23));
        assert_eq!(f(0.161), Some(0.21));
        // a second reading over by less does not lower it
        assert_eq!(
            suggested_fraction(&[reading("No3", 0.165, 0.16), reading("Po4", 0.00106, 0.00105)], &p),
            Some(0.23)
        );
    }

    #[test]
    fn a_small_excess_gets_the_least_change() {
        let p = AdviceParams { target_share: 0.98, ..params() };
        assert_eq!(suggested_fraction(&[reading("No3", 0.161, 0.16)], &p), Some(0.05));
    }

    #[test]
    fn a_missing_reading_is_never_over() {
        let mut w = crate::test_world::small(3, 0);
        let p = params();
        let f = Field::No3 as usize;
        w.pool[f] = f64::NAN;
        let r = readings_now(&w, &p);
        let no3 = r.iter().find(|r| r.field == "No3").unwrap();
        assert_eq!((no3.now, no3.over), (None, false));
        assert_eq!(suggested_fraction(&r, &p), None);
    }

    #[test]
    fn readings_are_over_their_limits() {
        let mut w = crate::test_world::small(3, 0);
        let p = params();
        let f = Field::No3 as usize;
        // twice the limit, as a concentration
        w.pool[f] *= 2.0 * p.no3_limit / w.conc_pool()[f];
        let r = readings_now(&w, &p);
        assert_eq!(r.clone().map(|r| r.field), ["No3", "Po4", "Tan", "No2"]);
        let no3 = &r[0];
        assert!(no3.over && (no3.now.unwrap() - 2.0 * p.no3_limit).abs() < 1e-12);
        assert_eq!(no3.limit, p.no3_limit);
        assert_eq!(suggested_fraction(&r, &p), Some(p.max_change));
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("reef-advice-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn trends_without_logs_are_none() {
        let dir = scratch("none");
        assert_eq!(trends(&dir, 5 * STEPS_PER_DAY, 3).unwrap(), [None; 4]);
    }

    #[test]
    fn trends_read_chem_rows() {
        let dir = scratch("rows");
        let day = STEPS_PER_DAY;
        let row = |step: u64, no3: f64| format!("{{\"kind\":\"chem\",\"step\":{step},\"No3\":{no3},\"Po4\":0.001}}\n");
        std::fs::write(
            dir.join("measurements-day-000003.jsonl"),
            row(3 * day, 0.10) + "{\"kind\":\"strain\",\"step\":1}\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("measurements-day-000004.jsonl"),
            row(4 * day, 0.12) + &row(5 * day - 1, 0.14 - 0.02 / day as f64) + &row(5 * day + 10, 9.0),
        )
        .unwrap();
        let t = trends(&dir, 5 * day, 3).unwrap();
        assert!((t[0].unwrap() - 0.02).abs() < 1e-9, "{t:?}");
        assert_eq!(t[1], Some(0.0));
        assert_eq!((t[2], t[3]), (None, None), "no ammonia or nitrite in the rows");
    }

    #[test]
    fn next_change_follows_the_changer() {
        let mut w = crate::test_world::small(3, 0);
        w.equip.changer = WaterChanger { every_days: 7.0, fraction: 0.1 };
        w.step = 10;
        assert_eq!(next_change_step(&w), Some(7 * STEPS_PER_DAY));
        // the change at the end of an interval happens in the step that starts there
        w.step = 7 * STEPS_PER_DAY;
        assert_eq!(next_change_step(&w), Some(7 * STEPS_PER_DAY));
        w.step = 7 * STEPS_PER_DAY + 1;
        assert_eq!(next_change_step(&w), Some(14 * STEPS_PER_DAY));
        w.step = 0;
        assert_eq!(next_change_step(&w), Some(7 * STEPS_PER_DAY), "no change in the very first step");
        w.equip.changer.every_days = 0.0;
        assert_eq!(next_change_step(&w), None);
        w.equip.changer = WaterChanger { every_days: 7.0, fraction: 0.0 };
        assert_eq!(next_change_step(&w), None);
    }

    #[test]
    fn a_failed_read_is_told_once_until_one_succeeds() {
        let log = OnceLog::default();
        assert!(log.failed());
        assert!(!log.failed());
        log.succeeded();
        assert!(log.failed());
    }

    #[test]
    fn trends_go_into_the_readings_or_null() {
        let w = crate::test_world::small(3, 0);
        let v = with_trends(world_part(&w, false), Some([Some(0.5), None, Some(-1.0), None]));
        let r = &v["water"]["readings"];
        assert_eq!((r[0]["trend_per_day"].as_f64(), r[1]["trend_per_day"].is_null()), (Some(0.5), true));
        assert_eq!(r[2]["trend_per_day"].as_f64(), Some(-1.0));
        let v = with_trends(world_part(&w, false), None);
        assert!(v["water"]["readings"].as_array().unwrap().iter().all(|r| r["trend_per_day"].is_null()));
    }
}
