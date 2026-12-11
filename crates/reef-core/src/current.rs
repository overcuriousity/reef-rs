//! The steady current of an aquarium in three dimensions, as every reader takes it.
//!
//! Length and height are on the environment grid (6 mm). The depth, front glass to back
//! glass, is cut into eight slabs: three in the front layer, three in the rock layer, two in
//! the back layer. Solid are the slice's rock and sand in the rock layer's slabs and the front
//! grid's rock and sand in the front layer's slabs; the back layer holds water only. The field
//! itself comes from the fluid solve (`crate::hydro`), once a tank day, corals included.

use serde::{Deserialize, Serialize};

use crate::config::{BACK_SHARE, FRONT_SHARE, ROCK_SHARE};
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
    /// The turbulent part of the solve's eddy viscosity (`hydro::ns::viscosity` less the
    /// water's own), m²/s, indexed as `v`; 0 in solids and in still water (format 23).
    pub nu_t: Vec<f32>,
}

impl Current {
    /// Still water everywhere.
    pub fn still(w: usize, h: usize) -> Current {
        Current { w, h, v: vec![[0.0; 3]; SLABS * w * h], nu_t: vec![0.0; SLABS * w * h] }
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

    /// Mean turbulent eddy viscosity over the given slabs at (x, y), m²/s, weighted by the
    /// slabs' thickness as `band_vector` (the slabs of one layer are equally thick).
    pub fn band_nu_t(&self, slabs: std::ops::Range<usize>, x: usize, y: usize) -> f32 {
        let n = slabs.len() as f32;
        slabs.map(|s| self.nu_t[(s * self.h + y) * self.w + x] / n).sum()
    }

    /// The vector at a point given in cells (x, y) and depth share 0..1, of the nearest cell;
    /// a point outside the tank takes the nearest cell inside.
    pub fn at_point(&self, x: f32, y: f32, depth_share: f32) -> [f32; 3] {
        let cx = (x.floor().max(0.0) as usize).min(self.w - 1);
        let cy = (y.floor().max(0.0) as usize).min(self.h - 1);
        self.at(slab_of(depth_share.clamp(0.0, 1.0)), cx, cy)
    }

    /// The mean speed over the depth shares [from, to] at (x, y): the slabs it overlaps,
    /// weighted by the overlap. A span of no width reads the slab it lies in.
    pub fn span_speed(&self, from: f64, to: f64, x: usize, y: usize) -> f32 {
        let (from, to) = (from.clamp(0.0, 1.0), to.clamp(0.0, 1.0));
        if to <= from {
            return self.speed(slab_of(from as f32), x, y);
        }
        let shares = slab_shares();
        let (mut start, mut sum, mut weight) = (0.0, 0.0, 0.0);
        for s in 0..SLABS {
            let end = start + shares[s];
            let overlap = (to.min(end) - from.max(start)).max(0.0);
            if overlap > 0.0 {
                sum += overlap * self.speed(s, x, y) as f64;
                weight += overlap;
            }
            start = end;
        }
        if weight > 0.0 { (sum / weight) as f32 } else { 0.0 }
    }

    /// Whether the field has the shape of a `w` x `h` tank and only finite numbers.
    pub fn fits(&self, w: usize, h: usize) -> bool {
        self.w == w
            && self.h == h
            && self.v.len() == SLABS * w * h
            && self.v.iter().all(|v| v.iter().all(|c| c.is_finite()))
            && self.nu_t.len() == self.v.len()
            && self.nu_t.iter().all(|nu| nu.is_finite() && *nu >= 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn span_speed_reads_only_the_slabs_it_covers() {
        let mut c = Current::still(1, 1);
        for s in 0..SLABS {
            c.v[s] = [s as f32, 0.0, 0.0];
        }
        let shares = slab_shares();
        // the rock layer's middle slab alone
        let (a, b) = (0.30 + shares[3], 0.30 + 2.0 * shares[3]);
        assert!((c.span_speed(a, b, 0, 0) - 4.0).abs() < 1e-6);
        // half of slab 3 and all of slab 4: weighted by the overlap
        let mid3 = 0.30 + 0.5 * shares[3];
        let want = (0.5 * 3.0 + 4.0) / 1.5;
        assert!((c.span_speed(mid3, b, 0, 0) - want).abs() < 1e-6);
        // a span of nothing reads the slab it lies in
        assert!((c.span_speed(0.05, 0.05, 0, 0) - 0.0).abs() < 1e-6);
        assert!((c.span_speed(0.95, 0.95, 0, 0) - 7.0).abs() < 1e-6);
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
    fn still_water_has_no_eddy_viscosity() {
        assert_eq!(Current::still(4, 3).band_nu_t(FRONT_SLABS, 1, 1), 0.0);
    }

    #[test]
    fn a_point_takes_its_cells_vector() {
        let mut c = Current::still(24, 12);
        for (i, v) in c.v.iter_mut().enumerate() {
            *v = [i as f32, 0.0, 0.0];
        }
        assert_eq!(c.at_point(3.7, 4.2, 0.5), c.at(4, 3, 4));
        assert_eq!(c.at_point(-5.0, 99.0, 2.0), c.at(7, 0, c.h - 1));
        assert!(c.fits(24, 12) && !c.fits(24, 13));
        let filled: Vec<bool> = (0..24 * 12).map(|i| i == 4 * 24 + 3).collect();
        assert_eq!(c.band_speed(ROCK_SLABS, 3, 4, Some(&filled)), 0.0);
        assert!(c.band_speed(ROCK_SLABS, 3, 4, None) > 0.0);
    }
}
