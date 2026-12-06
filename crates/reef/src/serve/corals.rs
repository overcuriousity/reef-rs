//! What viewers are told of the corals and the ground they stand on, built from a world
//! without changing it.

use reef_core::World;
use reef_core::config::Layer;
use reef_core::coral::soft;
use reef_core::coral::species::{BodyPlan, HostPigment};
use reef_core::light::N_BANDS;
use serde::Serialize;

use super::frame::to_byte;

/// What a flow byte of 127 stands for, m/s.
pub const FLOW_FULL_M_S: f64 = 1.0;
/// Shape flags of a coral cell: it carries tissue (its colony lives and the cell's `host_c`
/// is above 0), it is of a soft coral, its colony is dead.
pub const FLAG_PATCH: u8 = 1;
pub const FLAG_SOFT: u8 = 2;
pub const FLAG_DEAD: u8 = 8;
/// A tip within this angle of straight up is sent as pointing up, degrees.
const TIP_UP_DEG: f32 = 22.5;
/// The host byte that stands for the species' full tissue (`host_c_m2`).
const HOST_FULL_BYTE: f64 = 127.0;

/// A colony as the frame text lists it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ColonyRow {
    pub id: u32,
    /// Index into `Hello::species`.
    pub species: u16,
    /// Index into the species' forms.
    pub form: u8,
    /// 0 the rock layer, 1 the front layer.
    pub layer: u8,
    /// How many fine cells it takes.
    pub cells: u32,
    pub alive: bool,
    /// The current at the colony's place, `[vx, vy]` in m/s (`World::colony_current`).
    pub flow: [f32; 2],
}

/// A coral species as `Hello` names it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SpeciesRow {
    pub name: String,
    pub latin: String,
    pub plan: BodyPlan,
    /// The host's full tissue, mol C per m² of tissue.
    pub host_c_m2: f64,
    /// The symbionts' full density, mol C per m² of tissue.
    pub sym_c_m2_max: f64,
    pub forms: Vec<FormRow>,
}

/// A colour form of a species: its name and the pigments of its host's tissue.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FormRow {
    pub name: String,
    pub pigments: Vec<HostPigment>,
}

/// The species of the tank, in the order the tank keeps them.
pub fn species(world: &World) -> Vec<SpeciesRow> {
    world
        .corals
        .species
        .iter()
        .map(|s| SpeciesRow {
            name: s.name.clone(),
            latin: s.latin.clone(),
            plan: s.plan,
            host_c_m2: s.body.host_c_m2,
            sym_c_m2_max: s.body.sym_c_m2_max,
            forms: s.forms.iter().map(|f| FormRow { name: f.name.clone(), pigments: f.pigments.clone() }).collect(),
        })
        .collect()
}

/// The kinds picture: one byte per cell of 6 mm (0 water, 1 rock, 2 sand), row-major from the
/// surface down, the rock layer's `w × h` cells, then the front layer's.
pub fn kinds(world: &World) -> Vec<u8> {
    let (rock, front) = (world.grid.kinds_bytes(), world.front.kinds_bytes());
    assert_eq!(rock.len(), front.len(), "the two layers have as many cells");
    [rock, front].concat()
}

/// The colonies of the tank, in the order the tank keeps them.
pub fn colonies(world: &World) -> Vec<ColonyRow> {
    world
        .corals
        .colonies
        .iter()
        .zip(world.colony_currents())
        // along and down; the part to the back goes out with protocol 6
        .map(|(c, [vx, vy, _])| ColonyRow {
            id: c.id,
            species: c.species,
            form: c.form,
            layer: c.layer as u8,
            cells: c.cells.len() as u32,
            alive: c.alive,
            flow: [vx, vy],
        })
        .collect()
}

