//! An anemone's body on the fine grid: a foot on the rock, a column standing out from the rock
//! along its outward normal, and a crown row of tentacles across the column's top (design
//! `2026-12-13-stage3-patch4-aiptasia-design.md`, section 2). The body is the cells of the
//! polyp's colony, in this order: the foot, the column from the foot outward, then the crown.
//! It grows with the colony's tissue, one cell at a time, from one cell for a fresh piece to
//! the adult's shape; its cells are marked `SOFT` in the occupancy.
//!
//! The shape rule (the builder's call, design "Left to the builder"): the colony is as deep as
//! its adult crown is wide (`depth_m`), whatever its stage and however it stands, so that a
//! cell holds the same tissue on a wall as on a top and the adult's tissue is the sources'
//! `adult_at_c` (`docs/tasks/2026-12-13-aiptasia-sources.md`, section 3). A body has one cell
//! more than its tissue fills (`cells_for`), so its last cell always has room to grow into.
//! The column runs along the axis nearest the normal, so the body is a path of cells that
//! touch by a side.

use std::collections::HashSet;
use std::f32::consts::FRAC_PI_2;

use crate::config::{FINE, FINE_M};
use crate::coral::species::{Anemone, SpeciesDef};
use crate::coral::{Colony, CoralCell, Corals, FREE, Fine, Occupancy, SOFT};
use crate::grid::{CellKind, Grid};

/// How deep an anemone's colony reaches into its layer, m: as deep as its adult crown is wide
/// (`crown_cells` fine cells), at least the species' `depth_min_m`. For a species that is no
/// anemone, `depth_min_m`.
pub fn depth_m(sp: &SpeciesDef) -> f64 {
    let crown = sp.anemone.as_ref().map_or(0.0, |an| an.crown_cells * FINE_M);
    crown.max(sp.body.depth_min_m)
}

/// The cells of the foot and the column: the body below the crown.
pub fn below_crown(an: &Anemone) -> usize {
    (an.foot_cells + an.column_cells) as usize
}

/// The most cells a body has: foot, column and crown.
fn most_cells(an: &Anemone) -> usize {
    below_crown(an) + an.crown_cells as usize
}

/// The tissue carbon (host and symbionts) a body of `n` cells holds when every cell is full,
/// mol: `host_c_m2 + sym_c_m2` per m² of its cells' area (`FINE_M × depth_m × area_factor`
/// each) and of its crown cells' tentacles (`crown_m2_per_cell` each).
pub fn full_c(n: usize, sp: &SpeciesDef) -> f64 {
    let Some(an) = &sp.anemone else { return 0.0 };
    let face = FINE_M * depth_m(sp) * sp.body.area_factor;
    let crown = n.saturating_sub(below_crown(an)).min(an.crown_cells as usize);
    (sp.body.host_c_m2 + sp.body.sym_c_m2) * (n as f64 * face + crown as f64 * an.crown_m2_per_cell)
}

/// The cells a body of `tissue_c` covers: one more than the cells it fills (`full_c`), at
/// least 1 (a fresh piece) and at most `foot + column + crown` (at `adult_at_c` and above).
/// It never falls as the carbon rises.
pub fn cells_for(tissue_c: f64, sp: &SpeciesDef) -> usize {
    let Some(an) = &sp.anemone else { return 1 };
    let most = most_cells(an);
    let filled = (1..=most).take_while(|n| full_c(*n, sp) <= tissue_c).count();
    (filled + 1).clamp(1, most)
}

/// The fine-cell step of the axis nearest `normal` (radians, 0 = up, positive to the right,
/// as `Stalk::angle`), and the step across it.
fn axes(normal: f32) -> ((i64, i64), (i64, i64)) {
    let quarter = ((normal / FRAC_PI_2).round() as i64).rem_euclid(4);
    match quarter {
        0 => ((0, -1), (1, 0)),
        1 => ((1, 0), (0, 1)),
        2 => ((0, 1), (-1, 0)),
        _ => ((-1, 0), (0, -1)),
    }
}

