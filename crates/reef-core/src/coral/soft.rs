//! A soft coral's shape: stalks of tissue that gain steps while the colony is well fed, new
//! stalks along the rock beside the old ones, and steps given up when the tissue wastes. A
//! stalk is a path of fine cells from a foot on the rock: it starts straight out of the
//! surface it stands on, be that a top, a wall or an overhang, and then turns towards the
//! light. The polyps at a stalk's far end (its crown) are not cells: they add tissue area
//! there, and their pulsing stirs the water over the crown (`coral::body`).

use std::collections::{HashSet, VecDeque};

use crate::config::{FINE, FINE_M, WorldConfig};
use crate::coral::species::{Soft, SpeciesDef};
use crate::coral::{Colony, CoralCell, FREE, Occupancy, SOFT, Stalk, StalkStep};
use crate::grid::{CellKind, Grid};
use crate::light::LightField;
use crate::rng::hash64;

/// The tissue carbon that fills one fine cell of a stalk `depth_m` deep, mol.
pub fn cell_c(depth_m: f64, so: &Soft) -> f64 {
    so.c_per_m3 * FINE_M * FINE_M * depth_m
}

/// How many fine cells of stalk the tissue fills.
pub fn cells_afforded(tissue_c: f64, depth_m: f64, so: &Soft) -> usize {
    (tissue_c.max(0.0) / cell_c(depth_m, so)).floor() as usize
}

/// The polyps on a stalk: two, and one more for every two steps, up to the species' most.
pub fn polyps(stalk: &Stalk, so: &Soft) -> u8 {
    (2.0 + (stalk.height() / 2) as f64).min(so.polyps_max) as u8
}

fn width(so: &Soft) -> usize {
    so.stalk_width_cells.round() as usize
}

/// The direction of an angle (radians, 0 = straight up, positive to the right) in fine cells.
fn dir(angle: f32) -> (f32, f32) {
    (angle.sin(), -angle.cos())
}

/// The fine cells of one step, `w` wide: its centre and the cells to its sides, across the
/// way the stalk runs there. They may lie outside the tank.
fn step_cells(step: &StalkStep, w: usize) -> impl Iterator<Item = (i64, i64)> {
    let (x, y, upright) = (step.x as i64, step.y as i64, step.upright);
    let lo = -((w / 2) as i64);
    (lo..lo + w as i64).map(move |k| if upright { (x + k, y) } else { (x, y + k) })
}

/// The fine cells a stalk holds: the cells of its steps, each once, from the foot outward.
pub fn stalk_cells(stalk: &Stalk, so: &Soft) -> Vec<(usize, usize)> {
    let mut cells: Vec<(usize, usize)> = Vec::new();
    for step in &stalk.steps {
        for (x, y) in step_cells(step, width(so)) {
            let cell = (x.max(0) as usize, y.max(0) as usize);
            if !cells.contains(&cell) {
                cells.push(cell);
            }
        }
    }
    cells
}

/// The tissue area the polyps add to every cell of the colony, m²: each polyp adds
/// `polyp_area_m2`, shared evenly by the cells of its stalk's far end; 0 for all other cells.
pub fn crown_areas(colony: &Colony, so: &Soft) -> Vec<f64> {
    let cells = colony.cells.iter().map(|c| (c.x as usize, c.y as usize));
    crown_polyps(cells, &colony.stalks, so).iter().map(|n| *n as f64 * so.polyp_area_m2 / width(so) as f64).collect()
}

/// The polyps whose area every one of `cells` shares: those of the stalks that end there.
pub fn crown_polyps(cells: impl Iterator<Item = (usize, usize)>, stalks: &[Stalk], so: &Soft) -> Vec<usize> {
    let w = width(so);
    let ends: Vec<(Vec<(i64, i64)>, usize)> = stalks
        .iter()
        .filter_map(|s| s.steps.last().map(|end| (step_cells(end, w).collect(), polyps(s, so) as usize)))
        .collect();
    cells
        .map(|(x, y)| ends.iter().filter(|(cells, _)| cells.contains(&(x as i64, y as i64))).map(|(_, n)| n).sum())
        .collect()
}

/// What `reshape` did.
#[derive(Clone, Debug, PartialEq)]
pub enum Reshaped {
    Same,
    /// Nothing changed, though the colony has tissue to grow with: no stalk can take a step
    /// and no free foot is within reach.
    Crowded,
    /// These fine cells were claimed; the index of the stalk they started, if they are a
    /// new stalk and not a step on an old one.
    Grew(Vec<(usize, usize)>, Option<usize>),
    /// These fine cells are water again.
    Shrank(Vec<(usize, usize)>),
}

pub(crate) fn blank(x: usize, y: usize) -> CoralCell {
    CoralCell {
        x: x as u16,
        y: y as u16,
        host_c: 0.0,
        sym_c: 0.0,
        ext: 0.0,
        touch: 0.0,
        stress: 0.0,
        light_mean: 0.0,
        pulse: 0.0,
        pigment: 1.0,
    }
}

/// Whether the fine cell is open water with nothing of another colony in it or beside it.
/// Row 0 (the surface) and the tank's edge columns stay free.
fn clear(x: i64, y: i64, occ: &Occupancy, grid: &Grid, own: &HashSet<(usize, usize)>) -> bool {
    if x <= 0 || y <= 0 || x >= occ.w as i64 - 1 || y >= occ.h as i64 {
        return false;
    }
    let (ux, uy) = (x as usize, y as usize);
    if grid.kind(ux / FINE, uy / FINE) != CellKind::Water || occ.get(ux, uy) != FREE {
        return false;
    }
    for ny in y - 1..=(y + 1).min(occ.h as i64 - 1) {
        for nx in x - 1..=x + 1 {
            let n = (nx as usize, ny as usize);
            if occ.get(n.0, n.1) != FREE && !own.contains(&n) {
                return false;
            }
        }
    }
    true
}

/// Whether the fine cell (x, y) lies in the tank and is rock of `grid`.
fn is_rock(grid: &Grid, occ: &Occupancy, x: i64, y: i64) -> bool {
    x >= 0
        && y >= 0
        && (x as usize) < occ.w
        && (y as usize) < occ.h
        && grid.kind(x as usize / FINE, y as usize / FINE) == CellKind::Rock
}

/// The way out of the rock for a stalk whose foot is the fine cell (x, y), as an angle: away
/// from the rock that touches the cell (below it: up; left of it: to the right; right of it:
/// to the left; above it: down; the first of these that holds), or straight up for a cell of
/// the front layer in front of rock (`behind` is the rock layer's grid). `None` for a cell
/// that touches no rock: a stalk holds on rock, not on sand.
pub fn way_out(x: i64, y: i64, occ: &Occupancy, grid: &Grid, behind: Option<&Grid>) -> Option<f32> {
    use std::f32::consts::{FRAC_PI_2, PI};
    if is_rock(grid, occ, x, y + 1) {
        Some(0.0)
    } else if is_rock(grid, occ, x - 1, y) {
        Some(FRAC_PI_2)
    } else if is_rock(grid, occ, x + 1, y) {
        Some(-FRAC_PI_2)
    } else if is_rock(grid, occ, x, y - 1) {
        Some(PI)
    } else if behind.is_some_and(|rock| is_rock(rock, occ, x, y)) {
        Some(0.0)
    } else {
        None
    }
}

