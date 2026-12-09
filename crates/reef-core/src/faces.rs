//! How much light the front face of the rock receives, cell by cell.
//!
//! The rock layer is seen from the front: each rock cell has a face to the water in front of
//! it. How much light that face gets depends on which way it points and on what stands
//! between it and the water surface. The face's shape is estimated from the rock's outline:
//! the outline is inflated into a rounded body (a Poisson solve, `∇²u = −1` inside the rock,
//! `u = 0` where it meets water, no flow across sand and glass; the face lies at
//! `z = 2√u`, so a disc becomes a hemisphere), and no body reaches farther from the layer's
//! middle than half the layer's depth. The face's tilt follows from the slope of that
//! surface, and the back half of each body mirrors the front.
//!
//! The light reaching a face is the lamp's direct light plus light scattered in the water:
//! - Direct light has entered through the water surface, so after refraction every ray lies
//!   within `asin(1 / 1.34)` of the vertical (Snell's window). Within that cone it is weighted
//!   by `cos² θ`, like a broad LED beam. A ray counts if it reaches the surface without
//!   passing through rock or sand.
//! - Scattered light comes evenly from the whole upper half of the sky. It is the share
//!   `scatter` of the light (`LightParams::scatter`).
//!
//! The glass mirrors every ray: a ray of the direct light meets a pane at more than 41° from
//! the pane's normal, past the critical angle of water against air, and is turned back
//! whole; for the scattered light the same is taken to hold. So the walls take no light,
//! as the open water's light (`light::row_profile`) assumes. A film on the inside of the
//! front pane is the exception: it absorbs the rays before they reach the glass, and is lit
//! as an open vertical face (`vertical_share`).
//!
//! The face's share is the light it receives as a share of what a level surface with nothing
//! above it receives at the same depth: 1 for an open level top, about 0.27 for an open
//! vertical face, less under an overhang. It depends only on the shapes, so it is computed
//! once, when the tank is made or loaded and when the rock layer gains rock, and not saved.

use crate::config::{BACK_SHARE, CELL_M, FINE, Layer, WorldConfig};
use crate::grid::{CellKind, Grid};
use crate::light::N_BANDS;
use rayon::prelude::*;

/// Refractive index of sea water: rays entering through the surface stay within
/// `asin(1 / WATER_INDEX)` of the vertical.
const WATER_INDEX: f64 = 1.34;
/// The exponent `m` of the direct beam's weight `cosᵐ θ` within Snell's window. 2 suits a
/// broad LED fixture; an assumption.
const BEAM_EXPONENT: i32 = 2;
/// Directions sampled per light, as polar rings by azimuth steps.
const RINGS: usize = 8;
const AZIMUTHS: usize = 24;
/// Step of the ray march, in environment cells.
const STEP: f64 = 0.5;

/// The face share of every cell of the rock layer, on the environment's cells: `None` where
/// the cell is not rock.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FaceShares {
    w: usize,
    share: Vec<Option<f32>>,
}

/// One sampled direction: unit vector (x right, y up, z towards the viewer) and its weight.
struct Dir {
    d: [f64; 3],
    weight: f64,
}

/// `RINGS · AZIMUTHS` directions around the vertical up to the polar angle `max`, each
/// weighted by its solid angle times `cosᵐ θ`; and the irradiance they give a level surface.
fn directions(max: f64, m: i32) -> (Vec<Dir>, f64) {
    let mut dirs = Vec::with_capacity(RINGS * AZIMUTHS);
    let mut level = 0.0;
    for i in 0..RINGS {
        let theta = (i as f64 + 0.5) / RINGS as f64 * max;
        let weight = theta.cos().powi(m) * theta.sin();
        for j in 0..AZIMUTHS {
            let phi = (j as f64 + 0.5) / AZIMUTHS as f64 * std::f64::consts::TAU;
            let d = [theta.sin() * phi.cos(), theta.cos(), theta.sin() * phi.sin()];
            level += weight * d[1];
            dirs.push(Dir { d, weight });
        }
    }
    (dirs, level)
}

/// The light an open, unshaded vertical face receives as a share of what a level open surface
/// receives, by the same direct beam and even sky as `FaceShares::compute`, with the share
/// `scatter` of the light scattered. The film on the inside of the front pane is such a face:
/// it faces into the water and takes the rays travelling towards the glass before the glass
/// turns them back.
pub fn vertical_share(scatter: f64) -> f64 {
    let (direct, direct_level) = directions((1.0 / WATER_INDEX).asin(), BEAM_EXPONENT);
    let (diffuse, diffuse_level) = directions(std::f64::consts::FRAC_PI_2, 0);
    // the face's normal points away from the viewer, into the water: (0, 0, -1)
    let got = |dirs: &[Dir], level: f64| dirs.iter().map(|d| d.weight * (-d.d[2]).max(0.0)).sum::<f64>() / level;
    (1.0 - scatter) * got(&direct, direct_level) + scatter * got(&diffuse, diffuse_level)
}

