//! The world file: one tank, complete, in a form that refuses to load if damaged.
//!
//! Layout: the magic bytes `REEFWRLD`, the format version (u32), the payload length (u64) and
//! the payload's CRC-32 (u32), all little-endian, then the payload: the serialised world.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::world::World;

pub mod v7;
pub mod v8;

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
/// 8: the current in three dimensions, computed once and saved (2026-12-06, the completion of
/// stage 2). Format 8 is defined by the tasks of that plan together. From here on the program
/// reads format 7 and no older one: a tank of formats 2 to 6 is first carried to format 7 by
/// the program as it stood before (commit e361680, `reef migrate`).
/// 9: every rock cell has a face, the drawn front face, after the insides; the parameters
/// `physics.face_relief` and `light.back_share` (2026-12-08, films on the rock's drawn face).
pub const VERSION: u32 = 9;
/// The oldest format this program carries over.
pub const OLDEST: u32 = 7;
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
                write!(
                    f,
                    "world file format {v} is not supported (this program reads formats {OLDEST} to {VERSION}; an older tank is first carried to format {OLDEST} by the program of commit e361680)"
                )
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

/// Upgrades from older formats: the format each applies to, and the function.
pub const UPGRADES: &[(u32, Upgrade)] = &[(7, upgrade_v7_to_v8), (8, upgrade_v8_to_v9)];

/// Format 7 to 8: the tank stays as it is; its current is computed in three dimensions from
/// rock and sand, a xenia's stalks become paths, and the
/// plumes start at nothing; see `v7::World::upgrade`.
fn upgrade_v7_to_v8(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v7::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    old.check().map_err(SaveError::Invalid)?;
    let (world, notes) = old.upgrade();
    Ok((postcard::to_allocvec(&world).expect("a world always serialises"), notes))
}

