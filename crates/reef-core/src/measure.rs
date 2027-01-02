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
use crate::strain::Ability;
use crate::world::World;

/// Mutually exclusive primary functional group of a microbial strain by ability bits:
/// `Shell` → `"diatoms"`, `Photo` → `"phototrophs"`, `Graze` → `"grazers"`,
/// `AmmOx | NitOx` → `"nitrifiers"`, `Denit` → `"denitrifiers"`,
/// `AerobicHet` → `"heterotrophs"`, else `"other"`.
pub fn microbe_group(abilities: u8) -> &'static str {
    let has = |a: Ability| (abilities & (1u8 << (a as u8))) != 0;
    if has(Ability::Shell) {
        "diatoms"
    } else if has(Ability::Photo) {
        "phototrophs"
    } else if has(Ability::Graze) {
        "grazers"
    } else if has(Ability::AmmOx) || has(Ability::NitOx) {
        "nitrifiers"
    } else if has(Ability::Denit) {
        "denitrifiers"
    } else if has(Ability::AerobicHet) {
        "heterotrophs"
    } else {
        "other"
    }
}

/// Ordered microbe group keys and display labels.
pub const MICROBE_GROUPS: [(&str, &str); 7] = [
    ("diatoms", "Diatoms"),
    ("phototrophs", "Phototrophs"),
    ("grazers", "Grazers"),
    ("nitrifiers", "Nitrifiers"),
    ("denitrifiers", "Denitrifiers"),
    ("heterotrophs", "Aerobic heterotrophs"),
    ("other", "Other microbes"),
];

/// One daily summary row (`"kind": "species_day"`) for the measurement log and `/api/living`.
pub fn species_day_row(world: &World) -> serde_json::Value {
    let corals: Vec<serde_json::Value> = world
        .corals
        .species
        .iter()
        .enumerate()
        .map(|(i, sp)| {
            let mut colonies = 0u32;
            let mut dead_colonies = 0u32;
            let mut cells = 0usize;
            let mut patches = 0usize;
            let mut carbon_c = 0.0f64;
            let mut skeleton_mol = 0.0f64;
            for c in world.corals.colonies.iter().filter(|c| usize::from(c.species) == i) {
                if c.alive {
                    colonies += 1;
                    cells += c.cells.len();
                    patches += c.cells.iter().filter(|k| k.host_c > 0.0).count();
                    carbon_c += c.tissue_c() + c.reserve_c;
                } else {
                    dead_colonies += 1;
                }
                skeleton_mol += c.skeleton_mol;
            }
            let adrift = world.corals.adrift.iter().filter(|p| usize::from(p.species) == i).count() as u32;
            for p in world.corals.adrift.iter().filter(|p| usize::from(p.species) == i) {
                carbon_c += p.host_c + p.sym_c + p.reserve_c;
            }
            let d = world.corals.species_yesterday(i);
            json!({
                "name": sp.name,
                "colonies": colonies,
                "dead_colonies": dead_colonies,
                "adrift": adrift,
                "cells": cells,
                "patches": patches,
                "carbon_c": carbon_c,
                "skeleton_mol": skeleton_mol,
                "fixed_c": d.fixed_c,
                "burnt_c": d.burnt_c,
                "eaten_c": d.eaten_c,
                "spawned": d.spawned,
                "split": d.split,
                "died": d.died,
            })
        })
        .collect();

    let animals: Vec<serde_json::Value> = world
        .animals
        .defs
        .iter()
        .enumerate()
        .map(|(i, def)| {
            let sp = i as u16;
            let rep = f64::from(def.represents);
            let mut visible = 0.0f64;
            let mut carbon_c = 0.0f64;
            for a in world
                .animals
                .list
                .iter()
                .chain(world.animals.foragers.iter().map(|f| &f.a))
                .filter(|a| a.species == sp)
            {
                visible += rep;
                carbon_c += a.carbon();
            }
            let mut hidden = 0.0f64;
            for p in world.animals.pools.iter().filter(|p| p.species == sp) {
                hidden += p.heads();
                carbon_c += p.carbon();
            }
            let larvae: f64 = world
                .animals
                .water
                .cohorts
                .iter()
                .filter(|c| c.species == sp)
                .map(|c| {
                    carbon_c += c.carbon();
                    c.eggs + c.larvae + c.settled
                })
                .sum();
            let d = world.animals.species_yesterday(i);
            json!({
                "name": def.name,
                "heads": visible + hidden,
                "visible_heads": visible,
                "hidden_heads": hidden,
                "larvae": larvae,
                "carbon_c": carbon_c,
                "eaten_c": d.eaten_c,
                "burnt_c": d.burnt_c,
                "born": d.born,
                "died": d.died + d.caught + d.exported,
                "eggs": d.eggs,
                "settled": d.settled,
            })
        })
        .collect();

    let mut group_strains = [0u32; 7];
    let mut group_c = [0.0f64; 7];
    let mut group_pool_c = [0.0f64; 7];
    for s in &world.reg.strains {
        let tot = s.total_c();
        if !(tot > 0.0) {
            continue;
        }
        let key = microbe_group(s.abilities);
        if let Some(idx) = MICROBE_GROUPS.iter().position(|&(k, _)| k == key) {
            group_strains[idx] += 1;
            group_c[idx] += tot;
            group_pool_c[idx] += s.pool_c;
        }
    }
    let microbes: Vec<serde_json::Value> = MICROBE_GROUPS
        .iter()
        .enumerate()
        .filter(|&(idx, &(key, _))| key != "other" || group_strains[idx] > 0)
        .map(|(idx, &(key, _))| {
            json!({
                "group": key,
                "strains": group_strains[idx],
                "carbon_c": group_c[idx],
                "pool_c": group_pool_c[idx],
            })
        })
        .collect();

    json!({
        "step": world.step,
        "day": world.step / STEPS_PER_DAY,
        "kind": "species_day",
        "corals": corals,
        "animals": animals,
        "microbes": microbes,
    })
}