/// The rock's outline inflated into a body: per cell, how far its face lies in front of the
/// layer's middle, in cells, at most `half`; 0 outside rock.
fn inflate(grid: &Grid, half: f64) -> Vec<f64> {
    let (w, h) = (grid.w, grid.h);
    let rock = |x: usize, y: usize| grid.kind(x, y) == CellKind::Rock;
    let mut u = vec![0.0f64; w * h];
    let cells: Vec<(usize, usize)> =
        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|(x, y)| rock(*x, *y)).collect();
    if cells.is_empty() {
        return u;
    }
    // per rock cell, its neighbours that count: rock (by index) or water (u = 0); sand and
    // glass do not count (no flow across them)
    let links: Vec<(Vec<usize>, usize)> = cells
        .iter()
        .map(|&(x, y)| {
            let mut rock_n = Vec::new();
            let mut water = 0;
            for (dx, dy) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                if ny < 0 {
                    water += 1;
                    continue;
                }
                if nx < 0 || nx >= w as i64 || ny >= h as i64 {
                    continue;
                }
                let (nx, ny) = (nx as usize, ny as usize);
                match grid.kind(nx, ny) {
                    CellKind::Rock => rock_n.push(ny * w + nx),
                    CellKind::Water => water += 1,
                    CellKind::Sand => {}
                }
            }
            (rock_n, water)
        })
        .collect();
    // successive over-relaxation; a body with no water around it grows on until the sweeps
    // end, and the cap on `half` keeps it in the layer
    let omega = 1.9;
    for _ in 0..4000 {
        let mut most = 0.0f64;
        for (&(x, y), (rock_n, water)) in cells.iter().zip(&links) {
            let k = rock_n.len() + water;
            if k == 0 {
                continue;
            }
            let i = y * w + x;
            let sum: f64 = rock_n.iter().map(|n| u[*n]).sum();
            let target = (sum + 1.0) / k as f64;
            let next = u[i] + omega * (target - u[i]);
            most = most.max((next - u[i]).abs());
            u[i] = next;
        }
        if most < 1e-4 {
            break;
        }
    }
    u.iter().map(|v| (2.0 * v.max(0.0).sqrt()).min(half)).collect()
}

