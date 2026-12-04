//! The data directory: the live file and the daily copies.

use std::path::{Path, PathBuf};

use reef_core::config::STEPS_PER_DAY;
use reef_core::{SaveError, World};

const LIVE: &str = "world.reef";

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
            std::fs::create_dir_all(&sub)
                .map_err(|e| format!("cannot create {}: {e}", sub.display()))?;
        }
        Ok(Store { dir: dir.to_path_buf(), keep_copies })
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

    /// Loads the live file. If it is missing or damaged, falls back to the newest loadable copy
    /// and returns a note for the log saying so.
    pub fn load_live(&self) -> Result<(World, Option<String>), String> {
        let live_err = match reef_core::load(&self.live_path()) {
            Ok(world) => return Ok((world, None)),
            // Only a missing or damaged file falls back. A file of another format is refused,
            // so that the next save does not replace it with older state.
            Err(e @ (SaveError::BadMagic | SaveError::Corrupt)) => format!("{}: {e}", self.live_path().display()),
            Err(SaveError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                format!("{}: {e}", self.live_path().display())
            }
            Err(e) => return Err(format!("cannot load {}: {e}", self.live_path().display())),
        };
        let mut skipped = Vec::new();
        for info in self.copies().iter().rev() {
            if let Ok(world) = reef_core::load(&self.copy_path(info.day)) {
                let mut note = format!("live file unusable ({live_err}); loaded the copy of day {}", info.day);
                if !skipped.is_empty() {
                    note.push_str(&format!("; skipped damaged copies of days {}", skipped.join(", ")));
                }
                return Ok((world, Some(note)));
            }
            skipped.push(info.day.to_string());
        }
        Err(format!("cannot load the world: {live_err}, and no copy can be loaded"))
    }

    pub fn save_live(&self, world: &World) -> Result<(), String> {
        let path = self.live_path();
        reef_core::save(world, &path).map_err(|e| format!("cannot save {}: {e}", path.display()))
    }

    /// Saves the copy for the world's tank day, then prunes to the newest `keep_copies`.
    /// Returns the day.
    pub fn save_copy(&self, world: &World) -> Result<u64, String> {
        let day = world.step / STEPS_PER_DAY;
        let path = self.copy_path(day);
        reef_core::save(world, &path).map_err(|e| format!("cannot save {}: {e}", path.display()))?;
        let all = self.copies();
        let excess = all.len().saturating_sub(self.keep_copies);
        for info in &all[..excess] {
            // A copy that cannot be removed is left for the next pruning.
            let _ = std::fs::remove_file(self.copy_path(info.day));
        }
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
        reef_core::load(&path).map_err(|e| format!("cannot load {}: {e}", path.display()))
    }

    pub fn log_dir(&self) -> PathBuf {
        self.dir.join("log")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reef_core::{Params, WorldConfig};

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("reef-store-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn world_on_day(day: u64) -> World {
        let cfg = WorldConfig { length_cells: 150, depth_m: 0.3, seed: 3 };
        let mut w = World::create(cfg, Params::default_params(), 0).unwrap();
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
}
