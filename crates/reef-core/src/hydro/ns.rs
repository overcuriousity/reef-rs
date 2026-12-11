//! The steady flow: the incompressible momentum equation stepped in pseudo time to rest.
//!
//! Staggered (MAC) grid: `u` on the faces between cells along the tank, `v` on those between
//! cells down, `w` on those through the depth. Each pseudo step builds the momentum equation of
//! every open face with first-order upwind advection, the diffusion of a mixing-length eddy
//! viscosity, the coral drag (implicit), yesterday's pressure and a local pseudo time step,
//! sweeps it with Gauss-Seidel, and corrects velocity and pressure so that no water is made or
//! lost (SIMPLEC). Walls (rock, sand, glass, floor) do not let the water slip; the surface is a
//! lid it slides under. The pumps' jets are faces of fixed velocity; the return also brings
//! water into the cells behind its nozzle and the overflow takes it out.

use super::grid::SolveGrid;
use super::pressure::{FaceCoef, components, solve_pressure_in};
use crate::flow::{Pump, PumpKind};
use crate::params::Hydro;

/// Velocities on the faces, m/s: `u` ((nx+1)·ny·nz), `v` (nx·(ny+1)·nz), `w` (nx·ny·(nz+1)),
/// indexed as `FaceCoef`; and the kinematic pressure of each cell, m²/s², which a warm start
/// takes up.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub u: Vec<f64>,
    pub v: Vec<f64>,
    pub w: Vec<f64>,
    pub p: Vec<f64>,
}

impl Field {
    pub fn zero(g: &SolveGrid) -> Field {
        Field {
            u: vec![0.0; (g.nx + 1) * g.ny * g.nz],
            v: vec![0.0; g.nx * (g.ny + 1) * g.nz],
            w: vec![0.0; g.nx * g.ny * (g.nz + 1)],
            p: vec![0.0; g.n()],
        }
    }

    fn comp(&self, c: usize) -> &Vec<f64> {
        match c {
            0 => &self.u,
            1 => &self.v,
            _ => &self.w,
        }
    }

    fn comp_mut(&mut self, c: usize) -> &mut Vec<f64> {
        match c {
            0 => &mut self.u,
            1 => &mut self.v,
            _ => &mut self.w,
        }
    }

    /// The velocity at each cell's centre: along each axis the mean of its two faces. 0 in
    /// solids.
    pub fn centred(&self, g: &SolveGrid) -> Vec<[f64; 3]> {
        let mut out = vec![[0.0; 3]; g.n()];
        for z in 0..g.nz {
            for y in 0..g.ny {
                for x in 0..g.nx {
                    let i = g.idx(x, y, z);
                    if g.solid[i] {
                        continue;
                    }
                    out[i] = [
                        0.5 * (self.u[fi(g, 0, [x, y, z])] + self.u[fi(g, 0, [x + 1, y, z])]),
                        0.5 * (self.v[fi(g, 1, [x, y, z])] + self.v[fi(g, 1, [x, y + 1, z])]),
                        0.5 * (self.w[fi(g, 2, [x, y, z])] + self.w[fi(g, 2, [x, y, z + 1])]),
                    ];
                }
            }
        }
        out
    }
}

/// How a solve ended.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Report {
    pub iterations: usize,
    pub converged: bool,
    /// The largest change of a face velocity in the last pseudo step, as a share of the fastest
    /// jet.
    pub residual: f64,
}

/// The pseudo time step's Courant number: implicit steps may take more than one cell.
const CFL: f64 = 3.0;
/// The slowest speed the local pseudo time step is sized for, as a share of the fastest jet.
const SLOW_FLOOR: f64 = 0.05;
/// Gauss-Seidel sweeps of the momentum equation per pseudo step (forward and back count two).
const SWEEPS: usize = 2;
/// The pressure correction within the pseudo steps is solved loosely...
const STEP_P_TOL: f64 = 5.0e-2;
const STEP_P_ITER: usize = 20;
/// ...and the last one tightly, so that no cell makes or loses water.
const FINAL_P_TOL: f64 = 1.0e-11;
const FINAL_P_ITER: usize = 50_000;
/// Share of the new eddy viscosity taken in each pseudo step.
const NU_RELAX: f64 = 0.5;

const CLOSED: u8 = 0;
const OPEN: u8 = 1;
const FIXED: u8 = 2;

/// Size of the faces of component `c` along each axis.
fn dims(g: &SolveGrid, c: usize) -> [usize; 3] {
    let mut d = [g.nx, g.ny, g.nz];
    d[c] += 1;
    d
}

/// Index of the face of component `c` at `t` (face coordinates).
fn fi(g: &SolveGrid, c: usize, t: [usize; 3]) -> usize {
    let d = dims(g, c);
    (t[2] * d[1] + t[1]) * d[0] + t[0]
}

/// A cell's size along axis `a` at index `t`.
fn size(g: &SolveGrid, a: usize, t: usize) -> f64 {
    match a {
        0 => g.dx,
        1 => g.dy,
        _ => g.dz[t],
    }
}

fn cell(g: &SolveGrid, t: [usize; 3]) -> usize {
    g.idx(t[0], t[1], t[2])
}

/// What the pumps do on the solve's grid: faces of fixed velocity, and water brought into or
/// taken out of cells (m³/s).
#[derive(Clone, Debug, Default)]
pub struct Jets {
    pub fixed: [Vec<(usize, f64)>; 3],
    pub source: Vec<f64>,
    /// The fastest jet, m/s.
    pub speed: f64,
}

