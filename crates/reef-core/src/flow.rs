//! The pumps, and a layer's table of current speeds as the exchange with rock and sand reads it.
//!
//! The current itself is computed in three dimensions, once per aquarium (`crate::current`).
//! What rock, sand and settling particles need of it is a speed for every cell of their own
//! layer: `Flow` is that table, taken from the current's slabs of the layer, with the cells
//! corals fill counted as still. It is derived, not saved.

use serde::{Deserialize, Serialize};

use crate::current::Current;
use crate::grid::{CellKind, Grid};

/// A point where water enters (positive strength) or leaves (negative) the tank.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pump {
    pub x: usize,
    pub y: usize,
    pub strength: f64,
}

/// Current speed in m/s for every cell of a layer; 0 in rock and sand and in cells corals fill.
#[derive(Clone, Debug, PartialEq)]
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

impl Flow {
    /// The speeds of a layer whose cells are `grid`: the mean over the current's `slabs` at
    /// every water cell; 0 in rock and sand and where `filled` marks a cell corals fill (an
    /// empty slice marks none).
    pub fn of_band(current: &Current, slabs: std::ops::Range<usize>, grid: &Grid, filled: &[bool]) -> Flow {
        let (w, h) = (current.w, current.h);
        let mut speed = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let open = grid.is_open(x, y, filled);
                speed.push(if open { current.band_speed(slabs.clone(), x, y, None) } else { 0.0 });
            }
        }
        Flow { speed }
    }

    /// How strongly the current sweeps a porous slot: the mean speed of its water neighbours,
    /// or 0 for a buried slot and for a rock inside.
    pub fn exposure(&self, grid: &Grid, slot: usize) -> f64 {
        self.exposure_open(grid, slot, &[])
    }

    /// `exposure`, counting only neighbours that are open water (`Grid::is_open`).
    pub fn exposure_open(&self, grid: &Grid, slot: usize, filled: &[bool]) -> f64 {
        if grid.is_hidden(slot) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::current::{ROCK_SLABS, SLABS};

    const W: CellKind = CellKind::Water;
    const R: CellKind = CellKind::Rock;

    #[test]
    fn default_pumps_stand_in_water() {
        let g = Grid::new(4, 6, vec![W; 24]);
        let pumps = default_pumps(&g);
        assert_eq!(pumps.len(), 2);
        assert!((pumps[0].strength + pumps[1].strength).abs() < 1e-12);
        assert!(pumps.iter().all(|p| g.kind(p.x, p.y) == W));
    }

    #[test]
    fn a_layers_speeds_are_the_mean_of_its_slabs_and_still_where_filled() {
        let mut c = Current::still(2, 1);
        for (k, s) in ROCK_SLABS.enumerate() {
            c.v[s * 2] = [0.1 * (k + 1) as f32, 0.0, 0.0];
            c.v[s * 2 + 1] = [0.0, 0.3, 0.0];
        }
        assert_eq!(c.v.len(), SLABS * 2);
        let water = Grid::new(2, 1, vec![W, W]);
        let open = Flow::of_band(&c, ROCK_SLABS, &water, &[]);
        assert!((open.speed[0] - 0.2).abs() < 1e-6 && (open.speed[1] - 0.3).abs() < 1e-6);
        let filled = Flow::of_band(&c, ROCK_SLABS, &water, &[false, true]);
        assert_eq!(filled.speed, [open.speed[0], 0.0]);
        let rock = Flow::of_band(&c, ROCK_SLABS, &Grid::new(2, 1, vec![R, W]), &[]);
        assert_eq!(rock.speed, [0.0, open.speed[1]]);
    }

    #[test]
    fn exposure_is_the_mean_speed_of_the_open_neighbours() {
        // rock in the middle of a row of water
        let g = Grid::new(3, 1, vec![W, R, W]);
        let flow = Flow { speed: vec![0.2, 0.0, 0.4] };
        let slot = g.slot(1, 0).unwrap();
        assert!((flow.exposure(&g, slot) - 0.3).abs() < 1e-6);
        assert!((flow.exposure_open(&g, slot, &[true, false, false]) - 0.4).abs() < 1e-6);
    }
}
