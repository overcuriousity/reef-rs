//! The world file: one tank, complete, in a form that refuses to load if damaged.
//!
//! Layout: the magic bytes `REEFWRLD`, the format version (u32), the payload length (u64) and
//! the payload's CRC-32 (u32), all little-endian, then the payload: the serialised world.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::world::World;

pub mod v10;
pub mod v11;
pub mod v12;
pub mod v13;
pub mod v14;
pub mod v15;
pub mod v16;
pub mod v17;
pub mod v18;
pub mod v19;
pub mod v20;
pub mod v21;
pub mod v22;
pub mod v23;
pub mod v24;
pub mod v25;
pub mod v26;
pub mod v27;
pub mod v28;
pub mod v29;
pub mod v30;
pub mod v31;
pub mod v32;
pub mod v9;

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
/// From here on the program reads format 9 alone (owner, 2026-12-08: no legacy is carried): a
/// tank of format 7 or 8 is first carried to format 9 by the program of commit 683fdf7, one of
/// formats 2 to 6 to format 7 by that of commit e361680 (`reef migrate` of each).
/// 10: two parameters, `microbe.cost_photo` (carbon fixed by light is built in at the cost of
/// growth respiration) and `light.symbiont_peak` (the corals' symbionts keep their own
/// absorption) (2026-12-08, the algae against their culture).
/// 11: the parameter `microbe.maint_photo`, the upkeep of a strain that carries photosynthesis
/// (2026-12-08, the algae's own upkeep).
/// 12: photoacclimation: every coral cell's `pigment` and the parameters `coral.acclim_days`,
/// `coral.pigment_min` and `coral.excess_set`, and heat dissipation `coral.npq_max`
/// (2026-12-09, the corals adapt to light).
/// 13: the water solved as a fluid: the pumps as jets, the `hydro` parameters, the day's solve
/// pending when the tank was saved (`World::pending_flow`, settled); `physics.return_flow`,
/// `physics.mean_flow`, `organic.u_settle` and `coral.canopy_flow` gone (2026-12-09, the
/// tank's flow).
/// 14: the tank holds animals, its parameters the animals' section, a coral's body its catch of
/// copepods (stage 3: copepods as representatives of ten real animals, run by their species'
/// rule with inherited dials, seeded per litre of rock; the front glass's film, one slot per tile after both layers' slots, `crate::glass`). Format 14 is defined by the tasks of
/// stage 3 together, built on format 13 (owner, 2026-12-08: stage 3's earlier formats, never
/// published, became this one; it was format 10 on the rock faces, then 13 on the corals'
/// light, before master went on). Stage 3's foragers (patch 2b, 2026-12-09) added
/// `Animals::foragers` after the swarm's list: a format-14 file saved before them is refused.
/// 15: a second stream turbine high on the left wall across the rock tops, and the `hydro`
/// parameters `upper_turnover_per_h` and `rock_top_share` (2026-12-09, owner: two strong
/// turbines and rock that narrows upward in the water's solve).
/// 16: an animal's flag `on_face`, standing on the rock's front face (2026-12-09, owner: the rock
/// as one surface from its top to its front face; animals-alive plan).
/// 17: a forager's sex (`Forager::female`) and the open water's gametes and larvae
/// (`Animals::water`) (2026-12-09, stage 3 patch 2c: trochus spawning).
/// 18: the hidden copepods in pools on the rock and sand (`Animals::pools`), one simulated
/// copepod one real copepod (2026-12-10, design 2026-12-10-copepod-pools-design.md).
/// 19: forager networks, minds and gain become starting rule dials plus default rule state;
/// cohorts carry dials instead of networks (2026-12-10, trochus behaviour rules).
/// 20: every coral colony and drifting piece carries a persisted Network or Rule controller;
/// format-19 networks are preserved exactly (2026-12-10, coral behaviour comparison).
/// 21: one simulated trochus is one real snail; each format-20 representative becomes three
/// one-snail foragers at the same place (2026-12-10, trochus one per animal).
/// 22: species audit fixes — animal sex & spermatophore broods on `Animal`, Trochus CaCO3
/// `shell_mol` and `Animals::shells`, `Colony::last_spawn_step`, `Stony::brood_cooldown_days`,
/// `Body::temp_min` (dead `k_tan`/`k_no3`/`k_po4` and `light.scatter_reach` dropped), and
/// diatom frustule silica `Strain::{pool_si, pore_si}`; migration also heals legacy doubled
/// scent signatures, bogus harm, and hostless coral symbionts (2026-12-10).
/// 23: the current carries the turbulent eddy viscosity of its solve (2026-12-11, swimmers
/// carried by the water).
/// 24: the bristle worms' density `animal.worms_per_l_rock`, and `microbe.graze_crowding` gone
/// (2026-12-11, stage 3 patch 3a).
/// 25: the glass flag `on_glass` on every animal instead of the forager's alone, so the swarm's
/// copepods climb the front glass (2026-12-11, stage 3 patch 3b, owner).
/// 26: a stony species' plate numbers `Stony::level_deg` and `Stony::plate_rise_deg`; the
/// plating Montipora joins a migrated tank's species (2026-12-12, design
/// 2026-12-12-montipora-design.md).
/// 27: Aiptasia: a coral species' `anemone` numbers, the polyps (`Animals::polyps`) and the
/// parameter `coral.touch_close_at`; a migrated tank gets the anemone species and one polyp
/// (2026-12-19, stage 3 patch 4, design 2026-12-13-stage3-patch4-aiptasia-design.md).
/// 28: a crab's inherited network, what it learned and what it is doing (`Forager::crab`)
/// (2026-12-24, stage 3 patch 5, design 2026-12-19-stage3-patch5-crab-design.md).
/// 29: the feeding ring and the food in the water (`World::food`) and a gramma's
/// network, memory and what it is doing (`Forager::fish`) (2026-12-28, stage 4, design
/// 2026-12-27-stage4-royal-gramma-design.md). It grows in place until the release of stage 4.
/// 30: a slug's network, memory and what it is doing (`Forager::slug`) (2026-12-30, design
/// 2026-12-30-berghia-design.md).
/// 31: who stands before the glass (`World::keeper`) and what a gramma knows of them (`FishState::keeper`)
/// (2027-01-02, design 2026-12-27-stage4-royal-gramma-design.md, section 6).
/// 32: what a gramma knows of its rivals (`FishState::contest`) (2027-01-02, design 2027-01-02-fighting-design.md).
/// 33: corpses and bones (`Animals::corpses`, `Forager::bone_mol`) (2027-01-02, design 2027-01-02-corpses-and-decay-design.md).
/// This program reads formats 9 to 33; format 9 is carried to
/// 10 by `v9`, 10 to 11 by `v10`, 11 to 12 by `v11`, 12 to 13 by `v12`, 13 to 14 by `v13`, 14 to
/// 15 by `v14`, 15 to 16 by `v15`, 16 to 17 by `v16`, 17 to 18 by `v17`, 18 to 19 by `v18`, 19 to
/// 20 by `v19`, 20 to 21 by `v20`, 21 to 22 by `v21`, 22 to 23 by `v22`, 23 to 24 by `v23`, 24 to 25 by `v24`, 25 to 26 by `v25`, 26 to 27 by `v26`, 27 to 28 by `v27`, 28 to 29 by `v28`, 29 to 30 by `v29`, 30 to 31 by `v30`, 31 to 32 by `v31`, 32 to 33 by `v32`.
pub const VERSION: u32 = 33;
/// The oldest format this program carries over.
pub const OLDEST: u32 = 9;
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
                    "world file format {v} is not supported (this program reads formats {OLDEST} to {VERSION}; a tank of format 7 or 8 is first carried to format 9 with `reef migrate` of the program of commit 683fdf7, one of formats 2 to 6 to format 7 with that of commit e361680)"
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
pub const UPGRADES: &[(u32, Upgrade)] = &[
    (9, upgrade_v9_to_v10),
    (10, upgrade_v10_to_v11),
    (11, upgrade_v11_to_v12),
    (12, upgrade_v12_to_v13),
    (13, upgrade_v13_to_v14),
    (14, upgrade_v14_to_v15),
    (15, upgrade_v15_to_v16),
    (16, upgrade_v16_to_v17),
    (17, upgrade_v17_to_v18),
    (18, upgrade_v18_to_v19),
    (19, upgrade_v19_to_v20),
    (20, upgrade_v20_to_v21),
    (21, upgrade_v21_to_v22),
    (22, upgrade_v22_to_v23),
    (23, upgrade_v23_to_v24),
    (24, upgrade_v24_to_v25),
    (25, upgrade_v25_to_v26),
    (26, upgrade_v26_to_v27),
    (27, upgrade_v27_to_v28),
    (28, upgrade_v28_to_v29),
    (29, upgrade_v29_to_v30),
    (30, upgrade_v30_to_v31),
    (31, upgrade_v31_to_v32),
    (32, upgrade_v32_to_v33),
];

/// Format 9 to 10: the tank stays as it is and gains two parameters; see `v9::World::upgrade`.
fn upgrade_v9_to_v10(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v9::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let (world, notes) = old.upgrade();
    Ok((postcard::to_allocvec(&world).expect("a world always serialises"), notes))
}

/// Format 10 to 11: the tank stays as it is and gains one parameter; see `v10::World::upgrade`.
fn upgrade_v10_to_v11(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v10::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let (world, notes) = old.upgrade();
    Ok((postcard::to_allocvec(&world).expect("a world always serialises"), notes))
}

/// Format 11 to 12: the tank stays as it is and its symbionts start at full pigment; see
/// `v11::World::upgrade`.
fn upgrade_v11_to_v12(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v11::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let (world, notes) = old.upgrade();
    Ok((postcard::to_allocvec(&world).expect("a world always serialises"), notes))
}

/// Format 12 to 13: the pumps become the program's jets and the water is solved anew; see
/// `v12::World::upgrade`.
fn upgrade_v12_to_v13(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v12::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let (world, notes) = old.upgrade();
    Ok((postcard::to_allocvec(&world).expect("a world always serialises"), notes))
}

/// Format 13 to 14: the tank stays as it is and holds no animals; its corals catch copepods as
/// the program's species of the same name do; see `v13::World::upgrade`.
fn upgrade_v13_to_v14(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v13::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let (world, notes) = old.upgrade();
    Ok((postcard::to_allocvec(&world).expect("a world always serialises"), notes))
}

/// Format 14 to 15: the tank gains the upper turbine and the two `hydro` values, and its water
/// is solved anew; see `v14::World::upgrade`. A format-14 file that does not decode was written
/// by an earlier build of that format (before stage 3's foragers).
fn upgrade_v14_to_v15(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v14::World = postcard::from_bytes(payload).map_err(|_| {
        SaveError::Invalid(
            "it is of format 14 but does not decode as format 14 was published: format 14 changed while stage 3 was built (a tank saved before stage 3's foragers is not read)".into(),
        )
    })?;
    let (world, notes) = old.upgrade();
    Ok((postcard::to_allocvec(&v15::World::from_world(world)).expect("a world always serialises"), notes))
}

/// Format 15 to 16: every animal stands where it stood, none on the rock's face; see
/// `v15::World::upgrade`.
fn upgrade_v15_to_v16(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v15::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let (world, notes) = old.upgrade();
    Ok((postcard::to_allocvec(&v16::World::from_world(world)).expect("a world always serialises"), notes))
}