/// The shapes picture. `u32 n_cells`, then per cell 8 bytes: `x, y: u16` (fine cells),
/// `colony: u16` (index into the frame's `colonies`), `layer: u8` (0 rock, 1 front),
/// `flags: u8` (`FLAG_PATCH`, `FLAG_SOFT`, `FLAG_DEAD`); colonies in the tank's order, cells in
/// each colony's. Then `u16 n_stalks`, per stalk 9 bytes `colony, x, base_y, height: u16,
/// polyps: u8`. Then `u16 n_tips`, per live tip of a living colony 7 bytes `colony, x, y: u16`
/// (rounded), `dir: u8` (0 up, 1 up-left, 2 up-right).
///
/// A colony's index, the stalks and the tips are counted in 16 bits: at most `MOST_SENT` of
/// each are sent (the colonies after the first `MOST_SENT` are left out, and with them their
/// cells, stalks and tips). The tank's patch limit keeps it far below; a debug build stops.
pub fn shapes(world: &World) -> Vec<u8> {
    let cs = &world.corals;
    let colonies = sent_colonies(world);
    let n_cells: usize = colonies.iter().map(|c| c.cells.len()).sum();
    let mut out = Vec::with_capacity(8 + 8 * n_cells);
    out.extend_from_slice(&(n_cells as u32).to_le_bytes());
    // at most `MOST_SENT`, so it fits
    let u16_of = |v: usize| (v.min(MOST_SENT) as u16).to_le_bytes();
    for (i, c) in colonies.iter().enumerate() {
        let sp = &cs.species[c.species as usize];
        let soft_flag = if sp.soft.is_some() { FLAG_SOFT } else { 0 };
        let dead = if c.alive { 0 } else { FLAG_DEAD };
        for cell in &c.cells {
            let patch = if c.alive && cell.host_c > 0.0 { FLAG_PATCH } else { 0 };
            out.extend_from_slice(&cell.x.to_le_bytes());
            out.extend_from_slice(&cell.y.to_le_bytes());
            out.extend_from_slice(&u16_of(i));
            out.push(c.layer as u8);
            out.push(soft_flag | dead | patch);
        }
    }
    let mut stalks: Vec<(usize, &reef_core::coral::Stalk, u8)> = colonies
        .iter()
        .enumerate()
        .filter_map(|(i, c)| cs.species[c.species as usize].soft.as_ref().map(|so| (i, c, so)))
        .flat_map(|(i, c, so)| c.stalks.iter().map(move |s| (i, s, soft::polyps(s, so))))
        .collect();
    debug_assert!(stalks.len() <= MOST_SENT, "{} stalks", stalks.len());
    stalks.truncate(MOST_SENT);
    out.extend_from_slice(&u16_of(stalks.len()));
    for (i, s, polyps) in stalks {
        // until protocol 6 sends the path: the stalk as the upright column it starts as
        let (foot, w) = (s.foot(), 3u16);
        for v in [i as u16, foot.0.saturating_sub(w / 2), foot.1, s.height() as u16] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.push(polyps);
    }
    let mut tips: Vec<(usize, &reef_core::coral::Tip)> = colonies
        .iter()
        .enumerate()
        .filter(|(_, c)| c.alive)
        .flat_map(|(i, c)| c.tips.iter().filter(|t| t.live).map(move |t| (i, t)))
        .collect();
    debug_assert!(tips.len() <= MOST_SENT, "{} tips", tips.len());
    tips.truncate(MOST_SENT);
    out.extend_from_slice(&u16_of(tips.len()));
    for (i, t) in tips {
        for v in [i as u16, t.x.round().max(0.0) as u16, t.y.round().max(0.0) as u16] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.push(tip_dir(t.angle));
    }
    out
}

/// The most colonies, stalks and tips the shapes picture holds: its counts and indices are
/// 16 bits.
const MOST_SENT: usize = u16::MAX as usize;

/// The colonies the shapes and state pictures hold: the first `MOST_SENT`.
fn sent_colonies(world: &World) -> &[reef_core::coral::Colony] {
    let all = &world.corals.colonies;
    debug_assert!(all.len() <= MOST_SENT, "{} colonies", all.len());
    &all[..all.len().min(MOST_SENT)]
}

/// A tip's direction for the view: 0 up (within `TIP_UP_DEG` of straight up), 1 up-left, 2
/// up-right. The angle is in radians, 0 straight up, positive to the right; a tip pointing
/// below the horizontal is sent as its side.
fn tip_dir(angle: f32) -> u8 {
    use std::f32::consts::PI;
    let a = (angle + PI).rem_euclid(2.0 * PI) - PI;
    if a.abs() < TIP_UP_DEG.to_radians() {
        0
    } else if a < 0.0 {
        1
    } else {
        2
    }
}

