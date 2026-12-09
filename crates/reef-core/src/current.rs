//! The steady current of an aquarium in three dimensions, computed once when it is created.
//!
//! Length and height are on the environment grid (6 mm). The depth, front glass to back
//! glass, is cut into eight slabs: three in the front layer, three in the rock layer, two in
//! the back layer. Solid are the slice's rock and sand in the rock layer's slabs and the front
//! grid's rock and sand in the front layer's slabs; the back layer holds water only. Corals
//! are not part of it: a cell a coral fills is taken as still by whoever reads the field.
//!
//! It is not a fluid solver. The water moves as `u = k (f - grad p)`: `f` is a set push, `p`
//! is solved for so that no water is made or lost anywhere, and `k` lets a narrow passage
//! carry less than open water. Two motions are computed apart, each scaled to its mean speed,
//! and added: the wavemaker pushes the upper fifth of the water along the tank, so the water
//! runs along the surface, down the far side and back along the bottom, through and around
//! the rock; the return pump is a source and the overflow a sink, both in the last slab.

use serde::{Deserialize, Serialize};

use crate::config::{BACK_SHARE, CELL_M, FRONT_SHARE, ROCK_SHARE};
use crate::flow::Pump;
use crate::grid::{CellKind, Grid};

/// The slabs the depth is cut into.
pub const SLABS: usize = 8;
pub const FRONT_SLABS: std::ops::Range<usize> = 0..3;
pub const ROCK_SLABS: std::ops::Range<usize> = 3..6;
pub const BACK_SLABS: std::ops::Range<usize> = 6..8;

/// Each slab's share of the tank's depth.
pub fn slab_shares() -> [f64; SLABS] {
    let (f, r, b) = (FRONT_SHARE / 3.0, ROCK_SHARE / 3.0, BACK_SHARE / 2.0);
    [f, f, f, r, r, r, b, b]
}

/// Thickness of each slab in metres: front 0.30/3, rock 0.50/3, back 0.20/2 of the depth.
pub fn slab_thickness_m(depth_m: f64) -> [f64; SLABS] {
    slab_shares().map(|s| s * depth_m)
}

/// The slab that holds the depth share `d` (0 = front glass, 1 = back glass).
pub fn slab_of(depth_share: f32) -> usize {
    let mut end = 0.0;
    for (s, share) in slab_shares().iter().enumerate() {
        end += share;
        if (depth_share as f64) < end {
            return s;
        }
    }
    SLABS - 1
}

/// Whether cell (x, y) of slab `s` is solid: rock or sand of the slice in the rock layer's
/// slabs, of the front grid in the front layer's; nothing in the back layer's.
pub fn is_solid(rock: &Grid, front: &Grid, s: usize, x: usize, y: usize) -> bool {
    if ROCK_SLABS.contains(&s) {
        rock.kind(x, y) != CellKind::Water
    } else if FRONT_SLABS.contains(&s) {
        front.kind(x, y) != CellKind::Water
    } else {
        false
    }
}

/// The current: a vector in m/s for every cell of every slab, 0 in solids. x runs along the
/// tank, y down, z from the front glass to the back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Current {
    pub w: usize,
    pub h: usize,
    /// Indexed `(s * h + y) * w + x`.
    pub v: Vec<[f32; 3]>,
}

impl Current {
    /// Still water everywhere.
    pub fn still(w: usize, h: usize) -> Current {
        Current { w, h, v: vec![[0.0; 3]; SLABS * w * h] }
    }

    pub fn at(&self, s: usize, x: usize, y: usize) -> [f32; 3] {
        self.v[(s * self.h + y) * self.w + x]
    }

    pub fn speed(&self, s: usize, x: usize, y: usize) -> f32 {
        let [a, b, c] = self.at(s, x, y);
        (a * a + b * b + c * c).sqrt()
    }

    /// Mean speed over the given slabs at (x, y), counting a cell in `filled` as still.
    pub fn band_speed(&self, slabs: std::ops::Range<usize>, x: usize, y: usize, filled: Option<&[bool]>) -> f32 {
        if filled.is_some_and(|f| f[y * self.w + x]) {
            return 0.0;
        }
        let n = slabs.len() as f32;
        slabs.map(|s| self.speed(s, x, y)).sum::<f32>() / n
    }