const CHEM_EVERY: u64 = 6;
const STRAINS_EVERY: u64 = 60;
const INVENTORY_EVERY: u64 = 360;
/// A row per coral colony is written on every `CORALS_EVERY`th step (ten minutes).
const CORALS_EVERY: u64 = 60;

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
        | Event::FlowRefreshed { step, .. }
        | Event::PumpMoved { step, .. }
        | Event::CoralDied { step, .. }
        | Event::CoralGrew { step, .. }
        | Event::CoralShrank { step, .. }
        | Event::SkeletonBecameRock { step, .. }
        | Event::CoralAdded { step, .. }
        | Event::CoralRemoved { step, .. }
        | Event::CoralSpawned { step, .. }
        | Event::CoralSplit { step, .. }
        | Event::CoralAttacked { step, .. }
        | Event::PieceLetGo { step, .. }
        | Event::PieceAttached { step, .. }
        | Event::PieceLost { step, .. }
        | Event::AnimalAdded { step, .. }
        | Event::AnimalRemoved { step, .. }
        | Event::PolypTorn { step, .. }
        | Event::PolypDied { step, .. }
        | Event::CoralNipped { step, .. } => *step,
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
            // the prey the corals meet, for the coral hatchery's side world
            if world.corals.colonies.iter().any(|c| c.alive && !world.corals.is_anemone(c)) {
                writeln!(out, "{}", json!({ "step": step, "kind": "coral_prey", "c_m3": world.coral_prey_c_m3() }))?;
            }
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
        if step.is_multiple_of(CORALS_EVERY) && !world.corals.colonies.is_empty() {
            let colonies: Vec<_> = world
                .corals
                .colonies
                .iter()
                .map(|c| {
                    let n = c.cells.len().max(1) as f64;
                    let mean = |of: &dyn Fn(&crate::coral::CoralCell) -> f32| {
                        c.cells.iter().map(|k| of(k) as f64).sum::<f64>() / n
                    };
                    json!({
                        "id": c.id,
                        "species": world.corals.species[c.species as usize].name,
                        "layer": c.layer,
                        "alive": c.alive,
                        "cells": c.cells.len(),
                        "patches": c.cells.iter().filter(|k| k.host_c > 0.0).count(),
                        "host_c": c.cells.iter().map(|k| k.host_c).sum::<f64>(),
                        "sym_c": c.cells.iter().map(|k| k.sym_c).sum::<f64>(),
                        "reserve_c": c.reserve_c,
                        "skeleton_mol": c.skeleton_mol,
                        "depth_m": c.depth_m,
                        "ext_mean": mean(&|k| k.ext),
                        "stress_mean": mean(&|k| k.stress),
                        "pulse_mean": mean(&|k| k.pulse),
                    })
                })
                .collect();
            // the totals of the tank day before this one (`Corals::yesterday`), mol C
            let day = world.corals.yesterday;
            let day = json!({ "fixed_c": day.fixed_c, "burnt_c": day.burnt_c, "eaten_c": day.eaten_c });
            writeln!(out, "{}", json!({ "step": step, "kind": "corals", "day": day, "colonies": colonies }))?;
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
        if step > 0 && step.is_multiple_of(STEPS_PER_DAY) {
            writeln!(out, "{}", species_day_row(world))?;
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

    fn rows_of(dir: &std::path::Path) -> Vec<serde_json::Value> {
        rows(dir, 0)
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
    fn the_log_carries_a_row_per_colony() {
        let dir = temp_dir("coral-rows");
        let mut w = crate::testutil::coral_world(3);
        w.corals.yesterday = crate::coral::DayTotals { fixed_c: 3.0, burnt_c: 2.0, eaten_c: 0.5 };
        w.corals.today.fixed_c = 9.0; // the day under way is not logged
        let mut log = LogWriter::open(&dir).unwrap();
        w.drain_events();
        for _ in 0..120 {
            log.record(&w, &[]).unwrap();
            w.step += 1;
        }
        drop(log);
        let rows = rows(&dir, 0);
        let corals = of_kind(&rows, "corals");
        assert_eq!(corals.len(), 2, "every 60 steps");
        assert_eq!(corals[1]["step"], 60);
        assert_eq!(corals[0]["day"], json!({ "fixed_c": 3.0, "burnt_c": 2.0, "eaten_c": 0.5 }));
        let list = corals[0]["colonies"].as_array().unwrap();
        assert_eq!(list.len(), 3);
        for key in [
            "id",
            "species",
            "layer",
            "alive",
            "cells",
            "patches",
            "host_c",
            "sym_c",
            "reserve_c",
            "skeleton_mol",
            "depth_m",
            "ext_mean",
            "stress_mean",
            "pulse_mean",
        ] {
            assert!(!list[0][key].is_null(), "a colony's entry lacks {key}: {}", list[0]);
        }
        assert_eq!(list[0]["species"], "pocillopora_damicornis");
        assert_eq!((&list[0]["layer"], &list[2]["layer"]), (&json!("Rock"), &json!("Front")));
        assert_eq!(list[0]["cells"], crate::testutil::disc_cells(crate::testutil::pocillopora_radius(&w)));
        assert_eq!(list[1]["cells"], 12);
        assert!(list[0]["skeleton_mol"].as_f64().unwrap() > 0.0);
        assert_eq!(list[1]["skeleton_mol"].as_f64().unwrap(), 0.0);
        assert_eq!(list[0]["alive"], true);
        // a tank without corals writes no such row
        let bare_dir = temp_dir("coral-rows-none");
        let bare = small_world(3);
        let mut log = LogWriter::open(&bare_dir).unwrap();
        log.record(&bare, &[]).unwrap();
        drop(log);
        let bare_rows = rows_of(&bare_dir);
        assert!(of_kind(&bare_rows, "corals").is_empty());
        std::fs::remove_dir_all(dir).unwrap();
        std::fs::remove_dir_all(bare_dir).unwrap();
    }

    #[test]
    fn coral_events_are_logged_with_their_step() {
        use crate::config::Layer;
        use crate::equipment::BrainChoice;
        let dir = temp_dir("coral-events");
        let mut w = small_world(3);
        let mut log = LogWriter::open(&dir).unwrap();
        let (x, y) = crate::testutil::shop_site(&w, 1, Layer::Front, 0, 0);
        w.step = 7;
        w.apply(Command::AddCoral {
            species: "pulsing_xenia".into(),
            form: w.corals.species[1].forms[0].name.clone(),
            brain: BrainChoice::Naive,
            layer: Layer::Front,
            x,
            y,
        })
        .unwrap();
        let id = w.corals.colonies[0].id;
        w.step = 9;
        w.apply(Command::Disturb { layer: Layer::Front, x, y, radius_cells: 3 }).unwrap();
        w.apply(Command::RemoveCoral { id }).unwrap();
        let events = w.drain_events();
        log.record(&w, &events).unwrap();
        drop(log);
        let rows = rows(&dir, 0);
        let events: Vec<String> = of_kind(&rows, "event").iter().map(|r| r.to_string()).collect();
        let at = |what: &str| -> u64 {
            let row = of_kind(&rows, "event").into_iter().find(|r| r["event"].to_string().contains(what));
            row.unwrap_or_else(|| panic!("no {what} among {events:?}"))["step"].as_u64().unwrap()
        };
        assert_eq!(at("CoralAdded"), 7);
        assert_eq!(at("CoralRemoved"), 9);
        assert_eq!(at("Disturb"), 9, "the command itself is logged too");
        assert!(events.iter().any(|e| e.contains("pulsing_xenia")));
        // the other coral events carry their step as well
        for e in [
            Event::CoralGrew { id: 1, step: 11, cells: 5 },
            Event::CoralShrank { id: 1, step: 12, cells: 3 },
            Event::CoralDied { id: 1, step: 13, cause: "x".into() },
            Event::SkeletonBecameRock { step: 14, layer: Layer::Rock, cells: 2 },
            Event::FlowRefreshed { step: 15, iterations: 100, converged: true },
        ] {
            let want = match &e {
                Event::CoralGrew { step, .. } | Event::CoralShrank { step, .. } | Event::CoralDied { step, .. } => {
                    *step
                }
                Event::SkeletonBecameRock { step, .. } | Event::FlowRefreshed { step, .. } => *step,
                _ => unreachable!(),
            };
            assert_eq!(event_step(&e), want);
        }
        // breeding is an event row with the parent and the child
        let spawned = Event::CoralSpawned { parent: 1, child: 2, step: 16 };
        assert_eq!(event_step(&spawned), 16);
        assert_eq!(serde_json::to_value(&spawned).unwrap()["CoralSpawned"]["child"], 2);
        let split = Event::CoralSplit { parent: 1, child: 3, step: 17 };
        assert_eq!(event_step(&split), 17);
        assert_eq!(serde_json::to_value(&split).unwrap()["CoralSplit"]["parent"], 1);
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

    #[test]
    fn microbe_group_precedence_is_mutually_exclusive() {
        use crate::strain::Ability;
        let bit = |a: Ability| 1u8 << (a as u8);
        assert_eq!(microbe_group(bit(Ability::Photo) | bit(Ability::Shell)), "diatoms");
        assert_eq!(microbe_group(bit(Ability::Photo) | bit(Ability::NFix)), "phototrophs");
        assert_eq!(microbe_group(bit(Ability::Graze)), "grazers");
        assert_eq!(microbe_group(bit(Ability::AmmOx)), "nitrifiers");
        assert_eq!(microbe_group(bit(Ability::NitOx)), "nitrifiers");
        assert_eq!(microbe_group(bit(Ability::AerobicHet) | bit(Ability::Denit)), "denitrifiers");
        assert_eq!(microbe_group(bit(Ability::AerobicHet)), "heterotrophs");
        assert_eq!(microbe_group(bit(Ability::NFix)), "other");
        assert_eq!(microbe_group(0), "other");
    }

    #[test]
    fn species_day_row_is_written_at_day_boundary_with_pools() {
        let dir = temp_dir("species-day");
        let mut w = crate::testutil::coral_world(3);
        w.step = STEPS_PER_DAY;
        let mut log = LogWriter::open(&dir).unwrap();
        log.record(&w, &[]).unwrap();
        drop(log);
        let day1 = rows(&dir, 1);
        let sd = of_kind(&day1, "species_day");
        assert_eq!(sd.len(), 1, "one species_day row at step STEPS_PER_DAY");
        assert!(sd[0]["corals"].is_array());
        assert!(sd[0]["animals"].is_array());
        let microbes = sd[0]["microbes"].as_array().unwrap();
        let sum_c: f64 = microbes.iter().map(|m| m["carbon_c"].as_f64().unwrap()).sum();
        let real_c: f64 = w.reg.strains.iter().map(|s| s.total_c()).sum();
        assert!((sum_c - real_c).abs() <= 1e-12 * real_c.max(1.0), "microbes sum {sum_c} vs {real_c}");
        // verify hidden copepods in pools are counted in animals entry
        let tisbe = sd[0]["animals"].as_array().unwrap().iter().find(|a| a["name"] == "tisbe").unwrap();
        let expected_heads: f64 = w.animals.list.iter().filter(|a| a.species == 0).count() as f64
            + w.animals.pools.iter().filter(|p| p.species == 0).map(|p| p.heads()).sum::<f64>();
        assert!((tisbe["heads"].as_f64().unwrap() - expected_heads).abs() < 1e-6);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_format_33_roundtrip() {
        assert_eq!(crate::save::VERSION, 33);
        let dir = temp_dir("save28");
        let path = dir.join("world.reef");
        let w = crate::testutil::coral_world(3);
        crate::save::save(&w, &path).unwrap();
        let loaded = crate::save::load(&path).unwrap();
        assert_eq!(loaded.step, w.step);
        assert_eq!(loaded.corals.colonies.len(), w.corals.colonies.len());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
