//! How corals breed in the tank. A stony coral broods a larva from its own tissue and
//! reserve, and the larva settles as a recruit on free rock of either layer, the front of the
//! rock included, where the light and the current are what its species needs. Nothing is
//! made: what the child starts with, the parent gave.

use crate::config::{DT_S, FINE, FINE_M, Layer, WorldConfig};
use crate::coral::brain::COUT_SPAWN;
use crate::coral::needs::Needs;
use crate::coral::place::{Level, flow_level, light_level};
use crate::coral::species::SpeciesDef;
use crate::coral::{CORAL, Colony, CoralCell, Corals, FREE, Settled, Tip, touches_water};
use crate::flow::Flow;
use crate::grid::{CellKind, Grid};
use crate::light::LightField;
use crate::net::N_OUT;
use crate::params::Params;
use crate::rng::hash64;

/// A colony spawns when the mean of its patches' spawn output is above this.
pub const SPAWN_ABOVE: f64 = 0.5;
/// No colony spawns while one of its patches holds less than this share of its full tissue.
pub const SPAWN_TISSUE: f64 = 0.9;
/// A parent gives a larva at most this share of its host tissue and of its symbionts.
pub const GIVE_MOST: f64 = 0.5;
/// Brooding stony corals spawn around new moon (`moon_lit <= LUNAR_SPAWN_MAX`).
pub const LUNAR_SPAWN_MAX: f64 = 0.15;
const SALT_SITE: u64 = 0xB4EE_D001;

/// The tissue carbon a 1-cell (3 mm) juvenile recruit of `sp` starts with, mol.
fn recruit_tissue_most(sp: &SpeciesDef) -> f64 {
    if sp.stony.is_none() {
        return 0.0;
    }
    let depth_m = FINE_M;
    (sp.body.host_c_m2 + sp.body.sym_c_m2) * FINE_M * depth_m * sp.body.area_factor
}