/// The fine cells of a body of `n` cells (at most `foot + column + crown` of `an`) whose foot
/// is `foot`: the foot first, then the column stepping out along `normal`, then the crown row
/// one step beyond the column's top, widened sideways from its middle (middle, one side, the
/// other, and so on). The body stops early at a cell that lies outside the tank or in the
/// surface row, is not water, or is taken by someone else (`own` holds the body's own
/// present cells, which it may keep); a crown side stops at its first such cell. Empty if the
/// foot itself cannot be held.
pub fn body_cells(
    fine: &Fine,
    occ: &Occupancy,
    foot: (usize, usize),
    normal: f32,
    n: usize,
    own: &HashSet<(usize, usize)>,
    an: &Anemone,
) -> Vec<(usize, usize)> {
    let holds = |x: i64, y: i64| {
        fine.in_bounds(x, y)
            && y > 0
            && fine.grid.kind(x as usize / FINE, y as usize / FINE) == CellKind::Water
            && (occ.get(x as usize, y as usize) == FREE || own.contains(&(x as usize, y as usize)))
    };
    let ((ax, ay), (sx, sy)) = axes(normal);
    let (fx, fy) = (foot.0 as i64, foot.1 as i64);
    let n = n.min(most_cells(an));
    let mut cells = Vec::new();
    for k in 0..n.min(below_crown(an)) as i64 {
        let (x, y) = (fx + k * ax, fy + k * ay);
        if !holds(x, y) {
            return cells;
        }
        cells.push((x as usize, y as usize));
    }
    // the crown row: offsets across the column, middle first
    let top = below_crown(an) as i64;
    let offsets = (0..an.crown_cells as i64).map(|k| if k % 2 == 1 { -(k + 1) / 2 } else { k / 2 });
    let (mut left, mut right) = (true, true);
    for off in offsets {
        if cells.len() >= n {
            break;
        }
        let open = if off < 0 { &mut left } else { &mut right };
        if !*open {
            continue;
        }
        let (x, y) = (fx + top * ax + off * sx, fy + top * ay + off * sy);
        if !holds(x, y) {
            if off == 0 {
                return cells;
            }
            *open = false;
            continue;
        }
        cells.push((x as usize, y as usize));
    }
    cells
}

/// Where the crown of a polyp whose foot is `foot` stands, or would stand: the fine cell
/// `foot + column` cells out along the axis nearest `normal` (the crown row's middle, as
/// `body_cells` lays it), or the last cell before that which lies in the tank and in water.
/// Where a creeping polyp senses the light of a place (`World::crown_light`).
pub fn crown_spot(fine: &Fine, foot: (usize, usize), normal: f32, an: &Anemone) -> (usize, usize) {
    let ((ax, ay), _) = axes(normal);
    let mut at = foot;
    for k in 1..=below_crown(an) as i64 {
        let (x, y) = (foot.0 as i64 + k * ax, foot.1 as i64 + k * ay);
        if !fine.in_bounds(x, y) || fine.grid.kind(x as usize / FINE, y as usize / FINE) != CellKind::Water {
            break;
        }
        at = (x as usize, y as usize);
    }
    at
}

/// The tentacles' tissue area on every cell of an anemone's colony, m²: `crown_m2_per_cell`
/// for its crown cells (those past the foot and the column, in body order) and 0 elsewhere.
pub fn crown_areas(colony: &Colony, an: &Anemone) -> Vec<f64> {
    let below = below_crown(an);
    (0..colony.cells.len()).map(|k| if k >= below { an.crown_m2_per_cell } else { 0.0 }).collect()
}

/// The mean of `value` over `cells`, weighted by `weight`; the plain mean if every weight is 0.
fn mean(cells: &[CoralCell], weight: impl Fn(&CoralCell) -> f64, value: impl Fn(&CoralCell) -> f32) -> f32 {
    let total: f64 = cells.iter().map(&weight).sum();
    if total > 0.0 {
        (cells.iter().map(|c| weight(c) * value(c) as f64).sum::<f64>() / total) as f32
    } else if cells.is_empty() {
        0.0
    } else {
        (cells.iter().map(|c| value(c) as f64).sum::<f64>() / cells.len() as f64) as f32
    }
}

