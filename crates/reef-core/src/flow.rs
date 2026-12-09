//! The pumps, and a layer's table of current speeds as the exchange with rock and sand reads it.
//!
//! The current itself is solved in three dimensions once a tank day (`crate::hydro`).
//! What rock, sand and settling particles need of it is a speed for every cell of their own
//! layer: `Flow` is that table, taken from the current's slabs of the layer. It is derived,
//! not saved.

use serde::{Deserialize, Serialize};

use crate::config::{CELL_M, WorldConfig};
use crate::current::Current;
use crate::grid::{CellKind, Grid};
use crate::params::Hydro;

/// What a pump does to the water.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PumpKind {
    /// The return from the sump: brings water in as a jet.
    Return,
    /// The overflow to the sump: takes out what the return brings.
    Overflow,
    /// A stream turbine: pushes water without bringing or taking any.
    Turbine,
}

/// A pump: where it stands, which way it points and how much water it moves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pump {
    pub kind: PumpKind,
    /// Environment cell along the tank and down.
    pub x: usize,
    pub y: usize,
    /// Share of the tank's depth, 0 at the front glass.
    pub depth: f32,
    /// Unit vector of the jet: x along the tank, y down, z to the back glass.
    pub dir: [f32; 3],
    /// Water moved, m³/s; negative for the overflow, which takes it out.
    pub rate_m3_s: f64,
}

/// Current speed in m/s for every cell of a layer; 0 in rock and sand.
#[derive(Clone, Debug, PartialEq)]
pub struct Flow {
    pub speed: Vec<f32>,
}

/// The depth share at the middle of the back layer and of the front layer.
const BACK_MIDDLE: f32 = (crate::config::FRONT_SHARE + crate::config::ROCK_SHARE + crate::config::BACK_SHARE / 2.0) as f32;
const FRONT_MIDDLE: f32 = (crate::config::FRONT_SHARE / 2.0) as f32;
/// The depth share at which the page draws the rock layer (`config::DRAW_DEPTH`).
const ROCK_MIDDLE: f32 = crate::config::DRAW_DEPTH[0] as f32;

/// The pumps of a new tank: the three jets (`three_jets`) and the upper turbine
/// (`upper_turbine`).
pub fn default_pumps(rock: &Grid, front: &Grid, cfg: &WorldConfig, p: &Hydro) -> Vec<Pump> {
    let mut pumps = three_jets(rock, front, cfg, p);
    pumps.push(upper_turbine(rock, cfg, p));
    pumps
}

/// The three jets of a tank of formats 13 and 14, after the owner's picture of a real tank:
/// the return nozzle near the surface on the left wall behind the rock, pointing right along
/// the surface; the overflow at the top right; a stream turbine low on the right wall in the
/// front layer, pointing left along the bottom. So the water comes in along the top, goes down
/// the right side and is driven back along the bottom. Rates from the turnovers of `p`.
pub fn three_jets(rock: &Grid, front: &Grid, cfg: &WorldConfig, p: &Hydro) -> Vec<Pump> {
    let volume_m3 = cfg.gross_litres() / 1000.0;
    let ret = p.return_turnover_per_h * volume_m3 / 3600.0;
    let turbine = p.turbine_turnover_per_h * volume_m3 / 3600.0;
    let (w, h) = (rock.w, rock.h);
    // the return: a tenth of the water's height below the surface (the back layer is water)
    let water_rows = (0..h).filter(|&y| rock.kind(w / 2, y) != CellKind::Sand).count().max(1);
    let ret_y = (water_rows / 10).clamp(1.min(h - 1), h - 1);
    // the turbine: its outlet's lower edge just above the front sand at the right wall
    let tx = w.saturating_sub(2);
    let sand_top = (0..h).find(|&y| front.kind(tx, y) != CellKind::Water).unwrap_or(h);
    let half = (p.turbine_m / CELL_M / 2.0).ceil() as usize;
    let mut ty = sand_top.saturating_sub(1 + half);
    while ty > 0 && front.kind(tx, ty) != CellKind::Water {
        ty -= 1;
    }
    vec![
        Pump { kind: PumpKind::Return, x: 1.min(w - 1), y: ret_y, depth: BACK_MIDDLE, dir: [1.0, 0.0, 0.0], rate_m3_s: ret },
        // the overflow sits in row 1: its centre is 9 mm below the surface
        Pump {
            kind: PumpKind::Overflow,
            x: w.saturating_sub(2),
            y: 1.min(h - 1),
            depth: BACK_MIDDLE,
            dir: [1.0, 0.0, 0.0],
            rate_m3_s: -ret,
        },
        Pump { kind: PumpKind::Turbine, x: tx, y: ty, depth: FRONT_MIDDLE, dir: [-1.0, 0.0, 0.0], rate_m3_s: turbine },
    ]
}