impl FaceShares {
    /// The face shares of the rock layer `grid` of a tank `cfg`, with the share `scatter` of
    /// the light scattered in the water.
    pub fn compute(grid: &Grid, cfg: &WorldConfig, scatter: f64) -> FaceShares {
        let (w, h) = (grid.w, grid.h);
        let half = cfg.layer_depth_m(Layer::Rock) / 2.0 / CELL_M;
        let front = half + cfg.layer_depth_m(Layer::Front) / CELL_M;
        let back = -(half + cfg.depth_m * BACK_SHARE / CELL_M);
        let zs = inflate(grid, half);
        let (direct, direct_level) = directions((1.0 / WATER_INDEX).asin(), BEAM_EXPONENT);
        let (diffuse, diffuse_level) = directions(std::f64::consts::FRAC_PI_2, 0);
        // above the highest rock or sand nothing is in the way
        let clear = (0..h).find(|y| (0..w).any(|x| grid.kind(x, *y) != CellKind::Water)).unwrap_or(h) as f64;
        let z_at = |x: usize, y: usize| zs[y * w + x];
        // whether a ray from p along d reaches the water surface; the glass turns it back
        let reaches = |p: [f64; 3], d: &[f64; 3]| -> bool {
            let (mut q, mut d) = (p, *d);
            loop {
                if q[1] < clear {
                    return true;
                }
                if q[1] >= h as f64 {
                    return false;
                }
                // the glass mirrors it
                for (axis, low, high) in [(0, 0.0, w as f64), (2, back, front)] {
                    if q[axis] < low {
                        q[axis] = 2.0 * low - q[axis];
                        d[axis] = -d[axis];
                    } else if q[axis] >= high {
                        q[axis] = (2.0 * high - q[axis]).min(high - 1e-9);
                        d[axis] = -d[axis];
                    }
                }
                let (cx, cy) = (q[0] as usize, q[1] as usize);
                match grid.kind(cx, cy) {
                    CellKind::Sand => return false,
                    CellKind::Rock if q[2].abs() < z_at(cx, cy) => return false,
                    _ => {}
                }
                // y grows downwards in the grid, the direction's y upwards
                q = [q[0] + d[0] * STEP, q[1] - d[1] * STEP, q[2] + d[2] * STEP];
            }
        };
        let share = (0..w * h)
            .into_par_iter()
            .map(|i| {
                let (x, y) = (i % w, i / w);
                if grid.kind(x, y) != CellKind::Rock {
                    return None;
                }
                // slope of the face; across sand or glass the face continues level
                let at = |nx: i64, ny: i64| -> f64 {
                    if ny < 0 {
                        return 0.0;
                    }
                    if ny >= h as i64 {
                        return z_at(x, y);
                    }
                    // the side glass mirrors the rock
                    let nx = if nx < 0 {
                        -1 - nx
                    } else if nx >= w as i64 {
                        2 * w as i64 - 1 - nx
                    } else {
                        nx
                    };
                    match grid.kind(nx as usize, ny as usize) {
                        CellKind::Rock => z_at(nx as usize, ny as usize),
                        CellKind::Water => 0.0,
                        CellKind::Sand => z_at(x, y),
                    }
                };
                // over the 3 × 3 cells around (Sobel), so that a notch one cell wide does not
                // turn the face from one cell to the next
                let (xi, yi) = (x as i64, y as i64);
                let (mut gx, mut gy) = (0.0, 0.0);
                for (k, wt) in [(-1i64, 1.0), (0, 2.0), (1, 1.0)] {
                    gx += wt * (at(xi + 1, yi + k) - at(xi - 1, yi + k)) / 8.0;
                    gy += wt * (at(xi + k, yi + 1) - at(xi + k, yi - 1)) / 8.0;
                }
                // normal (x right, y up, z towards the viewer)
                let len = (gx * gx + gy * gy + 1.0).sqrt();
                let n = [-gx / len, gy / len, 1.0 / len];
                let z = z_at(x, y);
                let p = [x as f64 + 0.5 + n[0] * 0.75, y as f64 + 0.5 - n[1] * 0.75, z + n[2] * 0.75];
                let light = |dirs: &[Dir], level: f64| -> f64 {
                    let got: f64 = dirs
                        .iter()
                        .filter_map(|dir| {
                            let c = dir.d[0] * n[0] + dir.d[1] * n[1] + dir.d[2] * n[2];
                            (c > 0.0 && reaches(p, &dir.d)).then_some(dir.weight * c)
                        })
                        .sum();
                    got / level
                };
                let s = (1.0 - scatter) * light(&direct, direct_level) + scatter * light(&diffuse, diffuse_level);
                Some(s.clamp(0.0, 1.0) as f32)
            })
            .collect();
        FaceShares { w, share }
    }

    /// The face share of the environment cell (x, y); `None` if it holds no rock or lies
    /// outside.
    pub fn at(&self, x: usize, y: usize) -> Option<f64> {
        if x >= self.w {
            return None;
        }
        self.share.get(y * self.w + x).copied().flatten().map(f64::from)
    }

