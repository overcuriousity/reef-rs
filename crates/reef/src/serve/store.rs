//! The data directory: the live file and the daily copies.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use reef_core::config::STEPS_PER_DAY;
use reef_core::save::{self, VERSION};
use reef_core::{SaveError, World};

const LIVE: &str = "world.reef";
/// Tank days of the measurement log kept unless `--keep-log-days` says otherwise.
pub const KEEP_LOG_DAYS: u64 = 30;
/// Under `copies/`: the copies of the timeline abandoned by the last rollback that had any.
const ABANDONED: &str = "abandoned";
/// Under `copies/`: the day of the copy the last fast forward started from, as text. That copy
/// is never pruned, so a fast forward of any length can be undone by a rollback to it.
const PINNED: &str = "fast-forward-from";

/// Loads a world file of the current format only. The server never upgrades a file itself: an
/// older one is refused with a pointer to `reef migrate`, which also lets the tank settle under
/// the current rules.
pub fn load_current(path: &Path) -> Result<World, SaveError> {
    current_only(save::load_any(path))
}

/// The world of a load, if it was read from the current format.
fn current_only(loaded: Result<(World, u32), SaveError>) -> Result<World, SaveError> {
    match loaded {
        Ok((world, VERSION)) => Ok(world),
        Ok((_, older)) => Err(SaveError::UnsupportedVersion(older)),
        Err(e) => Err(e),
    }
}

/// Why `path` cannot be loaded, for people; an older format points to `reef migrate`, of this
/// program where it carries that format over, else of the program that does.
pub fn load_error(path: &Path, e: &SaveError) -> String {
    match e {
        SaveError::UnsupportedVersion(v) if *v < reef_core::save::OLDEST => format!(
            "{}: world file format {v} is older than this program's format {VERSION}, and this program \
             reads no older one; carry the tank over with `reef migrate` of the program of commit 683fdf7 \
             (formats 7 and 8; formats 2 to 6 first with that of commit e361680), see docs/deploy.md, \
             \"Tanks of an older file format\"",
            path.display()
        ),
        SaveError::UnsupportedVersion(v) if *v < VERSION => format!(
            "{}: world file format {v} is older than this program's format {VERSION}; carry the tank \
             over with `reef migrate` first (see docs/deploy.md, \"Moving to a new build\")",
            path.display()
        ),
        e => format!("{}: {e}", path.display()),
    }
}

/// One daily copy on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyInfo {
    pub day: u64,
    pub bytes: u64,
}

/// A data directory holding one tank: `world.reef`, `copies/day-NNNNNN.reef`, `log/`.
#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
    keep_copies: usize,
    /// Tank days of the measurement log that are kept (`prune_log`).
    keep_log_days: u64,
    /// Live files written by this store and its clones.
    live_saves: Arc<AtomicU64>,
}

fn copy_name(day: u64) -> String {
    format!("day-{day:06}.reef")
}

