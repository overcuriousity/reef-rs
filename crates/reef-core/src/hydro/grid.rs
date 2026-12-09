//! The grid of the fluid solve, built from the world each time it is solved.

use crate::config::{CELL_M, FRONT_SHARE, Layer, ROCK_SHARE};
use crate::flow::Pump;
use crate::grid::{CellKind, Grid};
use crate::params::Hydro;

/// The part of a coral colony that stands in one environment cell: the share of the cell's
/// four fine cells it takes, and the span of the tank's depth it takes there.
#[derive(Clone, Debug, PartialEq)]
pub struct CoralBlock {
    pub layer: Layer,
    pub ex: usize,
    pub ey: usize,
    /// Fine cells taken, of 4.
    pub share: f64,
    /// Shares of the tank's depth, 0 at the front glass.
    pub depth_from: f64,
    pub depth_to: f64,
}

/// Everything the solve needs, taken from the world: the solve is a pure function of it.
#[derive(Clone, Debug, PartialEq)]
pub struct FlowInput {
    pub rock: Grid,
    pub front: Grid,
    pub depth_m: f64,
    pub height_m: f64,
    pub corals: Vec<CoralBlock>,
    pub pumps: Vec<Pump>,
}

/// Which layer a cell of the solve's depth lies in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer3 {
    Front,
    Rock,
    Back,
}

/// The solve's grid: `nx` x `ny` cells of `dx` x `dy` along the tank and down, `nz` cells of
/// `dz[z]` from the front glass to the back.
#[derive(Clone, Debug, PartialEq)]
pub struct SolveGrid {
    pub nx: usize,
    pub ny: usize,
    pub nz: usize,
    /// Environment cells per solve cell along the tank and down.
    pub merge: usize,
    pub dx: f64,
    pub dy: f64,
    pub dz: Vec<f64>,
    /// Where each depth cell starts, as a share of the tank's depth; `z_from[nz]` is 1.
    pub z_from: Vec<f64>,
    pub z_layer: Vec<Layer3>,
    pub solid: Vec<bool>,
    /// The coral drag `c_d · a` of each cell, 1/m.
    pub drag: Vec<f64>,
    /// Distance from each cell's centre to the nearest wall (rock, sand, glass or floor; not
    /// the surface) along the six directions of the grid, m.
    pub wall_dist: Vec<f64>,
}

impl SolveGrid {
    pub fn idx(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.ny + y) * self.nx + x
    }

    pub fn n(&self) -> usize {
        self.nx * self.ny * self.nz
    }

    /// The depth share at the centre of depth cell `z`.
    pub fn z_centre(&self, z: usize) -> f64 {
        0.5 * (self.z_from[z] + self.z_from[z + 1])
    }
}

/// The layer's range of depth shares.
fn layer_span(layer: Layer3) -> (f64, f64) {
    match layer {
        Layer3::Front => (0.0, FRONT_SHARE),
        Layer3::Rock => (FRONT_SHARE, FRONT_SHARE + ROCK_SHARE),
        Layer3::Back => (FRONT_SHARE + ROCK_SHARE, 1.0),
    }
}

/// How many of the rock layer's `n` depth cells a rock cell at `row` fills (rows count down):
/// all of them at the column's bed `bed` (its first sand row) and below, the share
/// `top_share` at the rockscape's highest row `top`, evenly between; rounded to the parity of
/// `n`, so that the cells it fills lie centred about the layer's middle, and at least one.
pub fn rock_depth_cells(n: usize, row: f64, top: f64, bed: f64, top_share: f64) -> usize {
    let up = if bed > top { ((bed - row) / (bed - top)).clamp(0.0, 1.0) } else { 0.0 };
    let share = 1.0 - (1.0 - top_share) * up;
    let odd = n % 2;
    let k = (((share * n as f64) - odd as f64) / 2.0).round().max(0.0) as usize;
    (2 * k + odd).clamp(1, n)
}

