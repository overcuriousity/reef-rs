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
/// Holes from this height on are cracks, as is this share of the lower ones; the rest are bored holes. In
/// photographs of reef rock the big openings are cracks and gaps under ledges, and only the small ones
/// are round (the numbers are author's calls).
const CRACK_MM: f64 = 13.0;
const LOW_CRACKS: f64 = 0.2;
/// How many times wider than high a crack is, and at most a bored hole (author's calls). A crack the rock
/// has no room for is shorter, down to `SHORTEST_CRACK`, before it is lower.
const CRACK_FLAT: (f64, f64) = (2.0, 3.4);
const SHORTEST_CRACK: f64 = 1.4;
const BORED_FLAT: f64 = 1.35;
/// How far a crack leans from level at most, radians (author's call).
const CRACK_LEAN: f64 = 0.45;
/// Cracks open where rock hangs over: the cells around that are counted for it, to each side and up and
/// down, and how much chance has to say beside it (author's calls).
const HANG_REACH: (i64, i64) = (4, 7);
const HANG_CHANCE: f64 = 0.35;
/// The share of bored holes that lie close to another one: borers settle in groups (author's call).
const GROUPED: f64 = 0.75;
/// Rock left around a hole and between two, cells (author's call).
const WALL: f64 = 0.75;
const TAG_SIZE: u64 = 0x401E_0001;
const TAG_PLACE: u64 = 0x401E_0002;
const TAG_GROUP: u64 = 0x401E_0003;

/// A hole in the rock's face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RockHole {
    /// The rock layer's face slot at its middle, as the animals' homes name it.
    pub slot: u32,
    /// The environment cell its mouth is centred on.
    pub x: u16,
    pub y: u16,
    /// How wide and how high its mouth is, mm, along and across its own long way.
    pub wide_mm: f32,
    pub high_mm: f32,
    /// How far its long way leans from level, radians, its right end down.
    pub lean: f32,
}

impl RockHole {
    /// Whether a body `across_mm` wide and `tall_mm` high fits through its mouth.
    pub fn fits(&self, (across_mm, tall_mm): (f64, f64)) -> bool {
        across_mm <= f64::from(self.wide_mm) && tall_mm <= f64::from(self.high_mm)
    }
}

/// The cells of a mouth `high` by `high * flat` mm leaning by `lean`, with `wall` cells of rock around it,
/// as steps from its middle cell.
fn mouth(high: f64, flat: f64, lean: f64, wall: f64) -> Vec<(i64, i64)> {
    let (ry, rx) = (high / 2000.0 / CELL_M + wall, high * flat / 2000.0 / CELL_M + wall);
    let (sin, cos) = lean.sin_cos();
    let n = rx.ceil() as i64;
    let inside = |&(dx, dy): &(i64, i64)| {
        let (x, y) = (dx as f64, dy as f64);
        ((x * cos + y * sin) / rx).hypot((y * cos - x * sin) / ry) <= 1.0
    };
    (-n..=n).flat_map(|dy| (-n..=n).map(move |dx| (dx, dy))).filter(inside).collect()
}

