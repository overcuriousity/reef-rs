//! Rock and sand, generated from the world's seed.
//!
//! A sand bed covers the bottom. On it stand a few rock structures, one of them clearly the
//! tallest. Massive mounds with windows and ledges take turns with structures of leaning
//! pillars joined by arches; boulders lie at their feet. The outline is roughened with noise. The
//! top fifth of the tank and a strip along each side glass stay open water.

use std::path::Path;

use crate::config::{FINE, HEIGHT_CELLS, HEIGHT_FINE, WorldConfig};
use crate::grid::{CellKind, Grid};
use crate::rng::{hash64, unit};

// The layout is made on the fine grid (3 mm) and merged onto environment cells at the end.
// Every constant and every number in `sand_profile`, `plan`, `draw` and `carve_caves` below is
// in fine cells.
const FINE_H: usize = HEIGHT_FINE;

/// Rows `0..OPEN_ROWS` are always water.
const OPEN_ROWS: usize = 36;
/// Columns this close to a side glass are never rock.
const SIDE_MARGIN: usize = 8;
const SAND_MIN: i64 = 10;
const SAND_MAX: i64 = 16;
/// Rock should cover about this share of the slice; the generator steers towards it.
const ROCK_TARGET: f64 = 0.16;
const ROCK_LOW: f64 = 0.13;
const ROCK_HIGH: f64 = 0.19;

// Tags that keep the hashed quantities independent of each other.
const TAG_NOISE: u64 = 1;
const TAG_PLAN: u64 = 2;
const TAG_NOISE_2D: u64 = 4;

/// Smooth value noise along one axis.
fn noise(seed: u64, octave: u64, x: f64) -> f64 {
    let i = x.floor();
    let f = x - i;
    let at = |k: f64| unit(hash64(seed, TAG_NOISE, octave, k as i64 as u64));
    let (a, b) = (at(i), at(i + 1.0));
    a + (b - a) * f * f * (3.0 - 2.0 * f)
}

/// Smooth value noise over the plane.
fn noise2(seed: u64, octave: u64, x: f64, y: f64) -> f64 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (fx, fy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let at =
        |dx: f64, dy: f64| unit(hash64(seed, TAG_NOISE_2D + octave, (ix + dx) as i64 as u64, (iy + dy) as i64 as u64));
    let (a, b, c, d) = (at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0), at(1.0, 1.0));
    a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy
}

type Point = (f64, f64);

/// A piece of rock: a curved line with a thickness that changes from one end to the other.
struct Limb {
    points: Vec<Point>,
    r0: f64,
    r1: f64,
}