/// The solve cell of a pump, if it lies in the grid.
pub fn pump_cell(g: &SolveGrid, p: &Pump) -> Option<[usize; 3]> {
    let (cx, cy) = (p.x / g.merge, p.y / g.merge);
    if cx >= g.nx || cy >= g.ny {
        return None;
    }
    let d = (p.depth as f64).clamp(0.0, 1.0);
    let cz = (0..g.nz).find(|&z| d < g.z_from[z + 1]).unwrap_or(g.nz - 1);
    Some([cx, cy, cz])
}

/// Whether `pump` blows on the grid: its solve cell is in the grid and water, and so is the
/// next cell along its jet's axis and sense.
pub fn jet_fits(g: &SolveGrid, pump: &Pump) -> bool {
    let Some(c0) = pump_cell(g, pump) else { return false };
    if g.solid[cell(g, c0)] {
        return false;
    }
    let a = (0..3).max_by(|&i, &j| pump.dir[i].abs().total_cmp(&pump.dir[j].abs())).unwrap_or(0);
    let n = [g.nx, g.ny, g.nz][a];
    let mut t = c0;
    if pump.dir[a] < 0.0 {
        if t[a] == 0 {
            return false;
        }
        t[a] -= 1;
    } else {
        if t[a] + 1 >= n {
            return false;
        }
        t[a] += 1;
    }
    !g.solid[cell(g, t)]
}

/// The pumps on the grid. A pump in a solid cell does nothing (the world moves pumps out of
/// rock before it asks for a solve). The return and the overflow bring and take water only
/// together, and only if water connects them.
pub fn place_jets(g: &SolveGrid, pumps: &[Pump], p: &Hydro, open: &FaceCoef) -> Jets {
    let mut jets = Jets { source: vec![0.0; g.n()], ..Default::default() };
    let mut ret_cells = Vec::new();
    let mut over_cells = Vec::new();
    let mut ret_rate = 0.0;
    for pump in pumps {
        let Some(c0) = pump_cell(g, pump) else { continue };
        if g.solid[cell(g, c0)] {
            continue;
        }
        // the jet's axis and sense
        let a = (0..3).max_by(|&i, &j| pump.dir[i].abs().total_cmp(&pump.dir[j].abs())).unwrap_or(0);
        let sense = if pump.dir[a] < 0.0 { -1.0 } else { 1.0 };
        let width = if pump.kind == PumpKind::Turbine { p.turbine_m } else { p.nozzle_m };
        // the patch: cells across the axis whose centres lie within half the width
        let others: Vec<usize> = (0..3).filter(|&b| b != a).collect();
        let centre = |b: usize, t: usize| -> f64 {
            match b {
                0 => (t as f64 + 0.5) * g.dx,
                1 => (t as f64 + 0.5) * g.dy,
                _ => 0.5 * (g.z_from[t] + g.z_from[t + 1]),
            }
        };
        let depth_m: f64 = g.dz.iter().sum();
        let metres = |b: usize, t: usize| if b == 2 { centre(b, t) * depth_m } else { centre(b, t) };
        let span = |b: usize| -> Vec<usize> {
            let n = [g.nx, g.ny, g.nz][b];
            let mid = metres(b, c0[b]);
            let mut ts: Vec<usize> =
                (0..n).filter(|&t| (metres(b, t) - mid).abs() <= 0.5 * width + 1e-12).collect();
            if ts.is_empty() {
                ts.push(c0[b]);
            }
            ts
        };
        let mut patch = Vec::new();
        for &t1 in &span(others[0]) {
            for &t2 in &span(others[1]) {
                let mut t = c0;
                t[others[0]] = t1;
                t[others[1]] = t2;
                if !g.solid[cell(g, t)] {
                    patch.push(t);
                }
            }
        }
        match pump.kind {
            PumpKind::Overflow => over_cells.extend(patch),
            PumpKind::Return | PumpKind::Turbine => {
                // the faces on the jet's downstream side
                let mut faces = Vec::new();
                for t in patch {
                    let (face, beyond) = if sense > 0.0 {
                        let mut f = t;
                        f[a] += 1;
                        let mut b = t;
                        b[a] += 1;
                        (f, b)
                    } else {
                        if t[a] == 0 {
                            continue;
                        }
                        let mut b = t;
                        b[a] -= 1;
                        (t, b)
                    };
                    if beyond[a] >= [g.nx, g.ny, g.nz][a] || g.solid[cell(g, beyond)] {
                        continue;
                    }
                    let area: f64 = others.iter().map(|&b| size(g, b, t[b])).product();
                    faces.push((t, fi(g, a, face), area));
                }
                let total: f64 = faces.iter().map(|f| f.2).sum();
                if total <= 0.0 || pump.rate_m3_s <= 0.0 {
                    continue;
                }
                // The patch is rarely the outlet's size (`width` × `width`): the jet keeps the
                // outlet's momentum flux, rho Q² / A_outlet, which sets how strongly it drives the
                // tank's water (a turbulent jet far from its outlet depends on that flux alone).
                // At Q / A_patch, a patch twice the outlet would push with half the momentum.
                let speed = pump.rate_m3_s / (width * width * total).sqrt();
                jets.speed = jets.speed.max(speed);
                for (t, f, area) in faces {
                    jets.fixed[a].push((f, sense * speed));
                    if pump.kind == PumpKind::Return {
                        // the return brings its own water, whatever the jet carries along
                        ret_cells.push((cell(g, t), pump.rate_m3_s * area / total));
                    }
                }
                if pump.kind == PumpKind::Return {
                    ret_rate += pump.rate_m3_s;
                }
            }
        }
    }
    // the return's water and the overflow's, if water joins them
    if !ret_cells.is_empty() && !over_cells.is_empty() {
        let (label, _) = components(g, open);
        let group = label[ret_cells[0].0];
        let joined = group != u32::MAX
            && ret_cells.iter().all(|c| label[c.0] == group)
            && over_cells.iter().all(|t| label[cell(g, *t)] == group);
        if joined {
            for (i, q) in ret_cells {
                jets.source[i] += q;
            }
            let each = ret_rate / over_cells.len() as f64;
            for t in over_cells {
                jets.source[cell(g, t)] -= each;
            }
        }
    }
    jets
}

