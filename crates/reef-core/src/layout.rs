//! Rock and sand, generated from the world's seed.
//!
//! A sand bed covers the bottom. On it lie pieces of rock as a shop sells them: craggy lumps,
//! mostly wider than high, with notches bitten out of their outline and now and then a hole
//! through them. The keeper chooses how many there are and how far up the water they may reach
//! (`Rockwork`); the pieces are sized so that they fit the tank. They are stacked as a keeper
//! stacks them: the biggest on the sand, smaller ones on top, each set down from above until it
//! rests on sand or rock, and one stack reaches the top of what the rock may take. A strip
//! along each side glass and the water above that height stay open.
//!
//! A piece is a solid body, and the layout is the rock layer seen from the front: a piece's
//! cells are its outline as the keeper sees it, every one with a face towards the water in
//! front of the rock (and one behind it) where the films meet the water, and a hole is one that
//! goes through the rock. The body must fit into the rock layer's depth, front to back. A rock
//! as it is sold is seldom less deep than half its longest side, so no side of a piece is
//! longer than twice the layer's depth; with too few pieces for the height asked, the rock then
//! stays lower.

use std::path::Path;

use crate::config::{CELL_M, FINE, FINE_M, HEIGHT_CELLS, HEIGHT_FINE, Layer, WorldConfig};
use crate::grid::{CellKind, Grid};
use crate::rng::{hash64, unit};

// The layout is made on the fine grid (3 mm) and merged onto environment cells at the end.
// Every constant and every number in `sand_profile`, `Piece`, `plan` and `generate_fine` below
// is in fine cells.
const FINE_H: usize = HEIGHT_FINE;

/// Rows `0..MIN_OPEN_ROWS` are always water, whatever height the rock is given (3.6 cm).
const MIN_OPEN_ROWS: usize = 12;
/// Columns this close to a side glass are never rock.
const SIDE_MARGIN: usize = 8;
const SAND_MIN: i64 = 10;
const SAND_MAX: i64 = 16;
/// The share of the space the rock may take (the width between the side strips times the
/// height it may rise to) that the pieces fill together.
const FILL: f64 = 0.34;
/// A piece's area as a share of its width times its height (an ellipse would fill 0.79).
const PIECE_FILL: f64 = 0.68;
/// A piece is at most this many times as wide as it is high.
const MAX_ASPECT: f64 = 2.6;
/// A piece's depth, front to back, as a share of its longest side at the least.
const LEAST_DEPTH: f64 = 0.5;
/// How far a piece's centre of mass must lie inside the outermost of its contacts, with what
/// rests on it, for it to stand: a piece balanced on an edge would tip over.
const BALANCE_MARGIN: f64 = 1.5;
/// Ways a piece is turned to find one in which it stands, as a keeper turns a rock in hand.
const TURNS: u64 = 4;
/// How far a piece settles into what it rests on, so that the contact holds after merging.
const SINK: i64 = 2;
/// A piece that stands on the sand alone is bedded deeper, as a keeper beds a rock: this share
/// of its height, at least `BURY_MIN` and at most `BURY_MAX` cells more (about 1 to 2 cm in
/// all).
const BURY: f64 = 0.1;
const BURY_MIN: i64 = 1;
const BURY_MAX: i64 = 5;
/// The sand banks up against the rock where it meets the bed: up to this many cells (1.2 cm) at
/// the rock, falling off by `BANK_SLOPE` cells per column (about 27°, below sand's angle of
/// repose). The sand fills only water, so a high arch stays open.
const BANK: f64 = 4.0;
const BANK_SLOPE: f64 = 0.5;

/// The fewest and most pieces of rock a tank can be given.
pub const MIN_ROCKS: usize = 1;
pub const MAX_ROCKS: usize = 24;
/// The least and most of the water above the sand that the rock can be given to rise into.
pub const MIN_ROCK_HEIGHT: f64 = 0.3;
pub const MAX_ROCK_HEIGHT: f64 = 0.9;

// Tags that keep the hashed quantities independent of each other.
const TAG_NOISE: u64 = 1;
const TAG_PLAN: u64 = 2;
const TAG_PIECE: u64 = 3;
const TAG_NOISE_2D: u64 = 4;

/// The rock a new tank is given, chosen with its size. Only the layout it gives is kept.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rockwork {
    /// Pieces of rock, `MIN_ROCKS..=MAX_ROCKS`.
    pub rocks: usize,
    /// The share of the water above the sand that the highest rock may reach,
    /// `MIN_ROCK_HEIGHT..=MAX_ROCK_HEIGHT`. The pieces are stacked to reach it, as far as the
    /// stacks still stand. The top `MIN_OPEN_ROWS` stay water in any case.
    pub height: f64,
}

impl Rockwork {
    /// What a tank of `length_cells` gets when nothing is chosen: a piece for about every 15 cm
    /// of length, rising through 60 % of the water.
    pub fn for_length(length_cells: usize) -> Rockwork {
        let cm = length_cells as f64 * CELL_M * 100.0;
        Rockwork { rocks: ((cm / 15.0).round() as usize).clamp(2, 16), height: 0.6 }
    }

    pub fn validate(&self) -> Result<(), String> {
        if !(MIN_ROCKS..=MAX_ROCKS).contains(&self.rocks) {
            return Err(format!("the number of rocks must be {MIN_ROCKS} to {MAX_ROCKS}, got {}", self.rocks));
        }
        // the negated form also rejects NaN
        if !(self.height >= MIN_ROCK_HEIGHT && self.height <= MAX_ROCK_HEIGHT) {
            return Err(format!("the rock height must be {MIN_ROCK_HEIGHT} to {MAX_ROCK_HEIGHT}, got {}", self.height));
        }
        Ok(())
    }
}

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

