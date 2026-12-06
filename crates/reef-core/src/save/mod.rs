//! The world file: one tank, complete, in a form that refuses to load if damaged.
//!
//! Layout: the magic bytes `REEFWRLD`, the format version (u32), the payload length (u64) and
//! the payload's CRC-32 (u32), all little-endian, then the payload: the serialised world.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::world::World;

pub mod v2;
pub mod v3;
pub mod v4;
pub mod v5;
pub mod v6;

pub const MAGIC: [u8; 8] = *b"REEFWRLD";
/// Raise this whenever the serialised world changes shape, parameters included, so that an
/// older file is refused instead of misread. 2: surface and flushing parameters (2026-12-03).
/// 3: rock cells have an inside slot; five parameters for it (2026-12-04). Format 3 is defined
/// by the tasks of plan 5 of stage 1 together: Task 3 added the light's row profile
/// (`World::light_profile`) without raising the number, because format 3 exists only since
/// Task 1 of that plan and no format-3 tank has been saved or published.
/// 4: the environment on cells of 6 mm (2026-12-05). Format 4 is defined by the tasks of stage
/// 2's plan A together: no format 4 tank is saved or published before that plan's last task.
/// 5: a species record carries its stock of starter networks and the values for breeding and
/// attack; the corals carry the day's totals (2026-12-05, stage 2's plan B).
/// 6: the equipment's parameters hold the lamp's height above the water and the share of
/// their tissue the corals are fed a day, a species' body its daily loss of symbionts
/// (2026-12-05, stage 2's plan B2). Format 6 is defined by the tasks of that plan together:
/// the feeding share came after Task 1 without raising the number, as no format 6 tank had
/// been published.
/// 7: a species' body holds the upper limit of its reserve and the remnant of symbionts a
/// patch keeps (2026-12-06, coral physiology against the sources).
pub const VERSION: u32 = 7;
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
    /// A world file whose contents decode but do not fit together, or hold values the
    /// simulation cannot run on; says what is wrong.
    Invalid(String),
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
            SaveError::Invalid(why) => write!(f, "world file holds an unusable world: {why}"),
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

/// One step of the upgrade chain: rewrites the payload of the given format into the next one,
/// and says what it changed in the tank, for the notes of `reef migrate`.
pub type Upgrade = fn(&[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError>;

/// Upgrades from older formats: the format each applies to, and the function. There is no way
/// to carry a format 1 file over.
pub const UPGRADES: &[(u32, Upgrade)] = &[
    (2, upgrade_v2_to_v3),
    (3, upgrade_v3_to_v4),
    (4, upgrade_v4_to_v5),
    (5, upgrade_v5_to_v6),
    (6, upgrade_v6_to_v7),
];

/// Format 2 to 3: every rock cell gets its inside; see `World::from_v2`.
fn upgrade_v2_to_v3(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v2::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    old.check().map_err(SaveError::Invalid)?;
    let bytes = postcard::to_allocvec(&World::from_v2(old)).expect("serialising to memory cannot fail");
    Ok((bytes, Vec::new()))
}

/// Format 3 to 4: the tank's cells of 3 mm are merged onto cells of 6 mm; see
/// `v3::World::upgrade`.
fn upgrade_v3_to_v4(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v3::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    old.check().map_err(SaveError::Invalid)?;
    let (world, notes) = old.upgrade().map_err(SaveError::Invalid)?;
    Ok((format_4_payload(&world), notes))
}

fn format_4_payload(world: &World) -> Vec<u8> {
    postcard::to_allocvec(&v4::World::from_current(world)).expect("serialising to memory cannot fail")
}

/// The bytes of a format 4 world file holding `world`, without what format 5 added (the
/// species' stock and new values, the day's totals). Format 4 is otherwise only read; this
/// writes it for the step from format 3 and for tests of the upgrade.
pub fn format_4_file(world: &World) -> Vec<u8> {
    let payload = format_4_payload(world);
    let mut bytes = MAGIC.to_vec();
    bytes.extend_from_slice(&4u32.to_le_bytes());
    bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&crc32fast::hash(&payload).to_le_bytes());
    bytes.extend_from_slice(&payload);
    bytes
}

/// Format 4 to 5: the colonies stay as they are; every species is replaced by the program's
/// species of the same name, with its stock; see `v4::World::upgrade`.
fn upgrade_v4_to_v5(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v4::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    Ok((format_5_payload(&old.upgrade()), vec![v4::NOTE.to_string()]))
}

fn format_5_payload(world: &World) -> Vec<u8> {
    postcard::to_allocvec(&v5::World::from_current(world)).expect("serialising to memory cannot fail")
}

/// The bytes of a format 5 world file holding `world`, without what format 6 added (the
/// lamp's height, the species' loss of symbionts). Format 5 is otherwise only read; this
/// writes it for the step from format 4 and for tests of the upgrade.
pub fn format_5_file(world: &World) -> Vec<u8> {
    let payload = format_5_payload(world);
    let mut bytes = MAGIC.to_vec();
    bytes.extend_from_slice(&5u32.to_le_bytes());
    bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&crc32fast::hash(&payload).to_le_bytes());
    bytes.extend_from_slice(&payload);
    bytes
}

/// Format 5 to 6: the tank stays as it is, its lamp and the lamp's strength included; the
/// lamp's height and every species' daily loss of symbionts are added; see
/// `v5::World::upgrade`.
fn upgrade_v5_to_v6(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v5::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    Ok((format_6_payload(&old.upgrade()), vec![v5::NOTE.to_string()]))
}

fn format_6_payload(world: &World) -> Vec<u8> {
    postcard::to_allocvec(&v6::World::from_current(world)).expect("serialising to memory cannot fail")
}

/// The bytes of a format 6 world file holding `world`, without what format 7 added (the
/// reserve's upper limit, the symbionts' remnant). Format 6 is otherwise only read; this
/// writes it for the step from format 5 and for tests of the upgrade.
pub fn format_6_file(world: &World) -> Vec<u8> {
    let payload = format_6_payload(world);
    let mut bytes = MAGIC.to_vec();
    bytes.extend_from_slice(&6u32.to_le_bytes());
    bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&crc32fast::hash(&payload).to_le_bytes());
    bytes.extend_from_slice(&payload);
    bytes
}

/// Format 6 to 7: the tank stays as it is; every species gets the upper limit of its reserve
/// and the remnant of its symbionts; see `v6::World::upgrade`.
fn upgrade_v6_to_v7(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v6::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    Ok((old.upgrade().to_bytes(), vec![v6::NOTE.to_string()]))
}

/// Reads a world from `path`, or says why it cannot be trusted.
pub fn load(path: &Path) -> Result<World, SaveError> {
    load_any(path).map(|(w, _)| w)
}

/// Reads a world of the current or an older format; returns it with the format it was read from.
pub fn load_any(path: &Path) -> Result<(World, u32), SaveError> {
    load_noted(path).map(|(w, from, _)| (w, from))
}

