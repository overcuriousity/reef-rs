//! The frag a keeper sets into the tank: a small grown coral of about 5 cm. A Pocillopora
//! frag is a piece with a few branches, laid out by the species' own growth geometry; a xenia
//! frag is a cluster of stalks. Recruits the corals produce themselves stay small
//! (`Corals::frag_shape`).

use std::collections::HashSet;

use crate::config::{FINE_M, Layer};
use crate::coral::species::SpeciesDef;
use crate::coral::{Corals, Fine, Stalk, Tip, soft};
use crate::grid::Grid;
use crate::params::Params;

/// How high a shop frag stands, m.
pub const SHOP_FRAG_M: f64 = 0.05;
/// How long the first stalk of a xenia shop frag is, m: a short stalk under a crown about as
/// high as itself, as the animal is. Halász, McFadden, Toonen and Benayahu 2019 (Zootaxa
/// 4652:201, the re-description of Xenia umbellata, read 2026-12-07) measured colonies 15 to
/// 22 mm high in all, with stalks 5 mm long and 8 mm wide, or branches of 7 to 15 mm, and on
/// them polyps of 4 mm with tentacles of 3.5 to 5 mm (preserved material, which is contracted).
/// 15 mm is the longest branch measured. It was 5 cm (`SHOP_FRAG_M`) until 2026-12-07: a stalk
/// is tissue throughout, and one that long with a crown no larger burnt more than it fixed.
pub const SOFT_FRAG_M: f64 = 0.015;
/// A xenia frag's stalks: how many, and how long the later ones are against the first.
const SOFT_STALKS: usize = 3;
const LATER_STALKS: f64 = 0.8;
/// A stony frag forks after this share of the species' `fork_every_cells`: the shortest way
/// a growing branch goes before it forks (`skeleton::grow` draws 0.7 to 1.3 of it).
const FORK_SHARE: f64 = 0.7;

/// Which frag: the small one a recruit starts as, or the 5 cm one of the shop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frag {
    Small,
    Shop,
}

/// The cells a frag takes, with its tips (stony) or its stalks (soft).
#[derive(Clone, Debug, PartialEq)]
pub struct FragShape {
    pub cells: Vec<(usize, usize)>,
    pub tips: Vec<Tip>,
    pub stalks: Vec<Stalk>,
}

/// The direction of an angle (radians, 0 = straight up, positive to the right) in fine cells.
fn dir(angle: f32) -> (f32, f32) {
    (angle.sin(), -angle.cos())
}

/// The fine cells of the disc of radius `r` around (cx, cy).
fn disc(cx: i64, cy: i64, r: f64) -> Vec<(i64, i64)> {
    let reach = r.ceil() as i64;
    let mut cells = Vec::new();
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            if (dx * dx + dy * dy) as f64 <= r * r {
                cells.push((cx + dx, cy + dy));
            }
        }
    }
    cells
}

/// The way out of the surface for a stony frag whose foot is the fine cell (x, y), as an angle
/// (radians, 0 = straight up, positive to the right): the sum of the directions from every
/// solid fine cell (rock or sand) within `reach` fine cells to the foot. Upright with no solid
/// cell near (a front frag held by the rock behind it) or where they cancel; never further
/// than sideways (an angle beyond ±90° is held at ±90° on its side, straight down at +90°):
/// a frag is not set hanging.
fn way_out_of(fine: &Fine, x: i64, y: i64, reach: f64) -> f32 {
    let r = reach.ceil() as i64;
    let (mut sx, mut sy) = (0.0f64, 0.0f64);
    for dy in -r..=r {
        for dx in -r..=r {
            let d2 = (dx * dx + dy * dy) as f64;
            let (cx, cy) = (x + dx, y + dy);
            if d2 == 0.0 || d2 > reach * reach || !fine.in_bounds(cx, cy) {
                continue;
            }
            if fine.is_rock(cx as usize, cy as usize) || fine.is_sand(cx as usize, cy as usize) {
                let d = d2.sqrt();
                // from the solid cell to the foot
                sx -= dx as f64 / d;
                sy -= dy as f64 / d;
            }
        }
    }
    // (sums of opposite cells cancel to rounding only)
    if sx.abs() < 1e-9 {
        sx = 0.0;
    }
    if sx == 0.0 && sy.abs() < 1e-9 {
        return 0.0;
    }
    let angle = sx.atan2(-sy) as f32;
    angle.clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2)
}