    /// Mean vector over the given slabs at (x, y).
    pub fn band_vector(&self, slabs: std::ops::Range<usize>, x: usize, y: usize) -> [f32; 3] {
        let n = slabs.len() as f32;
        let mut sum = [0.0f32; 3];
        for s in slabs {
            let v = self.at(s, x, y);
            for k in 0..3 {
                sum[k] += v[k] / n;
            }
        }
        sum
    }

    /// The vector at a point given in cells (x, y) and depth share 0..1, of the nearest cell;
    /// a point outside the tank takes the nearest cell inside.
    pub fn at_point(&self, x: f32, y: f32, depth_share: f32) -> [f32; 3] {
        let cx = (x.floor().max(0.0) as usize).min(self.w - 1);
        let cy = (y.floor().max(0.0) as usize).min(self.h - 1);
        self.at(slab_of(depth_share.clamp(0.0, 1.0)), cx, cy)
    }

    /// Whether the field has the shape of a `w` x `h` tank and only finite numbers.
    pub fn fits(&self, w: usize, h: usize) -> bool {
        self.w == w
            && self.h == h
            && self.v.len() == SLABS * w * h
            && self.v.iter().all(|v| v.iter().all(|c| c.is_finite()))
    }
}

/// How much of the push and of the pressure's pull a cell lets through, by how narrow the
/// passage is that it lies in: the shorter of its runs of open cells along and down, within
/// its slab. Source: assumption (a rule of thumb, as the spec's "only narrow cracks stay
/// nearly still"); a passage four cells (24 mm) wide or wider is open water.
fn passage(run: usize) -> f64 {
    match run {
        0 | 1 => 0.02,
        2 => 0.1,
        3 => 0.4,
        _ => 1.0,
    }
}

/// The tank as the solver sees it.
struct Tank {
    w: usize,
    h: usize,
    dz: [f64; SLABS],
    open: Vec<bool>,
    /// `passage` of each open cell, 0 in solids.
    k: Vec<f64>,
}

/// What passes each face, m³/s: `x[i]` from cell i to its right neighbour, `y[i]` to the cell
/// below, `z[i]` to the cell behind. 0 where there is no such face or it is closed.
struct Faces {
    x: Vec<f64>,
    y: Vec<f64>,
    z: Vec<f64>,
}

impl Tank {
    fn new(rock: &Grid, front: &Grid, depth_m: f64) -> Tank {
        let (w, h) = (rock.w, rock.h);
        assert!(front.w == w && front.h == h, "the front grid has the slice's size");
        let n = SLABS * w * h;
        let mut open = vec![false; n];
        for s in 0..SLABS {
            for y in 0..h {
                for x in 0..w {
                    open[(s * h + y) * w + x] = !is_solid(rock, front, s, x, y);
                }
            }
        }
        // the run of open cells through each cell, along and down
        let mut k = vec![0.0; n];
        for s in 0..SLABS {
            let at = |x: usize, y: usize| (s * h + y) * w + x;
            let mut along = vec![0usize; w * h];
            for y in 0..h {
                let mut x = 0;
                while x < w {
                    if !open[at(x, y)] {
                        x += 1;
                        continue;
                    }
                    let start = x;
                    while x < w && open[at(x, y)] {
                        x += 1;
                    }
                    for c in start..x {
                        along[y * w + c] = x - start;
                    }
                }
            }
            for x in 0..w {
                let mut y = 0;
                while y < h {
                    if !open[at(x, y)] {
                        y += 1;
                        continue;
                    }
                    let start = y;
                    while y < h && open[at(x, y)] {
                        y += 1;
                    }
                    for c in start..y {
                        k[at(x, c)] = passage(along[c * w + x].min(y - start));
                    }
                }
            }
        }
        Tank { w, h, dz: slab_thickness_m(depth_m), open, k }
    }

    fn n(&self) -> usize {
        SLABS * self.w * self.h
    }

