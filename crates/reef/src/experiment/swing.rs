//! Day and night swing of oxygen and pH, read from the measurement log.
//!
//! Units: O2 is the open-water (pool) concentration in mol/m3; pH is on the total scale;
//! `par_surface` is the photon flux at the water surface as the log writes it: the sum of the
//! lamp's bands 1 and up (400 to 700 nm), in the simulation's own unit.
//!
//! A "day" here is a block of 8,640 steps (24 h of tank time) counted from step 0, the start of
//! the world; it is not midnight to midnight unless the world's clock starts at midnight.
//!
//! Hours: the log holds the step, not the clock. Without further information the hour is the
//! step hour, `(step mod 8640) * 10 s / 3600 s`: hours since the start of the 24 h block, not
//! the lamp's hour. Given an offset (`--clock-offset-hours`) or a world file (`--world`, from
//! which the offset is derived with the simulation's own `TankClock`), it is the tank hour: the
//! hour of the tank's day as the lamp sees it. Whether a minimum or maximum falls in the light
//! does not depend on the hours at all: it is read from `par_surface` of the very row (above 1
//! is light).
//!
//! The offset read from a world file is that file's clock at its step 0 (start time plus time
//! zone). It is the lamp's hour for the log only if the file belongs to the logged run. A clock
//! moved by whole days (as the server does) changes nothing; a time zone changed by a command
//! during the logged run, or a clock edited by part of a day, makes the hours wrong, and the log
//! does not record either, so the tool cannot notice.

use std::collections::BTreeMap;
use std::path::PathBuf;

use reef_core::config::{DT_S, STEPS_PER_DAY};
use serde::{Deserialize, Serialize};

use super::log::{self, Chem, Want, day_of};

/// A day with fewer `chem` rows than this is left out of the means (a full day has 1,440).
pub const MIN_ROWS: usize = 1000;
/// Light is "on" in a row when the surface flux is above this.
pub const LIGHT_ABOVE: f64 = 1.0;
/// `chem` rows are a minute of tank time apart (reef-core writes one every 6 steps of 10 s; the
/// constant there is private, so it is repeated here).
const ROW_MINUTES: f64 = 1.0;

/// What the hours of the table mean.
#[derive(Clone, Debug, PartialEq)]
pub enum HourBasis {
    /// No clock known: step hours, not the lamp's hour.
    Step,
    /// An offset in hours given by hand: tank hours.
    Given(f64),
    /// An offset derived from the clock of this world file: tank hours.
    World { offset_hours: f64, file: String },
}

impl HourBasis {
    /// The offset in hours added to the step hour; 0 for step hours.
    pub fn offset(&self) -> f64 {
        match self {
            HourBasis::Step => 0.0,
            HourBasis::Given(h) => *h,
            HourBasis::World { offset_hours, .. } => *offset_hours,
        }
    }

    /// The offset a world's clock gives: the second of the tank day at step 0, in hours.
    pub fn from_clock(clock: &reef_core::light::TankClock, file: &str) -> HourBasis {
        HourBasis::World { offset_hours: clock.second_of_day(0) as f64 / 3600.0, file: file.to_string() }
    }

    /// In words, for the table header and the JSON.
    pub fn text(&self) -> String {
        match self {
            HourBasis::Step => {
                "step hour: hours since the start of each 24 h block of the log; not the lamp's hour".into()
            }
            HourBasis::Given(h) => format!(
                "tank hour: hour of the tank's day as the lamp sees it, from the step hour plus a given offset of {h} h"
            ),
            HourBasis::World { offset_hours, file } => format!(
                "tank hour: hour of the tank's day as the lamp sees it, from the step hour plus {offset_hours} h, the clock of world file {file} at its step 0; right only if that file belongs to the logged run and the tank's time zone was not changed during it"
            ),
        }
    }

    fn source(&self) -> &'static str {
        match self {
            HourBasis::Step => "none",
            HourBasis::Given(_) => "given",
            HourBasis::World { .. } => "world file",
        }
    }
}

