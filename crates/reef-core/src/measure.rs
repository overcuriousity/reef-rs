//! The measurement log: what the tank's chemistry and strains were, and what happened.
//!
//! JSON Lines, one file per tank day. Each row has `step` and `kind`:
//! `chem` every minute of tank time, `strains` every ten minutes, `inventory` every hour,
//! and `event` whenever something happens. The log is what the cause of any later surprise
//! is traced with, so it only ever appends.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::carbonate::solve;
use crate::config::STEPS_PER_DAY;
use crate::dynamics::Event;
use crate::fields::Field;
use crate::world::World;

const CHEM_EVERY: u64 = 6;
const STRAINS_EVERY: u64 = 60;
const INVENTORY_EVERY: u64 = 360;

pub struct LogWriter {
    dir: PathBuf,
    /// The tank day of the open file, and the file.
    current: Option<(u64, BufWriter<File>)>,
}

fn event_step(e: &Event) -> u64 {
    match e {
        Event::Born { step, .. }
        | Event::Extinct { step, .. }
        | Event::Culled { step, .. }
        | Event::Command { step, .. }
        | Event::FlowRefreshed { step }
        | Event::CoralDied { step, .. }
        | Event::CoralGrew { step, .. }
        | Event::CoralShrank { step, .. }
        | Event::SkeletonBecameRock { step, .. } => *step,
    }
}

impl LogWriter {
    /// Opens a log in `dir`, creating the directory if needed.
    pub fn open(dir: &Path) -> std::io::Result<LogWriter> {
        std::fs::create_dir_all(dir)?;
        Ok(LogWriter { dir: dir.to_path_buf(), current: None })
    }

    fn file_for(&mut self, day: u64) -> std::io::Result<&mut BufWriter<File>> {
        if self.current.as_ref().map(|(d, _)| *d) != Some(day) {
            if let Some((_, mut old)) = self.current.take() {
                old.flush()?;
            }
            let path = self.dir.join(format!("measurements-day-{day:06}.jsonl"));
            let file = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
            self.current = Some((day, BufWriter::new(file)));
        }
        Ok(&mut self.current.as_mut().expect("just opened").1)
    }

    /// Writes a free-text note, for example that a run started. Doing this first also shows
    /// at once whether the log can be written at all.
    pub fn note(&mut self, step: u64, text: &str) -> std::io::Result<()> {
        let out = self.file_for(step / STEPS_PER_DAY)?;
        writeln!(out, "{}", json!({ "step": step, "kind": "note", "text": text }))?;
        out.flush()
    }

    /// Writes out anything still buffered. Every row is written out when it is logged, so this
    /// only matters to a caller that wants the log on disk before it goes on.
    pub fn flush(&mut self) -> std::io::Result<()> {
        match self.current.as_mut() {
            Some((_, out)) => out.flush(),
            None => Ok(()),
        }
    }

    /// Writes out anything still buffered and asks the system to put the open file on disk.
    /// Slow: for the moments a program saves its state, never once per step.
    pub fn sync(&mut self) -> std::io::Result<()> {
        match self.current.as_mut() {
            Some((_, out)) => {
                out.flush()?;
                out.get_ref().sync_data()
            }
            None => Ok(()),
        }
    }