/// The feet along the rock surface within `reach` fine cells of the cell `from`, the distance
/// measured along the surface: (cell, its way out, its distance), nearest first, equals from
/// the top down and then from the left. The surface is every water cell that touches rock
/// (by a side or a corner) or, in the front layer, stands in front of rock; the walk goes
/// from cell to cell of it, round corners, onto walls and under overhangs. Only cells that
/// hold nothing are returned; `from` itself is not.
pub fn feet_along_surface(
    occ: &Occupancy,
    grid: &Grid,
    behind: Option<&Grid>,
    from: (usize, usize),
    reach: usize,
) -> Vec<((usize, usize), f32, usize)> {
    let water = |x: i64, y: i64| {
        x >= 0
            && y >= 0
            && (x as usize) < occ.w
            && (y as usize) < occ.h
            && grid.kind(x as usize / FINE, y as usize / FINE) == CellKind::Water
    };
    let surface = |x: i64, y: i64| {
        water(x, y)
            && ((-1..=1).any(|dy| (-1..=1).any(|dx| is_rock(grid, occ, x + dx, y + dy)))
                || behind.is_some_and(|rock| is_rock(rock, occ, x, y)))
    };
    let mut seen: HashSet<(i64, i64)> = HashSet::new();
    let mut queue = VecDeque::new();
    let start = (from.0 as i64, from.1 as i64);
    seen.insert(start);
    queue.push_back((start, 0usize));
    let mut feet = Vec::new();
    while let Some(((x, y), d)) = queue.pop_front() {
        if d > 0
            && occ.get(x as usize, y as usize) == FREE
            && let Some(angle) = way_out(x, y, occ, grid, behind)
        {
            feet.push(((x as usize, y as usize), angle, d));
        }
        if d == reach {
            continue;
        }
        for dy in -1..=1 {
            for dx in -1..=1 {
                let n = (x + dx, y + dy);
                if (dx, dy) != (0, 0) && surface(n.0, n.1) && seen.insert(n) {
                    queue.push_back((n, d + 1));
                }
            }
        }
    }
    feet.sort_by_key(|((x, y), _, d)| (*d, *y, *x));
    feet
}

/// How crowded the place `at` is: the fine cells within `r` along and down of it (a square)
/// that hold something not of the colony (`own`). Xenia moves from crowded patches into
/// vacant space nearby (Benayahu & Loya 1985, Bull. Mar. Sci. 36:177); a colony spreads
/// towards the less crowded of its feet and gives up its most crowded stalk first.
pub(crate) fn crowding(occ: &Occupancy, own: &HashSet<(usize, usize)>, at: (usize, usize), r: usize) -> usize {
    let (x0, y0) = (at.0.saturating_sub(r), at.1.saturating_sub(r));
    let (x1, y1) = ((at.0 + r).min(occ.w - 1), (at.1 + r).min(occ.h - 1));
    (y0..=y1)
        .flat_map(|y| (x0..=x1).map(move |x| (x, y)))
        .filter(|&(x, y)| occ.get(x, y) != FREE && !own.contains(&(x, y)))
        .count()
}

/// The light (PAR) of the fine cell at (x, y), 0 outside the tank.
fn par_at(light: &LightField, occ: &Occupancy, x: f32, y: f32) -> f64 {
    let (x, y) = (x.round() as i64, y.round() as i64);
    if x < 0 || y < 0 || x as usize >= occ.w || y as usize >= occ.h {
        return 0.0;
    }
    LightField::par(&light.cell[y as usize * occ.w + x as usize])
}

/// The step after the place `tip` in the direction `angle`: the step, and the place it ends
/// at. A step that would round to the cell `last` goes one cell further.
fn step_from(tip: (f32, f32), angle: f32, last: Option<(u16, u16)>) -> Option<(StalkStep, (f32, f32))> {
    let (dx, dy) = dir(angle);
    let mut at = tip;
    for _ in 0..2 {
        at = (at.0 + dx, at.1 + dy);
        let (x, y) = (at.0.round(), at.1.round());
        if x < 0.0 || y < 0.0 || x > u16::MAX as f32 || y > u16::MAX as f32 {
            return None;
        }
        let cell = (x as u16, y as u16);
        if Some(cell) != last {
            return Some((StalkStep { x: cell.0, y: cell.1, upright: dy.abs() >= dx.abs() }, at));
        }
    }
    None
}

/// The cells a step would newly take, if it may be built: all its cells that are not the
/// colony's own are clear, and at least one is new.
fn step_claim(
    step: &StalkStep,
    w: usize,
    occ: &Occupancy,
    grid: &Grid,
    own: &HashSet<(usize, usize)>,
) -> Option<Vec<(usize, usize)>> {
    let mut new = Vec::new();
    for (x, y) in step_cells(step, w) {
        if x >= 0 && y >= 0 && own.contains(&(x as usize, y as usize)) {
            continue;
        }
        if !clear(x, y, occ, grid, own) {
            return None;
        }
        new.push((x as usize, y as usize));
    }
    (!new.is_empty()).then_some(new)
}

/// How a stalk grows by one step: the angle it takes, the step, where it ends, and the cells
/// it newly takes. The first `straight_steps` steps go straight on; after them the stalk
/// turns by up to `steer_deg_per_step` towards the brighter of two probes three cells away at
/// 45° to either side. It then tries that angle and, if the step there may not be built, 30°
/// and 60° to either side.
#[allow(clippy::type_complexity)]
fn next_step(
    stalk: &Stalk,
    so: &Soft,
    occ: &Occupancy,
    grid: &Grid,
    light: &LightField,
    own: &HashSet<(usize, usize)>,
) -> Option<(f32, StalkStep, (f32, f32), Vec<(usize, usize)>)> {
    let mut angle = stalk.angle;
    if stalk.height() as f64 >= so.straight_steps {
        let side = std::f32::consts::FRAC_PI_4;
        let ahead = |a: f32| {
            let (dx, dy) = dir(a);
            par_at(light, occ, stalk.tip.0 + 3.0 * dx, stalk.tip.1 + 3.0 * dy)
        };
        let (left, right) = (ahead(angle - side), ahead(angle + side));
        let turn = (so.steer_deg_per_step as f32).to_radians();
        if right > left {
            angle += turn;
        } else if left > right {
            angle -= turn;
        }
    }
    [0.0f32, 30.0, -30.0, 60.0, -60.0].iter().map(|d| angle + d.to_radians()).find_map(|a| {
        let (step, end) = step_from(stalk.tip, a, Some(stalk.far_end()))?;
        let new = step_claim(&step, width(so), occ, grid, own)?;
        Some((a, step, end, new))
    })
}

