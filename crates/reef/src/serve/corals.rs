//! What viewers are told of the corals and the ground they stand on, built from a world
//! without changing it.

use reef_core::World;
use reef_core::coral::Stalk;
use reef_core::coral::soft;
use reef_core::coral::species::{BodyPlan, HostPigment};
use reef_core::current::{FRONT_SLABS, slab_of};
use reef_core::light::N_BANDS;
use serde::Serialize;

use super::frame::to_byte;

/// What a current byte of 127 stands for, m/s.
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
    /// The current at the colony's place, `[vx, vy, vz]` in m/s (`World::colony_current`; for
    /// a piece adrift the vector of the cell it is in).
    pub flow: [f32; 3],
    /// Where a piece adrift is (`coral::drift::Piece`); `None` for a colony on the rock.
    pub adrift: Option<Adrift>,
}

/// The place of a piece adrift: environment cells along (`x`) and down (`y`), not rounded, and
/// the depth from the front glass (0) to the back glass (1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Adrift {
    pub x: f32,
    pub y: f32,
    pub depth: f32,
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

/// The colonies of the tank, in the order the tank keeps them, then the pieces adrift, in the
/// order the tank keeps them, without the anemones' (their polyps are the polyps picture's). A piece holds no cells; its layer is 1 (front) while it is in
/// the front layer's slabs, else 0.
pub fn colonies(world: &World) -> Vec<ColonyRow> {
    let on_rock = world
        .corals
        .colonies
        .iter()
        .zip(world.colony_currents())
        .filter(|(c, _)| !world.corals.is_anemone(c))
        .map(|(c, flow)| ColonyRow {
        id: c.id,
        species: c.species,
        form: c.form,
        layer: c.layer as u8,
        cells: c.cells.len() as u32,
        alive: c.alive,
        flow,
        adrift: None,
    });
    let adrift = world.corals.adrift.iter().filter(|p| !is_anemone_species(world, p.species)).map(|p| ColonyRow {
        id: p.id,
        species: p.species,
        form: p.form,
        layer: u8::from(FRONT_SLABS.contains(&slab_of(p.depth))),
        cells: 0,
        alive: true,
        flow: world.current.at_point(p.x, p.y, p.depth),
        adrift: Some(Adrift { x: p.x, y: p.y, depth: p.depth }),
    });
    on_rock.chain(adrift).collect()
}

/// Whether species `species` of the corals' list is an anemone's tissue.
fn is_anemone_species(world: &World, species: u16) -> bool {
    world.corals.species.get(usize::from(species)).is_some_and(|sp| sp.plan == BodyPlan::Anemone)
}