/// Rebuilds colony `i`'s body from `foot` (`body_cells`, standing out along `normal`) for the
/// tissue it has (`cells_for`). Its host tissue and symbionts are spread over the new cells in
/// proportion to each cell's tissue area (crown cells carry their tentacles), and their sums do
/// not change; the reserve is the colony's and stays. Extension, touch, stress, remembered
/// light and pulse become their tissue-weighted means and the symbionts' pigment its
/// symbiont-weighted mean, so their weighted sums do not change either. The cells it leaves
/// are water again and the cells it takes are marked `SOFT`. Returns `(freed, taken)`, for
/// `World::shape_changed`. Nothing changes for a colony that is dead or no anemone, or whose
/// foot cannot be held.
#[allow(clippy::type_complexity)]
pub fn reshape(
    corals: &mut Corals,
    i: usize,
    grids: [&Grid; 2],
    foot: (usize, usize),
    normal: f32,
) -> (Vec<(usize, usize)>, Vec<(usize, usize)>) {
    let c = &corals.colonies[i];
    let sp = &corals.species[c.species as usize];
    let Some(an) = &sp.anemone else { return (Vec::new(), Vec::new()) };
    if !c.alive {
        return (Vec::new(), Vec::new());
    }
    let layer = c.layer as usize;
    let grid = grids[layer];
    let own: HashSet<(usize, usize)> = c.cells.iter().map(|k| (k.x as usize, k.y as usize)).collect();
    let n = cells_for(c.tissue_c(), sp);
    let occ = &corals.occ[layer];
    let new = body_cells(&Fine { grid, occ }, occ, foot, normal, n, &own, an);
    if new.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let face = c.patch_area_m2(sp);
    let below = below_crown(an);
    let weights: Vec<f64> =
        (0..new.len()).map(|k| face + if k >= below { an.crown_m2_per_cell } else { 0.0 }).collect();
    let total: f64 = weights.iter().sum();
    let tissue = |k: &CoralCell| k.host_c + k.sym_c;
    let old = &c.cells;
    let (ext, touch, stress) = (mean(old, tissue, |k| k.ext), mean(old, tissue, |k| k.touch), mean(old, tissue, |k| k.stress));
    let (light_mean, pulse) = (mean(old, tissue, |k| k.light_mean), mean(old, tissue, |k| k.pulse));
    let pigment = mean(old, |k| k.sym_c, |k| k.pigment);
    let host: f64 = old.iter().map(|k| k.host_c).sum();
    let sym: f64 = old.iter().map(|k| k.sym_c).sum();
    // every cell its share; the last one what is left, so the sums stay what they were
    let (mut host_left, mut sym_left) = (host, sym);
    let last = new.len() - 1;
    let cells: Vec<CoralCell> = new
        .iter()
        .zip(&weights)
        .enumerate()
        .map(|(k, (&(x, y), w))| {
            let share = if total > 0.0 { w / total } else { 1.0 / new.len() as f64 };
            let (h, s) = if k == last { (host_left, sym_left) } else { (host * share, sym * share) };
            host_left -= h;
            sym_left -= s;
            CoralCell { x: x as u16, y: y as u16, host_c: h, sym_c: s, ext, touch, stress, light_mean, pulse, pigment }
        })
        .collect();
    let now: HashSet<(usize, usize)> = new.iter().copied().collect();
    let freed: Vec<(usize, usize)> =
        old.iter().map(|k| (k.x as usize, k.y as usize)).filter(|at| !now.contains(at)).collect();
    let taken: Vec<(usize, usize)> = new.iter().copied().filter(|at| !own.contains(at)).collect();
    let occ = &mut corals.occ[layer];
    for (x, y) in &freed {
        occ.set(grid, *x, *y, FREE);
    }
    for (x, y) in &taken {
        occ.set(grid, *x, *y, SOFT);
    }
    corals.colonies[i].cells = cells;
    (freed, taken)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Layer;
    use crate::coral::controller::CoralBehaviour;
    use crate::coral::species::built_in;
    use crate::coral::testutil::{bare_colony, cell};
    use crate::coral::{BodyPlan, CORAL};
    use crate::net::N_OUT;
    use std::f32::consts::FRAC_PI_2;

    fn aiptasia() -> SpeciesDef {
        built_in().into_iter().find(|d| d.plan == BodyPlan::Anemone).expect("the anemone is built in")
    }

    const W: usize = 10;
    const H: usize = 10;

    /// A tiny rock layer: rock on the bottom two rows (a top surface at fine row 15) and a
    /// rock block on the left, x 0 to 1, from row 2 down (a wall facing right at fine column 4).
    fn rock() -> Grid {
        let mut kinds = vec![CellKind::Water; W * H];
        for y in 0..H {
            for x in 0..W {
                if y >= H - 2 || (x < 2 && y >= 2) {
                    kinds[y * W + x] = CellKind::Rock;
                }
            }
        }
        Grid::new(W, H, kinds)
    }

    fn corals_on(grid: &Grid) -> Corals {
        Corals {
            species: built_in(),
            colonies: Vec::new(),
            next_id: 1,
            adrift: Vec::new(),
            occ: [Occupancy::new(grid.w * FINE, grid.h * FINE), Occupancy::new(grid.w * FINE, grid.h * FINE)],
            today: Default::default(),
            yesterday: Default::default(),
            today_by_species: Vec::new(),
            yesterday_by_species: Vec::new(),
        }
    }

    #[test]
    fn a_body_grows_from_one_cell_to_the_adult_shape() {
        let sp = aiptasia();
        let an = sp.anemone.clone().unwrap();
        let adult = (an.foot_cells + an.column_cells + an.crown_cells) as usize;
        assert_eq!((adult, below_crown(&an)), (12, 7), "the sources' adult: foot, 6 column cells, 5 crown cells");
        assert_eq!(cells_for(0.0, &sp), 1);
        assert_eq!(cells_for(an.adult_at_c, &sp), adult);
        // the sources' adult tissue is the full adult shape's: 12 cells of 4.5e-5 m2 and 5
        // crowns of 2.2e-4 m2 at 0.385 mol C per m2
        assert!((depth_m(&sp) - 0.015).abs() < 1e-12);
        assert!((full_c(adult, &sp) / an.adult_at_c - 1.0).abs() < 0.01, "{}", full_c(adult, &sp));
        let mut last = 0;
        for k in 0..=200 {
            let n = cells_for(an.adult_at_c * 1.5 * k as f64 / 200.0, &sp);
            assert!(n >= last && n <= adult);
            last = n;
        }
        // a fresh piece is one cell, and a full body always has a cell to grow into
        assert_eq!(cells_for(an.piece_share * an.adult_at_c, &sp), 1);
        for n in 1..adult {
            assert_eq!(cells_for(full_c(n, &sp), &sp), n + 1);
        }
    }

    #[test]
    fn the_column_stands_out_along_the_rock_normal() {
        let grid = rock();
        let corals = corals_on(&grid);
        let an = aiptasia().anemone.unwrap();
        let occ = &corals.occ[0];
        let fine = Fine { grid: &grid, occ };
        let none = HashSet::new();
        // on the top surface, fine row 15 (rock from 16): straight up, then the crown across
        let up = body_cells(&fine, occ, (12, 15), 0.0, 12, &none, &an);
        assert_eq!(up[..7], (0..7).map(|k| (12, 15 - k)).collect::<Vec<_>>()[..]);
        assert_eq!(up[7..], [(12, 8), (11, 8), (13, 8), (10, 8), (14, 8)]);
        // on the wall facing right, fine column 4 (rock up to 3): out to the right
        let right = body_cells(&fine, occ, (4, 10), FRAC_PI_2, 12, &none, &an);
        assert_eq!(right[..7], (0..7).map(|k| (4 + k, 10)).collect::<Vec<_>>()[..]);
        assert_eq!(right[7..], [(11, 10), (11, 9), (11, 11), (11, 8), (11, 12)]);
        // a smaller body is the start of the larger one
        assert_eq!(body_cells(&fine, occ, (12, 15), 0.0, 3, &none, &an), up[..3]);
    }

    #[test]
    fn a_body_stops_at_a_coral() {
        let grid = rock();
        let mut corals = corals_on(&grid);
        let an = aiptasia().anemone.unwrap();
        corals.occ[0].set(&grid, 12, 11, CORAL);
        let occ = &corals.occ[0];
        let fine = Fine { grid: &grid, occ };
        let cells = body_cells(&fine, occ, (12, 15), 0.0, 12, &HashSet::new(), &an);
        assert_eq!(cells, [(12, 15), (12, 14), (12, 13), (12, 12)]);
        // its own cells do not stop it, nor rock beside the crown; rock in the way does
        let own: HashSet<(usize, usize)> = [(12, 11)].into_iter().collect();
        assert_eq!(body_cells(&fine, occ, (12, 15), 0.0, 12, &own, &an).len(), 12);
        assert!(body_cells(&fine, occ, (12, 16), 0.0, 12, &HashSet::new(), &an).is_empty(), "a foot in rock");
        // a crown side ends at a coral, the other side goes on
        let mut corals = corals_on(&grid);
        corals.occ[0].set(&grid, 11, 8, CORAL);
        let occ = &corals.occ[0];
        let fine = Fine { grid: &grid, occ };
        let cells = body_cells(&fine, occ, (12, 15), 0.0, 12, &HashSet::new(), &an);
        assert_eq!(cells[7..], [(12, 8), (13, 8), (14, 8)]);
    }

    #[test]
    fn crown_cells_carry_the_tentacles() {
        let sp = aiptasia();
        let an = sp.anemone.clone().unwrap();
        let mut corals = corals_on(&rock());
        let mut c = bare_colony(&mut corals, Layer::Rock);
        c.cells = (0..9).map(|k| cell(12, 15 - k, 1e-6, 1e-7)).collect();
        let areas = crown_areas(&c, &an);
        assert_eq!(areas[..7], [0.0; 7]);
        assert_eq!(areas[7..], [an.crown_m2_per_cell; 2]);
    }

    #[test]
    fn reshaping_moves_tissue_and_keeps_its_sums() {
        let grid = rock();
        let front = Grid::new(W, H, vec![CellKind::Water; W * H]);
        let mut corals = corals_on(&grid);
        let sp = aiptasia();
        let species = corals.species.iter().position(|d| d.plan == BodyPlan::Anemone).unwrap();
        let mut c = bare_colony(&mut corals, Layer::Rock);
        c.species = species as u16;
        c.behaviour = CoralBehaviour::Polyp([0.0; N_OUT]);
        c.depth_m = depth_m(&sp);
        // a body of 3 cells on the top surface, holding tissue for about 9
        let tissue = full_c(8, &sp) + 1e-6;
        c.cells = (0..3).map(|k| cell(12, 15 - k, tissue * 0.7 / 3.0, tissue * 0.3 / 3.0)).collect();
        c.cells[0].stress = 0.6;
        c.cells[2].touch = 0.9;
        c.reserve_c = 2e-5;
        for k in &c.cells {
            corals.occ[0].set(&grid, k.x as usize, k.y as usize, SOFT);
        }
        corals.colonies.push(c);
        corals.check([&grid, &front]).unwrap();
        let sums = |cs: &Corals| {
            let c = &cs.colonies[0];
            let host: f64 = c.cells.iter().map(|k| k.host_c).sum();
            let sym: f64 = c.cells.iter().map(|k| k.sym_c).sum();
            let stress: f64 = c.cells.iter().map(|k| (k.host_c + k.sym_c) * k.stress as f64).sum();
            (host, sym, c.reserve_c, stress)
        };
        let before = sums(&corals);
        // grow in place
        let (freed, taken) = reshape(&mut corals, 0, [&grid, &front], (12, 15), 0.0);
        assert!(freed.is_empty());
        assert_eq!(taken, [(12, 12), (12, 11), (12, 10), (12, 9), (12, 8), (11, 8)]);
        assert_eq!(corals.colonies[0].cells.len(), 9);
        let after = sums(&corals);
        assert!((after.0 - before.0).abs() <= 1e-15 * before.0, "{before:?} {after:?}");
        assert!((after.1 - before.1).abs() <= 1e-15 * before.1);
        assert_eq!(after.2, before.2);
        assert!((after.3 - before.3).abs() <= 1e-6 * before.3);
        // the crown cells hold more: their tentacles' area
        let c = &corals.colonies[0];
        assert!(c.cells[7].host_c > 4.0 * c.cells[0].host_c);
        corals.check([&grid, &front]).unwrap();
        // creep along the surface: a new foot four cells to the right
        let (freed, taken) = reshape(&mut corals, 0, [&grid, &front], (16, 15), 0.0);
        let freed_set: HashSet<_> = freed.iter().copied().collect();
        assert!(taken.iter().all(|at| !freed_set.contains(at)), "freed and taken are disjoint");
        assert_eq!(freed.len(), 9);
        assert_eq!(taken.len(), 9);
        for (x, y) in &freed {
            assert_eq!(corals.occ[0].get(*x, *y), FREE);
        }
        for (x, y) in &taken {
            assert_eq!(corals.occ[0].get(*x, *y), SOFT);
        }
        let moved = sums(&corals);
        assert!((moved.0 - before.0).abs() <= 1e-15 * before.0);
        assert!((moved.1 - before.1).abs() <= 1e-15 * before.1);
        assert_eq!(moved.2, before.2);
        corals.check([&grid, &front]).unwrap();
        // a foot that cannot be held changes nothing
        let held = corals.clone();
        assert_eq!(reshape(&mut corals, 0, [&grid, &front], (12, 16), 0.0), (vec![], vec![]));
        assert_eq!(corals, held);
    }
}