/// The state of every face of component `c`: open where both its cells are fluid, closed at
/// walls and solids, fixed where a jet sets it.
fn face_states(g: &SolveGrid, jets: &Jets) -> [Vec<u8>; 3] {
    let mut out: [Vec<u8>; 3] = Default::default();
    for c in 0..3 {
        let d = dims(g, c);
        let mut s = vec![CLOSED; d[0] * d[1] * d[2]];
        for k in 0..d[2] {
            for j in 0..d[1] {
                for i in 0..d[0] {
                    let t = [i, j, k];
                    if t[c] == 0 || t[c] == d[c] - 1 {
                        continue;
                    }
                    let mut lo = t;
                    lo[c] -= 1;
                    if !g.solid[cell(g, lo)] && !g.solid[cell(g, t)] {
                        s[fi(g, c, t)] = OPEN;
                    }
                }
            }
        }
        for &(f, _) in &jets.fixed[c] {
            s[f] = FIXED;
        }
        out[c] = s;
    }
    out
}

/// The open faces as the pressure sees them: area over distance, 0 at closed and fixed faces.
fn open_coef(g: &SolveGrid, states: &[Vec<u8>; 3]) -> FaceCoef {
    let mut c = FaceCoef::geometric(g);
    for (k, coef) in [&mut c.x, &mut c.y, &mut c.z].into_iter().enumerate() {
        for (f, v) in coef.iter_mut().enumerate() {
            if states[k][f] != OPEN {
                *v = 0.0;
            }
        }
    }
    c
}

/// One face's momentum equation: `ap u = Σ nb_coef u_nb + b`.
#[derive(Clone, Copy, Default)]
struct Row {
    ap: f64,
    b: f64,
    nb: [(u32, f64); 6],
    /// `ap` minus the coefficients of the open neighbours (SIMPLEC).
    ap_minus: f64,
}

/// The cells' eddy viscosity plus the molecular one, from the field's strain rate.
pub(crate) fn viscosity(g: &SolveGrid, centred: &[[f64; 3]], field: &Field, p: &Hydro) -> Vec<f64> {
    let n = g.n();
    let mut nu = vec![p.nu; n];
    let ncells = [g.nx, g.ny, g.nz];
    let cs = [1, g.nx, g.nx * g.ny];
    let du = [dims(g, 0), dims(g, 1), dims(g, 2)];
    for z in 0..g.nz {
        for y in 0..g.ny {
            for x in 0..g.nx {
                let t = [x, y, z];
                let i = (z * g.ny + y) * g.nx + x;
                if g.solid[i] {
                    continue;
                }
                let own = centred[i];
                // grad[q][a]: the derivative of component q along axis a
                let mut grad = [[0.0f64; 3]; 3];
                for a in 0..3 {
                    let size_a = size(g, a, t[a]);
                    // the faces of this cell along a carry component a exactly
                    let da = du[a];
                    let lo = (t[2] * da[1] + t[1]) * da[0] + t[0];
                    let step = [1, da[0], da[0] * da[1]][a];
                    let comp = field.comp(a);
                    grad[a][a] = (comp[lo + step] - comp[lo]) / size_a;
                    // the others from the cells on either side: no slip at walls and solids
                    // (0 half a cell away), no shear under the surface
                    let (vp, dp) = if t[a] + 1 < ncells[a] {
                        let j = i + cs[a];
                        if g.solid[j] { ([0.0; 3], 0.5 * size_a) } else { (centred[j], 0.5 * (size_a + size(g, a, t[a] + 1))) }
                    } else {
                        ([0.0; 3], 0.5 * size_a)
                    };
                    let (vm, dm) = if t[a] > 0 {
                        let j = i - cs[a];
                        if g.solid[j] { ([0.0; 3], 0.5 * size_a) } else { (centred[j], 0.5 * (size_a + size(g, a, t[a] - 1))) }
                    } else if a == 1 {
                        (own, 0.5 * size_a)
                    } else {
                        ([0.0; 3], 0.5 * size_a)
                    };
                    for q in 0..3 {
                        if q != a {
                            grad[q][a] = (vp[q] - vm[q]) / (dp + dm);
                        }
                    }
                }
                let mut ss = 0.0;
                for q in 0..3 {
                    for a in 0..3 {
                        let s = 0.5 * (grad[q][a] + grad[a][q]);
                        ss += s * s;
                    }
                }
                let l = (p.kappa * g.wall_dist[i]).min(p.mix_len_max_m);
                nu[i] = p.nu + l * l * (2.0 * ss).sqrt();
            }
        }
    }
    nu
}