const DAY_DEFINITION: &str =
    "a day is a 24 h block of 8640 steps counted from step 0 (the world's start), not midnight to midnight";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DayRow {
    pub day: u64,
    pub chem_rows: usize,
    pub complete: bool,
    pub o2_min: f64,
    pub o2_min_hour: f64,
    pub o2_min_in_light: bool,
    pub o2_max: f64,
    pub o2_max_hour: f64,
    pub o2_max_in_light: bool,
    pub o2_swing: f64,
    pub ph_min: f64,
    pub ph_min_hour: f64,
    pub ph_max: f64,
    pub ph_max_hour: f64,
    pub ph_swing: f64,
    /// Largest `par_surface` of the day: the log's sum of the lamp's bands 1 and up (400 to 700 nm).
    pub par_max: f64,
    /// Hours of tank time in which the surface flux is above 1 (rows above 1, times a minute).
    pub light_hours: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Extreme {
    pub day: u64,
    pub swing: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Swing {
    pub from_day: u64,
    pub to_day: u64,
    /// The offset added to the step hour; `None` if no clock was given (hours are step hours).
    pub clock_offset_hours: Option<f64>,
    /// Where the offset came from: "none", "given" or "world file".
    pub offset_source: String,
    /// How the hours were counted, in words.
    pub hour_basis: String,
    /// What a "day" is.
    pub day_definition: String,
    pub days: Vec<DayRow>,
    /// Days in the range with no `chem` row at all.
    pub missing_days: Vec<u64>,
    /// Days with some but fewer than `MIN_ROWS` rows; listed in `days`, left out of the means.
    pub incomplete_days: Vec<u64>,
    pub complete_days: usize,
    /// Mean over the complete days of (max minus min), O2 in mol/m3.
    pub mean_o2_swing: Option<f64>,
    pub smallest_o2_swing: Option<Extreme>,
    pub largest_o2_swing: Option<Extreme>,
    /// Mean over the complete days of (max minus min), pH units.
    pub mean_ph_swing: Option<f64>,
    pub smallest_ph_swing: Option<Extreme>,
    pub largest_ph_swing: Option<Extreme>,
    /// Share of the complete days whose O2 maximum is in the light and whose O2 minimum is in the dark.
    pub peaks_in_light: Option<f64>,
}

fn hour(step: u64, offset: f64) -> f64 {
    ((step % STEPS_PER_DAY) as f64 * DT_S / 3600.0 + offset).rem_euclid(24.0)
}

/// Max and min of `value` over the rows, with the step of the first row holding each.
fn extremes(rows: &[(u64, Chem)], value: impl Fn(&Chem) -> f64) -> ((f64, u64), (f64, u64)) {
    let mut lo = (value(&rows[0].1), rows[0].0);
    let mut hi = lo;
    for (step, c) in rows {
        let v = value(c);
        if v < lo.0 {
            lo = (v, *step);
        }
        if v > hi.0 {
            hi = (v, *step);
        }
    }
    (lo, hi)
}

/// The analysis on rows already read: `chem` rows by step, for days `from..=to`.
pub fn analyse(chem: &BTreeMap<u64, Chem>, from: u64, to: u64, basis: &HourBasis) -> Swing {
    let offset = basis.offset();
    let mut by_day: BTreeMap<u64, Vec<(u64, Chem)>> = BTreeMap::new();
    for (step, c) in chem {
        let d = day_of(*step);
        if (from..=to).contains(&d) {
            by_day.entry(d).or_default().push((*step, *c));
        }
    }
    let mut days = Vec::new();
    let mut missing_days = Vec::new();
    for d in from..=to {
        let Some(rows) = by_day.get(&d) else {
            missing_days.push(d);
            continue;
        };
        let ((o2_min, o2_min_step), (o2_max, o2_max_step)) = extremes(rows, |c| c.o2);
        let ((ph_min, ph_min_step), (ph_max, ph_max_step)) = extremes(rows, |c| c.ph);
        let lit_at = |step: u64| chem[&step].par_surface > LIGHT_ABOVE;
        days.push(DayRow {
            day: d,
            chem_rows: rows.len(),
            complete: rows.len() >= MIN_ROWS,
            o2_min,
            o2_min_hour: hour(o2_min_step, offset),
            o2_min_in_light: lit_at(o2_min_step),
            o2_max,
            o2_max_hour: hour(o2_max_step, offset),
            o2_max_in_light: lit_at(o2_max_step),
            o2_swing: o2_max - o2_min,
            ph_min,
            ph_min_hour: hour(ph_min_step, offset),
            ph_max,
            ph_max_hour: hour(ph_max_step, offset),
            ph_swing: ph_max - ph_min,
            par_max: rows.iter().map(|(_, c)| c.par_surface).fold(f64::MIN, f64::max),
            light_hours: rows.iter().filter(|(_, c)| c.par_surface > LIGHT_ABOVE).count() as f64 * ROW_MINUTES / 60.0,
        });
    }
    let incomplete_days: Vec<u64> = days.iter().filter(|d| !d.complete).map(|d| d.day).collect();
    let complete: Vec<&DayRow> = days.iter().filter(|d| d.complete).collect();
    let mean = |f: fn(&DayRow) -> f64| {
        (!complete.is_empty()).then(|| complete.iter().map(|d| f(d)).sum::<f64>() / complete.len() as f64)
    };
    let pick = |f: fn(&DayRow) -> f64, largest: bool| {
        complete
            .iter()
            .copied()
            .reduce(|a, b| {
                let better = if largest { f(b) > f(a) } else { f(b) < f(a) };
                if better { b } else { a }
            })
            .map(|d| Extreme { day: d.day, swing: f(d) })
    };
    Swing {
        from_day: from,
        to_day: to,
        clock_offset_hours: (*basis != HourBasis::Step).then_some(offset),
        offset_source: basis.source().into(),
        hour_basis: basis.text(),
        day_definition: DAY_DEFINITION.into(),
        peaks_in_light: (!complete.is_empty()).then(|| {
            complete.iter().filter(|d| d.o2_max_in_light && !d.o2_min_in_light).count() as f64 / complete.len() as f64
        }),
        mean_o2_swing: mean(|d| d.o2_swing),
        smallest_o2_swing: pick(|d| d.o2_swing, false),
        largest_o2_swing: pick(|d| d.o2_swing, true),
        mean_ph_swing: mean(|d| d.ph_swing),
        smallest_ph_swing: pick(|d| d.ph_swing, false),
        largest_ph_swing: pick(|d| d.ph_swing, true),
        complete_days: complete.len(),
        days,
        missing_days,
        incomplete_days,
    }
}

/// Reads the logs and analyses days `from..=to`.
pub fn measure(dirs: &[PathBuf], from: u64, to: u64, basis: &HourBasis) -> Result<Swing, String> {
    if from > to {
        return Err(format!("--from-day {from} is after --to-day {to}"));
    }
    let log = log::read(dirs, Some((from, to)), Want { chem: true, ..Want::default() })?;
    Ok(analyse(&log.chem, from, to, basis))
}

fn num(v: Option<f64>, digits: usize) -> String {
    v.map_or("no data".to_string(), |v| format!("{v:.digits$}"))
}

fn extreme(e: &Option<Extreme>, digits: usize) -> String {
    e.as_ref().map_or("no data".to_string(), |e| format!("{:.digits$} (day {})", e.swing, e.day))
}

/// The terminal table: one row per day, then the means over the complete days.
pub fn table(s: &Swing) -> String {
    let mut out = format!("days {} to {}; {}\n", s.from_day, s.to_day, s.day_definition);
    out += &format!("hours are the {}\n", s.hour_basis);
    out += "O2 is open-water mol/m3 and pH is total scale: min and max of one day with the hour of each;\n";
    out += "par max is the surface photon flux (bands 1 and up, 400-700 nm); light h = hours with the surface flux above 1; lit = O2 max in light and min in dark\n\n";
    out += "day  rows   O2 min  hour   O2 max  hour   O2 swing  pH min  hour  pH max  hour  pH swing    par max  light h  lit\n";
    for d in &s.days {
        out += &format!(
            "{:>3}  {:>4}  {:>7.4} {:>5.1}  {:>7.4} {:>5.1}  {:>9.4}  {:>6.3} {:>5.1}  {:>6.3} {:>5.1}  {:>8.4}  {:>9.3e}  {:>7.1}  {:>3}{}\n",
            d.day,
            d.chem_rows,
            d.o2_min,
            d.o2_min_hour,
            d.o2_max,
            d.o2_max_hour,
            d.o2_swing,
            d.ph_min,
            d.ph_min_hour,
            d.ph_max,
            d.ph_max_hour,
            d.ph_swing,
            d.par_max,
            d.light_hours,
            if d.o2_max_in_light && !d.o2_min_in_light { "yes" } else { "no" },
            if d.complete { "" } else { "  incomplete, left out of the means" }
        );
    }
    if !s.missing_days.is_empty() {
        out += &format!("no data for days {:?}\n", s.missing_days);
    }
    out += &format!("\nover {} complete days (at least {MIN_ROWS} chem rows):\n", s.complete_days);
    out += &format!(
        "O2 swing mean {} mol/m3, smallest {}, largest {}\n",
        num(s.mean_o2_swing, 4),
        extreme(&s.smallest_o2_swing, 4),
        extreme(&s.largest_o2_swing, 4)
    );
    out += &format!(
        "pH swing mean {}, smallest {}, largest {}\n",
        num(s.mean_ph_swing, 4),
        extreme(&s.smallest_ph_swing, 4),
        extreme(&s.largest_ph_swing, 4)
    );
    out += &format!(
        "share of days with the O2 maximum in the light and the minimum in the dark: {}\n",
        s.peaks_in_light.map_or("no data".to_string(), |p| format!("{:.0}%", p * 100.0))
    );
    out
}

#[cfg(test)]
mod tests {
    use super::super::log::testlog::{chem, dir, write_day};
    use super::*;

    /// A full day of minute rows: O2 = f(hour), pH from the same hour, lamp on from 08:00 to 20:00.
    fn day_lines(day: u64, rows: u64, o2: impl Fn(f64) -> f64) -> Vec<String> {
        (0..rows)
            .map(|i| {
                let step = day * STEPS_PER_DAY + i * 6;
                let h = (i as f64) / 60.0;
                let par = if (8.0..20.0).contains(&h) { 100.0 } else { 0.0 };
                chem(step, o2(h), 8.0 + (o2(h) - 0.2), par)
            })
            .collect()
    }

    fn peak(h: f64) -> f64 {
        // piecewise linear through 05:00 (lowest, 0.15) and 13:00 (highest, 0.25)
        let at = |h0: f64, v0: f64, h1: f64, v1: f64| v0 + (v1 - v0) * (h - h0) / (h1 - h0);
        if h < 5.0 {
            at(0.0, 0.18, 5.0, 0.15)
        } else if h < 13.0 {
            at(5.0, 0.15, 13.0, 0.25)
        } else {
            at(13.0, 0.25, 24.0, 0.18)
        }
    }

    #[test]
    fn a_day_with_a_noon_peak_reports_it() {
        let d = dir("peak");
        write_day(&d, 3, &day_lines(3, 1440, peak));
        let s = measure(std::slice::from_ref(&d), 3, 3, &HourBasis::Step).unwrap();
        let day = &s.days[0];
        assert_eq!(day.o2_max_hour, 13.0);
        assert_eq!(day.o2_min_hour, 5.0);
        assert!(day.o2_max_in_light && !day.o2_min_in_light);
        assert!((day.o2_swing - (day.o2_max - day.o2_min)).abs() < 1e-15);
        assert!((day.o2_swing - 0.1).abs() < 1e-12, "{}", day.o2_swing);
        assert_eq!(day.ph_max_hour, 13.0);
        assert_eq!(day.light_hours, 12.0);
        assert_eq!(day.par_max, 100.0);
        assert_eq!(s.peaks_in_light, Some(1.0));
        assert_eq!(s.mean_o2_swing, Some(day.o2_swing));
        assert_eq!(s.largest_o2_swing.as_ref().unwrap().day, 3);
        // the hour shifts with the clock offset; the light test does not
        let shifted = measure(std::slice::from_ref(&d), 3, 3, &HourBasis::Given(2.0)).unwrap();
        assert_eq!(shifted.days[0].o2_max_hour, 15.0);
        assert!(shifted.days[0].o2_max_in_light);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_flat_day_has_no_swing() {
        let d = dir("flat");
        write_day(&d, 0, &day_lines(0, 1440, |_| 0.2));
        let s = measure(std::slice::from_ref(&d), 0, 0, &HourBasis::Step).unwrap();
        assert_eq!(s.days[0].o2_swing, 0.0);
        assert_eq!(s.days[0].ph_swing, 0.0);
        assert_eq!(s.mean_o2_swing, Some(0.0));
        // no swing: the first row holds both extremes, and it is in the dark, so no peak is "in the light"
        assert_eq!(s.peaks_in_light, Some(0.0));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn an_incomplete_day_is_left_out_and_named() {
        let d = dir("incomplete");
        write_day(&d, 0, &day_lines(0, 1440, peak));
        write_day(&d, 1, &day_lines(1, 600, |h| 0.2 + 0.5 * (h / 10.0)));
        let s = measure(std::slice::from_ref(&d), 0, 1, &HourBasis::Step).unwrap();
        assert_eq!(s.days.len(), 2);
        assert_eq!(s.incomplete_days, vec![1]);
        assert_eq!(s.complete_days, 1);
        assert_eq!(s.mean_o2_swing, Some(s.days[0].o2_swing));
        assert!(table(&s).contains("incomplete"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn two_directories_read_as_one_log() {
        let (a, b) = (dir("two-a"), dir("two-b"));
        write_day(&a, 0, &day_lines(0, 1440, peak));
        write_day(&a, 1, &day_lines(1, 1440, |_| 0.2));
        write_day(&b, 1, &day_lines(1, 1440, peak));
        write_day(&b, 2, &day_lines(2, 1440, peak));
        let s = measure(&[a.clone(), b.clone()], 0, 2, &HourBasis::Step).unwrap();
        assert!(s.missing_days.is_empty());
        assert_eq!(s.days.len(), 3);
        // day 1 is in both: the later directory's file wins
        assert!(s.days[1].o2_swing > 0.05, "{}", s.days[1].o2_swing);
        std::fs::remove_dir_all(a).unwrap();
        std::fs::remove_dir_all(b).unwrap();
    }

    #[test]
    fn a_missing_day_is_skipped() {
        let d = dir("missing");
        write_day(&d, 0, &day_lines(0, 1440, peak));
        write_day(&d, 2, &day_lines(2, 1440, peak));
        let s = measure(std::slice::from_ref(&d), 0, 3, &HourBasis::Step).unwrap();
        assert_eq!(s.missing_days, vec![1, 3]);
        assert_eq!(s.days.len(), 2);
        assert_eq!(s.complete_days, 2);
        assert!(table(&s).contains("no data for days [1, 3]"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_range_without_rows_finishes_with_no_data() {
        let d = dir("nodata");
        write_day(&d, 0, &day_lines(0, 1440, peak));
        let s = measure(std::slice::from_ref(&d), 5, 6, &HourBasis::Step).unwrap();
        assert!(s.days.is_empty() && s.mean_o2_swing.is_none() && s.peaks_in_light.is_none());
        assert!(table(&s).contains("no data"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_day_without_light_does_not_peak_in_the_light() {
        let d = dir("dark");
        let lines: Vec<String> = (0..1440u64).map(|i| chem(i * 6, peak(i as f64 / 60.0), 8.0, 0.0)).collect();
        write_day(&d, 0, &lines);
        let s = measure(std::slice::from_ref(&d), 0, 0, &HourBasis::Step).unwrap();
        assert_eq!(s.days[0].light_hours, 0.0);
        assert_eq!(s.peaks_in_light, Some(0.0));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_torn_line_is_skipped() {
        let d = dir("torn");
        let mut lines = day_lines(0, 1440, peak);
        let last = lines.pop().unwrap();
        lines.push(last[..last.len() / 2].to_string());
        write_day(&d, 0, &lines);
        let s = measure(std::slice::from_ref(&d), 0, 0, &HourBasis::Step).unwrap();
        assert_eq!(s.days[0].chem_rows, 1439);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_step_logged_twice_counts_once_and_the_later_row_wins() {
        let d = dir("twice");
        let mut lines = day_lines(0, 1440, |_| 0.2);
        // the same minute logged again, later in the file, with another value
        lines.push(chem(6 * 100, 0.9, 8.0, 100.0));
        write_day(&d, 0, &lines);
        let s = measure(std::slice::from_ref(&d), 0, 0, &HourBasis::Step).unwrap();
        assert_eq!(s.days[0].chem_rows, 1440);
        assert_eq!(s.days[0].o2_max, 0.9);
        assert!((s.days[0].o2_max_hour - 100.0 / 60.0).abs() < 1e-12);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_missing_directory_is_an_error_naming_it() {
        let e = measure(&[PathBuf::from("/nonexistent-reef-log")], 0, 1, &HourBasis::Step).unwrap_err();
        assert!(e.contains("/nonexistent-reef-log"), "{e}");
        let empty = dir("empty");
        let e = measure(std::slice::from_ref(&empty), 0, 1, &HourBasis::Step).unwrap_err();
        assert!(e.contains("no measurement day files"), "{e}");
        assert!(measure(std::slice::from_ref(&empty), 3, 1, &HourBasis::Step).is_err());
        std::fs::remove_dir_all(empty).unwrap();
    }

    #[test]
    fn the_header_states_the_hour_basis_in_each_of_the_three_cases() {
        let d = dir("basis");
        write_day(&d, 0, &day_lines(0, 1440, peak));
        let clock = reef_core::light::TankClock { start_unix_s: 5 * 3600, utc_offset_min: 60 };
        let cases = [
            (HourBasis::Step, true, "none", None),
            (HourBasis::Given(2.0), false, "given", Some(2.0)),
            (HourBasis::from_clock(&clock, "w.reef"), false, "world file", Some(6.0)),
        ];
        for (basis, is_step, source, offset) in cases {
            let s = measure(std::slice::from_ref(&d), 0, 0, &basis).unwrap();
            let t = table(&s);
            assert!(t.contains("24 h block of 8640 steps"), "{t}");
            assert!(t.contains("not midnight to midnight"), "{t}");
            assert_eq!(s.offset_source, source);
            assert_eq!(s.clock_offset_hours, offset);
            assert!(s.day_definition.contains("not midnight to midnight"));
            if is_step {
                assert!(
                    t.contains("step hour: hours since the start of each 24 h block of the log; not the lamp's hour"),
                    "{t}"
                );
                assert!(!t.contains("tank hour") && !t.contains("lamp hour"), "{t}");
                assert!(!s.hour_basis.contains("tank hour") && !s.hour_basis.contains("lamp hour"));
            } else {
                assert!(t.contains("tank hour") && !t.contains("step hour:"), "{t}");
            }
        }
        // the world's clock: step 0 is 05:00 UTC at UTC+1, so 06:00 on the tank's wall clock
        assert_eq!(HourBasis::from_clock(&clock, "w.reef").offset(), 6.0);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_partial_later_directory_replaces_only_its_steps() {
        let (a, b) = (dir("part-a"), dir("part-b"));
        write_day(&a, 0, &day_lines(0, 1440, |_| 0.2));
        // the later directory holds only the first half of the day, with a higher value
        write_day(&b, 0, &day_lines(0, 720, |_| 0.9));
        let s = measure(&[a.clone(), b.clone()], 0, 0, &HourBasis::Step).unwrap();
        assert_eq!(s.days[0].chem_rows, 1440, "the second half of the earlier day stays");
        assert_eq!(s.days[0].o2_max, 0.9);
        assert_eq!(s.days[0].o2_min, 0.2);
        assert_eq!(s.days[0].o2_min_hour, 12.0, "the first row of the earlier half that was not replaced");
        std::fs::remove_dir_all(a).unwrap();
        std::fs::remove_dir_all(b).unwrap();
    }

    #[test]
    fn the_order_of_the_directories_decides_the_later_row() {
        let (a, b) = (dir("order-a"), dir("order-b"));
        for (d, v) in [(&a, 0.3), (&b, 0.4)] {
            let mut lines = day_lines(0, 1440, |_| 0.2);
            lines[100] = chem(600, v, 8.0, 100.0);
            write_day(d, 0, &lines);
        }
        let ab = measure(&[a.clone(), b.clone()], 0, 0, &HourBasis::Step).unwrap();
        let ba = measure(&[b.clone(), a.clone()], 0, 0, &HourBasis::Step).unwrap();
        assert_eq!(ab.days[0].o2_max, 0.4);
        assert_eq!(ba.days[0].o2_max, 0.3);
        std::fs::remove_dir_all(a).unwrap();
        std::fs::remove_dir_all(b).unwrap();
    }
}
