//! How corals breed in the tank. A stony coral broods a larva from its own tissue and
//! reserve, and the larva settles as a recruit on free, lit rock of its parent's layer.
//! Nothing is made: what the child starts with, the parent gave.

use crate::config::{FINE_M, Layer, WorldConfig};
use crate::coral::brain::COUT_SPAWN;
use crate::coral::species::SpeciesDef;
use crate::coral::{CORAL, Colony, CoralCell, Corals, FREE, touches_water};
use crate::dynamics::perturb_net;
use crate::grid::Grid;
use crate::light::LightField;
use crate::net::{N_OUT, Net};
use crate::params::Params;
use crate::rng::hash64;

/// A colony spawns when the mean of its patches' spawn output is above this.
pub const SPAWN_ABOVE: f64 = 0.5;
/// No colony spawns while one of its patches holds less than this share of its full tissue.
pub const SPAWN_TISSUE: f64 = 0.9;
/// A parent gives a larva at most this share of its host tissue and of its symbionts.
pub const GIVE_MOST: f64 = 0.5;
const SALT_SITE: u64 = 0xB4EE_D001;

/// The most tissue carbon a recruit of `sp` starts with, mol: a frag's disc with every cell
/// a full patch (those inside it carry none, so a real recruit starts with less).
fn recruit_tissue_most(sp: &SpeciesDef) -> f64 {
    let Some(st) = &sp.stony else { return 0.0 };
    let r = st.branch_radius_cells;
    let reach = r.ceil() as i64;
    let cells = (-reach..=reach)
        .flat_map(|dy| (-reach..=reach).map(move |dx| (dx, dy)))
        .filter(|(dx, dy)| ((dx * dx + dy * dy) as f64) <= r * r)
        .count();
    let depth_m = ((2 * reach + 1) as f64 * FINE_M).max(sp.body.depth_min_m);
    (sp.body.host_c_m2 + sp.body.sym_c_m2) * FINE_M * depth_m * sp.body.area_factor * cells as f64
}

/// Whether a colony would release a larva now: a living stony colony of at least
/// `mature_cells` cells whose patches' networks ask for it (the mean of `COUT_SPAWN` over
/// the patches above 0.5), every patch at 90% or more of its full tissue, and a reserve
/// above what the colony keeps (`reserve_keep` × its tissue) plus the most a recruit starts
/// with. `exprs` are its cells' last answers and `areas` their tissue areas (0 for a cell
/// that touches no water); answers that do not fit the cells (the colony grew since) count
/// as no.
pub fn wants_to_spawn(colony: &Colony, sp: &SpeciesDef, exprs: &[[f32; N_OUT]], areas: &[f64]) -> bool {
    let Some(st) = &sp.stony else { return false };
    let n = colony.cells.len();
    if !colony.alive || (n as f64) < st.mature_cells || exprs.len() != n || areas.len() != n {
        return false;
    }
    let (mut patches, mut asked) = (0usize, 0.0);
    for ((cell, expr), area) in colony.cells.iter().zip(exprs).zip(areas) {
        if *area <= 0.0 {
            continue;
        }
        if cell.host_c < SPAWN_TISSUE * sp.body.host_c_m2 * area {
            return false;
        }
        patches += 1;
        asked += (expr[COUT_SPAWN] as f64).clamp(0.0, 1.0);
    }
    if patches == 0 || asked / patches as f64 <= SPAWN_ABOVE {
        return false;
    }
    let start = sp.body.reserve_start * recruit_tissue_most(sp);
    colony.reserve_c > sp.body.reserve_keep * colony.tissue_c() + start
}