/// The solve's grid of `input`.
pub fn build(input: &FlowInput, p: &Hydro) -> SolveGrid {
    let (w, h) = (input.rock.w, input.rock.h);
    assert!(input.front.w == w && input.front.h == h, "the front grid has the slice's size");
    let m = p.cell_merge.max(1);
    let (nx, ny) = (w.div_ceil(m), h.div_ceil(m));
    // the depth cells, uniform within each layer
    let mut dz = Vec::new();
    let mut z_from = vec![0.0];
    let mut z_layer = Vec::new();
    for (layer, cells) in [Layer3::Front, Layer3::Rock, Layer3::Back].into_iter().zip(p.depth_cells) {
        let (from, to) = layer_span(layer);
        for k in 0..cells {
            dz.push((to - from) * input.depth_m / cells as f64);
            z_from.push(if k + 1 == cells { to } else { from + (to - from) * (k + 1) as f64 / cells as f64 });
            z_layer.push(layer);
        }
    }
    let nz = dz.len();
    let mut g = SolveGrid {
        nx,
        ny,
        nz,
        merge: m,
        dx: CELL_M * m as f64,
        dy: CELL_M * m as f64,
        dz,
        z_from,
        z_layer,
        solid: vec![false; nx * ny * nz],
        drag: vec![0.0; nx * ny * nz],
        wall_dist: vec![0.0; nx * ny * nz],
    };
    // solids: a solve cell is solid where more than half of its environment cells are rock or
    // sand of its layer's grid; the back layer is water. Sand fills its layer's whole depth.
    // So does the front layer's rock; the rock layer's rock narrows upward
    // (`rock_depth_cells`), so water passes round the rockscape's top.
    let solid_in = |grid: &Grid, cx: usize, cy: usize| {
        let (mut rock, mut sand, mut all) = (0, 0, 0);
        for y in cy * m..((cy + 1) * m).min(h) {
            for x in cx * m..((cx + 1) * m).min(w) {
                all += 1;
                match grid.kind(x, y) {
                    CellKind::Rock => rock += 1,
                    CellKind::Sand => sand += 1,
                    CellKind::Water => {}
                }
            }
        }
        (2 * (rock + sand) > all, rock > sand)
    };
    let rock_z: Vec<usize> = (0..nz).filter(|&z| g.z_layer[z] == Layer3::Rock).collect();
    let top = (0..h).find(|&y| (0..w).any(|x| input.rock.kind(x, y) == CellKind::Rock));
    for cy in 0..ny {
        for cx in 0..nx {
            let (rock, mostly_rock) = solid_in(&input.rock, cx, cy);
            let (front, _) = solid_in(&input.front, cx, cy);
            let band = match (rock && mostly_rock, top) {
                (true, Some(top)) => {
                    let ex = (cx * m).min(w - 1);
                    let bed = (0..h).find(|&y| input.rock.kind(ex, y) == CellKind::Sand).unwrap_or(h);
                    let row = (cy * m) as f64 + 0.5 * (m as f64 - 1.0);
                    let n = rock_depth_cells(rock_z.len(), row, top as f64, bed as f64, p.rock_top_share);
                    let from = (rock_z.len() - n) / 2;
                    from..from + n
                }
                _ => 0..rock_z.len(),
            };
            for z in 0..nz {
                let i = g.idx(cx, cy, z);
                g.solid[i] = match g.z_layer[z] {
                    Layer3::Rock => rock && band.contains(&(z - rock_z[0])),
                    Layer3::Front => front,
                    Layer3::Back => false,
                };
            }
        }
    }
    // corals: their drag over the depth cells whose centres lie in the colony's span, within
    // its layer; a span narrower than every centre slows the cell its middle is in
    let full = p.coral_cd * p.coral_frontal_per_m;
    let per_cell = 1.0 / (m * m) as f64;
    for b in &input.corals {
        let layer = match b.layer {
            Layer::Rock => Layer3::Rock,
            Layer::Front => Layer3::Front,
        };
        let (lo, hi) = layer_span(layer);
        let (from, to) = (b.depth_from.max(lo), b.depth_to.min(hi));
        if from > to || b.ex >= w || b.ey >= h {
            continue;
        }
        let (cx, cy) = (b.ex / m, b.ey / m);
        let mut zs: Vec<usize> =
            (0..nz).filter(|&z| g.z_layer[z] == layer && (from..=to).contains(&g.z_centre(z))).collect();
        if zs.is_empty() {
            let mid = 0.5 * (from + to);
            if let Some(z) = (0..nz).find(|&z| g.z_layer[z] == layer && mid >= g.z_from[z] && mid <= g.z_from[z + 1]) {
                zs.push(z);
            }
        }
        for z in zs {
            let i = g.idx(cx, cy, z);
            if !g.solid[i] {
                g.drag[i] += full * b.share * per_cell;
            }
        }
    }
    g.wall_dist = wall_distance(&g);
    g
}