/// The cells of `mask` (`w` wide) that are 4-connected to the biggest group of them.
fn biggest_group(w: usize, mask: &[bool]) -> Vec<bool> {
    let h = mask.len() / w;
    let mut group = vec![usize::MAX; mask.len()];
    let (mut best, mut best_size) = (usize::MAX, 0);
    for start in 0..mask.len() {
        if !mask[start] || group[start] != usize::MAX {
            continue;
        }
        let (mut stack, mut size) = (vec![start], 0);
        group[start] = start;
        while let Some(i) = stack.pop() {
            size += 1;
            let (x, y) = (i % w, i / w);
            let near = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then(|| i + 1),
                (y > 0).then(|| i - w),
                (y + 1 < h).then(|| i + w),
            ];
            for n in near.into_iter().flatten() {
                if mask[n] && group[n] == usize::MAX {
                    group[n] = start;
                    stack.push(n);
                }
            }
        }
        if size > best_size {
            (best, best_size) = (start, size);
        }
    }
    group.iter().map(|&g| g == best && best != usize::MAX).collect()
}

/// `mask` (`w` wide) with every cell taken away that does not lie in a full 3 x 3 block of
/// cells: what is thinner than three cells goes, the rest keeps its shape.
fn open(w: usize, mask: &[bool]) -> Vec<bool> {
    let h = mask.len() / w;
    let at =
        |x: i64, y: i64| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && mask[y as usize * w + x as usize];
    let block = |x: i64, y: i64| (-1..=1).all(|dy| (-1..=1).all(|dx| at(x + dx, y + dy)));
    (0..mask.len())
        .map(|i| {
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            mask[i] && (-1..=1).any(|dy| (-1..=1).any(|dx| block(x + dx, y + dy)))
        })
        .collect()
}

/// A piece of rock as it is bought: the cells it fills in a box `w` x `h`, row by row.
struct Piece {
    w: usize,
    h: usize,
    cells: Vec<bool>,
}

impl Piece {
    /// A craggy lump about `width` x `height`: a tilted oval whose outline wanders, with notches
    /// bitten out of it, a hole through a big one now and then, and an underside flat enough to
    /// lie on. `id` makes each piece of a seed its own; `turn` turns the same rock another way
    /// up (its underside stays flat).
    fn new(seed: u64, id: u64, width: f64, height: f64, turn: u64) -> Piece {
        let r = |k: u64| unit(hash64(seed, TAG_PIECE, id, k));
        let (a, b) = (width / 2.0, height / 2.0);
        let tilt = (r(0) - 0.5) * 0.5 + turn as f64 * 0.9;
        let (cos, sin) = (tilt.cos(), tilt.sin());
        // the noise is read around a circle, so the outline closes on itself
        let (ox, oy) = (r(1) * 4096.0, r(2) * 4096.0);
        let outline = |angle: f64| {
            let at = |octave: u64, f: f64, amp: f64| {
                (noise2(seed, octave, ox + angle.cos() * f, oy + angle.sin() * f) - 0.5) * amp
            };
            1.0 + at(10, 1.0, 0.5) + at(11, 2.5, 0.28) + at(12, 6.0, 0.14)
        };
        // notches: discs centred on the outline, in the oval's own measure
        let notches: Vec<(f64, f64, f64)> = (0..2 + (r(3) * 3.0) as u64)
            .map(|i| {
                let angle = r(10 + i) * std::f64::consts::TAU;
                let on = outline(angle);
                (on * angle.cos(), on * angle.sin(), 0.15 + 0.22 * r(20 + i))
            })
            .collect();
        // lobes: knobs and arms growing out of the side or the top
        let lobes: Vec<(f64, f64, f64)> = (0..(r(8) * 3.0) as u64)
            .map(|i| {
                let angle = -std::f64::consts::PI * (0.05 + 0.9 * r(30 + i));
                let on = 0.8 * outline(angle);
                (on * angle.cos(), on * angle.sin(), 0.3 + 0.25 * r(40 + i))
            })
            .collect();
        // a hole through a piece big enough to keep its strength around one, off its middle
        let hole = (a.min(b) >= 14.0 && r(4) < 0.35).then(|| {
            let angle = r(5) * std::f64::consts::TAU;
            let off = 0.25 + 0.25 * r(6);
            (off * angle.cos(), off * angle.sin(), 0.14 + 0.08 * r(7))
        });
        let reach = (a.max(b) * 2.0).ceil() as i64 + 2;
        let side = (2 * reach + 1) as usize;
        let mut cells = vec![false; side * side];
        for (i, cell) in cells.iter_mut().enumerate() {
            let (dx, dy) = ((i % side) as f64 - reach as f64, (i / side) as f64 - reach as f64);
            // the underside is flattened
            if dy > 0.62 * b {
                continue;
            }
            let (u, v) = ((dx * cos + dy * sin) / a, (-dx * sin + dy * cos) / b);
            // the craggy surface: bumps of a few cells whatever the size of the piece
            let fine_crag = (noise2(seed, 13, ox + dx / 2.5, oy + dy / 2.5) - 0.5) * 5.0;
            let coarse_crag = (noise2(seed, 14, ox + dx / 8.0, oy + dy / 8.0) - 0.5) * 10.0;
            let crag = ((fine_crag + coarse_crag) / a.min(b)).clamp(-0.35, 0.35);
            let within = |&(cu, cv, cr): &(f64, f64, f64)| (u - cu).powi(2) + (v - cv).powi(2) < cr * cr;
            let inside = (u * u + v * v).sqrt() < outline(v.atan2(u)) + crag
                || lobes.iter().any(|&(cu, cv, cr)| within(&(cu, cv, cr + crag)));
            let bitten = |&(cu, cv, cr): &(f64, f64, f64)| within(&(cu, cv, (cr - crag).max(0.0)));
            *cell = inside && !notches.iter().any(bitten) && !hole.iter().any(bitten);
        }
        // no necks a cell thin and no loose crumbs: real rock that thin would have broken
        let cells = biggest_group(side, &open(side, &cells));
        // cut the box down to the rock
        let rows: Vec<usize> = (0..side).filter(|&y| (0..side).any(|x| cells[y * side + x])).collect();
        let cols: Vec<usize> = (0..side).filter(|&x| (0..side).any(|y| cells[y * side + x])).collect();
        let (x0, y0) = (cols[0], rows[0]);
        let (w, h) = (cols[cols.len() - 1] - x0 + 1, rows[rows.len() - 1] - y0 + 1);
        let cells = (0..w * h).map(|i| cells[(y0 + i / w) * side + x0 + i % w]).collect();
        Piece { w, h, cells }
    }