/// The steady flow of the grid driven by `pumps`, from `start` if it has the grid's shape (a
/// warm start), else from still water. Single-threaded, a fixed order: the same input gives
/// the same field bit for bit.
pub fn solve_steady(g: &SolveGrid, pumps: &[Pump], p: &Hydro, start: Option<&Field>) -> (Field, Report) {
    let geometric = FaceCoef::geometric(g);
    let jets = place_jets(g, pumps, p, &geometric);
    let states = face_states(g, &jets);
    let open = open_coef(g, &states);
    let (label, groups) = components(g, &open);
    let mut field = match start {
        Some(s)
            if s.u.len() == geometric.x.len()
                && s.v.len() == geometric.y.len()
                && s.w.len() == geometric.z.len()
                && s.p.len() == g.n() =>
        {
            s.clone()
        }
        _ => Field::zero(g),
    };
    for c in 0..3 {
        let f = field.comp_mut(c);
        for (k, s) in states[c].iter().enumerate() {
            if *s == CLOSED {
                f[k] = 0.0;
            }
        }
        for &(k, v) in &jets.fixed[c] {
            f[k] = v;
        }
    }
    if jets.speed <= 0.0 {
        // nothing drives the water: still
        return (Field::zero(g), Report { iterations: 0, converged: true, residual: 0.0 });
    }
    let n = g.n();
    let mut pres = std::mem::take(&mut field.p);
    let mut phi = vec![0.0; n];
    let mut rows: [Vec<Row>; 3] = [
        vec![Row::default(); geometric.x.len()],
        vec![Row::default(); geometric.y.len()],
        vec![Row::default(); geometric.z.len()],
    ];
    let mut corr = FaceCoef::closed(g);
    let mut nu = vec![p.nu; n];
    let mut report = Report { iterations: 0, converged: false, residual: f64::INFINITY };
    let mut old = field.clone();
    for iter in 0..p.max_iter {
        report.iterations = iter + 1;
        old.clone_from(&field);
        let centred = field.centred(g);
        let speed: Vec<f64> = centred.iter().map(|v| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()).collect();
        let fresh = viscosity(g, &centred, &field, p);
        // the first step takes the start's viscosity whole: a warm start is then at rest at once
        let relax = if iter == 0 { 1.0 } else { NU_RELAX };
        for i in 0..n {
            nu[i] = (1.0 - relax) * nu[i] + relax * fresh[i];
        }
        for c in 0..3 {
            assemble(g, c, &states, &field, &nu, &speed, &pres, p, jets.speed, &mut rows[c]);
        }
        for c in 0..3 {
            let f = field.comp_mut(c);
            sweep(&rows[c], &states[c], f);
        }
        // the correction: how much each open face moves with the pressure difference across it
        for c in 0..3 {
            let coef = match c {
                0 => &mut corr.x,
                1 => &mut corr.y,
                _ => &mut corr.z,
            };
            let d = dims(g, c);
            for k in 0..d[2] {
                for j in 0..d[1] {
                    for i in 0..d[0] {
                        let f = fi(g, c, [i, j, k]);
                        coef[f] = if states[c][f] == OPEN {
                            let area = cross_area(g, c, [i, j, k]);
                            area * area / rows[c][f].ap_minus
                        } else {
                            0.0
                        };
                    }
                }
            }
        }
        let last = iter + 1 == p.max_iter;
        project(g, &corr, &label, groups, &jets.source, &mut field, &mut phi, STEP_P_TOL, STEP_P_ITER);
        for i in 0..n {
            pres[i] += phi[i];
        }
        let mut change = 0.0f64;
        for c in 0..3 {
            let (a, b) = (field.comp(c), old.comp(c));
            for f in 0..a.len() {
                change = change.max((a[f] - b[f]).abs());
            }
        }
        report.residual = change / jets.speed;
        if !report.residual.is_finite() {
            break;
        }
        if report.residual < p.tol || last {
            report.converged = report.residual < p.tol;
            break;
        }
    }
    if !report.residual.is_finite() {
        // a field that ran away is no field: keep still water and say it did not converge
        field = Field::zero(g);
        report.converged = false;
        return (field, report);
    }
    // the last projection, tight: no cell makes or loses water
    if corr.x.iter().chain(&corr.y).chain(&corr.z).all(|v| *v == 0.0) {
        corr = open.clone();
    }
    project(g, &corr, &label, groups, &jets.source, &mut field, &mut phi, FINAL_P_TOL, FINAL_P_ITER);
    field.p = pres;
    (field, report)
}

/// The area of the face `t` of component `c` (its cross-section along `c`).
fn cross_area(g: &SolveGrid, c: usize, t: [usize; 3]) -> f64 {
    (0..3).filter(|&a| a != c).map(|a| size(g, a, t[a])).product()
}

