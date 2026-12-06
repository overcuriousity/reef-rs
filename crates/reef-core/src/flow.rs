//! The steady current that the pumps drive around rock and sand.
//!
//! Two motions are added. The return pump pushes water in at one point and the overflow
//! takes it out at another; water takes the smoothest path between them. The wavemaker
//! sets the whole tank rolling: along the surface, down one side, back over the sand, with
//! smaller eddies between the rocks. Neither is a fluid solver. They are computed once per
//! layout and give each place a current speed, which is what the rest of the simulation
//! needs: fast water over exposed rock, still water in caves.

use serde::{Deserialize, Serialize};

use crate::grid::{CellKind, Grid};

/// A point where water enters (positive strength) or leaves (negative) the slice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pump {
    pub x: usize,
    pub y: usize,
    pub strength: f64,
}

/// Current speed in m/s for every cell; 0 in rock and sand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flow {
    pub speed: Vec<f32>,
}

/// A return pump low on the left wall and an overflow at the top right.
pub fn default_pumps(grid: &Grid) -> Vec<Pump> {
    // Start a third of the way down and move up until the cell is water.
    let mut y = (grid.h / 3).min(grid.h - 1);
    while y > 0 && grid.kind(1, y) != CellKind::Water {
        y -= 1;
    }
    // The overflow sits in row 1: its centre is 9 mm below the surface.
    vec![Pump { x: 1, y, strength: 1.0 }, Pump { x: grid.w - 2, y: 1.min(grid.h - 1), strength: -1.0 }]
}

const MAX_SWEEPS: usize = 20_000;
const TOLERANCE: f64 = 1e-7;
/// Over-relaxation factor; plain Gauss–Seidel needs far more sweeps on a grid this size.
const OMEGA: f64 = 1.9;

/// Water cells and, for each cell, its four neighbours in a fixed order (left, right, up, down).
/// The cells the water moves through: water that no coral fills (`Grid::is_open`). A pump's
/// own cell always counts, so that its water has somewhere to come from.
fn water_cells(grid: &Grid, filled: &[bool], pumps: &[Pump]) -> Vec<bool> {
    let mut water: Vec<bool> = (0..grid.w * grid.h).map(|i| grid.is_open(i % grid.w, i / grid.w, filled)).collect();
    for p in pumps {
        water[p.y * grid.w + p.x] = grid.kind(p.x, p.y) == CellKind::Water;
    }
    water
}

fn neighbours(w: usize, h: usize, i: usize) -> [Option<usize>; 4] {
    let (x, y) = (i % w, i / w);
    [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)]
}

/// Relaxes `field` over the water cells until it settles. `target` gives a cell's next
/// value from the sum over its neighbours (as `value_of` sees them) and the cell index.
fn relax(w: usize, h: usize, water: &[bool], field: &mut [f64], target: impl Fn(usize, &[f64]) -> Option<f64>) {
    for _ in 0..MAX_SWEEPS {
        let mut largest_change = 0.0f64;
        for i in 0..w * h {
            if !water[i] {
                continue;
            }
            let Some(next) = target(i, field) else { continue };
            let change = OMEGA * (next - field[i]);
            field[i] += change;
            largest_change = largest_change.max(change.abs());
        }
        if largest_change < TOLERANCE {
            break;
        }
    }
}

/// Scales a velocity field so that its mean speed over water cells is `mean`.
fn scale_to_mean(u: &mut [(f64, f64)], water: &[bool], mean: f64) {
    let (mut total, mut n) = (0.0, 0usize);
    for (v, _) in u.iter().zip(water).filter(|(_, wet)| **wet) {
        total += (v.0 * v.0 + v.1 * v.1).sqrt();
        n += 1;
    }
    let k = if total > 0.0 { mean * n as f64 / total } else { 0.0 };
    for v in u.iter_mut() {
        *v = (v.0 * k, v.1 * k);
    }
}

