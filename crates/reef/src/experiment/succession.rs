//! The groups and pigments over time, read from the measurement log.
//!
//! Carbon is mol C: for one strain the open-water pool (`pool_c`) plus everything attached
//! (`pore_c` summed over slots, rock insides included), as written in the `strains` rows. A period is `every_days`
//! tank days, counted from day 0: period 0 is days 0 to every_days-1 and its `end_day` is
//! `every_days`. A period's figures are taken from the last `strains` row written in it
//! (`snapshot_step`), so they describe the moment shortly before `end_day` begins.
//! Births and departures are counted from the `event` rows with a step in the period: `born` are
//! `Born` events (mutants), `extinct` are strains that dwindled to nothing, `culled` are strains
//! removed to stay within the limit, `gone` is the sum of the last two. The log holds an event
//! row only when it happens, and this reader cannot tell "none happened" from "never recorded";
//! so when the log holds no event row at all (`event_rows` is 0) these figures are `null` (not
//! known), not 0.
//!
//! As a second, separate figure, `ids_appeared` and `ids_vanished` are derived from the `strains`
//! rows alone: the strain ids in a period's snapshot that were not in the previous snapshot
//! (the snapshot of the nearest earlier period that has one), and the reverse. Limits: a strain
//! born and gone between two snapshots is missed; the figure cannot tell extinct from culled;
//! the first period with a snapshot has nothing to compare with and gets `null`. Read it as
//! the change in the set of living strains between snapshots, not as a count of events.
//! A seed strain has no parent; "non-seed" means a strain with a parent.

use std::collections::BTreeMap;
use std::path::PathBuf;

use reef_core::config::STEPS_PER_DAY;
use reef_core::strain::Pigment;
use serde::{Deserialize, Serialize};

use super::group_name;
use super::log::{self, EventKind, Log, StrainRow, Want, day_of};

pub const PIGMENTS: [(Pigment, &str); 4] =
    [(Pigment::None, "None"), (Pigment::Brown, "Brown"), (Pigment::Red, "Red"), (Pigment::Green, "Green")];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Period {
    pub index: u64,
    /// The first day after the period.
    pub end_day: u64,
    /// The step of the `strains` row the figures are taken from; `None` if the period has none
    /// (then every figure below is empty and the period is "no data").
    pub snapshot_step: Option<u64>,
    /// The log reaches into the last day of the period (the snapshot is from that day).
    pub covers_whole_period: bool,
    pub living: Option<usize>,
    /// Carbon per group (mol C), groups named as everywhere (`experiment::group_name`).
    pub carbon_by_group: BTreeMap<String, f64>,
    /// Carbon per pigment (mol C); all four keys are present once there is a snapshot.
    pub carbon_by_pigment: BTreeMap<String, f64>,
    /// Counted from event rows; `null` when the log holds no event row at all.
    pub born: Option<u64>,
    pub extinct: Option<u64>,
    pub culled: Option<u64>,
    /// `extinct` plus `culled`.
    pub gone: Option<u64>,
    /// From the `strains` rows: ids in this snapshot that the previous snapshot lacks.
    pub ids_appeared: Option<usize>,
    /// From the `strains` rows: ids in the previous snapshot that this one lacks.
    pub ids_vanished: Option<usize>,
    /// Carbon held by strains with a parent, as a share of all carbon at the snapshot (0 to 1).
    pub non_seed_share: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Succession {
    pub every_days: u64,
    /// How many event rows were read in the whole range; if 0, `born` and `gone` are not known.
    /// Event rows of every kind read in the range, key-holder commands included.
    pub event_rows: u64,
    pub periods: Vec<Period>,
    /// Per pigment other than None: the tank day (whole days, from day 0) of the first `strains`
    /// row in which it held more carbon than each of the other pigments (the pigmented ones);
    /// `None` if it never did.
    pub first_day_dominant: BTreeMap<String, Option<u64>>,
}

fn pigment_carbon(rows: &[StrainRow]) -> BTreeMap<&'static str, f64> {
    let mut m: BTreeMap<&'static str, f64> = PIGMENTS.iter().map(|(_, n)| (*n, 0.0)).collect();
    for r in rows {
        let name = PIGMENTS.iter().find(|(p, _)| *p == r.pigment).expect("every pigment is listed").1;
        *m.get_mut(name).expect("listed") += r.carbon;
    }
    m
}