/// Corrects `field` with the pressure correction `phi` so that every cell's net outflow equals
/// its source.
#[allow(clippy::too_many_arguments)]
fn project(
    g: &SolveGrid,
    corr: &FaceCoef,
    label: &[u32],
    groups: usize,
    source: &[f64],
    field: &mut Field,
    phi: &mut [f64],
    tol: f64,
    max_iter: usize,
) {
    let n = g.n();
    let mut rhs = vec![0.0; n];
    for z in 0..g.nz {
        for y in 0..g.ny {
            for x in 0..g.nx {
                let i = g.idx(x, y, z);
                if g.solid[i] {
                    continue;
                }
                let t = [x, y, z];
                let mut out = 0.0;
                for c in 0..3 {
                    let mut up = t;
                    up[c] += 1;
                    let area = cross_area(g, c, t);
                    out += area * (field.comp(c)[fi(g, c, up)] - field.comp(c)[fi(g, c, t)]);
                }
                rhs[i] = source[i] - out;
            }
        }
    }
    phi.fill(0.0);
    solve_pressure_in(g, corr, label, groups, &rhs, phi, tol, max_iter);
    // u_f += (coef / area) (phi_low - phi_up)
    for c in 0..3 {
        let coef = match c {
            0 => &corr.x,
            1 => &corr.y,
            _ => &corr.z,
        };
        let d = dims(g, c);
        let f = field.comp_mut(c);
        for k in 0..d[2] {
            for j in 0..d[1] {
                for i in 0..d[0] {
                    let t = [i, j, k];
                    let face = fi(g, c, t);
                    if coef[face] == 0.0 {
                        continue;
                    }
                    let mut lo = t;
                    lo[c] -= 1;
                    let area = cross_area(g, c, t);
                    f[face] += coef[face] / area * (phi[cell(g, lo)] - phi[cell(g, t)]);
                }
            }
        }
    }
}

/// Builds the momentum equations of the open faces of component `c`.
#[allow(clippy::too_many_arguments)]
fn assemble(
    g: &SolveGrid,
    c: usize,
    states: &[Vec<u8>; 3],
    field: &Field,
    nu: &[f64],
    speed: &[f64],
    pres: &[f64],
    _p: &Hydro,
    jet: f64,
    rows: &mut [Row],
) {
    let d = dims(g, c);
    let st = [1, d[0], d[0] * d[1]];
    let ncells = [g.nx, g.ny, g.nz];
    let cs = [1, g.nx, g.nx * g.ny];
    let own = field.comp(c);
    let own_state = &states[c];
    // the other components' strides
    let other_dims = [dims(g, 0), dims(g, 1), dims(g, 2)];
    let fa = |a: usize, t: [usize; 3]| -> usize {
        let da = other_dims[a];
        (t[2] * da[1] + t[1]) * da[0] + t[0]
    };
    let sz = |a: usize, t: usize| -> f64 {
        match a {
            0 => g.dx,
            1 => g.dy,
            _ => g.dz[t],
        }
    };
    for k in 0..d[2] {
        for j in 0..d[1] {
            for i in 0..d[0] {
                let f = (k * d[1] + j) * d[0] + i;
                if own_state[f] != OPEN {
                    continue;
                }
                let t = [i, j, k];
                let cu = (k * g.ny + j) * g.nx + i;
                let cl = cu - cs[c];
                let mut lo = t;
                lo[c] -= 1;
                let mut sizes = [0.0; 3];
                for a in 0..3 {
                    sizes[a] = if a == c { 0.5 * (sz(a, lo[a]) + sz(a, t[a])) } else { sz(a, t[a]) };
                }
                let vol = sizes[0] * sizes[1] * sizes[2];
                let nu_face = 0.5 * (nu[cl] + nu[cu]);
                let mut row = Row::default();
                let mut ap = 0.0;
                let mut b = 0.0;
                let mut net_out = 0.0;
                let mut slot = 0;
                for a in 0..3 {
                    let area = match a {
                        0 => sizes[1] * sizes[2],
                        1 => sizes[0] * sizes[2],
                        _ => sizes[0] * sizes[1],
                    };
                    if a == c {
                        // along the face's own axis: the neighbours are faces of the cells on
                        // either side; their flux through the cell centres
                        let fm = f - st[c];
                        let fp = f + st[c];
                        let u_minus = 0.5 * (own[fm] + own[f]);
                        let u_plus = 0.5 * (own[f] + own[fp]);
                        let flux_m = -u_minus * area;
                        let flux_p = u_plus * area;
                        net_out += flux_m + flux_p;
                        for (of, flux, dist, cellnu) in
                            [(fm, flux_m, sz(c, lo[c]), nu[cl]), (fp, flux_p, sz(c, t[c]), nu[cu])]
                        {
                            let coef = cellnu * area / dist + (-flux).max(0.0);
                            ap += coef;
                            if own_state[of] == OPEN {
                                row.nb[slot] = (of as u32, coef);
                                slot += 1;
                            } else {
                                b += coef * own[of];
                            }
                        }
                        continue;
                    }
                    let other = field.comp(a);
                    let half = 0.5 * sz(a, t[a]);
                    for forward in [false, true] {
                        let mut s0 = lo;
                        let mut s1 = t;
                        if forward {
                            s0[a] += 1;
                            s1[a] += 1;
                        }
                        let u = 0.5 * (other[fa(a, s0)] + other[fa(a, s1)]);
                        let flux = if forward { u * area } else { -u * area };
                        net_out += flux;
                        let inside = if forward { t[a] + 1 < ncells[a] } else { t[a] > 0 };
                        if !inside {
                            if !(a == 1 && !forward) {
                                // glass or floor: no slip, half a cell away (the surface: the
                                // water slides under it)
                                ap += nu_face * area / half;
                            }
                            continue;
                        }
                        let (of, ocu) = if forward { (f + st[a], cu + cs[a]) } else { (f - st[a], cu - cs[a]) };
                        match own_state[of] {
                            CLOSED => ap += nu_face * area / half,
                            s => {
                                let ot = if forward { t[a] + 1 } else { t[a] - 1 };
                                let dist = half + 0.5 * sz(a, ot);
                                let nu_o = 0.5 * (nu[ocu - cs[c]] + nu[ocu]);
                                let coef = 0.5 * (nu_face + nu_o) * area / dist + (-flux).max(0.0);
                                ap += coef;
                                if s == OPEN {
                                    row.nb[slot] = (of as u32, coef);
                                    slot += 1;
                                } else {
                                    b += coef * own[of];
                                }
                            }
                        }
                    }
                }
                let sum_open: f64 = row.nb[..slot].iter().map(|n| n.1).sum();
                // the local pseudo time step
                let local = (0.5 * (speed[cl] + speed[cu])).max(own[f].abs()).max(SLOW_FLOOR * jet);
                let h = sizes[0].min(sizes[1]).min(sizes[2]);
                let dt = CFL * h / local;
                let drag = 0.5 * (g.drag[cl] + g.drag[cu]) * 0.5 * (speed[cl] + speed[cu]);
                let inertia = vol / dt;
                ap += net_out.max(0.0) + inertia + drag * vol;
                b += inertia * own[f];
                b += (pres[cl] - pres[cu]) * area_of(sizes, c);
                row.ap = ap;
                row.b = b;
                row.ap_minus = ap - sum_open;
                rows[f] = row;
            }
        }
    }
}