/// The upper stream turbine (owner, 2026-12-09): on the left wall in the middle of the rock
/// layer's depth, pointing right across the rock tops, its outlet's lower edge two cells above
/// the rockscape's highest row, its top edge at least a row under the surface; where rock
/// stands at the wall in that row, at the first water along it. Its rate is
/// `upper_turnover_per_h` tank volumes an hour, its outlet `turbine_m` wide.
pub fn upper_turbine(rock: &Grid, cfg: &WorldConfig, p: &Hydro) -> Pump {
    let (w, h) = (rock.w, rock.h);
    let half = (p.turbine_m / CELL_M / 2.0).ceil() as usize;
    let top = (0..h).find(|&y| (0..w).any(|x| rock.kind(x, y) == CellKind::Rock)).unwrap_or(h);
    let ty = top.saturating_sub(2 + half).max(half + 1).min(h - 1);
    let tx = (1.min(w - 1)..w).find(|&x| rock.kind(x, ty) == CellKind::Water).unwrap_or(1.min(w - 1));
    let rate = p.upper_turnover_per_h * cfg.gross_litres() / 1000.0 / 3600.0;
    Pump { kind: PumpKind::Turbine, x: tx, y: ty, depth: ROCK_MIDDLE, dir: [1.0, 0.0, 0.0], rate_m3_s: rate }
}

/// The overflow's cell, if the tank has one.
pub fn overflow_of(pumps: &[Pump]) -> Option<(usize, usize)> {
    pumps.iter().find(|p| p.kind == PumpKind::Overflow).map(|p| (p.x, p.y))
}