/// The coral state picture: per cell with `FLAG_PATCH`, in the shapes' order, 20 bytes. `ext`
/// and `pulse` (0..1 as 0..255); `sym`, the symbionts' carbon per m² of tissue against the
/// species' `sym_c_m2_max` (255 = full, capped); `host`, the host's carbon per m² of tissue
/// against the species' `host_c_m2` (127 = that, capped at 255); then the 16 bands of the
/// light on the cell's face (`World::face_light`), each against `full` as the light picture.
/// A cell's tissue is the colony's patch area and, on a soft coral's crown, the polyps' area,
/// as the coral's body counts it.
pub fn state(world: &World, full: &[f64; N_BANDS]) -> Vec<u8> {
    let scale = full.map(|v| if v > 0.0 { 1.0 / v } else { 0.0 });
    let cs = &world.corals;
    let mut out = Vec::new();
    for (i, c) in sent_colonies(world).iter().enumerate().filter(|(_, c)| c.alive) {
        let sp = &cs.species[c.species as usize];
        let area = c.patch_area_m2(sp);
        let crowns = sp.soft.as_ref().map(|so| soft::crown_areas(c, so));
        let light = world.face_light(i);
        for (k, cell) in c.cells.iter().enumerate().filter(|(_, cell)| cell.host_c > 0.0) {
            let a = area + crowns.as_ref().map_or(0.0, |cr| cr[k]);
            out.push(to_byte(cell.ext as f64));
            out.push(to_byte(cell.pulse as f64));
            out.push(to_byte(cell.sym_c / a / sp.body.sym_c_m2_max));
            out.push((cell.host_c / a / sp.body.host_c_m2 * HOST_FULL_BYTE).round().clamp(0.0, 255.0) as u8);
            out.extend((0..N_BANDS).map(|b| to_byte(light[k][b] as f64 * scale[b])));
        }
    }
    out
}