/// A new stalk of two steps on the foot `foot`, straight along its way out `angle`: the
/// stalk and its cells, if all of them are clear.
pub(crate) fn start_stalk(
    foot: (usize, usize),
    angle: f32,
    so: &Soft,
    occ: &Occupancy,
    grid: &Grid,
    own: &HashSet<(usize, usize)>,
) -> Option<(Stalk, Vec<(usize, usize)>)> {
    let (dx, dy) = dir(angle);
    let first = StalkStep { x: foot.0 as u16, y: foot.1 as u16, upright: dy.abs() >= dx.abs() };
    let tip = (foot.0 as f32, foot.1 as f32);
    let (second, end) = step_from(tip, angle, Some((first.x, first.y)))?;
    let mut new = step_claim(&first, width(so), occ, grid, own)?;
    for cell in step_claim(&second, width(so), occ, grid, own)? {
        if !new.contains(&cell) {
            new.push(cell);
        }
    }
    // a new stalk stands beside the old ones, not in them: all of its cells are new
    let whole = [first, second]
        .iter()
        .flat_map(|st| step_cells(st, width(so)))
        .all(|(x, y)| x >= 0 && y >= 0 && !own.contains(&(x as usize, y as usize)));
    whole.then_some((Stalk { steps: vec![first, second], tip: end, angle }, new))
}

/// A stalk of `steps` steps on the foot `foot`, straight along `angle`, with its cells: if
/// every step may be built and none of its cells is in `taken`.
pub fn straight_stalk(
    foot: (usize, usize),
    angle: f32,
    steps: usize,
    so: &Soft,
    occ: &Occupancy,
    grid: &Grid,
    taken: &HashSet<(usize, usize)>,
) -> Option<(Stalk, Vec<(usize, usize)>)> {
    let none = HashSet::new();
    let (mut stalk, mut cells) = start_stalk(foot, angle, so, occ, grid, &none)?;
    while stalk.height() < steps {
        let own: HashSet<(usize, usize)> = cells.iter().copied().collect();
        let (step, end) = step_from(stalk.tip, angle, Some(stalk.far_end()))?;
        let new = step_claim(&step, width(so), occ, grid, &own)?;
        cells.extend(new);
        stalk.steps.push(step);
        stalk.tip = end;
    }
    stalk.steps.truncate(steps.max(1));
    cells.iter().all(|cell| !taken.contains(cell)).then_some((stalk, cells))
}