/// As `load_any`, with what the upgrades changed in the tank (empty for a current file).
pub fn load_noted(path: &Path) -> Result<(World, u32, Vec<String>), SaveError> {
    load_with(path, UPGRADES)
}

fn load_with(path: &Path, upgrades: &[(u32, Upgrade)]) -> Result<(World, u32, Vec<String>), SaveError> {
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
    let from = u32::from_le_bytes(bytes[8..12].try_into().expect("four bytes"));
    if from > VERSION {
        return Err(SaveError::UnsupportedVersion(from));
    }
    let length = u64::from_le_bytes(bytes[12..20].try_into().expect("eight bytes"));
    let checksum = u32::from_le_bytes(bytes[20..24].try_into().expect("four bytes"));
    let payload = &bytes[HEADER_LEN..];
    if payload.len() as u64 != length || crc32fast::hash(payload) != checksum {
        return Err(SaveError::Corrupt);
    }
    let mut payload = payload.to_vec();
    let mut notes = Vec::new();
    for version in from..VERSION {
        let (_, step) = upgrades.iter().find(|(v, _)| *v == version).ok_or(SaveError::UnsupportedVersion(from))?;
        let (next, said) = step(&payload)?;
        payload = next;
        notes.extend(said);
    }
    let world = World::from_bytes(&payload).map_err(|_| SaveError::Corrupt)?;
    // A matching checksum says the file is as written, not that what was written is sound.
    world.check_shape().map_err(SaveError::Invalid)?;
    world.params.validate().map_err(|e| SaveError::Invalid(format!("parameters: {e}")))?;
    world.check_finite().map_err(SaveError::Invalid)?;
    Ok((world, from, notes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::WorldConfig;
    use crate::equipment::Command;
    use crate::params::Params;
    use crate::testutil::{small_world, temp_dir};

    #[test]
    fn round_trip_is_exact() {
        let dir = temp_dir("roundtrip");
        let mut w = small_world(4);
        w.apply(Command::Feed { grams: 0.5 }).unwrap();
        // 55 -> 65: crosses the creep step at 59 and the light step at 60
        w.step = 55;
        for _ in 0..10 {
            w.step();
        }
        let path = dir.join("w.reef");
        save(&w, &path).unwrap();
        let back = load(&path).unwrap();
        assert!(back.to_bytes() == w.to_bytes());
        assert!(!dir.join("w.reef.tmp").exists(), "no temporary file is left behind");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Fed and by day, started at step 350 (a test-only jump of the step counter): 350 -> 370
    /// with the save at 353 crosses the light steps at 354, 360 and 366 and the creep and
    /// mutation step at 359.
    #[test]
    fn resuming_equals_running_through() {
        let dir = temp_dir("resume");
        let fresh = || {
            let mut w = small_world(6);
            w.step = 350;
            w.shift_clock(12 * 3600);
            w.apply(Command::Feed { grams: 0.5 }).unwrap();
            w
        };
        let mut straight = fresh();
        for _ in 0..20 {
            straight.step();
        }
        let mut first = fresh();
        for _ in 0..3 {
            first.step();
        }
        let path = dir.join("part.reef");
        save(&first, &path).unwrap();
        let mut resumed = load(&path).unwrap();
        for _ in 0..17 {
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
        assert!(
            matches!(try_load(&newer), Some(SaveError::UnsupportedVersion(v)) if v == VERSION + 1),
            "newer version"
        );
        let mut older = good.clone();
        older[8..12].copy_from_slice(&1u32.to_le_bytes());
        assert!(matches!(try_load(&older), Some(SaveError::UnsupportedVersion(1))), "format 1 has no upgrade");
        assert!(matches!(try_load(&[]), Some(SaveError::Corrupt | SaveError::BadMagic)), "empty file");
        assert!(matches!(try_load(b"REEFWRLD"), Some(SaveError::Corrupt)), "header cut short");
        assert!(matches!(try_load(b"just some text, not a world"), Some(SaveError::BadMagic)), "text file");
        let mut longer = good.clone();
        longer.extend_from_slice(b"extra");
        assert!(matches!(try_load(&longer), Some(SaveError::Corrupt)), "trailing bytes");
        assert!(matches!(load(&dir.join("missing.reef")), Err(SaveError::Io(_))), "missing file");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Saves `w` (with a correct checksum) and returns why loading refuses it.
    fn refusal(w: &World, name: &str) -> String {
        let dir = temp_dir(name);
        let path = dir.join("w.reef");
        save(w, &path).unwrap();
        let result = load(&path);
        std::fs::remove_dir_all(dir).unwrap();
        match result {
            Err(SaveError::Invalid(why)) => {
                assert!(SaveError::Invalid(why.clone()).to_string().contains(&why));
                why
            }
            Err(e) => panic!("refused for another reason: {e}"),
            Ok(_) => panic!("an inconsistent world was loaded"),
        }
    }

    #[test]
    fn a_world_of_the_wrong_shape_is_refused_even_with_a_good_checksum() {
        let good = small_world(5);
        let n = good.n_slots();
        let refused = |edit: &dyn Fn(&mut World), name: &str| {
            let mut w = good.clone();
            edit(&mut w);
            refusal(&w, name)
        };
        let why = refused(&|w| _ = w.pore.f[3].pop(), "short-pore");
        assert!(why.contains("pore water") && why.contains(&n.to_string()), "{why}");
        let why = refused(&|w| w.reg.strains[4].pore_c.push(0.0), "long-strain");
        assert!(why.contains("strain 4"), "{why}");
        let why = refused(&|w| _ = w.reg.strains[1].active.pop(), "short-active");
        assert!(why.contains("strain 1") && why.contains("blocks"), "{why}");
        let why = refused(&|w| w.equip.lamp_caps.push(1.0), "caps");
        assert!(why.contains("lamp"), "{why}");
        let why = refused(&|w| _ = w.equip.schedule.points[2].1.pop(), "schedule");
        assert!(why.contains("schedule"), "{why}");
        // the light itself is not in the file; its row profile is
        let why = refused(&|w| _ = w.light_profile.pop(), "light");
        assert!(why.contains("light profile"), "{why}");
        let why = refused(&|w| _ = w.flow.speed.pop(), "flow");
        assert!(why.contains("flow"), "{why}");
        let why = refused(
            &|w| w.grid = crate::layout::generate_layout(&WorldConfig { length_cells: 151, ..w.cfg.clone() }),
            "grid",
        );
        assert!(why.contains("grid"), "{why}");
        let why = refused(&|w| w.pool[0] = f64::NAN, "nan");
        assert!(why.contains("open water O2 is NaN"), "{why}");
        let why = refused(&|w| w.params.physics.porosity_rock = 0.0, "params");
        assert!(why.contains("physics.porosity_rock"), "{why}");
    }

    #[test]
    fn the_saved_reference_tank_still_loads() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../worlds/reference-seed7-run-in-day22.reef");
        let (mut w, from) = load_any(&path).unwrap();
        assert_eq!(from, 2);
        assert_eq!(w.cfg, WorldConfig::reference(7));
        assert!(w.grid.n_inside() > 0);
        // Format 2's films all went inside the rock, so rock surfaces start clean, except where
        // a 6 mm rock cell took in 3 mm sand cells with their films: those are few.
        let pairs = w.grid.inside_pairs();
        let with_films =
            pairs.iter().filter(|(surface, _)| w.reg.strains.iter().any(|s| s.pore_c[*surface as usize] > 0.0)).count();
        assert!(with_films * 20 < pairs.len(), "{with_films} of {} rock surfaces carry films", pairs.len());
        let start = w.inventory();
        w.step();
        let drift = w.drift_since(start);
        assert!(drift < 1e-12, "drift {drift}");
    }

    #[test]
    fn upgrade_chain_is_applied_in_order() {
        let dir = temp_dir("upgrade");
        let path = dir.join("w.reef");
        let w = small_world(2);
        save(&w, &path).unwrap();
        // Make the file look like format VERSION - 2 whose payload is the real one with a
        // marker byte appended per step, which each step must strip in turn.
        let good = std::fs::read(&path).unwrap();
        let mut payload = good[HEADER_LEN..].to_vec();
        payload.extend_from_slice(&[2, 1]);
        let mut bytes = good[..HEADER_LEN].to_vec();
        bytes[8..12].copy_from_slice(&(VERSION - 2).to_le_bytes());
        bytes[12..20].copy_from_slice(&(payload.len() as u64).to_le_bytes());
        bytes[20..24].copy_from_slice(&crc32fast::hash(&payload).to_le_bytes());
        bytes.extend_from_slice(&payload);
        std::fs::write(&path, &bytes).unwrap();
        fn first(p: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
            assert_eq!(p.last(), Some(&1), "the later step must not have run yet");
            Ok((p[..p.len() - 1].to_vec(), vec!["first".into()]))
        }
        fn second(p: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
            assert_eq!(p.last(), Some(&2));
            Ok((p[..p.len() - 1].to_vec(), vec!["second".into()]))
        }
        let chain: &[(u32, Upgrade)] = &[(VERSION - 2, first), (VERSION - 1, second)];
        let (back, from, notes) = load_with(&path, chain).unwrap();
        assert_eq!(from, VERSION - 2);
        assert_eq!(notes, ["first", "second"], "the notes of every step, in order");
        assert!(back.to_bytes() == w.to_bytes());
        let missing: &[(u32, Upgrade)] = &[(VERSION - 2, first)];
        assert!(matches!(load_with(&path, missing), Err(SaveError::UnsupportedVersion(v)) if v == VERSION - 2));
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
        // Root ignores permission bits: there is nothing to test then.
        if std::fs::File::create(dir.join("probe")).is_ok() {
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
            std::fs::remove_dir_all(dir).unwrap();
            eprintln!("skipped: a read-only directory is writable here (running as root)");
            return;
        }
        let mut later = w.clone();
        later.step();
        let result = save(&later, &path);
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(matches!(result, Err(SaveError::Io(_))));
        assert_eq!(std::fs::read(&path).unwrap(), before, "the old file is untouched");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Writes a payload as a world file of the given format.
    fn write_as(version: u32, payload: &[u8], path: &Path) {
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&version.to_le_bytes());
        bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        bytes.extend_from_slice(&crc32fast::hash(payload).to_le_bytes());
        bytes.extend_from_slice(payload);
        std::fs::write(path, bytes).unwrap();
    }

    /// Writes a payload as a file of the given format and loads it.
    fn loaded(version: u32, payload: &[u8], name: &str) -> Result<(World, u32, Vec<String>), SaveError> {
        let dir = temp_dir(name);
        let path = dir.join("old.reef");
        write_as(version, payload, &path);
        let result = load_noted(&path);
        std::fs::remove_dir_all(dir).unwrap();
        result
    }

    /// Writes `old` as a format 2 file and loads it.
    fn upgraded(old: &v2::World, name: &str) -> Result<(World, u32), SaveError> {
        loaded(2, &postcard::to_allocvec(old).unwrap(), name).map(|(w, from, _)| (w, from))
    }

    /// Writes `old` as a format 3 file and loads it.
    fn upgraded_v3(old: &v3::World, name: &str) -> Result<(World, u32, Vec<String>), SaveError> {
        loaded(3, &postcard::to_allocvec(old).unwrap(), name)
    }

    /// `w` as a format 2 tank of 3 mm cells that upgrades back onto `w`'s grid.
    fn as_v2(w: &World) -> v2::World {
        v3::World::split_from(w).to_v2()
    }

    /// What an old tank held and ever held by its own books (as `World::inventory` counts it).
    fn books(
        pool: &[f64; crate::fields::N_FIELDS],
        pore: &crate::fields::PoreFields,
        reg: &crate::strain::Registry,
        ledger: &crate::inventory::Ledger,
    ) -> crate::inventory::Elements {
        let mut e = crate::inventory::amounts_elements(pool);
        for f in crate::fields::Field::ALL {
            e.add(crate::inventory::field_elements(f).scaled(pore.f[f as usize].iter().sum()));
        }
        let biomass: f64 = reg.strains.iter().map(|s| s.pool_c + s.pore_c.iter().sum::<f64>()).sum();
        e.add(crate::inventory::biomass_elements().scaled(biomass));
        e.add(ledger.exported);
        e.add(ledger.imported.scaled(-1.0));
        e.o += ledger.water_o;
        e
    }

    /// Every element of `b` equals that of `a` to 1e-12 relative.
    fn same_inventory(a: crate::inventory::Elements, b: crate::inventory::Elements) {
        for (name, x, y) in
            [("C", a.c, b.c), ("N", a.n, b.n), ("P", a.p, b.p), ("O", a.o, b.o), ("Ca", a.ca, b.ca), ("Si", a.si, b.si)]
        {
            assert!((x - y).abs() <= 1e-12 * x.abs(), "{name}: {x} vs {y}");
        }
    }

    /// A small world fed and run across a creep step, so that films, particles and best
    /// growths are in it.
    fn lived_in(seed: u64) -> World {
        let mut w = small_world(seed);
        w.apply(Command::Feed { grams: 0.5 }).unwrap();
        // 55 -> 65: crosses the creep step at 59, where the map of who lives where is refreshed
        w.step = 55;
        for _ in 0..10 {
            w.step();
        }
        w
    }

    /// An upgraded tank saved in daylight gets its light and profile from the lamp at its last
    /// light step and the open water as saved, close to what the run itself held.
    #[test]
    fn an_upgraded_lit_tank_gets_a_light_profile() {
        let mut w = small_world(4);
        w.shift_clock(12 * 3600);
        // 27 -> 33: the light step at 30 lights the tank, three steps before the save
        w.step = 27;
        for _ in 0..6 {
            w.step();
        }
        let (back, _) = upgraded(&as_v2(&w), "upgrade-v2-lit").unwrap();
        assert_eq!(back.light_profile.len(), crate::config::HEIGHT_FINE);
        for (got, held) in back.light_profile.iter().zip(&w.light_profile) {
            for b in 0..crate::light::N_BANDS {
                assert!(held[b] > 0.0 && (got[b] / held[b] - 1.0).abs() < 1e-4, "{} vs {}", got[b], held[b]);
            }
        }
        // the light itself is rebuilt from the profile, on the fine grid
        assert_eq!(back.light.cell.len(), back.grid.w * back.grid.h * 4);
        assert_eq!(back.light_front.cell.len(), back.light.cell.len());
        assert!(back.light.cell.iter().flatten().any(|v| *v > 0.0), "the tank is lit");
    }

    #[test]
    fn a_format_3_world_is_upgraded() {
        let w = lived_in(4);
        let old = v3::World::split_from(&w);
        assert_eq!((old.grid.w, old.grid.h), (150, 180), "a format 3 tank counts cells of 3 mm");
        let (back, from, notes) = upgraded_v3(&old, "upgrade-v3").unwrap();
        assert_eq!(from, 3);
        assert_eq!(back.cfg, w.cfg);
        assert_eq!(back.grid, w.grid, "uniform blocks of four merge back into the cell they were split from");
        same_inventory(books(&old.pool, &old.pore, &old.reg, &old.ledger), back.inventory());
        assert_eq!(back.reg.strains.len(), w.reg.strains.len());
        // quarters add up exactly: every slot of the slice holds what it held
        let n = w.grid.n_slots();
        for f in 0..crate::fields::N_FIELDS {
            assert_eq!(back.pore.f[f][..n], w.pore.f[f][..n], "pore field {f}");
        }
        let close = |a: f64, b: f64| (a - b).abs() <= 1e-12 * b.abs();
        let whole_blocks = n / crate::net::BLOCK;
        for (b, s) in back.reg.strains.iter().zip(&w.reg.strains) {
            assert_eq!(b.pore_c[..n], s.pore_c[..n], "strain {}", s.id);
            assert_eq!(b.active[..whole_blocks], s.active[..whole_blocks], "strain {}", s.id);
            assert!(close(b.pool_c, s.pool_c));
            // the front bed is new sand: no films yet
            assert_eq!(b.pore_c.len(), back.n_slots());
            assert!(b.pore_c[n..].iter().all(|c| *c == 0.0), "strain {}", s.id);
        }
        assert_eq!(back.front, w.front);
        // the open water: the same concentrations in the new volume
        for f in 0..crate::fields::N_FIELDS {
            assert!(close(back.pool[f], w.pool[f]), "pool field {f}: {} vs {}", back.pool[f], w.pool[f]);
        }
        assert_eq!(back.flow.speed, w.flow.speed, "the flow is computed anew for the merged grid");
        assert_eq!(back.equip, w.equip);
        assert!(notes[0].starts_with("cells of 3 mm merged into cells of 6 mm"), "{notes:?}");
        assert!(notes[1].starts_with("the tank's depth is now divided"), "{notes:?}");
        // the upgraded world runs on and keeps its books
        let mut back = back;
        let start = back.inventory();
        for _ in 0..10 {
            back.step();
        }
        back.check_finite().unwrap();
        assert!(back.drift_since(start) < 1e-12);
    }

    /// Dividing the depth: half of what rock and sand held leaves through the ledger, the
    /// open water grows at its own concentrations through the ledger, nothing is lost unbooked.
    #[test]
    fn the_upgrade_takes_out_half_the_rock_through_the_ledger() {
        use crate::config::{FINE_M, ROCK_SHARE};
        let w = lived_in(4);
        let old = v3::World::split_from(&w);
        // what the old tank held and ever held, by its own books
        let before = books(&old.pool, &old.pore, &old.reg, &old.ledger);
        let old_pool_m3 = old.grid.n_water() as f64 * FINE_M * FINE_M * old.cfg.depth_m * old.volume_factor;
        let conc_before = old.pool.map(|a| a / old_pool_m3);
        let rock_before: Vec<f64> = old.reg.strains.iter().map(|s| s.pore_c.iter().sum()).collect();
        let ledger_before = old.ledger;
        let (back, _, _) = upgraded_v3(&old, "upgrade-v3-layers").unwrap();
        // the inventory counts what left and what came in: it is what it was
        same_inventory(before, back.inventory());
        let (ex, im) = (back.ledger.exported, back.ledger.imported);
        let (ex0, im0) = (ledger_before.exported, ledger_before.imported);
        // and what is in the tank now is less by what left, more by what came in
        let held =
            |pool: &[f64; crate::fields::N_FIELDS], pore: &crate::fields::PoreFields, reg: &crate::strain::Registry| {
                books(pool, pore, reg, &crate::inventory::Ledger::default())
            };
        let (was, now) = (held(&old.pool, &old.pore, &old.reg), held(&back.pool, &back.pore, &back.reg));
        let want = was.c - (ex.c - ex0.c) + (im.c - im0.c);
        assert!((now.c - want).abs() <= 1e-12 * was.c, "carbon held: {} vs {want}", now.c);
        assert_eq!(back.ledger.water_o, ledger_before.water_o);
        assert!(ex.c > ex0.c && im.c > im0.c, "both ways are booked");
        // the open water keeps its concentrations
        let conc_after = back.conc_pool();
        for f in 0..crate::fields::N_FIELDS {
            assert!(
                (conc_after[f] - conc_before[f]).abs() <= 1e-12 * conc_before[f].abs(),
                "field {f}: {} vs {}",
                conc_after[f],
                conc_before[f]
            );
        }
        assert!(back.volumes().pool_m3 > old_pool_m3, "the front and back layers are all water");
        // every strain keeps the rock layer's share of its films
        for (s, was) in back.reg.strains.iter().zip(&rock_before) {
            let now: f64 = s.pore_c.iter().sum();
            assert!((now - was * ROCK_SHARE).abs() <= 1e-12 * was, "strain {}: {now} vs {was}", s.id);
        }
    }

    /// The front layer's bed is new sand in the tank's own water: it comes in through the
    /// ledger, and the open water keeps its concentrations in the room the bed leaves it.
    #[test]
    fn an_upgraded_tank_has_no_colony_and_two_species() {
        let w = lived_in(4);
        let old = v3::World::split_from(&w);
        let (back, _, _) = upgraded_v3(&old, "upgrade-v3-corals").unwrap();
        assert!(back.corals.colonies.is_empty());
        assert_eq!(back.corals, crate::coral::Corals::new(&back.cfg));
        assert_eq!(back.corals.species.len(), 2);
        assert_eq!(back.params.coral, crate::params::Params::default_params().coral);
        // everything else of the parameters is the old tank's
        assert_eq!(back.params, old.params.clone().upgrade());
        back.check_shape().unwrap();
        // and through format 2 as well
        let (back, _, _) = loaded(2, &postcard::to_allocvec(&as_v2(&w)).unwrap(), "upgrade-v2-corals").unwrap();
        assert!(back.corals.colonies.is_empty());
        assert_eq!(back.corals.species.len(), 2);
    }

    #[test]
    fn the_default_schedule_is_replaced_on_upgrade() {
        let w = lived_in(4);
        let old = v3::World::split_from(&w);
        assert_eq!(old.equip.schedule, v3::default_schedule_v3(), "the old tank holds the old default");
        assert_eq!(old.equip.schedule.levels(21 * 3600), vec![0.02, 0.02, 0.02, 0.0], "with its moonlight");
        let (back, _, notes) = upgraded_v3(&old, "upgrade-v3-moon").unwrap();
        assert_eq!(back.equip.schedule, crate::light::default_schedule());
        assert_eq!(back.equip.moon, crate::equipment::default_moonlight());
        assert!(!notes.iter().any(|n| n.contains("lamp schedule")), "{notes:?}");
        back.check_shape().unwrap();
    }

    #[test]
    fn a_changed_schedule_is_kept_on_upgrade() {
        let w = lived_in(4);
        let mut old = v3::World::split_from(&w);
        // the key holder's own programme: full light by day, a dim white evening
        old.equip.schedule = crate::light::Schedule {
            points: vec![
                (8 * 3600, vec![0.0; 4]),
                (9 * 3600, vec![1.0; 4]),
                (18 * 3600, vec![0.0, 0.0, 0.0, 0.05]),
                (22 * 3600, vec![0.0; 4]),
            ],
        };
        let was = old.equip.lamp.output(
            &old.equip
                .schedule
                .levels(20 * 3600)
                .iter()
                .zip(&old.equip.lamp_caps)
                .map(|(l, c)| l * c)
                .collect::<Vec<_>>(),
        );
        assert!(was.iter().sum::<f64>() > 0.0);
        let (back, _, notes) = upgraded_v3(&old, "upgrade-v3-own-schedule").unwrap();
        assert_eq!(back.equip.schedule, old.equip.schedule);
        assert!(!back.equip.moon.lunar);
        assert_eq!(back.equip.moon.levels, vec![0.0; 4]);
        // at 20:00 the lamp gives what it gave, whatever the moon
        for unix in [crate::light::NEW_MOON_UNIX_S, crate::light::NEW_MOON_UNIX_S + 14 * 86_400] {
            assert_eq!(back.equip.lamp_output(20 * 3600, unix), was);
        }
        assert!(
            notes.iter().any(|n| n
                == "the lamp schedule was changed by the key holder and is kept; the lunar moonlight is off until it is set"),
            "{notes:?}"
        );
        back.check_shape().unwrap();
    }

    #[test]
    fn the_upgrade_brings_the_front_bed_through_the_ledger() {
        use crate::config::FINE_M;
        use crate::fields::Field;
        let w = lived_in(4);
        let old = v3::World::split_from(&w);
        let old_pool_m3 = old.grid.n_water() as f64 * FINE_M * FINE_M * old.cfg.depth_m * old.volume_factor;
        let conc_before = old.pool.map(|a| a / old_pool_m3);
        let before = books(&old.pool, &old.pore, &old.reg, &old.ledger);
        let (back, _, notes) = upgraded_v3(&old, "upgrade-v3-front").unwrap();
        same_inventory(before, back.inventory());
        assert_eq!(back.front, crate::layout::front_bed(&back.grid));
        let (base, n) = (back.grid.n_slots(), back.n_slots());
        assert!(n > base);
        let vol = back.volumes();
        let conc = back.conc_pool();
        let start = &back.params.start;
        for slot in base..n {
            let c = |f: Field| back.pore.f[f as usize][slot] / vol.pore_water_m3[slot];
            for f in [Field::O2, Field::Dic, Field::Ca, Field::No3] {
                assert!((c(f) - conc[f as usize]).abs() <= 1e-12 * conc[f as usize], "{f:?} in front slot {slot}");
            }
            assert!((c(Field::Po4) - start.sand_po4).abs() <= 1e-12 * start.sand_po4);
            assert!((c(Field::Si) - start.sand_si).abs() <= 1e-12 * start.sand_si);
            assert_eq!(c(Field::PomC), 0.0, "new sand holds no particles");
        }
        for f in 0..crate::fields::N_FIELDS {
            assert!((conc[f] - conc_before[f]).abs() <= 1e-12 * conc_before[f].abs(), "pool field {f}");
        }
        assert!(notes.iter().any(|n| n.contains("the front layer got a bed of")), "{notes:?}");
        back.check_shape().unwrap();
    }

    /// A marked amount of silicate and of one strain in one 3 mm cell is found whole in the slot
    /// the rule names: its own 6 mm cell where that stays rock, the nearest rock or sand where
    /// the 6 mm cell becomes water.
    #[test]
    fn merged_matter_lands_in_its_own_cell_or_the_nearest_rock() {
        use crate::fields::Field;
        use crate::grid::{CellKind, Grid};
        let w = small_world(4);
        let mut old = v3::World::split_from(&w);
        // empty the tank's rock and sand, then build a spur: one 3 mm cell of rock standing on
        // the sand in a 6 mm cell that holds nothing else, which the merge turns to water
        let g = &old.grid;
        let (fw, fh) = (g.w, g.h);
        let mut kinds: Vec<CellKind> = (0..fw * fh).map(|i| g.kind(i % fw, i / fw)).collect();
        let x = (2..fw - 2)
            .step_by(2)
            .find(|&x| (0..4).all(|d| (0..fh).all(|y| kinds[y * fw + x - 2 + d] != CellKind::Rock)))
            .expect("a stretch of bed without rock");
        let top = (0..fh).find(|&y| kinds[y * fw + x] == CellKind::Sand).unwrap();
        assert!(top.is_multiple_of(2), "the bed's top is a whole 6 mm cell");
        kinds[(top - 1) * fw + x] = CellKind::Rock;
        let fine = Grid::new(fw, fh, kinds);
        let n = fine.n_slots();
        old.pore = crate::fields::PoreFields::new(n);
        for s in &mut old.reg.strains {
            s.pore_c = vec![0.0; n];
            s.active = vec![false; n.div_ceil(crate::net::BLOCK)];
        }
        old.best_slot.iter_mut().for_each(|b| *b = None);
        let spur = fine.slot(x, top - 1).unwrap();
        let spur_inside = fine.inside_of(spur).unwrap();
        let bed = fine.slot(x + 1, top + 2).unwrap(); // sand, in the 6 mm cell below the top one
        old.pore.f[Field::Si as usize][spur] = 3.0;
        old.pore.f[Field::Si as usize][spur_inside] = 5.0;
        old.pore.f[Field::Si as usize][bed] = 7.0;
        old.reg.strains[1].pore_c[spur_inside] = 2.0;
        old.best_slot[0] = Some(spur_inside);
        old.grid = fine;
        let (back, _, _) = upgraded_v3(&old, "upgrade-v3-marked").unwrap();
        let g = &back.grid;
        let (ex, ey) = (x / 2, (top - 1) / 2);
        assert_eq!(g.kind(ex, ey), CellKind::Water, "a quarter of rock does not make a rock cell");
        // the nearest rock or sand is the sand cell directly below
        let below = g.slot(ex, ey + 1).unwrap();
        assert_eq!(g.kind(ex, ey + 1), CellKind::Sand);
        let own = g.slot(ex, top / 2 + 1).unwrap();
        let si = &back.pore.f[Field::Si as usize];
        // half of each amount: the rock layer is half the depth the old cells had
        assert_eq!(si[below], 4.0, "surface and inside of the lost spur, in the nearest sand");
        assert_eq!(si[own], 3.5, "sand stays in its own cell");
        assert_eq!(si[..g.n_slots()].iter().sum::<f64>(), 7.5);
        assert_eq!(back.reg.strains[1].pore_c[below], 1.0);
        assert_eq!(back.best_slot()[0], Some(below), "a best growth follows its slot's matter");
    }

    #[test]
    fn an_odd_length_gains_a_column() {
        use crate::fields::Field;
        use crate::grid::Grid;
        let w = small_world(5);
        let mut old = v3::World::split_from(&w);
        // one more column of 3 mm cells: 151, a copy of the last
        let g = &old.grid;
        let (fw, fh) = (g.w, g.h);
        let kinds = (0..(fw + 1) * fh).map(|i| g.kind((i % (fw + 1)).min(fw - 1), i / (fw + 1))).collect();
        let fine = Grid::new(fw + 1, fh, kinds);
        let n = fine.n_slots();
        // matter by cell: every slot of the old numbering keeps its amount in its cell
        let mut pore = crate::fields::PoreFields::new(n);
        for slot in 0..g.n_slots() {
            let (x, y) = g.cell_of(slot);
            let s = fine.slot(x, y).unwrap();
            let to = if g.is_inside(slot) { fine.inside_of(s).unwrap() } else { s };
            for f in 0..crate::fields::N_FIELDS {
                pore.f[f][to] = old.pore.f[f][slot];
            }
        }
        // and a marked amount in the added column's sand
        let added = fine.slot(fw, fh - 1).unwrap();
        pore.f[Field::Si as usize][added] += 11.0;
        let si_before: f64 = pore.f[Field::Si as usize].iter().sum();
        old.pore = pore;
        for s in &mut old.reg.strains {
            s.pore_c = vec![0.0; n];
            s.active = vec![false; n.div_ceil(crate::net::BLOCK)];
        }
        old.best_slot.iter_mut().for_each(|b| *b = None);
        old.flow.speed = vec![0.0; (fw + 1) * fh];
        old.light.cell = vec![[0.0; crate::light::N_BANDS]; (fw + 1) * fh];
        old.cfg.length_cells = fw + 1;
        old.grid = fine;
        let (back, _, notes) = upgraded_v3(&old, "upgrade-v3-odd").unwrap();
        assert_eq!(back.cfg.length_cells, 76, "151 cells of 3 mm become 76 of 6 mm");
        assert_eq!(back.grid.w, 76);
        let si_after: f64 = back.pore.f[Field::Si as usize][..back.grid.n_slots()].iter().sum();
        let kept = si_before * crate::config::ROCK_SHARE;
        assert!((si_after - kept).abs() <= 1e-12 * kept, "{si_after} vs {kept}");
        let last = back.grid.slot(75, back.grid.h - 1).unwrap();
        assert!(back.pore.f[Field::Si as usize][last] >= 5.5, "the added column's matter is in the last column");
        assert!(notes.iter().any(|n| n.contains("an odd number")), "{notes:?}");
    }

    #[test]
    fn a_saved_best_slot_follows_its_cell() {
        let w = lived_in(4);
        let mut old = v3::World::split_from(&w);
        let (rock, rock_inside) = w.grid.inside_pairs()[3];
        let sand = (0..w.grid.n_porous()).find(|s| w.grid.inside_of(*s).is_none()).unwrap();
        // any quarter of a cell will do: take the last one of each
        let quarter = |slot: usize, inside: bool| {
            let (x, y) = w.grid.slot_xy(slot);
            let s = old.grid.slot(2 * x + 1, 2 * y + 1).unwrap();
            if inside { old.grid.inside_of(s).unwrap() } else { s }
        };
        old.best_slot[0] = Some(quarter(rock as usize, false));
        old.best_slot[1] = Some(quarter(rock as usize, true));
        old.best_slot[2] = Some(quarter(sand, false));
        old.best_slot[3] = None;
        let (back, _, _) = upgraded_v3(&old, "upgrade-v3-best").unwrap();
        assert_eq!(back.best_slot()[..4], [Some(rock as usize), Some(rock_inside as usize), Some(sand), None]);
    }

    #[test]
    fn a_damaged_format_3_world_is_refused() {
        let w = small_world(2);
        let mut short = v3::World::split_from(&w);
        short.pore.f[3].pop();
        assert!(matches!(upgraded_v3(&short, "v3-short"), Err(SaveError::Invalid(why)) if why.contains("pore water")));
        let mut low = v3::World::split_from(&w);
        low.grid = w.grid.clone();
        assert!(matches!(upgraded_v3(&low, "v3-size"), Err(SaveError::Invalid(why)) if why.contains("format 3 grid")));
        let mut best = v3::World::split_from(&w);
        best.best_slot[0] = Some(usize::MAX);
        assert!(matches!(upgraded_v3(&best, "v3-best"), Err(SaveError::Invalid(why)) if why.contains("best growth")));
    }

    #[test]
    fn format_2_still_upgrades_through_3() {
        use crate::fields::{Field, N_DISSOLVED, N_FIELDS};
        let w = lived_in(4);
        let mut old = as_v2(&w);
        // best growth recorded on a rock surface, on sand and in the open water
        let (rock, rock_inside) = w.grid.inside_pairs()[3];
        let sand = (0..w.grid.n_porous()).find(|s| w.grid.inside_of(*s).is_none()).unwrap();
        let fine = v3::World::split_from(&w).grid;
        let quarter = |slot: usize| {
            let (x, y) = w.grid.slot_xy(slot);
            fine.slot(2 * x, 2 * y).unwrap()
        };
        old.best_slot[0] = Some(quarter(rock as usize));
        old.best_slot[1] = Some(quarter(sand));
        old.best_slot[2] = None;
        let (back, from) = upgraded(&old, "upgrade-v2").unwrap();
        assert_eq!(
            back.best_slot()[..3],
            [Some(rock_inside as usize), Some(sand), None],
            "best growth follows the biomass"
        );
        assert_eq!(from, 2);
        let g = &back.grid;
        assert_eq!(*g, w.grid);
        assert!(g.n_inside() > 100);
        same_inventory(books(&old.pool, &old.pore, &old.reg, &old.ledger), back.inventory());
        let mut carried = Params::default_params();
        carried.equipment.feed_share_per_day = 0.02;
        assert_eq!(back.params, carried, "today's defaults, with the feeding share format 6 was given");
        // saved by moonlight: the profile is computed anew for the lamp's moon at the last
        // light step, close to what the run held
        assert_eq!(back.light_profile.len(), crate::config::HEIGHT_FINE);
        assert!(w.light_profile[0][3] > 0.0, "the moon is up");
        for (got, held) in back.light_profile.iter().zip(&w.light_profile) {
            for b in 0..crate::light::N_BANDS {
                assert!((got[b] - held[b]).abs() <= 1e-3 * held[b] + 1e-30, "{} vs {}", got[b], held[b]);
            }
        }
        let vol = back.volumes();
        for (surface, inside) in g.inside_pairs() {
            let (s, i) = (surface as usize, inside as usize);
            for (strain, was) in back.reg.strains.iter().zip(&w.reg.strains) {
                assert_eq!(strain.pore_c[s], 0.0, "strain {} on rock surface {s}", strain.id);
                assert_eq!(
                    strain.pore_c[i],
                    was.pore_c[s] + was.pore_c[i],
                    "format 2 held a rock cell's films in one slot"
                );
            }
            for f in N_DISSOLVED..N_FIELDS {
                assert_eq!(back.pore.f[f][s], 0.0, "particles on rock surface {s}");
            }
            let conc = |slot: usize| back.pore.f[Field::O2 as usize][slot] / vol.pore_water_m3[slot];
            assert!((conc(i) - conc(s)).abs() <= 1e-12 * conc(s), "slot {s}: {} vs {}", conc(i), conc(s));
        }
        for sand in (0..g.n_porous()).filter(|s| g.inside_of(*s).is_none()) {
            for f in 0..N_FIELDS {
                assert_eq!(back.pore.f[f][sand], w.pore.f[f][sand], "sand slot {sand} is untouched");
            }
        }
        for strain in &back.reg.strains {
            for (b, active) in strain.active.iter().enumerate() {
                let end = ((b + 1) * crate::net::BLOCK).min(back.n_slots());
                let present = strain.pore_c[b * crate::net::BLOCK..end].iter().any(|c| *c > 1e-18);
                assert_eq!(*active, present, "strain {} block {b}", strain.id);
            }
        }
        // the upgraded world runs on and keeps its books
        let mut back = back;
        let start = back.inventory();
        for _ in 0..10 {
            back.step();
        }
        back.check_finite().unwrap();
        assert!(back.drift_since(start) < 1e-12);
    }

    #[test]
    fn an_upgraded_dead_tank_loads() {
        let mut w = small_world(5);
        w.reg.strains.clear();
        let old = v3::World::split_from(&w);
        let (mut back, _, _) = upgraded_v3(&old, "upgrade-dead").unwrap();
        same_inventory(books(&old.pool, &old.pore, &old.reg, &old.ledger), back.inventory());
        assert!(back.reg.strains.is_empty());
        let start = back.inventory();
        for _ in 0..20 {
            back.step();
        }
        back.check_finite().unwrap();
        assert!(back.drift_since(start) < 1e-12);
    }

    #[test]
    fn a_format_2_tank_without_rock_or_with_strains_only_in_sand_is_upgraded() {
        let w = small_world(6);
        // every rock cell made sand: the numbering of porous cells stays the same
        let mut old = as_v2(&w);
        old.grid.kinds.iter_mut().filter(|k| **k == 1).for_each(|k| *k = 2);
        let (back, _) = upgraded(&old, "upgrade-no-rock").unwrap();
        assert_eq!(back.grid.n_inside(), 0);
        assert_eq!(back.grid.n_slots(), back.grid.n_porous());
        same_inventory(books(&old.pool, &old.pore, &old.reg, &old.ledger), back.inventory());
        // strains only in sand
        let mut old = as_v2(&w);
        let fine = v3::World::split_from(&w).grid;
        let rock: Vec<usize> = fine.inside_pairs().iter().map(|(s, _)| *s as usize).collect();
        for s in &mut old.reg.strains {
            for slot in &rock {
                s.pool_c += s.pore_c[*slot];
                s.pore_c[*slot] = 0.0;
            }
        }
        let (back, _) = upgraded(&old, "upgrade-sand-strains").unwrap();
        assert!(
            back.reg.strains.iter().all(|s| s.pore_c[w.grid.n_porous()..w.grid.n_slots()].iter().all(|c| *c == 0.0))
        );
        same_inventory(books(&old.pool, &old.pore, &old.reg, &old.ledger), back.inventory());
    }

    #[test]
    fn a_damaged_format_2_world_is_refused() {
        let w = small_world(2);
        let mut short = as_v2(&w);
        short.pore.f[3].pop();
        assert!(matches!(upgraded(&short, "v2-short"), Err(SaveError::Invalid(why)) if why.contains("pore water")));
        let mut strain = as_v2(&w);
        strain.reg.strains[2].pore_c.push(1.0);
        assert!(matches!(upgraded(&strain, "v2-strain"), Err(SaveError::Invalid(why)) if why.contains("strain")));
        let mut grid = as_v2(&w);
        grid.grid.kinds.pop();
        assert!(matches!(upgraded(&grid, "v2-grid"), Err(SaveError::Invalid(why)) if why.contains("grid")));
        let mut renumbered = as_v2(&w);
        renumbered.grid.kinds[0] = 1;
        assert!(
            matches!(upgraded(&renumbered, "v2-numbering"), Err(SaveError::Invalid(why)) if why.contains("numbering"))
        );
        // a current payload declared as format 2 or 3 is not misread
        let dir = temp_dir("v4-as-older");
        let path = dir.join("w.reef");
        save(&w, &path).unwrap();
        for version in [2u32, 3] {
            let mut bytes = std::fs::read(&path).unwrap();
            bytes[8..12].copy_from_slice(&version.to_le_bytes());
            std::fs::write(&path, bytes).unwrap();
            assert!(matches!(load(&path), Err(SaveError::Corrupt | SaveError::Invalid(_))), "as format {version}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_format_4_tank_becomes_format_5() {
        let mut w = crate::testutil::coral_world(3);
        let mut levels = crate::coral::brain::NAIVE;
        levels[crate::coral::brain::COUT_EXTEND] = 0.9;
        w.corals.colonies[0].net = crate::net::Net::flat(levels);
        w.corals.today.fixed_c = 1.0;
        let old = v4::World::from_current(&w);
        let (back, from, notes) = loaded(4, &postcard::to_allocvec(&old).unwrap(), "upgrade-v4").unwrap();
        assert_eq!(from, 4);
        assert_eq!(back.corals.colonies, w.corals.colonies, "cells, tissue, reserve and network as they were");
        assert_eq!(back.corals.species, crate::coral::species::built_in());
        assert_eq!(back.corals.today, crate::coral::DayTotals::default());
        assert_eq!(back.corals.yesterday, crate::coral::DayTotals::default());
        same_inventory(w.inventory(), back.inventory());
        assert_eq!(
            notes,
            [
                "species values replaced by the program's; the stock of starter networks added",
                "format 5 upgraded to 6: the lamp's height, the symbionts' daily loss and the corals' feeding share added",
                "format 6 upgraded to 7: the reserve's upper limit and the symbionts' remnant added"
            ]
        );
        assert!(back.step == w.step && back.pool == w.pool && back.equip == w.equip);
        // the bytes of a format 4 file are what `format_4_file` writes
        let dir = temp_dir("v4-file");
        std::fs::write(dir.join("w.reef"), format_4_file(&w)).unwrap();
        let (again, from) = load_any(&dir.join("w.reef")).unwrap();
        assert!(from == 4 && again.to_bytes() == back.to_bytes());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_unknown_species_keeps_its_values() {
        let w = crate::testutil::coral_world(3);
        let mut old = v4::World::from_current(&w);
        old.corals.species[0].name = "mine".into();
        old.corals.species[0].body.pmax *= 2.0;
        let (back, _, _) = loaded(4, &postcard::to_allocvec(&old).unwrap(), "upgrade-v4-mine").unwrap();
        let mine = &back.corals.species[0];
        assert_eq!(mine.name, "mine");
        assert_eq!(mine.body.pmax, 2.0 * w.corals.species[0].body.pmax);
        assert_eq!(mine.stony.as_ref().unwrap().mature_cells, 60.0);
        assert_eq!((mine.body.attack_rate, mine.body.attack_cost), (0.2, 2.0e-7));
        assert!(mine.stock.is_empty());
        assert_eq!(back.corals.species[1], crate::coral::species::built_in()[1]);
        assert_eq!(back.corals.colonies, w.corals.colonies);
    }

    #[test]
    fn a_format_3_tank_still_upgrades_through_4() {
        let w = lived_in(4);
        let (back, from, notes) = upgraded_v3(&v3::World::split_from(&w), "v3-through-4").unwrap();
        assert_eq!(from, 3);
        assert!(notes.iter().any(|n| n.contains("the stock of starter networks added")), "{notes:?}");
        back.check_shape().unwrap();
    }

    #[test]
    fn a_format_5_tank_becomes_format_6() {
        let mut w = crate::testutil::coral_world(3);
        // a lamp setting of its own: the upgrade must not touch it
        w.params.equipment.surface_par = 280.0;
        w.corals.today.fixed_c = 1.0;
        let dir = temp_dir("v5-file");
        std::fs::write(dir.join("w.reef"), format_5_file(&w)).unwrap();
        let (back, from, notes) = load_noted(&dir.join("w.reef")).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(from, 5);
        assert_eq!(
            notes,
            [
                "format 5 upgraded to 6: the lamp's height, the symbionts' daily loss and the corals' feeding share added",
                "format 6 upgraded to 7: the reserve's upper limit and the symbionts' remnant added"
            ]
        );
        assert!(back.step == w.step && back.clock == w.clock && back.pool == w.pool && back.equip == w.equip);
        assert_eq!(back.corals.colonies, w.corals.colonies);
        assert_eq!(back.corals.today, w.corals.today);
        same_inventory(w.inventory(), back.inventory());
        assert_eq!(back.params.equipment.feed_share_per_day, 0.02);
        assert_eq!(back.params.equipment.lamp_height_m, 0.21);
        assert_eq!(back.params.equipment.surface_par, 280.0, "what the file held, not the new default");
        assert!(back.corals.species.len() == 2 && back.corals.species.iter().all(|s| s.body.sym_loss == 0.01));
        // everything else of the tank is as it was (the file's feeding share is the one format 6
        // was given, not today's default)
        w.params.equipment.feed_share_per_day = 0.02;
        assert!(back.to_bytes() == w.to_bytes());
    }

    #[test]
    fn a_format_5_species_the_program_does_not_know_gets_the_frozen_loss() {
        let w = crate::testutil::coral_world(3);
        let mut old = v5::World::from_current(&w);
        old.corals.species[0].name = "mine".into();
        old.corals.species[0].body.pmax *= 2.0;
        let (back, _, _) = loaded(5, &postcard::to_allocvec(&old).unwrap(), "upgrade-v5-mine").unwrap();
        let mine = &back.corals.species[0];
        assert_eq!((mine.name.as_str(), mine.body.sym_loss), ("mine", 0.01));
        assert_eq!(mine.body.pmax, 2.0 * w.corals.species[0].body.pmax);
        assert_eq!(mine.stock, w.corals.species[0].stock);
    }

    #[test]
    fn the_upgrade_chain_reaches_7_from_3() {
        let w = lived_in(4);
        let (back, from, notes) = upgraded_v3(&v3::World::split_from(&w), "v3-to-6").unwrap();
        assert_eq!((from, VERSION), (3, 7));
        assert!(notes.iter().any(|n| n.contains("format 5 upgraded to 6")), "{notes:?}");
        assert_eq!(back.params.equipment.lamp_height_m, 0.21);
        assert_eq!(back.params.equipment.surface_par, w.params.equipment.surface_par);
        back.check_shape().unwrap();
    }

    #[test]
    fn a_format_6_tank_becomes_format_7() {
        let mut w = crate::testutil::coral_world(3);
        w.corals.today.fixed_c = 1.0;
        let dir = temp_dir("v6-file");
        std::fs::write(dir.join("w.reef"), format_6_file(&w)).unwrap();
        let (back, from, notes) = load_noted(&dir.join("w.reef")).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(from, 6);
        assert_eq!(notes, ["format 6 upgraded to 7: the reserve's upper limit and the symbionts' remnant added"]);
        assert!(back.corals.species.iter().all(|s| s.body.reserve_max == 1.0 && s.body.sym_remnant == 0.02));
        // everything of the tank is as it was
        assert!(back.to_bytes() == w.to_bytes());
    }

    #[test]
    fn a_format_6_species_the_program_does_not_know_gets_the_frozen_values() {
        let w = crate::testutil::coral_world(3);
        let mut old = v6::World::from_current(&w);
        old.corals.species[0].name = "mine".into();
        old.corals.species[0].body.pmax *= 2.0;
        let (back, _, _) = loaded(6, &postcard::to_allocvec(&old).unwrap(), "upgrade-v6-mine").unwrap();
        let mine = &back.corals.species[0];
        assert_eq!((mine.name.as_str(), mine.body.reserve_max, mine.body.sym_remnant), ("mine", 1.0, 0.02));
        assert_eq!(mine.body.pmax, 2.0 * w.corals.species[0].body.pmax);
    }

    #[test]
    fn format_8_is_refused() {
        let dir = temp_dir("format8");
        let path = dir.join("w.reef");
        save(&small_world(1), &path).unwrap();
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[8..12].copy_from_slice(&8u32.to_le_bytes());
        std::fs::write(&path, bytes).unwrap();
        assert!(matches!(load(&path), Err(SaveError::UnsupportedVersion(8))));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