    /// How many cells it fills, and the column of its centre of mass from its left edge.
    fn mass(&self) -> (f64, f64) {
        let (mut n, mut sum) = (0.0, 0.0);
        for (i, _) in self.cells.iter().enumerate().filter(|(_, c)| **c) {
            n += 1.0;
            sum += (i % self.w) as f64;
        }
        (n, sum / n)
    }

    /// The lowest filled row of every column, if it has one.
    fn underside(&self) -> Vec<Option<usize>> {
        (0..self.w).map(|x| (0..self.h).rev().find(|&y| self.cells[y * self.w + x])).collect()
    }
}

/// The rock and sand being built, the first solid row of every column (what a piece set down
/// from above comes to rest on) and which piece every rock cell belongs to.
struct Scene {
    w: usize,
    kinds: Vec<CellKind>,
    top: Vec<i64>,
    owner: Vec<usize>,
}

/// Where a piece bears on what holds it: the column, and the piece below there (`None`: sand).
#[derive(Clone, Copy, Debug)]
struct Contact {
    on: Option<usize>,
    x: f64,
}

/// A piece as it lies: its weight (cells), the column of its centre of mass, and its contacts.
#[derive(Clone, Debug)]
struct Placed {
    mass: f64,
    com: f64,
    contacts: Vec<Contact>,
}

/// Whether every piece stands: in the order they were set down, each one's centre of mass,
/// taken together with the weight of everything resting on it, lies inside its outermost
/// contacts by `BALANCE_MARGIN`. A piece's weight with its load goes to what holds it, shared
/// out evenly over its contacts and pressing where they are, so a heavy rock on the
/// overhanging end of another tips that one over too.
fn stands(placed: &[Placed]) -> bool {
    let n = placed.len();
    let (mut load, mut moment) = (vec![0.0; n], vec![0.0; n]);
    for i in (0..n).rev() {
        let p = &placed[i];
        if p.contacts.is_empty() {
            return false;
        }
        let mass = p.mass + load[i];
        let centre = (p.mass * p.com + moment[i]) / mass;
        let lo = p.contacts.iter().map(|c| c.x).fold(f64::INFINITY, f64::min);
        let hi = p.contacts.iter().map(|c| c.x).fold(f64::NEG_INFINITY, f64::max);
        if centre < lo + BALANCE_MARGIN || centre > hi - BALANCE_MARGIN {
            return false;
        }
        let share = mass / p.contacts.len() as f64;
        for c in &p.contacts {
            if let Some(j) = c.on {
                load[j] += share;
                moment[j] += share * c.x;
            }
        }
    }
    true
}

impl Scene {
    /// The row of the piece's top edge when it is set down with its left edge in column `x0`.
    /// `underside` is the piece's (`Piece::underside`).
    fn rest(&self, underside: &[Option<usize>], x0: usize) -> i64 {
        let lowest = underside
            .iter()
            .enumerate()
            .filter_map(|(c, under)| under.map(|u| self.top[x0 + c] - 1 - u as i64))
            .min()
            .expect("a piece has cells");
        lowest + SINK
    }

    /// Where the piece, its top left corner at (`x0`, `y0`), bears on what is below: every
    /// column whose lowest cell reaches into the first solid row there.
    fn contacts(&self, underside: &[Option<usize>], x0: usize, y0: i64) -> Vec<Contact> {
        underside
            .iter()
            .enumerate()
            .filter_map(|(c, under)| {
                let x = x0 + c;
                let reaches = under.is_some_and(|u| y0 + u as i64 >= self.top[x]);
                reaches.then(|| {
                    let owner = self.owner[self.top[x] as usize * self.w + x];
                    Contact { on: (owner != usize::MAX).then_some(owner), x: x as f64 }
                })
            })
            .collect()
    }