/// The distance from each fluid cell's centre to the nearest wall along the six directions of
/// the grid: solids, the glass and the floor; the surface (above row 0) is no wall. 0 in solids.
fn wall_distance(g: &SolveGrid) -> Vec<f64> {
    let n = g.n();
    let mut d = vec![f64::INFINITY; n];
    // along x, both ways
    for z in 0..g.nz {
        for y in 0..g.ny {
            let mut run = 0.0;
            for x in 0..g.nx {
                let i = g.idx(x, y, z);
                if g.solid[i] {
                    run = 0.0;
                    continue;
                }
                run = if x == 0 || g.solid[i - 1] { 0.5 * g.dx } else { run + g.dx };
                d[i] = d[i].min(run);
            }
            for x in (0..g.nx).rev() {
                let i = g.idx(x, y, z);
                if g.solid[i] {
                    continue;
                }
                run = if x + 1 == g.nx || g.solid[i + 1] { 0.5 * g.dx } else { run + g.dx };
                d[i] = d[i].min(run);
            }
        }
    }
    // down: to the floor and to solids below; up: to solids above (an overhang), not the surface
    for z in 0..g.nz {
        for x in 0..g.nx {
            let mut run = f64::INFINITY;
            for y in 0..g.ny {
                let i = g.idx(x, y, z);
                if g.solid[i] {
                    run = f64::INFINITY;
                    continue;
                }
                run = if y > 0 && g.solid[g.idx(x, y - 1, z)] { 0.5 * g.dy } else { run + g.dy };
                d[i] = d[i].min(run);
            }
            let mut run = 0.0;
            for y in (0..g.ny).rev() {
                let i = g.idx(x, y, z);
                if g.solid[i] {
                    continue;
                }
                run = if y + 1 == g.ny || g.solid[g.idx(x, y + 1, z)] { 0.5 * g.dy } else { run + g.dy };
                d[i] = d[i].min(run);
            }
        }
    }
    // through the depth, both ways, with the depth cells' own sizes
    for y in 0..g.ny {
        for x in 0..g.nx {
            let mut run = 0.0;
            for z in 0..g.nz {
                let i = g.idx(x, y, z);
                if g.solid[i] {
                    continue;
                }
                run = if z == 0 || g.solid[g.idx(x, y, z - 1)] {
                    0.5 * g.dz[z]
                } else {
                    run + 0.5 * (g.dz[z - 1] + g.dz[z])
                };
                d[i] = d[i].min(run);
            }
            for z in (0..g.nz).rev() {
                let i = g.idx(x, y, z);
                if g.solid[i] {
                    continue;
                }
                run = if z + 1 == g.nz || g.solid[g.idx(x, y, z + 1)] {
                    0.5 * g.dz[z]
                } else {
                    run + 0.5 * (g.dz[z] + g.dz[z + 1])
                };
                d[i] = d[i].min(run);
            }
        }
    }
    for i in 0..n {
        if g.solid[i] {
            d[i] = 0.0;
        }
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::BACK_SHARE;
    use crate::params::Params;

    const W: CellKind = CellKind::Water;
    const R: CellKind = CellKind::Rock;
    const S: CellKind = CellKind::Sand;

    fn hydro() -> Hydro {
        let mut p = Params::default_params().hydro;
        p.cell_merge = 1;
        p.depth_cells = [3, 4, 2];
        p
    }

    /// A slice of 8 x 6 cells: a sand floor, a rock at (3, 3); the front grid has the floor.
    fn input() -> FlowInput {
        let (w, h) = (8, 6);
        let mut rock = vec![W; w * h];
        let mut front = vec![W; w * h];
        for x in 0..w {
            rock[(h - 1) * w + x] = S;
            front[(h - 1) * w + x] = S;
        }
        rock[3 * w + 3] = R;
        FlowInput {
            rock: Grid::new(w, h, rock),
            front: Grid::new(w, h, front),
            depth_m: 0.3,
            height_m: h as f64 * CELL_M,
            corals: Vec::new(),
            pumps: Vec::new(),
        }
    }

    #[test]
    fn the_depth_cells_fill_the_layers() {
        let g = build(&input(), &hydro());
        assert_eq!((g.nx, g.ny, g.nz), (8, 6, 9));
        assert!((g.dz.iter().sum::<f64>() - 0.3).abs() < 1e-12);
        let sum = |l: Layer3| (0..g.nz).filter(|&z| g.z_layer[z] == l).map(|z| g.dz[z]).sum::<f64>();
        assert!((sum(Layer3::Front) - FRONT_SHARE * 0.3).abs() < 1e-12);
        assert!((sum(Layer3::Rock) - ROCK_SHARE * 0.3).abs() < 1e-12);
        assert!((sum(Layer3::Back) - BACK_SHARE * 0.3).abs() < 1e-12);
        assert_eq!(g.z_layer[0], Layer3::Front);
        assert_eq!(g.z_layer[3], Layer3::Rock);
        assert_eq!(g.z_layer[8], Layer3::Back);
        assert!((g.z_from[9] - 1.0).abs() < 1e-12);
    }

    #[test]
    fn rock_is_solid_in_the_rock_layer_only_and_sand_through_all_of_it() {
        let mut p = hydro();
        p.rock_top_share = 1.0;
        let g = build(&input(), &p);
        for z in 0..g.nz {
            let rock_here = g.solid[g.idx(3, 3, z)];
            assert_eq!(rock_here, g.z_layer[z] == Layer3::Rock, "z {z}");
            // the front sand is solid in the front cells, the slice's sand in the rock cells
            assert_eq!(g.solid[g.idx(0, 5, z)], g.z_layer[z] != Layer3::Back, "z {z}");
            assert!(!g.solid[g.idx(0, 0, z)]);
        }
    }

    /// A column of rock from row 2 down to the sand at row 11 of 12, at x = 3.
    fn tower() -> FlowInput {
        let (w, h) = (8, 12);
        let mut rock = vec![W; w * h];
        for x in 0..w {
            rock[(h - 1) * w + x] = S;
        }
        for y in 2..h - 1 {
            rock[y * w + 3] = R;
        }
        FlowInput {
            rock: Grid::new(w, h, rock),
            front: Grid::new(w, h, vec![W; w * h]),
            depth_m: 0.3,
            height_m: h as f64 * CELL_M,
            corals: Vec::new(),
            pumps: Vec::new(),
        }
    }

    #[test]
    fn rock_narrows_upward_about_the_rock_layers_middle() {
        let mut p = hydro();
        p.depth_cells = [3, 12, 2];
        p.rock_top_share = 0.25;
        let g = build(&tower(), &p);
        let rock_z: Vec<usize> = (0..g.nz).filter(|&z| g.z_layer[z] == Layer3::Rock).collect();
        let solid_at =
            |y: usize| -> Vec<usize> { rock_z.iter().copied().filter(|&z| g.solid[g.idx(3, y, z)]).collect() };
        // at the highest row a quarter of 12 cells, 3, held to 12's parity: 4, about the middle
        assert_eq!(solid_at(2), rock_z[4..8].to_vec());
        // just above the bed nearly all of it, and narrower the higher
        let widths: Vec<usize> = (2..11).map(|y| solid_at(y).len()).collect();
        assert!(widths.windows(2).all(|p| p[0] <= p[1]), "{widths:?}");
        assert!(widths[8] >= 10, "{widths:?}");
        // every band is centred on the middle of the rock layer, where the page draws it
        for y in 2..11 {
            let s = solid_at(y);
            let mid = 0.5 * (g.z_from[s[0]] + g.z_from[*s.last().unwrap() + 1]);
            assert!((mid - crate::config::DRAW_DEPTH[0]).abs() < 1e-9, "row {y}: {mid}");
        }
        // the sand stays solid through the rock layer's whole depth
        assert!(rock_z.iter().all(|&z| g.solid[g.idx(0, 11, z)]));
    }

    #[test]
    fn a_coral_slows_only_its_own_depth() {
        let mut inp = input();
        inp.corals.push(CoralBlock { layer: Layer::Rock, ex: 5, ey: 2, share: 1.0, depth_from: 0.45, depth_to: 0.55 });
        let p = hydro();
        let g = build(&inp, &p);
        let full = p.coral_cd * p.coral_frontal_per_m;
        let mut slowed = 0;
        for z in 0..g.nz {
            let c = g.z_centre(z);
            let d = g.drag[g.idx(5, 2, z)];
            if g.z_layer[z] == Layer3::Rock && (0.45..=0.55).contains(&c) {
                assert!((d - full).abs() < 1e-12, "z {z}: {d}");
                slowed += 1;
            } else {
                assert_eq!(d, 0.0, "z {z}");
            }
        }
        assert_eq!(slowed, 1, "the rock layer's 4 cells are an eighth of the depth each: one centre (0.4875) in the span");
        // nothing anywhere else
        assert_eq!(g.drag.iter().filter(|d| **d > 0.0).count(), 1);
    }

    #[test]
    fn a_thin_coral_slows_the_cell_its_middle_is_in() {
        let mut inp = input();
        inp.corals.push(CoralBlock { layer: Layer::Front, ex: 1, ey: 1, share: 0.5, depth_from: 0.01, depth_to: 0.02 });
        let p = hydro();
        let g = build(&inp, &p);
        assert!((g.drag[g.idx(1, 1, 0)] - 0.5 * p.coral_cd * p.coral_frontal_per_m).abs() < 1e-12);
        assert_eq!(g.drag.iter().filter(|d| **d > 0.0).count(), 1);
    }

    #[test]
    fn a_coral_wider_than_its_layer_stays_in_it() {
        let mut inp = input();
        inp.corals.push(CoralBlock { layer: Layer::Rock, ex: 5, ey: 2, share: 1.0, depth_from: 0.0, depth_to: 1.0 });
        let g = build(&inp, &hydro());
        for z in 0..g.nz {
            assert_eq!(g.drag[g.idx(5, 2, z)] > 0.0, g.z_layer[z] == Layer3::Rock, "z {z}");
        }
    }

    #[test]
    fn wall_distance_is_to_the_nearest_solid_or_glass() {
        let g = build(&input(), &hydro());
        let dy = CELL_M;
        // a back cell just above the floor: half a cell (the back layer has no sand: the floor)
        let z = g.nz - 1;
        assert!((g.wall_dist[g.idx(4, 5, z)] - (dy / 2.0).min(g.dz[z] / 2.0)).abs() < 1e-12);
        // a rock-layer cell just above the sand: half a cell
        assert!((g.wall_dist[g.idx(6, 4, 5)] - dy / 2.0).abs() < 1e-12);
        // the surface is no wall: a cell in the top row in the middle of the tank, middle of
        // the depth, is as far from walls as the glass and the rock let it be
        let mid = g.wall_dist[g.idx(5, 0, 5)];
        assert!(mid > dy / 2.0 + 1e-12, "{mid}");
        // the left glass
        assert!((g.wall_dist[g.idx(0, 1, 5)] - CELL_M / 2.0).abs() < 1e-12);
    }

    #[test]
    fn merged_cells_are_solid_when_most_of_them_is() {
        let mut p = hydro();
        p.cell_merge = 2;
        let g = build(&input(), &p);
        assert_eq!((g.nx, g.ny), (4, 3));
        assert!((g.dx - 2.0 * CELL_M).abs() < 1e-15);
        // rows 4 and 5: one row of sand of two: water
        assert!(!g.solid[g.idx(0, 2, 5)]);
        // the rock at (3, 3) is one of four: water
        assert!(!g.solid[g.idx(1, 1, 5)]);
    }
}