impl Limb {
    /// A curve from `a` to `b` that bends towards `control`.
    fn curve(a: Point, control: Point, b: Point, r0: f64, r1: f64) -> Limb {
        let points = (0..=8)
            .map(|i| {
                let t = i as f64 / 8.0;
                let (u, v, w) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t), t * t);
                (u * a.0 + v * control.0 + w * b.0, u * a.1 + v * control.1 + w * b.1)
            })
            .collect();
        Limb { points, r0, r1 }
    }

    /// The point a share `t` of the way along.
    fn at(&self, t: f64) -> Point {
        let f = t.clamp(0.0, 1.0) * (self.points.len() - 1) as f64;
        let i = (f.floor() as usize).min(self.points.len() - 2);
        let (a, b, u) = (self.points[i], self.points[i + 1], f - i as f64);
        (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u)
    }

    /// The smallest of (distance to the line minus `swell` times the thickness there).
    /// Negative inside the limb.
    fn signed(&self, x: f64, y: f64, swell: f64) -> f64 {
        let n = self.points.len() - 1;
        let mut best = f64::INFINITY;
        for i in 0..n {
            let (a, b) = (self.points[i], self.points[i + 1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len2 = dx * dx + dy * dy;
            let u = if len2 > 0.0 { (((x - a.0) * dx + (y - a.1) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
            let dist = ((x - a.0 - u * dx).powi(2) + (y - a.1 - u * dy).powi(2)).sqrt();
            let t = (i as f64 + u) / n as f64;
            best = best.min(dist - swell * (self.r0 + (self.r1 - self.r0) * t));
        }
        best
    }

    /// Left, top, right and bottom of the limb, widened by `pad`.
    fn bounds(&self, pad: f64) -> (f64, f64, f64, f64) {
        let fold =
            |f: fn(f64, f64) -> f64, pick: fn(&Point) -> f64, start: f64| self.points.iter().map(pick).fold(start, f);
        (
            fold(f64::min, |p| p.0, f64::INFINITY) - pad,
            fold(f64::min, |p| p.1, f64::INFINITY) - pad,
            fold(f64::max, |p| p.0, f64::NEG_INFINITY) + pad,
            fold(f64::max, |p| p.1, f64::NEG_INFINITY) + pad,
        )
    }
}

/// An ellipse: centre and half-axes.
struct Blob {
    centre: Point,
    rx: f64,
    ry: f64,
}

impl Blob {
    fn contains(&self, x: f64, y: f64, swell: f64) -> bool {
        let (dx, dy) = ((x - self.centre.0) / (self.rx * swell), (y - self.centre.1) / (self.ry * swell));
        dx * dx + dy * dy < 1.0
    }
}

/// A massive heap of rock standing on the sand.
struct Mound {
    centre: f64,
    half_width: f64,
    height: f64,
    ledges: Vec<Ledge>,
}

/// A shelf growing out of a mound's flank.
struct Ledge {
    /// Column where it leaves the mound.
    x: f64,
    /// -1 towards the left, 1 towards the right.
    side: f64,
    reach: f64,
    /// Rise per cell of reach.
    tilt: f64,
    r0: f64,
    r1: f64,
}

impl Mound {
    /// Height of the smooth shape above the sand at column `x`.
    fn height_at(&self, x: f64) -> f64 {
        let d = (x - self.centre) / self.half_width;
        if d.abs() < 1.0 { self.height * (1.0 - d * d).powf(0.8) } else { 0.0 }
    }

    /// The ledges as limbs, for a mound drawn `scale` times as high. `floor` gives the row
    /// of the sand surface at a column.
    fn ledge_limbs(&self, scale: f64, floor: impl Fn(f64) -> f64) -> Vec<Limb> {
        self.ledges
            .iter()
            .map(|l| {
                let from = (l.x, floor(l.x) - self.height_at(l.x) * scale + 3.0);
                let to = (l.x + l.side * l.reach, from.1 - l.reach * l.tilt);
                Limb { points: vec![from, to], r0: l.r0, r1: l.r1 }
            })
            .collect()
    }
}

struct Plan {
    mounds: Vec<Mound>,
    limbs: Vec<Limb>,
    boulders: Vec<Blob>,
    caves: Vec<Blob>,
}

/// Sand thickness per column.
fn sand_profile(cfg: &WorldConfig) -> Vec<i64> {
    (0..cfg.length_cells)
        .map(|x| {
            let s = (13.0 + (noise(cfg.seed, 0, x as f64 / 23.0) - 0.5) * 6.0).round() as i64;
            s.clamp(SAND_MIN, SAND_MAX)
        })
        .collect()
}

/// Where the rock goes, before it is drawn into cells.
fn plan(cfg: &WorldConfig, sand: &[i64]) -> Plan {
    let (w, h) = (cfg.length_cells, FINE_H);
    let floor = |x: f64| (h as i64 - sand[(x.round() as i64).clamp(0, w as i64 - 1) as usize]) as f64;
    let count = ((w as f64 / 215.0).round() as usize).max(1);
    let span = (w - 2 * SIDE_MARGIN) as f64 / count as f64;
    let tallest_structure = (unit(hash64(cfg.seed, TAG_PLAN, u64::MAX, 0)) * count as f64) as usize;
    let mut out = Plan { mounds: Vec::new(), limbs: Vec::new(), boulders: Vec::new(), caves: Vec::new() };
    for s in 0..count {
        let r = |item: u64, k: u64| unit(hash64(cfg.seed, TAG_PLAN, s as u64 * 64 + item, k));
        let cx = SIDE_MARGIN as f64 + (s as f64 + 0.5 + (r(0, 0) - 0.5) * 0.3) * span;
        let half = span * (0.30 + 0.10 * r(0, 1));
        let room = floor(cx) - OPEN_ROWS as f64 - 16.0;
        let height = room * if s == tallest_structure { 0.8 + 0.2 * r(0, 2) } else { 0.4 + 0.3 * r(0, 2) };
        // Massive mounds and arch structures take turns along the tank.
        let phase = hash64(cfg.seed, TAG_PLAN, u64::MAX, 1) as usize;
        if (s + phase).is_multiple_of(2) {
            let fits = (cx - SIDE_MARGIN as f64).min((w - SIDE_MARGIN) as f64 - cx) - 3.0;
            let mut m =
                Mound { centre: cx, half_width: (half * 1.15).min(fits), height: height * 0.95, ledges: Vec::new() };
            let ledges = 1 + (r(40, 0) * 2.0) as u64;
            for i in 0..ledges {
                let q = 41 + i;
                let side = if (i + (r(40, 1) * 2.0) as u64).is_multiple_of(2) { -1.0 } else { 1.0 };
                m.ledges.push(Ledge {
                    x: cx + side * m.half_width * (0.4 + 0.3 * r(q, 0)),
                    side,
                    reach: 16.0 + 16.0 * r(q, 2),
                    tilt: 0.15 + 0.3 * r(q, 3),
                    r0: 6.5 + 2.0 * r(q, 4),
                    r1: 3.5 + 1.5 * r(q, 5),
                });
            }
            // windows through the rock
            let windows = 1 + (r(44, 0) * 3.0) as u64;
            for i in 0..windows {
                let q = 45 + i;
                let x = cx + (r(q, 0) - 0.5) * 1.1 * m.half_width;
                let top = m.height_at(x);
                if top > 24.0 {
                    let centre = (x, floor(x) - 6.0 - r(q, 1) * (top - 18.0));
                    out.caves.push(Blob { centre, rx: 6.0 + 7.0 * r(q, 2), ry: 4.5 + 4.5 * r(q, 3) });
                }
            }
            let x = cx + (if r(48, 0) < 0.5 { -1.0 } else { 1.0 }) * m.half_width * (0.9 + 0.3 * r(48, 1));
            let (rx, ry) = (7.0 + 9.0 * r(48, 2), 4.0 + 5.0 * r(48, 3));
            out.boulders.push(Blob { centre: (x, floor(x) - 0.5 * ry), rx, ry });
            out.mounds.push(m);
            continue;
        }
        let n_pillars = ((half / 24.0 + r(0, 3) - 0.5).round() as usize).clamp(2, 4);
        let tallest = (r(0, 4) * n_pillars as f64) as usize;
        let first = out.limbs.len();
        for p in 0..n_pillars {
            let q = 1 + p as u64;
            let across = p as f64 / (n_pillars - 1) as f64;
            let bx = cx - 0.8 * half + across * 1.6 * half + (r(q, 0) - 0.5) * 6.0;
            let hp = height * if p == tallest { 1.0 } else { 0.5 + 0.35 * r(q, 1) };
            // lean towards the middle of the structure, more or less
            let lean = (cx - bx) * 0.5 * r(q, 2) + (r(q, 3) - 0.5) * 0.3 * hp;
            let base = (bx, floor(bx) + 1.0);
            let top = (bx + lean, floor(bx) - hp);
            let control = ((base.0 + top.0) / 2.0 + (r(q, 4) - 0.5) * 0.35 * hp, floor(bx) - 0.5 * hp);
            out.limbs.push(Limb::curve(base, control, top, 14.0 + 6.0 * r(q, 5), 8.0 + 4.0 * r(q, 6)));
        }
        // a head on each pillar
        for p in 0..n_pillars {
            let q = 8 + p as u64;
            let top = out.limbs[first + p].at(1.0);
            let tip = (top.0 + (r(q, 0) - 0.5) * 12.0, top.1 - 2.0 - 4.0 * r(q, 1));
            let size = 9.0 + 4.0 * r(q, 2);
            out.limbs.push(Limb { points: vec![top, tip], r0: size, r1: size });
        }
        // arches between neighbouring pillars
        for p in 0..n_pillars - 1 {
            let q = 12 + p as u64;
            let a = out.limbs[first + p].at(0.55 + 0.4 * r(q, 0));
            let b = out.limbs[first + p + 1].at(0.55 + 0.4 * r(q, 1));
            let control = ((a.0 + b.0) / 2.0, a.1.min(b.1) - 6.0 - 14.0 * r(q, 2));
            let thick = 6.5 + 3.5 * r(q, 3);
            out.limbs.push(Limb::curve(a, control, b, thick, thick));
        }
        // shelves jutting out
        let shelves = 1 + (r(16, 0) * 3.0) as u64;
        for i in 0..shelves {
            let q = 17 + i;
            let from = out.limbs[first + (r(q, 0) * n_pillars as f64) as usize].at(0.3 + 0.6 * r(q, 1));
            let outward = if from.0 < cx { -1.0 } else { 1.0 };
            let side = if r(q, 2) < 0.25 { -outward } else { outward };
            let reach = 14.0 + 18.0 * r(q, 3);
            let to = (from.0 + side * reach, from.1 - reach * (0.05 + 0.3 * r(q, 4)));
            out.limbs.push(Limb { points: vec![from, to], r0: 6.0 + 2.0 * r(q, 5), r1: 3.5 + 1.5 * r(q, 6) });
        }
        let boulders = 1 + (r(24, 0) * 3.0) as u64;
        for i in 0..boulders {
            let q = 25 + i;
            let x = cx + (r(q, 0) - 0.5) * 2.4 * half;
            let (rx, ry) = (7.0 + 9.0 * r(q, 1), 4.0 + 5.0 * r(q, 2));
            out.boulders.push(Blob { centre: (x, floor(x) - 0.5 * ry), rx, ry });
        }
        let caves = (r(32, 0) * 3.0) as u64;
        for i in 0..caves {
            let q = 33 + i;
            let centre = out.limbs[first + (r(q, 0) * n_pillars as f64) as usize].at(0.15 + 0.5 * r(q, 1));
            out.caves.push(Blob { centre, rx: 4.0 + 4.0 * r(q, 2), ry: 3.0 + 3.0 * r(q, 3) });
        }
    }
    out
}

/// Draws the plan into cells. `thickness` scales every piece of rock.
fn draw(cfg: &WorldConfig, sand: &[i64], plan: &Plan, thickness: f64) -> Vec<CellKind> {
    let (w, h) = (cfg.length_cells, FINE_H);
    let mut kinds = vec![CellKind::Water; w * h];
    for x in 0..w {
        for y in (h as i64 - sand[x]) as usize..h {
            kinds[y * w + x] = CellKind::Sand;
        }
    }
    // The roughening can swell a limb to 1.4 times its thickness plus 1.3 cells.
    let pad = |r: f64| r * thickness * 1.4 + 2.0;
    let mound_scale = thickness.min(1.25);
    let floor = |x: f64| (h as i64 - sand[(x.round() as i64).clamp(0, w as i64 - 1) as usize]) as f64;
    let ledges: Vec<Limb> = plan.mounds.iter().flat_map(|m| m.ledge_limbs(mound_scale, floor)).collect();
    let limbs: Vec<&Limb> = plan.limbs.iter().chain(&ledges).collect();
    let boxes: Vec<_> = limbs.iter().map(|l| l.bounds(pad(l.r0.max(l.r1)))).collect();
    for x in SIDE_MARGIN..w - SIDE_MARGIN {
        let sand_top = (h as i64 - sand[x]) as usize;
        for y in OPEN_ROWS..sand_top {
            let (xf, yf) = (x as f64, y as f64);
            let swell = thickness * (0.6 + 0.8 * noise2(cfg.seed, 0, xf / 15.0, yf / 15.0));
            // shapes round off below the open rows instead of being cut flat
            let ceiling = (OPEN_ROWS as f64 + 6.0 - yf).max(0.0) * 1.5;
            let rough = (noise2(cfg.seed, 1, xf / 4.0, yf / 4.0) - 0.5) * 2.6 - ceiling;
            let in_limb = limbs
                .iter()
                .zip(&boxes)
                .any(|(l, b)| xf >= b.0 && yf >= b.1 && xf <= b.2 && yf <= b.3 && l.signed(xf, yf, swell) < rough);
            // a mound's outline is roughened column by column, as a real heap is
            let above_sand = (sand_top - y) as f64;
            let in_mound = plan.mounds.iter().any(|m| {
                let smooth = m.height_at(xf) * mound_scale;
                let bumps = (noise(cfg.seed, 1, xf / 5.0) - 0.5) * 10.0 + (noise(cfg.seed, 2, xf / 13.0) - 0.5) * 14.0;
                smooth > 2.0 && above_sand <= smooth + bumps - ceiling
            });
            if in_limb || in_mound || plan.boulders.iter().any(|b| b.contains(xf, yf, swell)) {
                kinds[y * w + x] = CellKind::Rock;
            }
        }
    }
    kinds
}

fn rock_fraction(kinds: &[CellKind]) -> f64 {
    kinds.iter().filter(|k| **k == CellKind::Rock).count() as f64 / kinds.len() as f64
}

/// For every cell: whether it is rock that reaches the sand through rock cells.
fn rock_on_sand(w: usize, h: usize, kinds: &[CellKind]) -> Vec<bool> {
    let neighbours = |i: usize| {
        let (x, y) = (i % w, i / w);
        [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)]
            .into_iter()
            .flatten()
    };
    let mut seen = vec![false; kinds.len()];
    let mut stack: Vec<usize> = (0..kinds.len())
        .filter(|&i| kinds[i] == CellKind::Rock && neighbours(i).any(|n| kinds[n] == CellKind::Sand))
        .collect();
    for &i in &stack {
        seen[i] = true;
    }
    while let Some(i) = stack.pop() {
        for n in neighbours(i) {
            if kinds[n] == CellKind::Rock && !seen[n] {
                seen[n] = true;
                stack.push(n);
            }
        }
    }
    seen
}

/// Turns rock that hangs free in the water back into water.
fn drop_floating(w: usize, h: usize, kinds: &mut [CellKind]) {
    let held = rock_on_sand(w, h, kinds);
    for (kind, held) in kinds.iter_mut().zip(held) {
        if *kind == CellKind::Rock && !held {
            *kind = CellKind::Water;
        }
    }
}

/// Carves the planned caves, skipping any that would cut rock loose.
fn carve_caves(cfg: &WorldConfig, plan: &Plan, kinds: &mut [CellKind]) {
    let (w, h) = (cfg.length_cells, FINE_H);
    for cave in &plan.caves {
        let before = kinds.to_vec();
        for y in 0..h {
            for x in 0..w {
                if kinds[y * w + x] == CellKind::Rock && cave.contains(x as f64, y as f64, 1.0) {
                    kinds[y * w + x] = CellKind::Water;
                }
            }
        }
        let held = rock_on_sand(w, h, kinds);
        if (0..kinds.len()).any(|i| kinds[i] == CellKind::Rock && !held[i]) {
            kinds.copy_from_slice(&before);
        }
    }
}

/// The layout on the grid of 3 mm cells, as it always was: `cfg.length_cells` and `FINE_H` count
/// 3 mm cells here.
fn generate_fine(cfg: &WorldConfig) -> Vec<CellKind> {
    let (w, h) = (cfg.length_cells, FINE_H);
    let sand = sand_profile(cfg);
    let plan = plan(cfg, &sand);
    // Steer the rock share by making every piece thicker or thinner.
    let mut thickness = 1.0;
    let mut kinds = Vec::new();
    for _ in 0..10 {
        kinds = draw(cfg, &sand, &plan, thickness);
        drop_floating(w, h, &mut kinds);
        carve_caves(cfg, &plan, &mut kinds);
        let frac = rock_fraction(&kinds);
        if (ROCK_LOW..=ROCK_HIGH).contains(&frac) {
            break;
        }
        thickness = (thickness * (ROCK_TARGET / frac.max(0.01)).powf(0.7)).clamp(0.5, 2.0);
    }
    kinds
}

/// Merges a layout of fine cells (`fine_w` wide, an even number, and `HEIGHT_FINE` tall) onto
/// environment cells, `FINE` x `FINE` fine cells into one:
/// - sand: a column's thickness is the mean thickness of its fine columns, in environment
///   cells, rounded; a tie goes up or down for 8 columns at a time, in turn (column by column it
///   would make the bed a comb with twice the surface);
/// - above the sand a cell is rock when it holds fine rock and more than half of its fine cells
///   are solid (rock, or sand the rounding left over: rock lying on the bed stays on it); with
///   exactly half, when column + row is even;
/// - rock that the merging cut loose from the sand is turned back into water.
pub(crate) fn merge_fine(fine: &[CellKind], fine_w: usize) -> Vec<CellKind> {
    assert!(fine_w.is_multiple_of(FINE) && fine.len() == fine_w * FINE_H, "a fine layout of whole cells");
    let (w, h) = (fine_w / FINE, HEIGHT_CELLS);
    let mut kinds = vec![CellKind::Water; w * h];
    let per_cell = FINE * FINE;
    for x in 0..w {
        let fine_sand: usize = (0..FINE)
            .map(|dx| (0..FINE_H).filter(|&y| fine[y * fine_w + x * FINE + dx] == CellKind::Sand).count())
            .sum();
        // fine_sand / FINE² environment cells, rounded
        let (whole, rest) = (fine_sand / per_cell, fine_sand % per_cell);
        let up = 2 * rest > per_cell || (2 * rest == per_cell && (x / 8).is_multiple_of(2));
        let sand = whole + up as usize;
        for y in 0..h {
            if y >= h - sand {
                kinds[y * w + x] = CellKind::Sand;
                continue;
            }
            let of = |kind: CellKind| {
                (0..per_cell).filter(|i| fine[(y * FINE + i / FINE) * fine_w + x * FINE + i % FINE] == kind).count()
            };
            let (rock, solid) = (of(CellKind::Rock), per_cell - of(CellKind::Water));
            if rock > 0 && (2 * solid > per_cell || (2 * solid == per_cell && (x + y).is_multiple_of(2))) {
                kinds[y * w + x] = CellKind::Rock;
            }
        }
    }
    drop_floating(w, h, &mut kinds);
    kinds
}

/// The rock and sand layout for a world. The same configuration always gives the same layout.
/// It is made at 3 mm, so a seed gives the rock it gave when the whole tank had 3 mm cells, and
/// then merged onto the environment's cells (`merge_fine`).
pub fn generate_layout(cfg: &WorldConfig) -> Grid {
    let fine_w = cfg.length_cells * FINE;
    let fine = generate_fine(&WorldConfig { length_cells: fine_w, ..cfg.clone() });
    Grid::new(cfg.length_cells, HEIGHT_CELLS, merge_fine(&fine, fine_w))
}

/// The front layer of a tank whose slice is `grid`: a sand bed as high in every column as the
/// slice's sand is thick there (its number of sand cells), open water above. No rock stands
/// in the front layer.
pub fn front_bed(grid: &Grid) -> Grid {
    let (w, h) = (grid.w, grid.h);
    let mut kinds = vec![CellKind::Water; w * h];
    for x in 0..w {
        let sand = (0..h).filter(|&y| grid.kind(x, y) == CellKind::Sand).count();
        for y in h - sand..h {
            kinds[y * w + x] = CellKind::Sand;
        }
    }
    Grid::new(w, h, kinds)
}

/// Writes the layout as a PNG, one pixel per cell, for choosing among seeds.
pub fn write_layout_png(grid: &Grid, path: &Path) -> std::io::Result<()> {
    std::fs::write(path, layout_png(grid))
}

/// The layout as the bytes of a PNG, one pixel per cell: water, rock and sand.
pub fn layout_png(grid: &Grid) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, grid.w as u32, grid.h as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("a header into memory");
        let mut data = Vec::with_capacity(grid.w * grid.h * 3);
        for &k in grid.kinds_bytes() {
            data.extend_from_slice(match k {
                0 => &[20, 60, 110],
                1 => &[90, 80, 130],
                _ => &[220, 205, 160],
            });
        }
        writer.write_image_data(&data).expect("the picture into memory");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::WorldConfig;
    use crate::grid::{CellKind, Grid};

    /// Every rock cell reaches the sand bed through rock cells.
    fn all_rock_reaches_sand(g: &Grid) -> bool {
        let mut seen = vec![false; g.w * g.h];
        let mut stack = Vec::new();
        for y in 0..g.h {
            for x in 0..g.w {
                if g.kind(x, y) == CellKind::Rock && g.neighbours(x, y).any(|(nx, ny)| g.kind(nx, ny) == CellKind::Sand)
                {
                    seen[y * g.w + x] = true;
                    stack.push((x, y));
                }
            }
        }
        while let Some((x, y)) = stack.pop() {
            for (nx, ny) in g.neighbours(x, y) {
                if g.kind(nx, ny) == CellKind::Rock && !seen[ny * g.w + nx] {
                    seen[ny * g.w + nx] = true;
                    stack.push((nx, ny));
                }
            }
        }
        (0..g.w * g.h).all(|i| g.kind(i % g.w, i / g.w) != CellKind::Rock || seen[i])
    }

    /// In every column the sand is one unbroken run from the bottom, `lo..=hi` cells thick.
    fn sand_thickness_in(g: &Grid, lo: usize, hi: usize) -> bool {
        (0..g.w).all(|x| {
            let run = (0..g.h).rev().take_while(|&y| g.kind(x, y) == CellKind::Sand).count();
            let total = (0..g.h).filter(|&y| g.kind(x, y) == CellKind::Sand).count();
            run == total && (lo..=hi).contains(&run)
        })
    }

    #[test]
    fn layout_rules_hold_for_many_seeds_and_sizes() {
        for seed in [0u64, 1, 7, 42, u64::MAX] {
            // 45 cm, 130 cm and 250 cm long
            for len in [75usize, 216, 417] {
                let cfg = WorldConfig { length_cells: len, depth_m: 0.5, seed };
                let g = generate_layout(&cfg);
                assert_eq!((g.w, g.h), (len, 90));
                for x in 0..len {
                    assert_eq!(g.kind(x, 89), CellKind::Sand);
                    // the top 10.8 cm are always water
                    for y in 0..18 {
                        assert_eq!(g.kind(x, y), CellKind::Water);
                    }
                }
                let rock = (0..len * 90).filter(|i| g.kind(i % len, i / len) == CellKind::Rock).count() as f64;
                let frac = rock / (len * 90) as f64;
                assert!((0.08..=0.25).contains(&frac), "seed {seed} len {len}: rock fraction {frac}");
                assert!(all_rock_reaches_sand(&g), "seed {seed} len {len}: floating rock");
                // 3 to 4.8 cm of sand
                assert!(sand_thickness_in(&g, 5, 8), "seed {seed} len {len}: sand bed");
            }
        }
    }

    #[test]
    fn layout_is_deterministic() {
        let c = WorldConfig::reference(7);
        assert_eq!(generate_layout(&c).kinds_bytes(), generate_layout(&c).kinds_bytes());
        assert_ne!(generate_layout(&c).kinds_bytes(), generate_layout(&WorldConfig::reference(8)).kinds_bytes());
    }

    #[test]
    fn layouts_have_caves() {
        // A cave shows up as water with rock somewhere above it in the same column.
        let g = generate_layout(&WorldConfig::reference(7));
        let covered = (0..g.w).any(|x| {
            let top = (0..g.h).find(|&y| g.kind(x, y) == CellKind::Rock);
            top.is_some_and(|t| (t..g.h).any(|y| g.kind(x, y) == CellKind::Water))
        });
        assert!(covered, "no water under rock anywhere");
    }

    /// Water cells that connect to the open top of the tank through water.
    fn open_water(g: &Grid) -> Vec<bool> {
        let mut seen = vec![false; g.w * g.h];
        let mut stack: Vec<(usize, usize)> = (0..g.w).map(|x| (x, 0)).collect();
        for &(x, y) in &stack {
            seen[y * g.w + x] = true;
        }
        while let Some((x, y)) = stack.pop() {
            for (nx, ny) in g.neighbours(x, y) {
                if g.kind(nx, ny) == CellKind::Water && !seen[ny * g.w + nx] {
                    seen[ny * g.w + nx] = true;
                    stack.push((nx, ny));
                }
            }
        }
        seen
    }

    #[test]
    fn layouts_have_arches_and_overhangs() {
        // Open water with rock above it in the same column: something to swim under.
        // At least 3% of the columns of every tank must have a stretch of it 2 cells (12 mm) high.
        for seed in [0u64, 1, 7, 11, 42] {
            for len in [75usize, 216, 417] {
                let g = generate_layout(&WorldConfig { length_cells: len, depth_m: 0.5, seed });
                let open = open_water(&g);
                let columns = (0..g.w)
                    .filter(|&x| {
                        let Some(top) = (0..g.h).find(|&y| g.kind(x, y) == CellKind::Rock) else { return false };
                        let mut run = 0;
                        (top..g.h).any(|y| {
                            run = if open[y * g.w + x] { run + 1 } else { 0 };
                            run >= 2
                        })
                    })
                    .count();
                assert!(
                    columns * 100 >= g.w * 3,
                    "seed {seed} len {len}: only {columns} columns with open water under rock"
                );
            }
        }
    }

    #[test]
    fn rock_keeps_clear_of_the_side_glass() {
        for seed in [0u64, 1, 7, 11, 42] {
            for len in [75usize, 216, 417] {
                let g = generate_layout(&WorldConfig { length_cells: len, depth_m: 0.5, seed });
                for y in 0..g.h {
                    // 18 mm from either side glass
                    for x in (0..3).chain(len - 3..len) {
                        assert_ne!(g.kind(x, y), CellKind::Rock, "seed {seed} len {len}: rock at ({x}, {y})");
                    }
                }
            }
        }
    }

    /// A fine layout of `fine_w` columns, all water, for the merge tests.
    fn fine_water(fine_w: usize) -> Vec<CellKind> {
        vec![CellKind::Water; fine_w * FINE_H]
    }

    #[test]
    fn the_front_bed_is_as_high_as_the_slices_sand() {
        let g = generate_layout(&WorldConfig { length_cells: 75, depth_m: 0.3, seed: 3 });
        let front = front_bed(&g);
        assert_eq!((front.w, front.h), (g.w, g.h));
        let mut sand_cells = 0;
        for x in 0..g.w {
            let sand = (0..g.h).filter(|&y| g.kind(x, y) == CellKind::Sand).count();
            sand_cells += sand;
            for y in 0..g.h {
                let want = if y >= g.h - sand { CellKind::Sand } else { CellKind::Water };
                assert_eq!(front.kind(x, y), want, "column {x}, row {y}");
            }
        }
        assert!(sand_cells > 0);
        assert_eq!(front.n_porous(), sand_cells);
        assert_eq!(front.n_inside(), 0, "no rock, so no insides");
        assert_eq!(front.n_slots(), sand_cells);
    }

    #[test]
    fn a_merged_cell_follows_the_majority() {
        use CellKind::{Rock, Sand, Water};
        let fine_w = 8;
        let mut fine = fine_water(fine_w);
        let mut set = |x: usize, y: usize, k: CellKind| fine[y * fine_w + x] = k;
        // two fine rows of sand under everything: one environment row
        for x in 0..fine_w {
            set(x, FINE_H - 1, Sand);
            set(x, FINE_H - 2, Sand);
        }
        // cell (0, 88): three of four fine cells rock; cell (1, 88): one of four;
        // cells (2, 88) and (3, 88): two of four each
        for (x, y) in [(0, 176), (1, 176), (0, 177), (2, 177), (4, 177), (5, 177), (6, 177), (7, 177)] {
            set(x, y, Rock);
        }
        let merged = merge_fine(&fine, fine_w);
        let at = |x: usize, y: usize| merged[y * (fine_w / FINE) + x];
        assert_eq!((0..4).map(|x| at(x, 89)).collect::<Vec<_>>(), vec![Sand; 4]);
        assert_eq!(at(0, 88), Rock, "three of four");
        assert_eq!(at(1, 88), Water, "one of four");
        // exactly half: rock where column + row is even
        assert_eq!(at(2, 88), Rock, "half, 2 + 88 even");
        assert_eq!(at(3, 88), Water, "half, 3 + 88 odd");
        assert!((0..88).all(|y| (0..4).all(|x| at(x, y) == Water)));
    }

    #[test]
    fn merged_sand_keeps_its_mean_thickness() {
        // fine columns 5 and 7 cells thick: 12 fine cells = 3 environment cells exactly;
        // 5 and 5: 2.5, a tie that goes up in columns 0..8 and down in columns 8..16
        let fine_w = 36;
        let mut fine = fine_water(fine_w);
        let mut bed = |x: usize, thick: usize| {
            for y in FINE_H - thick..FINE_H {
                fine[y * fine_w + x] = CellKind::Sand;
            }
        };
        bed(0, 5);
        bed(1, 7);
        for x in 2..fine_w {
            bed(x, 5);
        }
        let merged = merge_fine(&fine, fine_w);
        let w = fine_w / FINE;
        let thick = |x: usize| (0..HEIGHT_CELLS).filter(|&y| merged[y * w + x] == CellKind::Sand).count();
        assert_eq!(thick(0), 3);
        assert_eq!((thick(1), thick(7)), (3, 3), "ties go up in the first eight columns");
        assert_eq!((thick(8), thick(15)), (2, 2), "and down in the next eight");
        assert_eq!(thick(16), 3);
    }

    #[test]
    fn the_same_seed_gives_the_same_rock_at_both_sizes() {
        for (len, seed) in [(75usize, 11u64), (216, 7)] {
            let cfg = WorldConfig { length_cells: len, depth_m: 0.5, seed };
            let fine = generate_fine(&WorldConfig { length_cells: len * FINE, ..cfg.clone() });
            let g = generate_layout(&cfg);
            let merged = merge_fine(&fine, len * FINE);
            assert!((0..len * HEIGHT_CELLS).all(|i| g.kind(i % len, i / len) == merged[i]));
            let share =
                |kinds: &[CellKind]| kinds.iter().filter(|k| **k == CellKind::Rock).count() as f64 / kinds.len() as f64;
            let (before, after) = (share(&fine), share(&merged));
            assert!((before - after).abs() < 0.03, "len {len}: rock share {before} at 3 mm, {after} merged");
        }
    }

    #[test]
    fn no_rock_floats_after_merging() {
        use CellKind::{Rock, Sand};
        // a fine bridge one cell thick joins a block to the bed; merging thins it away
        let fine_w = 16;
        let mut fine = fine_water(fine_w);
        for x in 0..fine_w {
            for y in FINE_H - 4..FINE_H {
                fine[y * fine_w + x] = Sand;
            }
        }
        for y in FINE_H - 12..FINE_H - 4 {
            fine[y * fine_w + 5] = Rock; // one fine column: a quarter of each cell
        }
        for y in FINE_H - 16..FINE_H - 12 {
            for x in 4..8 {
                fine[y * fine_w + x] = Rock;
            }
        }
        let merged = merge_fine(&fine, fine_w);
        assert!(!merged.contains(&Rock), "the block lost its foot and must not hang in the water");
    }

    #[test]
    fn png_preview_has_one_pixel_per_cell() {
        let g = generate_layout(&WorldConfig { length_cells: 75, depth_m: 0.3, seed: 3 });
        let path = std::env::temp_dir().join(format!("reef-layout-test-{}.png", std::process::id()));
        write_layout_png(&g, &path).unwrap();
        let dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).unwrap()));
        let reader = dec.read_info().unwrap();
        assert_eq!((reader.info().width, reader.info().height), (75, 90));
        std::fs::remove_file(&path).unwrap();
    }
}