    /// Lays the piece numbered `id` with its top left corner at (`x0`, `y0`): water it covers
    /// becomes rock.
    fn lay(&mut self, piece: &Piece, id: usize, x0: usize, y0: i64) {
        for (i, _) in piece.cells.iter().enumerate().filter(|(_, c)| **c) {
            let (x, y) = (x0 + i % piece.w, y0 + (i / piece.w) as i64);
            if y >= 0 && self.kinds[y as usize * self.w + x] == CellKind::Water {
                self.kinds[y as usize * self.w + x] = CellKind::Rock;
                self.owner[y as usize * self.w + x] = id;
                self.top[x] = self.top[x].min(y);
            }
        }
    }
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

/// One piece to set down: its size, and the column its centre should come to.
struct Placing {
    id: u64,
    width: f64,
    height: f64,
    centre: f64,
}

/// The pieces in the order they are set down. `rise` is how far above the sand the rock may
/// reach.
fn plan(cfg: &WorldConfig, rocks: &Rockwork, rise: f64) -> Vec<Placing> {
    let usable = (cfg.length_cells - 2 * SIDE_MARGIN) as f64;
    // the longest side whose piece still fits into the rock layer
    let longest = cfg.layer_depth_m(Layer::Rock) / FINE_M / LEAST_DEPTH;
    let r = |item: u64, k: u64| unit(hash64(cfg.seed, TAG_PLAN, item, k));
    let n = rocks.rocks;
    // every piece takes its share of the rock, some more, some less
    let weights: Vec<f64> = (0..n as u64).map(|i| 0.5 + r(i, 0)).collect();
    let total: f64 = weights.iter().sum();
    let area = FILL * usable * rise;
    let mut sizes: Vec<(f64, f64)> = weights
        .iter()
        .enumerate()
        .map(|(i, wt)| {
            let a = area * wt / total;
            let aspect = 0.9 + 1.2 * r(i as u64, 1);
            // a piece comes out a little lower than asked (its underside is flattened); one
            // still too high is made smaller where it is set down
            let most = 1.15 * rise;
            let mut height = (a / (PIECE_FILL * aspect)).sqrt();
            let mut width = aspect * height;
            if height > most {
                // too high for the tank: as much of it as fits goes into its width
                height = most;
                width = (a / (PIECE_FILL * height)).min(MAX_ASPECT * height);
            }
            if width > 0.7 * usable {
                // too long for the tank: as much of it as fits goes into its height
                width = 0.7 * usable;
                height = (a / (PIECE_FILL * width)).min(most);
            }
            (width.min(longest).max(8.0), height.min(longest).max(6.0))
        })
        .collect();
    // the biggest go down first
    sizes.sort_by(|p, q| (q.0 * q.1).total_cmp(&(p.0 * p.1)));
    let mean_h = sizes.iter().map(|s| s.1).sum::<f64>() / n as f64;
    let mean_w = sizes.iter().map(|s| s.0).sum::<f64>() / n as f64;
    // the tallest stack has as many pieces as it takes to reach the top; each that is set on
    // another adds about 60 % of its height
    let tallest = if rise > mean_h { 1 + ((rise - mean_h) / (0.6 * mean_h)).ceil() as usize } else { 1 }.min(n);
    if tallest == n {
        // all of them in one stack and still short of the top: they are made higher
        let mut heights: Vec<f64> = sizes.iter().map(|s| s.1).collect();
        heights.sort_by(|p, q| q.total_cmp(p));
        let reached = heights[0] + 0.6 * heights[1..].iter().sum::<f64>();
        let short = 1.1 * rise / reached;
        if short > 1.0 {
            for s in &mut sizes {
                s.1 = (s.1 * short).min(1.15 * rise).min(longest);
            }
        }
    }
    let mut counts = vec![tallest];
    let mut left = n - tallest;
    while left > 0 {
        let c = ((tallest as f64 * (0.3 + 0.5 * r(100 + counts.len() as u64, 0))).round() as usize).clamp(1, left);
        counts.push(c);
        left -= c;
    }
    // more stacks than the tank has room for: the pieces of the last ones go to the others
    let room = ((usable / (1.2 * mean_w)).floor() as usize).max(1);
    while counts.len() > room {
        let c = counts.pop().expect("more than one stack");
        for k in 0..c {
            let len = counts.len();
            counts[len - 1 - k % len] += 1;
        }
    }
    // the tallest stack stands at a place of its own along the tank
    let k = counts.len();
    let at = ((r(200, 0) * k as f64) as usize).min(k - 1);
    counts.swap(0, at);
    let centres: Vec<f64> = (0..k)
        .map(|s| SIDE_MARGIN as f64 + usable * (s as f64 + 0.5 + (r(300 + s as u64, 0) - 0.5) * 0.4) / k as f64)
        .collect();
    // layer by layer, so that an upper piece may come to rest across two stacks
    let mut out = Vec::with_capacity(n);
    let mut next = sizes.into_iter();
    for layer in 0..counts.iter().max().copied().unwrap_or(0) {
        for s in (0..k).filter(|&s| counts[s] > layer) {
            let (width, height) = next.next().expect("a size for every piece");
            let id = out.len() as u64;
            let shift = (r(400 + id, 0) - 0.5) * (0.25 + 0.3 * layer.min(2) as f64) * width;
            out.push(Placing { id, width, height, centre: centres[s] + shift });
        }
    }
    out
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

/// The first row rock may take in a tank whose sand surface lies, on average, at row `floor`.
fn top_row(rocks: &Rockwork, floor: f64) -> i64 {
    ((floor * (1.0 - rocks.height)).round() as i64).max(MIN_OPEN_ROWS as i64)
}

/// The rock laid on the sand, piece by piece, on the grid of 3 mm cells (`cfg.length_cells`
/// and `FINE_H` count 3 mm cells here), and the pieces as they lie. A piece goes where it was
/// meant to, turned whichever way makes it stand there, else to the nearest place where it
/// stays below the height chosen and everything still stands (`stands`); if there is none it is
/// made a little smaller.
fn settle(cfg: &WorldConfig, rocks: &Rockwork) -> (Scene, Vec<Placed>) {
    let (w, h) = (cfg.length_cells, FINE_H);
    let sand = sand_profile(cfg);
    let mut scene = Scene {
        w,
        kinds: vec![CellKind::Water; w * h],
        top: sand.iter().map(|s| h as i64 - s).collect(),
        owner: vec![usize::MAX; w * h],
    };
    for x in 0..w {
        for y in scene.top[x] as usize..h {
            scene.kinds[y * w + x] = CellKind::Sand;
        }
    }
    let floor = scene.top.iter().sum::<i64>() as f64 / w as f64;
    let limit = top_row(rocks, floor);
    let (lo, hi) = (SIDE_MARGIN, w - SIDE_MARGIN);
    let mut placed: Vec<Placed> = Vec::new();
    for p in plan(cfg, rocks, floor - limit as f64) {
        let mut scale = 1.0;
        // turned every way near where it was meant to go before it is taken further away
        'piece: for _ in 0..6 {
            for far in [false, true] {
                for turn in 0..TURNS {
                    let piece = Piece::new(cfg.seed, p.id, p.width * scale, p.height * scale, turn);
                    if piece.w >= hi - lo {
                        continue;
                    }
                    let (mass, com) = piece.mass();
                    let wanted =
                        ((p.centre - piece.w as f64 / 2.0).round() as i64).clamp(lo as i64, (hi - piece.w) as i64);
                    let under = piece.underside();
                    let near = |x0: usize| (x0 as i64 - wanted).abs() <= piece.w as i64 / 2;
                    let mut spots: Vec<usize> = (lo..=hi - piece.w).filter(|&x0| far != near(x0)).collect();
                    spots.sort_by_key(|&x0| ((x0 as i64 - wanted).abs(), x0));
                    for x0 in spots {
                        let mut y0 = scene.rest(&under, x0);
                        if y0 < limit {
                            continue;
                        }
                        let mut contacts = scene.contacts(&under, x0, y0);
                        if contacts.iter().all(|c| c.on.is_none()) {
                            // on the sand alone: bedded into it
                            y0 += ((BURY * piece.h as f64).round() as i64).clamp(BURY_MIN, BURY_MAX);
                            contacts = scene.contacts(&under, x0, y0);
                        }
                        placed.push(Placed { mass, com: x0 as f64 + com, contacts });
                        if stands(&placed) {
                            scene.lay(&piece, placed.len() - 1, x0, y0);
                            break 'piece;
                        }
                        placed.pop();
                    }
                }
            }
            scale *= 0.8;
        }
    }
    (scene, placed)
}

/// The layout on the grid of 3 mm cells: `cfg.length_cells` and `FINE_H` count 3 mm cells here.
fn generate_fine(cfg: &WorldConfig, rocks: &Rockwork) -> Vec<CellKind> {
    let (w, h) = (cfg.length_cells, FINE_H);
    let mut kinds = settle(cfg, rocks).0.kinds;
    drop_floating(w, h, &mut kinds);
    bank(w, h, &mut kinds);
    kinds
}

/// Banks the sand up against the rock where it meets the bed: in every column the bed rises by
/// `BANK` cells less `BANK_SLOPE` per column from the nearest column where rock lies on it (none
/// when that is far), into water only, so it stops at rock above.
fn bank(w: usize, h: usize, kinds: &mut [CellKind]) {
    let surface: Vec<usize> =
        (0..w).map(|x| (0..h).rev().take_while(|&y| kinds[y * w + x] == CellKind::Sand).last().unwrap_or(h)).collect();
    let foot: Vec<bool> = (0..w).map(|x| surface[x] > 0 && kinds[(surface[x] - 1) * w + x] == CellKind::Rock).collect();
    let reach = (BANK / BANK_SLOPE).ceil() as usize;
    for x in 0..w {
        let near = (x.saturating_sub(reach)..(x + reach + 1).min(w)).filter(|&f| foot[f]).map(|f| f.abs_diff(x)).min();
        let Some(d) = near else { continue };
        let rise = (BANK - BANK_SLOPE * d as f64).round().max(0.0) as usize;
        for y in (surface[x].saturating_sub(rise)..surface[x]).rev() {
            if kinds[y * w + x] != CellKind::Water {
                break;
            }
            kinds[y * w + x] = CellKind::Sand;
        }
    }
}

/// Merges a layout of fine cells (`fine_w` wide, an even number, and `HEIGHT_FINE` tall) onto
/// environment cells, `FINE` x `FINE` fine cells into one:
/// - sand: a column's thickness is the mean thickness of its fine columns, in environment
///   cells, rounded; a tie goes up or down for 8 columns at a time, in turn (column by column it
///   would make the bed a comb with twice the surface);
/// - above the sand a cell is rock when it holds fine rock and more than half of its fine cells
///   are solid (rock, or sand the rounding left over: rock lying on the bed stays on it); with
///   exactly half, when more than half of the cell with a border of one fine cell around it is
///   solid, and if that is exactly half too, when the cell to its left is rock (deciding by
///   column + row, as before 2026-12-07, made every straight edge on an odd fine row a comb);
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
            let rock_here = rock > 0
                && (2 * solid > per_cell
                    || (2 * solid == per_cell && {
                        // a tie: the solid share with a border of one fine cell around, and if
                        // that ties too, by the edge's own line (`straight_tie`)
                        let (wide, wide_solid) = solid_around(fine, fine_w, x, y);
                        2 * wide_solid > wide
                            || (2 * wide_solid == wide
                                && straight_tie(fine, fine_w, x, y)
                                    .unwrap_or(x > 0 && kinds[y * w + x - 1] == CellKind::Rock))
                    }));
            if rock_here {
                kinds[y * w + x] = CellKind::Rock;
            }
        }
    }
    drop_floating(w, h, &mut kinds);
    kinds
}