/// The 5 cm frag of `sp` with its foot at the fine cell (x, y) of a layer (`behind` is the
/// rock layer's grid for the front layer), or why it cannot stand there. The same place gives
/// the same frag.
///
/// Stony: from one tip at (x, y), leaning away from the surface it stands on (`way_out_of`
/// within `branch_radius_cells` + 2), the branches are laid out as the species grows: a tip
/// goes on by one cell at a time and builds the disc of `branch_radius_cells` there, forks by
/// `fork_half_angle_deg` to either side after `FORK_SHARE` of `fork_every_cells`, and when it
/// leans further than that half angle from upright it bends back toward the light above by
/// `phototropism_deg` a cell; no tip points below the horizontal. When the piece reaches
/// `SHOP_FRAG_M` from its foot (its farthest cell, with the foot's disc) it is done,
/// and its tips are live. Its first disc must touch what it stands on, rock or sand, in either
/// layer (a stony frag stands on a reef tank's sand bed), or in the front layer have rock
/// behind it.
///
/// Soft: a stalk of `SOFT_FRAG_M` straight out of the rock at the foot (x, y), which must
/// touch rock (in the front layer it may also stand in front of rock), and beside it, on the
/// nearest free feet along the rock within `spread_cells`, up to two more stalks of four
/// fifths of that length, as many as fit.
///
/// Every cell must be open water.
pub fn shop_frag(fine: &Fine, behind: Option<&Grid>, sp: &SpeciesDef, x: usize, y: usize) -> Result<FragShape, String> {
    let high = (SHOP_FRAG_M / FINE_M).round() as usize;
    match (&sp.stony, &sp.soft) {
        (Some(st), _) => {
            let r = st.branch_radius_cells;
            let fork_after = (st.fork_every_cells * FORK_SHARE).max(1.0);
            let half = (st.fork_half_angle_deg as f32).to_radians();
            let (x, y) = (x as i64, y as i64);
            let mut cells: Vec<(i64, i64)> = disc(x, y, r);
            // it must stand: its first disc touches rock or sand, or has rock behind it
            let solid = |cx: i64, cy: i64| {
                fine.in_bounds(cx, cy)
                    && (fine.is_rock(cx as usize, cy as usize) || fine.is_sand(cx as usize, cy as usize))
            };
            let footed = cells
                .iter()
                .any(|(cx, cy)| [(0, 1), (-1, 0), (1, 0), (0, -1)].iter().any(|(dx, dy)| solid(cx + dx, cy + dy)));
            let before_rock = behind.is_some_and(|rock| {
                cells.iter().any(|(cx, cy)| {
                    fine.in_bounds(*cx, *cy)
                        && rock.kind(*cx as usize / crate::config::FINE, *cy as usize / crate::config::FINE)
                            == crate::grid::CellKind::Rock
                })
            });
            // most places fail here, before the piece is laid out
            let water = |cx: i64, cy: i64| fine.in_bounds(cx, cy) && fine.is_water(cx as usize, cy as usize);
            if let Some((cx, cy)) = cells.iter().find(|(cx, cy)| !water(*cx, *cy)) {
                return Err(format!("the frag does not fit: fine cell ({cx}, {cy}) is not open water"));
            }
            if !footed && !before_rock {
                return Err(match behind {
                    None => "a frag in the rock layer needs rock or sand to stand on".into(),
                    Some(_) => "a frag in the front layer needs the bed or rock to stand on, or rock behind it".into(),
                });
            }
            let mut held: HashSet<(i64, i64)> = cells.iter().copied().collect();
            let lean = way_out_of(fine, x, y, r + 2.0);
            let mut tips = vec![Tip { x: x as f32, y: y as f32, angle: lean, since_fork: 0.0, live: true }];
            // a tip leaning further than a fork's half angle from upright bends back toward the
            // light above by `phototropism_deg` a cell, as a growing tip bends toward light
            let bend = (st.phototropism_deg as f32).to_radians();
            // how far the piece reaches from its foot: its farthest cell, the foot's disc below
            // the foot counted (for an upright piece: its height)
            let reach = |cells: &[(i64, i64)]| {
                let far = cells
                    .iter()
                    .map(|(cx, cy)| (((cx - x).pow(2) + (cy - y).pow(2)) as f64).sqrt())
                    .fold(0.0, f64::max);
                far.round() as usize + r.ceil() as usize + 1
            };
            // (a piece of this height is laid out in far fewer rounds than this)
            for _ in 0..4 * high {
                if reach(&cells) >= high {
                    break;
                }
                let mut forked = Vec::new();
                for tip in &mut tips {
                    let (dx, dy) = dir(tip.angle);
                    let was = (tip.x.round() as i64, tip.y.round() as i64);
                    (tip.x, tip.y) = (tip.x + dx, tip.y + dy);
                    if st.level_deg > 0.0 {
                        // a plate one cell thick: no cell hangs by a corner (as `skeleton::grow`)
                        let corner = (tip.x.round() as i64, was.1);
                        if corner != was && was.0 != corner.0 && held.insert(corner) {
                            cells.push(corner);
                        }
                    }
                    for cell in disc(tip.x.round() as i64, tip.y.round() as i64, r) {
                        if held.insert(cell) {
                            cells.push(cell);
                        }
                    }
                    if st.level_deg > 0.0 {
                        // a plate levels out instead of bending back up
                        tip.angle = crate::coral::skeleton::level(tip.angle, st);
                    } else if tip.angle.abs() > half {
                        tip.angle -= tip.angle.signum() * bend.min(tip.angle.abs() - half);
                    }
                    tip.since_fork += 1.0;
                    let after = if crate::coral::skeleton::is_stem(tip.angle, st) { 1.0 } else { fork_after };
                    if tip.since_fork as f64 >= after {
                        let (on, other) = crate::coral::skeleton::fork_angles(tip.angle, st);
                        let twin = Tip { angle: other, since_fork: 0.0, ..tip.clone() };
                        tip.angle = on;
                        tip.since_fork = 0.0;
                        forked.push(twin);
                    }
                }
                tips.extend(forked);
                // never downward
                for tip in &mut tips {
                    tip.angle = tip.angle.clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);
                }
            }
            if let Some((cx, cy)) = cells.iter().find(|(cx, cy)| !water(*cx, *cy)) {
                return Err(format!("the frag does not fit: fine cell ({cx}, {cy}) is not open water"));
            }
            Ok(FragShape {
                cells: cells.into_iter().map(|(cx, cy)| (cx as usize, cy as usize)).collect(),
                tips,
                stalks: Vec::new(),
            })
        }
        (None, Some(so)) => {
            if !fine.in_bounds(x as i64, y as i64) || !fine.is_water(x, y) {
                return Err(format!("the frag does not fit: fine cell ({x}, {y}) is not open water"));
            }
            let Some(angle) = soft::way_out(x as i64, y as i64, fine.occ, fine.grid, behind) else {
                return Err(match behind {
                    None => "a xenia frag in the rock layer needs rock to hold on to".into(),
                    Some(_) => "a xenia frag in the front layer needs rock to hold on to, or rock behind it".into(),
                });
            };
            let mut taken: HashSet<(usize, usize)> = HashSet::new();
            let high = (SOFT_FRAG_M / FINE_M).round() as usize;
            let Some((first, cells)) = soft::straight_stalk((x, y), angle, high, so, fine.occ, fine.grid, &taken)
            else {
                return Err("the frag does not fit: its stalk has no room to stand out of the rock".into());
            };
            taken.extend(cells.iter().copied());
            let mut shape = FragShape { cells, tips: Vec::new(), stalks: vec![first] };
            let later = (high as f64 * LATER_STALKS).round() as usize;
            for (foot, angle, _) in
                soft::feet_along_surface(fine.occ, fine.grid, behind, (x, y), so.spread_cells as usize)
            {
                if shape.stalks.len() == SOFT_STALKS {
                    break;
                }
                if let Some((stalk, cells)) = soft::straight_stalk(foot, angle, later, so, fine.occ, fine.grid, &taken)
                {
                    taken.extend(cells.iter().copied());
                    shape.cells.extend(cells);
                    shape.stalks.push(stalk);
                }
            }
            Ok(shape)
        }
        (None, None) => Err(format!("{} has no body plan to build a frag from", sp.name)),
    }
}