/// The cross-section of a control volume of sizes `s` along axis `c`.
fn area_of(s: [f64; 3], c: usize) -> f64 {
    match c {
        0 => s[1] * s[2],
        1 => s[0] * s[2],
        _ => s[0] * s[1],
    }
}

/// Gauss-Seidel sweeps over the open faces, forward and back.
fn sweep(rows: &[Row], states: &[u8], f: &mut [f64]) {
    for s in 0..SWEEPS {
        let mut one = |k: usize| {
            if states[k] != OPEN {
                return;
            }
            let r = &rows[k];
            let mut sum = r.b;
            for &(j, a) in &r.nb {
                if a != 0.0 {
                    sum += a * f[j as usize];
                }
            }
            f[k] = sum / r.ap;
        };
        if s % 2 == 0 {
            (0..rows.len()).for_each(&mut one);
        } else {
            (0..rows.len()).rev().for_each(&mut one);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{CELL_M, Layer};
    use crate::flow::PumpKind;
    use crate::grid::{CellKind, Grid};
    use crate::hydro::grid::{CoralBlock, FlowInput, build};
    use crate::params::Params;

    fn hydro() -> Hydro {
        let mut p = Params::default_params().hydro;
        p.cell_merge = 1;
        p.depth_cells = [2, 3, 2];
        p.turbine_m = 0.006;
        p.nozzle_m = 0.006;
        p
    }

    /// A tank of `w` x `h` cells, 0.3 m deep, no sand, rock where `rock(x, y)`.
    fn input(w: usize, h: usize, rock: impl Fn(usize, usize) -> bool) -> FlowInput {
        let kinds = (0..w * h).map(|i| if rock(i % w, i / w) { CellKind::Rock } else { CellKind::Water }).collect();
        FlowInput {
            rock: Grid::new(w, h, kinds),
            front: Grid::new(w, h, vec![CellKind::Water; w * h]),
            depth_m: 0.3,
            height_m: h as f64 * CELL_M,
            corals: Vec::new(),
            pumps: Vec::new(),
        }
    }

    fn pump(kind: PumpKind, x: usize, y: usize, depth: f32, dir: [f32; 3], rate: f64) -> Pump {
        Pump { kind, x, y, depth, dir, rate_m3_s: rate }
    }

    /// A turbine at (x, y) in the middle of the rock layer pointing right, about 0.1 m/s
    /// through its one face (6 mm by 50 mm).
    fn turbine(x: usize, y: usize) -> Pump {
        pump(PumpKind::Turbine, x, y, 0.55, [1.0, 0.0, 0.0], 0.1 * CELL_M * 0.05)
    }

    fn speeds(g: &SolveGrid, f: &Field) -> Vec<f64> {
        f.centred(g).iter().map(|v| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()).collect()
    }

    /// The depth cell at the middle of the rock layer.
    const ZMID: usize = 3;

    #[test]
    fn no_water_is_made_or_lost() {
        let mut inp = input(24, 12, |x, y| (11..=12).contains(&x) && y >= 4);
        let p = hydro();
        inp.pumps = vec![
            pump(PumpKind::Return, 1, 2, 0.9, [1.0, 0.0, 0.0], 2e-6),
            pump(PumpKind::Overflow, 22, 1, 0.9, [1.0, 0.0, 0.0], -2e-6),
            pump(PumpKind::Turbine, 22, 9, 0.15, [-1.0, 0.0, 0.0], 3e-5),
        ];
        let g = build(&inp, &p);
        let (f, report) = solve_steady(&g, &inp.pumps, &p, None);
        assert!(report.iterations > 0);
        let jets = place_jets(&g, &inp.pumps, &p, &FaceCoef::geometric(&g));
        assert!(jets.source.iter().any(|s| *s > 0.0) && jets.source.iter().any(|s| *s < 0.0), "the return and overflow are joined");
        let mut largest = 0.0f64;
        for c in 0..3 {
            for (k, v) in f.comp(c).iter().enumerate() {
                let _ = k;
                largest = largest.max(v.abs() * CELL_M * 0.05);
            }
        }
        for z in 0..g.nz {
            for y in 0..g.ny {
                for x in 0..g.nx {
                    let i = g.idx(x, y, z);
                    if g.solid[i] {
                        continue;
                    }
                    let t = [x, y, z];
                    let mut out = 0.0;
                    for c in 0..3 {
                        let mut up = t;
                        up[c] += 1;
                        out += cross_area(&g, c, t) * (f.comp(c)[fi(&g, c, up)] - f.comp(c)[fi(&g, c, t)]);
                    }
                    assert!((out - jets.source[i]).abs() < 1e-6 * largest, "cell {t:?}: {out} against {}", jets.source[i]);
                }
            }
        }
        // and nothing passes a solid's faces
        for (c, vals) in [&f.u, &f.v, &f.w].into_iter().enumerate() {
            let d = dims(&g, c);
            for k in 0..d[2] {
                for j in 0..d[1] {
                    for i in 0..d[0] {
                        let t = [i, j, k];
                        let touches = (t[c] < d[c] - 1 && g.solid[cell(&g, t)]) || (t[c] > 0 && {
                            let mut lo = t;
                            lo[c] -= 1;
                            g.solid[cell(&g, lo)]
                        });
                        if touches {
                            assert_eq!(vals[fi(&g, c, t)], 0.0, "{c} {t:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_jet_pushes_with_its_outlets_momentum_on_a_coarser_patch() {
        // a 6 mm outlet on one face of 6 mm by 50 mm: the patch is 8 times the outlet
        let mut inp = input(12, 8, |_, _| false);
        let p = hydro();
        let q = 1e-6;
        inp.pumps = vec![
            pump(PumpKind::Turbine, 2, 3, 0.55, [1.0, 0.0, 0.0], q),
            pump(PumpKind::Return, 2, 5, 0.55, [1.0, 0.0, 0.0], q),
            pump(PumpKind::Overflow, 10, 1, 0.55, [1.0, 0.0, 0.0], -q),
        ];
        let g = build(&inp, &p);
        let jets = place_jets(&g, &inp.pumps, &p, &FaceCoef::geometric(&g));
        let patch_m2 = g.dy * g.dz[ZMID];
        let outlet_m2 = p.turbine_m * p.turbine_m;
        assert_eq!(jets.fixed[0].len(), 2, "one face each");
        for &(_, u) in &jets.fixed[0] {
            // momentum flux over the patch, u² A, is the outlet's, Q² / A_outlet
            let flux = u * u * patch_m2;
            assert!((flux / (q * q / outlet_m2) - 1.0).abs() < 1e-9, "{flux} against {}", q * q / outlet_m2);
        }
        // the return still brings only its own water
        let brought: f64 = jets.source.iter().filter(|s| **s > 0.0).sum();
        assert!((brought / q - 1.0).abs() < 1e-12, "{brought}");
    }

    #[test]
    fn a_jet_in_a_closed_box_makes_one_roll() {
        let inp = input(24, 12, |_, _| false);
        let p = hydro();
        let g = build(&inp, &p);
        let (f, report) = solve_steady(&g, &[turbine(1, 1)], &p, None);
        assert!(report.converged, "{report:?}");
        let c = f.centred(&g);
        let mean_u = |rows: std::ops::Range<usize>| {
            let mut s = 0.0;
            let mut n = 0.0;
            for z in 0..g.nz {
                for y in rows.clone() {
                    for x in 0..g.nx {
                        s += c[g.idx(x, y, z)][0];
                        n += 1.0;
                    }
                }
            }
            s / n
        };
        let (top, bottom) = (mean_u(0..3), mean_u(9..12));
        assert!(top > 0.0 && bottom < 0.0, "top {top}, bottom {bottom}");
    }

    #[test]
    fn a_block_leaves_a_slower_lee() {
        let p = hydro();
        let jet = pump(PumpKind::Turbine, 1, 6, 0.55, [1.0, 0.0, 0.0], 0.1 * 5.0 * CELL_M * 0.05);
        let mut wide = p.clone();
        wide.turbine_m = 0.03;
        let open = input(40, 12, |_, _| false);
        let blocked = input(40, 12, |x, y| (12..=14).contains(&x) && (4..=8).contains(&y));
        let (go, gb) = (build(&open, &wide), build(&blocked, &wide));
        let (fo, _) = solve_steady(&go, &[jet.clone()], &wide, None);
        let (fb, _) = solve_steady(&gb, &[jet], &wide, None);
        let lee = go.idx(17, 6, ZMID);
        let (so, sb) = (speeds(&go, &fo)[lee], speeds(&gb, &fb)[lee]);
        assert!(so > 0.01, "the jet reaches there without the block: {so}");
        assert!(sb < 0.5 * so, "behind the block {sb} against {so} without it");
    }

    #[test]
    fn a_porous_cell_slows_but_does_not_stop() {
        let p = hydro();
        let plain = input(24, 12, |_, _| false);
        let mut coral = plain.clone();
        coral.corals.push(CoralBlock { layer: Layer::Rock, ex: 4, ey: 1, share: 1.0, depth_from: 0.5, depth_to: 0.6 });
        let (gp, gc) = (build(&plain, &p), build(&coral, &p));
        let at = gp.idx(4, 1, ZMID);
        assert!(gc.drag[at] > 0.0);
        let (fp, _) = solve_steady(&gp, &[turbine(1, 1)], &p, None);
        let (fc, _) = solve_steady(&gc, &[turbine(1, 1)], &p, None);
        let (sp, sc) = (speeds(&gp, &fp)[at], speeds(&gc, &fc)[at]);
        assert!(sc > 0.05 * sp && sc < 0.9 * sp, "{sc} with the coral, {sp} without");
    }

    #[test]
    fn sealed_water_is_still() {
        let p = hydro();
        let inp = input(24, 12, |_, _| false);
        let mut g = build(&inp, &p);
        // a shell of solid cells through the whole depth around a pocket at x 10..=12, y 4..=6
        for z in 0..g.nz {
            for y in 3..=7 {
                for x in 9..=13 {
                    let shell = x == 9 || x == 13 || y == 3 || y == 7;
                    if shell {
                        let i = g.idx(x, y, z);
                        g.solid[i] = true;
                    }
                }
            }
        }
        let (f, _) = solve_steady(&g, &[turbine(1, 1)], &p, None);
        let s = speeds(&g, &f);
        assert!(s.iter().any(|v| *v > 1e-3), "the water outside moves");
        for z in 0..g.nz {
            for y in 4..=6 {
                for x in 10..=12 {
                    assert!(s[g.idx(x, y, z)] < 1e-9, "({x}, {y}, {z}): {}", s[g.idx(x, y, z)]);
                }
            }
        }
    }

    #[test]
    fn the_same_input_gives_the_same_bits() {
        let p = hydro();
        let inp = input(24, 12, |x, y| x == 12 && y > 5);
        let g = build(&inp, &p);
        let a = solve_steady(&g, &[turbine(1, 1)], &p, None);
        let b = solve_steady(&g, &[turbine(1, 1)], &p, None);
        assert!(a == b);
    }

    #[test]
    fn the_cap_keeps_a_finite_field() {
        let mut p = hydro();
        p.max_iter = 3;
        let g = build(&input(24, 12, |_, _| false), &p);
        let (f, report) = solve_steady(&g, &[turbine(1, 1)], &p, None);
        assert!(!report.converged && report.iterations == 3, "{report:?}");
        assert!(f.u.iter().chain(&f.v).chain(&f.w).all(|v| v.is_finite()));
        assert!(f.u.iter().any(|v| *v != 0.0));
    }

    #[test]
    fn no_pump_no_flow() {
        let p = hydro();
        let g = build(&input(24, 12, |_, _| false), &p);
        let (f, report) = solve_steady(&g, &[], &p, None);
        assert!(report.converged);
        assert!(f.u.iter().chain(&f.v).chain(&f.w).all(|v| *v == 0.0));
    }

    #[test]
    fn a_warm_start_ends_where_a_cold_one_does() {
        let p = hydro();
        let g = build(&input(24, 12, |x, y| x == 12 && y > 5), &p);
        let (cold, rc) = solve_steady(&g, &[turbine(1, 1)], &p, None);
        let (warm, rw) = solve_steady(&g, &[turbine(1, 1)], &p, Some(&cold));
        assert!(rw.iterations < rc.iterations / 4, "{} against {}", rw.iterations, rc.iterations);
        let worst = cold.u.iter().zip(&warm.u).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        assert!(worst < 0.05 * 0.1, "{worst}");
    }

    /// Not a test: the time of each part of one pseudo step on a grid of the reference tank's
    /// size (108 x 45 x 25), on demand.
    #[test]
    #[ignore]
    fn long_parts_of_a_step_are_timed() {
        let mut p = Params::default_params().hydro;
        p.cell_merge = 2;
        let mut inp = input(216, 90, |x, y| y > 80 || ((60..90).contains(&x) && y > 50));
        inp.depth_m = 0.65;
        let g = build(&inp, &p);
        let pumps = [pump(PumpKind::Turbine, 214, 70, 0.15, [-1.0, 0.0, 0.0], 3.8e-3)];
        let geometric = FaceCoef::geometric(&g);
        let jets = place_jets(&g, &pumps, &p, &geometric);
        let states = face_states(&g, &jets);
        let open = open_coef(&g, &states);
        let (label, groups) = components(&g, &open);
        let mut field = Field::zero(&g);
        for c in 0..3 {
            for &(k, v) in &jets.fixed[c] {
                field.comp_mut(c)[k] = v;
            }
        }
        let n = g.n();
        let pres = vec![0.0; n];
        let mut rows: [Vec<Row>; 3] =
            [vec![Row::default(); geometric.x.len()], vec![Row::default(); geometric.y.len()], vec![Row::default(); geometric.z.len()]];
        let t = std::time::Instant::now();
        let centred = field.centred(&g);
        let speed: Vec<f64> = centred.iter().map(|v| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()).collect();
        let nu = viscosity(&g, &centred, &field, &p);
        let t_nu = t.elapsed();
        let t = std::time::Instant::now();
        for c in 0..3 {
            assemble(&g, c, &states, &field, &nu, &speed, &pres, &p, jets.speed, &mut rows[c]);
        }
        let t_asm = t.elapsed();
        let t = std::time::Instant::now();
        for c in 0..3 {
            let f = field.comp_mut(c);
            sweep(&rows[c], &states[c], f);
        }
        let t_sweep = t.elapsed();
        let mut phi = vec![0.0; n];
        let t = std::time::Instant::now();
        project(&g, &open, &label, groups, &jets.source, &mut field, &mut phi, STEP_P_TOL, STEP_P_ITER);
        let t_proj = t.elapsed();
        println!("{} cells: viscosity {t_nu:?}, assembly {t_asm:?}, sweeps {t_sweep:?}, projection {t_proj:?}", n);
    }

}