/// How an exact tie of environment cell (`x`, `y`) goes when its solid fine cells make a
/// straight edge through it: a vertical edge goes to the solid side in even columns and to water
/// in odd ones, a horizontal edge the same by its row. Every cell along one straight edge shares
/// its column or row, so the edge stays straight; and as rocks lie at every column, edges move
/// half a cell left as often as right, with no side favoured. `None` where the solid fine cells
/// do not make a straight edge (a diagonal): the caller decides.
fn straight_tie(fine: &[CellKind], fine_w: usize, x: usize, y: usize) -> Option<bool> {
    let solid = |dx: usize, dy: usize| fine[(y * FINE + dy) * fine_w + x * FINE + dx] != CellKind::Water;
    let uniform_columns = (0..FINE).all(|dx| (0..FINE).all(|dy| solid(dx, dy) == solid(dx, 0)));
    let uniform_rows = (0..FINE).all(|dy| (0..FINE).all(|dx| solid(dx, dy) == solid(0, dy)));
    if uniform_columns {
        Some(x.is_multiple_of(2))
    } else if uniform_rows {
        Some(y.is_multiple_of(2))
    } else {
        None
    }
}

/// The fine cells of environment cell (`x`, `y`) with a border of one fine cell around it, cut
/// at the grid's edges: how many there are, and how many of them are solid (not water).
fn solid_around(fine: &[CellKind], fine_w: usize, x: usize, y: usize) -> (usize, usize) {
    let (x0, y0) = ((x * FINE).saturating_sub(1), (y * FINE).saturating_sub(1));
    let (x1, y1) = ((x * FINE + FINE + 1).min(fine_w), (y * FINE + FINE + 1).min(FINE_H));
    let mut n = 0;
    let mut solid = 0;
    for fy in y0..y1 {
        for fx in x0..x1 {
            n += 1;
            solid += (fine[fy * fine_w + fx] != CellKind::Water) as usize;
        }
    }
    (n, solid)
}