pub fn analyse(log: &Log, every_days: u64) -> Succession {
    let every = every_days.max(1);
    let last_day = log.strains.keys().chain(log.events.iter().map(|e| &e.step)).map(|s| day_of(*s)).max();
    let mut periods = Vec::new();
    let known = log.event_rows > 0;
    let mut previous: Option<std::collections::BTreeSet<u32>> = None;
    if let Some(last_day) = last_day {
        for index in 0..=last_day / every {
            let (lo, hi) = (index * every * STEPS_PER_DAY, (index + 1) * every * STEPS_PER_DAY);
            let snapshot = log.strains.range(lo..hi).next_back();
            let count =
                |k: EventKind| log.events.iter().filter(|e| e.kind == k && (lo..hi).contains(&e.step)).count() as u64;
            let (born, extinct, culled) = (count(EventKind::Born), count(EventKind::Extinct), count(EventKind::Culled));
            let mut p = Period {
                index,
                end_day: (index + 1) * every,
                snapshot_step: snapshot.map(|(s, _)| *s),
                covers_whole_period: snapshot.is_some_and(|(s, _)| *s >= hi - STEPS_PER_DAY),
                living: None,
                carbon_by_group: BTreeMap::new(),
                carbon_by_pigment: BTreeMap::new(),
                born: known.then_some(born),
                extinct: known.then_some(extinct),
                culled: known.then_some(culled),
                gone: known.then_some(extinct + culled),
                ids_appeared: None,
                ids_vanished: None,
                non_seed_share: None,
            };
            if let Some((_, rows)) = snapshot {
                p.living = Some(rows.len());
                let ids: std::collections::BTreeSet<u32> = rows.iter().map(|r| r.id).collect();
                if let Some(prev) = &previous {
                    p.ids_appeared = Some(ids.difference(prev).count());
                    p.ids_vanished = Some(prev.difference(&ids).count());
                }
                previous = Some(ids);
                for r in rows {
                    *p.carbon_by_group.entry(group_name(r.abilities)).or_insert(0.0) += r.carbon;
                }
                p.carbon_by_pigment = pigment_carbon(rows).into_iter().map(|(k, v)| (k.to_string(), v)).collect();
                // fold: the sum of nothing is -0.0, which would print as "-0%"
                let total: f64 = rows.iter().fold(0.0, |a, r| a + r.carbon);
                let non_seed: f64 = rows.iter().filter(|r| r.parent.is_some()).fold(0.0, |a, r| a + r.carbon);
                p.non_seed_share = (total > 0.0).then(|| non_seed / total);
            }
            periods.push(p);
        }
    }
    let mut first_day_dominant: BTreeMap<String, Option<u64>> =
        PIGMENTS.iter().filter(|(p, _)| *p != Pigment::None).map(|(_, n)| (n.to_string(), None)).collect();
    for (step, rows) in &log.strains {
        let carbon = pigment_carbon(rows);
        let pigmented: Vec<(&str, f64)> = carbon.iter().filter(|(n, _)| **n != "None").map(|(n, c)| (*n, *c)).collect();
        for (name, c) in &pigmented {
            let leads = *c > 0.0 && pigmented.iter().all(|(other, oc)| other == name || oc < c);
            if leads {
                let slot = first_day_dominant.get_mut(*name).expect("listed");
                if slot.is_none() {
                    *slot = Some(day_of(*step));
                }
            }
        }
    }
    Succession { every_days: every, event_rows: log.event_rows, periods, first_day_dominant }
}

pub fn measure(dirs: &[PathBuf], every_days: u64) -> Result<Succession, String> {
    if every_days == 0 {
        return Err("--every-days must be at least 1".into());
    }
    let log = log::read(dirs, None, Want { strains: true, events: true, ..Want::default() })?;
    Ok(analyse(&log, every_days))
}

fn count<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map_or("-".to_string(), |v| v.to_string())
}

fn pct(v: Option<f64>) -> String {
    v.map_or("-".to_string(), |v| format!("{:.0}%", v * 100.0))
}

