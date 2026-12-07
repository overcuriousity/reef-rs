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

const SALT_SPLIT: u64 = 0xB4EE_D002;

/// A soft colony's stalk leaves it: if stalk `stalk` of colony `colony` (indices) stands
/// more than half of `spread_cells` fine columns from the nearest other stalk of its
/// colony, and the tank is below its limit on patches, the stalk's cells become a colony of
/// their own, with the parent's species and form, a share of the parent's reserve equal to
/// its share of the tissue, and the parent's network mutated. It keeps the tissue its cells
/// hold; a stalk that holds less than its share by cells (one that has only just started
/// holds none) is given the rest by the parent's cells, each the same share of its own. No
/// cell moves and nothing is made. Otherwise (also for a colony's only stalk, a dead or a
/// stony colony) nothing changes. Returns the new colony's id.
pub fn split(
    corals: &mut Corals,
    colony: usize,
    stalk: usize,
    cfg: &WorldConfig,
    seed: u64,
    step: u64,
    p: &Params,
) -> Option<u32> {
    let c = corals.colonies.get(colony)?;
    let sp = corals.species.get(c.species as usize)?.clone();
    let so = sp.soft.as_ref()?;
    if !c.alive || c.stalks.len() < 2 || corals.n_patches() >= p.coral.max_patches {
        return None;
    }
    let leaving = c.stalks.get(stalk)?.clone();
    let nearest = c
        .stalks
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != stalk)
        .map(|(_, other)| {
            // from foot to foot, the longer of the two ways along and down
            let (a, b) = (other.foot(), leaving.foot());
            (a.0 as i64 - b.0 as i64).abs().max((a.1 as i64 - b.1 as i64).abs())
        })
        .min()?;
    if nearest as f64 <= so.spread_cells / 2.0 {
        return None;
    }
    // the cells of the leaving stalk that no stalk that stays holds
    let its = crate::coral::soft::stalk_cells(&leaving, so);
    let others: Vec<(usize, usize)> = c
        .stalks
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != stalk)
        .flat_map(|(_, other)| crate::coral::soft::stalk_cells(other, so))
        .collect();
    let of_stalk = |k: &CoralCell| {
        let at = (k.x as usize, k.y as usize);
        its.contains(&at) && !others.contains(&at)
    };

    let id = corals.next_id;
    let c = &mut corals.colonies[colony];
    let tissue = c.tissue_c();
    let (gone, stay): (Vec<CoralCell>, Vec<CoralCell>) = c.cells.iter().cloned().partition(of_stalk);
    if gone.is_empty() || stay.is_empty() {
        return None;
    }
    let mut net = c.net.clone();
    perturb_net(&mut net, seed ^ SALT_SPLIT, step, c.id as u64, p);
    let mut child = Colony {
        id,
        species: c.species,
        form: c.form,
        parent: Some(c.id),
        born_step: step,
        layer: c.layer,
        net,
        cells: gone,
        tips: Vec::new(),
        stalks: vec![leaving],
        depth_m: c.depth_m,
        reserve_c: 0.0,
        skeleton_mol: 0.0,
        alive: true,
    };
    // A stalk that has only just started holds no tissue yet. It takes its share by cells
    // with it: what its cells lack of that, the parent's cells give, each the same share.
    let part = child.cells.len() as f64 / (child.cells.len() + stay.len()) as f64;
    let mut stay = stay;
    let even_out = |of: fn(&mut CoralCell) -> &mut f64, child: &mut Colony, stay: &mut Vec<CoralCell>| {
        let has: f64 = child.cells.iter_mut().map(|k| *of(k)).sum();
        let rest: f64 = stay.iter_mut().map(|k| *of(k)).sum();
        let lacks = (has + rest) * part - has;
        if lacks > 1e-9 * (has + rest) && rest > 0.0 {
            let mut moved = 0.0;
            for k in stay.iter_mut() {
                let give = *of(k) * lacks / rest;
                *of(k) -= give;
                moved += give;
            }
            let n = child.cells.len() as f64;
            for k in &mut child.cells {
                *of(k) += moved / n;
            }
        }
    };
    even_out(|k| &mut k.host_c, &mut child, &mut stay);
    even_out(|k| &mut k.sym_c, &mut child, &mut stay);
    let share = if tissue > 0.0 { child.tissue_c() / tissue } else { 0.0 };
    child.reserve_c = c.reserve_c * share;
    c.reserve_c -= child.reserve_c;
    c.cells = stay;
    c.stalks.remove(stalk);
    c.set_depth(cfg, &sp);
    child.set_depth(cfg, &sp);
    corals.next_id += 1;
    corals.colonies.push(child);
    Some(id)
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

    /// The small world with a xenia frag (colony 0, one stalk) and a second stalk of two
    /// rows set by hand `apart` columns to the right of the first, with full tissue.
    fn two_stalks(apart: usize) -> World {
        let mut w = small_world(3);
        let (x, y) = frag_site(&w, 1, Layer::Rock, 0, 0);
        w.add_frag(1, 0, Layer::Rock, x, y).unwrap();
        w.corals.species[1].soft.as_mut().unwrap().spread_cells = 8.0;
        let so = w.corals.species[1].soft.clone().unwrap();
        let width = so.stalk_width_cells.round() as usize;
        let full = crate::coral::soft::cell_c(w.corals.colonies[0].depth_m, &so);
        for dy in 0..2 {
            for dx in 0..width {
                let (cx, cy) = (x + apart + dx, y - dy);
                assert!(w.fine(Layer::Rock).is_water(cx, cy), "({cx}, {cy}) is free water");
                w.corals.occ[0].set(&w.grid, cx, cy, crate::coral::SOFT);
                let most = w.corals.colonies[0].cells.iter().map(|k| k.sym_c).fold(0.0, f64::max);
                let mut cell = w.corals.colonies[0].cells[0].clone();
                (cell.x, cell.y, cell.host_c, cell.sym_c) = (cx as u16, cy as u16, full, most);
                w.corals.colonies[0].cells.push(cell);
            }
        }
        w.corals.colonies[0].stalks.push(crate::coral::Stalk::upright((x + apart) as u16, y as u16, 2, 3));
        let sp = w.corals.species[1].clone();
        w.corals.colonies[0].set_depth(&w.cfg, &sp);
        w.corals.colonies[0].reserve_c = 0.3 * w.corals.colonies[0].tissue_c();
        w.check_shape().unwrap();
        w
    }

    fn split_in(w: &mut World, stalk: usize) -> Option<u32> {
        split(&mut w.corals, 0, stalk, &w.cfg, 7, 360, &w.params)
    }

    #[test]
    fn a_far_stalk_becomes_its_own_colony() {
        let mut w = two_stalks(5);
        let start = w.inventory();
        let before = w.corals.colonies[0].clone();
        let id = split_in(&mut w, 1).expect("5 columns apart with a spread of 8");
        assert_eq!(w.corals.colonies.len(), 2);
        let (parent, child) = (&w.corals.colonies[0], &w.corals.colonies[1]);
        assert_eq!((child.id, child.parent, child.form, child.layer), (id, Some(parent.id), parent.form, parent.layer));
        assert_eq!((child.species, child.born_step, child.alive), (parent.species, 360, true));
        assert_eq!((parent.stalks.len(), child.stalks.len()), (1, 1));
        assert_eq!(child.stalks[0], before.stalks[1]);
        assert_eq!(child.cells.len(), 6, "two rows of three");
        assert_eq!(parent.cells.len() + child.cells.len(), before.cells.len());
        // every cell is where it was, with the tissue it had
        for cell in parent.cells.iter().chain(&child.cells) {
            assert!(before.cells.contains(cell));
        }
        let (was, now) = (before.tissue_c(), parent.tissue_c() + child.tissue_c());
        assert!((was - now).abs() < 1e-12 * was);
        assert!((before.reserve_c - parent.reserve_c - child.reserve_c).abs() < 1e-12 * before.reserve_c);
        // the reserve goes with the tissue
        let share = child.tissue_c() / was;
        assert!((child.reserve_c - share * before.reserve_c).abs() < 1e-12 * before.reserve_c);
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        w.corals.check([&w.grid, &w.front]).unwrap();
        w.check_shape().unwrap();
        // the first stalk is as far from the second: it may leave as well, but a colony's
        // last stalk never does
        assert!(split(&mut w.corals, 0, 0, &w.cfg, 7, 361, &w.params).is_none());
    }

    #[test]
    fn a_bare_stalk_takes_its_share_with_it() {
        // as in the tank: the stalk has only just started and holds no tissue
        let mut w = two_stalks(5);
        for cell in w.corals.colonies[0].cells.iter_mut().skip(12) {
            (cell.host_c, cell.sym_c) = (0.0, 0.0);
        }
        let start = w.inventory();
        let before = w.corals.colonies[0].clone();
        split_in(&mut w, 1).unwrap();
        let (parent, child) = (&w.corals.colonies[0], &w.corals.colonies[1]);
        let host = |c: &Colony| c.cells.iter().map(|k| k.host_c).sum::<f64>();
        let sym = |c: &Colony| c.cells.iter().map(|k| k.sym_c).sum::<f64>();
        // a third of the cells, a third of the tissue, evenly on its cells
        assert!((host(child) - host(&before) / 3.0).abs() < 1e-12 * host(&before));
        assert!((sym(child) - sym(&before) / 3.0).abs() < 1e-12 * sym(&before));
        assert!(child.cells.iter().all(|k| (k.host_c - child.cells[0].host_c).abs() < 1e-18));
        for (now, was) in parent.cells.iter().zip(&before.cells) {
            assert!((now.host_c - was.host_c * 2.0 / 3.0).abs() < 1e-12 * was.host_c, "each gave a third");
        }
        assert!((child.reserve_c - before.reserve_c / 3.0).abs() < 1e-12 * before.reserve_c);
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        w.check_shape().unwrap();
    }

    #[test]
    fn a_near_stalk_stays() {
        let mut w = two_stalks(4);
        let bytes = w.to_bytes();
        assert!(split_in(&mut w, 1).is_none(), "4 columns apart: half the spread, not more");
        assert!(w.to_bytes() == bytes);
        // no such stalk, a dead colony, a stony colony
        let mut w = two_stalks(5);
        assert!(split_in(&mut w, 2).is_none());
        w.corals.colonies[0].alive = false;
        assert!(split_in(&mut w, 1).is_none());
        let mut w = stage();
        assert!(split_in(&mut w, 0).is_none());
    }

    #[test]
    fn a_full_tank_keeps_the_stalk() {
        let mut w = two_stalks(5);
        w.params.coral.max_patches = w.corals.n_patches();
        let bytes = w.to_bytes();
        assert!(split_in(&mut w, 1).is_none());
        assert!(w.to_bytes() == bytes);
        w.params.coral.max_patches += 1;
        assert!(split_in(&mut w, 1).is_some());
    }

    #[test]
    fn the_split_off_colony_has_a_mutated_network() {
        let mut w = two_stalks(5);
        let parent_net = w.corals.colonies[0].net.clone();
        split_in(&mut w, 1).unwrap();
        let (a, b) = (weights(&parent_net), weights(&w.corals.colonies[1].net));
        let changed = a.iter().zip(&b).filter(|(x, y)| x != y).count() as f64 / a.len() as f64;
        assert!((0.05..=0.40).contains(&changed), "{changed}");
        assert_eq!(w.corals.colonies[0].net, parent_net);
    }
}
