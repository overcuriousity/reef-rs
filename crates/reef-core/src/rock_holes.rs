//! The holes in the live rock: bored by what lived in it before it came to the tank, so they are there
//! before any animal, and animals find them and take the ones they fit into.
//!
//! They follow from the rock layout and the world's seed alone, so nothing of them is saved and a
//! tank's holes never move. Each opens in the rock's front face, towards the water of the front layer,
//! and goes back into the rock layer. Water, light and films do not know of them (a hole is at most a few
//! cells wide): they are places to be in.

use crate::config::CELL_M;
use crate::grid::{CellKind, Grid};
use crate::rng::{hash64, unit};

/// One hole to so many cells of rock (author's call, by eye: about one in 12 cm² of rock).
const CELLS_PER_HOLE: usize = 33;
/// The narrowest and the widest hole, mm across its narrow way (author's calls: a young crab's, and that
/// of a grown gramma with room to turn). There are four times as many of half the width.
const NARROWEST_MM: f64 = 6.0;
const WIDEST_MM: f64 = 32.0;
/// How much wider than high a hole is at most (author's call).
const FLATTEST: f64 = 1.7;
/// Rock left around a hole and between two, cells (author's call).
const WALL: f64 = 0.75;
const TAG_SIZE: u64 = 0x401E_0001;
const TAG_PLACE: u64 = 0x401E_0002;

/// A hole in the rock's face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RockHole {
    /// The rock layer's face slot at its middle, as the animals' homes name it.
    pub slot: u32,
    /// The environment cell its mouth is centred on.
    pub x: u16,
    pub y: u16,
    /// How wide and how high its mouth is, mm.
    pub wide_mm: f32,
    pub high_mm: f32,
}

impl RockHole {
    /// Whether a body `across_mm` wide and `tall_mm` high fits through its mouth.
    pub fn fits(&self, (across_mm, tall_mm): (f64, f64)) -> bool {
        across_mm <= f64::from(self.wide_mm) && tall_mm <= f64::from(self.high_mm)
    }
}

/// The holes of the rock layer `rock` behind the front layer `front`, in slot order.
pub fn rock_holes(rock: &Grid, front: &Grid, seed: u64) -> Vec<RockHole> {
    let solid = |x: i64, y: i64| {
        let inside = x >= 0 && y >= 0 && (x as usize) < rock.w && (y as usize) < rock.h;
        inside && rock.kind(x as usize, y as usize) == CellKind::Rock && front.kind(x as usize, y as usize) == CellKind::Water
    };
    // how far each cell's middle is from the nearest cell that is no open rock face, cells
    let reach = (WIDEST_MM * FLATTEST / 2000.0 / CELL_M + WALL).ceil() as i64;
    let mut cells: Vec<(u64, i64, i64, f64)> = Vec::new();
    for y in 0..rock.h as i64 {
        for x in 0..rock.w as i64 {
            if !solid(x, y) {
                continue;
            }
            let around = (-reach..=reach).flat_map(|dy| (-reach..=reach).map(move |dx| (dx, dy)));
            let room = around.filter(|&(dx, dy)| !solid(x + dx, y + dy)).map(|(dx, dy)| {
                let edge = |d: i64| (d.abs() as f64 - 0.5).max(0.0);
                edge(dx).hypot(edge(dy))
            });
            cells.push((hash64(seed, TAG_PLACE, x as u64, y as u64), x, y, room.fold(reach as f64, f64::min)));
        }
    }
    cells.sort_by_key(|c| (c.0, c.1, c.2));
    let n = cells.len() / CELLS_PER_HOLE;
    // (so many that the last is the narrowest)
    let widest = (n as f64 * (NARROWEST_MM / WIDEST_MM).powi(2)).max(1.0);
    let mut holes: Vec<(RockHole, f64)> = Vec::new();
    for i in 0..n {
        let flat = 1.0 + (FLATTEST - 1.0) * unit(hash64(seed, TAG_SIZE, i as u64, 0));
        let mut high = WIDEST_MM * (widest / (i + 1) as f64).sqrt().min(1.0);
        // one the rock has no room for is narrower
        while high >= NARROWEST_MM * 0.999 {
            let r = high * flat / 2000.0 / CELL_M;
            let free = |x: i64, y: i64| {
                holes.iter().all(|(h, hr)| ((i64::from(h.x) - x) as f64).hypot((i64::from(h.y) - y) as f64) >= r + hr + WALL)
            };
            if let Some(&(_, x, y, _)) = cells.iter().find(|c| c.3 >= r + WALL && free(c.1, c.2)) {
                let back = rock.slot(x as usize, y as usize).and_then(|s| rock.face_of(s)).expect("rock has a face");
                let (wide_mm, high_mm) = ((high * flat) as f32, high as f32);
                holes.push((RockHole { slot: back as u32, x: x as u16, y: y as u16, wide_mm, high_mm }, r));
                break;
            }
            high *= 0.85;
        }
    }
    let mut holes: Vec<RockHole> = holes.into_iter().map(|h| h.0).collect();
    holes.sort_by_key(|h| h.slot);
    holes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slab(seed: u64) -> (Grid, Vec<RockHole>) {
        let (w, h) = (60, 40);
        let kinds = (0..w * h).map(|i| if (5..55).contains(&(i % w)) && i / w >= 8 { CellKind::Rock } else { CellKind::Water });
        let rock = Grid::new(w, h, kinds.collect());
        let holes = rock_holes(&rock, &Grid::new(w, h, vec![CellKind::Water; w * h]), seed);
        (rock, holes)
    }

    #[test]
    fn holes_are_the_same_every_time_and_lie_whole_in_the_rock() {
        let (rock, holes) = slab(7);
        assert_eq!(slab(7).1, holes);
        assert_ne!(slab(8).1, holes, "another rock has others");
        assert!(holes.windows(2).all(|p| p[0].slot < p[1].slot));
        for h in &holes {
            assert_eq!(rock.cell_of(h.slot as usize), (h.x as usize, h.y as usize));
            let (rx, ry) = (h.wide_mm as f64 / 12.0, h.high_mm as f64 / 12.0);
            for (dx, dy) in [(rx, 0.0), (-rx, 0.0), (0.0, ry), (0.0, -ry)] {
                let (x, y) = (h.x as f64 + 0.5 + dx, h.y as f64 + 0.5 + dy);
                assert_eq!(rock.kind(x as usize, y as usize), CellKind::Rock, "{h:?}");
            }
        }
    }

    #[test]
    fn narrow_holes_are_common_and_wide_ones_rare() {
        let holes = slab(7).1;
        let at_least = |mm: f32| holes.iter().filter(|h| h.high_mm >= mm).count();
        assert_eq!(at_least(5.9), 48, "one to 33 cells of 1,600");
        assert!((8..=16).contains(&at_least(12.0)), "{}", at_least(12.0));
        assert!((1..=3).contains(&at_least(26.4)), "{}: a grown gramma's", at_least(26.4));
    }

    #[test]
    fn a_body_fits_by_its_width_and_its_height() {
        let h = RockHole { slot: 0, x: 0, y: 0, wide_mm: 20.0, high_mm: 10.0 };
        assert!(h.fits((20.0, 10.0)) && !h.fits((21.0, 5.0)) && !h.fits((5.0, 11.0)));
    }
}