/// The rock and sand layout for a world with the rock a tank of its length gets when nothing
/// is chosen (`Rockwork::for_length`).
pub fn generate_layout(cfg: &WorldConfig) -> Grid {
    generate_layout_with(cfg, &Rockwork::for_length(cfg.length_cells))
}

/// The rock and sand layout for a world. The same configuration and rock always give the same
/// layout. It is made on the grid of 3 mm cells and then merged onto the environment's cells
/// (`merge_fine`).
pub fn generate_layout_with(cfg: &WorldConfig, rocks: &Rockwork) -> Grid {
    let fine_w = cfg.length_cells * FINE;
    let fine = generate_fine(&WorldConfig { length_cells: fine_w, ..cfg.clone() }, rocks);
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
                    // the top 3.6 cm are always water
                    for y in 0..MIN_OPEN_ROWS / FINE {
                        assert_eq!(g.kind(x, y), CellKind::Water);
                    }
                }
                let rock = (0..len * 90).filter(|i| g.kind(i % len, i / len) == CellKind::Rock).count() as f64;
                let frac = rock / (len * 90) as f64;
                assert!((0.10..=0.25).contains(&frac), "seed {seed} len {len}: rock fraction {frac}");
                assert!(all_rock_reaches_sand(&g), "seed {seed} len {len}: floating rock");
                // 3 to 4.8 cm of sand, and up to 1.2 cm more where it banks up against the rock
                assert!(sand_thickness_in(&g, 5, 10), "seed {seed} len {len}: sand bed");
            }
        }
    }

    /// The share of the water above the sand that the highest rock reaches.
    fn reach(g: &Grid) -> f64 {
        let top = (0..g.h).find(|&y| (0..g.w).any(|x| g.kind(x, y) == CellKind::Rock)).unwrap_or(g.h);
        let sand = (0..g.w * g.h).filter(|&i| g.kind(i % g.w, i / g.w) == CellKind::Sand).count() as f64 / g.w as f64;
        let floor = g.h as f64 - sand;
        (floor - top as f64) / floor
    }

    #[test]
    fn the_chosen_rock_fits_and_rises_as_high_as_asked() {
        for (len, seed) in [(75usize, 3u64), (417, 5)] {
            let cfg = WorldConfig { length_cells: len, depth_m: 0.5, seed };
            for rocks in [MIN_ROCKS, 6, MAX_ROCKS] {
                for height in [MIN_ROCK_HEIGHT, MAX_ROCK_HEIGHT] {
                    let g = generate_layout_with(&cfg, &Rockwork { rocks, height });
                    let r = reach(&g);
                    // a little above what is asked at most (merging rounds to whole cells), and
                    // not far below it: a stack that would not stand is built lower
                    assert!(
                        r <= height + 0.02 && r >= 0.6 * height,
                        "len {len} rocks {rocks} height {height}: reach {r}"
                    );
                    assert!(all_rock_reaches_sand(&g), "len {len} rocks {rocks} height {height}: floating rock");
                    assert!(
                        (0..g.w).all(|x| (0..MIN_OPEN_ROWS / FINE).all(|y| g.kind(x, y) == CellKind::Water)),
                        "len {len} rocks {rocks} height {height}: rock in the open rows"
                    );
                }
            }
        }
    }

    #[test]
    fn higher_rock_covers_more_of_the_tank() {
        let cfg = WorldConfig { length_cells: 216, depth_m: 0.5, seed: 9 };
        let share = |height: f64| {
            let g = generate_layout_with(&cfg, &Rockwork { rocks: 8, height });
            (0..g.w * g.h).filter(|&i| g.kind(i % g.w, i / g.w) == CellKind::Rock).count()
        };
        assert!(share(0.3) < share(0.6) && share(0.6) < share(0.9));
    }

    #[test]
    fn every_chosen_piece_is_planned() {
        let cfg = WorldConfig { length_cells: 432, depth_m: 0.5, seed: 1 };
        for rocks in [1, 2, 9, 24] {
            let pieces = plan(&cfg, &Rockwork { rocks, height: 0.6 }, 100.0);
            assert_eq!(pieces.len(), rocks);
            // the biggest go down first
            assert!(pieces.windows(2).all(|p| p[0].width * p[0].height >= p[1].width * p[1].height));
        }
    }

    /// A piece of `mass` cells, its centre of mass in column `com`, bearing on the columns
    /// `xs` of what `on` names.
    fn lying(mass: f64, com: f64, on: Option<usize>, xs: std::ops::RangeInclusive<usize>) -> Placed {
        Placed { mass, com, contacts: xs.map(|x| Contact { on, x: x as f64 }).collect() }
    }

    #[test]
    fn a_piece_stands_only_over_what_holds_it() {
        // on the sand, its centre of mass over its foot
        assert!(stands(&[lying(100.0, 15.0, None, 10..=20)]));
        // its centre past the edge of its foot, or too close to it: it tips over
        assert!(!stands(&[lying(100.0, 25.0, None, 10..=20)]));
        assert!(!stands(&[lying(100.0, 19.8, None, 10..=20)]));
        // balanced on a point
        assert!(!stands(&[lying(100.0, 15.0, None, 15..=15)]));
        // nothing below it
        assert!(!stands(&[Placed { mass: 1.0, com: 0.0, contacts: vec![] }]));
        // a small rock on a big one's middle stands; on its overhanging end, heavy enough, it
        // tips the big one over though it lies well on it itself
        let base = lying(100.0, 15.0, None, 10..=20);
        assert!(stands(&[base.clone(), lying(10.0, 15.0, Some(0), 13..=17)]));
        assert!(stands(&[base.clone(), lying(10.0, 21.0, Some(0), 19..=23)]));
        assert!(!stands(&[base.clone(), lying(200.0, 25.0, Some(0), 22..=28)]));
        // a slab across two pieces, its centre between them, stands on both
        let two = [lying(100.0, 15.0, None, 10..=20), lying(100.0, 45.0, None, 40..=50)];
        let mut bridge = lying(80.0, 30.0, Some(0), 15..=19);
        bridge.contacts.extend(lying(0.0, 0.0, Some(1), 41..=45).contacts);
        assert!(stands(&[two[0].clone(), two[1].clone(), bridge]));
    }

    #[test]
    fn every_laid_piece_stands() {
        for (len, seed) in [(150usize, 1u64), (432, 4), (834, 9)] {
            let cfg = WorldConfig { length_cells: len, depth_m: 0.5, seed };
            for rocks in [Rockwork { rocks: 3, height: 0.6 }, Rockwork { rocks: 16, height: 0.9 }] {
                let (_, placed) = settle(&cfg, &rocks);
                assert!(stands(&placed), "len {len} {rocks:?}");
                assert!(placed.len() + 1 >= rocks.rocks, "len {len} {rocks:?}: {} laid", placed.len());
            }
        }
    }

    #[test]
    fn opening_takes_away_what_is_thinner_than_three_cells() {
        // two 4 x 4 blocks joined by a neck one cell thin, and a crumb
        let w = 12;
        let mut m = vec![false; w * 6];
        for y in 1..5 {
            for x in (0..4).chain(7..11) {
                m[y * w + x] = true;
            }
        }
        for x in 4..7 {
            m[2 * w + x] = true;
        }
        m[5 * w + 11] = true;
        let opened = open(w, &m);
        assert!((4..7).all(|x| !opened[2 * w + x]), "the neck goes");
        assert!(!opened[5 * w + 11], "the crumb goes");
        assert!((1..5).all(|y| (0..4).chain(7..11).all(|x| opened[y * w + x])), "the blocks stay");
    }

    #[test]
    fn a_piece_fits_into_the_rock_layer() {
        // 30 cm deep: a rock layer of 15 cm, so no side longer than 30 cm (100 fine cells)
        let cfg = WorldConfig { length_cells: 834, depth_m: 0.3, seed: 2 };
        let pieces = plan(&cfg, &Rockwork { rocks: 1, height: 0.9 }, 150.0);
        assert!(pieces[0].width <= 100.0 + 1e-9 && pieces[0].height <= 100.0 + 1e-9);
        // 70 cm deep: the same rock may be bigger
        let deep = plan(&WorldConfig { depth_m: 0.7, ..cfg }, &Rockwork { rocks: 1, height: 0.9 }, 150.0);
        assert!(deep[0].width * deep[0].height > 2.0 * pieces[0].width * pieces[0].height);
    }

    #[test]
    fn fewer_rocks_are_bigger() {
        let cfg = WorldConfig { length_cells: 432, depth_m: 0.5, seed: 1 };
        let mean = |rocks: usize| {
            let pieces = plan(&cfg, &Rockwork { rocks, height: 0.6 }, 100.0);
            pieces.iter().map(|p| p.width * p.height).sum::<f64>() / rocks as f64
        };
        assert!(mean(3) > 2.0 * mean(12));
    }

    #[test]
    fn rockwork_outside_its_range_is_refused() {
        let ok = Rockwork { rocks: 5, height: 0.6 };
        assert!(ok.validate().is_ok());
        for bad in [
            Rockwork { rocks: 0, ..ok },
            Rockwork { rocks: MAX_ROCKS + 1, ..ok },
            Rockwork { height: 0.29, ..ok },
            Rockwork { height: 0.91, ..ok },
            Rockwork { height: f64::NAN, ..ok },
        ] {
            assert!(bad.validate().is_err(), "{bad:?}");
        }
        assert_eq!(Rockwork::for_length(216), Rockwork { rocks: 9, height: 0.6 });
        assert_eq!(Rockwork::for_length(75).rocks, 3);
        assert_eq!(Rockwork::for_length(417).rocks, 16);
    }

    #[test]
    fn a_piece_is_one_craggy_lump() {
        for id in 0..8 {
            let p = Piece::new(7, id, 60.0, 36.0, 0);
            assert_eq!(biggest_group(p.w, &p.cells), p.cells, "piece {id} is in parts");
            // about as big as asked
            assert!((40..=90).contains(&p.w) && (22..=50).contains(&p.h), "piece {id}: {} x {}", p.w, p.h);
            let fill = p.cells.iter().filter(|c| **c).count() as f64 / (p.w * p.h) as f64;
            assert!((0.4..0.85).contains(&fill), "piece {id}: fills {fill} of its box");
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
    fn the_sand_banks_up_against_the_rock() {
        // a bed 10 cells thick; a rock on it from column 20 to 29, standing on columns 20 to 23
        // only, its underside 2 cells above the bed from 24 to 27 and 8 cells above at 28, 29
        let (w, h) = (60, FINE_H);
        let bed = h - 10;
        let mut k = fine_water(w);
        for x in 0..w {
            for y in bed..h {
                k[y * w + x] = CellKind::Sand;
            }
        }
        for x in 20..30 {
            let lift = match x {
                20..=23 => 0,
                24..=27 => 2,
                _ => 8,
            };
            for y in bed - 20..bed - lift {
                k[y * w + x] = CellKind::Rock;
            }
        }
        bank(w, h, &mut k);
        let surface = |x: usize| (0..h).rev().take_while(|&y| k[y * w + x] == CellKind::Sand).count() - 10;
        assert_eq!(surface(19), 4, "against the rock: the full bank");
        assert_eq!((surface(17), surface(13)), (3, 1), "falling off away from it");
        assert_eq!(surface(5), 0, "far off: the bed as it was");
        assert_eq!(surface(24), 2, "under a low overhang: filled up to the rock");
        assert_eq!(surface(29), 1, "under a high one: banked, the gap open above");
        assert!(k[(bed - 2) * w + 29] == CellKind::Water);
        for x in 20..24 {
            assert_eq!(surface(x), 0, "the rock's foot itself is not covered");
            assert_eq!(k[(bed - 1) * w + x], CellKind::Rock);
        }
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
        // exactly half: decided by the cell with a border of one fine cell; cell 2's border
        // holds 7 solid of 16 (water), cell 3's (cut at the edge) 6 of 12, a tie; its solid fine
        // cells are its lower row, a horizontal edge, and row 88 is even: rock
        assert_eq!(at(2, 88), Water, "half, its surroundings mostly water");
        assert_eq!(at(3, 88), Rock, "half, its surroundings a tie: a horizontal edge in an even row");
        assert!((0..88).all(|y| (0..4).all(|x| at(x, y) == Water)));
    }

    #[test]
    fn a_straight_edge_on_an_odd_fine_row_merges_straight() {
        // a slab of fine rock on sand whose top and bottom edges lie on odd fine rows, so each
        // cell along them is exactly half rock
        let fine_w = 40;
        let mut fine = fine_water(fine_w);
        let top = FINE_H - 30 + 1;
        for y in top..FINE_H - 12 {
            for x in 8..32 {
                fine[y * fine_w + x] = CellKind::Rock;
            }
        }
        for y in FINE_H - 12..FINE_H {
            for x in 0..fine_w {
                fine[y * fine_w + x] = CellKind::Sand;
            }
        }
        let k = merge_fine(&fine, fine_w);
        let w = fine_w / FINE;
        for y in 0..HEIGHT_CELLS {
            let row: Vec<bool> = (5..15).map(|x| k[y * w + x] == CellKind::Rock).collect();
            assert!(row.iter().all(|&r| r) || row.iter().all(|&r| !r), "row {y} alternates: {row:?}");
        }
    }

    #[test]
    fn a_straight_vertical_edge_moves_left_as_often_as_right() {
        // a fine slab 10 fine cells wide, its edges on odd fine columns (every cell along them
        // exactly half rock), at four places: the merged slab's centre lies as often left of the
        // fine slab's as right of it
        let fine_w = 48;
        let mut shift = 0.0;
        for at in 0..4 {
            let mut fine = fine_water(fine_w);
            let left = 2 * at + 9;
            for y in FINE_H - 40..FINE_H - 12 {
                for x in left..left + 10 {
                    fine[y * fine_w + x] = CellKind::Rock;
                }
            }
            for y in FINE_H - 12..FINE_H {
                for x in 0..fine_w {
                    fine[y * fine_w + x] = CellKind::Sand;
                }
            }
            let k = merge_fine(&fine, fine_w);
            let w = fine_w / FINE;
            let y = HEIGHT_CELLS - 12;
            let cols: Vec<usize> = (0..w).filter(|&x| k[y * w + x] == CellKind::Rock).collect();
            assert_eq!(cols.len(), 5, "place {at}: {cols:?}");
            let merged = (cols[0] + cols[cols.len() - 1] + 1) as f64 / 2.0 * FINE as f64;
            shift += merged - (left as f64 + 5.0);
        }
        assert_eq!(shift, 0.0);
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
            let fine =
                generate_fine(&WorldConfig { length_cells: len * FINE, ..cfg.clone() }, &Rockwork::for_length(len));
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
