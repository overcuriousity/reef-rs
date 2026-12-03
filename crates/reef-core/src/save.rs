//! The world file: one tank, complete, in a form that refuses to load if damaged.
//!
//! Layout: the magic bytes `REEFWRLD`, the format version (u32), the payload length (u64) and
//! the payload's CRC-32 (u32), all little-endian, then the payload: the serialised world.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::world::World;

pub const MAGIC: [u8; 8] = *b"REEFWRLD";
/// Raise this whenever the serialised world changes shape, parameters included, so that an
/// older file is refused instead of misread. 2: surface and flushing parameters (2026-12-03).
pub const VERSION: u32 = 2;
const HEADER_LEN: usize = 8 + 4 + 8 + 4;

#[derive(Debug)]
pub enum SaveError {
    Io(std::io::Error),
    /// Not a world file at all.
    BadMagic,
    /// A world file of a format this program does not know.
    UnsupportedVersion(u32),
    /// A world file that is cut short or whose contents do not match its checksum.
    Corrupt,
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::Io(e) => write!(f, "{e}"),
            SaveError::BadMagic => write!(f, "not a reef world file"),
            SaveError::UnsupportedVersion(v) => {
                write!(f, "world file format {v} is not supported (this program reads format {VERSION})")
            }
            SaveError::Corrupt => write!(f, "world file is damaged or incomplete"),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<std::io::Error> for SaveError {
    fn from(e: std::io::Error) -> Self {
        SaveError::Io(e)
    }
}

fn temp_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".tmp");
    PathBuf::from(name)
}

/// Writes the world to `path`. The file is written beside it first and moved into place only
/// once complete, so a failed save never damages an existing file.
pub fn save(world: &World, path: &Path) -> Result<(), SaveError> {
    let payload = world.to_bytes();
    let tmp = temp_path(path);
    let write = || -> std::io::Result<()> {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(&MAGIC)?;
        file.write_all(&VERSION.to_le_bytes())?;
        file.write_all(&(payload.len() as u64).to_le_bytes())?;
        file.write_all(&crc32fast::hash(&payload).to_le_bytes())?;
        file.write_all(&payload)?;
        file.sync_all()?;
        std::fs::rename(&tmp, path)
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        SaveError::Io(e)
    })
}

/// Reads a world from `path`, or says why it cannot be trusted.
pub fn load(path: &Path) -> Result<World, SaveError> {
    let bytes = std::fs::read(path)?;
    if bytes.len() < MAGIC.len() {
        return Err(if MAGIC.starts_with(&bytes) { SaveError::Corrupt } else { SaveError::BadMagic });
    }
    if bytes[..8] != MAGIC {
        return Err(SaveError::BadMagic);
    }
    if bytes.len() < HEADER_LEN {
        return Err(SaveError::Corrupt);
    }
    let version = u32::from_le_bytes(bytes[8..12].try_into().expect("four bytes"));
    if version != VERSION {
        return Err(SaveError::UnsupportedVersion(version));
    }
    let length = u64::from_le_bytes(bytes[12..20].try_into().expect("eight bytes"));
    let checksum = u32::from_le_bytes(bytes[20..24].try_into().expect("four bytes"));
    let payload = &bytes[HEADER_LEN..];
    if payload.len() as u64 != length || crc32fast::hash(payload) != checksum {
        return Err(SaveError::Corrupt);
    }
    postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::equipment::Command;
    use crate::testutil::{small_world, temp_dir};

    #[test]
    fn round_trip_is_exact() {
        let dir = temp_dir("roundtrip");
        let mut w = small_world(4);
        w.apply(Command::Feed { grams: 0.5 }).unwrap();
        for _ in 0..70 {
            w.step();
        }
        let path = dir.join("w.reef");
        save(&w, &path).unwrap();
        let back = load(&path).unwrap();
        assert!(back.to_bytes() == w.to_bytes());
        assert!(!dir.join("w.reef.tmp").exists(), "no temporary file is left behind");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn resuming_equals_running_through() {
        let dir = temp_dir("resume");
        let fresh = || {
            let mut w = small_world(6);
            w.apply(Command::Feed { grams: 0.5 }).unwrap();
            w
        };
        let mut straight = fresh();
        for _ in 0..800 {
            straight.step();
        }
        let mut first = fresh();
        for _ in 0..433 {
            first.step();
        }
        let path = dir.join("half.reef");
        save(&first, &path).unwrap();
        let mut resumed = load(&path).unwrap();
        for _ in 0..367 {
            resumed.step();
        }
        assert!(resumed.to_bytes() == straight.to_bytes(), "a saved and reloaded world must continue identically");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn damaged_files_are_refused_not_trusted() {
        let dir = temp_dir("damaged");
        let path = dir.join("w.reef");
        save(&small_world(1), &path).unwrap();
        let good = std::fs::read(&path).unwrap();
        let try_load = |bytes: &[u8]| {
            let p = dir.join("x.reef");
            std::fs::write(&p, bytes).unwrap();
            load(&p).err()
        };
        assert!(matches!(try_load(&good[..good.len() / 2]), Some(SaveError::Corrupt)), "truncated");
        let mut flipped = good.clone();
        let last = flipped.len() - 100;
        flipped[last] ^= 0x40;
        assert!(matches!(try_load(&flipped), Some(SaveError::Corrupt)), "one payload byte flipped");
        let mut magic = good.clone();
        magic[0] = b'X';
        assert!(matches!(try_load(&magic), Some(SaveError::BadMagic)), "wrong magic");
        let mut newer = good.clone();
        newer[8..12].copy_from_slice(&(VERSION + 1).to_le_bytes());
        assert!(matches!(try_load(&newer), Some(SaveError::UnsupportedVersion(v)) if v == VERSION + 1), "newer version");
        let mut older = good.clone();
        older[8..12].copy_from_slice(&(VERSION - 1).to_le_bytes());
        assert!(matches!(try_load(&older), Some(SaveError::UnsupportedVersion(v)) if v == VERSION - 1), "older version");
        assert!(matches!(try_load(&[]), Some(SaveError::Corrupt | SaveError::BadMagic)), "empty file");
        assert!(matches!(try_load(b"REEFWRLD"), Some(SaveError::Corrupt)), "header cut short");
        assert!(matches!(try_load(b"just some text, not a world"), Some(SaveError::BadMagic)), "text file");
        let mut longer = good.clone();
        longer.extend_from_slice(b"extra");
        assert!(matches!(try_load(&longer), Some(SaveError::Corrupt)), "trailing bytes");
        assert!(matches!(load(&dir.join("missing.reef")), Err(SaveError::Io(_))), "missing file");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn failed_save_keeps_the_old_file() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir("readonly");
        let path = dir.join("w.reef");
        let w = small_world(1);
        save(&w, &path).unwrap();
        let before = std::fs::read(&path).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let mut later = w.clone();
        later.step();
        let result = save(&later, &path);
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(matches!(result, Err(SaveError::Io(_))));
        assert_eq!(std::fs::read(&path).unwrap(), before, "the old file is untouched");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