/// Format 16 to 17: every forager gets a sex, the water no gametes or larvae; see
/// `v16::World::upgrade`.
fn upgrade_v16_to_v17(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v16::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let (world, notes) = old.upgrade();
    Ok((postcard::to_allocvec(&v17::World::from_world(world)).expect("a world always serialises"), notes))
}

/// Format 17 to 18: every copepod goes into the pool of its nearest surface as the ten it stood
/// for; see `v17::World::upgrade`.
fn upgrade_v17_to_v18(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v17::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let (world, notes) = old.upgrade();
    Ok((postcard::to_allocvec(&v18::World::from_world(world)).expect("a world always serialises"), notes))
}

/// Format 18 to 19: forager networks and minds become inherited rule dials and explicit state.
fn upgrade_v18_to_v19(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v18::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let (world, notes) = old.upgrade();
    Ok((postcard::to_allocvec(&v19::World::from_world(world)).expect("a world always serialises"), notes))
}

/// Format 19 to 20: every old coral network becomes a Network controller with identical weights.
fn upgrade_v19_to_v20(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v19::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let (world, notes) = old.upgrade();
    Ok((postcard::to_allocvec(&v21::World::from_world(world)).expect("a world always serialises"), notes))
}

/// Format 20 to 21: every three-head trochus representative becomes three one-head snails.
fn upgrade_v20_to_v21(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v21::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let upgraded = v20::upgrade(old);
    Ok((postcard::to_allocvec(&upgraded).expect("a world always serialises"), vec![v20::NOTE.to_string()]))
}

/// Format 21 to 22: species audit schema upgrade and production-state healing.
fn upgrade_v21_to_v22(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v21::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let (world, notes) = old.upgrade();
    let settled = World::from_bytes(&world.to_bytes()).expect("a world reads back what it wrote");
    Ok((postcard::to_allocvec(&v22::World::from_world(settled)).expect("a world always serialises"), notes))
}

/// Format 22 to 23: the tank's water is solved anew, its current keeping the eddy viscosity of
/// the solve; see `v22::World::upgrade`.
fn upgrade_v22_to_v23(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v22::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let (world, notes) = old.upgrade();
    Ok((postcard::to_allocvec(&v23::World::from_world(world)).expect("a world always serialises"), notes))
}

/// Format 23 to 24: the parameters gain the worm density, and the rock and sand a few bristle
/// worms; see `v23::World::upgrade`.
fn upgrade_v23_to_v24(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v23::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let (world, notes) = old.upgrade();
    Ok((postcard::to_allocvec(&v24::World::from_world(world)).expect("a world always serialises"), notes))
}

/// Format 24 to 25: the glass flag moves from the forager to every animal; see
/// `v24::World::upgrade`.
fn upgrade_v24_to_v25(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v24::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let (world, notes) = old.upgrade();
    Ok((postcard::to_allocvec(&v25::World::from_world(world)).expect("a world always serialises"), notes))
}

/// Format 25 to 26: the stony species gain the plate's numbers, 0, and the program's plating
/// Montipora joins the species; see `v25::World::upgrade`.
fn upgrade_v25_to_v26(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v25::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let (world, notes) = old.upgrade();
    Ok((postcard::to_allocvec(&v26::World::from_world(world)).expect("a world always serialises"), notes))
}

/// Format 26 to 27: the coral section gains `touch_close_at`, the tank the program's anemone
/// species and one polyp paid from its dead material; see `v26::upgrade`.
fn upgrade_v26_to_v27(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v26::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let world = v26::upgrade(old);
    Ok((postcard::to_allocvec(&v27::World::from_world(world)).expect("a world always serialises"), vec![v26::NOTE.to_string()]))
}

/// Format 27 to 28: a forager can be a crab with a network of its own, and the live rock's pair
/// of crabs joins the tank; see `v27`.
fn upgrade_v27_to_v28(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v27::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let (world, note) = old.upgrade();
    Ok((postcard::to_allocvec(&v28::World::from_world(world)).expect("a world always serialises"), vec![note]))
}

/// Format 28 to 29: the tank gets a feeding ring; see `v28`.
fn upgrade_v28_to_v29(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v28::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    Ok((postcard::to_allocvec(&v29::World::from_world(old.upgrade())).expect("a world always serialises"), vec![v28::NOTE.to_string()]))
}

/// Format 29 to 30: a forager can be a slug; see `v29`.
fn upgrade_v29_to_v30(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v29::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let world = v30::World::from_world(old.into_world());
    Ok((postcard::to_allocvec(&world).expect("a world always serialises"), vec![v29::NOTE.to_string()]))
}

/// Format 30 to 31: the fish can come to know who stands before the glass; see `v30`.
fn upgrade_v30_to_v31(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v30::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let world = v31::World::from_world(old.into_world());
    Ok((postcard::to_allocvec(&world).expect("a world always serialises"), vec![v30::NOTE.to_string()]))
}

/// Format 31 to 32: a fish can come to know its rivals; see `v31`.
fn upgrade_v31_to_v32(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v31::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    let world = v32::World::from_world(old.into_world());
    Ok((postcard::to_allocvec(&world).expect("a world always serialises"), vec![v31::NOTE.to_string()]))
}

