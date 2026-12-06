//! A soft coral's shape: stalks of tissue that gain rows while the colony is well fed, new
//! stalks beside the old ones, and rows given up when the tissue wastes. The polyps on a
//! stalk's top row (its crown) are not cells: they add tissue area there, and their pulsing
//! stirs the water over the crown (`coral::body`).

use std::collections::HashSet;

use crate::config::{FINE, FINE_M, WorldConfig};
use crate::coral::species::{Soft, SpeciesDef};
use crate::coral::{Colony, CoralCell, FREE, Occupancy, SOFT, Stalk};
use crate::grid::{CellKind, Grid};
use crate::rng::hash64;

/// The tissue carbon that fills one fine cell of a stalk `depth_m` deep, mol.
pub fn cell_c(depth_m: f64, so: &Soft) -> f64 {
    so.c_per_m3 * FINE_M * FINE_M * depth_m
}

/// How many fine cells of stalk the tissue fills.
pub fn cells_afforded(tissue_c: f64, depth_m: f64, so: &Soft) -> usize {
    (tissue_c.max(0.0) / cell_c(depth_m, so)).floor() as usize
}

/// The polyps on a stalk: two, and one more for every two rows, up to the species' most.
pub fn polyps(stalk: &Stalk, so: &Soft) -> u8 {
    (2.0 + (stalk.height / 2) as f64).min(so.polyps_max) as u8
}

fn width(so: &Soft) -> usize {
    so.stalk_width_cells.round() as usize
}

/// The fine row of a stalk's top.
fn top_row(stalk: &Stalk) -> usize {
    stalk.base_y as usize + 1 - stalk.height as usize
}

/// The tissue area the polyps add to every cell of the colony, m²: each polyp adds
/// `polyp_area_m2`, shared evenly by the cells of its stalk's top row; 0 for all other cells.
pub fn crown_areas(colony: &Colony, so: &Soft) -> Vec<f64> {
    let w = width(so);
    colony
        .cells
        .iter()
        .map(|cell| {
            let (x, y) = (cell.x as usize, cell.y as usize);
            colony
                .stalks
                .iter()
                .find(|s| y == top_row(s) && (s.x as usize..s.x as usize + w).contains(&x))
                .map_or(0.0, |s| polyps(s, so) as f64 * so.polyp_area_m2 / w as f64)
        })
        .collect()
}

/// What `reshape` did.
#[derive(Clone, Debug, PartialEq)]
pub enum Reshaped {
    Same,
    /// These fine cells were claimed; the index of the stalk they started, if they are a
    /// new stalk and not a row on an old one.
    Grew(Vec<(usize, usize)>, Option<usize>),
    /// These fine cells are water again.
    Shrank(Vec<(usize, usize)>),
}

