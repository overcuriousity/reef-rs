//! A tank's life cycle as operations on the data directory: archiving the live tank, putting
//! a new, imported or archived one in its place, and the server's own record (`server.json`).
//! Every operation here runs while no simulation thread uses the directory.
//!
//! The archive: `archive/<UTC time>-day<N>/` holds a tank's `world.reef`, its `log/` and a
//! `note.json`. A tank's daily copies are deleted when it is archived: the archived world is
//! its restore point. An entry is built as `archive/<id>.tmp/` and renamed last, so a start
//! that finds a `.tmp` entry and no live file puts the tank back (`recover`).

use std::path::{Path, PathBuf};

use reef_core::World;
use reef_core::save::{self, VERSION};
use serde::{Deserialize, Serialize};

use super::store::{holds_tank, live_file_in};

/// The largest tank file an import takes.
pub const MAX_IMPORT_BYTES: usize = 64 * 1024 * 1024;
const SERVER_JSON: &str = "server.json";
const ARCHIVE: &str = "archive";
const NOTE: &str = "note.json";
/// In an entry whose run-in was unfinished: its `RunInState`, to take it up again.
const RUN_IN: &str = "run-in.json";

/// A run-in under way or failed: the step it started at, the days in a row that ammonia and
/// nitrite were clear, and whether it ended without success.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunInState {
    pub started_step: u64,
    pub clear_days: u32,
    pub failed: bool,
}

/// The server's record beside the tank: whether the equipment was set for live running, and
/// the run-in if one is under way or failed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ServerJson {
    #[serde(default)]
    pub adopted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_in: Option<RunInState>,
}