/// The shapes picture. `u32 n_cells`, then per cell 8 bytes: `x, y: u16` (fine cells),
/// `colony: u16` (index into the frame's `colonies`), `layer: u8` (0 rock, 1 front),
/// `flags: u8` (`FLAG_PATCH`, `FLAG_SOFT`, `FLAG_DEAD`); colonies in the tank's order, cells in
/// each colony's. Then `u16 n_stalks`, per stalk of a soft colony `colony: u16`, `n: u16`, `n`
/// times `x, y: u16` (the centres of its steps in fine cells, from the foot outward), `angle:
/// i8` (`angle_byte`); colonies in the tank's order, stalks in each colony's. Then `u16
/// n_tips`, per live tip of a living colony 7 bytes `colony, x, y: u16` (rounded), `dir: u8`
/// (0 up, 1 up-left, 2 up-right).
///
/// A colony's index, the stalks and the tips are counted in 16 bits: at most `MOST_SENT` of
/// each are sent (the colonies after the first `MOST_SENT` are left out, and with them their
/// cells, stalks and tips). The tank's patch limit keeps it far below; a debug build stops.
pub fn shapes(world: &World) -> Vec<u8> {
    let cs = &world.corals;
    let colonies: Vec<&reef_core::coral::Colony> = sent_colonies(world).into_iter().map(|(_, c)| c).collect();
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
    let mut stalks: Vec<(usize, &Stalk)> = colonies
        .iter()
        .enumerate()
        .filter(|(_, c)| cs.species[c.species as usize].soft.is_some())
        .flat_map(|(i, c)| c.stalks.iter().map(move |s| (i, s)))
        .collect();
    debug_assert!(stalks.len() <= MOST_SENT, "{} stalks", stalks.len());
    stalks.truncate(MOST_SENT);
    out.extend_from_slice(&u16_of(stalks.len()));
    for (i, s) in stalks {
        // a stalk's steps stay far below 16 bits: the tank is 180 fine cells high
        let steps = &s.steps[..s.steps.len().min(MOST_SENT)];
        out.extend_from_slice(&u16_of(i));
        out.extend_from_slice(&u16_of(steps.len()));
        for st in steps {
            out.extend_from_slice(&st.x.to_le_bytes());
            out.extend_from_slice(&st.y.to_le_bytes());
        }
        out.push(angle_byte(s.angle) as u8);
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

/// The colonies the shapes and state pictures hold: the first `MOST_SENT` that are no
/// anemone's, each with its index in `Corals::colonies` (the tank's own numbering, which the
/// light of a colony's cells is kept by); the pictures number them by their place in this list.
fn sent_colonies(world: &World) -> Vec<(usize, &reef_core::coral::Colony)> {
    let corals: Vec<_> = world.corals.colonies.iter().enumerate().filter(|(_, c)| !world.corals.is_anemone(c)).collect();
    debug_assert!(corals.len() <= MOST_SENT, "{} colonies", corals.len());
    corals.into_iter().take(MOST_SENT).collect()
}

/// A stalk's direction (radians, 0 straight up, positive to the right; the way its next step
/// goes) as a signed byte, 127 = π. The angle is taken into the half-open turn above -π up to
/// π first, so that straight down is 127 whichever way round it was reached.
pub fn angle_byte(angle: f32) -> i8 {
    use std::f32::consts::PI;
    let a = PI - (PI - angle).rem_euclid(2.0 * PI);
    (a / PI * 127.0).round().clamp(-127.0, 127.0) as i8
}

/// A tip's direction for the view: 0 up (within `TIP_UP_DEG` of straight up), 1 up-left, 2
/// up-right. The angle is in radians, 0 straight up, positive to the right; a tip pointing
/// below the horizontal is sent as its side.
pub(super) fn tip_dir(angle: f32) -> u8 {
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

/// The coral state picture: per cell with `FLAG_PATCH`, in the shapes' order, 21 bytes. `ext`
/// and `pulse` (0..1 as 0..255); `sym`, the symbionts' carbon per m² of tissue against the
/// species' `sym_c_m2_max` (255 = full, capped); `host`, the host's carbon per m² of tissue
/// against the species' `host_c_m2` (127 = that, capped at 255); `pigment`, the symbionts'
/// chlorophyll share (0..1 as 0..255); then the 16 bands of the
/// light on the cell's face (`World::face_light`), each against `full` as the light picture,
/// times the picture's gain. After the last cell one byte, the gain's power of two (0 to
/// `STATE_GAIN_POWER_MOST`): the largest that keeps every band in the byte, so that moonlight
/// (bytes 0 to 5 without it) does not show as bands on the corals. A picture of no cells is
/// empty and has no such byte.
/// A cell's tissue is the colony's patch area and, on a soft coral's crown, the polyps' area,
/// as the coral's body counts it.
pub fn state(world: &World, full: &[f64; N_BANDS]) -> Vec<u8> {
    let scale = full.map(|v| if v > 0.0 { 1.0 / v } else { 0.0 });
    let cs = &world.corals;
    let mut out = Vec::new();
    let mut lights: Vec<f64> = Vec::new();
    for (at, c) in sent_colonies(world).into_iter().filter(|(_, c)| c.alive) {
        let sp = &cs.species[c.species as usize];
        let area = c.patch_area_m2(sp);
        let crowns = sp.soft.as_ref().map(|so| soft::crown_areas(c, so));
        let light = world.face_light(at);
        for (k, cell) in c.cells.iter().enumerate().filter(|(_, cell)| cell.host_c > 0.0) {
            let a = area + crowns.as_ref().map_or(0.0, |cr| cr[k]);
            out.push(to_byte(cell.ext as f64));
            out.push(to_byte(cell.pulse as f64));
            out.push(to_byte(cell.sym_c / a / sp.body.sym_c_m2_max));
            out.push((cell.host_c / a / sp.body.host_c_m2 * HOST_FULL_BYTE).round().clamp(0.0, 255.0) as u8);
            out.push(to_byte(cell.pigment as f64));
            out.extend([0u8; N_BANDS]);
            lights.extend((0..N_BANDS).map(|b| light[k][b] as f64 * scale[b]));
        }
    }
    if out.is_empty() {
        return out;
    }
    let power = state_gain_power(lights.iter().fold(0.0, |m: f64, v| m.max(*v)));
    let gain = f64::from(1u32 << power);
    for (cell, light) in out.as_chunks_mut::<STATE_BYTES>().0.iter_mut().zip(lights.as_chunks::<N_BANDS>().0) {
        for (byte, v) in cell[STATE_BYTES - N_BANDS..].iter_mut().zip(light) {
            *byte = to_byte(v * gain);
        }
    }
    out.push(power);
    out
}

/// The bytes of one cell in the coral state picture.
const STATE_BYTES: usize = 5 + N_BANDS;
/// The largest power of two of the coral state's light gain: 64, as the light picture's most.
const STATE_GAIN_POWER_MOST: u8 = 6;

/// The power of two of the gain for a state picture whose brightest band is `most` (1 = the
/// full lamp): the largest that keeps `most` times the gain at or below 1, 0 for a dark one.
fn state_gain_power(most: f64) -> u8 {
    if most.is_nan() || most <= 0.0 {
        return 0;
    }
    (0..=STATE_GAIN_POWER_MOST).rev().find(|p| most * f64::from(1u32 << p) <= 1.0).unwrap_or(0)
}

/// The current picture: for each slab from the front glass back, for each environment cell
/// row-major from the surface down, the current's `vx, vy, vz` as three signed bytes, 127 =
/// `FLOW_FULL_M_S` (clamped to -127..=127; x to the right, y down, z toward the back glass).
/// It is the field as computed for the tank (`World::current`, indexed as it is): 0 in rock
/// and sand, and not stilled where corals stand (the shapes tell where they do).
pub fn current(world: &World) -> Vec<u8> {
    let byte = |v: f32| (v as f64 / FLOW_FULL_M_S * 127.0).round().clamp(-127.0, 127.0) as i8 as u8;
    world.current.v.iter().flat_map(|[vx, vy, vz]| [byte(*vx), byte(*vy), byte(*vz)]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use reef_core::config::Layer;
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

    /// The small tank with one xenia frag in the rock layer, its left foot at fine cell (51, 141).
    fn one_xenia() -> World {
        let mut w = crate::test_world::small(3, 0);
        assert_eq!(w.corals.species[1].name, "pulsing_xenia");
        w.add_frag(1, 0, Layer::Rock, 51, 141).unwrap();
        w
    }

    /// A stalk of a shapes picture: `(colony, steps, angle byte)`.
    type SentStalk = (u16, Vec<(u16, u16)>, i8);

    /// The stalks of a shapes picture, and where its tips begin.
    fn stalks_of(shapes: &[u8]) -> (Vec<SentStalk>, usize) {
        let u16_at = |i: usize| u16::from_le_bytes([shapes[i], shapes[i + 1]]);
        let n_cells = u32::from_le_bytes(shapes[..4].try_into().unwrap()) as usize;
        let mut at = 4 + 8 * n_cells;
        let n_stalks = u16_at(at) as usize;
        at += 2;
        let mut out = Vec::new();
        for _ in 0..n_stalks {
            let (colony, n) = (u16_at(at), u16_at(at + 2) as usize);
            let steps = (0..n).map(|k| (u16_at(at + 4 + 4 * k), u16_at(at + 6 + 4 * k))).collect();
            at += 4 + 4 * n;
            out.push((colony, steps, shapes[at] as i8));
            at += 1;
        }
        (out, at)
    }

    /// The tips of a shapes picture: `(colony, x, y, dir)`.
    fn tips_of(shapes: &[u8]) -> Vec<(u16, u16, u16, u8)> {
        let u16_at = |i: usize| u16::from_le_bytes([shapes[i], shapes[i + 1]]);
        let at = stalks_of(shapes).1;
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
    fn anemone_colonies_are_not_sent_as_corals() {
        use reef_core::coral::BodyPlan;
        let mut w = crate::test_world::with_polyp(3);
        let (x, y) = crate::test_world::frag_site(&w, 1, Layer::Rock, 0, 0);
        w.add_frag(1, 0, Layer::Rock, x, y).unwrap();
        let anemones = w.corals.colonies.iter().filter(|c| w.corals.is_anemone(c)).count();
        assert_eq!((w.corals.colonies.len(), anemones), (2, 1), "a polyp's colony and a xenia's");
        // the rows hold the xenia only, and the shapes its cells only, as colony 0
        let rows = colonies(&w);
        assert_eq!(rows.len(), 1);
        assert_eq!(w.corals.species[rows[0].species as usize].plan, BodyPlan::SoftStalked);
        let sent = shapes(&w);
        let xenia = w.corals.colonies.iter().find(|c| !w.corals.is_anemone(c)).unwrap();
        assert_eq!(u32::from_le_bytes(sent[..4].try_into().unwrap()) as usize, xenia.cells.len());
        assert!((0..xenia.cells.len()).all(|k| u16::from_le_bytes([sent[4 + 8 * k + 4], sent[4 + 8 * k + 5]]) == 0));
        // the state holds the patches of the xenia only
        let patches = xenia.cells.iter().filter(|c| c.host_c > 0.0).count();
        let full = [1.0; N_BANDS];
        assert_eq!(state(&w, &full).len(), patches * STATE_BYTES + 1);
    }

    #[test]
    fn the_shapes_bytes_of_a_hand_made_colony() {
        let w = one_xenia();
        // a stalk 3 fine cells wide (the species' `stalk_width_cells`) and 4 rows high, cells
        // row by row from the foot up, left to right; colony 0, the rock layer, flags patch and
        // soft; one stalk of colony 0, 4 steps straight up from its foot at (52, 141), the
        // angle 0 (up); no tips
        #[rustfmt::skip]
        let expected: Vec<u8> = vec![
            12, 0, 0, 0,
            51, 0, 141, 0, 0, 0, 0, 3,
            52, 0, 141, 0, 0, 0, 0, 3,
            53, 0, 141, 0, 0, 0, 0, 3,
            51, 0, 140, 0, 0, 0, 0, 3,
            52, 0, 140, 0, 0, 0, 0, 3,
            53, 0, 140, 0, 0, 0, 0, 3,
            51, 0, 139, 0, 0, 0, 0, 3,
            52, 0, 139, 0, 0, 0, 0, 3,
            53, 0, 139, 0, 0, 0, 0, 3,
            51, 0, 138, 0, 0, 0, 0, 3,
            52, 0, 138, 0, 0, 0, 0, 3,
            53, 0, 138, 0, 0, 0, 0, 3,
            1, 0,
            0, 0, 4, 0, 52, 0, 141, 0, 52, 0, 140, 0, 52, 0, 139, 0, 52, 0, 138, 0, 0,
            0, 0,
        ];
        assert_eq!(shapes(&w), expected);
    }

    #[test]
    fn a_stalk_goes_out_as_its_path() {
        use reef_core::coral::{Stalk, StalkStep};
        use std::f32::consts::PI;
        let mut w = one_xenia();
        // a stalk that bends to the right and then down past the horizontal, and a second one
        let step = |x, y| StalkStep { x, y, upright: false };
        let bent = Stalk {
            steps: vec![step(53, 141), step(54, 140), step(56, 140), step(57, 141)],
            tip: (57.5, 141.5),
            angle: 0.75 * PI,
        };
        let other = Stalk { steps: vec![step(40, 30)], tip: (40.0, 29.0), angle: -0.25 * PI };
        w.corals.colonies[0].stalks = vec![bent, other];
        let (stalks, _) = stalks_of(&shapes(&w));
        assert_eq!(stalks, vec![(0, vec![(53, 141), (54, 140), (56, 140), (57, 141)], 95), (0, vec![(40, 30)], -32)]);
        // the angle wraps into -π..π, π itself (either way round) being 127
        assert_eq!([angle_byte(PI), angle_byte(-PI), angle_byte(0.0)], [127, 127, 0]);
        assert_eq!([angle_byte(-PI / 4.0), angle_byte(2.0 * PI + PI / 4.0), angle_byte(1.75 * PI)], [-32, 32, -32]);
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
        assert_eq!(state(&w, &full).len(), 21 * n_patches + 1);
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
        assert!((127..=129).contains(&s[2]), "sym density {}", s[2]);
        assert_eq!(s[3], 127, "the full tissue");
        assert_eq!(s[4], 255, "full pigment");

        w.corals.colonies[0].cells[k].pigment = 0.5;
        let adapted = state(&w, &full);
        assert!((127..=129).contains(&adapted[2]), "density is unchanged");
        assert_eq!(adapted[4], 128, "chlorophyll is separate");

        w.corals.colonies[0].cells[k].sym_c = sp.body.sym_c_m2_max * area;
        w.corals.colonies[0].cells[k].pigment = 0.23;
        let healthy = state(&w, &full);
        assert_eq!(healthy[2], 255);
        assert_eq!(healthy[4], 59);

        w.corals.colonies[0].cells[k].sym_c = 0.23 * sp.body.sym_c_m2_max * area;
        w.corals.colonies[0].cells[k].pigment = 1.0;
        let bleached = state(&w, &full);
        assert_eq!(bleached[2], 59);
        assert_eq!(bleached[4], 255);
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
        assert_eq!(state(&w, &full).len(), before - 21 * patches0);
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
            assert_eq!(r.flow, w.colony_current(i));
            assert_eq!(r.adrift, None);
        }
        assert_eq!((rows[0].layer, rows[2].layer), (0, 1));
    }

    #[test]
    fn pieces_adrift_follow_the_colonies_as_rows_without_cells() {
        use reef_core::coral::drift::Piece;
        let mut w = crate::test_world::corals(3);
        let piece = |id, depth| Piece {
            id,
            species: 1,
            form: 0,
            parent: Some(w.corals.colonies[1].id),
            behaviour: reef_core::coral::controller::CoralBehaviour::Network(reef_core::coral::brain::naive_net()),
            host_c: 1e-4,
            sym_c: 1e-5,
            reserve_c: 1e-5,
            x: 20.5,
            y: 10.25,
            depth,
            since_step: 0,
        };
        let (front, back) = (piece(90, 0.1), piece(91, 0.95));
        w.corals.adrift = vec![front, back];
        let rows = colonies(&w);
        assert_eq!(rows.len(), 5);
        assert!(rows[..3].iter().all(|r| r.adrift.is_none()));
        let (a, b) = (&rows[3], &rows[4]);
        assert_eq!((a.id, a.species, a.form, a.cells, a.alive), (90, 1, 0, 0, true));
        assert_eq!(a.adrift, Some(Adrift { x: 20.5, y: 10.25, depth: 0.1 }));
        assert_eq!((a.layer, b.layer), (1, 0), "in the front slabs, and behind them");
        assert_eq!(b.flow, w.current.v[(7 * w.grid.h + 10) * w.grid.w + 20], "the last slab's vector at its cell");
        let v: serde_json::Value = serde_json::to_value(a).unwrap();
        assert_eq!(v["adrift"], serde_json::json!({ "x": 20.5, "y": 10.25, "depth": 0.1f32 }));
        assert_eq!(serde_json::to_value(&rows[0]).unwrap()["adrift"], serde_json::Value::Null);
    }

    #[test]
    fn the_current_picture_holds_three_bytes_per_cell_and_slab() {
        use reef_core::current::{ROCK_SLABS, SLABS};
        let mut w = crate::test_world::small(3, 0);
        let (gw, gh) = (w.grid.w, w.grid.h);
        assert!(w.current.fits(gw, gh), "a made tank has its current");
        let c = current(&w);
        assert_eq!(c.len(), 3 * SLABS * gw * gh);
        let byte = |c: &[u8], s: usize, x: usize, y: usize, k: usize| c[3 * ((s * gh + y) * gw + x) + k] as i8;
        // a cell whose water goes to the left: its byte says so
        let (s, x, y) = (0..SLABS * gw * gh)
            .map(|i| (i / (gw * gh), i % gw, i / gw % gh))
            .find(|&(s, x, y)| w.current.at(s, x, y)[0] < -0.01)
            .expect("some water flows to the left");
        assert!(byte(&c, s, x, y, 0) < 0);
        // set by hand in one slab: left at half the full speed, down faster than full (clamped),
        // toward the back at a quarter
        w.current.v[(7 * gh + y) * gw + x] = [-0.5, 2.0, 0.25];
        let c = current(&w);
        assert_eq!([byte(&c, 7, x, y, 0), byte(&c, 7, x, y, 1), byte(&c, 7, x, y, 2)], [-64, 127, 32]);
        w.current.v[(7 * gh + y) * gw + x] = [-3.0, 0.0, -0.1];
        let c = current(&w);
        assert_eq!([byte(&c, 7, x, y, 0), byte(&c, 7, x, y, 2)], [-127, -13]);
        // rock carries no current in the rock layer's slabs
        let (rx, ry) =
            (0..gw * gh).map(|i| (i % gw, i / gw)).find(|&(x, y)| w.grid.kind(x, y) == CellKind::Rock).unwrap();
        for s in ROCK_SLABS {
            assert_eq!([byte(&c, s, rx, ry, 0), byte(&c, s, rx, ry, 1), byte(&c, s, rx, ry, 2)], [0, 0, 0]);
        }
    }

    #[test]
    fn the_face_light_is_scaled_as_the_light_picture() {
        let mut w = crate::test_world::corals(3);
        let full = w.equip.lamp.output(&[1.0; 5]);
        // night, no moon: every light byte 0
        w.relight(&[0.0; N_BANDS]);
        let s = state(&w, &full);
        assert!(!s.is_empty());
        assert!(s.as_chunks::<21>().0.iter().all(|p| p[5..].iter().all(|b| *b == 0)));
        // the full lamp: each band against its full value at the surface
        w.relight(&full);
        let s = state(&w, &full);
        let face = w.face_light(0);
        let k = w.corals.colonies[0].cells.iter().position(|c| c.host_c > 0.0).unwrap();
        let gain = f64::from(1u32 << s[s.len() - 1]);
        let expected: Vec<u8> = (0..N_BANDS).map(|b| to_byte(face[k][b] as f64 / full[b] * gain)).collect();
        assert_eq!(&s[5..21], &expected[..]);
        assert!(s.as_chunks::<21>().0.iter().any(|p| p[5..].iter().any(|b| *b > 0)));
    }

    #[test]
    fn the_states_light_has_the_largest_gain_that_fits_the_byte() {
        assert_eq!(state_gain_power(0.0), 0);
        assert_eq!(state_gain_power(f64::NAN), 0);
        assert_eq!(state_gain_power(1.5), 0);
        assert_eq!(state_gain_power(1.0), 0);
        assert_eq!(state_gain_power(0.5), 1);
        assert_eq!(state_gain_power(0.3), 1);
        assert_eq!(state_gain_power(0.02), 5);
        assert_eq!(state_gain_power(1e-9), 6);
        // moonlight on the corals uses the byte's range
        let mut w = crate::test_world::corals(3);
        let full = [1.0; N_BANDS];
        w.relight(&[0.02; N_BANDS]);
        let s = state(&w, &full);
        assert_eq!((s.len() - 1) % 21, 0);
        let most = s[..s.len() - 1].as_chunks::<21>().0.iter().flat_map(|p| p[5..].iter().copied()).max().unwrap();
        assert!(s[s.len() - 1] >= 5, "gain power {}", s[s.len() - 1]);
        assert!(most > 127, "the brightest band is {most}");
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
            1.314338e-8,
            0.0000144734,
            0.0028876489,
            0.1085620521,
            0.8141892762,
            1.29,
            0.4394842942,
            0.0309860511,
            0.0004252779,
            1.080318e-6,
            4.917655e-10,
            3.934840e-14,
            5.470330e-19,
            1.311708e-24,
            5.398736e-31,
            3.801193e-38,
        ];
        let want_emit = [
            5.179742e-15,
            7.708321e-11,
            2.013497e-7,
            0.0000940206,
            0.0080933643,
            0.1348289802,
            0.4621395429,
            0.3400774662,
            0.0530926379,
            0.0016639007,
            9.875059e-6,
            1.065167e-8,
            2.036569e-12,
            6.800119e-17,
            3.929062e-22,
            3.905204e-28,
        ];
        for b in 0..N_BANDS {
            assert!((absorb[b] as f64 - want_absorb[b]).abs() < 1e-6, "absorb, band {b}: {}", absorb[b]);
            assert!((emit[b] as f64 - want_emit[b]).abs() < 1e-6, "emit, band {b}: {}", emit[b]);
        }
    }
}