/// The day number in a copy's file name, or `None` for any other name.
fn parse_copy_name(name: &str) -> Option<u64> {
    let digits = name.strip_prefix("day-")?.strip_suffix(".reef")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// Where the live file of the data directory `dir` is, or would be.
pub fn live_file_in(dir: &Path) -> PathBuf {
    dir.join(LIVE)
}

/// Whether the data directory `dir` holds a tank: a live file or any daily copy. Looks only;
/// makes nothing.
pub fn holds_tank(dir: &Path) -> bool {
    if live_file_in(dir).exists() {
        return true;
    }
    let Ok(entries) = std::fs::read_dir(dir.join("copies")) else { return false };
    entries.flatten().any(|e| e.file_name().to_str().and_then(parse_copy_name).is_some())
}

impl Store {
    /// Opens the data directory, creating it with its `copies/` and `log/` folders.
    pub fn open(dir: &Path, keep_copies: usize) -> Result<Store, String> {
        for sub in [dir.to_path_buf(), dir.join("copies"), dir.join("log")] {
            std::fs::create_dir_all(&sub).map_err(|e| format!("cannot create {}: {e}", sub.display()))?;
        }
        Ok(Store { dir: dir.to_path_buf(), keep_copies, keep_log_days: KEEP_LOG_DAYS, live_saves: Arc::default() })
    }

    /// The store keeping this many tank days of the measurement log.
    pub fn with_keep_log_days(mut self, days: u64) -> Store {
        self.keep_log_days = days;
        self
    }

    /// Deletes the measurement log's day files `log/measurements-day-N.jsonl` with
    /// `N + keep_days <= today`; other files stay. Returns how many went. A file that cannot
    /// be removed is left for the next time.
    pub fn prune_log(&self, today: u64, keep_days: u64) -> usize {
        let Ok(entries) = std::fs::read_dir(self.log_dir()) else { return 0 };
        let day_of = |name: &str| -> Option<u64> {
            let digits = name.strip_prefix("measurements-day-")?.strip_suffix(".jsonl")?;
            (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())).then(|| digits.parse().ok())?
        };
        entries
            .flatten()
            .filter(|e| e.file_name().to_str().and_then(day_of).is_some_and(|n| n.saturating_add(keep_days) <= today))
            .filter(|e| std::fs::remove_file(e.path()).is_ok())
            .count()
    }

    fn live_path(&self) -> PathBuf {
        self.dir.join(LIVE)
    }

    fn copies_dir(&self) -> PathBuf {
        self.dir.join("copies")
    }

    fn copy_path(&self, day: u64) -> PathBuf {
        self.copies_dir().join(copy_name(day))
    }

    /// Loads the live file. If it is missing, damaged or holds an unusable world, falls back to
    /// the newest loadable copy and returns a note for the log saying so. Only files of the
    /// current format are loaded.
    pub fn load_live(&self) -> Result<(World, Option<String>), String> {
        let live_err = match load_current(&self.live_path()) {
            Ok(world) => return Ok((world, None)),
            // Only a missing, damaged or unusable file falls back. A file of another format is
            // refused, so that the next save does not replace it with older state.
            Err(e @ (SaveError::BadMagic | SaveError::Corrupt | SaveError::Invalid(_))) => {
                format!("{}: {e}", self.live_path().display())
            }
            Err(SaveError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                format!("{}: {e}", self.live_path().display())
            }
            Err(e) => return Err(format!("cannot load {}", load_error(&self.live_path(), &e))),
        };
        let (mut skipped, mut older) = (Vec::new(), Vec::new());
        for info in self.copies().iter().rev() {
            match load_current(&self.copy_path(info.day)) {
                Ok(world) => {
                    let mut note = format!("live file unusable ({live_err}); loaded the copy of day {}", info.day);
                    if !skipped.is_empty() {
                        note.push_str(&format!("; skipped unloadable copies of days {}", skipped.join(", ")));
                    }
                    if !older.is_empty() {
                        note.push_str(&format!(
                            "; skipped copies of an older world file format (days {}): carry those over with \
                             `reef migrate`",
                            older.join(", ")
                        ));
                    }
                    return Ok((world, Some(note)));
                }
                Err(SaveError::UnsupportedVersion(v)) if v < VERSION => older.push(info.day.to_string()),
                Err(_) => skipped.push(info.day.to_string()),
            }
        }
        let migrate = if older.is_empty() { "" } else { " (copies of an older format need `reef migrate`)" };
        Err(format!("cannot load the world: {live_err}, and no copy can be loaded{migrate}"))
    }

    pub fn save_live(&self, world: &World) -> Result<(), String> {
        let path = self.live_path();
        reef_core::save(world, &path).map_err(|e| format!("cannot save {}: {e}", path.display()))?;
        self.live_saves.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    /// How many live files this store and its clones have written.
    pub fn live_saves(&self) -> u64 {
        self.live_saves.load(Ordering::Relaxed)
    }

    /// Saves the copy for the world's tank day, then prunes to the newest `keep_copies` (the
    /// pinned copy, `pin`, not counted and never pruned), and the measurement log to its days.
    /// Returns the day.
    pub fn save_copy(&self, world: &World) -> Result<u64, String> {
        let day = world.step / STEPS_PER_DAY;
        let path = self.copy_path(day);
        reef_core::save(world, &path).map_err(|e| format!("cannot save {}: {e}", path.display()))?;
        let pinned = self.pinned();
        let all: Vec<CopyInfo> = self.copies().into_iter().filter(|c| Some(c.day) != pinned).collect();
        let excess = all.len().saturating_sub(self.keep_copies);
        for info in &all[..excess] {
            // A copy that cannot be removed is left for the next pruning.
            let _ = std::fs::remove_file(self.copy_path(info.day));
        }
        self.prune_log(day, self.keep_log_days);
        Ok(day)
    }

    /// The copies on disk, oldest first. Files with other names are ignored.
    pub fn copies(&self) -> Vec<CopyInfo> {
        let Ok(entries) = std::fs::read_dir(self.copies_dir()) else { return Vec::new() };
        let mut out: Vec<CopyInfo> = entries
            .flatten()
            .filter_map(|e| {
                let day = parse_copy_name(e.file_name().to_str()?)?;
                let bytes = e.metadata().ok()?.len();
                Some(CopyInfo { day, bytes })
            })
            .collect();
        out.sort_by_key(|c| c.day);
        out
    }

    pub fn load_copy(&self, day: u64) -> Result<World, String> {
        let path = self.copy_path(day);
        load_current(&path).map_err(|e| format!("cannot load {}", load_error(&path, &e)))
    }

    /// How many copies are kept.
    pub fn keep_copies(&self) -> usize {
        self.keep_copies
    }

    /// Pins the newest copy, as the one a fast forward starts from: it is kept whatever the
    /// pruning, until the next pin takes its place. Returns its day; none without copies.
    pub fn pin_newest(&self) -> Result<Option<u64>, String> {
        let Some(day) = self.copies().last().map(|c| c.day) else { return Ok(None) };
        let path = self.copies_dir().join(PINNED);
        std::fs::write(&path, day.to_string()).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        Ok(Some(day))
    }

    /// The day of the pinned copy (`pin_newest`), if any.
    pub fn pinned(&self) -> Option<u64> {
        std::fs::read_to_string(self.copies_dir().join(PINNED)).ok()?.trim().parse().ok()
    }

    /// Moves the copies of days after `day` into `copies/abandoned/`, which is emptied first, so
    /// that the timeline a rollback left is kept once but never listed or fallen back to. Does
    /// nothing, and keeps what is there, when there are no such copies. Returns how many moved.
    pub fn abandon_after(&self, day: u64) -> Result<usize, String> {
        let later: Vec<u64> = self.copies().iter().map(|c| c.day).filter(|d| *d > day).collect();
        if later.is_empty() {
            return Ok(0);
        }
        let dir = self.copies_dir().join(ABANDONED);
        let fail = |e: std::io::Error| format!("cannot set aside the copies after day {day} in {}: {e}", dir.display());
        match std::fs::remove_dir_all(&dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(fail(e)),
            _ => {}
        }
        std::fs::create_dir_all(&dir).map_err(fail)?;
        for d in &later {
            std::fs::rename(self.copy_path(*d), dir.join(copy_name(*d))).map_err(fail)?;
        }
        Ok(later.len())
    }

    /// The data directory.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn log_dir(&self) -> PathBuf {
        self.dir.join("log")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("reef-store-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn world_on_day(day: u64) -> World {
        let mut w = crate::test_world::small(3, 0);
        w.step = day * STEPS_PER_DAY;
        w
    }

    #[test]
    fn saves_and_loads_the_live_file() {
        let dir = temp_dir("live");
        let store = Store::open(&dir, 3).unwrap();
        assert!(dir.join("copies").is_dir() && dir.join("log").is_dir());
        store.save_live(&world_on_day(2)).unwrap();
        let (w, note) = store.load_live().unwrap();
        assert_eq!(w.step, 2 * STEPS_PER_DAY);
        assert!(note.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copies_are_pruned_to_the_newest_n() {
        let dir = temp_dir("prune");
        let store = Store::open(&dir, 3).unwrap();
        for day in 1..=5 {
            assert_eq!(store.save_copy(&world_on_day(day)).unwrap(), day);
        }
        let days: Vec<u64> = store.copies().iter().map(|c| c.day).collect();
        assert_eq!(days, vec![3, 4, 5]);
        assert!(store.copies().iter().all(|c| c.bytes > 0));
        assert_eq!(store.load_copy(4).unwrap().step, 4 * STEPS_PER_DAY);
        assert!(store.load_copy(1).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_copy_a_fast_forward_started_from_is_never_pruned() {
        let dir = temp_dir("pin");
        let store = Store::open(&dir, 3).unwrap();
        assert_eq!(store.pin_newest().unwrap(), None, "no copy to pin");
        store.save_copy(&world_on_day(1)).unwrap();
        store.save_copy(&world_on_day(2)).unwrap();
        assert_eq!(store.pin_newest().unwrap(), Some(2));
        // a fast forward of many more days than copies are kept
        for day in 3..=40 {
            store.save_copy(&world_on_day(day)).unwrap();
        }
        let days: Vec<u64> = store.copies().iter().map(|c| c.day).collect();
        assert_eq!(days, vec![2, 38, 39, 40], "the pinned copy and the newest three");
        assert_eq!(store.load_copy(2).unwrap().step, 2 * STEPS_PER_DAY);
        // the next pin takes its place, and the old one is pruned with the next copy; the new
        // pinned copy is not counted among the three kept
        assert_eq!(store.pin_newest().unwrap(), Some(40));
        store.save_copy(&world_on_day(41)).unwrap();
        let days: Vec<u64> = store.copies().iter().map(|c| c.day).collect();
        assert_eq!(days, vec![38, 39, 40, 41]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_live_file_falls_back_to_the_newest_copy() {
        let dir = temp_dir("fallback");
        let store = Store::open(&dir, 3).unwrap();
        store.save_copy(&world_on_day(1)).unwrap();
        store.save_copy(&world_on_day(2)).unwrap();
        store.save_live(&world_on_day(3)).unwrap();
        let live = dir.join("world.reef");
        let len = std::fs::metadata(&live).unwrap().len();
        std::fs::OpenOptions::new().write(true).open(&live).unwrap().set_len(len / 2).unwrap();
        let (w, note) = store.load_live().unwrap();
        assert_eq!(w.step, 2 * STEPS_PER_DAY);
        assert!(note.is_some());
        // A missing live file falls back too.
        std::fs::remove_file(&live).unwrap();
        assert!(store.load_live().unwrap().1.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_copy_is_an_error_and_is_skipped_by_the_fallback() {
        let dir = temp_dir("damaged-copy");
        let store = Store::open(&dir, 3).unwrap();
        store.save_copy(&world_on_day(1)).unwrap();
        store.save_copy(&world_on_day(2)).unwrap();
        std::fs::write(dir.join("copies").join("day-000002.reef"), b"junk").unwrap();
        assert!(store.load_copy(2).is_err());
        // No live file: the fallback skips the damaged day 2 and takes day 1.
        let (w, note) = store.load_live().unwrap();
        assert_eq!(w.step, STEPS_PER_DAY);
        assert!(note.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_live_file_of_a_newer_format_is_refused_not_replaced_by_a_copy() {
        let dir = temp_dir("newer");
        let store = Store::open(&dir, 3).unwrap();
        store.save_copy(&world_on_day(1)).unwrap();
        store.save_live(&world_on_day(2)).unwrap();
        let live = dir.join("world.reef");
        let mut bytes = std::fs::read(&live).unwrap();
        bytes[8..12].copy_from_slice(&(reef_core::save::VERSION + 1).to_le_bytes());
        std::fs::write(&live, &bytes).unwrap();
        let err = store.load_live().err().expect("must be refused");
        assert!(err.contains("not supported"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_fallback_note_names_the_damaged_copies_it_skipped() {
        let dir = temp_dir("skipped");
        let store = Store::open(&dir, 3).unwrap();
        store.save_copy(&world_on_day(1)).unwrap();
        store.save_copy(&world_on_day(2)).unwrap();
        store.save_copy(&world_on_day(3)).unwrap();
        std::fs::write(dir.join("copies").join("day-000003.reef"), b"junk").unwrap();
        std::fs::write(dir.join("copies").join("day-000002.reef"), b"junk").unwrap();
        let note = store.load_live().unwrap().1.unwrap();
        assert!(note.contains("day 1") && note.contains('3') && note.contains('2'), "{note}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_live_file_with_an_unusable_world_falls_back_and_says_why() {
        let dir = temp_dir("invalid");
        let store = Store::open(&dir, 3).unwrap();
        store.save_copy(&world_on_day(1)).unwrap();
        store.save_copy(&world_on_day(2)).unwrap();
        // a sound checksum around a world the simulation cannot run on
        let mut bad = world_on_day(3);
        bad.pool[0] = f64::NAN;
        store.save_live(&bad).unwrap();
        // the newest copy is unusable too, and is skipped
        reef_core::save(&bad, &dir.join("copies").join("day-000002.reef")).unwrap();
        let (w, note) = store.load_live().unwrap();
        assert_eq!(w.step, STEPS_PER_DAY);
        let note = note.unwrap();
        assert!(note.contains("unusable world") && note.contains("NaN"), "{note}");
        assert!(note.contains("day 1") && note.contains("days 2"), "{note}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_older_format_is_refused_with_a_pointer_to_migrate() {
        let w = world_on_day(1);
        // as a load through an upgrade chain would return it
        let e = current_only(Ok((w.clone(), VERSION - 1))).err().expect("refused");
        let text = load_error(Path::new("world.reef"), &e);
        assert!(text.contains("reef migrate") && text.contains(&format!("format {}", VERSION - 1)), "{text}");
        assert!(current_only(Ok((w, VERSION))).is_ok());
        // a live file of an older format is refused, not replaced by a copy
        let dir = temp_dir("older");
        let store = Store::open(&dir, 3).unwrap();
        store.save_copy(&world_on_day(1)).unwrap();
        store.save_live(&world_on_day(2)).unwrap();
        let live = dir.join("world.reef");
        let mut bytes = std::fs::read(&live).unwrap();
        // format 1: older, and no upgrade reads it (a current payload labelled format 2 would be
        // upgraded and refused as damaged instead)
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        std::fs::write(&live, &bytes).unwrap();
        let err = store.load_live().err().expect("must be refused");
        assert!(err.contains("reef migrate"), "{err}");
        // and so is a copy of an older format, for a rollback
        std::fs::write(dir.join("copies").join("day-000001.reef"), &bytes).unwrap();
        assert!(store.load_copy(1).err().unwrap().contains("reef migrate"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_fallback_that_skips_an_older_copy_names_migrate() {
        let dir = temp_dir("older-copy");
        let store = Store::open(&dir, 3).unwrap();
        store.save_copy(&world_on_day(1)).unwrap();
        store.save_copy(&world_on_day(2)).unwrap();
        let newest = dir.join("copies").join("day-000002.reef");
        let mut bytes = std::fs::read(&newest).unwrap();
        // format 1: older, and no upgrade reads it (a current payload labelled format 2 would be
        // upgraded and refused as damaged instead)
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        std::fs::write(&newest, &bytes).unwrap();
        let (w, note) = store.load_live().unwrap();
        assert_eq!(w.step, STEPS_PER_DAY);
        let note = note.unwrap();
        assert!(note.contains("copy of day 1") && note.contains("days 2") && note.contains("reef migrate"), "{note}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copies_after_a_day_are_set_aside_and_never_listed_or_used() {
        let dir = temp_dir("abandon");
        let store = Store::open(&dir, 10).unwrap();
        for day in 1..=4 {
            store.save_copy(&world_on_day(day)).unwrap();
        }
        assert_eq!(store.abandon_after(2).unwrap(), 2);
        let days: Vec<u64> = store.copies().iter().map(|c| c.day).collect();
        assert_eq!(days, vec![1, 2]);
        assert!(dir.join("copies/abandoned/day-000004.reef").exists());
        // the fallback does not find them
        assert_eq!(store.load_live().unwrap().0.step, 2 * STEPS_PER_DAY);
        // nothing after day 2 now: what was set aside stays
        assert_eq!(store.abandon_after(2).unwrap(), 0);
        assert!(dir.join("copies/abandoned/day-000003.reef").exists());
        // a later rollback keeps only its own abandoned timeline
        assert_eq!(store.abandon_after(1).unwrap(), 1);
        let aside: Vec<_> =
            std::fs::read_dir(dir.join("copies/abandoned")).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(aside, vec![std::ffi::OsString::from("day-000002.reef")]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nothing_loadable_is_an_error() {
        let dir = temp_dir("empty");
        let store = Store::open(&dir, 3).unwrap();
        assert!(store.load_live().is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_leftover_tmp_file_is_ignored() {
        let dir = temp_dir("tmp");
        let store = Store::open(&dir, 3).unwrap();
        store.save_live(&world_on_day(1)).unwrap();
        std::fs::write(dir.join("world.reef.tmp"), b"junk").unwrap();
        std::fs::write(dir.join("copies").join("day-000009.reef.tmp"), b"junk").unwrap();
        std::fs::write(dir.join("copies").join("notes.txt"), b"junk").unwrap();
        assert_eq!(store.load_live().unwrap().0.step, STEPS_PER_DAY);
        assert!(store.copies().is_empty());
        store.save_live(&world_on_day(2)).unwrap();
        assert_eq!(store.load_live().unwrap().0.step, 2 * STEPS_PER_DAY);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unwritable_directory_is_an_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir("readonly");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        // Root ignores permission bits.
        let writable = std::fs::File::create(dir.join("probe")).is_ok();
        if !writable {
            assert!(Store::open(&dir.join("data"), 3).is_err());
        }
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn the_log_keeps_the_last_days() {
        let dir = temp_dir("log-days");
        let store = Store::open(&dir, 3).unwrap();
        let log = store.log_dir();
        for day in [0u64, 9, 10, 11, 40] {
            std::fs::write(log.join(format!("measurements-day-{day:06}.jsonl")), "{}\n").unwrap();
        }
        std::fs::write(log.join("notes.txt"), "kept").unwrap();
        assert_eq!(store.prune_log(40, 30), 3);
        let mut left: Vec<String> =
            std::fs::read_dir(&log).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["measurements-day-000011.jsonl", "measurements-day-000040.jsonl", "notes.txt"]);
        assert_eq!(store.prune_log(40, 30), 0);
        // a daily copy prunes the log to the store's days
        let store = store.with_keep_log_days(1);
        let mut world = crate::test_world::small(3, 0);
        world.step = 41 * STEPS_PER_DAY;
        store.save_copy(&world).unwrap();
        assert!(!log.join("measurements-day-000011.jsonl").exists());
        assert!(!log.join("measurements-day-000040.jsonl").exists(), "day 40 + 1 <= 41");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