/// Whether a colony would release a larva now: a living stony colony of at least
/// `mature_cells` cells, inside the lunar brooding window (`moon_lit <= LUNAR_SPAWN_MAX`) and
/// past its `brood_cooldown_days` since `last_spawn_step`, whose patches' networks ask for it
/// (the mean of `COUT_SPAWN` over the patches above 0.5), every patch at 90% or more of its
/// full tissue, and a reserve above what the colony keeps (`reserve_keep` × its tissue) plus
/// what a 1-cell recruit starts with.
pub fn wants_to_spawn(
    colony: &Colony,
    sp: &SpeciesDef,
    exprs: &[[f32; N_OUT]],
    areas: &[f64],
    step: u64,
    moon_lit: f64,
) -> bool {
    let Some(st) = &sp.stony else { return false };
    let n = colony.cells.len();
    if !colony.alive || (n as f64) < st.mature_cells || exprs.len() != n || areas.len() != n {
        return false;
    }
    if moon_lit > LUNAR_SPAWN_MAX {
        return false;
    }
    if colony.last_spawn_step > 0 && st.brood_cooldown_days > 0.0 {
        let elapsed_s = step.saturating_sub(colony.last_spawn_step) as f64 * DT_S;
        if elapsed_s < st.brood_cooldown_days * 86_400.0 {
            return false;
        }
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

/// What the places of the tank offer a larva, and what it needs of one.
pub struct Ground<'a> {
    /// The light of both layers (`Layer as usize`) at the brightest step of the lamp's
    /// schedule (`place::NoonLight`): a place is judged by its day, not by the hour.
    pub light: [&'a LightField; 2],
    /// The current's speed in both layers (`World::speeds`).
    pub speeds: &'a [Flow; 2],
    /// The species' needs (`SpeciesDef::needs`).
    pub needs: &'a Needs,
}

/// Whether a 1-cell recruit at `(x, y)` in `layer` holds on to rock and touches open water:
/// in the rock layer one of its four neighbours must be rock; in the front layer it must have
/// rock behind it or beside it (not sand). In both layers it must have at least one open-water
/// neighbour and no other colony within 2 fine cells.
fn recruit_fits(fine: &crate::coral::Fine, behind: &Grid, layer: Layer, x: usize, y: usize) -> bool {
    if y == 0 || !fine.is_water(x, y) {
        return false;
    }
    let occ = fine.occ;
    for ny in y.saturating_sub(2)..=(y + 2).min(occ.h - 1) {
        for nx in x.saturating_sub(2)..=(x + 2).min(occ.w - 1) {
            if occ.get(nx, ny) != FREE {
                return false;
            }
        }
    }
    let near_rock = [(0i64, 1i64), (-1, 0), (1, 0), (0, -1)].iter().any(|(dx, dy)| {
        let (nx, ny) = (x as i64 + dx, y as i64 + dy);
        fine.in_bounds(nx, ny) && fine.is_rock(nx as usize, ny as usize)
    });
    let on_rock = match layer {
        Layer::Rock => near_rock,
        Layer::Front => behind.kind(x / FINE, y / FINE) == CellKind::Rock || near_rock,
    };
    on_rock && touches_water(fine, x, y)
}

/// Colony `parent` (an index) releases a larva, and it settles: a recruit of a frag's shape
/// on a fine cell of either layer where a frag can be placed (`Corals::can_place`) on rock
/// (in the front layer: on the front of the rock, or on rock there; not on the bed), where
/// the current at the cell reaches the species' `flow_min` and the light over the recruit's
/// cells is within its needs (`par_min` to `par_stress`, as a keeper's frag is judged),
/// chosen among all such cells of both layers by the seed, the step and the parent's id. The
/// recruit has the parent's species and form, the parent's behaviour controller mutated, no skeleton,
/// full tissue on its patches taken from the parent's patches (each gives the same share of
/// its host tissue, and of its symbionts), and a reserve of `reserve_start` × its tissue
/// taken from the parent's reserve.
///
/// Nothing is released, and nothing changes, if there is no such place (the tank's limit on
/// patches is one reason), if the parent is dead or not stony, if it would have to give
/// more than half of its tissue, or if its reserve does not hold the recruit's. Returns the
/// recruit's id, its layer and the cells it took; the caller tells the world.
#[allow(clippy::too_many_arguments)]
pub fn settle(
    corals: &mut Corals,
    grids: [&Grid; 2],
    ground: &Ground,
    parent: usize,
    cfg: &WorldConfig,
    seed: u64,
    step: u64,
    p: &Params,
) -> Option<Settled> {
    let (species, parent_id, form) = {
        let c = corals.colonies.get(parent)?;
        if !c.alive {
            return None;
        }
        (c.species as usize, c.id, c.form)
    };
    let sp = corals.species.get(species)?.clone();
    sp.stony.as_ref()?;
    if corals.n_patches() + 1 > p.coral.max_patches {
        return None;
    }
    let rock = grids[Layer::Rock as usize];
    let mut sites: Vec<(Layer, usize, usize)> = Vec::new();
    for layer in [Layer::Rock, Layer::Front] {
        let grid = grids[layer as usize];
        let fine = corals.fine(layer, grid);
        let (fw, fh) = (fine.occ.w, fine.occ.h);
        let light = ground.light[layer as usize];
        let speed = &ground.speeds[layer as usize].speed;
        if light.cell.len() != fw * fh || speed.len() != grid.w * grid.h {
            return None;
        }
        for i in 0..fw * fh {
            let (x, y) = (i % fw, i / fw);
            if !recruit_fits(&fine, rock, layer, x, y)
                || flow_level(speed[(y / FINE) * grid.w + x / FINE] as f64, ground.needs) != Level::Ok
            {
                continue;
            }
            let par = Some(LightField::par(&light.cell[y * fw + x]));
            if light_level(par, ground.needs) == Level::Ok {
                sites.push((layer, x, y));
            }
        }
    }
    if sites.is_empty() {
        return None;
    }
    let (layer, x, y) = sites[(hash64(seed ^ SALT_SITE, step, parent_id as u64, 0) % sites.len() as u64) as usize];
    let grid = grids[layer as usize];
    let taken = vec![(x, y)];
    let tips = vec![Tip { x: x as f32, y: y as f32, angle: 0.0, since_fork: 0.0, live: true }];
    let stalks = Vec::new();

    let behaviour = corals.colonies[parent].behaviour.mutated(&sp.dials, seed, step, parent_id as u64, p);
    let mut child = Colony {
        id: corals.next_id,
        species: species as u16,
        form,
        parent: Some(parent_id),
        born_step: step,
        layer,
        behaviour,
        cells: vec![CoralCell {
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
        }],
        tips,
        stalks,
        depth_m: FINE_M.min(cfg.layer_depth_m(layer)),
        reserve_c: 0.0,
        skeleton_mol: 0.0,
        alive: true,
        last_spawn_step: 0,
    };
    let area = child.patch_area_m2(&sp);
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
    c.last_spawn_step = step;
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
    Some((id, layer, taken))
}

const SALT_SPLIT: u64 = 0xB4EE_D002;

/// A soft colony's stalk leaves it: if stalk `stalk` of colony `colony` (indices) stands
/// more than half of `spread_cells` fine columns from the nearest other stalk of its
/// colony, and the tank is below its limit on patches, the stalk's cells become a colony of
/// their own, with the parent's species and form, a share of the parent's reserve equal to
/// its share of the tissue, and the parent's behaviour controller mutated. It keeps the tissue its cells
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
    let behaviour = c.behaviour.mutated(&sp.dials, seed ^ SALT_SPLIT, step, c.id as u64, p);
    let mut child = Colony {
        id,
        species: c.species,
        form: c.form,
        parent: Some(c.id),
        born_step: step,
        layer: c.layer,
        behaviour,
        cells: gone,
        tips: Vec::new(),
        stalks: vec![leaving],
        depth_m: c.depth_m,
        reserve_c: 0.0,
        skeleton_mol: 0.0,
        alive: true,
        last_spawn_step: 0,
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
    use crate::net::Net;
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

    /// What the places of `w` offer a larva in these tests: in both layers every fine cell lit
    /// with `par` (spread evenly over the bands from 400 nm) and every cell's current at
    /// `speed` m/s, and the needs of colony 0's species.
    struct Offer {
        light: [LightField; 2],
        speeds: [Flow; 2],
        needs: Needs,
    }

    impl Offer {
        fn even(w: &World, par: f64, speed: f32) -> Offer {
            let band = (par / (N_BANDS - 1) as f64) as f32;
            let lit =
                |layer: Layer| LightField { cell: vec![[band; N_BANDS]; w.fine(layer).occ.w * w.fine(layer).occ.h] };
            let flow = || Flow { speed: vec![speed; w.grid.w * w.grid.h] };
            Offer {
                light: [lit(Layer::Rock), lit(Layer::Front)],
                speeds: [flow(), flow()],
                needs: w.corals.species[0].needs(&w.params),
            }
        }

        /// Light and current a Pocillopora lives well on.
        fn good(w: &World) -> Offer {
            Offer::even(w, 200.0, 0.2)
        }

        fn ground(&self) -> Ground<'_> {
            Ground { light: [&self.light[0], &self.light[1]], speeds: &self.speeds, needs: &self.needs }
        }
    }

    fn settle_with(w: &mut World, offer: &Offer, step: u64) -> Option<Settled> {
        let settled = settle(&mut w.corals, [&w.grid, &w.front], &offer.ground(), 0, &w.cfg, 7, step, &w.params);
        if let Some((_, layer, cells)) = &settled {
            w.shape_changed(*layer, cells);
        }
        settled
    }

    fn settle_in(w: &mut World, step: u64) -> Option<(u32, Vec<(usize, usize)>)> {
        let offer = Offer::good(w);
        settle_with(w, &offer, step).map(|(id, _, cells)| (id, cells))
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
        assert_eq!((child.id, child.parent, child.form), (id, Some(parent.id), parent.form));
        assert_eq!((child.born_step, child.species, child.alive), (1234, parent.species, true));
        assert_eq!(child.cells.len(), cells.len());
        assert_eq!(child.cells.len(), 1, "a recruit starts as a single 3 mm juvenile cell");
        assert!((child.depth_m - FINE_M).abs() < 1e-12);
        assert_eq!(parent.last_spawn_step, 1234);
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
        // only where the light is enough: all dark but one column of fine cells
        let mut c = stage();
        let mut offer = Offer::good(&c);
        let (fw, column) = (c.corals.occ[0].w, cells_a[0].0);
        for field in &mut offer.light {
            for (i, cell) in field.cell.iter_mut().enumerate() {
                if i % fw != column {
                    *cell = [0.0; N_BANDS];
                }
            }
        }
        let (_, _, cells) = settle_with(&mut c, &offer, 99).expect("the lit column takes a recruit");
        assert!(cells.iter().any(|(x, _)| *x == column));
    }

    #[test]
    fn a_larva_settles_only_where_light_and_current_are_what_it_needs() {
        let w = stage();
        let needs = w.corals.species[0].needs(&w.params);
        let (least, most, flow) = (needs.par_min.unwrap(), needs.par_stress.unwrap(), needs.flow_min.unwrap());
        for (par, speed, settles) in [
            (200.0, 0.2, true),
            // too dark, too bright, too still
            (0.9 * least, 0.2, false),
            (1.1 * most, 0.2, false),
            (200.0, 0.9 * flow, false),
            // just enough of both
            (1.01 * least, 1.01 * flow, true),
        ] {
            let mut w = stage();
            let offer = Offer::even(&w, par, speed as f32);
            let bytes = w.to_bytes();
            let settled = settle_with(&mut w, &offer, 1234);
            assert_eq!(settled.is_some(), settles, "par {par} speed {speed}");
            if !settles {
                assert!(w.to_bytes() == bytes, "nothing changes");
            }
        }
    }

    #[test]
    fn a_larva_settles_on_the_front_of_the_rock_but_not_on_the_bed() {
        // the rock layer still: the only places left are in the front layer
        let mut w = stage();
        let mut offer = Offer::good(&w);
        offer.speeds[Layer::Rock as usize].speed.fill(0.0);
        let mut layers = Vec::new();
        for step in 0..8 {
            let mut w = stage();
            let (_, layer, cells) = settle_with(&mut w, &offer, 3000 + step).expect("room on the front of the rock");
            layers.push(layer);
            // it holds on to the rock behind it
            assert!(cells.iter().any(|(x, y)| w.grid.kind(x / FINE, y / FINE) == CellKind::Rock), "{cells:?}");
            w.check_shape().unwrap();
        }
        assert!(layers.iter().all(|l| *l == Layer::Front), "{layers:?}");
        // with every place of the front layer near rock dark, the bed alone is left: nowhere
        let fw = w.corals.occ[1].w;
        for (i, cell) in offer.light[Layer::Front as usize].cell.iter_mut().enumerate() {
            let (ex, ey) = ((i % fw) / FINE, (i / fw) / FINE);
            let near_rock = (ey.saturating_sub(3)..(ey + 4).min(w.grid.h))
                .any(|y| (ex.saturating_sub(3)..(ex + 4).min(w.grid.w)).any(|x| w.grid.kind(x, y) == CellKind::Rock));
            if near_rock {
                *cell = [0.0; N_BANDS];
            }
        }
        let bytes = w.to_bytes();
        assert!(settle_with(&mut w, &offer, 1234).is_none(), "the bed takes no larva");
        assert!(w.to_bytes() == bytes);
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
        let offer = Offer::even(&w, 0.0, 0.2);
        let bytes = w.to_bytes();
        assert!(settle_with(&mut w, &offer, 1234).is_none());
        assert!(w.to_bytes() == bytes);
        // the parent would have to give more than half of itself, or a reserve it has not
        let mut w = stage();
        for cell in &mut w.corals.colonies[0].cells {
            cell.host_c = 1e-12;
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
        assert!(wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area, 100, 0.0));
        let patch = area.iter().position(|a| *a > 0.0).unwrap();
        let full = w.corals.colonies[0].cells[patch].host_c;
        w.corals.colonies[0].cells[patch].host_c = 0.8 * full;
        assert!(!wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area, 100, 0.0), "one patch at 80%");
        w.corals.colonies[0].cells[patch].host_c = 0.95 * full;
        assert!(wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area, 100, 0.0), "at 95%");
        // a reserve that could not start a recruit beside the colony's own keep
        let c = &mut w.corals.colonies[0];
        c.reserve_c = sp.body.reserve_keep * c.tissue_c();
        assert!(!wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area, 100, 0.0));
    }

    #[test]
    fn a_small_or_unwilling_colony_does_not_spawn() {
        let sp = small_world(3).corals.species[0].clone();
        let (w, exprs, area) = mature(59, 1.0);
        assert!(!wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area, 100, 0.0), "59 cells");
        let (w, exprs, area) = mature(60, 0.4);
        assert!(!wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area, 100, 0.0), "spawn output 0.4");
        let (w, exprs, area) = mature(60, 0.6);
        assert!(wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area, 100, 0.0));
        // dead, a soft coral, or answers that do not fit its cells (it grew since they were given)
        let (mut w, exprs, area) = mature(60, 1.0);
        assert!(!wants_to_spawn(&w.corals.colonies[0], &sp, &exprs[1..], &area[1..], 100, 0.0));
        assert!(!wants_to_spawn(&w.corals.colonies[0], &w.corals.species[1], &exprs, &area, 100, 0.0));
        w.corals.colonies[0].alive = false;
        assert!(!wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area, 100, 0.0));
    }

    #[test]
    fn the_child_inherits_a_mutated_network() {
        let mut w = stage();
        let parent_net = w.corals.colonies[0].behaviour.network().unwrap().clone();
        assert_eq!(parent_net, naive_net());
        settle_in(&mut w, 1234).unwrap();
        let child = &w.corals.colonies[1];
        let (a, b) = (weights(&parent_net), weights(child.behaviour.network().unwrap()));
        let changed = a.iter().zip(&b).filter(|(x, y)| x != y).count() as f64 / a.len() as f64;
        assert!((0.05..=0.40).contains(&changed), "{changed}");
        assert_eq!(w.corals.colonies[0].behaviour.network().unwrap(), &parent_net, "the parent keeps its own");
        assert_eq!(child.parent, Some(w.corals.colonies[0].id));
    }

    #[test]
    fn a_rule_recruit_keeps_the_rule_controller_and_mutates_its_dials() {
        let mut w = stage();
        w.corals.use_rules();
        let parent = w.corals.colonies[0].behaviour.clone();
        settle_in(&mut w, 1234).unwrap();
        let child = &w.corals.colonies[1];
        assert!(matches!(child.behaviour, crate::coral::controller::CoralBehaviour::Rule(_)));
        assert_ne!(child.behaviour, parent);
        assert_eq!(w.corals.colonies[0].behaviour, parent);
    }

    #[test]
    fn a_recruit_fills_its_disc_before_it_grows() {
        let mut w = stage();
        settle_in(&mut w, 1234).unwrap();
        let sp = w.corals.species[0].clone();
        let st = sp.stony.as_ref().unwrap();
        assert_eq!(w.corals.colonies[1].cells.len(), 1);
        let full_per_cell = crate::coral::skeleton::cell_mol(sp.body.depth_min_m, st);
        let grows = |w: &mut World, cells_worth: f64| {
            w.corals.colonies[1].skeleton_mol = cells_worth * full_per_cell;
            w.grow_corals();
            w.light.cell.fill([10.0; N_BANDS]);
            w.corals.colonies[1].cells.len()
        };
        let r = crate::testutil::pocillopora_radius(&w);
        assert_eq!(grows(&mut w, 0.0), 1, "no skeleton");
        assert_eq!(grows(&mut w, 0.5), 1, "still deepening to depth_min_m");
        assert!(grows(&mut w, 1.0 + 4.0 * r * r + 4.0) > 1, "skeleton for full depth plus branch");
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
        let parent_net = w.corals.colonies[0].behaviour.network().unwrap().clone();
        split_in(&mut w, 1).unwrap();
        let (a, b) = (weights(&parent_net), weights(w.corals.colonies[1].behaviour.network().unwrap()));
        let changed = a.iter().zip(&b).filter(|(x, y)| x != y).count() as f64 / a.len() as f64;
        assert!((0.05..=0.40).contains(&changed), "{changed}");
        assert_eq!(w.corals.colonies[0].behaviour.network().unwrap(), &parent_net);
    }

    #[test]
    fn a_split_off_rule_colony_keeps_the_rule_controller() {
        let mut w = two_stalks(5);
        w.corals.use_rules();
        let parent = w.corals.colonies[0].behaviour.clone();
        split_in(&mut w, 1).unwrap();
        assert!(matches!(w.corals.colonies[1].behaviour, crate::coral::controller::CoralBehaviour::Rule(_)));
        assert_ne!(w.corals.colonies[1].behaviour, parent);
        assert_eq!(w.corals.colonies[0].behaviour, parent);
    }

    #[test]
    fn pocillopora_recruit_starts_as_one_cell_3mm_juvenile_and_deepens_as_it_calcifies() {
        let mut w = stage();
        let start = w.inventory();
        settle_in(&mut w, 1234).expect("recruit settles");
        assert!(w.drift_since(start) < 1e-12, "carbon conserved");
        let child = &w.corals.colonies[1];
        assert_eq!(child.cells.len(), 1, "recruit starts as a single 3 mm cell");
        assert!((child.depth_m - FINE_M).abs() < 1e-12, "recruit starts at 3 mm depth: {}", child.depth_m);
        let sp = w.corals.species[0].clone();
        let st = sp.stony.as_ref().unwrap();
        let half_mol = crate::coral::skeleton::cell_mol(0.5 * sp.body.depth_min_m, st);
        w.corals.colonies[1].skeleton_mol = half_mol;
        w.grow_corals();
        assert_eq!(w.corals.colonies[1].cells.len(), 1, "deepens before branching");
        assert!(
            (w.corals.colonies[1].depth_m - 0.5 * sp.body.depth_min_m).abs() < 1e-9,
            "depth_m grew halfway: {}",
            w.corals.colonies[1].depth_m
        );
    }

    #[test]
    fn pocillopora_respects_lunar_brooding_cooldown() {
        let (mut w, exprs, area) = mature(60, 1.0);
        let sp = w.corals.species[0].clone();
        let st = sp.stony.as_ref().unwrap();
        let cooldown_steps = (st.brood_cooldown_days * 86_400.0 / DT_S).ceil() as u64;
        // Full moon blocks brooding even with abundant reserve.
        assert!(!wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area, 1000, 1.0));
        // New moon allows brooding when never spawned.
        assert!(wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area, 1000, 0.0));
        // Immediately after spawning, cooldown blocks brooding even at new moon.
        w.corals.colonies[0].last_spawn_step = 1000;
        assert!(!wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area, 1000 + cooldown_steps - 1, 0.0));
        // Once cooldown elapses, brooding resumes in the lunar window.
        assert!(wants_to_spawn(&w.corals.colonies[0], &sp, &exprs, &area, 1000 + cooldown_steps, 0.0));
    }
}