/// Colony `parent` (an index) releases a larva, and it settles: a recruit of a frag's shape
/// on a fine cell of the parent's layer where a frag can be placed (`Corals::can_place`)
/// and the light reaches (PAR above 0 in `light`, the layer's last light field), chosen
/// among all such cells by the seed, the step and the parent's id. The recruit has the
/// parent's species and form, the parent's network mutated, no skeleton, full tissue on its
/// patches taken from the parent's patches (each gives the same share of its host tissue,
/// and of its symbionts), and a reserve of `reserve_start` × its tissue taken from the
/// parent's reserve.
///
/// Nothing is released, and nothing changes, if there is no such place (the tank's limit on
/// patches is one reason), if the parent is dead or not stony, if it would have to give
/// more than half of its tissue, or if its reserve does not hold the recruit's. Returns the
/// recruit's id and the cells it took; the caller tells the world.
#[allow(clippy::too_many_arguments)]
pub fn settle(
    corals: &mut Corals,
    grids: [&Grid; 2],
    light: &LightField,
    parent: usize,
    cfg: &WorldConfig,
    seed: u64,
    step: u64,
    p: &Params,
) -> Option<(u32, Vec<(usize, usize)>)> {
    let (species, layer, parent_id, form) = {
        let c = corals.colonies.get(parent)?;
        if !c.alive {
            return None;
        }
        (c.species as usize, c.layer, c.id, c.form)
    };
    let sp = corals.species.get(species)?.clone();
    sp.stony.as_ref()?;
    let grid = grids[layer as usize];
    let occ = &corals.occ[layer as usize];
    let (fw, fh) = (occ.w, occ.h);
    if light.cell.len() != fw * fh {
        return None;
    }
    let sites: Vec<(usize, usize)> = (0..fw * fh)
        .filter(|i| LightField::par(&light.cell[*i]) > 0.0)
        .map(|i| (i % fw, i / fw))
        .filter(|(x, y)| corals.can_place(grids, species, layer, *x, *y, p).is_ok())
        .collect();
    if sites.is_empty() {
        return None;
    }
    let (x, y) = sites[(hash64(seed ^ SALT_SITE, step, parent_id as u64, 0) % sites.len() as u64) as usize];
    let behind = (layer == Layer::Front).then_some(grids[Layer::Rock as usize]);
    let (taken, tips, stalks) = Corals::frag_shape(&corals.fine(layer, grid), behind, &sp, x, y).ok()?;

    let mut net: Net = corals.colonies[parent].net.clone();
    perturb_net(&mut net, seed, step, parent_id as u64, p);
    let mut child = Colony {
        id: corals.next_id,
        species: species as u16,
        form,
        parent: Some(parent_id),
        born_step: step,
        layer,
        net,
        cells: taken
            .iter()
            .map(|(cx, cy)| CoralCell {
                x: *cx as u16,
                y: *cy as u16,
                host_c: 0.0,
                sym_c: 0.0,
                ext: 0.0,
                touch: 0.0,
                stress: 0.0,
                light_mean: 0.0,
                pulse: 0.0,
            })
            .collect(),
        tips,
        stalks,
        depth_m: 0.0,
        reserve_c: 0.0,
        skeleton_mol: 0.0,
        alive: true,
    };
    child.set_depth(cfg, &sp);
    let area = child.patch_area_m2(&sp);
    // its patches are the cells that touch water once the disc stands
    for (cx, cy) in &taken {
        corals.occ[layer as usize].set(grid, *cx, *cy, CORAL);
    }
    let wet: Vec<bool> = {
        let fine = corals.fine(layer, grid);
        taken.iter().map(|(cx, cy)| touches_water(&fine, *cx, *cy)).collect()
    };
    let patches = wet.iter().filter(|w| **w).count() as f64;
    let (host, sym) = (sp.body.host_c_m2 * area * patches, sp.body.sym_c_m2 * area * patches);
    let reserve = sp.body.reserve_start * (host + sym);
    let c = &corals.colonies[parent];
    let (has_host, has_sym): (f64, f64) =
        (c.cells.iter().map(|k| k.host_c).sum(), c.cells.iter().map(|k| k.sym_c).sum());
    let gives = host > 0.0 && sym <= GIVE_MOST * has_sym && host <= GIVE_MOST * has_host && reserve <= c.reserve_c;
    if !gives {
        for (cx, cy) in &taken {
            corals.occ[layer as usize].set(grid, *cx, *cy, FREE);
        }
        return None;
    }
    let (host_share, sym_share) = (host / has_host, if has_sym > 0.0 { sym / has_sym } else { 0.0 });
    let c = &mut corals.colonies[parent];
    let (mut given_host, mut given_sym) = (0.0, 0.0);
    for cell in &mut c.cells {
        let (h, s) = (cell.host_c * host_share, cell.sym_c * sym_share);
        cell.host_c -= h;
        cell.sym_c -= s;
        given_host += h;
        given_sym += s;
    }
    c.reserve_c -= reserve;
    // exactly what the parent's patches gave, shared evenly by the recruit's
    for (cell, wet) in child.cells.iter_mut().zip(&wet) {
        if *wet {
            cell.host_c = given_host / patches;
            cell.sym_c = given_sym / patches;
        }
    }
    child.reserve_c = reserve;
    let id = child.id;
    corals.next_id += 1;
    corals.colonies.push(child);
    Some((id, taken))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coral::brain::naive_net;
    use crate::coral::touches_water;
    use crate::light::N_BANDS;
    use crate::testutil::{frag_site, small_world};
    use crate::world::World;

    /// The small world, lit, with a Pocillopora frag (colony 0) that carries four times a
    /// frag's tissue and reserve, so that it can give a recruit's.
    fn stage() -> World {
        let mut w = small_world(3);
        let (x, y) = frag_site(&w, 0, Layer::Rock, 0, 0);
        w.add_frag(0, 0, Layer::Rock, x, y).unwrap();
        let c = &mut w.corals.colonies[0];
        for cell in &mut c.cells {
            cell.host_c *= 4.0;
            cell.sym_c *= 4.0;
        }
        c.reserve_c *= 4.0;
        // the extra matter was not booked: these tests compare inventories before and after
        w.light.cell.fill([10.0; N_BANDS]);
        w
    }

    fn settle_in(w: &mut World, step: u64) -> Option<(u32, Vec<(usize, usize)>)> {
        let settled = settle(&mut w.corals, [&w.grid, &w.front], &w.light, 0, &w.cfg, 7, step, &w.params);
        if let Some((_, cells)) = &settled {
            w.shape_changed(Layer::Rock, cells);
            w.light.cell.fill([10.0; N_BANDS]);
        }
        settled
    }

    /// The tissue area of every cell of colony `i`: 0 for a cell that touches no water.
    fn areas(w: &World, i: usize) -> Vec<f64> {
        let c = &w.corals.colonies[i];
        let area = c.patch_area_m2(&w.corals.species[c.species as usize]);
        let fine = w.fine(c.layer);
        c.cells.iter().map(|k| if touches_water(&fine, k.x as usize, k.y as usize) { area } else { 0.0 }).collect()
    }

    fn weights(n: &Net) -> Vec<f32> {
        n.w1.iter().flatten().chain(&n.b1).chain(n.w2.iter().flatten()).chain(&n.b2).copied().collect()
    }

    #[test]
    fn a_larva_is_made_of_its_parent() {
        let mut w = stage();
        let start = w.inventory();
        let before = w.corals.colonies[0].clone();
        let (id, cells) = settle_in(&mut w, 1234).expect("room, light and tissue to give");
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        assert_eq!(w.corals.colonies.len(), 2);
        let (parent, child) = (&w.corals.colonies[0], &w.corals.colonies[1]);
        assert_eq!((child.id, child.parent, child.form, child.layer), (id, Some(parent.id), parent.form, parent.layer));
        assert_eq!((child.born_step, child.species, child.alive), (1234, parent.species, true));
        assert_eq!(child.cells.len(), cells.len());
        assert_eq!(child.cells.len(), before.cells.len(), "a recruit has a frag's shape");
        assert_eq!(child.tips.len(), 1);
        assert_eq!(child.skeleton_mol, 0.0);
        let gave = before.tissue_c() - parent.tissue_c();
        assert!(child.tissue_c() > 0.0 && (gave - child.tissue_c()).abs() < 1e-12 * gave, "{gave}");
        let host = |c: &Colony| c.cells.iter().map(|k| k.host_c).sum::<f64>();
        assert!((host(&before) - host(parent) - host(child)).abs() < 1e-12 * host(child));
        let sp = &w.corals.species[0];
        assert!((child.reserve_c - sp.body.reserve_start * child.tissue_c()).abs() < 1e-15);
        assert!((before.reserve_c - parent.reserve_c - child.reserve_c).abs() < 1e-12 * child.reserve_c);
        // every patch of the recruit is full, and every patch of the parent gave the same share
        let area = areas(&w, 1);
        for (k, a) in child.cells.iter().zip(&area) {
            assert!((k.host_c - sp.body.host_c_m2 * a).abs() < 1e-15 && (k.sym_c - sp.body.sym_c_m2 * a).abs() < 1e-15);
        }
        let share = 1.0 - parent.cells[0].host_c / before.cells[0].host_c;
        for (now, was) in parent.cells.iter().zip(&before.cells) {
            assert!(was.host_c == 0.0 || ((1.0 - now.host_c / was.host_c) - share).abs() < 1e-12);
        }
        w.check_shape().unwrap();
        w.check_finite().unwrap();
    }

    #[test]
    fn the_recruit_settles_by_the_seed_on_free_lit_rock() {
        let mut a = stage();
        let mut b = stage();
        let (_, cells_a) = settle_in(&mut a, 1234).unwrap();
        assert_eq!(settle_in(&mut b, 1234).unwrap().1, cells_a, "the same step, the same place");
        let places: std::collections::HashSet<Vec<(usize, usize)>> =
            (0..6).map(|k| settle_in(&mut stage(), 2000 + k).unwrap().1).collect();
        assert!(places.len() > 1, "other steps, other places");
        // only where the light reaches: all dark but one column of fine cells
        let mut c = stage();
        let (fw, column) = (c.corals.occ[0].w, cells_a[0].0);
        for (i, cell) in c.light.cell.iter_mut().enumerate() {
            if i % fw != column {
                *cell = [0.0; N_BANDS];
            }
        }
        let settled = settle(&mut c.corals, [&c.grid, &c.front], &c.light, 0, &c.cfg, 7, 99, &c.params);
        let (_, cells) = settled.expect("the lit column takes a recruit");
        assert!(cells.iter().any(|(x, _)| *x == column));
    }

    #[test]
    fn no_larva_without_room() {
        // the tank holds as many patches as it may
        let mut w = stage();
        w.params.coral.max_patches = w.corals.n_patches();
        let bytes = w.to_bytes();
        assert!(settle_in(&mut w, 1234).is_none());
        assert!(w.to_bytes() == bytes);
        // every free cell is dark
        let mut w = stage();
        w.light.cell.fill([0.0; N_BANDS]);
        let bytes = w.to_bytes();
        let settled = settle(&mut w.corals, [&w.grid, &w.front], &w.light, 0, &w.cfg, 7, 1234, &w.params);
        assert!(settled.is_none());
        assert!(w.to_bytes() == bytes);
        // the parent would have to give more than half of itself, or a reserve it has not
        let mut w = stage();
        for cell in &mut w.corals.colonies[0].cells {
            cell.host_c /= 4.0;
        }
        let bytes = w.to_bytes();
        assert!(settle_in(&mut w, 1234).is_none());
        assert!(w.to_bytes() == bytes);
        let mut w = stage();
        w.corals.colonies[0].reserve_c = 0.0;
        let bytes = w.to_bytes();
        assert!(settle_in(&mut w, 1234).is_none());
        assert!(w.to_bytes() == bytes);
        // a dead parent broods nothing
        let mut w = stage();
        w.corals.colonies[0].alive = false;
        assert!(settle_in(&mut w, 1234).is_none());
    }

    /// Colony 0 of `stage` made a mature colony on paper: cells inside it added up to
    /// `cells`, every patch full, and a network's answers with `spawn` for all cells.
    fn mature(cells: usize, spawn: f32) -> (World, Vec<[f32; N_OUT]>, Vec<f64>) {
        let mut w = stage();
        let sp = w.corals.species[0].clone();
        let mut area = areas(&w, 0);
        let c = &mut w.corals.colonies[0];
        for (cell, a) in c.cells.iter_mut().zip(&area) {
            cell.host_c = sp.body.host_c_m2 * a;
            cell.sym_c = sp.body.sym_c_m2 * a;
        }
        while c.cells.len() < cells {
            let mut inner = c.cells[0].clone();
            (inner.host_c, inner.sym_c) = (0.0, 0.0);
            c.cells.push(inner);
            area.push(0.0);
        }
        c.reserve_c = 10.0 * c.tissue_c();
        let mut expr = [0.0; N_OUT];
        expr[COUT_SPAWN] = spawn;
        let exprs = vec![expr; c.cells.len()];
        (w, exprs, area)
    }

    #[test]
    fn a_thin_parent_does_not_spawn() {
        let (mut w, exprs, area) = mature(60, 1.0);
        let sp = w.corals.species[0].clone();
        assert!(wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area));
        let patch = area.iter().position(|a| *a > 0.0).unwrap();
        let full = w.corals.colonies[0].cells[patch].host_c;
        w.corals.colonies[0].cells[patch].host_c = 0.8 * full;
        assert!(!wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area), "one patch at 80%");
        w.corals.colonies[0].cells[patch].host_c = 0.95 * full;
        assert!(wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area), "at 95%");
        // a reserve that could not start a recruit beside the colony's own keep
        let c = &mut w.corals.colonies[0];
        c.reserve_c = sp.body.reserve_keep * c.tissue_c();
        assert!(!wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area));
    }

    #[test]
    fn a_small_or_unwilling_colony_does_not_spawn() {
        let sp = small_world(3).corals.species[0].clone();
        let (w, exprs, area) = mature(59, 1.0);
        assert!(!wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area), "59 cells");
        let (w, exprs, area) = mature(60, 0.4);
        assert!(!wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area), "spawn output 0.4");
        let (w, exprs, area) = mature(60, 0.6);
        assert!(wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area));
        // dead, a soft coral, or answers that do not fit its cells (it grew since they were given)
        let (mut w, exprs, area) = mature(60, 1.0);
        assert!(!wants_to_spawn(&w.corals.colonies[0], &sp, &exprs[1..], &area[1..]));
        assert!(!wants_to_spawn(&w.corals.colonies[0], &w.corals.species[1], &exprs, &area));
        w.corals.colonies[0].alive = false;
        assert!(!wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area));
    }

    #[test]
    fn the_child_inherits_a_mutated_network() {
        let mut w = stage();
        let parent_net = w.corals.colonies[0].net.clone();
        assert_eq!(parent_net, naive_net());
        settle_in(&mut w, 1234).unwrap();
        let child = &w.corals.colonies[1];
        let (a, b) = (weights(&parent_net), weights(&child.net));
        let changed = a.iter().zip(&b).filter(|(x, y)| x != y).count() as f64 / a.len() as f64;
        assert!((0.05..=0.40).contains(&changed), "{changed}");
        assert_eq!(w.corals.colonies[0].net, parent_net, "the parent keeps its own");
        assert_eq!(child.parent, Some(w.corals.colonies[0].id));
    }

    #[test]
    fn a_recruit_fills_its_disc_before_it_grows() {
        let mut w = stage();
        settle_in(&mut w, 1234).unwrap();
        let sp = w.corals.species[0].clone();
        let cells = w.corals.colonies[1].cells.len();
        assert_eq!(cells, 13);
        // the parent stands still: it has just the skeleton of its own cells
        let grows = |w: &mut World, cells_worth: f64| {
            let per_cell = w.corals.colonies[1].skeleton_per_cell(&sp);
            w.corals.colonies[1].skeleton_mol = cells_worth * per_cell;
            w.grow_corals();
            w.light.cell.fill([10.0; N_BANDS]);
            w.corals.colonies[1].cells.len()
        };
        assert_eq!(grows(&mut w, 0.0), 13, "no skeleton");
        assert_eq!(grows(&mut w, 12.0), 13, "skeleton for 12 of its 13 cells");
        assert!(grows(&mut w, 18.0) > 13, "skeleton for 18 cells");
        w.check_shape().unwrap();
    }
}