    /// Light reaching the front face of the rock behind the fine cell (fx, fy), with `row`
    /// the unshadowed light of its fine row; `None` where no rock stands behind it.
    pub fn on_face(&self, fx: usize, fy: usize, row: &[f32; N_BANDS]) -> Option<[f32; N_BANDS]> {
        let s = self.at(fx / FINE, fy / FINE)?;
        Some(row.map(|v| (s * v as f64) as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tank `w` by `h` cells, sand in the last four rows, rock where `rock` says; the rock
    /// layer is 30 cm deep (half of it 25 cells).
    fn tank(w: usize, h: usize, rock: impl Fn(usize, usize) -> bool) -> (Grid, WorldConfig) {
        let kinds = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                if y >= h - 4 {
                    CellKind::Sand
                } else if rock(x, y) {
                    CellKind::Rock
                } else {
                    CellKind::Water
                }
            })
            .collect();
        (Grid::new(w, h, kinds), WorldConfig { length_cells: w, depth_m: 0.6, seed: 0 })
    }

    fn disc(x: usize, y: usize) -> bool {
        let (dx, dy) = (x as f64 + 0.5 - 30.0, y as f64 + 0.5 - 30.0);
        dx * dx + dy * dy <= 100.0
    }

    #[test]
    fn a_disc_inflates_into_a_hemisphere() {
        let (g, _) = tank(60, 60, disc);
        let z = inflate(&g, 25.0);
        let centre = z[30 * 60 + 30];
        assert!((centre - 10.0).abs() < 1.0, "the middle stands {centre} cells out, not about the radius 10");
        let half_way = z[30 * 60 + 35];
        let sphere = (100.0f64 - 25.25).sqrt();
        assert!((half_way - sphere).abs() < 1.0, "half way out it stands {half_way}, a sphere {sphere}");
        assert_eq!(z[5 * 60 + 5], 0.0, "water has no face");
        let thin = inflate(&g, 4.0);
        assert!(thin.iter().all(|v| *v <= 4.0), "no face lies beyond half the layer's depth");
    }

    #[test]
    fn a_disc_is_bright_on_top_dim_at_the_sides_and_dark_underneath() {
        let (g, cfg) = tank(60, 60, disc);
        let f = FaceShares::compute(&g, &cfg, 0.3);
        let top = f.at(30, 20).unwrap();
        let side = f.at(20, 30).unwrap();
        let front = f.at(30, 30).unwrap();
        let under = f.at(30, 39).unwrap();
        assert!(top > 0.8, "the top faces up: {top}");
        assert!((0.15..0.45).contains(&side), "the side faces sideways: {side}");
        assert!((0.15..0.45).contains(&front), "the middle faces the viewer: {front}");
        assert!(under < 0.08, "the underside faces down: {under}");
        assert!(f.at(5, 5).is_none() && f.at(30, 58).is_none(), "water and sand have no face");
        assert!(f.share.iter().flatten().all(|s| (0.0..=1.0).contains(s)));
    }

    #[test]
    fn an_overhang_shades_the_face_below_it() {
        // a block on the sand, then the same block under a ledge as thick as it is wide (a
        // thin ledge would be a thin plate, deep no more than it is thick)
        let block = |x: usize, y: usize| (25..35).contains(&x) && (40..56).contains(&y);
        let ledge = |x: usize, y: usize| block(x, y) || ((15..45).contains(&x) && (26..37).contains(&y));
        let (g, cfg) = tank(60, 60, block);
        let open = FaceShares::compute(&g, &cfg, 0.3);
        let (g, cfg) = tank(60, 60, ledge);
        let shaded = FaceShares::compute(&g, &cfg, 0.3);
        // the block's top lies right under the ledge
        let (a, b) = (shaded.at(30, 40).unwrap(), open.at(30, 40).unwrap());
        assert!(a < 0.6 * b, "the top under the ledge {a}, in the open {b}");
        // the ledge's underside is rounded too and pulls back, so a face farther forward
        // than it still sees most of the sky
        let (a, b) = (shaded.at(30, 44).unwrap(), open.at(30, 44).unwrap());
        assert!(a < b && a > 0.6 * b, "the front under the ledge {a}, in the open {b}");
    }

    #[test]
    fn the_glass_takes_no_light() {
        // half a block against the side glass gets what the whole block gets in the open:
        // the glass mirrors the half into the whole
        let (g, cfg) = tank(60, 60, |x, y| (25..35).contains(&x) && (40..56).contains(&y));
        let open = FaceShares::compute(&g, &cfg, 0.3);
        let (g, cfg) = tank(60, 60, |x, y| x < 5 && (40..56).contains(&y));
        let half = FaceShares::compute(&g, &cfg, 0.3);
        for (x, y) in [(0, 44), (2, 41), (4, 50)] {
            let (a, b) = (half.at(x, y).unwrap(), open.at(30 + x, y).unwrap());
            assert!((a - b).abs() < 0.03, "at ({x}, {y}) against the glass {a}, in the open {b}");
        }
    }

    #[test]
    fn an_open_vertical_face_gets_about_a_quarter() {
        let s = vertical_share(0.3);
        assert!((0.2..0.35).contains(&s), "{s}");
        // the even sky gives a vertical face half of what it gives a level one
        assert!((vertical_share(1.0) - 0.5).abs() < 0.01, "{}", vertical_share(1.0));
        assert!(vertical_share(0.0) > 0.0 && vertical_share(0.0) < vertical_share(1.0));
    }

    #[test]
    fn the_shares_follow_the_level_surface() {
        // a slab across the whole tank: its top row faces up with nothing above
        let (g, cfg) = tank(30, 40, |_, y| y >= 30);
        let f = FaceShares::compute(&g, &cfg, 0.3);
        let top = f.at(15, 30).unwrap();
        assert!(top > 0.95, "an open level top gets all the light: {top}");
        let row = [10.0f32; N_BANDS];
        let lit = f.on_face(15 * FINE, 30 * FINE + 1, &row).unwrap();
        assert!((lit[3] as f64 - 10.0 * top).abs() < 1e-4);
        assert!(f.on_face(15 * FINE, 10 * FINE, &row).is_none(), "no rock behind open water");
    }
}