    /// Records the world as it stands, and the events since the last call. Call once per
    /// step, before the step is taken.
    pub fn record(&mut self, world: &World, events: &[Event]) -> std::io::Result<()> {
        let step = world.step;
        let chem = step.is_multiple_of(CHEM_EVERY);
        if !chem && events.is_empty() {
            return Ok(());
        }
        let out = self.file_for(step / STEPS_PER_DAY)?;
        for e in events {
            writeln!(out, "{}", json!({ "step": event_step(e), "kind": "event", "event": e }))?;
        }
        if chem {
            let conc = world.conc_pool();
            let ph = &world.params.physics;
            let carb = solve(
                conc[Field::Dic as usize],
                conc[Field::Alk as usize],
                conc[Field::Ca as usize],
                world.temp_c,
                ph.salinity,
                ph.rho_sw,
            );
            let lamp = world.lamp_at(step);
            let mut row = serde_json::Map::new();
            row.insert("step".into(), json!(step));
            row.insert("kind".into(), json!("chem"));
            for f in Field::ALL {
                row.insert(f.name().into(), json!(conc[f as usize]));
            }
            row.insert("ph".into(), json!(carb.ph_total));
            row.insert("omega_arag".into(), json!(carb.omega_arag));
            row.insert("temp_c".into(), json!(world.temp_c));
            row.insert("par_surface".into(), json!(lamp[1..].iter().sum::<f64>()));
            row.insert("moon_lit".into(), json!(crate::light::moon_lit(world.clock.unix_s(step))));
            writeln!(out, "{}", serde_json::Value::Object(row))?;
        }
        if step.is_multiple_of(STRAINS_EVERY) {
            let strains: Vec<_> = world
                .reg
                .strains
                .iter()
                .map(|s| {
                    json!({
                        "id": s.id,
                        "parent": s.parent,
                        "abilities": s.abilities,
                        "pigment": s.pigment,
                        "pool_c": s.pool_c,
                        "pore_c": s.pore_c.iter().sum::<f64>(),
                    })
                })
                .collect();
            writeln!(out, "{}", json!({ "step": step, "kind": "strains", "strains": strains }))?;
        }
        if step.is_multiple_of(INVENTORY_EVERY) {
            let inv = world.inventory();
            writeln!(
                out,
                "{}",
                json!({
                    "step": step, "kind": "inventory",
                    "c": inv.c, "n": inv.n, "p": inv.p, "o": inv.o, "ca": inv.ca,
                    "imported": world.ledger.imported, "exported": world.ledger.exported,
                    "water_o": world.ledger.water_o,
                })
            )?;
        }
        out.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::equipment::Command;
    use crate::testutil::{small_world, temp_dir};

    fn rows(dir: &std::path::Path, day: u64) -> Vec<serde_json::Value> {
        let path = dir.join(format!("measurements-day-{day:06}.jsonl"));
        std::fs::read_to_string(path)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).expect("every row is valid JSON"))
            .collect()
    }

    fn of_kind<'a>(rows: &'a [serde_json::Value], kind: &str) -> Vec<&'a serde_json::Value> {
        rows.iter().filter(|r| r["kind"] == kind).collect()
    }

    #[test]
    fn flush_works_before_and_after_rows() {
        let dir = temp_dir("log-flush");
        let mut log = LogWriter::open(&dir).unwrap();
        log.flush().unwrap();
        let w = small_world(1);
        log.record(&w, &[]).unwrap();
        log.flush().unwrap();
        assert_eq!(of_kind(&rows(&dir, 0), "chem").len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_works_before_and_after_rows() {
        let dir = temp_dir("log-sync");
        let mut log = LogWriter::open(&dir).unwrap();
        log.sync().unwrap();
        let w = small_world(1);
        log.record(&w, &[]).unwrap();
        log.sync().unwrap();
        assert_eq!(of_kind(&rows(&dir, 0), "chem").len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn log_cadence_and_schema() {
        let dir = temp_dir("cadence");
        let mut w = small_world(3);
        let mut log = LogWriter::open(&dir).unwrap();
        w.apply(Command::Feed { grams: 0.5 }).unwrap();
        // an hour of steps; the log only reads the world, so the counter is moved, not stepped
        for _ in 0..360 {
            let events = w.drain_events();
            log.record(&w, &events).unwrap();
            w.step += 1;
        }
        drop(log);
        let rows = rows(&dir, 0);
        assert_eq!(of_kind(&rows, "chem").len(), 60);
        assert_eq!(of_kind(&rows, "strains").len(), 6);
        assert_eq!(of_kind(&rows, "inventory").len(), 1);
        let chem = of_kind(&rows, "chem")[1];
        assert_eq!(chem["step"], 6);
        for key in
            ["O2", "Tan", "No2", "No3", "Po4", "Alk", "DomLC", "PomC", "ph", "omega_arag", "temp_c", "par_surface"]
        {
            assert!(chem[key].is_number(), "chem row lacks {key}: {chem}");
        }
        assert!((chem["ph"].as_f64().unwrap() - 8.0).abs() < 0.5);
        let strains = of_kind(&rows, "strains")[0];
        let list = strains["strains"].as_array().unwrap();
        assert_eq!(list.len(), 8);
        for key in ["id", "abilities", "pigment", "pool_c", "pore_c"] {
            assert!(!list[0][key].is_null(), "strain entry lacks {key}");
        }
        assert!(list[0]["parent"].is_null(), "a seed has no parent");
        let inv = of_kind(&rows, "inventory")[0];
        for key in ["c", "n", "p", "o", "ca", "imported", "exported", "water_o"] {
            assert!(!inv[key].is_null(), "inventory row lacks {key}");
        }
        let events = of_kind(&rows, "event");
        assert_eq!(events.len(), 1);
        assert!(events[0]["event"].to_string().contains("Feed"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn log_rotates_at_the_tank_day() {
        let dir = temp_dir("rotate");
        let mut w = small_world(3);
        w.step = 8640 - 12; // jump close to the end of day 0; the log only reads the world
        let mut log = LogWriter::open(&dir).unwrap();
        for _ in 0..24 {
            log.record(&w, &[]).unwrap();
            w.step += 1;
        }
        drop(log);
        assert_eq!(of_kind(&rows(&dir, 0), "chem").len(), 2);
        let day1 = rows(&dir, 1);
        assert_eq!(of_kind(&day1, "chem").len(), 2);
        assert_eq!(day1[0]["step"], 8640);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn notes_are_written_at_once() {
        let dir = temp_dir("note");
        let mut log = LogWriter::open(&dir).unwrap();
        log.note(8641, "run started").unwrap();
        let rows = rows(&dir, 1); // read while the log is still open
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["kind"], "note");
        assert_eq!(rows[0]["text"], "run started");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reopening_appends() {
        let dir = temp_dir("append");
        let w = small_world(3);
        for _ in 0..2 {
            let mut log = LogWriter::open(&dir).unwrap();
            log.record(&w, &[]).unwrap();
        }
        assert_eq!(of_kind(&rows(&dir, 0), "chem").len(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_directory_is_created_and_a_file_in_the_way_is_an_error() {
        let dir = temp_dir("mkdir");
        assert!(LogWriter::open(&dir.join("a/b")).is_ok());
        std::fs::write(dir.join("file"), b"x").unwrap();
        assert!(LogWriter::open(&dir.join("file")).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