/// The record of `dir`; the default if it is missing or cannot be read.
pub fn read_server_json(dir: &Path) -> ServerJson {
    std::fs::read_to_string(dir.join(SERVER_JSON)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Writes the record through a temporary file, so a kill leaves the old or the new.
pub fn write_server_json(dir: &Path, s: &ServerJson) -> Result<(), String> {
    let path = dir.join(SERVER_JSON);
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string(s).expect("the record is plain data");
    std::fs::write(&tmp, text)
        .and_then(|()| std::fs::rename(&tmp, &path))
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Why a tank went to the archive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    NewAquarium,
    Import,
    Restore,
    AbandonedRunIn,
}

/// What an archive entry says about its tank.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArchiveNote {
    pub id: String,
    pub unix_s: i64,
    pub why: Why,
    pub litres: f64,
    pub tank_day: u64,
    pub colonies: usize,
    pub run_in_unfinished: bool,
}

/// `unix_s` as `YYYYMMDDTHHMMSSZ` (UTC).
pub fn utc_stamp(unix_s: i64) -> String {
    let (y, m, d) = utc_date(unix_s);
    let s = unix_s.rem_euclid(86400);
    format!("{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

/// The UTC date of `unix_s`: year, month, day.
pub fn utc_date(unix_s: i64) -> (i64, u32, u32) {
    // days since 1970-01-01 to a civil date (Howard Hinnant's algorithm)
    let z = unix_s.div_euclid(86400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn archive_dir(dir: &Path) -> PathBuf {
    dir.join(ARCHIVE)
}

fn io(what: &str, path: &Path) -> impl Fn(std::io::Error) -> String {
    let (what, path) = (what.to_string(), path.display().to_string());
    move |e| format!("cannot {what} {path}: {e}")
}

/// What moves into an archive entry beside the tank while it is made: the log, which stays,
/// and the daily copies and the server's record, which are cleared from the finished entry.
const STAGED: [&str; 3] = ["log", "copies", SERVER_JSON];

/// Clears a finished entry of what only travelled in it: the tank's daily copies and the
/// server's record.
fn clear_entry(entry: &Path) -> Result<(), String> {
    remove(&entry.join("copies"))?;
    remove(&entry.join(SERVER_JSON))
}

/// Removes a file or directory tree; a missing one is fine.
fn remove(path: &Path) -> Result<(), String> {
    let done = if path.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
    match done {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io("remove", path)(e)),
        _ => Ok(()),
    }
}

/// Moves the live tank of `dir` into a new archive entry: its `world.reef` and its `log/`,
/// with a note saying when and `why`, and whether its run-in was unfinished (`server.json`).
/// Its daily copies and `server.json` are deleted. `None`, and nothing done, if `dir` holds
/// no live file. On an error before the entry is complete the tank is put back.
pub fn archive_live(dir: &Path, why: Why, now_unix_s: i64) -> Result<Option<ArchiveNote>, String> {
    let live = live_file_in(dir);
    if !live.exists() {
        return Ok(None);
    }
    let world = super::store::load_current(&live).map_err(|e| super::store::load_error(&live, &e))?;
    let tank_day = world.step / reef_core::config::STEPS_PER_DAY;
    let mut id = format!("{}-day{tank_day}", utc_stamp(now_unix_s));
    let mut n = 1;
    while archive_dir(dir).join(&id).exists() {
        n += 1;
        id = format!("{}-day{tank_day}-{n}", utc_stamp(now_unix_s));
    }
    let note = ArchiveNote {
        id: id.clone(),
        unix_s: now_unix_s,
        why,
        litres: world.cfg.gross_litres(),
        tank_day,
        colonies: world.corals.colonies.iter().filter(|c| c.alive).count(),
        run_in_unfinished: read_server_json(dir).run_in.is_some(),
    };
    let tmp = archive_dir(dir).join(format!("{id}.tmp"));
    let made = (|| {
        std::fs::create_dir_all(&tmp).map_err(io("create", &tmp))?;
        let text = serde_json::to_string(&note).expect("the note is plain data");
        std::fs::write(tmp.join(NOTE), text).map_err(io("write", &tmp.join(NOTE)))?;
        if let Some(state) = read_server_json(dir).run_in {
            let text = serde_json::to_string(&state).expect("the state is plain data");
            std::fs::write(tmp.join(RUN_IN), text).map_err(io("write", &tmp.join(RUN_IN)))?;
        }
        // The copies and the record go into the entry with the tank and are cleared from it
        // once it is finished: a kill at any moment leaves the old tank whole (`recover` puts
        // it all back) or none, never a daily copy for a start to fall back to.
        for part in STAGED {
            if dir.join(part).exists() {
                std::fs::rename(dir.join(part), tmp.join(part)).map_err(io("move the tank's files to", &tmp))?;
            }
        }
        std::fs::rename(&live, tmp.join("world.reef")).map_err(io("move the tank to", &tmp))?;
        std::fs::rename(&tmp, archive_dir(dir).join(&id)).map_err(io("finish", &tmp))
    })();
    if let Err(e) = made {
        recover(dir)?;
        return Err(e);
    }
    clear_entry(&archive_dir(dir).join(&id))?;
    Ok(Some(note))
}

/// Undoes what a kill left half done: an archive entry still named `.tmp` gives its tank, log,
/// copies and record back if `dir` has no live file, and is removed; a finished entry that
/// still holds copies or a record (the kill came before they were cleared) is cleared. Run at
/// every start.
pub fn recover(dir: &Path) -> Result<(), String> {
    let Ok(entries) = std::fs::read_dir(archive_dir(dir)) else { return Ok(()) };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("tmp") {
            clear_entry(&path)?;
            continue;
        }
        // the tank's files moved in before the tank did: they go back whether or not it had
        let live = live_file_in(dir);
        if path.join("world.reef").exists() && !live.exists() {
            std::fs::rename(path.join("world.reef"), &live).map_err(io("put back", &live))?;
        }
        for part in STAGED {
            if path.join(part).exists() && !dir.join(part).exists() {
                std::fs::rename(path.join(part), dir.join(part)).map_err(io("put back", &dir.join(part)))?;
            }
        }
        remove(&path)?;
    }
    Ok(())
}

/// The archive's entries, newest first. Entries without a readable note are left out.
pub fn list_archive(dir: &Path) -> Vec<ArchiveNote> {
    let Ok(entries) = std::fs::read_dir(archive_dir(dir)) else { return Vec::new() };
    let mut notes: Vec<ArchiveNote> = entries
        .flatten()
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) != Some("tmp"))
        .filter_map(|e| serde_json::from_str(&std::fs::read_to_string(e.path().join(NOTE)).ok()?).ok())
        .collect();
    notes.sort_by(|a: &ArchiveNote, b| b.unix_s.cmp(&a.unix_s).then(b.id.cmp(&a.id)));
    notes
}

/// Makes `world` the tank of `dir`, which must hold none, with the server's record: in its
/// run-in if `run_in` says so, and `adopted` (already set for live running, so the start
/// leaves its equipment as it is) or not (the start switches the feeder's times and the
/// automatic water changes off).
pub fn install(dir: &Path, world: &World, run_in: Option<RunInState>, adopted: bool) -> Result<(), String> {
    if holds_tank(dir) {
        return Err(format!("{} already holds a tank", dir.display()));
    }
    std::fs::create_dir_all(dir).map_err(io("create", dir))?;
    write_server_json(dir, &ServerJson { adopted, run_in })?;
    let live = live_file_in(dir);
    reef_core::save(world, &live).map_err(|e| format!("cannot save {}: {e}", live.display()))
}

/// Says on standard error and as the first line of the tank's log in `dir` that its file was
/// carried over from the older format `from` (an import, a restored archive entry). The file
/// is in the current format already: `install` wrote it so.
pub fn note_carried_over(dir: &Path, world: &World, from: u32) {
    let note = format!("file format {from} upgraded to {VERSION}");
    eprintln!("reef: {note}");
    if let Err(e) = reef_core::LogWriter::open(&dir.join("log")).and_then(|mut log| log.note(world.step, &note)) {
        eprintln!("reef: cannot write that to the log: {e}");
    }
}

/// The tank in the bytes of an uploaded file: of the current format, or of an older one
/// carried over as `reef migrate` does without a settling run (then with the format it came
/// from). Refused: more than `MAX_IMPORT_BYTES`, anything that is no tank file, and a tank
/// whose shape or numbers the simulation cannot run on.
pub fn read_import(bytes: &[u8]) -> Result<(World, Option<u32>), String> {
    if bytes.len() > MAX_IMPORT_BYTES {
        return Err("the file is larger than 64 MB".into());
    }
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!("reef-import-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(io("create", &tmp))?;
    let read = read_import_in(&tmp, bytes);
    let _ = std::fs::remove_dir_all(&tmp);
    read
}

fn read_import_in(tmp: &Path, bytes: &[u8]) -> Result<(World, Option<u32>), String> {
    let file = tmp.join("in.reef");
    std::fs::write(&file, bytes).map_err(io("write", &file))?;
    let not_a_tank = |e: reef_core::SaveError| format!("this is not a tank file this program can read: {e}");
    let (world, from) = match save::load_any(&file).map_err(not_a_tank)? {
        (world, VERSION) => (world, None),
        (_, older) => {
            let out = tmp.join("out.reef");
            let opts = crate::migrate::MigrateOptions { settle_days: 0, keep_params: false, threads: Some(1) };
            crate::migrate::migrate(&file, &out, opts)?;
            (save::load(&out).map_err(not_a_tank)?, Some(older))
        }
    };
    world.check_shape().map_err(|e| format!("the tank in this file cannot be run: {e}"))?;
    world.check_finite().map_err(|e| format!("the tank in this file cannot be run: {e}"))?;
    Ok((world, from))
}

/// Puts the archived tank `id` in the live tank's place, with its log; the live tank is
/// archived first (`Why::Restore`). The entry leaves the archive. Its equipment stays as it
/// was saved, feeder times and automatic water changes included. A tank whose run-in was
/// unfinished takes it up again from where it stopped; an entry of an older file format is
/// carried over as an import is. Returns the entry's note.
pub fn restore_archive(dir: &Path, id: &str, now_unix_s: i64) -> Result<ArchiveNote, String> {
    let notes = list_archive(dir);
    let Some(note) = notes.into_iter().find(|n| n.id == id) else {
        return Err(format!("the archive has no entry {id}"));
    };
    let entry = archive_dir(dir).join(id);
    // read it before anything is moved: an entry that cannot be read changes nothing
    let bytes = std::fs::read(entry.join("world.reef")).map_err(io("read", &entry.join("world.reef")))?;
    let (world, from) = read_import(&bytes)?;
    let run_in = note.run_in_unfinished.then(|| {
        let state = std::fs::read_to_string(entry.join(RUN_IN)).ok().and_then(|t| serde_json::from_str(&t).ok());
        state.unwrap_or(RunInState { started_step: world.step, clear_days: 0, failed: false })
    });
    archive_live(dir, Why::Restore, now_unix_s)?;
    remove(&dir.join("log"))?;
    // a restored tank keeps its equipment exactly as it was saved (the owner, 2026-12-06);
    // one whose run-in is unfinished is set for live running when the run-in ends
    let adopted = run_in.is_none();
    install(dir, &world, run_in, adopted)?;
    if entry.join("log").exists() {
        std::fs::rename(entry.join("log"), dir.join("log")).map_err(io("move the log from", &entry))?;
    }
    if let Some(from) = from {
        note_carried_over(dir, &world, from);
    }
    remove(&entry)?;
    Ok(note)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_world::small;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("reef-lifecycle-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A data directory with the small tank of `seed`, a log file and a daily copy.
    fn with_tank(name: &str, seed: u64) -> PathBuf {
        let dir = temp(name);
        install(&dir, &small(seed, 0), None, false).unwrap();
        std::fs::create_dir_all(dir.join("log")).unwrap();
        std::fs::write(dir.join("log/a.jsonl"), "{}\n").unwrap();
        std::fs::create_dir_all(dir.join("copies")).unwrap();
        std::fs::copy(live_file_in(&dir), dir.join("copies/day-000001.reef")).unwrap();
        dir
    }

    fn seed_of(dir: &Path) -> u64 {
        reef_core::load(&live_file_in(dir)).unwrap().cfg.seed
    }

    #[test]
    fn archiving_moves_the_tank_and_its_log_and_deletes_its_copies() {
        let dir = with_tank("archive", 3);
        let note = archive_live(&dir, Why::Import, 1_800_000_000).unwrap().unwrap();
        assert!(!holds_tank(&dir));
        assert!(!dir.join("copies/day-000001.reef").exists());
        assert!(!dir.join("server.json").exists());
        let entry = dir.join("archive").join(&note.id);
        for file in ["world.reef", "log/a.jsonl", "note.json"] {
            assert!(entry.join(file).exists(), "{file}");
        }
        assert_eq!(note.id, "20270115T080000Z-day0");
        let listed = list_archive(&dir);
        assert_eq!(listed, [note]);
        assert_eq!((listed[0].why, listed[0].tank_day, listed[0].run_in_unfinished), (Why::Import, 0, false));
        assert!(listed[0].litres > 10.0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn archiving_nothing_is_none() {
        let dir = temp("nothing");
        assert_eq!(archive_live(&dir, Why::Import, 5).unwrap(), None);
        assert!(!dir.join("archive").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_unfinished_run_in_is_noted_and_resumes_on_restore() {
        let dir = with_tank("run-in", 3);
        let state = RunInState { started_step: 0, clear_days: 2, failed: false };
        write_server_json(&dir, &ServerJson { adopted: false, run_in: Some(state.clone()) }).unwrap();
        let note = archive_live(&dir, Why::AbandonedRunIn, 10).unwrap().unwrap();
        assert!(note.run_in_unfinished);
        assert!(!holds_tank(&dir));
        restore_archive(&dir, &note.id, 20).unwrap();
        assert_eq!(read_server_json(&dir).run_in, Some(state));
        assert!(list_archive(&dir).is_empty(), "the entry left the archive, and no tank was there to archive");
        assert!(dir.join("log/a.jsonl").exists(), "its log came back");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A restored tank keeps its equipment as it was saved: its record says it is already set
    /// for live running, so the start does not switch its feeder times and water changes off.
    #[test]
    fn a_restored_archive_keeps_its_feeder_times_and_water_changes() {
        let dir = with_tank("restore-keeps", 3);
        let old = archive_live(&dir, Why::NewAquarium, 10).unwrap().unwrap();
        install(&dir, &small(5, 0), None, false).unwrap();
        restore_archive(&dir, &old.id, 20).unwrap();
        assert!(read_server_json(&dir).adopted, "the start leaves its equipment alone");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A restored tank whose run-in was unfinished is set for live running when the run-in ends.
    #[test]
    fn a_restored_run_in_is_not_yet_set_for_live_running() {
        let dir = with_tank("restore-run-in", 3);
        let state = RunInState { started_step: 0, clear_days: 1, failed: false };
        write_server_json(&dir, &ServerJson { adopted: false, run_in: Some(state) }).unwrap();
        let old = archive_live(&dir, Why::NewAquarium, 10).unwrap().unwrap();
        restore_archive(&dir, &old.id, 20).unwrap();
        let record = read_server_json(&dir);
        assert!(record.run_in.is_some() && !record.adopted);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// An archive entry of an older format comes back in the current one, before it runs a
    /// step, and its log says that it was carried over.
    #[test]
    fn an_entry_of_an_older_format_is_restored_in_the_current_one_and_noted() {
        let dir = with_tank("restore-v7", 3);
        let old = archive_live(&dir, Why::NewAquarium, 10).unwrap().unwrap();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-v7.reef");
        let entry = dir.join("archive").join(&old.id);
        std::fs::copy(&fixture, entry.join("world.reef")).unwrap();
        install(&dir, &small(5, 0), None, false).unwrap();
        restore_archive(&dir, &old.id, 20).unwrap();
        let (_, format) = save::load_any(&live_file_in(&dir)).unwrap();
        assert_eq!(format, VERSION);
        let log: String = std::fs::read_dir(dir.join("log"))
            .unwrap()
            .flatten()
            .map(|e| std::fs::read_to_string(e.path()).unwrap_or_default())
            .collect();
        assert!(log.contains("file format 7 upgraded to 9"), "{log}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn restoring_archives_the_live_tank_first() {
        let dir = with_tank("restore", 3);
        let old = archive_live(&dir, Why::NewAquarium, 10).unwrap().unwrap();
        install(&dir, &small(5, 0), None, false).unwrap();
        restore_archive(&dir, &old.id, 20).unwrap();
        assert_eq!(seed_of(&dir), 3);
        let listed = list_archive(&dir);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].why, Why::Restore);
        let other = dir.join("archive").join(&listed[0].id).join("world.reef");
        assert_eq!(reef_core::load(&other).unwrap().cfg.seed, 5);
        assert!(restore_archive(&dir, "none", 30).unwrap_err().contains("no entry none"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_import_that_is_no_tank_is_refused() {
        assert!(read_import(b"not a tank").is_err());
        let dir = with_tank("import-bad", 3);
        let bytes = std::fs::read(live_file_in(&dir)).unwrap();
        assert!(read_import(&bytes[..bytes.len() / 2]).is_err(), "a truncated tank");
        let why = read_import(&vec![0; MAX_IMPORT_BYTES + 1]).err().unwrap();
        assert!(why.contains("64 MB"), "{why}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_import_of_the_current_format_loads() {
        let dir = with_tank("import-good", 3);
        let bytes = std::fs::read(live_file_in(&dir)).unwrap();
        let (world, from) = read_import(&bytes).unwrap();
        assert_eq!((world.cfg.seed, from), (3, None));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn install_refuses_a_directory_with_a_tank() {
        let dir = with_tank("install", 3);
        assert!(install(&dir, &small(5, 0), None, false).unwrap_err().contains("already holds a tank"));
        assert_eq!(seed_of(&dir), 3);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_half_made_archive_entry_is_undone() {
        let dir = with_tank("half", 3);
        let tmp = dir.join("archive/x.tmp");
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::rename(dir.join("log"), tmp.join("log")).unwrap();
        std::fs::rename(live_file_in(&dir), tmp.join("world.reef")).unwrap();
        std::fs::remove_dir_all(dir.join("copies")).unwrap();
        assert!(!holds_tank(&dir));
        recover(&dir).unwrap();
        assert!(holds_tank(&dir) && dir.join("log/a.jsonl").exists());
        assert!(!tmp.exists() && list_archive(&dir).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A kill at any moment of archiving leaves the old tank whole or none: its daily copies and
    /// the server's record travel inside the entry until it is finished, so a start never finds
    /// copies of a tank that is already in the archive.
    #[test]
    fn a_kill_while_archiving_leaves_the_old_tank_whole_or_none() {
        // killed before the entry was finished: everything comes back
        let dir = with_tank("kill-before", 3);
        write_server_json(&dir, &ServerJson { adopted: true, run_in: None }).unwrap();
        let tmp = dir.join("archive/x.tmp");
        std::fs::create_dir_all(&tmp).unwrap();
        for part in ["log", "copies", "server.json", "world.reef"] {
            std::fs::rename(dir.join(part), tmp.join(part)).unwrap();
        }
        assert!(!holds_tank(&dir));
        recover(&dir).unwrap();
        assert!(dir.join("copies/day-000001.reef").exists(), "its copies are back");
        assert!(read_server_json(&dir).adopted, "its record is back");
        assert!(live_file_in(&dir).exists() && dir.join("log/a.jsonl").exists() && !tmp.exists());

        // killed when the log and the copies had moved and the tank had not yet
        let dir4 = with_tank("kill-early", 3);
        let tmp = dir4.join("archive/y.tmp");
        std::fs::create_dir_all(&tmp).unwrap();
        for part in ["log", "copies"] {
            std::fs::rename(dir4.join(part), tmp.join(part)).unwrap();
        }
        recover(&dir4).unwrap();
        assert!(dir4.join("copies/day-000001.reef").exists() && dir4.join("log/a.jsonl").exists());
        assert!(live_file_in(&dir4).exists() && !tmp.exists());
        std::fs::remove_dir_all(dir4).unwrap();

        // killed after the entry was finished, before its copies and record were cleared away
        let dir2 = with_tank("kill-after", 3);
        let entry = dir2.join("archive/20270115T080000Z-day0");
        std::fs::create_dir_all(&entry).unwrap();
        for part in ["log", "copies", "server.json", "world.reef"] {
            std::fs::rename(dir2.join(part), entry.join(part)).unwrap();
        }
        std::fs::write(entry.join("note.json"), "{}").unwrap();
        recover(&dir2).unwrap();
        assert!(!holds_tank(&dir2), "no copy of the archived tank is left to fall back to");
        assert!(!dir2.join("server.json").exists());
        assert!(!entry.join("copies").exists() && !entry.join("server.json").exists(), "cleared from the entry");
        assert!(entry.join("world.reef").exists() && entry.join("log/a.jsonl").exists());

        // and archiving itself leaves neither in the entry nor in the directory
        let dir3 = with_tank("kill-none", 3);
        let note = archive_live(&dir3, Why::Import, 1_800_000_000).unwrap().unwrap();
        let entry = dir3.join("archive").join(&note.id);
        assert!(!entry.join("copies").exists() && !entry.join("server.json").exists());
        assert!(!dir3.join("copies").exists() && !dir3.join("server.json").exists());
        for d in [dir, dir2, dir3] {
            std::fs::remove_dir_all(d).unwrap();
        }
    }

    #[test]
    fn the_stamp_is_the_utc_time() {
        assert_eq!(utc_stamp(0), "19700101T000000Z");
        assert_eq!(utc_stamp(951_782_399), "20000228T235959Z");
        assert_eq!(utc_date(951_782_400), (2000, 2, 29));
        assert_eq!(utc_date(1_796_515_200), (2026, 12, 6));
    }
}