/// The nearest fine cell to (x, y) of `layer`, within `radius` fine cells (the longer of the
/// ways along and down), where a shop frag of `species` can be set (`Corals::can_place_shop`):
/// nearest by the straight distance, then the higher one, then the one further left.
#[allow(clippy::too_many_arguments)]
pub fn nearest_place(
    corals: &Corals,
    grids: [&Grid; 2],
    species: usize,
    layer: Layer,
    x: usize,
    y: usize,
    radius: usize,
    p: &Params,
) -> Option<(usize, usize)> {
    let occ = &corals.occ[layer as usize];
    let mut around: Vec<(usize, usize, usize)> = Vec::new();
    for cy in y.saturating_sub(radius)..=(y + radius).min(occ.h.saturating_sub(1)) {
        for cx in x.saturating_sub(radius)..=(x + radius).min(occ.w.saturating_sub(1)) {
            around.push((cx.abs_diff(x).pow(2) + cy.abs_diff(y).pow(2), cy, cx));
        }
    }
    around.sort_unstable();
    let n_patches = corals.n_patches();
    around
        .into_iter()
        .find(|(_, cy, cx)| corals.can_place_beside(grids, species, layer, *cx, *cy, p, n_patches, Frag::Shop).is_ok())
        .map(|(_, cy, cx)| (cx, cy))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::FINE;
    use crate::coral::brain::naive_net;
    use crate::grid::CellKind;
    use crate::testutil::{shop_site, small_world};
    use crate::world::World;

    /// The shop frag of `species` at a place of the rock layer where it can stand.
    fn frag_of(w: &World, species: usize) -> (FragShape, (usize, usize)) {
        let (x, y) = shop_site(w, species, Layer::Rock, 0, 0);
        (shop_frag(&w.fine(Layer::Rock), None, &w.corals.species[species], x, y).unwrap(), (x, y))
    }

    #[test]
    fn a_pocillopora_frag_is_five_centimetres_high_with_branches() {
        let w = small_world(3);
        let (frag, (x, y)) = frag_of(&w, 0);
        let (top, bottom) =
            (frag.cells.iter().map(|c| c.1).min().unwrap(), frag.cells.iter().map(|c| c.1).max().unwrap());
        assert!((17..=18).contains(&(bottom - top + 1)), "{} fine cells of 3 mm high", bottom - top + 1);
        let r = crate::testutil::pocillopora_radius(&w) as usize;
        assert_eq!(bottom, y + r, "its foot is the disc round the place");
        assert!(frag.cells.contains(&(x, y)));
        assert!(frag.tips.len() >= 3 && frag.tips.iter().all(|t| t.live), "{:?}", frag.tips);
        assert!(frag.stalks.is_empty());
        // it branches: its top is wider than its foot
        let width = |row: usize| frag.cells.iter().filter(|c| c.1 == row).count();
        assert!(width(top + 2) > width(y), "{} against {}", width(top + 2), width(y));
        // every cell once, all open water
        let once: HashSet<_> = frag.cells.iter().collect();
        assert_eq!(once.len(), frag.cells.len());
        assert!(frag.cells.iter().all(|(cx, cy)| w.fine(Layer::Rock).is_water(*cx, *cy)));
    }

    #[test]
    fn a_montipora_frag_is_a_flat_plate_with_no_corner_cells() {
        let w = small_world(3);
        let (frag, _) = frag_of(&w, 2);
        let span = |f: fn(&(usize, usize)) -> usize| {
            frag.cells.iter().map(f).max().unwrap() - frag.cells.iter().map(f).min().unwrap() + 1
        };
        let (wide, tall) = (span(|c| c.0), span(|c| c.1));
        // on a slope it leans out as one shelf; on level rock it opens to both sides
        assert!(wide > tall, "a plate is wider than tall: {wide} x {tall}");
        assert!(frag.tips.iter().all(|t| t.angle.abs() > 0.5), "its tips level out: {:?}", frag.tips);
        let held: HashSet<_> = frag.cells.iter().copied().collect();
        assert_eq!(held.len(), frag.cells.len());
        for &(cx, cy) in &frag.cells {
            let beside = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|(dx, dy)| held.contains(&((cx as i64 + dx) as usize, (cy as i64 + dy) as usize)));
            assert!(beside || frag.cells.len() == 1, "cell {cx},{cy} hangs by a corner");
        }
    }

    /// A fine cell of the layer `fine` of open water on a flat stretch of sand, with no rock of
    /// the layer (nor, given `behind`, of the rock layer behind it) within `clear` fine cells.
    fn sand_top(fine: &Fine, behind: Option<&Grid>, clear: i64) -> (usize, usize) {
        let (w, h) = (fine.occ.w as i64, fine.occ.h as i64);
        let rock_near = |x: i64, y: i64| {
            (-clear..=clear).any(|dy| {
                (-clear..=clear).any(|dx| {
                    let (cx, cy) = (x + dx, y + dy);
                    fine.in_bounds(cx, cy)
                        && (fine.is_rock(cx as usize, cy as usize)
                            || behind.is_some_and(|g| g.kind(cx as usize / FINE, cy as usize / FINE) == CellKind::Rock))
                })
            })
        };
        (0..w * h)
            .map(|i| (i % w, i / w))
            .find(|&(x, y)| {
                // a flat bed: sand under, water over, for five cells to either side
                (-5..=5).all(|dx| {
                    fine.in_bounds(x + dx, y + 1)
                        && fine.is_water((x + dx) as usize, y as usize)
                        && fine.is_sand((x + dx) as usize, (y + 1) as usize)
                }) && !rock_near(x, y)
            })
            .map(|(x, y)| (x as usize, y as usize))
            .expect("the small world has sand away from rock")
    }

    #[test]
    fn a_stony_shop_frag_stands_on_rock_layer_sand() {
        let w = small_world(3);
        let fine = w.fine(Layer::Rock);
        let r = w.corals.species[0].stony.as_ref().unwrap().branch_radius_cells.ceil() as usize;
        let (x, y) = sand_top(&fine, None, 6);
        // the foot disc's lowest row touches the sand
        let frag = shop_frag(&fine, None, &w.corals.species[0], x, y - r);
        assert!(frag.is_ok(), "{frag:?}");
    }

    #[test]
    fn a_soft_shop_frag_on_sand_is_refused_in_both_layers() {
        let w = small_world(3);
        let rock = w.fine(Layer::Rock);
        let (x, y) = sand_top(&rock, None, 6);
        assert!(shop_frag(&rock, None, &w.corals.species[1], x, y).is_err());
        let front = w.fine(Layer::Front);
        let (x, y) = sand_top(&front, Some(&w.grid), 6);
        assert!(shop_frag(&front, Some(&w.grid), &w.corals.species[1], x, y).is_err());
    }

    #[test]
    fn a_recruit_still_needs_rock_in_the_rock_layer() {
        let w = small_world(3);
        let fine = w.fine(Layer::Rock);
        let r = w.corals.species[0].stony.as_ref().unwrap().branch_radius_cells.ceil() as usize;
        let (x, y) = sand_top(&fine, None, 6);
        assert!(Corals::frag_shape(&fine, None, &w.corals.species[0], x, y - r).is_err());
    }

    /// A grid of environment cells drawn row by row: `#` rock, `s` sand, anything else water.
    fn grid_of(gw: usize, gh: usize, kind: impl Fn(usize, usize) -> char) -> Grid {
        let kinds = (0..gw * gh)
            .map(|i| match kind(i % gw, i / gw) {
                '#' => CellKind::Rock,
                's' => CellKind::Sand,
                _ => CellKind::Water,
            })
            .collect();
        Grid::new(gw, gh, kinds)
    }

    /// The start angle of a frag at fine cell (x, y) of the rock layer drawn by `grid`.
    fn lean(grid: &Grid, x: i64, y: i64) -> f32 {
        let occ = crate::coral::Occupancy::new(grid.w * FINE, grid.h * FINE);
        way_out_of(&Fine { grid, occ: &occ }, x, y, 4.0)
    }

    #[test]
    fn a_frag_on_flat_rock_is_upright() {
        let grid = grid_of(30, 30, |_, ey| if ey >= 20 { '#' } else { '.' });
        assert_eq!(lean(&grid, 30, 37), 0.0);
        let grid = grid_of(30, 30, |_, ey| if ey >= 20 { 's' } else { '.' });
        assert_eq!(lean(&grid, 30, 37), 0.0, "on sand too");
    }

    #[test]
    fn a_frag_on_a_wall_leans_away_from_it() {
        let grid = grid_of(30, 30, |ex, _| if ex < 10 { '#' } else { '.' });
        let occ = crate::coral::Occupancy::new(grid.w * FINE, grid.h * FINE);
        let fine = Fine { grid: &grid, occ: &occ };
        let sp = small_world(3).corals.species[0].clone();
        // the foot's disc just clear of the wall (rock to fine column 19)
        let r = sp.stony.as_ref().unwrap().branch_radius_cells.ceil() as usize;
        let (x, y) = (20 + r, 30usize);
        let a = way_out_of(&fine, x as i64, y as i64, 4.0);
        assert!((a - std::f32::consts::FRAC_PI_2).abs() < 1e-6, "{a}");
        let frag = shop_frag(&fine, None, &sp, x, y).unwrap();
        let mean_x = frag.cells.iter().map(|c| c.0 as f64).sum::<f64>() / frag.cells.len() as f64;
        assert!(mean_x > x as f64 + 3.0, "{mean_x}");
        let up = std::f32::consts::FRAC_PI_2;
        assert!(frag.tips.iter().all(|t| t.angle.abs() <= up), "none points down: {:?}", frag.tips);
        assert!(frag.cells.iter().all(|c| c.0 >= 20), "nothing in the wall");
    }

    #[test]
    fn a_frag_on_a_slope_leans_partly() {
        let grid = grid_of(30, 30, |ex, ey| if ex < 10 || ey >= 20 { '#' } else { '.' });
        let a = lean(&grid, 22, 37);
        assert!(a > 0.2 && a < std::f32::consts::FRAC_PI_2 - 0.2, "{a}");
    }

    #[test]
    fn a_frag_under_an_overhang_is_held_to_sideways() {
        let grid = grid_of(30, 30, |_, ey| if ey < 10 { '#' } else { '.' });
        let a = lean(&grid, 30, 22);
        assert_eq!(a.abs(), std::f32::consts::FRAC_PI_2, "{a}");
        // tilted a little off straight down, it is held to the side it leans to
        let grid = grid_of(30, 30, |ex, ey| if ey < 10 || (ex < 13 && ey < 11) { '#' } else { '.' });
        assert_eq!(lean(&grid, 26, 22), std::f32::consts::FRAC_PI_2);
    }

    #[test]
    fn a_tilted_frag_reaches_five_centimetres_from_its_foot() {
        let grid = grid_of(30, 30, |ex, _| if ex < 10 { '#' } else { '.' });
        let occ = crate::coral::Occupancy::new(grid.w * FINE, grid.h * FINE);
        let fine = Fine { grid: &grid, occ: &occ };
        let sp = small_world(3).corals.species[0].clone();
        let x = 20 + sp.stony.as_ref().unwrap().branch_radius_cells.ceil() as usize;
        let frag = shop_frag(&fine, None, &sp, x, 30).unwrap();
        let r = sp.stony.as_ref().unwrap().branch_radius_cells.ceil() as usize;
        let far =
            frag.cells.iter().map(|c| (c.0.abs_diff(x).pow(2) + c.1.abs_diff(30).pow(2)) as f64).fold(0.0, f64::max);
        let reach = far.sqrt().round() as usize + r + 1;
        assert!((17..=18).contains(&reach), "{reach} fine cells from the foot");
        assert_eq!(frag.clone(), shop_frag(&fine, None, &sp, x, 30).unwrap(), "the same place, the same frag");
    }

    #[test]
    fn an_upright_frag_branches_near_its_foot_and_no_branch_points_down() {
        let w = small_world(3);
        let (frag, (_, y)) = frag_of(&w, 0);
        let sp = &w.corals.species[0];
        let st = sp.stony.as_ref().unwrap();
        let up = std::f32::consts::FRAC_PI_2;
        assert!(frag.tips.iter().all(|t| t.angle.abs() <= up), "{:?}", frag.tips);
        // it forks within FORK_SHARE of fork_every_cells above its foot: two tips there
        let first_fork = (st.fork_every_cells * FORK_SHARE).ceil() as usize;
        assert!(first_fork <= 4, "about a centimetre: {first_fork} cells");
        assert!(frag.tips.len() >= 4, "{} tips", frag.tips.len());
        // its branches are three cells across (9 mm)
        let row = y - first_fork + 1;
        let at = |row: usize| frag.cells.iter().filter(|c| c.1 == row).count();
        assert_eq!(at(row), 3, "one branch below the first fork");
    }

    #[test]
    fn a_xenia_frag_is_a_cluster_of_stalks() {
        let w = small_world(3);
        let (frag, (x, y)) = frag_of(&w, 1);
        assert!(frag.tips.is_empty());
        assert!((1..=3).contains(&frag.stalks.len()));
        assert_eq!(frag.stalks[0].foot(), (x as u16, y as u16));
        assert_eq!(SOFT_FRAG_M, 0.015);
        assert_eq!(frag.stalks[0].height(), 5, "15 mm of 3 mm steps");
        assert!(frag.stalks[1..].iter().all(|s| s.height() == 4), "the others four fifths of it");
        let so = w.corals.species[1].soft.clone().unwrap();
        let held: HashSet<(usize, usize)> = frag.stalks.iter().flat_map(|s| soft::stalk_cells(s, &so)).collect();
        assert_eq!(held, frag.cells.iter().copied().collect::<HashSet<_>>());
        assert_eq!(held.len(), frag.cells.len(), "no cell twice: the stalks do not overlap");
        // somewhere in the small world a frag has all three stalks
        let occ = &w.corals.occ[0];
        let three = (0..occ.w * occ.h).map(|i| (i % occ.w, i / occ.w)).any(|(x, y)| {
            shop_frag(&w.fine(Layer::Rock), None, &w.corals.species[1], x, y).is_ok_and(|f| f.stalks.len() == 3)
        });
        assert!(three);
    }

    #[test]
    fn the_same_place_gives_the_same_frag() {
        let w = small_world(3);
        for species in 0..2 {
            assert_eq!(frag_of(&w, species), frag_of(&w, species));
        }
    }

    #[test]
    fn a_frag_is_filled_like_a_healthy_coral() {
        for species in 0..2 {
            let mut w = small_world(3);
            let start = w.inventory();
            let imported = w.ledger.imported;
            let (shape, (x, y)) = frag_of(&w, species);
            let id = w.add_shop_frag_with(species, 0, naive_net(), Layer::Rock, x, y).unwrap();
            let c = w.corals.colonies.iter().find(|c| c.id == id).unwrap();
            let sp = &w.corals.species[species];
            assert_eq!(c.cells.len(), shape.cells.len());
            assert_eq!((c.tips.len(), c.stalks.len()), (shape.tips.len(), shape.stalks.len()));
            let area = c.patch_area_m2(sp);
            let fine = w.fine(Layer::Rock);
            for cell in &c.cells {
                let wet = crate::coral::touches_water(&fine, cell.x as usize, cell.y as usize);
                match &sp.soft {
                    Some(so) => assert_eq!(cell.host_c, soft::cell_c(c.depth_m, so), "a stalk is tissue throughout"),
                    None => assert_eq!(cell.host_c, if wet { sp.body.host_c_m2 * area } else { 0.0 }),
                }
                assert_eq!(cell.sym_c > 0.0, wet, "symbionts where the tissue meets the water");
            }
            assert!((c.reserve_c - sp.body.reserve_start * c.tissue_c()).abs() < 1e-18);
            assert!((c.skeleton_mol - c.skeleton_per_cell(sp) * c.cells.len() as f64).abs() < 1e-18);
            assert_eq!(c.skeleton_mol > 0.0, sp.stony.is_some());
            // all of it came in through the ledger
            let made = c.elements();
            assert!((w.ledger.imported.c - imported.c - made.c).abs() < 1e-12 * made.c);
            assert!(w.drift_since(start) < 1e-12);
            w.check_shape().unwrap();
            // and it lives
            for _ in 0..20 {
                w.step();
            }
            assert!(w.corals.colonies.iter().any(|c| c.id == id && c.alive));
            assert!(w.drift_since(start) < 1e-12);
        }
    }

    #[test]
    fn a_frag_that_does_not_fit_is_refused_with_a_reason() {
        let mut w = small_world(3);
        let bytes = w.to_bytes();
        let grids = [&w.grid.clone(), &w.front.clone()];
        let occ = w.corals.occ[0].clone();
        let all = || (0..occ.w * occ.h).map(|i| (i % occ.w, i / occ.w));
        let rock = all().find(|(x, y)| w.grid.kind(x / FINE, y / FINE) == CellKind::Rock).unwrap();
        // open water with nothing near: twenty cells clear all round
        let open = all()
            .find(|(x, y)| {
                *x > 25
                    && *y > 25
                    && (0..40).all(|d| {
                        (0..40).all(|e| w.grid.kind((x + d - 20) / FINE, (y + e - 20) / FINE) == CellKind::Water)
                    })
            })
            .unwrap();
        for species in 0..2 {
            let p = w.params.clone();
            let why = w.corals.can_place_shop(grids, species, Layer::Rock, rock.0, rock.1, &p).unwrap_err();
            assert!(why.contains("is not open water"), "inside rock: {why}");
            let why = w.corals.can_place_shop(grids, species, Layer::Rock, open.0, open.1, &p).unwrap_err();
            assert!(why.contains("needs rock"), "in open water: {why}");
            let why = w.corals.can_place_shop(grids, species, Layer::Rock, occ.w + 3, 5, &p).unwrap_err();
            assert!(why.contains("outside the tank"), "{why}");
            assert!(w.add_shop_frag_with(species, 0, naive_net(), Layer::Rock, rock.0, rock.1).is_err());
        }
        assert!(w.to_bytes() == bytes, "a refused frag changes nothing");
        // on another colony, and beside it
        let (x, y) = shop_site(&w, 0, Layer::Rock, 0, 0);
        w.add_shop_frag_with(0, 0, naive_net(), Layer::Rock, x, y).unwrap();
        let bytes = w.to_bytes();
        for (dx, species) in [(0usize, 0usize), (0, 1), (3, 0), (3, 1)] {
            let why = w.add_shop_frag_with(species, 0, naive_net(), Layer::Rock, x + dx, y).unwrap_err();
            let reasons = ["within 2 cells", "not open water", "no room", "needs rock"];
            assert!(reasons.iter().any(|r| why.contains(r)), "{why}");
        }
        assert!(w.to_bytes() == bytes);
        // a frag that would reach the surface row
        let mut low = small_world(3);
        let (gw, gh) = (low.grid.w, low.grid.h);
        let mut kinds = vec![CellKind::Water; gw * gh];
        for cx in 0..gw {
            for cy in 4..gh {
                kinds[cy * gw + cx] = CellKind::Rock;
            }
        }
        low.grid = Grid::new(gw, gh, kinds);
        low.front = crate::layout::front_bed(&low.grid);
        let p = low.params.clone();
        // standing on the rock: the stony piece of 5 cm has no room, xenia's stalk of 15 mm has
        let fits = |species: usize| {
            (0..occ.w).any(|x| {
                low.corals.can_place_shop([&low.grid, &low.front], species, Layer::Rock, x, 4 * FINE - 1, &p).is_ok()
            })
        };
        assert!(!fits(0), "8 fine cells of water are not room for 5 cm");
        assert!(fits(1), "and they are room for a stalk of 5 fine cells");
    }

    #[test]
    fn the_nearest_place_is_found_or_none() {
        let w = small_world(3);
        let grids = [&w.grid, &w.front];
        for species in 0..2 {
            let (x, y) = shop_site(&w, species, Layer::Rock, 0, 0);
            let at = |px: usize, py: usize, radius: usize| {
                nearest_place(&w.corals, grids, species, Layer::Rock, px, py, radius, &w.params)
            };
            assert_eq!(at(x, y, 10), Some((x, y)), "a place that takes the frag is its own nearest");
            // from five cells above it: found within ten, and no further away than that place
            let (px, py) = (x, y - 5);
            if w.corals.can_place_shop(grids, species, Layer::Rock, px, py, &w.params).is_err() {
                let found = at(px, py, 10).expect("the place five cells below is within ten");
                let d2 = |c: (usize, usize)| c.0.abs_diff(px).pow(2) + c.1.abs_diff(py).pow(2);
                assert!(d2(found) <= 25, "{found:?}");
                assert!(w.corals.can_place_shop(grids, species, Layer::Rock, found.0, found.1, &w.params).is_ok());
            }
            // in the middle of open water nothing is within three cells
            let occ = &w.corals.occ[0];
            let open = (0..occ.w * occ.h)
                .map(|i| (i % occ.w, i / occ.w))
                .find(|(x, y)| {
                    *x > 25
                        && *y > 25
                        && (0..40).all(|d| {
                            (0..40).all(|e| w.grid.kind((x + d - 20) / FINE, (y + e - 20) / FINE) == CellKind::Water)
                        })
                })
                .unwrap();
            assert_eq!(at(open.0, open.1, 3), None);
            // nor outside the tank's corner
            assert_eq!(at(0, 0, 0), None);
        }
    }

    #[test]
    fn a_recruit_is_still_small() {
        let w = small_world(3);
        let (x, y) = crate::testutil::frag_site(&w, 0, Layer::Rock, 0, 0);
        let small = Corals::shape_of(&w.fine(Layer::Rock), None, &w.corals.species[0], x, y, Frag::Small).unwrap();
        let r = crate::testutil::pocillopora_radius(&w);
        assert_eq!((small.cells.len(), small.tips.len()), (crate::testutil::disc_cells(r), 1));
        assert_eq!(SHOP_FRAG_M, 0.05);
    }
}