    /// The conductance of the face between cell `i` and its neighbour `j` in direction `dir`
    /// (0 right, 1 down, 2 behind) in slab `s`: the two cells' passages (their harmonic mean)
    /// times the face's area over the distance between the centres; 0 for a closed face.
    fn conductance(&self, i: usize, j: usize, s: usize, dir: usize) -> f64 {
        if !self.open[i] || !self.open[j] {
            return 0.0;
        }
        let k = 2.0 * self.k[i] * self.k[j] / (self.k[i] + self.k[j]);
        k * match dir {
            // area CELL_M x dz over a distance of CELL_M
            0 | 1 => self.dz[s],
            _ => CELL_M * CELL_M / (0.5 * (self.dz[s] + self.dz[s + 1])),
        }
    }

    /// The area of a face in direction `dir` of slab `s`, m².
    fn area(&self, s: usize, dir: usize) -> f64 {
        match dir {
            0 | 1 => CELL_M * self.dz[s],
            _ => CELL_M * CELL_M,
        }
    }

    /// The three forward neighbours of cell `i`: (index, direction) for right, down, behind.
    fn forward(&self, i: usize) -> [Option<usize>; 3] {
        let (w, h) = (self.w, self.h);
        let (x, y, s) = (i % w, (i / w) % h, i / (w * h));
        [(x + 1 < w).then(|| i + 1), (y + 1 < h).then(|| i + w), (s + 1 < SLABS).then(|| i + w * h)]
    }

    /// The fluxes of the motion with the push `push` (m/s along the tank, per cell) and the
    /// sources `source` (m³/s per cell, summing to 0): `p` is solved by conjugate gradients
    /// with the diagonal as preconditioner. One thread, a fixed order: the same every time.
    fn solve(&self, push: &[f64], source: &[f64]) -> Faces {
        let n = self.n();
        let slab = self.w * self.h;
        // conductances of the forward faces, and what the push alone sends through them
        let mut g = [vec![0.0; n], vec![0.0; n], vec![0.0; n]];
        let mut pushed = vec![0.0; n];
        let mut diag = vec![0.0; n];
        let mut b = source.to_vec();
        for i in 0..n {
            let s = i / slab;
            for (dir, j) in self.forward(i).into_iter().enumerate() {
                let Some(j) = j else { continue };
                let c = self.conductance(i, j, s, dir);
                g[dir][i] = c;
                diag[i] += c;
                diag[j] += c;
                if dir == 0 && c > 0.0 {
                    // the push through the face to the right: the passage of the face times the
                    // mean push of its two cells times its area
                    let k = 2.0 * self.k[i] * self.k[j] / (self.k[i] + self.k[j]);
                    let f = k * 0.5 * (push[i] + push[j]) * self.area(s, 0);
                    pushed[i] = f;
                    b[i] -= f;
                    b[j] += f;
                }
            }
        }
        let apply = |p: &[f64], out: &mut [f64]| {
            out.fill(0.0);
            for i in 0..n {
                let s = i / slab;
                let _ = s;
                for (dir, j) in self.forward(i).into_iter().enumerate() {
                    let Some(j) = j else { continue };
                    let c = g[dir][i];
                    if c > 0.0 {
                        let d = c * (p[i] - p[j]);
                        out[i] += d;
                        out[j] -= d;
                    }
                }
            }
        };
        let mut p = vec![0.0; n];
        let norm_b: f64 = b.iter().map(|v| v * v).sum();
        if norm_b > 0.0 {
            let mut r = b.clone();
            let precond = |r: &[f64], z: &mut [f64]| {
                for i in 0..n {
                    z[i] = if diag[i] > 0.0 { r[i] / diag[i] } else { 0.0 };
                }
            };
            let mut z = vec![0.0; n];
            precond(&r, &mut z);
            let mut d = z.clone();
            let mut rz: f64 = r.iter().zip(&z).map(|(a, b)| a * b).sum();
            let mut ad = vec![0.0; n];
            for _ in 0..MAX_ITERATIONS {
                apply(&d, &mut ad);
                let dad: f64 = d.iter().zip(&ad).map(|(a, b)| a * b).sum();
                if dad <= 0.0 {
                    break;
                }
                let alpha = rz / dad;
                for i in 0..n {
                    p[i] += alpha * d[i];
                    r[i] -= alpha * ad[i];
                }
                let rr: f64 = r.iter().map(|v| v * v).sum();
                if rr <= TOLERANCE * TOLERANCE * norm_b {
                    break;
                }
                precond(&r, &mut z);
                let next: f64 = r.iter().zip(&z).map(|(a, b)| a * b).sum();
                let beta = next / rz;
                rz = next;
                for i in 0..n {
                    d[i] = z[i] + beta * d[i];
                }
            }
        }
        let mut faces = Faces { x: vec![0.0; n], y: vec![0.0; n], z: vec![0.0; n] };
        for i in 0..n {
            for (dir, j) in self.forward(i).into_iter().enumerate() {
                let Some(j) = j else { continue };
                let c = g[dir][i];
                if c > 0.0 {
                    let through = c * (p[i] - p[j]) + if dir == 0 { pushed[i] } else { 0.0 };
                    match dir {
                        0 => faces.x[i] = through,
                        1 => faces.y[i] = through,
                        _ => faces.z[i] = through,
                    }
                }
            }
        }
        faces
    }

