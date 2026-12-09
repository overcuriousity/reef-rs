//! The pressure solve of the projection: `Σ c_f (p_i − p_j) = rhs_i` over the faces f between
//! each fluid cell i and its neighbours j, by conjugate gradients.

use super::grid::SolveGrid;

/// A coefficient for every face of the grid, by direction: `x[(z·ny + y)·(nx+1) + x]` the face
/// on the left of cell (x, y, z), `y[(z·(ny+1) + y)·nx + x]` the one above it,
/// `z[(z·ny + y)·nx + x]` (z up to nz) the one in front of it. 0 where the face is closed: at a
/// solid, a wall or a face whose flow is fixed.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceCoef {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub z: Vec<f64>,
}

impl FaceCoef {
    /// All faces closed.
    pub fn closed(g: &SolveGrid) -> FaceCoef {
        FaceCoef {
            x: vec![0.0; (g.nx + 1) * g.ny * g.nz],
            y: vec![0.0; g.nx * (g.ny + 1) * g.nz],
            z: vec![0.0; g.nx * g.ny * (g.nz + 1)],
        }
    }

    /// The plain Poisson operator: each face between two fluid cells has its area over the
    /// distance between their centres.
    pub fn geometric(g: &SolveGrid) -> FaceCoef {
        let mut c = FaceCoef::closed(g);
        for z in 0..g.nz {
            for y in 0..g.ny {
                for x in 0..g.nx {
                    let i = g.idx(x, y, z);
                    if g.solid[i] {
                        continue;
                    }
                    if x > 0 && !g.solid[i - 1] {
                        c.x[(z * g.ny + y) * (g.nx + 1) + x] = g.dy * g.dz[z] / g.dx;
                    }
                    if y > 0 && !g.solid[i - g.nx] {
                        c.y[(z * (g.ny + 1) + y) * g.nx + x] = g.dx * g.dz[z] / g.dy;
                    }
                    if z > 0 && !g.solid[i - g.nx * g.ny] {
                        c.z[(z * g.ny + y) * g.nx + x] = g.dx * g.dy / (0.5 * (g.dz[z - 1] + g.dz[z]));
                    }
                }
            }
        }
        c
    }
}

/// `out = A p`.
fn apply(g: &SolveGrid, c: &FaceCoef, p: &[f64], out: &mut [f64]) {
    out.fill(0.0);
    let slab = g.nx * g.ny;
    for z in 0..g.nz {
        for y in 0..g.ny {
            for x in 0..g.nx {
                let i = g.idx(x, y, z);
                if x > 0 {
                    let f = c.x[(z * g.ny + y) * (g.nx + 1) + x];
                    if f > 0.0 {
                        let d = f * (p[i] - p[i - 1]);
                        out[i] += d;
                        out[i - 1] -= d;
                    }
                }
                if y > 0 {
                    let f = c.y[(z * (g.ny + 1) + y) * g.nx + x];
                    if f > 0.0 {
                        let d = f * (p[i] - p[i - g.nx]);
                        out[i] += d;
                        out[i - g.nx] -= d;
                    }
                }
                if z > 0 {
                    let f = c.z[(z * g.ny + y) * g.nx + x];
                    if f > 0.0 {
                        let d = f * (p[i] - p[i - slab]);
                        out[i] += d;
                        out[i - slab] -= d;
                    }
                }
            }
        }
    }
}

/// The connected groups of cells over open faces: a label per cell (`u32::MAX` for a cell no
/// open face touches) and the number of groups.
pub fn components(g: &SolveGrid, c: &FaceCoef) -> (Vec<u32>, usize) {
    let n = g.n();
    let slab = g.nx * g.ny;
    let mut label = vec![u32::MAX; n];
    let mut count = 0usize;
    let mut stack = Vec::new();
    for start in 0..n {
        if label[start] != u32::MAX || g.solid[start] {
            continue;
        }
        label[start] = count as u32;
        stack.push(start);
        let mut size = 0;
        while let Some(i) = stack.pop() {
            size += 1;
            let (x, y, z) = (i % g.nx, (i / g.nx) % g.ny, i / slab);
            let mut visit = |j: usize, f: f64| {
                if f > 0.0 && label[j] == u32::MAX {
                    label[j] = count as u32;
                    stack.push(j);
                }
            };
            if x > 0 {
                visit(i - 1, c.x[(z * g.ny + y) * (g.nx + 1) + x]);
            }
            if x + 1 < g.nx {
                visit(i + 1, c.x[(z * g.ny + y) * (g.nx + 1) + x + 1]);
            }
            if y > 0 {
                visit(i - g.nx, c.y[(z * (g.ny + 1) + y) * g.nx + x]);
            }
            if y + 1 < g.ny {
                visit(i + g.nx, c.y[(z * (g.ny + 1) + y + 1) * g.nx + x]);
            }
            if z > 0 {
                visit(i - slab, c.z[(z * g.ny + y) * g.nx + x]);
            }
            if z + 1 < g.nz {
                visit(i + slab, c.z[((z + 1) * g.ny + y) * g.nx + x]);
            }
        }
        if size == 1 {
            // a cell alone: no pressure to solve for
            label[start] = u32::MAX;
        } else {
            count += 1;
        }
    }
    (label, count)
}