fn blank(x: usize, y: usize) -> CoralCell {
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

/// Whether a stalk may stand with its left foot at (x, y): its `w` cells there are either
/// each directly above rock or sand of their own layer, or (in the front layer, where
/// `behind` is the rock layer's grid) each in front of rock.
fn footed(x: i64, y: i64, w: usize, occ: &Occupancy, grid: &Grid, behind: Option<&Grid>) -> bool {
    let cells = || (0..w as i64).map(move |k| ((x + k) as usize, y as usize));
    let below = y + 1 < occ.h as i64
        && cells().all(|(cx, cy)| matches!(grid.kind(cx / FINE, (cy + 1) / FINE), CellKind::Rock | CellKind::Sand));
    let before = behind.is_some_and(|rock| cells().all(|(cx, cy)| rock.kind(cx / FINE, cy / FINE) == CellKind::Rock));
    below || before
}

/// How a free foot is ranked: its squared distance to a stalk, then the seed's hash, then
/// its place.
type FootKey = (i64, u64, i64, i64);

/// Once an hour: lets a living soft colony fit its shape to its tissue.
///
/// 1. Tissue for more than `1 + grow_margin` times its cells: the lowest stalk below
///    `stalk_max_cells` that has open water above its whole top gains a row.
/// 2. If no stalk can: a new stalk of two rows starts at the nearest free foot within
///    `spread_cells` of an existing stalk (ties by the seed).
/// 3. Tissue for fewer than `shrink_at` times its cells: the top row of the tallest stalk
///    becomes water, and its tissue moves to the row below (from a stalk's last row: to the
///    nearest cell left). The colony's last row is never given up; such a colony dies of
///    its tissue (`coral::body`).
///
/// The tissue is measured against the depth the colony would have after the change. New
/// cells carry no tissue; the body builds it. At most `room` cells are claimed (the tank's
/// limit on patches). `grid` is the colony's layer; `behind` is the rock layer's grid for a
/// colony of the front layer. The caller tells the world.
#[allow(clippy::too_many_arguments)]
pub fn reshape(
    colony: &mut Colony,
    occ: &mut Occupancy,
    grid: &Grid,
    behind: Option<&Grid>,
    cfg: &WorldConfig,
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

    // 3. Too little tissue: give up a row.
    if (tissue / cell_c(colony.depth_m, so)) < so.shrink_at * cells as f64 {
        if cells <= w {
            return Reshaped::Same;
        }
        let s = (0..colony.stalks.len()).max_by_key(|i| (colony.stalks[*i].height, *i)).expect("it has a stalk");
        let stalk = colony.stalks[s].clone();
        let y = top_row(&stalk);
        let freed: Vec<(usize, usize)> = (stalk.x as usize..stalk.x as usize + w).map(|x| (x, y)).collect();
        let mut moved = Vec::new();
        colony.cells.retain(|c| {
            let gone = freed.contains(&(c.x as usize, c.y as usize));
            if gone {
                moved.push((c.x as usize, c.host_c, c.sym_c));
            }
            !gone
        });
        for (x, host, sym) in moved {
            let to = if stalk.height > 1 {
                colony.cells.iter().position(|c| (c.x as usize, c.y as usize) == (x, y + 1))
            } else {
                (0..colony.cells.len()).min_by_key(|k| {
                    let c = &colony.cells[*k];
                    let (dx, dy) = (c.x as i64 - x as i64, c.y as i64 - y as i64);
                    (dx * dx + dy * dy, *k)
                })
            }
            .expect("the colony keeps a cell");
            colony.cells[to].host_c += host;
            colony.cells[to].sym_c += sym;
        }
        for (x, y) in &freed {
            occ.set(grid, *x, *y, FREE);
        }
        colony.stalks[s].height -= 1;
        if colony.stalks[s].height == 0 {
            colony.stalks.remove(s);
        }
        colony.set_depth(cfg, sp);
        return Reshaped::Shrank(freed);
    }

    // 1. A row on the lowest stalk that has room above, or 2. a new stalk.
    let mut order: Vec<usize> = (0..colony.stalks.len()).collect();
    order.sort_by_key(|i| (colony.stalks[*i].height, *i));
    let row = order.into_iter().find_map(|i| {
        let s = &colony.stalks[i];
        if s.height as f64 >= so.stalk_max_cells {
            return None;
        }
        let y = top_row(s) as i64 - 1;
        let new: Vec<(usize, usize)> = (s.x as usize..s.x as usize + w).map(|x| (x, y.max(0) as usize)).collect();
        new.iter().all(|(x, _)| clear(*x as i64, y, occ, grid, &own)).then_some((Some(i), new))
    });
    let claim = row.or_else(|| {
        let reach = so.spread_cells.floor() as i64;
        let mut best: Option<(FootKey, Vec<(usize, usize)>)> = None;
        for s in &colony.stalks {
            let (sx, sy) = (s.x as i64, s.base_y as i64);
            for y in sy - reach..=sy + reach {
                for x in sx - reach..=sx + reach {
                    let d2 = (x - sx).pow(2) + (y - sy).pow(2);
                    if d2 as f64 > so.spread_cells * so.spread_cells {
                        continue;
                    }
                    let key = (d2, hash64(seed, colony.id as u64, step, x.max(0) as u64), x, y);
                    if best.as_ref().is_some_and(|(k, _)| *k <= key) {
                        continue;
                    }
                    let new: Vec<(i64, i64)> =
                        (0..2).flat_map(|up| (0..w as i64).map(move |k| (x + k, y - up))).collect();
                    if new.iter().all(|(cx, cy)| clear(*cx, *cy, occ, grid, &own)) && footed(x, y, w, occ, grid, behind)
                    {
                        best = Some((key, new.iter().map(|(cx, cy)| (*cx as usize, *cy as usize)).collect()));
                    }
                }
            }
        }
        best.map(|(_, new)| (None, new))
    });
    let Some((stalk, new)) = claim else { return Reshaped::Same };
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
    // the new cells are grown by the tissue beside them and take symbionts with them
    colony.seed_symbionts(first_new, |_| true);
    let new_stalk = match stalk {
        Some(i) => {
            colony.stalks[i].height += 1;
            None
        }
        None => {
            let (x, y) = new[0];
            colony.stalks.push(Stalk { x: x as u16, base_y: y as u16, height: 2 });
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
    use crate::light::Opaque;
    use crate::net::Net;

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
        let stalk = |height| Stalk { x: 0, base_y: 30, height };
        assert_eq!(polyps(&stalk(2), &so), 3);
        assert_eq!(polyps(&stalk(4), &so), 4);
        assert_eq!(polyps(&stalk(5), &so), 4);
        assert_eq!(polyps(&stalk(20), &so), 12);
        assert_eq!(polyps(&stalk(200), &so), 12, "never more than the species' most");
    }

    /// A tank of 40 x 30 cells of water over a floor 2 cells thick (rock, or sand for a
    /// front layer), with a xenia frag standing on the floor in the middle.
    struct Stage {
        grid: Grid,
        behind: Option<Grid>,
        cfg: WorldConfig,
        corals: Corals,
        layer: Layer,
    }

    const W: usize = 40;
    const H: usize = 30;
    /// The fine row just above the floor.
    const FLOOR: usize = (H - 2) * FINE - 1;

    fn stage(layer: Layer) -> Stage {
        let floor = if layer == Layer::Rock { CellKind::Rock } else { CellKind::Sand };
        let mut kinds = vec![CellKind::Water; W * H];
        for y in H - 2..H {
            for x in 0..W {
                kinds[y * W + x] = floor;
            }
        }
        let grid = Grid::new(W, H, kinds);
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 1 };
        let (fw, fh) = (W * FINE, H * FINE);
        let corals = Corals {
            species: built_in(),
            colonies: Vec::new(),
            next_id: 1,
            flow_stale: false,
            occ: [Occupancy::new(fw, fh), Occupancy::new(fw, fh)],
            today: Default::default(),
            yesterday: Default::default(),
        };
        let behind = (layer == Layer::Front).then(|| Grid::new(W, H, vec![CellKind::Water; W * H]));
        let mut s = Stage { grid, behind, cfg, corals, layer };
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
        fn reshape_with(&mut self, i: usize, step: u64, room: usize) -> Reshaped {
            let Corals { colonies, occ, species, .. } = &mut self.corals;
            let sp = &species[colonies[i].species as usize];
            let l = self.layer as usize;
            reshape(&mut colonies[i], &mut occ[l], &self.grid, self.behind.as_ref(), &self.cfg, sp, 7, step, room)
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
        assert_eq!((c.cells.len(), c.stalks.len(), c.stalks[0].height), (12, 1, 4));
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
        assert_eq!((c.cells.len(), c.stalks[0].height), (15, 5));
        assert!(new.iter().all(|(x, y)| s.corals.occ[0].get(*x, *y) == SOFT));
        assert!(c.cells[12..].iter().all(|k| k.host_c == 0.0), "new cells are bare");
        s.check();
        // fed further it grows to its full height, row by row, and then starts a stalk
        let full = soft().stalk_max_cells as u16;
        for step in 0..100 {
            s.feed(0, 1.3);
            let before = s.corals.colonies[0].stalks.clone();
            let Reshaped::Grew(new, _) = s.reshape(0, step) else { panic!("it keeps growing") };
            let c = &s.corals.colonies[0];
            if before[0].height < full {
                assert_eq!((new.len(), c.stalks.len(), c.stalks[0].height), (3, 1, before[0].height + 1));
            } else {
                assert_eq!((new.len(), c.stalks.len()), (6, 2), "a new stalk of two rows");
                assert_eq!(c.stalks[1].height, 2);
                break;
            }
        }
        assert_eq!(s.corals.colonies[0].stalks.len(), 2);
        // now the lower one gains the rows
        s.feed(0, 1.3);
        assert!(matches!(s.reshape(0, 500), Reshaped::Grew(..)));
        assert_eq!(s.corals.colonies[0].stalks[1].height, 3);
        assert_eq!(s.corals.colonies[0].stalks[0].height, full);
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
        assert_eq!(stalk.base_y as usize, FLOOR, "on the rock");
        let d = (stalk.x as i64 - 40).abs();
        assert_eq!(d, 3, "right beside the old stalk, the nearest free foot");
        assert!(new.iter().all(|(_, y)| *y == FLOOR || *y == FLOOR - 1));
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
        s.add(0, 50, FLOOR - 2);
        let full = soft().stalk_max_cells as u16;
        for step in 0..300u64 {
            s.feed(0, 1.3);
            s.reshape(0, step);
        }
        s.check();
        let (xenia, stony) = (&s.corals.colonies[0], &s.corals.colonies[1]);
        assert!(xenia.stalks.len() > 2, "it spread: {:?}", xenia.stalks);
        assert!(xenia.stalks.iter().all(|k| k.height <= full));
        for a in &xenia.cells {
            assert_eq!(s.grid.kind(a.x as usize / FINE, a.y as usize / FINE), CellKind::Water);
            assert!(a.y >= 1 && a.x >= 1 && (a.x as usize) < W * FINE - 1);
            for b in &stony.cells {
                let (dx, dy) = ((a.x as i64 - b.x as i64).abs(), (a.y as i64 - b.y as i64).abs());
                assert!(dx > 1 || dy > 1, "({}, {}) touches the stony coral", a.x, a.y);
            }
        }
        assert_eq!(stony.cells.len(), 13, "the stony coral is as it was");
        assert!(stony.cells.iter().all(|b| s.corals.occ[0].get(b.x as usize, b.y as usize) == CORAL));
        // every stalk stands on the rock
        assert!(xenia.stalks.iter().all(|k| k.base_y as usize == FLOOR));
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
        assert_eq!((c.cells.len(), c.stalks[0].height), (9, 3));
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
        assert_eq!((c.cells.len(), c.stalks.len(), c.stalks[0].height), (3, 1, 1));
        s.check();
        // a second stalk's last row moves to the nearest cell left, and the stalk is gone
        let mut s = stage(Layer::Rock);
        s.corals.colonies[0].stalks[0].height = 4;
        let c = &mut s.corals.colonies[0];
        c.stalks.push(Stalk { x: 46, base_y: FLOOR as u16, height: 1 });
        for x in 46..49 {
            c.cells.push(blank(x, FLOOR));
        }
        for x in 46..49 {
            s.corals.occ[0].set(&s.grid, x, FLOOR, SOFT);
        }
        s.corals.colonies[0].stalks[0].height = 1; // make the far one the tallest by index
        s.corals.colonies[0].cells.retain(|k| k.y as usize == FLOOR);
        for y in FLOOR - 3..FLOOR {
            for x in 40..43 {
                s.corals.occ[0].set(&s.grid, x, y, FREE);
            }
        }
        s.feed(0, 0.5);
        let tissue = s.corals.colonies[0].tissue_c();
        assert_eq!(s.reshape(0, 2), Reshaped::Shrank(vec![(46, FLOOR), (47, FLOOR), (48, FLOOR)]));
        let c = &s.corals.colonies[0];
        assert_eq!((c.stalks.len(), c.cells.len()), (1, 3));
        assert!((c.tissue_c() / tissue - 1.0).abs() < 1e-14);
        assert!(
            c.cells.iter().find(|k| k.x == 42).unwrap().host_c > c.cells.iter().find(|k| k.x == 40).unwrap().host_c
        );
        s.check();
    }

    #[test]
    fn a_front_xenia_spreads_along_the_bed() {
        let mut s = stage(Layer::Front);
        s.corals.colonies[0].stalks[0].height = 4;
        // keep the stalk from rising, so that it spreads
        for step in 0..40u64 {
            s.feed(0, 1.3);
            let full = soft().stalk_max_cells as u16;
            for k in &mut s.corals.colonies[0].stalks {
                if k.height >= 6 {
                    k.height = full; // (pretend: as high as it may be)
                }
            }
            s.reshape(0, step);
            for k in &mut s.corals.colonies[0].stalks {
                if k.height >= full {
                    k.height = 6;
                }
            }
        }
        let c = &s.corals.colonies[0];
        assert!(c.stalks.len() >= 3, "{:?}", c.stalks);
        assert!(c.stalks.iter().all(|k| k.base_y as usize == FLOOR), "every stalk stands on the sand");
        assert!(s.corals.occ[Layer::Rock as usize].is_empty(), "nothing in the rock layer");
        assert!(c.cells.iter().all(|k| s.corals.occ[Layer::Front as usize].get(k.x as usize, k.y as usize) == SOFT));
        // with rock behind it, a stalk may also stand up the wall
        let mut s = stage(Layer::Front);
        let mut kinds = vec![CellKind::Water; W * H];
        for y in 0..H {
            for x in 0..W {
                kinds[y * W + x] = CellKind::Rock;
            }
        }
        s.behind = Some(Grid::new(W, H, kinds));
        s.corals.colonies[0].stalks[0].height = soft().stalk_max_cells as u16;
        s.feed(0, 1.3);
        // the bed beside the stalk is taken by something else: only the wall is left
        for x in 30..52 {
            if !(39..=43).contains(&x) {
                s.corals.occ[1].set(&s.grid, x, FLOOR, crate::coral::DEAD);
            }
        }
        let Reshaped::Grew(new, _) = s.reshape(0, 2) else { panic!("it climbs") };
        assert_eq!(new.len(), 6);
        assert!(new.iter().all(|(_, y)| *y < FLOOR - 1), "above the bed: {new:?}");
    }

    #[test]
    fn soft_cells_block_light_and_flow_and_polyps_do_not() {
        let s = stage(Layer::Rock);
        let c = &s.corals.colonies[0];
        let fine = Fine { grid: &s.grid, occ: &s.corals.occ[0] };
        for k in &c.cells {
            assert!(fine.solid(k.x as usize, k.y as usize), "tissue stops the light");
            assert!(!fine.is_water(k.x as usize, k.y as usize), "and the water");
        }
        // the 12 fine cells fill 3 of the environment's cells by more than half: one and a half columns
        let filled = (0..W * H).filter(|i| s.corals.occ[0].filled(i % W, i / W)).count();
        assert!(filled >= 2, "{filled}");
        // the polyps are tissue area on the top row, and no cell
        let so = soft();
        let crown = crown_areas(c, &so);
        let top = FLOOR - 3;
        for (k, area) in c.cells.iter().zip(&crown) {
            if k.y as usize == top {
                assert!((area - 4.0 * so.polyp_area_m2 / 3.0).abs() < 1e-18, "4 polyps on 3 cells");
            } else {
                assert_eq!(*area, 0.0);
            }
        }
        assert!(fine.is_water(41, top - 1), "the water above the crown is open");
        assert!(!fine.solid(41, top - 1));
    }
}