    /// The cells' vectors from the fluxes: along each axis the mean of the speeds through the
    /// cell's two faces (a wall's face carries none).
    fn vectors(&self, faces: &Faces) -> Vec<[f64; 3]> {
        let n = self.n();
        let (w, h) = (self.w, self.h);
        let slab = w * h;
        let mut v = vec![[0.0; 3]; n];
        for i in 0..n {
            if !self.open[i] {
                continue;
            }
            let (x, y, s) = (i % w, (i / w) % h, i / slab);
            let left = if x > 0 { faces.x[i - 1] } else { 0.0 };
            let up = if y > 0 { faces.y[i - w] } else { 0.0 };
            let before = if s > 0 { faces.z[i - slab] } else { 0.0 };
            v[i] = [
                0.5 * (left + faces.x[i]) / self.area(s, 0),
                0.5 * (up + faces.y[i]) / self.area(s, 1),
                0.5 * (before + faces.z[i]) / self.area(s, 2),
            ];
        }
        v
    }

    /// The mean speed of the water, weighted by the cells' volumes.
    fn mean_speed(&self, v: &[[f64; 3]]) -> f64 {
        let slab = self.w * self.h;
        let (mut sum, mut vol) = (0.0, 0.0);
        for i in 0..self.n() {
            if self.open[i] {
                let dz = self.dz[i / slab];
                sum += dz * (v[i][0] * v[i][0] + v[i][1] * v[i][1] + v[i][2] * v[i][2]).sqrt();
                vol += dz;
            }
        }
        if vol > 0.0 { sum / vol } else { 0.0 }
    }

    /// The wavemaker's push: 1 along the tank in the upper fifth of the rows, in every slab.
    fn wave_push(&self) -> Vec<f64> {
        let rows = (self.h / 5).max(1);
        let mut push = vec![0.0; self.n()];
        for (i, f) in push.iter_mut().enumerate() {
            if self.open[i] && (i / self.w) % self.h < rows {
                *f = 1.0;
            }
        }
        push
    }

    /// The pumps as sources in the last slab, m³/s per unit of strength; none if they do not
    /// sum to nothing or sit outside the tank.
    fn pump_sources(&self, pumps: &[Pump]) -> Vec<f64> {
        let mut source = vec![0.0; self.n()];
        let strength = |p: &Pump| match p.kind {
            crate::flow::PumpKind::Return => 1.0,
            crate::flow::PumpKind::Overflow => -1.0,
            crate::flow::PumpKind::Turbine => 0.0,
        };
        let total: f64 = pumps.iter().map(strength).sum();
        if total.abs() > 1e-12 || pumps.iter().any(|p| p.x >= self.w || p.y >= self.h) {
            return source;
        }
        for p in pumps {
            source[((SLABS - 1) * self.h + p.y) * self.w + p.x] += strength(p);
        }
        source
    }
}

const MAX_ITERATIONS: usize = 200_000;
/// The old model's two mean speeds, m/s, until the fluid solve replaces it.
pub const OLD_RETURN_FLOW: f64 = 0.01;
pub const OLD_MEAN_FLOW: f64 = 0.10;
/// The residual's size against the right-hand side's at which the solve ends.
const TOLERANCE: f64 = 1e-9;