/// Format 8 to 9: every rock cell gets a face, which takes its share of its back's water and
/// films; see `v8::World::upgrade`.
fn upgrade_v8_to_v9(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v8::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    old.grid.check().map_err(SaveError::Invalid)?;
    old.front.check().map_err(|e| SaveError::Invalid(format!("front layer: {e}")))?;
    old.check_slots().map_err(SaveError::Invalid)?;
    let (world, notes) = old.upgrade();
    Ok((world.to_bytes(), notes))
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
        let why = refused(&|w| _ = w.current.v.pop(), "current");
        assert!(why.contains("the current"), "{why}");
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

    /// The small tank of format 7 with both corals that the program wrote before format 8
    /// (`reef new`, `place-frags`, half a tank day).
    fn tiny_v7() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/save/fixtures/tiny-v7.reef")
    }

    #[test]
    fn a_format_7_file_loads_as_format_9() {
        let (mut w, from, notes) = load_noted(&tiny_v7()).unwrap();
        assert_eq!(from, 7);
        assert_eq!(notes, vec![v7::NOTE.to_string(), v8::NOTE.to_string()]);
        assert!(w.grid.n_face() > 0 && w.reg.strains.iter().all(|s| s.pore_c.len() == w.n_slots()), "it has faces");
        assert!(w.current.fits(w.grid.w, w.grid.h), "it has a current");
        assert!(w.current.v.iter().any(|v| *v != [0.0; 3]));
        assert_eq!(w.corals.colonies.len(), 3);
        w.corals.check([&w.grid, &w.front]).unwrap();
        // a xenia's stalks are paths now, and hold exactly the cells the colony held
        let mut soft = 0;
        for c in &w.corals.colonies {
            let Some(so) = &w.corals.species[c.species as usize].soft else { continue };
            soft += 1;
            let held: std::collections::BTreeSet<(usize, usize)> =
                c.stalks.iter().flat_map(|k| crate::coral::soft::stalk_cells(k, so)).collect();
            let cells: std::collections::BTreeSet<(usize, usize)> =
                c.cells.iter().map(|k| (k.x as usize, k.y as usize)).collect();
            assert_eq!(held, cells, "colony {}", c.id);
            assert!(c.stalks.iter().all(|k| k.angle == 0.0 && k.steps.iter().all(|st| st.upright)));
        }
        assert_eq!(soft, 2);
        let start = w.inventory();
        for _ in 0..5 {
            w.step();
        }
        assert!(w.drift_since(start) < 1e-12);
    }

    /// An upgraded tank is written in the current format at its next save, with no step run in
    /// between, and reads back as it was.
    #[test]
    fn a_format_7_file_saved_again_is_format_9_and_loads_back_equal() {
        let (w, from) = load_any(&tiny_v7()).unwrap();
        assert_eq!(from, 7);
        let dir = temp_dir("v7-saved-again");
        let path = dir.join("w.reef");
        save(&w, &path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), VERSION);
        let (back, from) = load_any(&path).unwrap();
        assert_eq!(from, 9);
        assert!(back.to_bytes() == w.to_bytes(), "the tank as it was upgraded");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_format_7_world_made_here_upgrades_as_its_format_8_does() {
        let w = lived_in(4);
        let payload = postcard::to_allocvec(&v7::World::from_current(&w)).unwrap();
        let (back, from, _) = loaded(7, &payload, "v7-made").unwrap();
        assert_eq!(from, 7);
        same_inventory(w.inventory(), back.inventory());
        let payload = postcard::to_allocvec(&v8::World::from_current(&w)).unwrap();
        let (via_8, _, _) = loaded(8, &payload, "v7-via-8").unwrap();
        assert!(back.to_bytes() == via_8.to_bytes(), "the tank as it was, with the current its rock gives");
    }

    #[test]
    fn a_format_8_world_upgrades_with_faces() {
        let mut w = lived_in(4);
        // a best growth recorded in the front layer, whose slots move up by the slice's faces
        let first_front = w.grid.n_slots();
        w.best_slot[0] = Some(first_front);
        let old = v8::World::from_current(&w);
        assert_eq!(old.reg.strains[0].pore_c.len(), w.n_slots() - w.grid.n_face() - w.front.n_face());
        assert_eq!(old.best_slot[0], Some(first_front - w.grid.n_face()));
        let payload = postcard::to_allocvec(&old).unwrap();
        let (back, from, notes) = loaded(8, &payload, "v8-faces").unwrap();
        assert_eq!(from, 8);
        assert_eq!(notes, vec![v8::NOTE.to_string()]);
        assert_eq!(back.n_slots(), w.n_slots());
        assert_eq!(back.best_slot[0], Some(first_front));
        assert_eq!((back.params.physics.face_relief, back.params.light.back_share), (v8::FACE_RELIEF, v8::BACK_SHARE));
        same_inventory(w.inventory(), back.inventory());
        // each face holds its back's concentration of every field and its back's density of
        // every strain
        let vol = back.volumes();
        assert!(back.grid.n_face() > 0);
        for (b, f) in back.grid.face_pairs() {
            let (b, f) = (b as usize, f as usize);
            for field in 0..crate::fields::N_FIELDS {
                let (cb, cf) = (back.pore.f[field][b] / vol.pore_water_m3[b], back.pore.f[field][f] / vol.pore_water_m3[f]);
                assert!((cb - cf).abs() <= 1e-12 * cb.abs(), "field {field} at face {f}: {cb} vs {cf}");
            }
            for s in &back.reg.strains {
                let (db, df) = (s.pore_c[b] / vol.crowd_m3[b], s.pore_c[f] / vol.crowd_m3[f]);
                assert!((db - df).abs() <= 1e-12 * db.abs(), "strain {} at face {f}: {db} vs {df}", s.id);
            }
        }
        let mut stepped = back.clone();
        let start = stepped.inventory();
        stepped.step();
        assert!(stepped.drift_since(start) < 1e-12);
    }

    #[test]
    fn a_damaged_format_7_world_is_refused() {
        let mut old = v7::World::from_current(&small_world(1));
        old.equip.pumps[0].x = old.grid.w + 5;
        let payload = postcard::to_allocvec(&old).unwrap();
        assert!(matches!(loaded(7, &payload, "v7-damaged"), Err(SaveError::Invalid(_))));
    }

    #[test]
    fn a_format_older_than_7_is_refused_and_says_what_to_do() {
        let dir = temp_dir("format6");
        let path = dir.join("w.reef");
        save(&small_world(1), &path).unwrap();
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[8..12].copy_from_slice(&6u32.to_le_bytes());
        std::fs::write(&path, bytes).unwrap();
        let Err(e) = load(&path) else { panic!("a format 6 file was read") };
        assert!(matches!(e, SaveError::UnsupportedVersion(6)));
        assert!(e.to_string().contains("e361680"), "{e}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn format_10_is_refused() {
        let dir = temp_dir("format10");
        let path = dir.join("w.reef");
        save(&small_world(1), &path).unwrap();
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[8..12].copy_from_slice(&10u32.to_le_bytes());
        std::fs::write(&path, bytes).unwrap();
        assert!(matches!(load(&path), Err(SaveError::UnsupportedVersion(10))));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Gives colony `i` (a xenia) a second upright stalk of three steps on free water beside
    /// its first, standing on rock if there is such a place, as format 7 would have held it.
    fn second_upright_stalk(w: &mut World, i: usize) {
        use crate::config::Layer;
        use crate::coral::soft::stalk_cells;
        use crate::coral::{FREE, SOFT, Stalk};
        let c = &w.corals.colonies[i];
        let so = w.corals.species[c.species as usize].soft.clone().unwrap();
        let width = so.stalk_width_cells.round() as usize;
        let (fx, fy) = c.stalks[0].foot();
        let fine = w.fine(Layer::Rock);
        let occ = &w.corals.occ[0];
        let fits = |stalk: &Stalk, standing: bool| {
            stalk_cells(stalk, &so).iter().all(|&(x, y)| fine.is_water(x, y) && occ.get(x, y) == FREE)
                && (!standing || {
                    let base = stalk.foot().1 as usize + 1;
                    let left = stalk.foot().0 as usize - width / 2;
                    (left..left + width).all(|x| fine.is_rock(x, base))
                })
        };
        let candidates = |standing: bool| {
            (width as i64 + 1..40)
                .flat_map(|d| [d, -d])
                .flat_map(|d| (-8i64..=8).map(move |dy| (d, dy)))
                .filter_map(|(d, dy)| {
                    let (x, y) = (fx as i64 - (width / 2) as i64 + d, fy as i64 + dy);
                    (x >= 0 && y >= 3).then(|| Stalk::upright(x as u16, y as u16, 3, width))
                })
                .find(|s| fits(s, standing))
        };
        let stalk = candidates(true).or_else(|| candidates(false)).expect("room for a second stalk");
        let cells = stalk_cells(&stalk, &so);
        let like = w.corals.colonies[i].cells[0].clone();
        for &(x, y) in &cells {
            w.corals.occ[0].set(&w.grid, x, y, SOFT);
            w.corals.colonies[i].cells.push(crate::coral::CoralCell { x: x as u16, y: y as u16, ..like.clone() });
        }
        w.corals.colonies[i].stalks.push(stalk);
        w.shape_changed(Layer::Rock, &cells);
    }

    fn cell_set(c: &crate::coral::Colony) -> std::collections::BTreeSet<(u16, u16)> {
        c.cells.iter().map(|k| (k.x, k.y)).collect()
    }

    #[test]
    fn a_format_7_tank_with_corals_migrates_without_gain_or_loss() {
        use crate::config::Layer;
        use crate::testutil::frag_site;
        let mut w = small_world(6);
        let (x, y) = frag_site(&w, 0, Layer::Rock, 0, 0);
        w.add_frag(0, 0, Layer::Rock, x, y).unwrap();
        let (x2, y2) = frag_site(&w, 1, Layer::Rock, x, 12);
        w.add_frag(1, 0, Layer::Rock, x2, y2).unwrap();
        second_upright_stalk(&mut w, 1);
        w.check_shape().unwrap();
        assert_eq!(w.corals.colonies[1].stalks.len(), 2, "a xenia of two stalks");
        let payload = postcard::to_allocvec(&v7::World::from_current(&w)).unwrap();
        let (mut back, from, _) = loaded(7, &payload, "v7-corals").unwrap();
        assert_eq!(from, 7);
        assert_eq!(back.corals.colonies.len(), 2);
        for (a, b) in w.corals.colonies.iter().zip(&back.corals.colonies) {
            assert_eq!(cell_set(a), cell_set(b), "colony {}", a.id);
            assert_eq!(a.stalks, b.stalks);
        }
        same_inventory(w.inventory(), back.inventory());
        back.corals.check([&back.grid, &back.front]).unwrap();
        let start = back.inventory();
        for _ in 0..5 {
            back.step();
        }
        assert!(back.drift_since(start) < 1e-12, "{}", back.drift_since(start));
    }

    #[test]
    fn the_feeding_share_of_an_old_tank_stays_as_it_was() {
        for (held, want) in [(0.02, 0.02), (0.1, 0.1), (0.3, 0.3)] {
            let mut w = small_world(1);
            w.params.equipment.feed_share_per_day = held;
            let payload = postcard::to_allocvec(&v7::World::from_current(&w)).unwrap();
            let (back, _, notes) = loaded(7, &payload, "v7-feed").unwrap();
            assert_eq!(back.params.equipment.feed_share_per_day, want, "a tank that held {held}");
            assert_eq!(notes, [v7::NOTE.to_string(), v8::NOTE.to_string()]);
        }
    }

    #[test]
    fn the_migrated_tank_has_a_current_and_no_plume() {
        let (w, from, _) = load_noted(&tiny_v7()).unwrap();
        assert_eq!(from, 7);
        assert!(w.current.fits(w.grid.w, w.grid.h));
        assert!(w.current.v.iter().any(|v| *v != [0.0; 3]), "the current moves");
        assert!(w.plumes, "a tank is an aquarium: its plumes are worked out");
        assert!(w.plume.is_empty(), "and start at nothing");
        assert_eq!(w.plume_day, crate::plume::PlumeDay::default());
        assert_eq!(w.params.plume.spread_m2_s, v7::PLUME_SPREAD_M2_S);
    }
}