/// The current from the pump outlets to the overflow: Laplace's equation for a potential,
/// with no flow through anything solid.
fn through_flow(grid: &Grid, water: &[bool], pumps: &[Pump]) -> Vec<(f64, f64)> {
    let (w, h) = (grid.w, grid.h);
    let mut source = vec![0.0f64; w * h];
    for p in pumps {
        source[p.y * w + p.x] += p.strength;
    }
    let mut phi = vec![0.0f64; w * h];
    relax(w, h, water, &mut phi, |i, phi| {
        let (mut sum, mut count) = (0.0, 0.0);
        for n in neighbours(w, h, i).into_iter().flatten() {
            if water[n] {
                sum += phi[n];
                count += 1.0;
            }
        }
        (count > 0.0).then(|| (sum + source[i]) / count)
    });
    // Velocity from the flow through each cell's faces; a solid face carries none.
    (0..w * h)
        .map(|i| {
            if !water[i] {
                return (0.0, 0.0);
            }
            let face = |n: Option<usize>| match n {
                Some(n) if water[n] => phi[n] - phi[i],
                _ => 0.0,
            };
            let [left, right, up, down] = neighbours(w, h, i);
            (0.5 * (face(right) - face(left)), 0.5 * (face(down) - face(up)))
        })
        .collect()
}

/// A passage must be wider than twice this many cells for the wavemaker to drive the water
/// behind it.
/// With cells of 3 mm this was 3 (9 mm; a passage had to be 21 mm wide). 1.5 cells cannot be
/// had: 1 asks for a passage of 3 cells = 18 mm, 2 would ask for 5 cells = 30 mm.
const REACH_CELLS: u32 = 1;