/// The terminal table: one row per period, then carbon per group at each period's end.
pub fn table(s: &Succession) -> String {
    let mut out = format!(
        "every {} tank days; figures from the last strains row of each period; carbon in mol C (open water plus attached)\n",
        s.every_days
    );
    out +=
        "born = mutants born in the period; gone = strains extinct or culled in the period (both from event rows);\n";
    out += "appeared, vanished = strain ids that this period's snapshot has and the previous snapshot lacks, and the reverse (from the strains rows; misses a strain born and gone between snapshots; cannot tell extinct from culled);\n";
    out += "non-seed = share of carbon held by strains with a parent\n";
    if s.event_rows == 0 {
        out += "no event rows in this log: born and gone not known\n";
    }
    out += "\nend day  living    born  gone  appeared  vanished  non-seed";
    for (_, name) in PIGMENTS {
        out += &format!(" {name:>10}");
    }
    out += "\n";
    for p in &s.periods {
        if p.snapshot_step.is_none() {
            out += &format!("{:>7}  no data\n", p.end_day);
            continue;
        }
        out += &format!(
            "{:>7}  {:>6}  {:>6}  {:>4}  {:>8}  {:>8}  {:>8}",
            p.end_day,
            p.living.unwrap_or(0),
            count(p.born),
            count(p.gone),
            count(p.ids_appeared),
            count(p.ids_vanished),
            pct(p.non_seed_share)
        );
        for (_, name) in PIGMENTS {
            out += &format!(" {:>10.3e}", p.carbon_by_pigment.get(name).copied().unwrap_or(0.0));
        }
        out += if p.covers_whole_period { "\n" } else { "  (log ends before the period does)\n" };
    }
    let mut groups: Vec<&String> = s.periods.iter().flat_map(|p| p.carbon_by_group.keys()).collect();
    groups.sort();
    groups.dedup();
    if !groups.is_empty() {
        out += "\ncarbon per group, mol C, at the end of each period:\n";
        out += &format!("{:<34}", "group");
        for p in s.periods.iter().filter(|p| p.snapshot_step.is_some()) {
            out += &format!(" {:>9}", format!("day {}", p.end_day));
        }
        out += "\n";
        for g in groups {
            out += &format!("{g:<34}");
            for p in s.periods.iter().filter(|p| p.snapshot_step.is_some()) {
                match p.carbon_by_group.get(g) {
                    Some(c) => out += &format!(" {c:>9.3e}"),
                    None => out += &format!(" {:>9}", "-"),
                }
            }
            out += "\n";
        }
    }
    out += "\nfirst day on which a pigment held the most pigmented carbon:\n";
    for (name, day) in &s.first_day_dominant {
        out += &format!("{name:<6} {}\n", day.map_or("never".to_string(), |d| format!("day {d}")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::log::testlog::{dir, write_day};
    use super::*;

    /// (id, parent, abilities, pigment, carbon)
    type S = (u32, Option<u32>, u8, &'static str, f64);

    fn strains_row(step: u64, rows: &[S]) -> String {
        let list: Vec<String> = rows
            .iter()
            .map(|(id, parent, ab, pig, c)| {
                let parent = parent.map_or("null".to_string(), |p| p.to_string());
                format!(
                    r#"{{"id":{id},"parent":{parent},"abilities":{ab},"pigment":"{pig}","pool_c":{},"pore_c":{}}}"#,
                    c / 4.0,
                    c * 3.0 / 4.0
                )
            })
            .collect();
        format!(r#"{{"kind":"strains","step":{step},"strains":[{}]}}"#, list.join(","))
    }

    fn event(step: u64, body: &str) -> String {
        format!(r#"{{"kind":"event","step":{step},"event":{body}}}"#)
    }

    fn day_step(day: u64, tenth: u64) -> u64 {
        day * STEPS_PER_DAY + tenth * 60
    }

    #[test]
    fn succession_sums_carbon_per_pigment() {
        let d = dir("pigments");
        write_day(
            &d,
            6,
            &[strains_row(
                day_step(6, 100),
                &[
                    (0, None, 16, "Brown", 2.0),
                    (1, None, 16, "Brown", 1.0),
                    (2, None, 48, "Red", 4.0),
                    (3, None, 1, "None", 8.0),
                    (4, Some(1), 16, "Green", 0.5),
                ],
            )],
        );
        let s = measure(std::slice::from_ref(&d), 7).unwrap();
        let p = s.periods.last().unwrap();
        assert_eq!(p.living, Some(5));
        assert_eq!(p.carbon_by_pigment["Brown"], 3.0);
        assert_eq!(p.carbon_by_pigment["Red"], 4.0);
        assert_eq!(p.carbon_by_pigment["Green"], 0.5);
        assert_eq!(p.carbon_by_pigment["None"], 8.0);
        assert_eq!(p.carbon_by_group["phototroph"], 3.5);
        assert_eq!(p.carbon_by_group["aerobic heterotroph"], 8.0);
        assert_eq!(p.carbon_by_group["phototroph+nitrogen fixer"], 4.0);
        assert!((p.non_seed_share.unwrap() - 0.5 / 15.5).abs() < 1e-12);
        assert!(p.covers_whole_period);
        assert!(table(&s).contains("phototroph+nitrogen fixer"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_first_dominant_day_of_a_pigment_is_found() {
        let d = dir("dominant");
        let row = |day, brown, red| {
            strains_row(
                day_step(day, 10),
                &[(0, None, 16, "Brown", brown), (1, None, 48, "Red", red), (2, None, 1, "None", 100.0)],
            )
        };
        write_day(&d, 0, &[row(0, 1.0, 1.0)]); // a tie: nobody leads
        write_day(&d, 1, &[row(1, 1.0, 2.0)]); // red leads
        write_day(&d, 2, &[row(2, 3.0, 2.0)]); // brown leads
        write_day(&d, 3, &[row(3, 1.0, 5.0)]); // red again, not a first
        let s = measure(std::slice::from_ref(&d), 7).unwrap();
        assert_eq!(s.first_day_dominant["Red"], Some(1));
        assert_eq!(s.first_day_dominant["Brown"], Some(2));
        assert_eq!(s.first_day_dominant["Green"], None);
        assert!(table(&s).contains("never"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn births_and_deaths_are_counted_per_period() {
        let d = dir("events");
        let born = |step| event(step, &format!(r#"{{"Born":{{"id":9,"parent":1,"step":{step},"abilities":16}}}}"#));
        let extinct = |step| event(step, &format!(r#"{{"Extinct":{{"id":9,"step":{step}}}}}"#));
        let culled = |step| event(step, &format!(r#"{{"Culled":{{"id":8,"step":{step}}}}}"#));
        let command = |step| event(step, &format!(r#"{{"Command":{{"step":{step},"text":"x"}}}}"#));
        let st = |day| strains_row(day_step(day, 5), &[(0, None, 1, "None", 1.0)]);
        write_day(&d, 1, &[st(1), born(day_step(1, 2)), born(day_step(1, 3)), command(day_step(1, 4))]);
        write_day(&d, 6, &[culled(day_step(6, 1)), extinct(day_step(6, 2)), st(6)]);
        write_day(&d, 8, &[born(day_step(8, 1)), st(8), extinct(day_step(8, 4))]);
        let s = measure(std::slice::from_ref(&d), 7).unwrap();
        assert_eq!(s.periods.len(), 2);
        let (a, b) = (&s.periods[0], &s.periods[1]);
        assert_eq!((a.born, a.extinct, a.culled, a.gone), (Some(2), Some(1), Some(1), Some(2)));
        assert_eq!(s.event_rows, 7);
        assert_eq!((b.born, b.extinct, b.culled, b.gone), (Some(1), Some(1), Some(0), Some(1)));
        assert_eq!((a.end_day, b.end_day), (7, 14));
        assert!(a.covers_whole_period);
        assert!(!b.covers_whole_period);
        // the same event written twice counts once
        write_day(&d, 8, &[born(day_step(8, 1)), born(day_step(8, 1)), st(8)]);
        assert_eq!(measure(std::slice::from_ref(&d), 7).unwrap().periods[1].born, Some(1));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn no_strain_with_a_parent_gives_a_plain_zero_share() {
        let d = dir("seeds-only");
        write_day(&d, 0, &[strains_row(day_step(0, 5), &[(0, None, 1, "None", 1.0)])]);
        let s = measure(std::slice::from_ref(&d), 7).unwrap();
        let share = s.periods[0].non_seed_share.unwrap();
        assert!(share == 0.0 && share.is_sign_positive());
        assert!(table(&s).contains(" 0%") && !table(&s).contains("-0%"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_period_without_a_strains_row_is_no_data() {
        let d = dir("gap");
        write_day(&d, 0, &[strains_row(day_step(0, 5), &[(0, None, 1, "None", 1.0)])]);
        write_day(&d, 15, &[strains_row(day_step(15, 5), &[(0, None, 1, "None", 2.0)])]);
        let s = measure(std::slice::from_ref(&d), 7).unwrap();
        assert_eq!(s.periods.len(), 3);
        assert!(s.periods[1].snapshot_step.is_none() && s.periods[1].living.is_none());
        assert!(table(&s).contains("no data"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_torn_line_is_skipped() {
        let d = dir("succ-torn");
        let full = strains_row(day_step(0, 5), &[(0, None, 1, "None", 1.0)]);
        let torn = strains_row(day_step(0, 9), &[(0, None, 1, "None", 5.0)]);
        write_day(&d, 0, &[full, torn[..torn.len() - 20].to_string()]);
        let s = measure(std::slice::from_ref(&d), 7).unwrap();
        assert_eq!(s.periods[0].snapshot_step, Some(day_step(0, 5)));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_step_logged_twice_counts_once_and_the_later_row_wins() {
        let d = dir("succ-twice");
        let step = day_step(0, 5);
        write_day(
            &d,
            0,
            &[
                strains_row(step, &[(0, None, 1, "None", 1.0), (1, None, 1, "None", 1.0)]),
                strains_row(step, &[(0, None, 1, "None", 7.0)]),
            ],
        );
        let s = measure(std::slice::from_ref(&d), 7).unwrap();
        assert_eq!(s.periods[0].living, Some(1));
        assert_eq!(s.periods[0].carbon_by_pigment["None"], 7.0);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn two_directories_read_as_one_log() {
        let (a, b) = (dir("succ-a"), dir("succ-b"));
        write_day(&a, 0, &[strains_row(day_step(0, 5), &[(0, None, 1, "None", 1.0)])]);
        write_day(&b, 8, &[strains_row(day_step(8, 5), &[(0, None, 1, "None", 2.0)])]);
        let s = measure(&[a.clone(), b.clone()], 7).unwrap();
        assert_eq!(s.periods.len(), 2);
        assert!(s.periods.iter().all(|p| p.snapshot_step.is_some()));
        std::fs::remove_dir_all(a).unwrap();
        std::fs::remove_dir_all(b).unwrap();
    }

    #[test]
    fn zero_days_per_period_is_refused() {
        let d = dir("zero");
        write_day(&d, 0, &[strains_row(5, &[])]);
        assert!(measure(std::slice::from_ref(&d), 0).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_log_without_event_rows_says_the_counts_are_not_known() {
        let d = dir("no-events");
        write_day(&d, 0, &[strains_row(day_step(0, 5), &[(0, None, 1, "None", 1.0)])]);
        let s = measure(std::slice::from_ref(&d), 7).unwrap();
        assert_eq!(s.event_rows, 0);
        let p = &s.periods[0];
        assert!(p.born.is_none() && p.extinct.is_none() && p.culled.is_none() && p.gone.is_none());
        assert!(table(&s).contains("no event rows in this log: born and gone not known"));
        let json = serde_json::to_value(&s).unwrap();
        assert!(json["periods"][0]["born"].is_null() && json["periods"][0]["gone"].is_null());
        assert_eq!(json["event_rows"], 0);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn ids_appeared_and_vanished_come_from_the_strains_rows() {
        let d = dir("ids");
        let one = |id| (id, None, 1u8, "None", 1.0);
        write_day(&d, 0, &[strains_row(day_step(0, 5), &[one(0), one(1), one(2)])]);
        write_day(&d, 8, &[strains_row(day_step(8, 5), &[one(1), one(2), one(3), one(4)])]);
        write_day(&d, 15, &[strains_row(day_step(15, 5), &[one(4)])]);
        let s = measure(std::slice::from_ref(&d), 7).unwrap();
        let p = &s.periods;
        assert_eq!((p[0].ids_appeared, p[0].ids_vanished), (None, None), "nothing to compare with");
        assert_eq!((p[1].ids_appeared, p[1].ids_vanished), (Some(2), Some(1)));
        assert_eq!((p[2].ids_appeared, p[2].ids_vanished), (Some(0), Some(3)));
        assert!(table(&s).contains("appeared"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