/// Once an hour: lets a living soft colony fit its shape to its tissue.
///
/// 1. Tissue for more than `1 + grow_margin` times its cells: the shortest stalk below
///    `stalk_max_cells` that can take a step (`next_step`) gains one.
/// 2. If no stalk can: a new stalk of two steps starts at a free foot along the rock surface
///    within `spread_cells` of an existing stalk's foot (`feet_along_surface`): the least
///    crowded (`crowding` within half of `spread_cells`), then the nearest, ties by the seed.
/// 3. Tissue for fewer than `shrink_at` times its cells: the far step of the stalk whose foot
///    is most crowded, then of the longest, becomes water, and its tissue moves to the nearest cell left. The colony's last step is
///    never given up; such a colony dies of its tissue (`coral::body`).
///
/// The tissue is measured against the depth the colony would have after the change. New
/// cells carry no tissue; the body builds it. At most `room` cells are claimed (the tank's
/// limit on patches). `grid` and `light` are the colony's layer's; `behind` is the rock
/// layer's grid for a colony of the front layer. The caller tells the world.
#[allow(clippy::too_many_arguments)]
pub fn reshape(
    colony: &mut Colony,
    occ: &mut Occupancy,
    grid: &Grid,
    behind: Option<&Grid>,
    cfg: &WorldConfig,
    light: &LightField,
    sp: &SpeciesDef,
    seed: u64,
    step: u64,
    room: usize,
) -> Reshaped {
    let Some(so) = &sp.soft else { return Reshaped::Same };
    if !colony.alive || colony.stalks.is_empty() {
        return Reshaped::Same;
    }
    let w = width(so);
    let tissue = colony.tissue_c();
    let cells = colony.cells.len();
    let own: HashSet<(usize, usize)> = colony.cells.iter().map(|c| (c.x as usize, c.y as usize)).collect();
    let near = (so.spread_cells / 2.0).floor() as usize;
    let crowd = |at: (u16, u16), occ: &Occupancy| crowding(occ, &own, (at.0 as usize, at.1 as usize), near);

    // 3. Too little tissue: give up a step.
    if (tissue / cell_c(colony.depth_m, so)) < so.shrink_at * cells as f64 {
        if cells <= w {
            return Reshaped::Same;
        }
        let s = (0..colony.stalks.len())
            .max_by_key(|i| (crowd(colony.stalks[*i].foot(), occ), colony.stalks[*i].height(), *i))
            .expect("it has a stalk");
        let gone = colony.stalks[s].steps.pop().expect("a stalk has a step");
        // what the step held that no step left holds
        let kept: HashSet<(usize, usize)> = colony.stalks.iter().flat_map(|st| stalk_cells(st, so)).collect();
        let freed: Vec<(usize, usize)> = step_cells(&gone, w)
            .filter(|(x, y)| *x >= 0 && *y >= 0)
            .map(|(x, y)| (x as usize, y as usize))
            .filter(|cell| own.contains(cell) && !kept.contains(cell))
            .collect();
        if freed.len() == cells {
            // the colony's last cells: it keeps them
            colony.stalks[s].steps.push(gone);
            return Reshaped::Same;
        }
        let mut moved = Vec::new();
        colony.cells.retain(|c| {
            let leaves = freed.contains(&(c.x as usize, c.y as usize));
            if leaves {
                moved.push((c.x as i64, c.y as i64, c.host_c, c.sym_c));
            }
            !leaves
        });
        for (x, y, host, sym) in moved {
            let to = (0..colony.cells.len())
                .min_by_key(|k| {
                    let c = &colony.cells[*k];
                    let (dx, dy) = (c.x as i64 - x, c.y as i64 - y);
                    (dx * dx + dy * dy, *k)
                })
                .expect("the colony keeps a cell");
            colony.cells[to].host_c += host;
            colony.cells[to].sym_c += sym;
        }
        for (x, y) in &freed {
            occ.set(grid, *x, *y, FREE);
        }
        if colony.stalks[s].steps.is_empty() {
            colony.stalks.remove(s);
        } else {
            let end = colony.stalks[s].far_end();
            colony.stalks[s].tip = (end.0 as f32, end.1 as f32);
        }
        colony.set_depth(cfg, sp);
        return Reshaped::Shrank(freed);
    }

    // 1. A step on the shortest stalk that can take one, or 2. a new stalk.
    let mut order: Vec<usize> = (0..colony.stalks.len()).collect();
    order.sort_by_key(|i| (colony.stalks[*i].height(), *i));
    let longer = order.into_iter().find_map(|i| {
        let s = &colony.stalks[i];
        if s.height() as f64 >= so.stalk_max_cells {
            return None;
        }
        next_step(s, so, occ, grid, light, &own).map(|grown| (i, grown))
    });
    enum Claim {
        Step(usize, f32, StalkStep, (f32, f32)),
        Stalk(Stalk),
    }
    let claim = match longer {
        Some((i, (angle, step, end, new))) => Some((Claim::Step(i, angle, step, end), new)),
        None => {
            let reach = so.spread_cells.floor() as usize;
            // how a free foot is ranked: how crowded it is, its distance along the surface, the
            // seed's hash, its place
            type Rank = (usize, usize, u64, usize, usize);
            type Pick = (Rank, Stalk, Vec<(usize, usize)>);
            let mut best: Option<Pick> = None;
            for s in &colony.stalks {
                let foot = s.foot();
                for ((x, y), angle, d) in
                    feet_along_surface(occ, grid, behind, (foot.0 as usize, foot.1 as usize), reach)
                {
                    let key =
                        (crowd((x as u16, y as u16), occ), d, hash64(seed, colony.id as u64, step, x as u64), x, y);
                    if best.as_ref().is_some_and(|(k, _, _)| *k <= key) {
                        continue;
                    }
                    if let Some((stalk, new)) = start_stalk((x, y), angle, so, occ, grid, &own) {
                        best = Some((key, stalk, new));
                    }
                }
            }
            best.map(|(_, stalk, new)| (Claim::Stalk(stalk), new))
        }
    };
    let Some((claim, new)) = claim else {
        let fed = tissue / cell_c(colony.depth_m, so) > (1.0 + so.grow_margin) * cells as f64;
        return if fed { Reshaped::Crowded } else { Reshaped::Same };
    };
    // is there tissue for it, at the depth the colony would then have?
    let mut wider = colony.clone();
    wider.cells.extend(new.iter().map(|(x, y)| blank(*x, *y)));
    wider.set_depth(cfg, sp);
    if tissue / cell_c(wider.depth_m, so) <= (1.0 + so.grow_margin) * cells as f64 || new.len() > room {
        return Reshaped::Same;
    }
    let first_new = colony.cells.len();
    for (x, y) in &new {
        occ.set(grid, *x, *y, SOFT);
        colony.cells.push(blank(*x, *y));
    }
    // the new cells are grown by the tissue beside them: seed host tissue before symbionts
    colony.seed_host(first_new, cell_c(wider.depth_m, so), |_| true);
    colony.seed_symbionts(first_new, |_| true);
    let new_stalk = match claim {
        Claim::Step(i, angle, step, end) => {
            let s = &mut colony.stalks[i];
            s.steps.push(step);
            s.tip = end;
            s.angle = angle;
            None
        }
        Claim::Stalk(stalk) => {
            colony.stalks.push(stalk);
            Some(colony.stalks.len() - 1)
        }
    };
    colony.set_depth(cfg, sp);
    Reshaped::Grew(new, new_stalk)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Layer;
    use crate::coral::species::built_in;
    use crate::coral::{CORAL, Corals, Fine};
    use crate::inventory::Ledger;
    use crate::light::N_BANDS;
    use crate::net::Net;
    use std::f32::consts::{FRAC_PI_2, PI};

    fn soft() -> Soft {
        built_in().remove(1).soft.unwrap()
    }

    #[test]
    fn stalk_cells_and_polyps_by_hand() {
        let so = soft();
        // 3 mm x 3 mm x 3 cm at 2000 mol C per m3: 0.54 mmol
        assert!((cell_c(0.03, &so) - 5.4e-4).abs() < 1e-15);
        assert_eq!(cells_afforded(5.4e-4 * 12.5, 0.03, &so), 12);
        assert_eq!(cells_afforded(5.4e-4 * 12.5, 0.06, &so), 6);
        assert_eq!(cells_afforded(0.0, 0.03, &so), 0);
        let stalk = |height| Stalk::upright(0, 300, height, 3);
        assert_eq!(polyps(&stalk(2), &so), 3);
        assert_eq!(polyps(&stalk(4), &so), 4);
        assert_eq!(polyps(&stalk(5), &so), 4);
        assert_eq!(polyps(&stalk(20), &so), 12);
        assert_eq!(polyps(&stalk(200), &so), 12, "never more than the species' most");
        // an upright stalk holds the rows it held before format 8
        let up = Stalk::upright(10, 30, 4, 3);
        assert_eq!((up.height(), up.foot(), up.far_end()), (4, (11, 30), (11, 27)));
        assert_eq!(up.tip, (11.0, 27.0));
        let cells = stalk_cells(&up, &so);
        assert_eq!(cells.len(), 12);
        assert_eq!(&cells[..3], &[(10, 30), (11, 30), (12, 30)]);
        assert!(cells.iter().all(|(x, y)| (10..13).contains(x) && (27..=30).contains(y)));
        // a step that runs sideways has its side cells above and below
        let across = Stalk { steps: vec![StalkStep { x: 5, y: 9, upright: false }], tip: (5.0, 9.0), angle: FRAC_PI_2 };
        assert_eq!(stalk_cells(&across, &so), vec![(5, 8), (5, 9), (5, 10)]);
    }

    /// A tank of 40 x 30 cells with a floor 2 cells thick (rock, or sand for a front layer).
    struct Stage {
        grid: Grid,
        behind: Option<Grid>,
        cfg: WorldConfig,
        corals: Corals,
        layer: Layer,
        light: LightField,
    }

    const W: usize = 40;
    const H: usize = 30;
    /// The fine row just above the floor.
    const FLOOR: usize = (H - 2) * FINE - 1;

    /// The stage with rock where `rock` says so besides the floor, and no coral.
    fn stage_of(layer: Layer, rock: impl Fn(usize, usize) -> bool) -> Stage {
        let floor = if layer == Layer::Rock { CellKind::Rock } else { CellKind::Sand };
        let mut kinds = vec![CellKind::Water; W * H];
        for y in 0..H {
            for x in 0..W {
                if y >= H - 2 {
                    kinds[y * W + x] = floor;
                } else if rock(x, y) {
                    kinds[y * W + x] = CellKind::Rock;
                }
            }
        }
        let grid = Grid::new(W, H, kinds);
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 1 };
        let (fw, fh) = (W * FINE, H * FINE);
        let corals = Corals {
            species: built_in(),
            colonies: Vec::new(),
            next_id: 1,
            adrift: Vec::new(),
            occ: [Occupancy::new(fw, fh), Occupancy::new(fw, fh)],
            today: Default::default(),
            yesterday: Default::default(),
            today_by_species: Vec::new(),
            yesterday_by_species: Vec::new(),
        };
        let behind = (layer == Layer::Front).then(|| Grid::new(W, H, vec![CellKind::Water; W * H]));
        // dark: a stalk goes straight on unless a test lights the tank
        let light = LightField { cell: vec![[0.0; N_BANDS]; fw * fh] };
        Stage { grid, behind, cfg, corals, layer, light }
    }

    /// The stage with a xenia frag standing on the floor in the middle.
    fn stage(layer: Layer) -> Stage {
        let mut s = stage_of(layer, |_, _| false);
        s.add(1, 40, FLOOR);
        s
    }

    impl Stage {
        fn add(&mut self, species: usize, x: usize, y: usize) {
            let mut ledger = Ledger::default();
            let net = Net::flat([0.0; crate::net::N_OUT]);
            // (the other layer is open water; a front stage has no rock behind it)
            let open = Grid::new(W, H, vec![CellKind::Water; W * H]);
            let grids = if self.layer == Layer::Rock { [&self.grid, &open] } else { [&open, &self.grid] };
            self.corals
                .add_frag(
                    &self.cfg,
                    grids,
                    &mut ledger,
                    species,
                    0,
                    net,
                    self.layer,
                    x,
                    y,
                    0,
                    &crate::params::Params::default_params(),
                )
                .unwrap();
        }
        /// A xenia of one new stalk (two steps) on the foot `foot`, going out at `angle`;
        /// its index.
        fn plant(&mut self, foot: (usize, usize), angle: f32) -> usize {
            let so = soft();
            let l = self.layer as usize;
            let (stalk, cells) = start_stalk(foot, angle, &so, &self.corals.occ[l], &self.grid, &HashSet::new())
                .expect("the foot is free");
            for (x, y) in &cells {
                self.corals.occ[l].set(&self.grid, *x, *y, SOFT);
            }
            let id = self.corals.next_id;
            self.corals.next_id += 1;
            let mut colony = Colony {
                id,
                species: 1,
                form: 0,
                parent: None,
                born_step: 0,
                layer: self.layer,
                behaviour: crate::coral::controller::CoralBehaviour::Network(Net::flat([0.0; crate::net::N_OUT])),
                cells: cells.iter().map(|(x, y)| blank(*x, *y)).collect(),
                tips: Vec::new(),
                stalks: vec![stalk],
                depth_m: 0.03,
                reserve_c: 0.0,
                skeleton_mol: 0.0,
                alive: true,
                last_spawn_step: 0,
            };
            colony.set_depth(&self.cfg, &self.corals.species[1]);
            self.corals.colonies.push(colony);
            self.corals.colonies.len() - 1
        }
        fn reshape_with(&mut self, i: usize, step: u64, room: usize) -> Reshaped {
            let Corals { colonies, occ, species, .. } = &mut self.corals;
            let sp = &species[colonies[i].species as usize];
            let l = self.layer as usize;
            reshape(
                &mut colonies[i],
                &mut occ[l],
                &self.grid,
                self.behind.as_ref(),
                &self.cfg,
                &self.light,
                sp,
                7,
                step,
                room,
            )
        }
        fn reshape(&mut self, i: usize, step: u64) -> Reshaped {
            self.reshape_with(i, step, 1000)
        }
        /// Sets the colony's tissue to `share` of what fills its cells, spread evenly.
        fn feed(&mut self, i: usize, share: f64) {
            let c = &mut self.corals.colonies[i];
            let per_cell = share * cell_c(c.depth_m, &soft());
            for cell in &mut c.cells {
                cell.host_c = per_cell;
                cell.sym_c = 0.0;
            }
        }
        /// Feeds the colony well and lets it reshape, `n` times; how often it grew.
        fn grow(&mut self, i: usize, n: u64) -> usize {
            self.grow_fed(i, n, 1.3)
        }
        /// `grow` with the colony's tissue set to `share` of what fills its cells each time
        /// (a colony that gets wider gets deeper, and then needs more to count as well fed).
        fn grow_fed(&mut self, i: usize, n: u64, share: f64) -> usize {
            (0..n)
                .filter(|step| {
                    self.feed(i, share);
                    matches!(self.reshape(i, *step), Reshaped::Grew(..))
                })
                .count()
        }
        /// Light that comes from above (brighter towards the top) or from the right.
        fn light_from(&mut self, above: bool) {
            let (fw, fh) = (W * FINE, H * FINE);
            for y in 0..fh {
                for x in 0..fw {
                    let v = if above { (fh - y) as f32 } else { x as f32 };
                    self.light.cell[y * fw + x] = [v; N_BANDS];
                }
            }
        }
        fn check(&self) {
            let other = Grid::new(W, H, vec![CellKind::Water; W * H]);
            let grids = if self.layer == Layer::Rock { [&self.grid, &other] } else { [&other, &self.grid] };
            self.corals.check(grids).unwrap();
        }
    }

    #[test]
    fn a_frag_holds_the_tissue_that_fills_it() {
        let s = stage(Layer::Rock);
        let c = &s.corals.colonies[0];
        assert_eq!((c.cells.len(), c.stalks.len(), c.stalks[0].height()), (12, 1, 4));
        let host: f64 = c.cells.iter().map(|k| k.host_c).sum();
        assert!((host / (12.0 * cell_c(c.depth_m, &soft())) - 1.0).abs() < 1e-12, "every cell is full");
        // neither starving nor growing as it comes
        let mut s = s;
        assert_eq!(s.reshape(0, 2), Reshaped::Same);
    }

    #[test]
    fn a_well_fed_xenia_adds_a_row_and_then_a_stalk() {
        let mut s = stage(Layer::Rock);
        // just below the margin: not yet
        s.feed(0, 1.19);
        assert_eq!(s.reshape(0, 2), Reshaped::Same);
        s.feed(0, 1.21);
        let Reshaped::Grew(new, None) = s.reshape(0, 2) else { panic!("it grows: a row, no new stalk") };
        let top = FLOOR - 4;
        assert_eq!(new, vec![(40, top), (41, top), (42, top)]);
        let c = &s.corals.colonies[0];
        assert_eq!((c.cells.len(), c.stalks[0].height()), (15, 5));
        assert!(new.iter().all(|(x, y)| s.corals.occ[0].get(*x, *y) == SOFT));
        assert!(c.cells[12..].iter().all(|k| k.host_c > 0.0), "new cells receive starter host tissue before symbionts");
        s.check();
        // fed further it grows to its full height, row by row, and then starts a stalk
        let full = soft().stalk_max_cells as usize;
        for step in 0..100 {
            s.feed(0, 1.3);
            let before = s.corals.colonies[0].stalks.clone();
            let Reshaped::Grew(new, _) = s.reshape(0, step) else { panic!("it keeps growing") };
            let c = &s.corals.colonies[0];
            if before[0].height() < full {
                assert_eq!((new.len(), c.stalks.len(), c.stalks[0].height()), (3, 1, before[0].height() + 1));
            } else {
                assert_eq!((new.len(), c.stalks.len()), (6, 2), "a new stalk of two rows");
                assert_eq!(c.stalks[1].height(), 2);
                break;
            }
        }
        assert_eq!(s.corals.colonies[0].stalks.len(), 2);
        // now the shorter one gains the rows
        s.feed(0, 1.3);
        assert!(matches!(s.reshape(0, 500), Reshaped::Grew(..)));
        assert_eq!(s.corals.colonies[0].stalks[1].height(), 3);
        assert_eq!(s.corals.colonies[0].stalks[0].height(), full);
        s.check();
    }

    #[test]
    fn a_new_row_takes_symbionts_from_the_row_under_it() {
        // Symbionts multiply only where there are some, and the new row takes over the
        // crown and the light: left without any it could fix nothing, with the old top row
        // shaded under it (the tank of 2026-12-06: fixation fell by 60 % at the new row).
        let mut s = stage(Layer::Rock);
        s.feed(0, 1.21);
        for cell in &mut s.corals.colonies[0].cells {
            cell.sym_c = 1e-9;
        }
        let before: f64 = s.corals.colonies[0].cells.iter().map(|k| k.sym_c).sum();
        let Reshaped::Grew(new, None) = s.reshape(0, 2) else { panic!("it grows a row") };
        let c = &s.corals.colonies[0];
        for (x, y) in &new {
            let at = |x: usize, y: usize| c.cells.iter().find(|k| (k.x as usize, k.y as usize) == (x, y)).unwrap();
            assert_eq!((at(*x, *y).sym_c, at(*x, y + 1).sym_c), (0.5e-9, 0.5e-9), "({x}, {y})");
        }
        let after: f64 = c.cells.iter().map(|k| k.sym_c).sum();
        assert!((after / before - 1.0).abs() < 1e-14, "they move, none are made");
    }

    #[test]
    fn a_new_stalk_stands_on_rock_within_reach() {
        let mut s = stage(Layer::Rock);
        // the only stalk may not rise: something stands a cell above its next row (to the
        // xenia it is another colony's, and nothing may stand within a cell of that)
        for x in 39..44 {
            s.corals.occ[0].set(&s.grid, x, FLOOR - 5, crate::coral::DEAD);
        }
        s.feed(0, 1.3);
        let Reshaped::Grew(new, Some(1)) = s.reshape(0, 2) else { panic!("it spreads: a new stalk, the second") };
        assert_eq!(new.len(), 6);
        let c = &s.corals.colonies[0];
        let stalk = &c.stalks[1];
        assert_eq!(stalk.foot().1 as usize, FLOOR, "on the rock");
        let d = (stalk.foot().0 as i64 - 41).abs();
        assert_eq!(d, 3, "right beside the old stalk, the nearest free foot");
        assert!(new.iter().all(|(_, y)| *y == FLOOR || *y == FLOOR - 1));
        assert!(new.iter().all(|(x, _)| !(40..43).contains(x)), "none of the old stalk's cells");
        // the same seed and step choose the same side
        let mut twin = stage(Layer::Rock);
        for x in 39..44 {
            twin.corals.occ[0].set(&twin.grid, x, FLOOR - 5, crate::coral::DEAD);
        }
        twin.feed(0, 1.3);
        assert_eq!(twin.reshape(0, 2), Reshaped::Grew(new, Some(1)));
    }

    #[test]
    fn xenia_never_claims_rock_sand_or_coral() {
        // a stony frag two cells to the right of the stalk's reach, and the glass on the left
        let mut s = stage(Layer::Rock);
        let r = s.corals.species[0].stony.as_ref().unwrap().branch_radius_cells.ceil() as usize;
        s.add(0, 50, FLOOR - r);
        let full = soft().stalk_max_cells as usize;
        for step in 0..300u64 {
            s.feed(0, 1.3);
            s.reshape(0, step);
        }
        s.check();
        let (xenia, stony) = (&s.corals.colonies[0], &s.corals.colonies[1]);
        assert!(xenia.stalks.len() > 2, "it spread: {:?}", xenia.stalks);
        assert!(xenia.stalks.iter().all(|k| k.height() <= full));
        for a in &xenia.cells {
            assert_eq!(s.grid.kind(a.x as usize / FINE, a.y as usize / FINE), CellKind::Water);
            assert!(a.y >= 1 && a.x >= 1 && (a.x as usize) < W * FINE - 1);
            for b in &stony.cells {
                let (dx, dy) = ((a.x as i64 - b.x as i64).abs(), (a.y as i64 - b.y as i64).abs());
                assert!(dx > 1 || dy > 1, "({}, {}) touches the stony coral", a.x, a.y);
            }
        }
        assert_eq!(stony.cells.len(), crate::testutil::disc_cells(r as f64), "the stony coral is as it was");
        assert!(stony.cells.iter().all(|b| s.corals.occ[0].get(b.x as usize, b.y as usize) == CORAL));
        // every stalk stands on the rock, and the cells are those of the stalks
        assert!(xenia.stalks.iter().all(|k| k.foot().1 as usize == FLOOR));
        let held: HashSet<(usize, usize)> = xenia.stalks.iter().flat_map(|k| stalk_cells(k, &soft())).collect();
        let cells: HashSet<(usize, usize)> = xenia.cells.iter().map(|k| (k.x as usize, k.y as usize)).collect();
        assert_eq!(held, cells);
        // the patch limit holds
        let mut s = stage(Layer::Rock);
        s.feed(0, 1.3);
        assert_eq!(s.reshape_with(0, 2, 2), Reshaped::Same, "3 cells do not fit in room for 2");
        assert!(matches!(s.reshape_with(0, 2, 3), Reshaped::Grew(..)));
    }

    #[test]
    fn a_starving_xenia_frees_its_cells() {
        let mut s = stage(Layer::Rock);
        s.feed(0, 0.71);
        assert_eq!(s.reshape(0, 2), Reshaped::Same, "just above the threshold: not yet");
        s.feed(0, 0.69);
        s.corals.colonies[0].cells[9].sym_c = 1e-9; // a top cell with symbionts
        let tissue = s.corals.colonies[0].tissue_c();
        let top = FLOOR - 3;
        assert_eq!(s.reshape(0, 2), Reshaped::Shrank(vec![(40, top), (41, top), (42, top)]));
        let c = &s.corals.colonies[0];
        assert_eq!((c.cells.len(), c.stalks[0].height()), (9, 3));
        assert_eq!(c.stalks[0].tip, (41.0, (top + 1) as f32), "the next step starts from the new far end");
        assert!((c.tissue_c() / tissue - 1.0).abs() < 1e-14, "the tissue moved down");
        let fine = Fine { grid: &s.grid, occ: &s.corals.occ[0] };
        assert!((40..43).all(|x| fine.is_water(x, top)));
        // the row below holds twice as much as the others
        let per = |y: usize| c.cells.iter().filter(|k| k.y as usize == y).map(|k| k.host_c + k.sym_c).sum::<f64>();
        assert!((per(top + 1) / per(top + 2) - 2.0).abs() < 1e-5);
        s.check();
        // starved on, it shrinks to its last row and keeps that
        for step in 0..10 {
            s.feed(0, 0.1);
            s.reshape(0, step);
        }
        let c = &s.corals.colonies[0];
        assert_eq!((c.cells.len(), c.stalks.len(), c.stalks[0].height()), (3, 1, 1));
        s.check();
    }

    #[test]
    fn a_stalk_that_gives_up_its_last_step_is_gone() {
        // two stalks of two steps: the later one goes first, step by step, and then is no more
        let mut s = stage_of(Layer::Rock, |_, _| false);
        let i = s.plant((20, FLOOR), 0.0);
        let (second, cells) =
            start_stalk((30, FLOOR), 0.0, &soft(), &s.corals.occ[0], &s.grid, &HashSet::new()).unwrap();
        for (x, y) in &cells {
            s.corals.occ[0].set(&s.grid, *x, *y, SOFT);
            s.corals.colonies[i].cells.push(blank(*x, *y));
        }
        s.corals.colonies[i].stalks.push(second);
        s.check();
        s.feed(i, 0.5);
        let tissue = s.corals.colonies[i].tissue_c();
        let row = |x: usize, y: usize| vec![(x - 1, y), (x, y), (x + 1, y)];
        // of two equally long stalks the later one gives a step, then the longer one, then
        // the later one again: its last
        assert_eq!(s.reshape(i, 2), Reshaped::Shrank(row(30, FLOOR - 1)));
        s.feed(i, 0.5);
        assert_eq!(s.reshape(i, 3), Reshaped::Shrank(row(20, FLOOR - 1)));
        s.feed(i, 0.5);
        let before = s.corals.colonies[i].tissue_c();
        assert_eq!(s.reshape(i, 4), Reshaped::Shrank(row(30, FLOOR)));
        let c = &s.corals.colonies[i];
        assert_eq!((c.stalks.len(), c.cells.len()), (1, 3));
        assert_eq!(c.stalks[0].foot(), (20, FLOOR as u16));
        assert!(tissue > 0.0 && (c.tissue_c() / before - 1.0).abs() < 1e-14, "its tissue went to the cells left");
        s.check();
        // the colony's last step stays
        s.feed(i, 0.1);
        assert_eq!(s.reshape(i, 5), Reshaped::Same);
    }

    #[test]
    fn a_new_stalk_goes_to_the_emptier_side() {
        // Xenia moves from crowded patches into vacant space nearby (Benayahu & Loya 1985).
        // The stalk may not rise, and something stands on the floor to its right: whatever
        // the seed's hash says, the new stalk goes to the left.
        for step in 0..20 {
            let mut s = stage(Layer::Rock);
            for x in 39..44 {
                s.corals.occ[0].set(&s.grid, x, FLOOR - 5, crate::coral::DEAD);
            }
            for y in FLOOR - 2..=FLOOR {
                s.corals.occ[0].set(&s.grid, 47, y, crate::coral::DEAD);
            }
            s.feed(0, 1.3);
            let Reshaped::Grew(_, Some(1)) = s.reshape(0, step) else { panic!("it spreads") };
            let foot = s.corals.colonies[0].stalks[1].foot();
            assert_eq!(foot, (38, FLOOR as u16), "step {step}: the nearest foot on the empty side");
        }
    }

    #[test]
    fn a_crowded_stalk_is_given_up_first() {
        // Two equal stalks, something standing beside the earlier one's foot: a starving
        // colony gives up that stalk first (alone, it would give up the later one).
        let mut s = stage_of(Layer::Rock, |_, _| false);
        let i = s.plant((20, FLOOR), 0.0);
        let (second, cells) =
            start_stalk((30, FLOOR), 0.0, &soft(), &s.corals.occ[0], &s.grid, &HashSet::new()).unwrap();
        for (x, y) in &cells {
            s.corals.occ[0].set(&s.grid, *x, *y, SOFT);
            s.corals.colonies[i].cells.push(blank(*x, *y));
        }
        s.corals.colonies[i].stalks.push(second);
        s.corals.occ[0].set(&s.grid, 17, FLOOR, crate::coral::DEAD);
        let row = |x: usize, y: usize| vec![(x - 1, y), (x, y), (x + 1, y)];
        s.feed(i, 0.5);
        assert_eq!(s.reshape(i, 2), Reshaped::Shrank(row(20, FLOOR - 1)));
        s.feed(i, 0.5);
        assert_eq!(s.reshape(i, 3), Reshaped::Shrank(row(20, FLOOR)), "and then it is gone");
        let c = &s.corals.colonies[i];
        assert_eq!((c.stalks.len(), c.stalks[0].foot()), (1, (30, FLOOR as u16)));
    }

    #[test]
    fn crowding_counts_what_is_not_the_colonys_own() {
        let s = stage(Layer::Rock);
        let own: HashSet<(usize, usize)> =
            s.corals.colonies[0].cells.iter().map(|k| (k.x as usize, k.y as usize)).collect();
        assert_eq!(crowding(&s.corals.occ[0], &own, (41, FLOOR), 4), 0, "its own cells do not count");
        let mut occ = s.corals.occ[0].clone();
        occ.set(&s.grid, 45, FLOOR, crate::coral::DEAD);
        occ.set(&s.grid, 46, FLOOR, crate::coral::DEAD);
        occ.set(&s.grid, 41, FLOOR - 5, crate::coral::DEAD);
        assert_eq!(crowding(&occ, &own, (41, FLOOR), 4), 1, "within four cells along and down");
        assert_eq!(crowding(&occ, &HashSet::new(), (0, 0), 4), 0, "at the edge of the tank");
    }

    #[test]
    fn the_way_out_of_the_rock() {
        // a block of rock in the water: cells 10..=15 across, 10..=14 down
        let s = stage_of(Layer::Rock, |x, y| (10..=15).contains(&x) && (10..=14).contains(&y));
        let occ = &s.corals.occ[0];
        let out = |x: usize, y: usize| way_out(x as i64, y as i64, occ, &s.grid, None);
        let (left, right, top, bottom) = (10 * FINE, 15 * FINE + 1, 10 * FINE, 14 * FINE + 1);
        assert_eq!(out(left + 3, top - 1), Some(0.0), "on its top: up");
        assert_eq!(out(right + 1, top + 3), Some(FRAC_PI_2), "on its right wall: to the right");
        assert_eq!(out(left - 1, top + 3), Some(-FRAC_PI_2), "on its left wall: to the left");
        assert_eq!(out(left + 3, bottom + 1), Some(PI), "under it: down");
        assert_eq!(out(left - 1, top - 1), None, "a cell at its corner touches no rock by a side");
        assert_eq!(out(left - 5, top), None, "nor does open water");
        // in the front layer, in front of rock: up
        let front = stage_of(Layer::Front, |_, _| false);
        let wall = Grid::new(W, H, vec![CellKind::Rock; W * H]);
        assert_eq!(way_out(20, 20, &front.corals.occ[1], &front.grid, Some(&wall)), Some(0.0));
        assert_eq!(way_out(20, 20, &front.corals.occ[1], &front.grid, front.behind.as_ref()), None);
    }

    #[test]
    fn a_stalk_grows_straight_out_of_a_wall() {
        // a wall of rock on the left; the stalk's foot on its face
        let mut s = stage_of(Layer::Rock, |x, _| x < 10);
        let foot = (10 * FINE, 20);
        let i = s.plant(foot, FRAC_PI_2);
        assert_eq!(s.grow(i, 1), 1);
        let stalk = &s.corals.colonies[i].stalks[0];
        assert_eq!(stalk.height(), 3);
        assert_eq!(stalk.far_end(), ((foot.0 + 2) as u16, foot.1 as u16), "three steps out along the way out");
        assert!(stalk.steps.iter().all(|st| !st.upright), "it runs sideways: its side cells are above and below");
        let cells: HashSet<(usize, usize)> =
            s.corals.colonies[i].cells.iter().map(|k| (k.x as usize, k.y as usize)).collect();
        let want: HashSet<(usize, usize)> = (0..3).flat_map(|dx| (19..=21).map(move |y| (foot.0 + dx, y))).collect();
        assert_eq!(cells, want);
        s.check();
    }

    #[test]
    fn then_it_turns_toward_the_light() {
        let mut s = stage_of(Layer::Rock, |x, _| x < 10);
        s.light_from(true);
        let foot = (10 * FINE, 40);
        let i = s.plant(foot, FRAC_PI_2);
        assert_eq!(s.grow(i, 12), 12, "it grows every time");
        let stalk = &s.corals.colonies[i].stalks[0];
        assert_eq!(stalk.height(), 14);
        // the first three steps went straight out
        assert!(stalk.steps[..3].iter().all(|st| st.y as usize == foot.1));
        assert!((stalk.far_end().1 as usize) < foot.1 - 3, "the far end is above the foot: {:?}", stalk.far_end());
        assert!((stalk.far_end().0 as usize) > foot.0 + 2, "and away from the wall");
        assert!(stalk.angle.abs() < 0.2, "it points up now: {}", stalk.angle);
        // each step turned by no more than the species allows
        let so = soft();
        let cells: HashSet<(usize, usize)> =
            s.corals.colonies[i].cells.iter().map(|k| (k.x as usize, k.y as usize)).collect();
        assert_eq!(cells, stalk_cells(stalk, &so).into_iter().collect(), "its cells are those of its steps");
        s.check();
    }

    #[test]
    fn a_stalk_hangs_from_an_overhang_and_bends_out() {
        // a ledge of rock over open water, lit from the right
        let mut s = stage_of(Layer::Rock, |x, y| (5..=15).contains(&x) && (8..=9).contains(&y));
        s.light_from(false);
        let foot = (20, 10 * FINE);
        assert_eq!(way_out(20, 20, &s.corals.occ[0], &s.grid, None), Some(PI), "under the ledge: down");
        let i = s.plant(foot, PI);
        let grew = s.grow_fed(i, 18, 2.0);
        assert!(grew >= 16, "it grew {grew} times: {:?}", s.corals.colonies[i].stalks[0]);
        let stalk = &s.corals.colonies[i].stalks[0];
        assert!(stalk.steps[..3].iter().all(|st| st.x == 20 && st.upright), "it hangs straight down at first");
        assert_eq!(stalk.steps[2].y, 22);
        assert!(
            stalk.far_end().0 as usize > 15 * FINE + 1,
            "it ends outside the ledge's columns: {:?}",
            stalk.far_end()
        );
        s.check();
    }

    #[test]
    fn a_new_stalk_goes_round_a_corner() {
        // a block of rock; a stalk on its top at the right edge; the rest of the top is taken
        let mut s = stage_of(Layer::Rock, |x, y| (10..=13).contains(&x) && (14..=20).contains(&y));
        let top = 14 * FINE - 1;
        let edge = 13 * FINE; // the foot's cells are the block's last three columns
        let i = s.plant((edge, top), 0.0);
        for x in 10 * FINE - 1..edge - 2 {
            s.corals.occ[0].set(&s.grid, x, top, crate::coral::DEAD);
        }
        // it may not rise either
        for x in edge - 2..=edge + 2 {
            s.corals.occ[0].set(&s.grid, x, top - 3, crate::coral::DEAD);
        }
        let feet = feet_along_surface(&s.corals.occ[0], &s.grid, None, (edge, top), soft().spread_cells as usize);
        s.feed(i, 1.3);
        let Reshaped::Grew(new, Some(1)) = s.reshape(i, 2) else { panic!("a new stalk") };
        let stalk = &s.corals.colonies[i].stalks[1];
        assert_eq!(stalk.foot().0 as usize, 14 * FINE, "its foot is on the block's right face");
        assert!(stalk.foot().1 as usize > top, "below the top: {:?}", stalk.foot());
        assert_eq!(stalk.angle, FRAC_PI_2, "and it goes out to the right");
        assert_eq!(new.len(), 6);
        // the distance is counted along the surface: the foot is within reach by that count
        let found =
            feet.iter().find(|(cell, _, _)| *cell == (stalk.foot().0 as usize, stalk.foot().1 as usize)).unwrap();
        assert!(found.2 >= 2 && found.2 <= soft().spread_cells as usize, "{found:?}");
        assert!(feet.windows(2).all(|p| p[0].2 <= p[1].2), "nearest first");
    }

    #[test]
    fn no_stalk_stands_on_sand() {
        // the front layer's bed is sand, with no rock behind it
        let mut s = stage_of(Layer::Front, |_, _| false);
        assert_eq!(way_out(40, FLOOR as i64, &s.corals.occ[1], &s.grid, s.behind.as_ref()), None);
        assert!(feet_along_surface(&s.corals.occ[1], &s.grid, s.behind.as_ref(), (40, FLOOR), 8).is_empty());
        // a xenia that stands there all the same (set as a frag) cannot spread along it
        s.add(1, 40, FLOOR);
        let full = soft().stalk_max_cells as u64;
        let grew = s.grow(0, full + 20);
        assert_eq!(s.corals.colonies[0].stalks.len(), 1);
        assert_eq!(grew as u64, full - 4, "it only grows to its full height");
    }

    #[test]
    fn a_front_xenia_spreads_in_front_of_rock() {
        let mut s = stage(Layer::Front);
        s.behind = Some(Grid::new(W, H, vec![CellKind::Rock; W * H]));
        let full = soft().stalk_max_cells as u64;
        s.grow(0, full + 30);
        let c = &s.corals.colonies[0];
        assert!(c.stalks.len() >= 3, "{:?}", c.stalks);
        assert!(c.stalks.iter().all(|k| k.steps.iter().all(|st| st.upright)), "in front of rock a stalk goes up");
        assert!(s.corals.occ[Layer::Rock as usize].is_empty(), "nothing in the rock layer");
        assert!(c.cells.iter().all(|k| s.corals.occ[Layer::Front as usize].get(k.x as usize, k.y as usize) == SOFT));
        s.check();
    }

    #[test]
    fn the_crown_sits_at_the_far_end() {
        let mut s = stage_of(Layer::Rock, |x, _| x < 10);
        let i = s.plant((10 * FINE, 20), FRAC_PI_2);
        s.grow(i, 2);
        let so = soft();
        let c = &s.corals.colonies[i];
        let areas = crown_areas(c, &so);
        let end = c.stalks[0].far_end();
        let n = polyps(&c.stalks[0], &so) as f64;
        for (cell, area) in c.cells.iter().zip(&areas) {
            if cell.x == end.0 {
                assert!((area - n * so.polyp_area_m2 / 3.0).abs() < 1e-18);
            } else {
                assert_eq!(*area, 0.0);
            }
        }
        assert!((areas.iter().sum::<f64>() - n * so.polyp_area_m2).abs() < 1e-18);
    }

    #[test]
    fn overlapping_xenia_stalk_crowns_sum_instead_of_dropping() {
        let mut s = stage_of(Layer::Rock, |x, _| x < 10);
        let i = s.plant((10 * FINE, 20), FRAC_PI_2);
        let so = soft();
        let c = &mut s.corals.colonies[i];
        let dup = c.stalks[0].clone();
        c.stalks.push(dup);
        let areas = crown_areas(c, &so);
        let n = polyps(&c.stalks[0], &so) as f64;
        assert!(
            (areas.iter().sum::<f64>() - 2.0 * n * so.polyp_area_m2).abs() < 1e-18,
            "two overlapping stalks must sum to 2x crown area, got {}",
            areas.iter().sum::<f64>()
        );
    }
}
