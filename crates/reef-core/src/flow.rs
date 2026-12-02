//! The steady current that pumps drive around rock and sand.
//!
//! This is potential flow, not a fluid solver: a pump outlet is a source, the overflow a sink,
//! and water takes the smoothest path between them that passes no solid. It is computed once
//! per layout and gives each place a current speed, which is what the rest of the simulation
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
    vec![
        Pump { x: 1, y, strength: 1.0 },
        Pump { x: grid.w - 2, y: 2.min(grid.h - 1), strength: -1.0 },
    ]
}

const MAX_SWEEPS: usize = 20_000;
const TOLERANCE: f64 = 1e-7;
/// Over-relaxation factor; plain Gauss–Seidel needs far more sweeps on a grid this size.
const OMEGA: f64 = 1.9;

/// Solves for the flow and scales it so the mean speed over water cells is `mean_flow`.
pub fn compute_flow(grid: &Grid, pumps: &[Pump], mean_flow: f64) -> Flow {
    let (w, h) = (grid.w, grid.h);
    let water: Vec<bool> = grid.kinds_bytes().iter().map(|k| *k == CellKind::Water as u8).collect();
    let mut source = vec![0.0f64; w * h];
    for p in pumps {
        source[p.y * w + p.x] += p.strength;
    }
    // Water neighbours of every cell, in a fixed order.
    let neighbours = |i: usize| {
        let (x, y) = (i % w, i / w);
        [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then(|| i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then(|| i + w),
        ]
    };
    // Laplace's equation for the potential, with no flow through anything solid.
    let mut phi = vec![0.0f64; w * h];
    for _ in 0..MAX_SWEEPS {
        let mut largest_change = 0.0f64;
        for i in 0..w * h {
            if !water[i] {
                continue;
            }
            let (mut sum, mut count) = (0.0, 0.0);
            for n in neighbours(i).into_iter().flatten() {
                if water[n] {
                    sum += phi[n];
                    count += 1.0;
                }
            }
            if count == 0.0 {
                continue;
            }
            let change = OMEGA * ((sum + source[i]) / count - phi[i]);
            phi[i] += change;
            largest_change = largest_change.max(change.abs());
        }
        if largest_change < TOLERANCE {
            break;
        }
    }
    // Speed from the flow through each cell's faces; a solid face carries none.
    let mut speed = vec![0.0f64; w * h];
    let (mut total, mut n_water) = (0.0, 0usize);
    for i in 0..w * h {
        if !water[i] {
            continue;
        }
        let face = |n: Option<usize>| match n {
            Some(n) if water[n] => phi[n] - phi[i],
            _ => 0.0,
        };
        let [left, right, up, down] = neighbours(i);
        let ux = 0.5 * (face(right) - face(left));
        let uy = 0.5 * (face(down) - face(up));
        speed[i] = (ux * ux + uy * uy).sqrt();
        total += speed[i];
        n_water += 1;
    }
    let scale = if total > 0.0 { mean_flow * n_water as f64 / total } else { 0.0 };
    Flow { speed: speed.into_iter().map(|s| (s * scale) as f32).collect() }
}

impl Flow {
    /// How strongly the current sweeps a porous slot: the mean speed of its water neighbours,
    /// or 0 for a buried slot.
    pub fn exposure(&self, grid: &Grid, slot: usize) -> f64 {
        let (x, y) = grid.slot_xy(slot);
        let (mut sum, mut count) = (0.0, 0.0);
        for (nx, ny) in grid.neighbours(x, y) {
            if grid.kind(nx, ny) == CellKind::Water {
                sum += self.speed[ny * grid.w + nx] as f64;
                count += 1.0;
            }
        }
        if count == 0.0 { 0.0 } else { sum / count }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{CellKind, Grid};

    const POCKET: (usize, usize) = (30, 26);

    /// A 60 x 40 tank with a sand floor and a rock cup whose only opening is one cell wide.
    fn pocket_grid() -> Grid {
        let (w, h) = (60, 40);
        let mut kinds = vec![CellKind::Water; w * h];
        for y in 37..h {
            for x in 0..w {
                kinds[y * w + x] = CellKind::Sand;
            }
        }
        // Walls two cells thick around an interior of x 26..=34, y 21..=29; opening at x = 30.
        for y in 19..=31 {
            for x in 24..=36 {
                let interior = (26..=34).contains(&x) && (21..=29).contains(&y);
                let opening = x == 30 && y < 21;
                if !interior && !opening {
                    kinds[y * w + x] = CellKind::Rock;
                }
            }
        }
        Grid::new(w, h, kinds)
    }

    fn water_speeds(g: &Grid, f: &Flow) -> Vec<f64> {
        (0..g.w * g.h)
            .filter(|i| g.kind(i % g.w, i / g.w) == CellKind::Water)
            .map(|i| f.speed[i] as f64)
            .collect()
    }

    #[test]
    fn sheltered_pocket_is_slow() {
        let g = pocket_grid();
        let f = compute_flow(&g, &default_pumps(&g), 0.10);
        let mut speeds = water_speeds(&g, &f);
        let mean = speeds.iter().sum::<f64>() / speeds.len() as f64;
        speeds.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = speeds[speeds.len() / 2];
        assert!((f.speed[g.w * POCKET.1 + POCKET.0] as f64) < 0.1 * median);
        assert!((mean - 0.10).abs() < 1e-4, "mean {mean}");
        for i in 0..g.w * g.h {
            if g.kind(i % g.w, i / g.w) != CellKind::Water {
                assert_eq!(f.speed[i], 0.0);
            }
        }
        assert!(f.speed.iter().all(|s| s.is_finite() && *s >= 0.0));
    }

    #[test]
    fn flow_is_deterministic() {
        let g = pocket_grid();
        let a = compute_flow(&g, &default_pumps(&g), 0.10);
        let b = compute_flow(&g, &default_pumps(&g), 0.10);
        assert_eq!(a.speed, b.speed);
    }

    #[test]
    fn exposure_is_lower_inside_the_pocket() {
        let g = pocket_grid();
        let f = compute_flow(&g, &default_pumps(&g), 0.10);
        let inside = g.slot(30, 30).unwrap(); // cup floor, facing the pocket
        let outside = g.slot(30, 37).unwrap(); // sand below the cup, facing open water
        assert!(f.exposure(&g, inside) < 0.2 * f.exposure(&g, outside));
        let buried = g.slot(30, 39).unwrap();
        assert_eq!(f.exposure(&g, buried), 0.0);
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