/// The flow picture: per environment cell of the rock layer, row-major from the surface
/// down, the current's `vx, vy` as two signed bytes, 127 = `FLOW_FULL_M_S` (clamped to
/// -127..=127); 0 where the cell is not open water.
pub fn flow(world: &World) -> Vec<u8> {
    let byte = |v: f32| (v as f64 / FLOW_FULL_M_S * 127.0).round().clamp(-127.0, 127.0) as i8 as u8;
    world.layer_current(Layer::Rock).into_iter().flat_map(|[vx, vy, _]| [byte(vx), byte(vy)]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use reef_core::grid::CellKind;

    #[test]
    fn the_kinds_picture_holds_both_layers() {
        let w = crate::test_world::small(3, 0);
        let k = kinds(&w);
        let n = w.grid.w * w.grid.h;
        assert_eq!(k.len(), 2 * n);
        let cell = |g: &reef_core::grid::Grid, kind: CellKind| {
            (0..n).find(|i| g.kind(i % g.w, i / g.w) == kind).expect("the small tank has such a cell")
        };
        let rock = cell(&w.grid, CellKind::Rock);
        assert_eq!(k[rock], 1);
        let bed = cell(&w.front, CellKind::Sand);
        assert_eq!(k[n + bed], 2);
        assert_eq!(&k[..n], w.grid.kinds_bytes());
        assert_eq!(&k[n..], w.front.kinds_bytes());
    }

    /// The small tank with one xenia frag in the rock layer, its left foot at fine cell (52, 45).
    fn one_xenia() -> World {
        let mut w = crate::test_world::small(3, 0);
        assert_eq!(w.corals.species[1].name, "pulsing_xenia");
        w.add_frag(1, 0, Layer::Rock, 52, 45).unwrap();
        w
    }

    /// The tips of a shapes picture: `(colony, x, y, dir)`.
    fn tips_of(shapes: &[u8]) -> Vec<(u16, u16, u16, u8)> {
        let u16_at = |i: usize| u16::from_le_bytes([shapes[i], shapes[i + 1]]);
        let n_cells = u32::from_le_bytes(shapes[..4].try_into().unwrap()) as usize;
        let at = 4 + 8 * n_cells;
        let n_stalks = u16_at(at) as usize;
        let at = at + 2 + 9 * n_stalks;
        let n_tips = u16_at(at) as usize;
        assert_eq!(shapes.len(), at + 2 + 7 * n_tips);
        (0..n_tips).map(|k| at + 2 + 7 * k).map(|i| (u16_at(i), u16_at(i + 2), u16_at(i + 4), shapes[i + 6])).collect()
    }

    /// The flags of every cell of a shapes picture.
    fn flags_of(shapes: &[u8]) -> Vec<u8> {
        let n_cells = u32::from_le_bytes(shapes[..4].try_into().unwrap()) as usize;
        (0..n_cells).map(|k| shapes[4 + 8 * k + 7]).collect()
    }

    #[test]
    fn the_shapes_bytes_of_a_hand_made_colony() {
        let w = one_xenia();
        // a stalk 3 fine cells wide (the species' `stalk_width_cells`) and 4 rows high, cells
        // row by row from the foot up, left to right; colony 0, the rock layer, flags patch and
        // soft; one stalk at (52, 45), 4 rows, 4 polyps (2, and 1 for every 2 rows); no tips
        #[rustfmt::skip]
        let expected: Vec<u8> = vec![
            12, 0, 0, 0,
            52, 0, 45, 0, 0, 0, 0, 3,
            53, 0, 45, 0, 0, 0, 0, 3,
            54, 0, 45, 0, 0, 0, 0, 3,
            52, 0, 44, 0, 0, 0, 0, 3,
            53, 0, 44, 0, 0, 0, 0, 3,
            54, 0, 44, 0, 0, 0, 0, 3,
            52, 0, 43, 0, 0, 0, 0, 3,
            53, 0, 43, 0, 0, 0, 0, 3,
            54, 0, 43, 0, 0, 0, 0, 3,
            52, 0, 42, 0, 0, 0, 0, 3,
            53, 0, 42, 0, 0, 0, 0, 3,
            54, 0, 42, 0, 0, 0, 0, 3,
            1, 0,
            0, 0, 52, 0, 45, 0, 4, 0, 4,
            0, 0,
        ];
        assert_eq!(shapes(&w), expected);
    }

    #[test]
    fn a_stony_frag_has_one_tip_pointing_up() {
        let w = crate::test_world::corals(3);
        let tip = &w.corals.colonies[0].tips[0];
        assert_eq!(tips_of(&shapes(&w)), vec![(0, tip.x.round() as u16, tip.y.round() as u16, 0)]);
        // the direction of other angles: positive is to the right
        let deg = |d: f32| tip_dir(d.to_radians());
        assert_eq!([deg(0.0), deg(22.0), deg(-22.0), deg(23.0), deg(-23.0)], [0, 0, 0, 2, 1]);
        assert_eq!([deg(120.0), deg(-120.0), deg(340.0), deg(-340.0)], [2, 1, 0, 0]);
    }

    #[test]
    fn the_state_follows_the_patches() {
        let mut w = crate::test_world::corals(3);
        let n_patches = flags_of(&shapes(&w)).iter().filter(|f| *f & FLAG_PATCH != 0).count();
        assert_eq!(n_patches, w.corals.n_patches());
        let full = [1.0; N_BANDS];
        assert_eq!(state(&w, &full).len(), 20 * n_patches);
        // the stony colony's first patch: its state comes first
        let sp = w.corals.species[0].clone();
        let c = &mut w.corals.colonies[0];
        let area = c.patch_area_m2(&sp);
        let k = c.cells.iter().position(|cell| cell.host_c > 0.0).unwrap();
        c.cells[k].ext = 0.5;
        c.cells[k].sym_c = 0.5 * sp.body.sym_c_m2_max * area;
        c.cells[k].host_c = sp.body.host_c_m2 * area;
        let s = state(&w, &full);
        assert_eq!(s[0], 128);
        assert!((127..=129).contains(&s[2]), "sym {}", s[2]);
        assert_eq!(s[3], 127, "the full tissue");
    }

    #[test]
    fn a_dead_colony_has_dead_flags_and_no_state() {
        let mut w = crate::test_world::corals(3);
        let full = [1.0; N_BANDS];
        let before = state(&w, &full).len();
        let n0 = w.corals.colonies[0].cells.len();
        let patches0 = w.corals.colonies[0].cells.iter().filter(|c| c.host_c > 0.0).count();
        w.corals.colonies[0].alive = false;
        let sh = shapes(&w);
        let flags = flags_of(&sh);
        assert!(flags[..n0].iter().all(|f| *f == FLAG_DEAD), "{:?}", &flags[..n0]);
        assert!(flags[n0..].iter().all(|f| *f & FLAG_DEAD == 0));
        assert_eq!(state(&w, &full).len(), before - 20 * patches0);
        assert!(tips_of(&sh).is_empty(), "a dead colony has no live tip");
        assert!(!colonies(&w)[0].alive);
    }

    #[test]
    fn a_tank_without_corals_has_empty_pictures() {
        let w = crate::test_world::small(3, 0);
        assert_eq!(shapes(&w), vec![0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(state(&w, &[1.0; N_BANDS]).is_empty());
        assert!(colonies(&w).is_empty());
    }

    #[test]
    fn the_colony_rows_follow_the_colonies() {
        let w = crate::test_world::corals(3);
        let rows = colonies(&w);
        assert_eq!(rows.len(), 3);
        for (i, (r, c)) in rows.iter().zip(&w.corals.colonies).enumerate() {
            assert_eq!(
                (r.id, r.species, r.form, r.cells, r.alive),
                (c.id, c.species, c.form, c.cells.len() as u32, true)
            );
            assert_eq!(r.layer, c.layer as u8);
            assert_eq!(r.flow, w.colony_current(i)[..2]);
        }
        assert_eq!((rows[0].layer, rows[2].layer), (0, 1));
    }

    #[test]
    fn the_flow_picture_is_signed() {
        let mut w = crate::test_world::small(3, 0);
        let (gw, gh) = (w.grid.w, w.grid.h);
        assert!(w.current.fits(gw, gh), "a made tank has its current");
        // the rock layer's vector at a cell, and the same set in all of its slabs
        let at = |w: &reef_core::World, i: usize| w.current_at(Layer::Rock, i % gw, i / gw);
        let set = |w: &mut reef_core::World, i: usize, v: [f32; 3]| {
            for s in reef_core::current::ROCK_SLABS {
                w.current.v[s * gw * gh + i] = v;
            }
        };
        let f = flow(&w);
        assert_eq!(f.len(), 2 * gw * gh);
        // a cell whose current goes to the left
        let left = (0..gw * gh).find(|i| at(&w, *i)[0] < -0.01).expect("some water flows to the left");
        assert!((f[2 * left] as i8) < 0);
        // to the left at half the full speed, down faster than the full speed: clamped
        set(&mut w, left, [-0.5, 2.0, 0.0]);
        let f = flow(&w);
        assert_eq!((f[2 * left] as i8, f[2 * left + 1] as i8), (-64, 127));
        set(&mut w, left, [-3.0, 0.0, 0.0]);
        assert_eq!(flow(&w)[2 * left] as i8, -127);
        // rock carries no current
        let rock = (0..gw * gh).find(|i| w.grid.kind(i % gw, i / gw) == CellKind::Rock).unwrap();
        assert_eq!(&flow(&w)[2 * rock..2 * rock + 2], &[0, 0]);
    }

    #[test]
    fn the_face_light_is_scaled_as_the_light_picture() {
        let mut w = crate::test_world::corals(3);
        let full = w.equip.lamp.output(&[1.0; 4]);
        // night, no moon: every light byte 0
        w.relight(&[0.0; N_BANDS]);
        let s = state(&w, &full);
        assert!(!s.is_empty());
        assert!(s.chunks(20).all(|p| p[4..].iter().all(|b| *b == 0)));
        // the full lamp: each band against its full value at the surface
        w.relight(&full);
        let s = state(&w, &full);
        let face = w.face_light(0);
        let k = w.corals.colonies[0].cells.iter().position(|c| c.host_c > 0.0).unwrap();
        let expected: Vec<u8> = (0..N_BANDS).map(|b| to_byte(face[k][b] as f64 / full[b])).collect();
        assert_eq!(&s[4..20], &expected[..]);
        assert!(s.chunks(20).any(|p| p[4..].iter().any(|b| *b > 0)));
    }

    #[test]
    fn the_pages_pigment_bands_are_the_simulations() {
        // client-tests/fluorescence.test.mjs (`pigment_bands_match_the_simulation`) holds the
        // same numbers for its port of `pigment_bands` (fluorescence.js)
        let poc =
            reef_core::coral::species::built_in().into_iter().find(|s| s.name == "pocillopora_damicornis").unwrap();
        let green = poc.forms.iter().find(|f| f.name == "green").unwrap();
        let (absorb, emit) = reef_core::coral::pigment_bands(&green.pigments[0]);
        let want_absorb = [
            9.879369e-5,
            0.0015406725,
            0.012989176,
            0.059390254,
            0.14766261,
            0.2,
            0.14766261,
            0.059390254,
            0.012989176,
            0.0015406725,
            9.879369e-5,
            3.413576e-6,
            6.335551e-8,
            6.298248e-10,
            3.3453834e-12,
            9.474586e-15,
        ];
        let want_emit = [
            4.4390425e-9,
            1.0101518e-6,
            8.726506e-5,
            0.0028888795,
            0.03706627,
            0.18656039,
            0.37211257,
            0.2956576,
            0.09340896,
            0.011640696,
            0.0005656711,
            1.05916e-5,
            7.561986e-8,
            2.0416589e-10,
            2.0714946e-13,
            7.861931e-17,
        ];
        for b in 0..N_BANDS {
            assert!((absorb[b] as f64 - want_absorb[b]).abs() < 1e-6, "absorb, band {b}: {}", absorb[b]);
            assert!((emit[b] as f64 - want_emit[b]).abs() < 1e-6, "emit, band {b}: {}", emit[b]);
        }
    }
}