/// Removes each group's mean from `v` (over the group's cells) and sets cells outside any group
/// to 0.
pub fn remove_means(label: &[u32], groups: usize, v: &mut [f64]) {
    let mut sum = vec![0.0; groups];
    let mut cnt = vec![0usize; groups];
    for (i, &l) in label.iter().enumerate() {
        if l != u32::MAX {
            sum[l as usize] += v[i];
            cnt[l as usize] += 1;
        }
    }
    for (i, &l) in label.iter().enumerate() {
        if l == u32::MAX {
            v[i] = 0.0;
        } else {
            v[i] -= sum[l as usize] / cnt[l as usize] as f64;
        }
    }
}

/// Solves `A p = rhs` for the fluid cells, starting from `p`: conjugate gradients with a
/// modified incomplete Cholesky preconditioner, until the residual is `tol` of the
/// right-hand side's size or `max_iter` iterations. Each connected group of cells has its
/// right-hand side's mean taken out (what cannot be balanced within a group is no pressure)
/// and its pressure's mean held at 0; cells outside any group and solids keep 0. One thread,
/// a fixed order: the same every time. Returns the iterations and the relative residual.
pub fn solve_pressure(
    g: &SolveGrid,
    c: &FaceCoef,
    rhs: &[f64],
    p: &mut [f64],
    tol: f64,
    max_iter: usize,
) -> (usize, f64) {
    let (label, groups) = components(g, c);
    solve_pressure_in(g, c, &label, groups, rhs, p, tol, max_iter)
}