/// The holes of the rock layer `rock` behind the front layer `front`, in slot order.
pub fn rock_holes(rock: &Grid, front: &Grid, seed: u64) -> Vec<RockHole> {
    let (w, h) = (rock.w as i64, rock.h as i64);
    let is_rock = |x: i64, y: i64| x >= 0 && y >= 0 && x < w && y < h && rock.kind(x as usize, y as usize) == CellKind::Rock;
    // the rock's open face, less what the holes so far took
    let mut open: Vec<bool> =
        (0..w * h).map(|i| is_rock(i % w, i / w) && front.kind((i % w) as usize, (i / w) as usize) == CellKind::Water).collect();
    let mut cells: Vec<(u64, i64, i64)> = (0..w * h)
        .filter(|&i| open[i as usize])
        .map(|i| (hash64(seed, TAG_PLACE, (i % w) as u64, (i / w) as u64), i % w, i / w))
        .collect();
    cells.sort_unstable();
    let n = cells.len() / CELLS_PER_HOLE;
    // how much more rock there is over a cell than under it, -1 to 1: most under a ledge and at the rock's foot
    let hang = |x: i64, y: i64| {
        let count = |way: i64| {
            (-HANG_REACH.0..=HANG_REACH.0).flat_map(|dx| (1..=HANG_REACH.1).map(move |dy| (dx, dy * way))).filter(|&(dx, dy)| is_rock(x + dx, y + dy)).count() as f64
        };
        (count(-1) - count(1)) / ((2 * HANG_REACH.0 + 1) * HANG_REACH.1) as f64
    };
    let mut hung: Vec<(f64, i64, i64)> = cells.iter().map(|&(r, x, y)| (HANG_CHANCE * unit(r) - hang(x, y), x, y)).collect();
    hung.sort_by(|a, b| a.0.total_cmp(&b.0));
    let chance: Vec<(i64, i64)> = cells.iter().map(|c| (c.1, c.2)).collect();
    let hung: Vec<(i64, i64)> = hung.iter().map(|c| (c.1, c.2)).collect();
    // (so many that the last is the narrowest)
    let widest = (n as f64 * (NARROWEST_MM / WIDEST_MM).powi(2)).max(1.0);
    let mut holes: Vec<RockHole> = Vec::new();
    let mut bored: Vec<(i64, i64)> = Vec::new();
    for i in 0..n {
        let of = |tag, k| unit(hash64(seed, tag, i as u64, k));
        let mut high = WIDEST_MM * (widest / (i + 1) as f64).sqrt().min(1.0);
        let crack = high >= CRACK_MM || of(TAG_SIZE, 1) < LOW_CRACKS;
        let (mut flat, shortest, lean) = if crack {
            (CRACK_FLAT.0 + (CRACK_FLAT.1 - CRACK_FLAT.0) * of(TAG_SIZE, 0), SHORTEST_CRACK, CRACK_LEAN * (2.0 * of(TAG_SIZE, 2) - 1.0))
        } else {
            (1.0 + (BORED_FLAT - 1.0) * of(TAG_SIZE, 0), 1.0, 0.0)
        };
        // where it may lie, the likeliest first
        let near: Vec<(i64, i64)>;
        let places = if crack {
            &hung
        } else if !bored.is_empty() && of(TAG_GROUP, 0) < GROUPED {
            let (gx, gy) = bored[(of(TAG_GROUP, 1) * bored.len() as f64) as usize];
            near = {
                let mut by: Vec<(i64, i64)> = chance.clone();
                by.sort_by_key(|&(x, y)| (x - gx).pow(2) + (y - gy).pow(2));
                by
            };
            &near
        } else {
            &chance
        };
        while high >= NARROWEST_MM * 0.999 {
            let with_wall = mouth(high, flat, lean, WALL);
            let free = |&&(x, y): &&(i64, i64)| {
                with_wall.iter().all(|(dx, dy)| {
                    let (cx, cy) = (x + dx, y + dy);
                    cx >= 0 && cy >= 0 && cx < w && cy < h && open[(cy * w + cx) as usize]
                })
            };
            if let Some(&(x, y)) = places.iter().find(free) {
                let back = rock.slot(x as usize, y as usize).and_then(|s| rock.face_of(s)).expect("rock has a face");
                let (wide_mm, high_mm) = ((high * flat) as f32, high as f32);
                holes.push(RockHole { slot: back as u32, x: x as u16, y: y as u16, wide_mm, high_mm, lean: lean as f32 });
                mouth(high, flat, lean, WALL / 2.0).iter().for_each(|(dx, dy)| open[((y + dy) * w + x + dx) as usize] = false);
                if !crack {
                    bored.push((x, y));
                }
                break;
            }
            // one the rock has no room for is shorter, then lower
            if flat > shortest {
                flat = (flat * 0.8).max(shortest);
            } else {
                high *= 0.85;
            }
        }
    }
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
            let (sin, cos) = f64::from(h.lean).sin_cos();
            for (dx, dy) in [(rx * cos, rx * sin), (-rx * cos, -rx * sin), (-ry * sin, ry * cos), (ry * sin, -ry * cos)] {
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
    fn big_holes_are_cracks_under_ledges_and_small_ones_lie_in_groups() {
        // a slab on a narrow foot: its underside is rows 20 to 25, apart from the foot
        let (w, h) = (60, 40);
        let rock = |x: usize, y: usize| (5..55).contains(&x) && (6..26).contains(&y) || (25..35).contains(&x) && y >= 26;
        let kinds = (0..w * h).map(|i| if rock(i % w, i / w) { CellKind::Rock } else { CellKind::Water });
        let holes = rock_holes(&Grid::new(w, h, kinds.collect()), &Grid::new(w, h, vec![CellKind::Water; w * h]), 7);
        let (big, small): (Vec<&RockHole>, Vec<&RockHole>) = holes.iter().partition(|h| f64::from(h.high_mm) >= CRACK_MM);
        assert!(big.len() >= 3 && big.iter().all(|h| h.wide_mm > 1.39 * h.high_mm), "{big:?}");
        let under = big.iter().filter(|h| h.y >= 16).count();
        assert!(under * 3 >= big.len() * 2, "{under} of {}", big.len());
        let round: Vec<&RockHole> = small.into_iter().filter(|h| h.lean == 0.0).collect();
        let gap = |a: &RockHole, b: &RockHole| (f64::from(a.x) - f64::from(b.x)).hypot(f64::from(a.y) - f64::from(b.y));
        let close = round.iter().filter(|a| round.iter().any(|b| b.slot != a.slot && gap(a, b) <= 3.7)).count();
        assert!(close * 3 >= round.len() * 2, "{close} of {}", round.len());
    }

    #[test]
    fn a_body_fits_by_its_width_and_its_height() {
        let h = RockHole { slot: 0, x: 0, y: 0, wide_mm: 20.0, high_mm: 10.0, lean: 0.0 };
        assert!(h.fits((20.0, 10.0)) && !h.fits((21.0, 5.0)) && !h.fits((5.0, 11.0)));
    }
}
