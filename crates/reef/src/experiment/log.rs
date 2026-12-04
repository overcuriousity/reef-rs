//! Reading a measurement log (the format is documented at the top of `reef_core::measure`).
//!
//! The readers are forgiving on purpose. A line that does not parse (a torn last line after a
//! crash, say) is skipped. A log may have been written more than once for the same steps (after
//! a restart or a rollback); then for a step that appears more than once the row written
//! latest wins. Every directory's file for a day is read, in directory order and then day order,
//! and the rows are merged by step: a later row replaces an earlier one of the same step, and
//! earlier rows at other steps stay. So a later directory that holds only half of a day leaves
//! the other half of an earlier directory's day in place, and rows of an abandoned timeline at
//! steps the newer run never reached stay in the log. Rows are otherwise taken in step order.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use reef_core::config::STEPS_PER_DAY;
use reef_core::strain::Pigment;
use serde::Deserialize;

/// Which kinds of rows to keep; the others are not even parsed past their head.
#[derive(Clone, Copy, Default)]
pub struct Want {
    pub chem: bool,
    pub strains: bool,
    pub events: bool,
}

/// What the experiments need of a `chem` row: pool (open-water) concentrations in mol/m3,
/// pH on the total scale, light at the water surface as photon flux over all bands but the first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chem {
    pub o2: f64,
    pub ph: f64,
    pub par_surface: f64,
}

/// One strain in a `strains` row. `carbon` is the strain's whole carbon in mol C: in the open
/// water (`pool_c`) plus attached (`pore_c`, summed over slots, rock insides included).
#[derive(Clone, Debug, PartialEq)]
pub struct StrainRow {
    pub id: u32,
    pub parent: Option<u32>,
    pub abilities: u8,
    pub pigment: Pigment,
    pub carbon: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EventKind {
    Born,
    Extinct,
    Culled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LogEvent {
    pub step: u64,
    pub kind: EventKind,
    pub id: u32,
}

/// The rows read, keyed by step so that a step written twice counts once.
#[derive(Default)]
pub struct Log {
    pub chem: BTreeMap<u64, Chem>,
    pub strains: BTreeMap<u64, Vec<StrainRow>>,
    pub events: BTreeSet<LogEvent>,
    /// How many `event` rows were read (every kind, commands included, repeats counted). If this
    /// is 0 the log holds no events, and counts of births and departures are not known.
    pub event_rows: u64,
}

#[derive(Deserialize)]
struct Head {
    step: u64,
    kind: String,
}

#[derive(Deserialize)]
struct ChemRow {
    #[serde(rename = "O2")]
    o2: f64,
    ph: f64,
    par_surface: f64,
}

#[derive(Deserialize)]
struct StrainsRow {
    strains: Vec<RawStrain>,
}

#[derive(Deserialize)]
struct RawStrain {
    id: u32,
    parent: Option<u32>,
    abilities: u8,
    pigment: Pigment,
    pool_c: f64,
    pore_c: f64,
}

#[derive(Deserialize)]
struct EventRow {
    event: EventBody,
}

#[derive(Deserialize)]
enum EventBody {
    Born { id: u32, step: u64 },
    Extinct { id: u32, step: u64 },
    Culled { id: u32, step: u64 },
    Command {},
}

pub fn day_of(step: u64) -> u64 {
    step / STEPS_PER_DAY
}

fn day_of_file(name: &str) -> Option<u64> {
    name.strip_prefix("measurements-day-")?.strip_suffix(".jsonl")?.parse().ok()
}

/// Reads the day files of `dirs` (days within `days`, if given; inclusive) into one log.
pub fn read(dirs: &[PathBuf], days: Option<(u64, u64)>, want: Want) -> Result<Log, String> {
    if dirs.is_empty() {
        return Err("no log directory given".into());
    }
    let mut files: Vec<PathBuf> = Vec::new();
    for dir in dirs {
        let mut in_dir: BTreeMap<u64, PathBuf> = BTreeMap::new();
        let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let mut found = 0;
        for entry in entries {
            let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
            if let Some(day) = entry.file_name().to_str().and_then(day_of_file) {
                found += 1;
                if days.is_none_or(|(a, b)| (a..=b).contains(&day)) {
                    in_dir.insert(day, entry.path());
                }
            }
        }
        files.extend(in_dir.into_values());
        if found == 0 {
            return Err(format!("{}: no measurement day files (measurements-day-NNNNNN.jsonl)", dir.display()));
        }
    }
    let mut log = Log::default();
    for path in &files {
        read_file(path, want, &mut log)?;
    }
    Ok(log)
}

fn read_file(path: &Path, want: Want, log: &mut Log) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // lossy: a torn multi-byte character at the end must not lose the file
    let text = String::from_utf8_lossy(&bytes);
    for line in text.lines() {
        let Ok(head) = serde_json::from_str::<Head>(line) else { continue };
        match head.kind.as_str() {
            "chem" if want.chem => {
                if let Ok(r) = serde_json::from_str::<ChemRow>(line) {
                    log.chem.insert(head.step, Chem { o2: r.o2, ph: r.ph, par_surface: r.par_surface });
                }
            }
            "strains" if want.strains => {
                if let Ok(r) = serde_json::from_str::<StrainsRow>(line) {
                    let rows = r
                        .strains
                        .into_iter()
                        .map(|s| StrainRow {
                            id: s.id,
                            parent: s.parent,
                            abilities: s.abilities,
                            pigment: s.pigment,
                            carbon: s.pool_c + s.pore_c,
                        })
                        .collect();
                    log.strains.insert(head.step, rows);
                }
            }
            "event" if want.events => {
                if let Ok(r) = serde_json::from_str::<EventRow>(line) {
                    log.event_rows += 1;
                    let (kind, id, step) = match r.event {
                        EventBody::Born { id, step } => (EventKind::Born, id, step),
                        EventBody::Extinct { id, step } => (EventKind::Extinct, id, step),
                        EventBody::Culled { id, step } => (EventKind::Culled, id, step),
                        EventBody::Command {} => continue,
                    };
                    log.events.insert(LogEvent { step, kind, id });
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Test support: hand-written logs.
#[cfg(test)]
pub mod testlog {
    use std::path::{Path, PathBuf};

    pub fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("reef-log-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    pub fn write_day(dir: &Path, day: u64, lines: &[String]) {
        let mut text = lines.join("\n");
        text.push('\n');
        std::fs::write(dir.join(format!("measurements-day-{day:06}.jsonl")), text).unwrap();
    }

    pub fn chem(step: u64, o2: f64, ph: f64, par: f64) -> String {
        format!(r#"{{"kind":"chem","step":{step},"O2":{o2},"ph":{ph},"par_surface":{par},"Tan":0.0}}"#)
    }
}
