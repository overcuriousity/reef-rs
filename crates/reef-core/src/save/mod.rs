//! The world file: one tank, complete, in a form that refuses to load if damaged.
//!
//! Layout: the magic bytes `REEFWRLD`, the format version (u32), the payload length (u64) and
//! the payload's CRC-32 (u32), all little-endian, then the payload: the serialised world.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::world::World;

pub mod v2;

pub const MAGIC: [u8; 8] = *b"REEFWRLD";
/// Raise this whenever the serialised world changes shape, parameters included, so that an
/// older file is refused instead of misread. 2: surface and flushing parameters (2026-12-03).
/// 3: rock cells have an inside slot; five parameters for it (2026-12-04). Format 3 is defined
/// by the tasks of plan 5 of stage 1 together: Task 3 added the light's row profile
/// (`World::light_profile`) without raising the number, because format 3 exists only since
/// Task 1 of that plan and no format-3 tank has been saved or published.
pub const VERSION: u32 = 3;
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

/// One step of the upgrade chain: rewrites the payload of the given format into the next one.
pub type Upgrade = fn(&[u8]) -> Result<Vec<u8>, SaveError>;

/// Upgrades from older formats: the format each applies to, and the function. There is no way
/// to carry a format 1 file over.
pub const UPGRADES: &[(u32, Upgrade)] = &[(2, upgrade_v2_to_v3)];

/// Format 2 to 3: every rock cell gets its inside; see `World::from_v2`.
fn upgrade_v2_to_v3(payload: &[u8]) -> Result<Vec<u8>, SaveError> {
    let old: v2::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    old.check().map_err(SaveError::Invalid)?;
    Ok(World::from_v2(old).to_bytes())
}

/// Reads a world from `path`, or says why it cannot be trusted.
pub fn load(path: &Path) -> Result<World, SaveError> {
    load_any(path).map(|(w, _)| w)
}

/// Reads a world of the current or an older format; returns it with the format it was read from.
pub fn load_any(path: &Path) -> Result<(World, u32), SaveError> {
    load_with(path, UPGRADES)
}