/// The water the wavemaker drives directly: cells at least `REACH_CELLS` away from anything
/// solid or the glass, as far as they connect to each other from the largest such body.
/// A pocket behind a narrow neck is left out, and so is the water right at a surface.
fn driven(grid: &Grid, water: &[bool]) -> Vec<bool> {
    let (w, h) = (grid.w, grid.h);
    // steps to the nearest cell that is not water; the glass and the sand count, the
    // water surface does not
    let mut dist = vec![u32::MAX; w * h];
    let mut queue = std::collections::VecDeque::new();
    for i in 0..w * h {
        let (x, y) = (i % w, i / w);
        let at_glass = x == 0 || x + 1 == w || y + 1 == h;
        if !water[i] {
            dist[i] = 0;
            queue.push_back(i);
        } else if at_glass {
            dist[i] = 1;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        for n in neighbours(w, h, i).into_iter().flatten() {
            if dist[n] == u32::MAX {
                dist[n] = dist[i] + 1;
                queue.push_back(n);
            }
        }
    }
    dist.iter().map(|d| *d > REACH_CELLS).collect()
}

/// The roll a wavemaker drives. A stream function is held at zero on the glass, the water
/// surface and everything solid, and pushed up evenly wherever the wavemaker reaches;
/// water runs along its contour lines. That gives one large roll through the open water
/// with smaller eddies in the bays between rocks, a current along every exposed surface,
/// still water in pockets, and nothing through a wall.
fn roll(grid: &Grid, water: &[bool]) -> Vec<(f64, f64)> {
    let (w, h) = (grid.w, grid.h);
    let driven = driven(grid, water);
    let mut psi = vec![0.0f64; w * h];
    let value = |psi: &[f64], n: Option<usize>| match n {
        Some(n) if water[n] => psi[n],
        _ => 0.0,
    };
    relax(w, h, water, &mut psi, |i, psi| {
        let sum: f64 = neighbours(w, h, i).into_iter().map(|n| value(psi, n)).sum();
        Some((sum + if driven[i] { 1.0 } else { 0.0 }) / 4.0)
    });
    (0..w * h)
        .map(|i| {
            if !water[i] {
                return (0.0, 0.0);
            }
            let [left, right, up, down] = neighbours(w, h, i);
            (0.5 * (value(&psi, down) - value(&psi, up)), -0.5 * (value(&psi, right) - value(&psi, left)))
        })
        .collect()
}

/// The current speed everywhere: the return pump's through-flow with a mean speed of
/// `return_flow`, plus the wavemaker's roll with a mean speed of `wave_flow`.
pub fn compute_flow(grid: &Grid, pumps: &[Pump], return_flow: f64, wave_flow: f64) -> Flow {
    compute_flow_open(grid, &[], pumps, return_flow, wave_flow)
}

/// `compute_flow` around corals: the water cells that `filled` marks (per cell; an empty slice
/// marks none) are obstacles like rock, and hold no current.
pub fn compute_flow_open(grid: &Grid, filled: &[bool], pumps: &[Pump], return_flow: f64, wave_flow: f64) -> Flow {
    compute_current_open(grid, filled, pumps, return_flow, wave_flow).0
}

/// `compute_flow_open` with the direction too: the speed, and for every cell the vector
/// `[vx, vy]` in m/s (x to the right, y down) that the speed is the length of. A cell outside
/// open water holds `[0, 0]`.
pub fn compute_current_open(
    grid: &Grid,
    filled: &[bool],
    pumps: &[Pump],
    return_flow: f64,
    wave_flow: f64,
) -> (Flow, Vec<[f32; 2]>) {
    let water = water_cells(grid, filled, pumps);
    let mut through = through_flow(grid, &water, pumps);
    scale_to_mean(&mut through, &water, return_flow);
    let mut rolling = roll(grid, &water);
    scale_to_mean(&mut rolling, &water, wave_flow);
    let sum: Vec<(f64, f64)> = through.iter().zip(&rolling).map(|(a, b)| (a.0 + b.0, a.1 + b.1)).collect();
    let speed = sum.iter().map(|v| (v.0 * v.0 + v.1 * v.1).sqrt() as f32).collect();
    let vectors = sum.iter().map(|v| [v.0 as f32, v.1 as f32]).collect();
    (Flow { speed }, vectors)
}

impl Flow {
    /// How strongly the current sweeps a porous slot: the mean speed of its water neighbours,
    /// or 0 for a buried slot and for a rock inside.
    pub fn exposure(&self, grid: &Grid, slot: usize) -> f64 {
        self.exposure_open(grid, slot, &[])
    }

    /// `exposure`, counting only neighbours that are open water (`Grid::is_open`).
    pub fn exposure_open(&self, grid: &Grid, slot: usize, filled: &[bool]) -> f64 {
        if grid.is_inside(slot) {
            return 0.0;
        }
        let (x, y) = grid.slot_xy(slot);
        let (mut sum, mut count) = (0.0, 0.0);
        for (nx, ny) in grid.neighbours(x, y) {
            if grid.is_open(nx, ny, filled) {
                sum += self.speed[ny * grid.w + nx] as f64;
                count += 1.0;
            }
        }
        if count == 0.0 { 0.0 } else { sum / count }
    }
}

/// The fastest current of every row of the slice, over its water cells. A row without water
/// takes the value of the nearest row above that has water (0 if there is none). The front
/// layer has no flow field of its own: its water is open water, and it moves as the fastest
/// of the slice's water of the same row.
pub fn row_speed(grid: &Grid, flow: &Flow) -> Vec<f64> {
    row_speed_open(grid, flow, &[])
}

/// `row_speed` over the open water cells only (`Grid::is_open`).
pub fn row_speed_open(grid: &Grid, flow: &Flow, filled: &[bool]) -> Vec<f64> {
    let mut out = Vec::with_capacity(grid.h);
    let mut above = 0.0;
    for y in 0..grid.h {
        let mut fastest: Option<f64> = None;
        for x in 0..grid.w {
            if grid.is_open(x, y, filled) {
                fastest = Some(fastest.unwrap_or(0.0).max(flow.speed[y * grid.w + x] as f64));
            }
        }
        if let Some(v) = fastest {
            above = v;
        }
        out.push(above);
    }
    out
}

/// The vector of the fastest open water cell of every row of the slice (by `flow.speed`), as
/// `row_speed_open` takes the speed. A row without water takes the value of the nearest row
/// above that has water (`[0, 0]` if there is none).
pub fn row_current_open(grid: &Grid, flow: &Flow, current: &[[f32; 2]], filled: &[bool]) -> Vec<[f32; 2]> {
    let mut out = Vec::with_capacity(grid.h);
    let mut above = [0.0; 2];
    for y in 0..grid.h {
        let mut fastest: Option<(f32, usize)> = None;
        for x in 0..grid.w {
            let i = y * grid.w + x;
            if grid.is_open(x, y, filled) && fastest.is_none_or(|(s, _)| flow.speed[i] > s) {
                fastest = Some((flow.speed[i], i));
            }
        }
        if let Some((_, i)) = fastest {
            above = current[i];
        }
        out.push(above);
    }
    out
}

/// The current of the front layer `front` as a flow field: every water cell moves with the
/// fastest current of its row in the slice (`row_speed`).
pub fn front_flow(front: &Grid, rows: &[f64]) -> Flow {
    front_flow_open(front, rows, &[])
}

/// `front_flow` around corals: a water cell that `filled` marks holds no current.
pub fn front_flow_open(front: &Grid, rows: &[f64], filled: &[bool]) -> Flow {
    let speed = (0..front.w * front.h)
        .map(|i| if front.is_open(i % front.w, i / front.w, filled) { rows[i / front.w] as f32 } else { 0.0 })
        .collect();
    Flow { speed }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{CellKind, Grid};

    use crate::testutil::{POCKET, pocket_grid};

    fn water_speeds(g: &Grid, f: &Flow) -> Vec<f64> {
        (0..g.w * g.h).filter(|i| g.kind(i % g.w, i / g.w) == CellKind::Water).map(|i| f.speed[i] as f64).collect()
    }

    /// Not a test: times `compute_flow` for the reference tank, once, on demand.
    #[test]
    #[ignore]
    fn long_flow_of_the_reference_tank_is_timed() {
        let g = crate::layout::generate_layout(&crate::config::WorldConfig::reference(7));
        let started = std::time::Instant::now();
        let f = compute_flow(&g, &default_pumps(&g), 0.01, 0.10);
        println!("compute_flow, reference tank {} x {}: {:.0} ms", g.w, g.h, started.elapsed().as_secs_f64() * 1e3);
        assert!(f.speed.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn the_vectors_have_the_speeds_length() {
        let g = pocket_grid();
        let (f, v) = compute_current_open(&g, &[], &default_pumps(&g), 0.01, 0.10);
        assert_eq!(v.len(), g.w * g.h);
        assert_eq!(f, compute_flow_open(&g, &[], &default_pumps(&g), 0.01, 0.10));
        let mut moving = 0;
        for i in 0..g.w * g.h {
            let length = ((v[i][0] as f64).powi(2) + (v[i][1] as f64).powi(2)).sqrt();
            assert!((length - f.speed[i] as f64).abs() < 1e-6, "cell {i}");
            if g.kind(i % g.w, i / g.w) != CellKind::Water {
                assert_eq!(v[i], [0.0, 0.0]);
            } else if f.speed[i] > 0.0 {
                moving += 1;
            }
        }
        assert!(moving > 0);
    }

    #[test]
    fn the_flow_goes_around_filled_cells() {
        let g = crate::testutil::fixture().grid;
        let pumps = default_pumps(&g);
        let open = compute_flow(&g, &pumps, 0.01, 0.10);
        // no mask and an all-false mask are the plain flow
        assert_eq!(compute_flow_open(&g, &[], &pumps, 0.01, 0.10).speed, open.speed);
        assert_eq!(compute_flow_open(&g, &vec![false; g.w * g.h], &pumps, 0.01, 0.10).speed, open.speed);
        // a wall of filled cells, three wide, across the water column where it flows
        let i = (0..g.w * g.h)
            .find(|i| {
                i % g.w > 10 && i / g.w > 10 && g.kind(i % g.w, i / g.w) == CellKind::Water && open.speed[*i] > 0.0
            })
            .unwrap();
        let mut filled = vec![false; g.w * g.h];
        for j in [i, i + 1, i + 2] {
            assert_eq!(g.kind(j % g.w, j / g.w), CellKind::Water);
            filled[j] = true;
        }
        let around = compute_flow_open(&g, &filled, &pumps, 0.01, 0.10);
        for j in [i, i + 1, i + 2] {
            assert_eq!(around.speed[j], 0.0);
        }
        assert_ne!(around.speed, open.speed);
        // a filled pump cell still pumps
        let mut at_pump = vec![false; g.w * g.h];
        at_pump[pumps[0].y * g.w + pumps[0].x] = true;
        let pumped = compute_flow_open(&g, &at_pump, &pumps, 0.01, 0.10);
        assert!(pumped.speed.iter().all(|v| v.is_finite()));
        assert!(pumped.speed.iter().any(|v| *v > 0.0));
        // exposure and the rows' speeds leave filled cells out
        let slot = (0..g.n_porous()).find(|s| g.water_faces(*s) == 1 && g.open_above(*s)).unwrap();
        let (x, y) = g.slot_xy(slot);
        let mut above = vec![false; g.w * g.h];
        above[(y - 1) * g.w + x] = true;
        assert!(open.exposure(&g, slot) > 0.0);
        assert_eq!(open.exposure_open(&g, slot, &above), 0.0);
        assert_eq!(g.water_faces_open(slot, &above), 0);
        assert!(!g.open_above_open(slot, &above));
        let rows = row_speed_open(&g, &around, &filled);
        let row = i / g.w;
        let fastest = (0..g.w)
            .filter(|x| g.is_open(*x, row, &filled))
            .map(|x| around.speed[row * g.w + x] as f64)
            .fold(0.0, f64::max);
        assert_eq!(rows[row], fastest);
    }

    #[test]
    fn sheltered_pocket_is_slow() {
        let g = pocket_grid();
        let f = compute_flow(&g, &default_pumps(&g), 0.01, 0.10);
        let mut speeds = water_speeds(&g, &f);
        let mean = speeds.iter().sum::<f64>() / speeds.len() as f64;
        speeds.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = speeds[speeds.len() / 2];
        assert!((f.speed[g.w * POCKET.1 + POCKET.0] as f64) < 0.1 * median);
        assert!((mean - 0.10).abs() < 0.011, "mean {mean}");
        for i in 0..g.w * g.h {
            if g.kind(i % g.w, i / g.w) != CellKind::Water {
                assert_eq!(f.speed[i], 0.0);
            }
        }
        assert!(f.speed.iter().all(|s| s.is_finite() && *s >= 0.0));
    }

    /// With only a pump and a drain the water stood still at most surfaces. The roll a
    /// wavemaker drives must sweep them: at least 2 cm/s at half of all surface cells of a tank
    /// `len` cells long.
    fn water_moves_along_most_rock_and_sand_of(len: usize, seed: u64) {
        let g = crate::layout::generate_layout(&crate::config::WorldConfig { length_cells: len, depth_m: 0.5, seed });
        let f = compute_flow(&g, &default_pumps(&g), 0.01, 0.10);
        let mut swept: Vec<f64> =
            (0..g.n_porous()).filter(|&s| g.water_faces(s) > 0).map(|s| f.exposure(&g, s)).collect();
        swept.sort_by(|a, b| a.total_cmp(b));
        let median = swept[swept.len() / 2];
        assert!(median >= 0.02, "tank of {len} cells: median speed at surfaces {median} m/s");
    }

    #[test]
    fn water_moves_along_most_rock_and_sand() {
        water_moves_along_most_rock_and_sand_of(75, 11);
    }

    #[test]
    #[ignore = "long: the roll sweeps most surfaces of the reference tank too (its flow field takes a quarter of a minute)"]
    fn long_water_moves_along_most_rock_and_sand_of_the_reference_tank() {
        water_moves_along_most_rock_and_sand_of(216, 7);
    }

    #[test]
    fn the_roll_alone_has_the_asked_mean_speed() {
        let g = pocket_grid();
        let f = compute_flow(&g, &default_pumps(&g), 0.0, 0.10);
        let speeds = water_speeds(&g, &f);
        let mean = speeds.iter().sum::<f64>() / speeds.len() as f64;
        assert!((mean - 0.10).abs() < 1e-4, "mean {mean}");
    }

    #[test]
    fn flow_is_deterministic() {
        let g = pocket_grid();
        let a = compute_flow(&g, &default_pumps(&g), 0.01, 0.10);
        let b = compute_flow(&g, &default_pumps(&g), 0.01, 0.10);
        assert_eq!(a.speed, b.speed);
    }

    #[test]
    fn exposure_is_lower_inside_the_pocket() {
        let g = pocket_grid();
        let f = compute_flow(&g, &default_pumps(&g), 0.01, 0.10);
        let inside = g.slot(30, 30).unwrap(); // cup floor, facing the pocket
        let outside = g.slot(30, 37).unwrap(); // sand below the cup, facing open water
        // The pocket is 5 cells (30 mm) wide: with a reach of 1 cell the wavemaker drives part
        // of it, so its floor is sheltered by about half, where 3 mm cells gave a fifth.
        assert!(f.exposure(&g, inside) < 0.5 * f.exposure(&g, outside));
        let buried = g.slot(30, 39).unwrap();
        assert_eq!(f.exposure(&g, buried), 0.0);
        // a rock inside has no face, so no current reaches it
        let rock = g.slot(24, 25).unwrap();
        assert!(f.exposure(&g, rock) > 0.0);
        assert_eq!(f.exposure(&g, g.inside_of(rock).unwrap()), 0.0);
    }

    #[test]
    fn a_row_without_water_takes_the_speed_above() {
        use CellKind::{Rock as R, Sand as S, Water as W};
        // row 0: water at 0.2 and 0.4; row 1: all rock; row 2: one water cell at 0.1; row 3: sand
        let g = Grid::new(2, 4, vec![W, W, R, R, W, R, S, S]);
        let f = Flow { speed: vec![0.2, 0.4, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0] };
        let rows = row_speed(&g, &f);
        // the fastest of a row's water, not its mean
        let want = [0.4, 0.4, 0.1, 0.1];
        for (got, want) in rows.iter().zip(want) {
            assert!((got - want).abs() < 1e-7, "{rows:?}");
        }
        // a tank with rock in its top row: nothing above, so 0
        let top = Grid::new(1, 2, vec![R, W]);
        assert_eq!(row_speed(&top, &Flow { speed: vec![0.0, 0.5] }), vec![0.0, 0.5]);
        // the front layer's water takes its row's value, its sand none
        let front = Grid::new(2, 4, vec![W, W, W, W, W, W, S, S]);
        let ff = front_flow(&front, &rows);
        assert_eq!(ff.speed, vec![0.4f32, 0.4, 0.4, 0.4, 0.1, 0.1, 0.0, 0.0]);
    }

    #[test]
    fn default_pumps_sit_in_water_and_balance() {
        let g = pocket_grid();
        let pumps = default_pumps(&g);
        assert_eq!(pumps.len(), 2);
        assert!(pumps.iter().all(|p| g.kind(p.x, p.y) == CellKind::Water));
        assert!(pumps.iter().map(|p| p.strength).sum::<f64>().abs() < 1e-12);
    }
}