/// Format 32 to 33: the dead stay where they died, and fish have bones; see `v32`.
fn upgrade_v32_to_v33(payload: &[u8]) -> Result<(Vec<u8>, Vec<String>), SaveError> {
    let old: v32::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
    Ok((old.into_world().to_bytes(), vec![v32::NOTE.to_string()]))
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
    // (a file of the current format whose checksum matches but which does not decode was
    // written by an earlier build of an unpublished format: format 14 before stage 3's foragers)
    let world = World::from_bytes(&payload).map_err(|_| {
        if from != VERSION {
            return SaveError::Corrupt;
        }
        SaveError::Invalid(format!(
            "it is of format {from} but does not decode as this program writes format {VERSION}"
        ))
    })?;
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

    #[test]
    fn a_format_older_than_9_is_refused_and_says_what_to_do() {
        for old in [7u32, 8] {
            let dir = temp_dir(&format!("format{old}"));
            let path = dir.join("w.reef");
            save(&small_world(1), &path).unwrap();
            let mut bytes = std::fs::read(&path).unwrap();
            bytes[8..12].copy_from_slice(&old.to_le_bytes());
            std::fs::write(&path, bytes).unwrap();
            let Err(e) = load(&path) else { panic!("a format {old} file was read") };
            assert!(matches!(e, SaveError::UnsupportedVersion(v) if v == old));
            assert!(e.to_string().contains("683fdf7") && e.to_string().contains("e361680"), "{e}");
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn format_34_is_refused() {
        let dir = temp_dir("format34");
        let path = dir.join("w.reef");
        save(&small_world(1), &path).unwrap();
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[8..12].copy_from_slice(&34u32.to_le_bytes());
        std::fs::write(&path, bytes).unwrap();
        assert!(matches!(load(&path), Err(SaveError::UnsupportedVersion(34))));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_format_29_tank_is_unchanged_and_a_slug_is_saved() {
        let dir = temp_dir("format30slug");
        let path = dir.join("w.reef");
        let mut w = small_world(3);
        write_as(&path, 29, &postcard::to_allocvec(&v29::World::from_world(w.clone())).unwrap());
        let (back, from, notes) = load_noted(&path).unwrap();
        assert_eq!((from, notes), (29, vec![v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]));
        assert!(back.to_bytes() == w.to_bytes());
        let (x, y) = w.rock_sites()[0];
        crate::animal::berghia::add(&mut w, crate::animal::Layer3::Rock, false, x as u16, y as u16).unwrap();
        w.animals.foragers.last_mut().unwrap().slug.as_mut().unwrap().memory.met(2, 0.01, 1.0);
        save(&w, &path).unwrap();
        assert!(load(&path).unwrap().animals.foragers == w.animals.foragers);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_format_28_tank_gets_a_feeding_ring() {
        let dir = temp_dir("format28");
        let path = dir.join("w.reef");
        let w = small_world(3);
        write_as(&path, 28, &postcard::to_allocvec(&v28::World::from_world(w.clone())).unwrap());
        let (back, from, notes) = load_noted(&path).unwrap();
        assert_eq!((from, notes), (28, vec![v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]));
        assert!(back.food.ring > 0 && back.food == w.food);
        assert!(back.to_bytes() == w.to_bytes(), "nothing else changes");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn how_readily_they_hide_is_saved_and_an_older_tank_gets_first_differences() {
        use crate::behaviour::{Hiding, HidingSpread};
        let dir = temp_dir("format29hiding");
        let path = dir.join("w.reef");
        let mut w = crate::testutil::small_world_with_copepods(3);
        crate::animal::pool::bring_out(&mut w, 5);
        let is = |w: &World, sp: u16, n: &str| w.animals.defs[usize::from(sp)].name == n;
        let k = w.animals.pools.iter().position(|p| is(&w, p.species, "tisbe")).unwrap();
        let odd = HidingSpread { mean: [-0.5, 0.25], var: [0.01, 0.02] };
        w.animals.pools[k].hiding = odd;
        w.animals.list[0].hiding = Hiding([0.5, 3.0]);
        save(&w, &path).unwrap();
        let back = load(&path).unwrap();
        assert_eq!((back.animals.pools[k].hiding, back.animals.list[0].hiding), (odd, Hiding([0.5, 3.0])));
        // format 28 knew none of it: all get what a new tank's have
        write_as(&path, 28, &postcard::to_allocvec(&v28::World::from_world(w.clone())).unwrap());
        let back = load_noted(&path).unwrap().0;
        for p in &back.animals.pools {
            let spread = if is(&back, p.species, "tisbe") || is(&back, p.species, "elasmopus") { 0.09 } else { 0.0 };
            assert!(p.hiding.mean == [0.0; 2] && p.hiding.var.iter().all(|v| (v - spread).abs() < 1e-12), "{:?}", p.hiding);
        }
        let out = &back.animals.list;
        assert!(out.len() == w.animals.list.len() && out[0].hiding != out[1].hiding && out[0].hiding != Hiding([0.5, 3.0]));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// `w` as an upgrade to format 33 leaves it: its fish's bones come in from outside.
    fn with_bones_from_outside(w: &World) -> World {
        let bones = w.animals.foragers.last().unwrap().bone_mol;
        assert!(bones > 0.0);
        let mut w = w.clone();
        w.ledger.imported.add(crate::animal::corpse::bone_elements(bones));
        w
    }

    #[test]
    fn a_format_30_fish_has_met_nobody_and_what_it_learns_is_saved() {
        let dir = temp_dir("format30keeper");
        let path = dir.join("w.reef");
        let mut w = small_world(3);
        let hole = crate::animal::gramma::holes(&w)[0].0;
        crate::animal::gramma::add(&mut w, hole).unwrap();
        let fish = |w: &World| w.animals.foragers.last().unwrap().fish.clone().unwrap();
        let mut old = w.clone();
        // (its network had never read the sense of a person)
        old.animals.foragers.last_mut().unwrap().fish.as_mut().unwrap().mind.now.0[crate::animal::gramma::GIN_SHY] = 7.5;
        write_as(&path, 30, &postcard::to_allocvec(&v30::World::from_world(old)).unwrap());
        let (back, from, notes) = load_noted(&path).unwrap();
        assert_eq!((from, notes), (30, vec![v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]));
        assert!(back.to_bytes() == with_bones_from_outside(&w).to_bytes(), "nothing else changes");
        w.apply(crate::equipment::Command::Presence { x: 40, y: 20 }).unwrap();
        w.animals.foragers.last_mut().unwrap().fish.as_mut().unwrap().keeper.trust = 0.4;
        save(&w, &path).unwrap();
        let back = load(&path).unwrap();
        assert!(back.keeper == w.keeper && back.keeper.is_some() && fish(&back) == fish(&w));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_format_31_fish_has_met_no_rival_and_what_it_learns_of_them_is_saved() {
        let dir = temp_dir("format31rivals");
        let path = dir.join("w.reef");
        let mut w = small_world(3);
        let hole = crate::animal::gramma::holes(&w)[0].0;
        crate::animal::gramma::add(&mut w, hole).unwrap();
        w.apply(crate::equipment::Command::Presence { x: 40, y: 20 }).unwrap();
        let mut met = w.clone();
        let contest = &mut met.animals.foragers.last_mut().unwrap().fish.as_mut().unwrap().contest;
        (contest.tired, contest.known) = (0.5, vec![(7, 0.2)]);
        contest.beaten_at(3);
        write_as(&path, 31, &postcard::to_allocvec(&v31::World::from_world(met.clone())).unwrap());
        let (back, from, notes) = load_noted(&path).unwrap();
        assert_eq!((from, notes), (31, vec![v31::NOTE.to_string(), v32::NOTE.to_string()]));
        assert!(back.to_bytes() == with_bones_from_outside(&w).to_bytes(), "nothing else changes");
        save(&met, &path).unwrap();
        assert!(load(&path).unwrap().to_bytes() == met.to_bytes());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_half_eaten_meal_goes_on_after_a_save() {
        let dir = temp_dir("format29meal");
        let path = dir.join("w.reef");
        let mut w = small_world(3);
        w.apply(crate::equipment::Command::Feed { grams: 0.02 }).unwrap();
        (0..5).for_each(|_| w.step());
        assert!(!w.food.morsels.is_empty());
        save(&w, &path).unwrap();
        let mut back = load(&path).unwrap();
        (0..5).for_each(|_| w.step());
        (0..5).for_each(|_| back.step());
        assert!(back.to_bytes() == w.to_bytes());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_format_22_tank_gets_its_eddy_viscosity() {
        let dir = temp_dir("format22");
        let path = dir.join("w.reef");
        let w = small_world(3);
        let before = w.inventory();
        write_as(&path, 22, &postcard::to_allocvec(&v22::World::from_world(w)).unwrap());
        let (back, from, notes) = load_noted(&path).unwrap();
        assert_eq!(from, 22);
        assert_eq!(notes[notes.len() - 10], v23::NOTE);
        assert_eq!(notes.last().map(String::as_str), Some(v32::NOTE));
        assert_eq!(back.current.nu_t.len(), back.current.v.len());
        assert!(back.current.nu_t.iter().any(|&nu| nu > 0.0), "the eddy viscosity is solved anew");
        assert!(back.drift_since(before) < 1e-12);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn format_23_upgrades_with_a_few_worms_and_amphipods() {
        use crate::world::MIGRATED_WORM_SHARE;
        let dir = temp_dir("format23");
        let path = dir.join("w.reef");
        let w = small_world(3);
        let before = w.inventory();
        write_as(&path, 23, &postcard::to_allocvec(&v23::World::from_world(w.clone())).unwrap());
        let (back, from, notes) = load_before_crabs(&path).unwrap();
        assert_eq!(from, 23);
        assert_eq!(notes, vec![v23::NOTE.to_string(), v24::NOTE.to_string(), v25::NOTE.to_string(), v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]);
        let per_l = crate::params::Params::default_params().animal.worms_per_l_rock;
        assert_eq!(back.params.animal.worms_per_l_rock, per_l, "the program's worm density");
        let worm = back.animals.defs.iter().position(|d| d.name == "capitella").unwrap() as u16;
        let want = MIGRATED_WORM_SHARE * per_l * back.rock_litres();
        assert!(want > 0.0);
        assert!((back.animals.heads_of(worm) - want).abs() <= 1e-9 * want, "{} against {want}", back.animals.heads_of(worm));
        assert!(back.animals.list.iter().all(|a| a.species != worm), "no single worm");
        let amp = back.animals.defs.iter().position(|d| d.name == "elasmopus").unwrap() as u16;
        let amp_l = crate::params::Params::default_params().animal.amphipods_per_l_rock;
        let want_amp = crate::world::MIGRATED_AMPHIPOD_SHARE * amp_l * back.rock_litres();
        assert!((back.animals.heads_of(amp) - want_amp).abs() <= 1e-9 * want_amp, "a few amphipods too");
        assert!(back.drift_since(before) < 1e-12, "drift {}", back.drift_since(before));
        // every other byte as before, but the pore particles that paid for the worms
        let mut expected = w.clone();
        expected.params.animal.worms_per_l_rock = per_l;
        expected.params.animal.amphipods_per_l_rock = crate::params::Params::default_params().animal.amphipods_per_l_rock;
        expected.pore = back.pore.clone();
        expected.animals.pools = back.animals.pools.clone();
        polyp_as_upgraded(&mut expected, &back);
        assert!(back.to_bytes() == expected.to_bytes(), "nothing else changes");
        let pom = crate::fields::Field::PomC as usize;
        assert!(back.pore.f[pom].iter().sum::<f64>() < w.pore.f[pom].iter().sum::<f64>(), "the dead material paid");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn format_24_upgrades_with_a_few_amphipods() {
        let dir = temp_dir("format24amp");
        let path = dir.join("w.reef");
        let mut w = small_world(3);
        w.params.animal.amphipods_per_l_rock = 7.0;
        write_as(&path, 24, &postcard::to_allocvec(&v24::World::from_world(w.clone())).unwrap());
        let (back, from, notes) = load_before_crabs(&path).unwrap();
        assert_eq!(from, 24);
        assert_eq!(notes.last().map(String::as_str), Some(v32::NOTE));
        let per_l = crate::params::Params::default_params().animal.amphipods_per_l_rock;
        assert!(per_l > 0.0);
        assert_eq!(back.params.animal.amphipods_per_l_rock, per_l, "the program's amphipod density");
        let amp = back.animals.defs.iter().position(|d| d.name == "elasmopus").unwrap() as u16;
        let want = crate::world::MIGRATED_AMPHIPOD_SHARE * per_l * back.rock_litres();
        assert!(want > 0.0);
        assert!((back.animals.heads_of(amp) - want).abs() <= 1e-9 * want, "{} against {want}", back.animals.heads_of(amp));
        assert!(back.animals.list.iter().all(|a| a.species != amp), "no single amphipod");
        assert!(back.drift_since(w.inventory()) < 1e-12, "drift {}", back.drift_since(w.inventory()));
        // every other byte as before, but the pore particles that paid for them
        let mut expected = w.clone();
        expected.params.animal.amphipods_per_l_rock = per_l;
        expected.pore = back.pore.clone();
        expected.animals.pools = back.animals.pools.clone();
        polyp_as_upgraded(&mut expected, &back);
        assert!(back.to_bytes() == expected.to_bytes(), "nothing else changes");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn format_24_upgrades_with_the_glass_flag_on_the_animal() {
        let dir = temp_dir("format24glass");
        let path = dir.join("w.reef");
        let mut w = small_world(3);
        let mut f = crate::animal::tests::forager(9_000, 10.5, 10.5);
        (f.a.layer, f.a.on_glass) = (crate::animal::Layer3::Front, true);
        w.animals.foragers.push(f);
        w.animals.next_id = w.animals.next_id.max(9_001);
        write_as(&path, 24, &postcard::to_allocvec(&v24::World::from_world(w.clone())).unwrap());
        let (back, from, notes) = load_before_crabs(&path).unwrap();
        assert_eq!(from, 24);
        assert_eq!(notes.last().map(String::as_str), Some(v32::NOTE));
        let snail = back.animals.foragers.iter().find(|f| f.a.id == 9_000).unwrap();
        assert!(snail.a.on_glass, "the snail stays on the glass");
        assert!(back.animals.list.iter().all(|a| !a.on_glass));
        let mut expected = w.clone();
        amphipods_as_upgraded(&mut expected, &back);
        assert!(back.to_bytes() == expected.to_bytes(), "nothing else changes but the amphipods");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn format_25_upgrades_with_montipora_added_and_the_tank_unchanged() {
        let dir = temp_dir("format25");
        let path = dir.join("w.reef");
        let mut w = small_world(3);
        // a tank of format 25 knew only the two first species
        w.corals.species.truncate(2);
        assert!(w.corals.colonies.iter().all(|c| c.species < 2));
        write_as(&path, 25, &postcard::to_allocvec(&v25::World::from_world(w.clone())).unwrap());
        let (back, from, notes) = load_before_crabs(&path).unwrap();
        assert_eq!((from, notes), (25, vec![v25::NOTE.to_string(), v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]));
        let names: Vec<&str> = back.corals.species.iter().map(|s| s.name.as_str()).collect();
        // (and the program's anemone, added by the upgrade's last step)
        assert_eq!(names, ["pocillopora_damicornis", "pulsing_xenia", "montipora_capricornis", "exaiptasia_diaphana"]);
        assert_eq!(back.corals.species[2], crate::coral::species::built_in()[2]);
        assert_eq!(back.corals.species[0].stony.as_ref().unwrap().level_deg, 0.0, "Pocillopora grows as before");
        let mut expected = w.clone();
        aiptasia_as_upgraded(&mut expected, &back);
        assert!(back.to_bytes() == expected.to_bytes(), "nothing else changes");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// As `load_noted`, without the pair of crabs the last upgrade puts in: the tests of the
    /// older upgrades compare the tank with what it was.
    fn load_before_crabs(path: &Path) -> Result<(World, u32, Vec<String>), SaveError> {
        let last = |payload: &[u8]| {
            let old: v27::World = postcard::from_bytes(payload).map_err(|_| SaveError::Corrupt)?;
            Ok((postcard::to_allocvec(&v28::World::from_world(old.into_world())).unwrap(), vec![v27::NOTE.to_string()]))
        };
        let mut chain = UPGRADES.to_vec();
        *chain.iter_mut().find(|u| u.0 == 27).unwrap() = (27, last);
        load_with(path, &chain)
    }

    #[test]
    fn an_old_tank_gets_a_pair() {
        for name in ["format17.reef", "format26.reef"] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name);
            let (mut w, _, notes) = load_noted(&path).unwrap();
            assert_eq!(notes.last().map(String::as_str), Some(v32::NOTE));
            let (before, ..) = load_before_crabs(&path).unwrap();
            let n = before.animals.foragers.len();
            let crabs = &w.animals.foragers[n..];
            assert_eq!(crabs.iter().map(|f| f.a.female).collect::<Vec<_>>(), [true, false], "{name}");
            assert!(crabs.iter().all(|f| f.crab.as_ref().is_some_and(|c| c.hidden && c.home.is_some())));
            assert!(w.animals.foragers[..n] == before.animals.foragers[..]);
            assert!(w.animals.pools == before.animals.pools && w.pool == before.pool);
            // the books close over the upgrade, and over the first steps after it
            assert!(w.drift_since(before.inventory()) < 1e-12, "{name}");
            let start = w.inventory();
            (0..6).for_each(|_| w.step());
            assert!(w.drift_since(start) < 1e-12, "{name}: {}", w.drift_since(start));
        }
    }

    #[test]
    fn a_full_tank_gets_none_and_says_so() {
        let dir = temp_dir("format27full");
        let path = dir.join("w.reef");
        let mut w = small_world(3);
        w.params.animal.max_foragers = 1;
        write_as(&path, 27, &postcard::to_allocvec(&v27::World::from_world(w.clone())).unwrap());
        let (back, _, notes) = load_noted(&path).unwrap();
        assert_eq!(notes, [v27::NOTE_NO_ROOM, v28::NOTE, v29::NOTE, v30::NOTE, v31::NOTE, v32::NOTE]);
        assert!(back.to_bytes() == w.to_bytes(), "nothing changes");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_tank_of_format_28_gets_no_second_pair() {
        let dir = temp_dir("format28pair");
        let path = dir.join("w.reef");
        let mut w = small_world(3);
        assert!(w.seed_rock_crabs());
        save(&w, &path).unwrap();
        assert!(load(&path).unwrap().to_bytes() == w.to_bytes());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_format_27_tank_reads_unchanged() {
        let dir = temp_dir("format27");
        let path = dir.join("w.reef");
        let mut w = small_world(3);
        w.animals.foragers.push(crate::animal::tests::forager(9_000, 10.5, 10.5));
        w.animals.next_id = w.animals.next_id.max(9_001);
        write_as(&path, 27, &postcard::to_allocvec(&v27::World::from_world(w.clone())).unwrap());
        let (back, from, notes) = load_before_crabs(&path).unwrap();
        assert_eq!((from, notes), (27, vec![v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]));
        assert!(back.animals.foragers.iter().all(|f| f.crab.is_none()));
        assert!(back.to_bytes() == w.to_bytes(), "nothing changes");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Format 27's cohorts had no parents: they load as they were.
    #[test]
    fn format_27_cohorts_load() {
        let dir = temp_dir("format27cohort");
        let path = dir.join("t.reef");
        let mut w = crate::testutil::small_world(3);
        w.animals.water.cohorts.push(crate::animal::tests::cohort(10.0, 20.0, 2.4e-9));
        w.animals.water.sperm = vec![0.0, 5.0];
        write_as(&path, 27, &postcard::to_allocvec(&v27::World::from_world(w.clone())).unwrap());
        let (back, from, _) = load_noted(&path).unwrap();
        assert_eq!(from, 27);
        assert_eq!(back.animals.water, w.animals.water);
        assert!(back.animals.water.cohorts[0].parents.is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_crab_keeps_what_it_learned_through_a_save() {
        let dir = temp_dir("format28crab");
        let path = dir.join("w.reef");
        let mut w = small_world(3);
        let id = crate::animal::crab::tests::settle_crab(&mut w);
        for _ in 0..3 {
            w.step();
        }
        let c = w.animals.foragers.iter_mut().find(|f| f.a.id == id).unwrap().crab.as_mut().unwrap();
        c.mind.now.0[7] = 0.123;
        c.gut_c = 1.0e-9;
        save(&w, &path).unwrap();
        let back = load(&path).unwrap();
        assert_eq!(back.animals, w.animals);
        assert!(back.to_bytes() == w.to_bytes());
        back.check_shape().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_format_26_tank_gets_one_polyp_paid_from_its_dead_material() {
        let dir = temp_dir("format26");
        let path = dir.join("w.reef");
        let w = small_world(3);
        assert!(w.animals.polyps.is_empty());
        write_as(&path, 26, &postcard::to_allocvec(&v26::World::from_world(w.clone())).unwrap());
        let (back, from, notes) = load_before_crabs(&path).unwrap();
        assert_eq!((from, notes), (26, vec![v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]));
        assert_eq!(back.animals.polyps.len(), 1);
        assert_eq!(back.corals.species.iter().filter(|s| s.plan == crate::coral::BodyPlan::Anemone).count(), 1);
        assert_eq!(back.params.coral.touch_close_at, crate::params::Params::default_params().coral.touch_close_at);
        // the books close: the polyp's matter is what the pores lost
        assert!(back.inventory().rel_diff(w.inventory()) < 1e-12, "{}", back.inventory().rel_diff(w.inventory()));
        back.check_shape().unwrap();
        let mut expected = w.clone();
        aiptasia_as_upgraded(&mut expected, &back);
        assert!(back.to_bytes() == expected.to_bytes(), "nothing else changes");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_format_26_tank_without_dead_material_gets_none() {
        use crate::fields::Field;
        let dir = temp_dir("format26bare");
        let path = dir.join("w.reef");
        let mut w = small_world(3);
        for f in [Field::PomC, Field::PomN, Field::PomP] {
            w.pore.f[f as usize].iter_mut().for_each(|v| *v = 0.0);
        }
        write_as(&path, 26, &postcard::to_allocvec(&v26::World::from_world(w.clone())).unwrap());
        let (back, _, notes) = load_before_crabs(&path).unwrap();
        assert_eq!(notes, vec![v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]);
        assert!(back.animals.polyps.is_empty(), "no polyp where no dead material lies");
        assert!(back.corals.colonies.iter().all(|c| !back.corals.is_anemone(c)));
        let mut expected = w.clone();
        expected.corals.species = back.corals.species.clone();
        assert!(back.to_bytes() == expected.to_bytes(), "the species only");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_format_25_tank_reads_through_26_to_27() {
        let dir = temp_dir("format25to27");
        let path = dir.join("w.reef");
        let mut w = small_world(3);
        w.corals.species.truncate(2);
        write_as(&path, 25, &postcard::to_allocvec(&v25::World::from_world(w.clone())).unwrap());
        let (back, from, notes) = load_noted(&path).unwrap();
        assert_eq!((from, notes), (25, vec![v25::NOTE.to_string(), v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]));
        let names: Vec<&str> = back.corals.species.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["pocillopora_damicornis", "pulsing_xenia", "montipora_capricornis", "exaiptasia_diaphana"], "each once");
        assert_eq!(back.animals.polyps.len(), 1);
        assert!(back.inventory().rel_diff(w.inventory()) < 1e-12);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Writes `payload` as a world file of format `version`.
    fn write_as(path: &Path, version: u32, payload: &[u8]) {
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&version.to_le_bytes());
        bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        bytes.extend_from_slice(&crc32fast::hash(payload).to_le_bytes());
        bytes.extend_from_slice(payload);
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn a_format_9_tank_is_the_same_tank_with_the_two_new_parameters() {
        let dir = temp_dir("format9");
        let path = dir.join("w.reef");
        let mut w = small_world(3);
        w.params.light.pigment_peak = 6.5;
        let payload = postcard::to_allocvec(&v9::World::from_current(&w)).unwrap();
        write_as(&path, 9, &payload);
        let (back, from, notes) = load_before_crabs(&path).unwrap();
        assert_eq!(from, 9);
        assert_eq!(
            notes,
            vec![
                v9::NOTE.to_string(),
                v10::NOTE.to_string(),
                v11::NOTE.to_string(),
                v12::NOTE.to_string(),
                v13::NOTE.to_string(),
                v14::NOTE.to_string(),
                v15::NOTE.to_string(),
                v16::NOTE.to_string(),
                v17::NOTE.to_string(),
                v18::NOTE.to_string(), v19::NOTE.to_string(), v20::NOTE.to_string(), v21::NOTE.to_string(), v22::NOTE.to_string(), v23::NOTE.to_string(), v24::NOTE.to_string(), v25::NOTE.to_string(), v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()
            ]
        );
        assert_eq!(back.params.microbe.cost_photo, v9::COST_PHOTO);
        assert_eq!(back.params.light.pigment_peak, 6.5);
        assert_eq!(back.params.light.symbiont_peak, 6.5, "the symbionts absorb as they did");
        let mut expected = w.clone();
        // the animals' section comes from the program (`v13`)
        expected.params.animal = crate::params::Params::default_params().animal;
        expected.params.microbe.cost_photo = v9::COST_PHOTO;
        expected.params.light.symbiont_peak = 6.5;
        expected.params.microbe.maint_photo = w.params.microbe.maint;
        solved_as_upgraded(&mut expected);
        glass_as_upgraded(&mut expected, &back);
        worms_as_upgraded(&mut expected, &back);
        assert!(back.to_bytes() == expected.to_bytes(), "nothing else changes");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_format_10_tank_is_the_same_tank_with_its_algae_on_the_upkeep_they_had() {
        let dir = temp_dir("format10");
        let path = dir.join("w.reef");
        let mut w = small_world(3);
        w.params.microbe.maint = 3.5;
        let payload = postcard::to_allocvec(&v10::World::from_current(&w)).unwrap();
        write_as(&path, 10, &payload);
        let (back, from, notes) = load_before_crabs(&path).unwrap();
        assert_eq!(from, 10);
        assert_eq!(
            notes,
            vec![
                v10::NOTE.to_string(),
                v11::NOTE.to_string(),
                v12::NOTE.to_string(),
                v13::NOTE.to_string(),
                v14::NOTE.to_string(),
                v15::NOTE.to_string(),
                v16::NOTE.to_string(),
                v17::NOTE.to_string(),
                v18::NOTE.to_string(), v19::NOTE.to_string(), v20::NOTE.to_string(), v21::NOTE.to_string(), v22::NOTE.to_string(), v23::NOTE.to_string(), v24::NOTE.to_string(), v25::NOTE.to_string(), v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()
            ]
        );
        assert_eq!(back.params.microbe.maint_photo, 3.5, "the algae pay what they paid");
        let mut expected = w.clone();
        // the animals' section comes from the program (`v13`)
        expected.params.animal = crate::params::Params::default_params().animal;
        expected.params.microbe.maint_photo = 3.5;
        solved_as_upgraded(&mut expected);
        glass_as_upgraded(&mut expected, &back);
        worms_as_upgraded(&mut expected, &back);
        assert!(back.to_bytes() == expected.to_bytes(), "nothing else changes");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_format_11_tank_is_the_same_tank_its_symbionts_at_full_pigment() {
        let dir = temp_dir("format11");
        let path = dir.join("w.reef");
        let mut w = crate::testutil::coral_world(3);
        assert!(!w.corals.colonies[0].cells.is_empty());
        w.params.coral.acclim_days = 99.0;
        let payload = postcard::to_allocvec(&v11::World::from_current(&w)).unwrap();
        write_as(&path, 11, &payload);
        let (back, from, notes) = load_before_crabs(&path).unwrap();
        assert_eq!(from, 11);
        assert_eq!(
            notes,
            vec![v11::NOTE.to_string(), v12::NOTE.to_string(), v13::NOTE.to_string(), v14::NOTE.to_string(), v15::NOTE.to_string(), v16::NOTE.to_string(), v17::NOTE.to_string(), v18::NOTE.to_string(), v19::NOTE.to_string(), v20::NOTE.to_string(), v21::NOTE.to_string(), v22::NOTE.to_string(), v23::NOTE.to_string(), v24::NOTE.to_string(), v25::NOTE.to_string(), v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]
        );
        let defaults = crate::params::Params::default_params().coral;
        assert_eq!(back.params.coral.acclim_days, defaults.acclim_days, "new parameters from the defaults");
        assert!(back.corals.colonies[0].cells.iter().all(|c| c.pigment == 1.0));
        let mut expected = w.clone();
        // the animals' section comes from the program (`v13`)
        expected.params.animal = crate::params::Params::default_params().animal;
        expected.params.coral.acclim_days = defaults.acclim_days;
        // format 12 to 13 solves the water anew, the corals in it
        expected.current = crate::hydro::solve_flow(&expected.flow_input(), &expected.params.hydro, None).0;
        glass_as_upgraded(&mut expected, &back);
        worms_as_upgraded(&mut expected, &back);
        assert!(back.to_bytes() == expected.to_bytes(), "nothing else changes");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The step the day's snapshot of `w` is taken at, and the world stepped just past it: a
    /// solve is pending and nobody has delivered it.
    fn world_in_the_pending_window(seed: u64) -> World {
        let mut w = small_world(seed);
        w.step = crate::world::FLOW_AT;
        w.step();
        assert!(w.flow_job().is_some(), "a solve is pending");
        w
    }

    #[test]
    fn saving_in_the_pending_window_continues_bit_for_bit() {
        let dir = temp_dir("pending");
        let path = dir.join("w.reef");
        let mut straight = world_in_the_pending_window(4);
        let apply_at = straight.pending_flow.as_ref().unwrap().apply_at;
        save(&straight, &path).unwrap();
        let mut resumed = load(&path).unwrap();
        assert_eq!(resumed.pending_flow.as_ref().map(|p| p.apply_at), Some(apply_at), "the pending field is saved");
        assert!(resumed.to_bytes() == straight.to_bytes());
        // a few steps up to and past the step the field applies at
        straight.step = apply_at - 2;
        resumed.step = apply_at - 2;
        for _ in 0..4 {
            straight.step();
            resumed.step();
        }
        assert!(straight.pending_flow.is_none() && resumed.pending_flow.is_none(), "applied");
        assert!(resumed.to_bytes() == straight.to_bytes(), "a reloaded tank continues as it would have");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_pending_field_whose_step_has_passed_applies_at_the_next_step() {
        let dir = temp_dir("pending-late");
        let path = dir.join("w.reef");
        let w = world_in_the_pending_window(5);
        save(&w, &path).unwrap();
        let mut back = load(&path).unwrap();
        let (_, field, _) = back.settled_flow().unwrap();
        back.pending_flow.as_mut().unwrap().apply_at = back.step - 3;
        back.step();
        assert!(back.pending_flow.is_none());
        assert!(back.current == field, "the late field took effect");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A tank written by the program of format 12 (`reef new --seed 3 --length-cells 75
    /// --depth-m 0.3 --start-unix 1700000000`, commit 08b3b5b).
    #[test]
    fn format_12_upgrades_with_a_solved_field() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/format12.reef");
        let (back, from, notes) = load_noted(&path).unwrap();
        assert_eq!(from, 12);
        assert_eq!(notes, vec![v12::NOTE.to_string(), v13::NOTE.to_string(), v14::NOTE.to_string(), v15::NOTE.to_string(), v16::NOTE.to_string(), v17::NOTE.to_string(), v18::NOTE.to_string(), v19::NOTE.to_string(), v20::NOTE.to_string(), v21::NOTE.to_string(), v22::NOTE.to_string(), v23::NOTE.to_string(), v24::NOTE.to_string(), v25::NOTE.to_string(), v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]);
        let kinds: Vec<_> = back.equip.pumps.iter().map(|p| p.kind).collect();
        use crate::flow::PumpKind;
        assert_eq!(
            kinds,
            [PumpKind::Return, PumpKind::Overflow, PumpKind::Turbine, PumpKind::Turbine],
            "three jets, and the upper turbine of format 15"
        );
        assert!(back.pending_flow.is_none());
        assert_eq!(back.params.hydro, crate::params::Params::default_params().hydro);
        // (the polyp format 27 puts in stands in the water from the next day's solve on)
        let mut without_polyp = back.clone();
        without_polyp.corals.colonies.retain(|c| !back.corals.is_anemone(c));
        let solved = crate::hydro::solve_flow(&without_polyp.flow_input(), &back.params.hydro, None).0;
        assert!(back.current == solved, "the field is the solve of the loaded tank");
        let (w, h) = (back.grid.w, back.grid.h);
        let moving = (0..crate::current::SLABS * w * h).filter(|&i| back.current.v[i] != [0.0; 3]).count();
        assert!(moving > w * h, "the water moves: {moving} moving slab cells");
    }

    /// A tank written by the program of format 26 (`reef new --seed 3 --length-cells 75
    /// --depth-m 0.3 --rocks 1 --rock-height 0.3 --start-unix 1700000000`, commit 8e68828): a
    /// real file reads into format 27 with one polyp paid from its dead material.
    #[test]
    fn a_real_format_26_tank_reads_with_one_polyp() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/format26.reef");
        let (back, from, notes) = load_noted(&path).unwrap();
        assert_eq!((from, notes), (26, vec![v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]));
        assert_eq!(back.animals.polyps.len(), 1, "a new tank's rock holds dead material");
        let names: Vec<String> = back.corals.species.iter().map(|s| s.name.clone()).collect();
        let program: Vec<String> = crate::coral::species::built_in().into_iter().map(|s| s.name).collect();
        assert_eq!(names, program);
        back.check_shape().unwrap();
    }

    /// `expected` with the bristle worms the upgrade from format 23 puts in (`v23`) and the
    /// amphipods the upgrade from format 24 puts in (`v24`): `amphipods_as_upgraded` with worms.
    fn worms_as_upgraded(expected: &mut World, back: &World) {
        migrated_as_upgraded(expected, back, true);
    }

    /// `expected` with the amphipods the upgrade from format 24 puts in (`v24`).
    fn amphipods_as_upgraded(expected: &mut World, back: &World) {
        migrated_as_upgraded(expected, back, false);
    }

    /// Checks that `back` holds every pool of `expected` as it was, `MIGRATED_AMPHIPOD_SHARE` of
    /// a new tank's amphipods and, with `worms`, `MIGRATED_WORM_SHARE` of its worms, all paid
    /// from the pore particles; then gives `expected` the program's densities, those animals
    /// and the particles that are left.
    fn migrated_as_upgraded(expected: &mut World, back: &World, worms: bool) {
        use crate::fields::Field;
        let defaults = crate::params::Params::default_params().animal;
        let mut seeded = vec![("elasmopus", crate::world::MIGRATED_AMPHIPOD_SHARE * defaults.amphipods_per_l_rock)];
        if worms {
            seeded.push(("capitella", crate::world::MIGRATED_WORM_SHARE * defaults.worms_per_l_rock));
        }
        let ids: Vec<(u16, f64)> = seeded
            .iter()
            .map(|(name, per_l)| (back.animals.defs.iter().position(|d| d.name == *name).unwrap() as u16, *per_l))
            .collect();
        let others: Vec<_> =
            back.animals.pools.iter().filter(|p| ids.iter().all(|(sp, _)| p.species != *sp)).cloned().collect();
        assert!(others == expected.animals.pools, "the other pools are as they were");
        let mut paid = 0.0;
        for (sp, per_l) in ids {
            let want = per_l * expected.rock_litres();
            assert!((back.animals.heads_of(sp) - want).abs() <= 1e-9 * want, "{} of {sp} against {want}", back.animals.heads_of(sp));
            paid += back.animals.pools.iter().filter(|p| p.species == sp).map(|p| p.carbon()).sum::<f64>();
        }
        paid += polyp_as_upgraded(expected, back);
        let pom = |w: &World| w.pore.f[Field::PomC as usize].iter().sum::<f64>();
        assert!((pom(expected) - pom(back) - paid).abs() <= 1e-9 * paid, "paid from the dead material");
        if worms {
            expected.params.animal.worms_per_l_rock = defaults.worms_per_l_rock;
        }
        expected.params.animal.amphipods_per_l_rock = defaults.amphipods_per_l_rock;
        expected.animals.pools = back.animals.pools.clone();
        for f in [Field::PomC, Field::PomN, Field::PomP] {
            expected.pore.f[f as usize] = back.pore.f[f as usize].clone();
        }
    }

    /// Checks that `back` holds one adult polyp on the rock, and the program's species, and gives
    /// `expected` those species, the polyp and its colony, as the upgrade from format 26 puts
    /// them in (`v26`); the pores are left as they were. Returns the carbon the polyp holds,
    /// which the pores' dead particles paid.
    fn polyp_as_upgraded(expected: &mut World, back: &World) -> f64 {
        assert_eq!(back.animals.polyps.len(), 1, "one polyp");
        let p = &back.animals.polyps[0];
        assert_eq!((p.stage, p.adrift, p.layer), (crate::animal::polyp::STAGE_ADULT, false, crate::config::Layer::Rock));
        let names: Vec<&str> = back.corals.species.iter().map(|s| s.name.as_str()).collect();
        let program: Vec<String> = crate::coral::species::built_in().into_iter().map(|s| s.name).collect();
        assert_eq!(names, program, "the program's species, each once");
        let c = back.corals.colonies.iter().find(|c| c.id == p.colony).unwrap().clone();
        assert_eq!(back.corals.colonies.last(), Some(&c), "the polyp's colony comes last");
        expected.corals.species = back.corals.species.clone();
        expected.corals.colonies.push(c.clone());
        expected.corals.next_id = back.corals.next_id;
        expected.corals.occ = back.corals.occ.clone();
        expected.animals.polyps = back.animals.polyps.clone();
        expected.animals.next_id = back.animals.next_id;
        c.tissue_c() + c.reserve_c
    }

    /// `polyp_as_upgraded`, and checks that the pores' dead particles paid for the polyp, and
    /// gives `expected` the particles that are left.
    fn aiptasia_as_upgraded(expected: &mut World, back: &World) {
        use crate::fields::Field;
        let paid = polyp_as_upgraded(expected, back);
        let pom = |w: &World| w.pore.f[Field::PomC as usize].iter().sum::<f64>();
        assert!((pom(expected) - pom(back) - paid).abs() <= 1e-9 * paid, "paid from the dead material");
        for f in [Field::PomC, Field::PomN, Field::PomP] {
            expected.pore.f[f as usize] = back.pore.f[f as usize].clone();
        }
    }

    /// `expected` with the open water and the glass's water of `back`: no format before 14
    /// holds the glass, which an upgrade brings back bare with its water taken from the open
    /// water (`a_format_13_tank_gains_bare_glass`).
    fn glass_as_upgraded(expected: &mut World, back: &World) {
        let g = expected.glass_base();
        expected.pool = back.pool;
        for f in 0..crate::fields::N_FIELDS {
            expected.pore.f[f][g..].copy_from_slice(&back.pore.f[f][g..]);
        }
    }

    /// `expected` with its water solved anew, as the upgrade from format 14 does.
    fn solved_as_upgraded(expected: &mut World) {
        expected.current = crate::hydro::solve_flow(&expected.flow_input(), &expected.params.hydro, None).0;
    }

    /// A tank of format 14 has three jets and knows neither `hydro.upper_turnover_per_h` nor
    /// `hydro.rock_top_share`: it comes back with the upper turbine where the program places it,
    /// both values from the defaults, its water solved anew, nothing else changed; a tank that
    /// has two turbines keeps them.
    #[test]
    fn a_format_14_tank_gains_the_upper_turbine_and_its_water_solved_anew() {
        use crate::flow::PumpKind;
        let dir = temp_dir("format14");
        let path = dir.join("w.reef");
        let mut w = crate::testutil::coral_world(3);
        w.equip.pumps.truncate(3);
        w.params.hydro.turbine_turnover_per_h = 24.0;
        w.corals.colonies[0].behaviour.network_mut().unwrap().w1[0][0] = 0.7654321;
        let payload = postcard::to_allocvec(&v14::World::from_world(w.clone())).unwrap();
        write_as(&path, 14, &payload);
        let (back, from, notes) = load_before_crabs(&path).unwrap();
        assert_eq!((from, notes), (14, vec![v14::NOTE.to_string(), v15::NOTE.to_string(), v16::NOTE.to_string(), v17::NOTE.to_string(), v18::NOTE.to_string(), v19::NOTE.to_string(), v20::NOTE.to_string(), v21::NOTE.to_string(), v22::NOTE.to_string(), v23::NOTE.to_string(), v24::NOTE.to_string(), v25::NOTE.to_string(), v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]));
        assert_eq!(back.corals.colonies[0].behaviour.network().unwrap().w1[0][0], 0.7654321, "the old network survives the whole chain exactly");
        let defaults = crate::params::Params::default_params().hydro;
        assert_eq!(back.params.hydro.turbine_turnover_per_h, 24.0, "the tank's values kept");
        assert_eq!(back.params.hydro.upper_turnover_per_h, defaults.upper_turnover_per_h);
        assert_eq!(back.params.hydro.rock_top_share, defaults.rock_top_share);
        let upper = crate::flow::upper_turbine(&back.grid, &back.cfg, &back.params.hydro);
        assert_eq!(back.equip.pumps[..3], w.equip.pumps[..], "its three jets as they were");
        assert_eq!(back.equip.pumps[3], upper);
        let mut expected = w.clone();
        expected.equip.pumps.push(upper.clone());
        expected.params.hydro.upper_turnover_per_h = defaults.upper_turnover_per_h;
        expected.params.hydro.rock_top_share = defaults.rock_top_share;
        solved_as_upgraded(&mut expected);
        worms_as_upgraded(&mut expected, &back);
        assert!(back.to_bytes() == expected.to_bytes(), "nothing else changes");
        // a tank with two turbines gets no third
        let mut two = w.clone();
        two.equip.pumps.push(upper.clone());
        write_as(&path, 14, &postcard::to_allocvec(&v14::World::from_world(two)).unwrap());
        let back = load(&path).unwrap();
        assert_eq!(back.equip.pumps.iter().filter(|p| p.kind == PumpKind::Turbine).count(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A tank written by the program of format 14 (`reef new --seed 3 --length-cells 75
    /// --depth-m 0.3 --start-unix 1700000000`, the stage3 program of 8043b3a): its animals come
    /// back where they were, none on the rock's face.
    #[test]
    fn format_14_upgrades_with_nobody_on_the_face() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/format14.reef");
        let (back, from, notes) = load_before_crabs(&path).unwrap();
        assert_eq!(from, 14);
        assert_eq!(notes, vec![v14::NOTE.to_string(), v15::NOTE.to_string(), v16::NOTE.to_string(), v17::NOTE.to_string(), v18::NOTE.to_string(), v19::NOTE.to_string(), v20::NOTE.to_string(), v21::NOTE.to_string(), v22::NOTE.to_string(), v23::NOTE.to_string(), v24::NOTE.to_string(), v25::NOTE.to_string(), v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]);
        assert!(back.animals.heads_of(0) > 0.0, "the new tank's copepods, hidden in pools since format 18");
        assert!(back.animals.list.iter().chain(back.animals.foragers.iter().map(|f| &f.a)).all(|a| !a.on_face));
    }

    /// A tank of format 15 comes back as it was, its animals where they stood and none on the
    /// rock's face; written as format 15 again it reads the same.
    #[test]
    fn a_format_15_tank_comes_back_with_nobody_on_the_face() {
        let dir = temp_dir("format15");
        let path = dir.join("w.reef");
        let mut w = crate::testutil::small_world(3);
        let mut snail = crate::animal::tests::forager(0, 4.0, 4.0);
        // format 15 keeps no sex: the upgrade draws it, so the tank compared holds the drawn one
        snail.a.female = crate::animal::spawn::female_of(&w.animals.defs[1], w.cfg.seed, 0);
        w.animals.foragers.push(snail);
        write_as(&path, 15, &postcard::to_allocvec(&v15::World::from_world(w.clone())).unwrap());
        let (back, from, notes) = load_before_crabs(&path).unwrap();
        assert_eq!((from, notes), (15, vec![v15::NOTE.to_string(), v16::NOTE.to_string(), v17::NOTE.to_string(), v18::NOTE.to_string(), v19::NOTE.to_string(), v20::NOTE.to_string(), v21::NOTE.to_string(), v22::NOTE.to_string(), v23::NOTE.to_string(), v24::NOTE.to_string(), v25::NOTE.to_string(), v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]));
        let (expected, _) = v20::upgrade(v21::World::from_world(w)).upgrade();
        let (mut expected, _) = v22::World::from_world(expected).upgrade();
        // the program's species the tank did not know join it (format 25 to 26)
        let added = v25::missing_species(&expected.corals.species);
        expected.corals.species.extend(added);
        expected.food.ring = crate::food::ring_place(&expected);
        worms_as_upgraded(&mut expected, &back);
        assert!(back.to_bytes() == expected.to_bytes(), "only the documented upgrades change it");
        assert!(back.animals.foragers.iter().all(|f| !f.a.on_face));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A tank of format 16 comes back with its foragers where they stood, each of the sex its
    /// tank's seed and its id draw, and no gametes or larvae in the water.
    #[test]
    fn format_16_upgrades_with_sexes_and_an_empty_water() {
        let dir = temp_dir("format16");
        let path = dir.join("w.reef");
        let mut w = crate::testutil::small_world(3);
        for id in 0..6 {
            w.animals.foragers.push(crate::animal::tests::forager(id, 4.0 + id as f32, 4.0));
        }
        w.animals.next_id = 6;
        write_as(&path, 16, &postcard::to_allocvec(&v16::World::from_world(w.clone())).unwrap());
        let (back, from, notes) = load_noted(&path).unwrap();
        assert_eq!((from, notes), (16, vec![v16::NOTE.to_string(), v17::NOTE.to_string(), v18::NOTE.to_string(), v19::NOTE.to_string(), v20::NOTE.to_string(), v21::NOTE.to_string(), v22::NOTE.to_string(), v23::NOTE.to_string(), v24::NOTE.to_string(), v25::NOTE.to_string(), v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]));
        let share = back.animals.defs[1].forager.as_ref().unwrap().spawn.as_ref().unwrap().female_share;
        for old in &w.animals.foragers {
            let new = back.animals.foragers.iter().find(|f| f.a.id == old.a.id).unwrap();
            assert_eq!((new.a.x, new.a.y, new.a.id), (old.a.x, old.a.y, old.a.id));
            assert_eq!(new.a.female, crate::animal::spawn::draw_female(w.cfg.seed, new.a.id, share));
        }
        assert!(back.animals.water.cohorts.is_empty() && back.animals.water.sperm.iter().all(|&s| s == 0.0));
        assert!(back.drift_since(w.inventory()) < 1e-12);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A tank written by the program of format 17 (`reef new --seed 3 --length-cells 75
    /// --depth-m 0.3 --start-unix 1700000000`, the stage3 program of 465c1eb): every copepod,
    /// a representative of ten, goes into a pool as ten hidden heads, its carbon exactly.
    #[test]
    fn format17_upgrades_with_every_copepod_in_a_pool() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/format17.reef");
        let bytes = std::fs::read(&path).unwrap();
        let old: v17::World = postcard::from_bytes(&bytes[HEADER_LEN..]).unwrap();
        let old_n = old.animals.list.iter().filter(|a| a.species == 0).count();
        let old_c: f64 = old.animals.list.iter().map(|a| a.carbon()).sum();
        assert!(old_n > 0);
        let (back, from, notes) = load_noted(&path).unwrap();
        assert_eq!((from, notes), (17, vec![v17::NOTE.to_string(), v18::NOTE.to_string(), v19::NOTE.to_string(), v20::NOTE.to_string(), v21::NOTE.to_string(), v22::NOTE.to_string(), v23::NOTE.to_string(), v24::NOTE.to_string(), v25::NOTE.to_string(), v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]));
        assert!(back.animals.list.iter().all(|a| a.species != 0), "no copepod outside");
        assert!((back.animals.heads_of(0) - 10.0 * old_n as f64).abs() < 1e-9);
        let pool_c: f64 = back.animals.pools.iter().filter(|p| p.species == 0).map(|p| p.carbon()).sum();
        assert!((pool_c - old_c).abs() <= 1e-12 * old_c, "{pool_c} against {old_c}");
    }

    /// Copepods of a format-17 tank standing in open water, in the front layer and in the back
    /// layer all land in pools, with every mole.
    #[test]
    fn copepods_in_open_water_and_the_back_layer_land_in_pools() {
        use crate::animal::Layer3;
        let dir = temp_dir("format17");
        let path = dir.join("w.reef");
        let mut w = crate::testutil::small_world(3);
        let (ox, oy) = crate::animal::senses::tests::open_water(&w, 2);
        for (id, layer) in [(0, Layer3::Rock), (1, Layer3::Front), (2, Layer3::Back)] {
            let mut a = crate::animal::tests::animal(id, ox as f32 + 0.5, oy as f32 + 0.5);
            a.layer = layer;
            w.animals.list.push(a);
        }
        w.animals.next_id = 3;
        write_as(&path, 17, &postcard::to_allocvec(&v17::World::from_world(w.clone())).unwrap());
        let back = load(&path).unwrap();
        assert!(back.animals.list.is_empty());
        assert!((back.animals.heads_of(0) - 30.0).abs() < 1e-9);
        assert!(back.drift_since(w.inventory()) < 1e-12);
    }

    #[test]
    fn a_format_17_tank_moves_trochus_to_rules() {
        use crate::animal::rule::{Dials, RuleState, starting_dials};
        let dir = temp_dir("format17-rules");
        let path = dir.join("w.reef");
        let mut w = crate::testutil::small_world(3);
        w.animals.foragers.clear();
        let ((fx, fy), _) = crate::animal::senses::tests::open_face(&w);
        let mut face = crate::animal::tests::forager(0, fx as f32 + 0.5, fy as f32 + 0.5);
        face.a.on_face = true;
        face.a.c *= 0.75;
        face.a.reserve = 0.2 * face.a.c;
        face.a.dials = Dials([4.0; 6]);
        face.state = RuleState { blocked_steps: 9 };
        face.blocked = true;
        let (gx, gy) = crate::animal::senses::tests::open_front_cell(&w);
        let mut glass = crate::animal::tests::forager(1, gx as f32 + 0.5, gy as f32 + 0.5);
        glass.a.layer = crate::animal::Layer3::Front;
        glass.a.on_glass = true;
        glass.a.female = false;
        glass.a.c *= 0.5;
        glass.a.reserve = 0.1 * glass.a.c;
        w.animals.foragers = vec![face, glass];
        w.animals.next_id = 2;
        let mut cohort = crate::animal::tests::cohort(10.0, 20.0, 2.4e-9);
        (cohort.mother, cohort.signature, cohort.age_s, cohort.settled) = (0, [0.1, 0.2, 0.3, 0.4], 1234.0, 5.0);
        w.animals.water.cohorts.push(cohort);
        let before = w.clone();
        let animal_carbon = w.animals.foragers.iter().map(|f| f.a.carbon()).sum::<f64>();
        let cohort_carbon = w.animals.water.cohorts[0].carbon();
        let payload = postcard::to_allocvec(&v17::World::from_world(w)).unwrap();
        write_as(&path, 17, &payload);
        let (back, from, notes) = load_before_crabs(&path).unwrap();
        assert_eq!(from, 17);
        assert!(notes.contains(&v17::NOTE.to_string()));
        assert_eq!(notes.last().map(String::as_str), Some(v32::NOTE));
        assert_eq!(back.animals.foragers.len(), 6);
        for (i, old) in before.animals.foragers.iter().enumerate() {
            for (j, new) in back.animals.foragers[3 * i..3 * i + 3].iter().enumerate() {
                assert_eq!((new.a.x, new.a.y, new.a.layer, new.a.on_glass, new.a.on_face),
                    (old.a.x, old.a.y, old.a.layer, old.a.on_glass, old.a.on_face));
                assert_eq!(new.a.id, if j == 0 { old.a.id } else { 1 + (2 * i + j) as u64 });
                assert_eq!((new.a.female, new.a.c, new.a.reserve, new.blocked), (old.a.female, old.a.c / 3.0, old.a.reserve / 3.0, old.blocked));
                assert_eq!(new.a.dials, starting_dials(&back.animals.defs[new.a.species as usize].dials));
                assert_eq!(new.state, RuleState::default());
            }
        }
        let (old, new) = (&before.animals.water.cohorts[0], &back.animals.water.cohorts[0]);
        assert_eq!((new.mother, new.signature, new.eggs, new.larvae, new.c_each, new.age_s, new.settled),
            (old.mother, old.signature, old.eggs, old.larvae, old.c_each, old.age_s, old.settled));
        assert_eq!(new.dials, starting_dials(&back.animals.defs[new.species as usize].dials));
        let upgraded_carbon = back.animals.foragers.iter().map(|f| f.a.carbon()).sum::<f64>();
        assert!((upgraded_carbon - animal_carbon).abs() <= 1e-12 * animal_carbon);
        assert_eq!(back.animals.water.cohorts[0].carbon(), cohort_carbon);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Format 13 knows no glass: a tank written so leaves its glass's film in the open water as
    /// particles and its water in the open water, and comes back with bare glass whose water
    /// is the open water's; every mole is still there.
    #[test]
    fn a_format_13_tank_gains_bare_glass() {
        let dir = temp_dir("format13glass");
        let path = dir.join("w.reef");
        let mut w = crate::testutil::coral_world(3);
        let g = w.glass_base();
        w.reg.strains[0].pore_c[g + 3] = 2e-7;
        let payload = postcard::to_allocvec(&v13::World::from_world(w.clone())).unwrap();
        write_as(&path, 13, &payload);
        let (back, _, _) = load_noted(&path).unwrap();
        assert_eq!(back.n_slots(), w.n_slots());
        assert!(back.reg.strains.iter().all(|s| s.pore_c[g..].iter().all(|&c| c == 0.0)), "bare glass");
        let (vol, conc) = (back.volumes(), back.conc_pool());
        let open = (0..back.n_slots() - g).find(|&t| vol.pore_water_m3[g + t] > 0.0).unwrap();
        let o2 = back.pore.f[crate::fields::Field::O2 as usize][g + open] / vol.pore_water_m3[g + open];
        assert!((o2 - conc[crate::fields::Field::O2 as usize]).abs() < 1e-9 * o2);
        assert!(back.drift_since(w.inventory()) < 1e-12, "every mole is still there");
        back.check_shape().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A tank of format 13 with corals is the same tank with no animals: its parameters gain
    /// the animals' section from the program, its species their catch of copepods from the
    /// program's species of the same name; nothing else is lost or made up.
    #[test]
    fn a_format_13_tank_is_the_same_tank_without_animals() {
        let dir = temp_dir("format13");
        let path = dir.join("w.reef");
        let mut w = crate::testutil::coral_world(3);
        assert!(w.animals.list.is_empty() && w.animals.foragers.is_empty(), "the coral world holds no animals");
        assert!(!w.corals.colonies.is_empty());
        w.params.animal.copepods_per_l_rock = 1.0;
        let payload = postcard::to_allocvec(&v13::World::from_world(w.clone())).unwrap();
        write_as(&path, 13, &payload);
        let (back, from, notes) = load_before_crabs(&path).unwrap();
        assert_eq!(from, 13);
        assert!(back.animals.foragers.is_empty(), "an upgraded tank holds no foragers");
        assert_eq!(notes, vec![v13::NOTE.to_string(), v14::NOTE.to_string(), v15::NOTE.to_string(), v16::NOTE.to_string(), v17::NOTE.to_string(), v18::NOTE.to_string(), v19::NOTE.to_string(), v20::NOTE.to_string(), v21::NOTE.to_string(), v22::NOTE.to_string(), v23::NOTE.to_string(), v24::NOTE.to_string(), v25::NOTE.to_string(), v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]);
        let defaults = crate::params::Params::default_params();
        assert_eq!(back.params.animal, defaults.animal, "the animals' section from the defaults");
        let catch = |name: &str| back.corals.species.iter().find(|s| s.name == name).map(|s| s.body.catch_copepods);
        assert!(catch("pocillopora_damicornis").is_some_and(|c| c > 0.0), "Pocillopora catches copepods");
        assert_eq!(catch("pulsing_xenia").unwrap_or(0.0), 0.0, "xenia does not");
        let mut expected = w.clone();
        expected.params.animal = defaults.animal;
        solved_as_upgraded(&mut expected);
        glass_as_upgraded(&mut expected, &back);
        worms_as_upgraded(&mut expected, &back);
        assert!(back.to_bytes() == expected.to_bytes(), "nothing else changes");
        // what it saves is the current format and reads back unchanged
        let again = dir.join("again.reef");
        save(&back, &again).unwrap();
        let (reread, format) = load_any(&again).unwrap();
        assert_eq!(format, VERSION);
        assert!(reread.to_bytes() == back.to_bytes());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The format the server's tank was in when the trochus rule came (pools, trochus on
    /// networks): its pools stay as they are, every trochus and cohort gets starting dials.
    #[test]
    fn a_format_18_tank_keeps_its_pools_and_moves_trochus_to_rules() {
        use crate::animal::rule::{RuleState, starting_dials};
        let dir = temp_dir("format18-pools-rules");
        let path = dir.join("w.reef");
        let mut w = crate::testutil::small_world(3);
        let (ox, oy) = crate::animal::senses::tests::open_water(&w, 2);
        w.animals.list.push(crate::animal::tests::animal(0, ox as f32 + 0.5, oy as f32 + 0.5));
        crate::animal::pool::merge_world(&mut w, 10);
        let ((fx, fy), _) = crate::animal::senses::tests::open_face(&w);
        w.animals.foragers = vec![crate::animal::tests::forager(1, fx as f32 + 0.5, fy as f32 + 0.5)];
        w.animals.next_id = 2;
        assert!(!w.animals.pools.is_empty() && !w.animals.foragers.is_empty(), "a tank with pools and snails");
        w.animals.water.cohorts.push(crate::animal::tests::cohort(10.0, 20.0, 2.4e-9));
        let before = w.clone();
        write_as(&path, 18, &postcard::to_allocvec(&v18::World::from_world(w)).unwrap());
        let (back, from, notes) = load_before_crabs(&path).unwrap();
        assert_eq!((from, notes), (18, vec![v18::NOTE.to_string(), v19::NOTE.to_string(), v20::NOTE.to_string(), v21::NOTE.to_string(), v22::NOTE.to_string(), v23::NOTE.to_string(), v24::NOTE.to_string(), v25::NOTE.to_string(), v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]));
        let new_ones = ["capitella", "elasmopus"].map(|n| back.animals.defs.iter().position(|d| d.name == n).unwrap() as u16);
        let kept: Vec<_> = back.animals.pools.iter().filter(|p| !new_ones.contains(&p.species)).cloned().collect();
        let mut as_before = before.animals.clone();
        as_before.first_differences(before.cfg.seed); // (all that the upgrade to 29 gives them)
        assert_eq!(kept, as_before.pools, "pools unchanged, beside the worms and amphipods the upgrades to 24 and 25 bring");
        assert_eq!(back.animals.list, as_before.list, "copepods outside unchanged");
        assert_eq!(back.animals.foragers.len(), 3 * before.animals.foragers.len());
        for (i, old) in before.animals.foragers.iter().enumerate() {
            for (j, new) in back.animals.foragers[3 * i..3 * i + 3].iter().enumerate() {
                assert_eq!(new.a.id, if j == 0 { old.a.id } else { before.animals.next_id + (2 * i + j - 1) as u64 });
                assert_eq!((new.a.x, new.a.y, new.a.c, new.a.reserve, new.a.female), (old.a.x, old.a.y, old.a.c / 3.0, old.a.reserve / 3.0, old.a.female));
                assert_eq!(new.a.dials, starting_dials(&back.animals.defs[new.a.species as usize].dials));
                assert_eq!(new.state, RuleState::default());
            }
        }
        let c = &back.animals.water.cohorts[0];
        assert_eq!(c.dials, starting_dials(&back.animals.defs[c.species as usize].dials));
        assert!(back.drift_since(before.inventory()) < 1e-12);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_format_19_tank_keeps_exact_coral_networks_in_controllers() {
        use crate::coral::controller::CoralBehaviour;
        use crate::coral::drift::Piece;
        let dir = temp_dir("format19-coral-controllers");
        let path = dir.join("w.reef");
        let mut w = crate::testutil::coral_world(3);
        let colony_net = w.corals.colonies[0].behaviour.network_mut().unwrap();
        colony_net.w1[0][0] = 0.123456;
        colony_net.b2[2] = -0.654321;
        let id = w.corals.next_id;
        w.corals.next_id += 1;
        w.corals.adrift.push(Piece {
            id, species: 1, form: 0, parent: Some(2), behaviour: CoralBehaviour::Network(crate::coral::brain::seeded_net(true)),
            host_c: 3e-3, sym_c: 1e-4, reserve_c: 5e-4, x: 2.0, y: 3.0, depth: 0.5, since_step: 7,
        });
        w.corals.adrift[0].behaviour.network_mut().unwrap().w2[6][0] = 0.333333;
        let old_nets = vec![
            w.corals.colonies[0].behaviour.network().unwrap().clone(),
            w.corals.adrift[0].behaviour.network().unwrap().clone(),
        ];
        let before = w.clone();
        let payload = postcard::to_allocvec(&v19::World::from_world(w)).unwrap();
        write_as(&path, 19, &payload);
        let (back, from, notes) = load_noted(&path).unwrap();
        assert_eq!((from, notes.last().map(String::as_str)), (19, Some(v32::NOTE)));
        let CoralBehaviour::Network(colony) = &back.corals.colonies[0].behaviour else { panic!("colony lost its network") };
        let CoralBehaviour::Network(piece) = &back.corals.adrift[0].behaviour else { panic!("piece lost its network") };
        assert_eq!(colony, &old_nets[0]);
        assert_eq!(piece, &old_nets[1]);
        let (old, new) = (&before.corals.colonies[0], &back.corals.colonies[0]);
        assert_eq!((new.id, new.layer, new.cells.clone(), new.reserve_c, new.skeleton_mol), (old.id, old.layer, old.cells.clone(), old.reserve_c, old.skeleton_mol));
        let (old, new) = (&before.corals.adrift[0], &back.corals.adrift[0]);
        assert_eq!((new.id, new.x, new.y, new.depth, new.host_c, new.sym_c, new.reserve_c),
            (old.id, old.x, old.y, old.depth, old.host_c, old.sym_c, old.reserve_c));
        assert!(back.drift_since(before.inventory()) < 1e-12);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_format_20_tank_splits_each_trochus_and_keeps_its_matter() {
        let dir = temp_dir("format20-single-trochus");
        let path = dir.join("w.reef");
        let mut w = crate::testutil::small_world(3);
        w.animals.foragers.clear();
        let ((fx, fy), _) = crate::animal::senses::tests::open_face(&w);
        let mut snail = crate::animal::tests::forager(7, fx as f32 + 0.5, fy as f32 + 0.5);
        snail.a.c *= 3.0;
        snail.a.reserve *= 3.0;
        snail.a.on_face = true;
        snail.a.age_s = 123_456.0;
        snail.a.dials.0[0] = 0.7;
        snail.state.blocked_steps = 9;
        snail.blocked = true;
        snail.a.female = false;
        w.animals.foragers.push(snail);
        let (ox, oy) = crate::animal::senses::tests::open_water(&w, 2);
        w.animals.list.push(crate::animal::tests::animal(0, ox as f32 + 0.5, oy as f32 + 0.5));
        w.animals.water.cohorts.push(crate::animal::tests::cohort(10.0, 20.0, 2.4e-9));
        w.animals.next_id = 8;
        let before = w.clone();
        let v20_bytes = postcard::to_allocvec(&v21::World::from_world(w)).unwrap();
        write_as(&path, 20, &v20_bytes);
        let (back, from, notes) = load_before_crabs(&path).unwrap();
        assert_eq!((from, notes), (20, vec![v20::NOTE.to_string(), v21::NOTE.to_string(), v22::NOTE.to_string(), v23::NOTE.to_string(), v24::NOTE.to_string(), v25::NOTE.to_string(), v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]));
        assert_eq!(back.animals.foragers.len(), 3);
        // (and 10 the polyp format 27 puts in)
        assert_eq!(back.animals.next_id, 11);
        assert_eq!(back.animals.polyps.iter().map(|p| p.id).collect::<Vec<_>>(), vec![10]);
        assert_eq!(back.animals.foragers.iter().map(|f| f.a.id).collect::<Vec<_>>(), vec![7, 8, 9]);
        assert_eq!(back.animals.list.len(), before.animals.list.len());
        assert_eq!(back.animals.water, before.animals.water);
        let old = &before.animals.foragers[0];
        let trochus_shell_per_c = back.animals.defs[1].body.shell_mol_per_c;
        for new in &back.animals.foragers {
            assert_eq!((new.a.c, new.a.reserve), (old.a.c / 3.0, old.a.reserve / 3.0));
            assert!((new.shell_mol - new.a.c * trochus_shell_per_c).abs() < 1e-12);
            assert_eq!((new.a.x, new.a.y, new.a.layer, new.a.stage, new.a.age_s), (old.a.x, old.a.y, old.a.layer, old.a.stage, old.a.age_s));
            assert_eq!((new.a.dials, new.a.signature, new.state, new.blocked, new.a.female), (old.a.dials, old.a.signature, old.state, old.blocked, old.a.female));
            assert_eq!((new.a.on_surface, new.a.on_face, new.a.on_glass), (old.a.on_surface, old.a.on_face, old.a.on_glass));
        }
        let old_c = old.a.c + old.a.reserve;
        let new_c = back.animals.foragers.iter().map(|f| f.a.c + f.a.reserve).sum::<f64>();
        assert!((new_c - old_c).abs() <= 1e-12 * old_c);
        assert!(back.drift_since(before.inventory()) < 1e-12);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn v21_to_v22_migration_heals_scent_harm_bare_sym_and_conserves_all_elements() {
        let dir = temp_dir("format21-to-22");
        let path = dir.join("w.reef");
        let mut w = crate::testutil::coral_world(7);
        let tisbe_scent = w.animals.defs[0].scent;
        let trochus_scent = w.animals.defs[1].scent;
        // Tisbe adult with doubled signature and bogus harm
        let (ox, oy) = crate::animal::senses::tests::open_water(&w, 2);
        let mut t = crate::animal::tests::animal(10, ox as f32 + 0.5, oy as f32 + 0.5);
        t.stage = (w.animals.defs[0].stages.len() - 1) as u8;
        t.harm = 0.08;
        t.signature = std::array::from_fn(|k| tisbe_scent[k] + 0.01);
        w.animals.list.push(t);
        // Trochus with doubled signature, bogus harm, female = true, shell_mol = 0 (not in v21)
        let ((fx, fy), _) = crate::animal::senses::tests::open_face(&w);
        let mut f = crate::animal::tests::forager(11, fx as f32 + 0.5, fy as f32 + 0.5);
        f.a.harm = 0.05;
        f.a.female = true;
        f.a.signature = std::array::from_fn(|k| trochus_scent[k] - 0.02);
        f.shell_mol = 0.0;
        w.animals.foragers.push(f);
        // Pool with bogus harm
        w.animals.pools.push(crate::animal::pool::Pool {
            hiding: Default::default(),
            slot: 0,
            species: 0,
            young: crate::animal::pool::Heads { n: 50.0, c: 1e-6, reserve: 1e-7, harm: 0.09 },
            adult: crate::animal::pool::Heads { n: 20.0, c: 2e-6, reserve: 2e-7, harm: 0.12 },
            dials: crate::behaviour::Dials([0.0; crate::behaviour::N_DIALS]),
            waiting: 0.0,
        });
        // Pocillopora cell with host_c = 0.0, sym_c = 1e-4 (bare-skeleton symbiont bug)
        let c0 = &mut w.corals.colonies[0];
        let old_host = c0.cells[0].host_c;
        w.pool[crate::fields::Field::PomC as usize] += old_host;
        w.pool[crate::fields::Field::PomN as usize] += old_host * crate::inventory::BIOMASS_N_PER_C;
        w.pool[crate::fields::Field::PomP as usize] += old_host * crate::inventory::BIOMASS_P_PER_C;
        c0.cells[0].host_c = 0.0;
        let bare_sym = c0.cells[0].sym_c;
        assert!(bare_sym > 0.0);
        // Old Xenia still has legacy attack_rate = 0.2 in v21
        w.corals.species[1].body.attack_rate = 0.2;
        w.corals.species[1].body.reach_cells = 3.0;
        w.corals.species[1].body.attack_cost = 2e-7;
        w.animals.next_id = 12;

        let inv_before = w.inventory();
        let pom_c_before = w.pool[crate::fields::Field::PomC as usize];
        let v21_bytes = postcard::to_allocvec(&v21::World::from_world(w)).unwrap();
        write_as(&path, 21, &v21_bytes);

        let (back, from, notes) = load_noted(&path).unwrap();
        assert_eq!((from, notes), (21, vec![v21::NOTE.to_string(), v22::NOTE.to_string(), v23::NOTE.to_string(), v24::NOTE.to_string(), v25::NOTE.to_string(), v26::NOTE.to_string(), v27::NOTE.to_string(), v28::NOTE.to_string(), v29::NOTE.to_string(), v30::NOTE.to_string(), v31::NOTE.to_string(), v32::NOTE.to_string()]));
        // Tisbe healed
        let bt = back.animals.list.iter().find(|a| a.id == 10).unwrap();
        assert_eq!(bt.harm, 0.0);
        for k in 0..crate::animal::species::SCENT_LEN {
            assert!((bt.signature[k] - 0.01).abs() < 1e-5, "tisbe sig[{k}]={}", bt.signature[k]);
        }
        if bt.female {
            assert_eq!(bt.mated_broods, crate::animal::breed::SPERMATOPHORE_BROODS);
        }
        // Trochus healed + shell initialized
        let bf = back.animals.foragers.iter().find(|f| f.a.id == 11).unwrap();
        assert_eq!(bf.a.harm, 0.0);
        assert!(bf.a.female);
        for k in 0..crate::animal::species::SCENT_LEN {
            assert!((bf.a.signature[k] - (-0.02)).abs() < 1e-5, "trochus sig[{k}]={}", bf.a.signature[k]);
        }
        assert!((bf.shell_mol - bf.a.c * back.animals.defs[1].body.shell_mol_per_c).abs() < 1e-12);
        // Pool harm reset
        assert_eq!((back.animals.pools[0].young.harm, back.animals.pools[0].adult.harm), (0.0, 0.0));
        // Bare-skeleton symbionts shed into detritus conserving all 6 elements
        assert_eq!(back.corals.colonies[0].cells[0].sym_c, 0.0);
        assert!((back.pool[crate::fields::Field::PomC as usize] - pom_c_before - bare_sym).abs() < 1e-12);
        // Xenia non-aggressive
        assert_eq!(back.corals.species[1].body.attack_rate, 0.0);
        assert_eq!(back.corals.species[1].body.reach_cells, 0.0);
        assert_eq!(back.corals.species[1].body.attack_cost, 0.0);
        // Diatom pore_si allocated
        let diatom = back.reg.strains.iter().find(|s| s.has(crate::strain::Ability::Shell)).unwrap();
        assert_eq!(diatom.pore_si.len(), diatom.pore_c.len());
        // Exact 6-element conservation (shell_mol booked into ledger.imported)
        assert!(back.drift_since(inv_before) < 1e-11, "drift={}", back.drift_since(inv_before));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn foragers_survive_a_save_and_load() {
        let dir = temp_dir("foragers");
        let path = dir.join("w.reef");
        let mut w = crate::testutil::small_world(3);
        let mut snail = crate::animal::tests::forager(7, 10.5, 12.5);
        snail.a.dials.0[0] = 0.7;
        snail.state.blocked_steps = 4;
        w.animals.foragers.push(snail);
        w.animals.next_id = 8;
        save(&w, &path).unwrap();
        let back = load(&path).unwrap();
        assert_eq!(back.animals.foragers, w.animals.foragers);
        assert!(back.to_bytes() == w.to_bytes());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A format-14 tank saved before foragers (patch 2a) no longer decodes: format 14 is
    /// unpublished (owner, 2026-12-08). The refusal names the format and does not panic.
    #[test]
    fn a_format_14_tank_from_before_foragers_is_refused_by_its_format() {
        let dir = temp_dir("format14-2a");
        let path = dir.join("w.reef");
        let w = crate::testutil::small_world(3);
        assert!(w.animals.foragers.is_empty());
        let as_14 = |w: &World| postcard::to_allocvec(&v14::World::from_world(w.clone())).unwrap();
        let empty = as_14(&w);
        let mut one = w.clone();
        one.animals.foragers.push(crate::animal::tests::forager(0, 4.0, 4.0));
        // the first byte that differs is the foragers' count, which a 2a file does not have
        let at = empty.iter().zip(as_14(&one)).position(|(a, b)| *a != b).unwrap();
        let mut old = empty.clone();
        old.remove(at);
        write_as(&path, 14, &old);
        let Err(e) = load(&path) else { panic!("a 2a file was read") };
        assert!(e.to_string().contains("format 14"), "{e}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