/// The current of a tank whose slice is `rock` and whose front layer is `front`, `depth_m`
/// deep: the return pump's motion scaled to a mean speed of `return_flow` and the wavemaker's
/// to `mean_flow` (m/s, means over the water by volume), added.
pub fn compute_current(
    rock: &Grid,
    front: &Grid,
    depth_m: f64,
    pumps: &[Pump],
    return_flow: f64,
    mean_flow: f64,
) -> Current {
    let tank = Tank::new(rock, front, depth_m);
    let n = tank.n();
    let mut total = vec![[0.0f64; 3]; n];
    let nothing = vec![0.0; n];
    let parts = [
        (tank.solve(&nothing, &tank.pump_sources(pumps)), return_flow),
        (tank.solve(&tank.wave_push(), &nothing), mean_flow),
    ];
    for (faces, wanted) in parts {
        let v = tank.vectors(&faces);
        let mean = tank.mean_speed(&v);
        if mean > 0.0 && wanted > 0.0 {
            let scale = wanted / mean;
            for i in 0..n {
                for k in 0..3 {
                    total[i][k] += scale * v[i][k];
                }
            }
        }
    }
    Current { w: tank.w, h: tank.h, v: total.into_iter().map(|v| [v[0] as f32, v[1] as f32, v[2] as f32]).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::default_pumps;

    fn pumps_of(g: &(Grid, Grid)) -> Vec<Pump> {
        let cfg = crate::config::WorldConfig { length_cells: g.0.w, depth_m: 0.3, seed: 1 };
        default_pumps(&g.0, &g.1, &cfg, &crate::params::Params::default_params().hydro)
    }

    const W: CellKind = CellKind::Water;
    const R: CellKind = CellKind::Rock;
    const S: CellKind = CellKind::Sand;

    /// A slice of `w` x `h` cells with a sand floor of one row and rock where `rock(x, y)`,
    /// and its front grid: the same sand floor, no rock.
    fn tank(w: usize, h: usize, rock: impl Fn(usize, usize) -> bool) -> (Grid, Grid) {
        let mut slice = vec![W; w * h];
        let mut front = vec![W; w * h];
        for x in 0..w {
            slice[(h - 1) * w + x] = S;
            front[(h - 1) * w + x] = S;
        }
        for y in 0..h - 1 {
            for x in 0..w {
                if rock(x, y) {
                    slice[y * w + x] = R;
                }
            }
        }
        (Grid::new(w, h, slice), Grid::new(w, h, front))
    }

    /// A wall of rock across the slice at x 11..=12, from the floor up to row 2, with a hole.
    fn wall(hole: bool) -> (Grid, Grid) {
        tank(24, 12, |x, y| (11..=12).contains(&x) && y >= 2 && !(hole && (7..=10).contains(&y)))
    }

    fn current(g: &(Grid, Grid)) -> Current {
        compute_current(&g.0, &g.1, 0.3, &pumps_of(&g), 0.01, 0.10)
    }

    /// The mean speed of the water by volume, as the scaling takes it.
    fn mean_speed(g: &(Grid, Grid), c: &Current) -> f64 {
        let dz = slab_thickness_m(0.3);
        let (mut sum, mut vol) = (0.0, 0.0);
        for s in 0..SLABS {
            for y in 0..c.h {
                for x in 0..c.w {
                    if !is_solid(&g.0, &g.1, s, x, y) {
                        sum += dz[s] * c.speed(s, x, y) as f64;
                        vol += dz[s];
                    }
                }
            }
        }
        sum / vol
    }

    #[test]
    fn the_slabs_fill_the_depth() {
        let dz = slab_thickness_m(0.5);
        assert!((dz.iter().sum::<f64>() - 0.5).abs() < 1e-12);
        assert!((dz[0] - 0.05).abs() < 1e-12 && (dz[3] - 0.25 / 3.0).abs() < 1e-12 && (dz[7] - 0.05).abs() < 1e-12);
        assert_eq!(
            [slab_of(0.0), slab_of(0.29), slab_of(0.31), slab_of(0.79), slab_of(0.81), slab_of(1.0)],
            [0, 2, 3, 5, 6, 7]
        );
    }

    #[test]
    fn no_water_is_made_or_lost() {
        let g = wall(true);
        let t = Tank::new(&g.0, &g.1, 0.3);
        let nothing = vec![0.0; t.n()];
        for (push, source) in
            [(t.wave_push(), nothing.clone()), (nothing.clone(), t.pump_sources(&pumps_of(&g)))]
        {
            let f = t.solve(&push, &source);
            let largest = f.x.iter().chain(&f.y).chain(&f.z).fold(0.0f64, |m, v| m.max(v.abs()));
            assert!(largest > 0.0, "the water moves");
            let slab = t.w * t.h;
            for i in 0..t.n() {
                let (x, y, s) = (i % t.w, (i / t.w) % t.h, i / slab);
                let mut out = f.x[i] + f.y[i] + f.z[i] - source[i];
                if x > 0 {
                    out -= f.x[i - 1];
                }
                if y > 0 {
                    out -= f.y[i - t.w];
                }
                if s > 0 {
                    out -= f.z[i - slab];
                }
                assert!(out.abs() < 1e-6 * largest, "cell {i}: {out} of {largest}");
            }
        }
    }

    #[test]
    fn nothing_passes_solids_and_no_water_crosses_the_tank_for_good() {
        let g = wall(true);
        let t = Tank::new(&g.0, &g.1, 0.3);
        let f = t.solve(&t.wave_push(), &vec![0.0; t.n()]);
        let slab = t.w * t.h;
        let largest = f.x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        for i in 0..t.n() {
            if !t.open[i] {
                assert!(f.x[i] == 0.0 && f.y[i] == 0.0 && f.z[i] == 0.0, "nothing leaves a solid cell");
                let (x, y, s) = (i % t.w, (i / t.w) % t.h, i / slab);
                assert!(x == 0 || f.x[i - 1] == 0.0, "nothing enters it from the left");
                assert!(y == 0 || f.y[i - t.w] == 0.0, "nor from above");
                assert!(s == 0 || f.z[i - slab] == 0.0, "nor from the front");
            }
        }
        // the tank is closed: what crosses any plane across the tank's length adds up to nothing
        for x in 0..t.w - 1 {
            let through: f64 = (0..SLABS * t.h).map(|sy| f.x[sy * t.w + x]).sum();
            assert!(through.abs() < 1e-6 * largest * (SLABS * t.h) as f64, "plane {x}: {through}");
        }
        // and the cells of rock and sand are still
        let c = current(&g);
        for s in 0..SLABS {
            for y in 0..c.h {
                for x in 0..c.w {
                    if is_solid(&g.0, &g.1, s, x, y) {
                        assert_eq!(c.at(s, x, y), [0.0; 3]);
                    }
                }
            }
        }
    }

    #[test]
    fn a_hole_through_the_rock_carries_water() {
        // the hole is low in the wall, where the roll comes back along the bottom
        let g = wall(true);
        let c = current(&g);
        let mean = mean_speed(&g, &c);
        for y in 8..=9 {
            let v = c.band_vector(ROCK_SLABS, 11, y)[0] as f64;
            assert!(v < -0.2 * mean, "row {y}: {v} along the tank against a mean speed of {mean}");
        }
    }

    #[test]
    fn water_goes_round_the_rock_through_the_front() {
        let g = wall(false);
        let c = current(&g);
        // beside the wall, low down, the rock slabs' water turns into the front slabs on one
        // side of the wall and comes back out of them on the other
        let (before, behind) = (c.at(3, 9, 8)[2], c.at(3, 14, 8)[2]);
        assert!(before * behind < 0.0, "towards the front on one side, back on the other: {before} {behind}");
        // and the front slab carries water along the tank past the wall
        assert!(c.at(2, 11, 8)[0].abs() > 1e-4, "{:?}", c.at(2, 11, 8));
    }

    #[test]
    fn a_narrow_blind_crack_is_nearly_still() {
        // a block of rock with a crack one cell wide, open only at its top
        let g = tank(24, 16, |x, y| (8..=14).contains(&x) && (5..=13).contains(&y) && !(x == 11 && y <= 11));
        let c = current(&g);
        let mean = mean_speed(&g, &c);
        for y in 7..=11 {
            let v = c.band_speed(ROCK_SLABS, 11, y, None) as f64;
            assert!(v < 0.05 * mean, "row {y}: {v} against a mean of {mean}");
        }
    }

    #[test]
    fn the_two_parts_are_scaled() {
        let g = wall(true);
        let pumps = pumps_of(&g);
        let wave = compute_current(&g.0, &g.1, 0.3, &pumps, 0.0, 0.10);
        assert!((mean_speed(&g, &wave) - 0.10).abs() < 0.001, "{}", mean_speed(&g, &wave));
        let pump = compute_current(&g.0, &g.1, 0.3, &pumps, 0.01, 0.0);
        assert!((mean_speed(&g, &pump) - 0.01).abs() < 0.0001, "{}", mean_speed(&g, &pump));
        let still = compute_current(&g.0, &g.1, 0.3, &pumps, 0.0, 0.0);
        assert!(still.v.iter().all(|v| *v == [0.0; 3]));
    }

    #[test]
    fn the_water_rolls() {
        // an empty tank: along the surface one way, back along the bottom the other
        let g = tank(24, 12, |_, _| false);
        let c = compute_current(&g.0, &g.1, 0.3, &[], 0.0, 0.10);
        assert!(c.at(1, 12, 0)[0] > 0.0 && c.at(1, 12, 9)[0] < 0.0, "{:?} {:?}", c.at(1, 12, 0), c.at(1, 12, 9));
        assert!(c.at(1, 22, 5)[1] > 0.0 && c.at(1, 1, 5)[1] < 0.0, "down the far side, up the near one");
    }

    #[test]
    fn it_is_the_same_every_time() {
        let g = wall(true);
        assert!(current(&g) == current(&g));
    }

    #[test]
    fn a_point_takes_its_cells_vector() {
        let g = wall(true);
        let c = current(&g);
        assert_eq!(c.at_point(3.7, 4.2, 0.5), c.at(4, 3, 4));
        assert_eq!(c.at_point(-5.0, 99.0, 2.0), c.at(7, 0, c.h - 1));
        assert!(c.fits(24, 12) && !c.fits(24, 13));
        let filled: Vec<bool> = (0..24 * 12).map(|i| i == 4 * 24 + 3).collect();
        assert_eq!(c.band_speed(ROCK_SLABS, 3, 4, Some(&filled)), 0.0);
        assert!(c.band_speed(ROCK_SLABS, 3, 4, None) > 0.0);
    }

    /// Not a test: times `compute_current` for the reference tank, once, on demand.
    #[test]
    #[ignore]
    fn long_current_of_the_reference_tank_is_timed() {
        let cfg = crate::config::WorldConfig::reference(7);
        let g = crate::layout::generate_layout(&cfg);
        let front = crate::layout::front_bed(&g);
        let started = std::time::Instant::now();
        let c = compute_current(&g, &front, cfg.depth_m, &default_pumps(&g, &front, &cfg, &crate::params::Params::default_params().hydro), 0.01, 0.10);
        println!(
            "compute_current, reference tank {} x {} x {SLABS}: {:.0} ms",
            g.w,
            g.h,
            started.elapsed().as_secs_f64() * 1e3
        );
        assert!(c.fits(g.w, g.h));
        // and the solve has come to its end on the full size: no cell makes or loses water
        let t = Tank::new(&g, &front, cfg.depth_m);
        let f = t.solve(&t.wave_push(), &vec![0.0; t.n()]);
        let largest = f.x.iter().chain(&f.y).chain(&f.z).fold(0.0f64, |m, v| m.max(v.abs()));
        let slab = t.w * t.h;
        let mut worst = 0.0f64;
        for i in 0..t.n() {
            let (x, y, s) = (i % t.w, (i / t.w) % t.h, i / slab);
            let mut out = f.x[i] + f.y[i] + f.z[i];
            out -= if x > 0 { f.x[i - 1] } else { 0.0 };
            out -= if y > 0 { f.y[i - t.w] } else { 0.0 };
            out -= if s > 0 { f.z[i - slab] } else { 0.0 };
            worst = worst.max(out.abs());
        }
        println!("the largest gain or loss of a cell: {:.1e} of the largest flux", worst / largest);
        assert!(worst < 1e-5 * largest);
    }
}