/// `solve_pressure` with the groups already worked out (`components`).
#[allow(clippy::too_many_arguments)]
pub fn solve_pressure_in(
    g: &SolveGrid,
    c: &FaceCoef,
    label: &[u32],
    groups: usize,
    rhs: &[f64],
    p: &mut [f64],
    tol: f64,
    max_iter: usize,
) -> (usize, f64) {
    let n = g.n();
    let mut b = rhs.to_vec();
    remove_means(label, groups, &mut b);
    remove_means(label, groups, p);
    let mut diag = vec![0.0; n];
    {
        // the diagonal: the sum of each cell's face coefficients
        let slab = g.nx * g.ny;
        for z in 0..g.nz {
            for y in 0..g.ny {
                for x in 0..g.nx {
                    let i = g.idx(x, y, z);
                    let f = c.x[(z * g.ny + y) * (g.nx + 1) + x];
                    if x > 0 && f > 0.0 {
                        diag[i] += f;
                        diag[i - 1] += f;
                    }
                    let f = c.y[(z * (g.ny + 1) + y) * g.nx + x];
                    if y > 0 && f > 0.0 {
                        diag[i] += f;
                        diag[i - g.nx] += f;
                    }
                    let f = c.z[(z * g.ny + y) * g.nx + x];
                    if z > 0 && f > 0.0 {
                        diag[i] += f;
                        diag[i - slab] += f;
                    }
                }
            }
        }
    }
    let bb: f64 = b.iter().map(|v| v * v).sum();
    let mut r = vec![0.0; n];
    apply(g, c, p, &mut r);
    for i in 0..n {
        r[i] = if label[i] == u32::MAX { 0.0 } else { b[i] - r[i] };
    }
    let mut rr: f64 = r.iter().map(|v| v * v).sum();
    let scale = if bb > 0.0 { bb } else { 1.0 };
    if rr <= tol * tol * scale || bb == 0.0 && rr == 0.0 {
        return (0, (rr / scale).sqrt());
    }
    // The preconditioner: modified incomplete Cholesky, MIC(0) (Bridson 2015, Fluid
    // Simulation for Computer Graphics, ch. 5): the coupling of each cell to the next along
    // each axis, and the factor's inverse diagonal.
    let slab = g.nx * g.ny;
    let mut ax = vec![0.0; n];
    let mut ay = vec![0.0; n];
    let mut az = vec![0.0; n];
    for z in 0..g.nz {
        for y in 0..g.ny {
            for x in 0..g.nx {
                let i = g.idx(x, y, z);
                if x + 1 < g.nx {
                    ax[i] = c.x[(z * g.ny + y) * (g.nx + 1) + x + 1].max(0.0);
                }
                if y + 1 < g.ny {
                    ay[i] = c.y[(z * (g.ny + 1) + y + 1) * g.nx + x].max(0.0);
                }
                if z + 1 < g.nz {
                    az[i] = c.z[((z + 1) * g.ny + y) * g.nx + x].max(0.0);
                }
            }
        }
    }
    const TAU: f64 = 0.97;
    const SIGMA: f64 = 0.25;
    let mut inv = vec![0.0; n];
    for i in 0..n {
        if diag[i] <= 0.0 || label[i] == u32::MAX {
            continue;
        }
        let mut e = diag[i];
        let (x, y, z) = (i % g.nx, (i / g.nx) % g.ny, i / slab);
        if x > 0 {
            let j = i - 1;
            let a = ax[j] * inv[j];
            e -= a * a + TAU * ax[j] * (ay[j] + az[j]) * inv[j] * inv[j];
        }
        if y > 0 {
            let j = i - g.nx;
            let a = ay[j] * inv[j];
            e -= a * a + TAU * ay[j] * (ax[j] + az[j]) * inv[j] * inv[j];
        }
        if z > 0 {
            let j = i - slab;
            let a = az[j] * inv[j];
            e -= a * a + TAU * az[j] * (ax[j] + ay[j]) * inv[j] * inv[j];
        }
        if e < SIGMA * diag[i] {
            e = diag[i];
        }
        inv[i] = 1.0 / e.sqrt();
    }
    let mut q = vec![0.0; n];
    let mut precond = |r: &[f64], zv: &mut [f64]| {
        // L q = r, forward
        for i in 0..n {
            if inv[i] == 0.0 {
                q[i] = 0.0;
                continue;
            }
            let (x, y, z) = (i % g.nx, (i / g.nx) % g.ny, i / slab);
            let mut t = r[i];
            if x > 0 {
                t += ax[i - 1] * inv[i - 1] * q[i - 1];
            }
            if y > 0 {
                t += ay[i - g.nx] * inv[i - g.nx] * q[i - g.nx];
            }
            if z > 0 {
                t += az[i - slab] * inv[i - slab] * q[i - slab];
            }
            q[i] = t * inv[i];
        }
        // L^T z = q, backward
        for i in (0..n).rev() {
            if inv[i] == 0.0 {
                zv[i] = 0.0;
                continue;
            }
            let (x, y, z) = (i % g.nx, (i / g.nx) % g.ny, i / slab);
            let mut t = q[i];
            if x + 1 < g.nx {
                t += ax[i] * inv[i] * zv[i + 1];
            }
            if y + 1 < g.ny {
                t += ay[i] * inv[i] * zv[i + g.nx];
            }
            if z + 1 < g.nz {
                t += az[i] * inv[i] * zv[i + slab];
            }
            zv[i] = t * inv[i];
        }
    };
    let mut zv = vec![0.0; n];
    precond(&r, &mut zv);
    let mut d = zv.clone();
    let mut rz: f64 = r.iter().zip(&zv).map(|(a, b)| a * b).sum();
    let mut ad = vec![0.0; n];
    let mut it = 0;
    while it < max_iter {
        it += 1;
        apply(g, c, &d, &mut ad);
        let dad: f64 = d.iter().zip(&ad).map(|(a, b)| a * b).sum();
        if dad <= 0.0 {
            break;
        }
        let alpha = rz / dad;
        for i in 0..n {
            p[i] += alpha * d[i];
            r[i] -= alpha * ad[i];
        }
        rr = r.iter().map(|v| v * v).sum();
        if rr <= tol * tol * scale {
            break;
        }
        precond(&r, &mut zv);
        let next: f64 = r.iter().zip(&zv).map(|(a, b)| a * b).sum();
        let beta = next / rz;
        rz = next;
        for i in 0..n {
            d[i] = zv[i] + beta * d[i];
        }
    }
    remove_means(label, groups, p);
    (it, (rr / scale).sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::CELL_M;
    use crate::grid::{CellKind, Grid};
    use crate::hydro::grid::{FlowInput, build};
    use crate::params::Params;

    /// A box of 6 x 5 cells and 2 + 1 + 1 depth cells, one rock cell in the middle.
    fn tiny() -> SolveGrid {
        let (w, h) = (6, 5);
        let mut rock = vec![CellKind::Water; w * h];
        rock[2 * w + 3] = CellKind::Rock;
        let mut p = Params::default_params().hydro;
        p.cell_merge = 1;
        p.depth_cells = [2, 1, 1];
        build(
            &FlowInput {
                rock: Grid::new(w, h, rock),
                front: Grid::new(w, h, vec![CellKind::Water; w * h]),
                depth_m: 0.3,
                height_m: h as f64 * CELL_M,
                corals: Vec::new(),
                pumps: Vec::new(),
            },
            &p,
        )
    }

    /// `A p` by the definition, face by face.
    fn apply_slow(g: &SolveGrid, c: &FaceCoef, p: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; g.n()];
        for z in 0..g.nz {
            for y in 0..g.ny {
                for x in 0..g.nx {
                    let i = g.idx(x, y, z);
                    if x > 0 {
                        let f = c.x[(z * g.ny + y) * (g.nx + 1) + x];
                        out[i] += f * (p[i] - p[i - 1]);
                        out[i - 1] += f * (p[i - 1] - p[i]);
                    }
                    if y > 0 {
                        let f = c.y[(z * (g.ny + 1) + y) * g.nx + x];
                        out[i] += f * (p[i] - p[i - g.nx]);
                        out[i - g.nx] += f * (p[i - g.nx] - p[i]);
                    }
                    if z > 0 {
                        let j = i - g.nx * g.ny;
                        let f = c.z[(z * g.ny + y) * g.nx + x];
                        out[i] += f * (p[i] - p[j]);
                        out[j] += f * (p[j] - p[i]);
                    }
                }
            }
        }
        out
    }

    /// A chosen pressure with zero mean over the fluid cells, 0 in solids.
    fn chosen(g: &SolveGrid) -> Vec<f64> {
        let mut p: Vec<f64> =
            (0..g.n()).map(|i| if g.solid[i] { 0.0 } else { ((i * 7919) % 101) as f64 / 50.0 - 1.0 }).collect();
        let fluid = g.solid.iter().filter(|s| !**s).count() as f64;
        let mean = p.iter().sum::<f64>() / fluid;
        for i in 0..g.n() {
            if !g.solid[i] {
                p[i] -= mean;
            }
        }
        p
    }

    #[test]
    fn a_known_pressure_is_found() {
        let g = tiny();
        assert!(g.solid.iter().any(|s| *s), "the rock is in the rock layer");
        let c = FaceCoef::geometric(&g);
        let want = chosen(&g);
        let rhs = apply_slow(&g, &c, &want);
        let mut got = vec![0.0; g.n()];
        let (_, residual) = solve_pressure(&g, &c, &rhs, &mut got, 1e-13, 10_000);
        assert!(residual < 1e-12, "{residual}");
        let err = want.iter().zip(&got).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        assert!(err < 1e-8, "{err}");
    }

    #[test]
    fn solids_take_no_pressure() {
        let g = tiny();
        let c = FaceCoef::geometric(&g);
        // faces of solid cells are closed
        for z in 0..g.nz {
            let i = g.idx(3, 2, z);
            if g.solid[i] {
                assert_eq!(c.x[(z * g.ny + 2) * (g.nx + 1) + 3], 0.0);
                assert_eq!(c.x[(z * g.ny + 2) * (g.nx + 1) + 4], 0.0);
            }
        }
        let mut rhs = vec![0.0; g.n()];
        rhs[0] = 1.0;
        rhs[g.n() - 1] = -1.0;
        let mut p = vec![0.0; g.n()];
        solve_pressure(&g, &c, &rhs, &mut p, 1e-12, 10_000);
        for i in 0..g.n() {
            if g.solid[i] {
                assert_eq!(p[i], 0.0);
            }
        }
        assert!(p[0] > p[g.n() - 1]);
    }

    #[test]
    fn the_same_rhs_gives_the_same_bits() {
        let g = tiny();
        let c = FaceCoef::geometric(&g);
        let rhs = apply_slow(&g, &c, &chosen(&g));
        let (mut a, mut b) = (vec![0.0; g.n()], vec![0.0; g.n()]);
        solve_pressure(&g, &c, &rhs, &mut a, 1e-10, 10_000);
        solve_pressure(&g, &c, &rhs, &mut b, 1e-10, 10_000);
        assert!(a == b);
    }

    #[test]
    fn a_right_hand_side_a_group_cannot_balance_is_taken_out() {
        let g = tiny();
        let c = FaceCoef::geometric(&g);
        let mut want = chosen(&g);
        let rhs: Vec<f64> = apply_slow(&g, &c, &want).iter().enumerate().map(|(i, v)| if g.solid[i] { 0.0 } else { v + 0.25 }).collect();
        let mut got = vec![0.0; g.n()];
        solve_pressure(&g, &c, &rhs, &mut got, 1e-13, 10_000);
        want.iter_mut().zip(&got).for_each(|(a, b)| *a -= b);
        assert!(want.iter().all(|e| e.abs() < 1e-8));
    }
}