fn load_with(path: &Path, upgrades: &[(u32, Upgrade)]) -> Result<(World, u32), SaveError> {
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
    for version in from..VERSION {
        let (_, step) = upgrades.iter().find(|(v, _)| *v == version).ok_or(SaveError::UnsupportedVersion(from))?;
        payload = step(&payload)?;
    }
    let world: World = postcard::from_bytes(&payload).map_err(|_| SaveError::Corrupt)?;
    // A matching checksum says the file is as written, not that what was written is sound.
    world.check_shape().map_err(SaveError::Invalid)?;
    world.params.validate().map_err(|e| SaveError::Invalid(format!("parameters: {e}")))?;
    world.check_finite().map_err(SaveError::Invalid)?;
    Ok((world, from))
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
        let n = good.grid.n_slots();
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
        let why = refused(&|w| _ = w.light.cell.pop(), "light");
        assert!(why.contains("light"), "{why}");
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
    #[ignore = "a saved 3 mm tank is refused until file format 4 merges it onto 6 mm cells (stage 2 Task 3)"]
    fn the_saved_reference_tank_still_loads() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../worlds/reference-seed7-run-in-day22.reef");
        let (mut w, from) = load_any(&path).unwrap();
        assert_eq!(from, 2);
        assert_eq!(w.cfg, WorldConfig::reference(7));
        assert!(w.grid.n_inside() > 0);
        for (surface, _) in w.grid.inside_pairs() {
            assert!(w.reg.strains.iter().all(|s| s.pore_c[surface as usize] == 0.0), "rock surface {surface} is clean");
        }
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
        fn first(p: &[u8]) -> Result<Vec<u8>, SaveError> {
            assert_eq!(p.last(), Some(&1), "the later step must not have run yet");
            Ok(p[..p.len() - 1].to_vec())
        }
        fn second(p: &[u8]) -> Result<Vec<u8>, SaveError> {
            assert_eq!(p.last(), Some(&2));
            Ok(p[..p.len() - 1].to_vec())
        }
        let chain: &[(u32, Upgrade)] = &[(VERSION - 2, first), (VERSION - 1, second)];
        let (back, from) = load_with(&path, chain).unwrap();
        assert_eq!(from, VERSION - 2);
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

    /// Writes `old` as a format 2 file.
    fn write_v2(old: &v2::World, path: &Path) {
        let payload = postcard::to_allocvec(old).unwrap();
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        bytes.extend_from_slice(&crc32fast::hash(&payload).to_le_bytes());
        bytes.extend_from_slice(&payload);
        std::fs::write(path, bytes).unwrap();
    }

    /// Writes `old` as a format 2 file and loads it.
    fn upgraded(old: &v2::World, name: &str) -> Result<(World, u32), SaveError> {
        let dir = temp_dir(name);
        let path = dir.join("v2.reef");
        write_v2(old, &path);
        let result = load_any(&path);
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

    /// Format 2 had no light profile: an upgraded tank saved in daylight gets one from the lamp
    /// at its last light step and the open water as saved, close to what the run itself held.
    #[test]
    fn an_upgraded_lit_tank_gets_a_light_profile() {
        let mut w = small_world(4);
        w.shift_clock(12 * 3600);
        // 27 -> 33: the light step at 30 lights the tank, three steps before the save
        w.step = 27;
        for _ in 0..6 {
            w.step();
        }
        let (back, _) = upgraded(&w.to_v2(), "upgrade-v2-lit").unwrap();
        assert_eq!(back.light_profile.len(), back.grid.h);
        for (got, held) in back.light_profile.iter().zip(&w.light_profile) {
            for b in 0..crate::light::N_BANDS {
                assert!(held[b] > 0.0 && (got[b] / held[b] - 1.0).abs() < 1e-4, "{} vs {}", got[b], held[b]);
            }
        }
    }

    #[test]
    fn a_format_2_world_is_upgraded() {
        use crate::fields::{Field, N_DISSOLVED, N_FIELDS};
        let mut w = small_world(4);
        w.apply(Command::Feed { grams: 0.5 }).unwrap();
        // 55 -> 65: crosses the creep step at 59, where the map of who lives where is refreshed
        w.step = 55;
        for _ in 0..10 {
            w.step();
        }
        let mut old = w.to_v2();
        // best growth recorded on a rock surface, on sand and in the open water
        let (rock, rock_inside) = w.grid.inside_pairs()[3];
        let sand = (0..w.grid.n_porous()).find(|s| w.grid.inside_of(*s).is_none()).unwrap();
        old.best_slot[0] = Some(rock as usize);
        old.best_slot[1] = Some(sand);
        old.best_slot[2] = None;
        let (back, from) = upgraded(&old, "upgrade-v2").unwrap();
        assert_eq!(
            back.best_slot()[..3],
            [Some(rock_inside as usize), Some(sand), None],
            "best growth follows the biomass"
        );
        assert_eq!(from, 2);
        let g = &back.grid;
        assert_eq!(g.n_porous(), old.grid.cell_of_slot.len());
        assert_eq!(g.n_slots(), w.grid.n_slots());
        assert!(g.n_inside() > 100);
        same_inventory(w.inventory(), back.inventory());
        assert_eq!(back.params, Params::default_params());
        assert_eq!(back.light_profile, vec![[0.0; crate::light::N_BANDS]; g.h], "saved in the dark");
        let vol = back.volumes();
        for (surface, inside) in g.inside_pairs() {
            let (s, i) = (surface as usize, inside as usize);
            for strain in &back.reg.strains {
                assert_eq!(strain.pore_c[s], 0.0, "strain {} on rock surface {s}", strain.id);
                assert_eq!(strain.pore_c[i], old.reg.strains.iter().find(|o| o.id == strain.id).unwrap().pore_c[s]);
            }
            for f in N_DISSOLVED..N_FIELDS {
                assert_eq!(back.pore.f[f][s], 0.0, "particles on rock surface {s}");
            }
            let conc = |slot: usize| back.pore.f[Field::O2 as usize][slot] / vol.pore_water_m3[slot];
            assert!((conc(i) - conc(s)).abs() <= 1e-12 * conc(s), "slot {s}: {} vs {}", conc(i), conc(s));
        }
        for sand in (0..g.n_porous()).filter(|s| g.inside_of(*s).is_none()) {
            for f in 0..N_FIELDS {
                assert_eq!(back.pore.f[f][sand], old.pore.f[f][sand], "sand slot {sand} is untouched");
            }
        }
        for strain in &back.reg.strains {
            for (b, active) in strain.active.iter().enumerate() {
                let end = ((b + 1) * crate::net::BLOCK).min(g.n_slots());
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
        let (mut back, _) = upgraded(&w.to_v2(), "upgrade-dead").unwrap();
        same_inventory(w.inventory(), back.inventory());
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
        let mut old = w.to_v2();
        old.grid.kinds.iter_mut().filter(|k| **k == 1).for_each(|k| *k = 2);
        let (back, _) = upgraded(&old, "upgrade-no-rock").unwrap();
        assert_eq!(back.grid.n_inside(), 0);
        assert_eq!(back.grid.n_slots(), back.grid.n_porous());
        same_inventory(w.inventory(), back.inventory());
        // strains only in sand
        let mut old = w.to_v2();
        let rock: Vec<usize> = w.grid.inside_pairs().iter().map(|(s, _)| *s as usize).collect();
        for s in &mut old.reg.strains {
            for slot in &rock {
                s.pool_c += s.pore_c[*slot];
                s.pore_c[*slot] = 0.0;
            }
        }
        let (back, _) = upgraded(&old, "upgrade-sand-strains").unwrap();
        assert!(back.reg.strains.iter().all(|s| s.pore_c[w.grid.n_porous()..].iter().all(|c| *c == 0.0)));
        same_inventory(w.inventory(), back.inventory());
    }

    #[test]
    fn a_damaged_format_2_world_is_refused() {
        let w = small_world(2);
        let mut short = w.to_v2();
        short.pore.f[3].pop();
        assert!(matches!(upgraded(&short, "v2-short"), Err(SaveError::Invalid(why)) if why.contains("pore water")));
        let mut strain = w.to_v2();
        strain.reg.strains[2].pore_c.push(1.0);
        assert!(matches!(upgraded(&strain, "v2-strain"), Err(SaveError::Invalid(why)) if why.contains("strain")));
        let mut grid = w.to_v2();
        grid.grid.kinds.pop();
        assert!(matches!(upgraded(&grid, "v2-grid"), Err(SaveError::Invalid(why)) if why.contains("grid")));
        let mut renumbered = w.to_v2();
        renumbered.grid.kinds[0] = 1;
        assert!(
            matches!(upgraded(&renumbered, "v2-numbering"), Err(SaveError::Invalid(why)) if why.contains("numbering"))
        );
        // a format 3 payload declared as format 2 is not misread
        let dir = temp_dir("v3-as-v2");
        let path = dir.join("w.reef");
        save(&w, &path).unwrap();
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[8..12].copy_from_slice(&2u32.to_le_bytes());
        std::fs::write(&path, bytes).unwrap();
        assert!(matches!(load(&path), Err(SaveError::Corrupt | SaveError::Invalid(_))));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn format_4_is_refused() {
        let dir = temp_dir("format4");
        let path = dir.join("w.reef");
        save(&small_world(1), &path).unwrap();
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[8..12].copy_from_slice(&4u32.to_le_bytes());
        std::fs::write(&path, bytes).unwrap();
        assert!(matches!(load(&path), Err(SaveError::UnsupportedVersion(4))));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