impl Flow {
    /// The speeds of a layer whose cells are `grid`: the mean over the current's `slabs` at
    /// every water cell; 0 in rock and sand. Corals are in the current itself (the day's
    /// solve slows the water in and around them), so a cell they fill keeps its speed.
    pub fn of_band(current: &Current, slabs: std::ops::Range<usize>, grid: &Grid) -> Flow {
        let (w, h) = (current.w, current.h);
        let mut speed = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let open = grid.kind(x, y) == CellKind::Water;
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
    use crate::params::Params;

    const W: CellKind = CellKind::Water;
    const R: CellKind = CellKind::Rock;

    /// A slice of `w` x `h` cells with `sand` rows of sand and a block of rock at the left,
    /// and its front grid.
    fn tank(w: usize, h: usize, sand: usize) -> (Grid, Grid) {
        let mut kinds = vec![W; w * h];
        for y in 0..h {
            for x in 0..w {
                if y >= h - sand {
                    kinds[y * w + x] = CellKind::Sand;
                } else if x < 6 && y > h / 3 {
                    kinds[y * w + x] = R;
                }
            }
        }
        let g = Grid::new(w, h, kinds);
        let front = crate::layout::front_bed(&g);
        (g, front)
    }

    #[test]
    fn default_pumps_follow_the_owners_tank() {
        let (g, front) = tank(60, 90, 8);
        let cfg = WorldConfig { length_cells: 60, depth_m: 0.5, seed: 1 };
        let p = Params::default_params().hydro;
        let pumps = default_pumps(&g, &front, &cfg, &p);
        assert_eq!(pumps.len(), 4);
        assert_eq!(pumps[..3], three_jets(&g, &front, &cfg, &p), "the three jets, then the upper turbine");
        let water_rows = (0..g.h).filter(|&y| g.kind(g.w / 2, y) != CellKind::Sand).count();
        let volume = cfg.gross_litres() / 1000.0;
        let ret = pumps.iter().find(|q| q.kind == PumpKind::Return).unwrap();
        let over = pumps.iter().find(|q| q.kind == PumpKind::Overflow).unwrap();
        let turb = pumps.iter().find(|q| q.kind == PumpKind::Turbine).unwrap();
        // the return: in the top fifth of the water at the left wall, behind the rock layer,
        // pointing right along the surface
        assert!(ret.y < water_rows / 5 && ret.x <= 2 && ret.depth > 0.80, "{ret:?}");
        assert_eq!(ret.dir, [1.0, 0.0, 0.0]);
        assert!((ret.rate_m3_s - p.return_turnover_per_h * volume / 3600.0).abs() < 1e-15);
        // the overflow at the top right takes out what the return brings
        assert!(over.x >= g.w - 3 && over.y <= 1, "{over:?}");
        assert_eq!(over.rate_m3_s, -ret.rate_m3_s);
        // the turbine: low at the right wall, in the front layer where the water passes the
        // rockscape, pointing left along the bottom
        assert!(turb.y >= g.h - water_rows / 5 - 8 && turb.x >= g.w - 3 && turb.depth < 0.30, "{turb:?}");
        assert_eq!(turb.dir, [-1.0, 0.0, 0.0]);
        assert!((turb.rate_m3_s - p.turbine_turnover_per_h * volume / 3600.0).abs() < 1e-15);
        // every pump stands in water: the front grid's for the turbine
        assert_eq!(front.kind(turb.x, turb.y), W);
        assert!(pumps.iter().all(|q| g.kind(q.x, q.y) == W || q.depth > 0.80 || q.depth < 0.30));
        // the turbine's outlet stays clear of the front sand
        let outlet_cells = (p.turbine_m / crate::config::CELL_M / 2.0).ceil() as usize;
        assert!(turb.y + outlet_cells < g.h - 8, "{turb:?}");
        // the upper turbine (owner, 2026-12-09): high on the left wall in the middle of the
        // rock layer, pointing right, its outlet's lower edge two cells above the highest rock
        let up = &pumps[3];
        assert_eq!(up.kind, PumpKind::Turbine);
        let top = (0..g.h).find(|&y| (0..g.w).any(|x| g.kind(x, y) == R)).unwrap();
        assert!(up.x <= 1 && (0.3..0.8).contains(&up.depth), "{up:?}");
        assert_eq!(up.dir, [1.0, 0.0, 0.0]);
        assert_eq!(up.y + outlet_cells, top - 2, "{up:?}");
        assert!(up.y > outlet_cells && g.kind(up.x, up.y) == W, "below the surface, in water: {up:?}");
        assert!((up.rate_m3_s - p.upper_turnover_per_h * volume / 3600.0).abs() < 1e-15);
    }

    #[test]
    fn the_upper_turbine_stays_under_the_surface_and_out_of_rock() {
        // rock up to the second row at the left wall: the outlet is held below the surface
        let mut kinds = vec![W; 30 * 40];
        for y in 2..40 {
            for x in 0..4 {
                kinds[y * 30 + x] = R;
            }
        }
        let g = Grid::new(30, 40, kinds);
        let front = crate::layout::front_bed(&g);
        let cfg = WorldConfig { length_cells: 30, depth_m: 0.5, seed: 1 };
        let p = Params::default_params().hydro;
        let up = upper_turbine(&g, &cfg, &p);
        let half = (p.turbine_m / CELL_M / 2.0).ceil() as usize;
        // its outlet's top edge one row under the surface, and it moves along its row off the
        // rock to the first water
        assert_eq!((up.x, up.y), (4, half + 1), "{up:?}");
        let _ = front;
    }

    #[test]
    fn a_layers_speeds_are_the_mean_of_its_slabs_and_still_in_rock() {
        let mut c = Current::still(2, 1);
        for (k, s) in ROCK_SLABS.enumerate() {
            c.v[s * 2] = [0.1 * (k + 1) as f32, 0.0, 0.0];
            c.v[s * 2 + 1] = [0.0, 0.3, 0.0];
        }
        assert_eq!(c.v.len(), SLABS * 2);
        let water = Grid::new(2, 1, vec![W, W]);
        let open = Flow::of_band(&c, ROCK_SLABS, &water);
        assert!((open.speed[0] - 0.2).abs() < 1e-6 && (open.speed[1] - 0.3).abs() < 1e-6);
        let rock = Flow::of_band(&c, ROCK_SLABS, &Grid::new(2, 1, vec![R, W]));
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
