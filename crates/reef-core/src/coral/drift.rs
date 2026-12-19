//! Pieces of soft coral adrift: a stalk that let go of its colony and is carried by the
//! current until it attaches to rock, leaves through the overflow, or dies. An anemone's
//! polyp that lets go of the rock drifts the same way, as a piece holding all its colony.
//!
//! A piece holds no cells. It keeps the tissue, symbionts and reserve it left with and is
//! dormant while it drifts: polyps in, nothing caught, nothing fixed, nothing burnt. It is
//! one point in the tank: a place in environment cells and a depth between the front glass
//! (0) and the back glass (1).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::config::{CELL_M, DT_S, FINE, FRONT_SHARE, Layer, ROCK_SHARE, STEPS_PER_DAY};
use crate::coral::controller::CoralBehaviour;
use crate::coral::soft::{blank, feet_along_surface, start_stalk, way_out};
use crate::coral::{Colony, CoralCell, Corals, FREE, SOFT, biomass_elements};
use crate::current::{BACK_SLABS, FRONT_SLABS, ROCK_SLABS, is_solid, slab_of};
use crate::dynamics::{Event, Lost};
use crate::fields::Field;
use crate::grid::Grid;
use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C, Elements};
use crate::params::Params;
use crate::rng::{hash64, unit};
use crate::world::World;

const SALT_LET_GO: u64 = 0xD81F_7001;
const SALT_NET: u64 = 0xD81F_7002;
const SALT_ATTACH: u64 = 0xD81F_7003;
/// The most a piece moves in one part of a step, in cells: each part lasts as long as the
/// current where the piece then is takes for that, so a piece never passes over a cell
/// unlooked at (through rock, or past the overflow). A step is at most `MOST_PARTS` parts; in
/// a current faster than that allows the piece falls behind the water.
const PART_CELLS: f64 = 0.5;
const MOST_PARTS: usize = 512;

/// A piece of soft coral adrift.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    /// The id the piece has now and the colony it becomes will have.
    pub id: u32,
    pub species: u16,
    pub form: u8,
    pub parent: Option<u32>,
    pub behaviour: CoralBehaviour,
    /// Host tissue and symbionts, mol C.
    pub host_c: f64,
    pub sym_c: f64,
    /// Stored carbohydrate, mol C.
    pub reserve_c: f64,
    /// Where it is: environment cells along and down, and the depth from the front glass (0)
    /// to the back glass (1).
    pub x: f32,
    pub y: f32,
    pub depth: f32,
    /// The step it let go on.
    pub since_step: u64,
}

impl Piece {
    pub fn tissue_c(&self) -> f64 {
        self.host_c + self.sym_c
    }

    /// What the piece is made of: its tissue as biomass, its reserve as carbohydrate.
    pub fn elements(&self) -> Elements {
        let mut e = biomass_elements().scaled(self.tissue_c());
        e.add(Elements { c: 1.0, o: 1.0, ..Elements::default() }.scaled(self.reserve_c));
        e
    }

    /// Whether the piece fits the tank's corals: a soft species and colour form that exist,
    /// an id that was given, amounts and a place that are numbers and not below nothing.
    pub fn check(&self, corals: &Corals) -> Result<(), String> {
        let Some(def) = corals.species.get(self.species as usize) else {
            return Err(format!("is of species {} which does not exist", self.species));
        };
        let drifts = def.soft.is_some() || def.anemone.is_some();
        if !drifts || self.form as usize >= def.forms.len() {
            return Err("is not of a soft species or an anemone, or of a colour form its species does not have".into());
        }
        if (def.plan == crate::coral::BodyPlan::Anemone) != matches!(self.behaviour, CoralBehaviour::Polyp(_)) {
            return Err("runs on a polyp's outputs but is no anemone's, or is an anemone's and does not".into());
        }
        if !self.behaviour.is_valid(&def.dials) {
            return Err("has a controller value that is not finite or in range".into());
        }
        if self.id >= corals.next_id {
            return Err("has an id that was never given".into());
        }
        let amounts = [self.host_c, self.sym_c, self.reserve_c];
        if amounts.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err("holds an amount that is no number or below nothing".into());
        }
        let place = [self.x, self.y, self.depth];
        if place.iter().any(|v| !v.is_finite() || *v < 0.0) || self.depth > 1.0 {
            return Err("is at no place of a tank".into());
        }
        Ok(())
    }
}

/// The stalk of a colony that lets go: the one whose foot is furthest from the middle of
/// the colony's feet (the later one among equals).
fn outer_stalk(colony: &Colony) -> Option<usize> {
    let n = colony.stalks.len() as f64;
    let feet: Vec<(f64, f64)> = colony.stalks.iter().map(|s| (s.foot().0 as f64, s.foot().1 as f64)).collect();
    let (mx, my) = (feet.iter().map(|f| f.0).sum::<f64>() / n, feet.iter().map(|f| f.1).sum::<f64>() / n);
    (0..feet.len()).max_by(|a, b| {
        let d = |i: &usize| (feet[*i].0 - mx).powi(2) + (feet[*i].1 - my).powi(2);
        d(a).total_cmp(&d(b)).then(a.cmp(b))
    })
}

/// Lets the outer stalk of the living soft colony `colony` go: its cells (those no stalk that
/// stays holds) become water, and their tissue, with the same share of the colony's reserve
/// and the colony's behaviour controller (mutated as a split's is), becomes a piece adrift at the stalk's
/// far end, in the middle of the colony's layer. Nothing is made or lost. A colony with one
/// stalk, a stony or a dead colony, and a stalk without tissue stay as they are. Returns the
/// piece's id, the layer and the fine cells freed; the caller tells the world.
pub fn let_go(
    corals: &mut Corals,
    colony: usize,
    grids: [&Grid; 2],
    cfg: &crate::config::WorldConfig,
    seed: u64,
    step: u64,
    p: &Params,
) -> Option<crate::coral::Settled> {
    let c = corals.colonies.get(colony)?;
    let sp = corals.species.get(c.species as usize)?.clone();
    let so = sp.soft.as_ref()?;
    if !c.alive || c.stalks.len() < 2 {
        return None;
    }
    let stalk = outer_stalk(c)?;
    let its = crate::coral::soft::stalk_cells(&c.stalks[stalk], so);
    let others: HashSet<(usize, usize)> = c
        .stalks
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != stalk)
        .flat_map(|(_, other)| crate::coral::soft::stalk_cells(other, so))
        .collect();
    let leaves = |k: &CoralCell| {
        let at = (k.x as usize, k.y as usize);
        its.contains(&at) && !others.contains(&at)
    };
    let tissue = c.tissue_c();
    let (gone, stay): (Vec<CoralCell>, Vec<CoralCell>) = c.cells.iter().cloned().partition(leaves);
    let (host, sym): (f64, f64) = (gone.iter().map(|k| k.host_c).sum(), gone.iter().map(|k| k.sym_c).sum());
    if stay.is_empty() || host + sym <= 0.0 || tissue <= 0.0 {
        return None;
    }
    let end = c.stalks[stalk].far_end();
    let layer = c.layer;
    let id = corals.next_id;
    let c = &mut corals.colonies[colony];
    let behaviour = c.behaviour.mutated(&sp.dials, seed ^ SALT_NET, step, c.id as u64, p);
    let reserve = c.reserve_c * (host + sym) / tissue;
    c.reserve_c -= reserve;
    c.cells = stay;
    c.stalks.remove(stalk);
    c.set_depth(cfg, &sp);
    let piece = Piece {
        id,
        species: c.species,
        form: c.form,
        parent: Some(c.id),
        behaviour,
        host_c: host,
        sym_c: sym,
        reserve_c: reserve,
        x: (end.0 as f32 + 0.5) / FINE as f32,
        y: (end.1 as f32 + 0.5) / FINE as f32,
        depth: match layer {
            Layer::Front => (FRONT_SHARE / 2.0) as f32,
            Layer::Rock => (FRONT_SHARE + ROCK_SHARE / 2.0) as f32,
        },
        since_step: step,
    };
    let freed: Vec<(usize, usize)> = gone.iter().map(|k| (k.x as usize, k.y as usize)).collect();
    for (x, y) in &freed {
        corals.occ[layer as usize].set(grids[layer as usize], *x, *y, FREE);
    }
    corals.next_id += 1;
    corals.adrift.push(piece);
    Some((id, layer, freed))
}

/// Lets the living anemone colony `colony` (an index into `corals.colonies`) go of the rock
/// whole (design section 4, "Letting go"): its cells become water, and all its tissue,
/// symbionts and reserve, with its polyp's outputs, become a piece adrift that keeps the
/// colony's id (its polyp follows it by that id), at its foot, in the middle of the colony's
/// layer. Nothing is made or lost. A colony that is dead or no anemone's, or holds no tissue,
/// stays as it is. Returns the piece's id, the layer and the fine cells freed; the caller tells
/// the world and the polyp.
pub fn let_go_whole(corals: &mut Corals, colony: usize, grids: [&Grid; 2], step: u64) -> Option<crate::coral::Settled> {
    let c = corals.colonies.get(colony)?;
    if !c.alive || !corals.is_anemone(c) || c.tissue_c() <= 0.0 {
        return None;
    }
    let foot = c.cells.first()?;
    let (x, y) = ((foot.x as f32 + 0.5) / FINE as f32, (foot.y as f32 + 0.5) / FINE as f32);
    let c = corals.colonies.remove(colony);
    let layer = c.layer;
    let freed: Vec<(usize, usize)> = c.cells.iter().map(|k| (k.x as usize, k.y as usize)).collect();
    for (fx, fy) in &freed {
        corals.occ[layer as usize].set(grids[layer as usize], *fx, *fy, FREE);
    }
    corals.adrift.push(Piece {
        id: c.id,
        species: c.species,
        form: c.form,
        parent: c.parent,
        behaviour: c.behaviour.clone(),
        host_c: c.cells.iter().map(|k| k.host_c).sum(),
        sym_c: c.cells.iter().map(|k| k.sym_c).sum(),
        reserve_c: c.reserve_c,
        x,
        y,
        depth: match layer {
            Layer::Front => (FRONT_SHARE / 2.0) as f32,
            Layer::Rock => (FRONT_SHARE + ROCK_SHARE / 2.0) as f32,
        },
        since_step: step,
    });
    Some((c.id, layer, freed))
}

/// Whether a crowded, well-fed colony lets a stalk go in this hour: `let_go_per_day` over the
/// day's 24 hours, by the seed.
pub fn lets_go(per_day: f64, seed: u64, colony_id: u32, step: u64) -> bool {
    unit(hash64(seed ^ SALT_LET_GO, colony_id as u64, step, 0)) < per_day / 24.0
}

/// Moves the piece through one step of the current: in parts of at most half a cell, each
/// with the current of the place it has reached. It does not enter rock, sand or glass: a
/// part that would is taken along, down and to the back each alone, as far as those go.
/// Returns whether it came to the overflow on the way.
fn carry(piece: &mut Piece, w: &World) -> bool {
    let (gw, gh) = (w.grid.w as f64, w.grid.h as f64);
    let depth_m = w.cfg.depth_m;
    let overflow = crate::flow::overflow_of(&w.equip.pumps).map(|(x, y)| (x as f64 + 0.5, y as f64 + 0.5));
    let inside = |x: f64, y: f64, d: f64| {
        let (cx, cy) = (x.floor() as usize, y.floor() as usize);
        (0.0..gw).contains(&x)
            && (0.0..gh).contains(&y)
            && (0.0..=1.0).contains(&d)
            && !is_solid(&w.grid, &w.front, slab_of(d as f32), cx, cy)
    };
    let (mut x, mut y, mut d) = (piece.x as f64, piece.y as f64, piece.depth as f64);
    let mut out = false;
    let mut left = DT_S;
    for _ in 0..MOST_PARTS {
        if left <= 0.0 {
            break;
        }
        let v = w.current.at_point(x as f32, y as f32, d as f32);
        // cells a second here, the depth counted as wide as the tank is long (as before)
        let rate = (v[0].abs().max(v[1].abs()) as f64 / CELL_M).max(v[2].abs() as f64 / depth_m * gw);
        let dt = if rate * left > PART_CELLS { PART_CELLS / rate } else { left };
        left -= dt;
        let (dx, dy, dd) = (v[0] as f64 * dt / CELL_M, v[1] as f64 * dt / CELL_M, v[2] as f64 * dt / depth_m);
        if inside(x + dx, y + dy, d + dd) {
            (x, y, d) = (x + dx, y + dy, d + dd);
        } else {
            if inside(x + dx, y, d) {
                x += dx;
            }
            if inside(x, y + dy, d) {
                y += dy;
            }
            if inside(x, y, d + dd) {
                d += dd;
            }
        }
        if let Some((ox, oy)) = overflow
            && BACK_SLABS.contains(&slab_of(d as f32))
            && (x - ox).abs() <= 1.0
            && (y - oy).abs() <= 1.0
        {
            out = true;
            break;
        }
    }
    // (kept as f32: a place that rounds into rock or onto the glass is not taken)
    if inside(x as f32 as f64, y as f32 as f64, d as f32 as f64) {
        (piece.x, piece.y, piece.depth) = (x as f32, y as f32, d as f32);
    }
    out
}

/// The free feet on rock within two fine cells of where the piece is, in the layer whose
/// water it is in (none in the back layer): the layer, and each foot with its way out of the
/// rock, the piece's own cell first, then nearest first.
#[allow(clippy::type_complexity)]
fn feet_near(piece: &Piece, w: &World) -> Option<(Layer, Vec<((usize, usize), f32)>)> {
    let slab = slab_of(piece.depth);
    let (layer, grid, behind) = if ROCK_SLABS.contains(&slab) {
        (Layer::Rock, &w.grid, None)
    } else if FRONT_SLABS.contains(&slab) {
        (Layer::Front, &w.front, Some(&w.grid))
    } else {
        return None;
    };
    let occ = &w.corals.occ[layer as usize];
    let from = (
        ((piece.x * FINE as f32) as usize).min(occ.w.saturating_sub(1)),
        ((piece.y * FINE as f32) as usize).min(occ.h.saturating_sub(1)),
    );
    let mut feet = Vec::new();
    if occ.get(from.0, from.1) == FREE
        && let Some(angle) = way_out(from.0 as i64, from.1 as i64, occ, grid, behind)
    {
        feet.push((from, angle));
    }
    feet.extend(feet_along_surface(occ, grid, behind, from, 2).into_iter().map(|(cell, angle, _)| (cell, angle)));
    Some((layer, feet))
}

/// Where a soft coral's piece can hold on from where it is (`feet_near`), with the stalk it
/// would start there and that stalk's cells.
#[allow(clippy::type_complexity)]
fn foothold(piece: &Piece, w: &World) -> Option<(Layer, crate::coral::Stalk, Vec<(usize, usize)>)> {
    let so = w.corals.species[piece.species as usize].soft.as_ref()?;
    let (layer, feet) = feet_near(piece, w)?;
    let grid = if layer == Layer::Rock { &w.grid } else { &w.front };
    let occ = &w.corals.occ[layer as usize];
    let none = HashSet::new();
    feet.into_iter()
        .find_map(|(foot, angle)| start_stalk(foot, angle, so, occ, grid, &none))
        .map(|(stalk, cells)| (layer, stalk, cells))
}

/// Where an anemone's piece can hold on from where it is (`feet_near`): the first foot that
/// can be held (`anemone::body_cells`), with its way out of the rock.
fn anemone_foothold(piece: &Piece, w: &World, an: &crate::coral::species::Anemone) -> Option<(Layer, (usize, usize), f32)> {
    let (layer, feet) = feet_near(piece, w)?;
    let fine = w.fine(layer);
    let none = HashSet::new();
    feet.into_iter()
        .find(|&(foot, angle)| !crate::coral::anemone::body_cells(&fine, fine.occ, foot, angle, 1, &none, an).is_empty())
        .map(|(foot, angle)| (layer, foot, angle))
}

/// One step of every piece adrift: it is carried by the current; one that comes to the
/// overflow leaves the tank (booked as exported); one that touches rock with room attaches
/// with the chance `attach_per_hour`, as a colony of one new stalk that holds all the piece
/// held; one that has drifted `adrift_max_days` dies, its tissue to particles and its reserve
/// to dissolved organic carbon, as any coral's. An anemone's piece does the same with its
/// `[anemone]` numbers, and attaches as its polyp's colony on a foot that can be held
/// (`settle_anemone`), whatever the corals' patch limit; its polyp follows it
/// (`World::polyps_after_drift`). Returns the layers and fine cells that
/// attaching pieces took; the caller tells the world.
pub fn drift_step(w: &mut World) -> Vec<(Layer, Vec<(usize, usize)>)> {
    let mut taken = Vec::new();
    let mut i = 0;
    while i < w.corals.adrift.len() {
        let mut piece = w.corals.adrift[i].clone();
        // a soft coral's stalk, or an anemone's whole polyp (design section 4, "Letting go")
        let sp = &w.corals.species[piece.species as usize];
        let (soft, anemone) = (sp.soft.clone(), sp.anemone.clone());
        let (attach_per_hour, adrift_max_days) = match (&soft, &anemone) {
            (Some(so), _) => (so.attach_per_hour, so.adrift_max_days),
            (None, Some(an)) => (an.attach_per_hour, an.adrift_max_days),
            (None, None) => {
                i += 1;
                continue;
            }
        };
        let (id, step) = (piece.id, w.step);
        if carry(&mut piece, w) {
            w.ledger.exported.add(piece.elements());
            w.corals.adrift.remove(i);
            w.events.push(Event::PieceLost { id, step, how: Lost::Overflow });
            continue;
        }
        if step.saturating_sub(piece.since_step) as f64 >= adrift_max_days * STEPS_PER_DAY as f64 {
            let tissue = piece.tissue_c();
            w.pool[Field::PomC as usize] += tissue;
            w.pool[Field::PomN as usize] += tissue * BIOMASS_N_PER_C;
            w.pool[Field::PomP as usize] += tissue * BIOMASS_P_PER_C;
            w.pool[Field::DomLC as usize] += piece.reserve_c;
            w.corals.adrift.remove(i);
            w.events.push(Event::PieceLost { id, step, how: Lost::Died });
            continue;
        }
        // the chance per step that gives `attach_per_hour` over an hour's 360 steps
        let chance = 1.0 - (1.0 - attach_per_hour).powf(1.0 / 360.0);
        let attaches = unit(hash64(w.cfg.seed ^ SALT_ATTACH, id as u64, step, 0)) < chance;
        // an anemone settles as its polyp's colony again; polyps never count against the
        // corals' patch limit (design, anti-goals)
        if let Some(an) = &anemone
            && soft.is_none()
            && attaches
            && let Some((layer, foot, angle)) = anemone_foothold(&piece, w, an)
        {
            let cells = settle_anemone(w, &piece, layer, foot, angle);
            w.corals.adrift.remove(i);
            w.events.push(Event::PieceAttached { id, step, layer, x: foot.0 as u16, y: foot.1 as u16 });
            taken.push((layer, cells));
            continue;
        }
        let Some(so) = soft else {
            w.corals.adrift[i] = piece;
            i += 1;
            continue;
        };
        let room = w.corals.n_patches() + 2 * so.stalk_width_cells.round() as usize <= w.params.coral.max_patches;
        if room
            && attaches
            && let Some((layer, stalk, cells)) = foothold(&piece, w)
        {
            let grid = if layer == Layer::Rock { &w.grid } else { &w.front };
            let n = cells.len() as f64;
            let mut colony = Colony {
                id,
                species: piece.species,
                form: piece.form,
                parent: piece.parent,
                born_step: step,
                layer,
                behaviour: piece.behaviour.clone(),
                cells: cells
                    .iter()
                    .map(|(x, y)| CoralCell { host_c: piece.host_c / n, sym_c: piece.sym_c / n, ..blank(*x, *y) })
                    .collect(),
                tips: Vec::new(),
                stalks: vec![stalk],
                depth_m: 0.0,
                reserve_c: piece.reserve_c,
                skeleton_mol: 0.0,
                alive: true,
                last_spawn_step: 0,
            };
            colony.set_depth(&w.cfg, &w.corals.species[piece.species as usize]);
            for (x, y) in &cells {
                w.corals.occ[layer as usize].set(grid, *x, *y, SOFT);
            }
            let foot = colony.stalks[0].foot();
            w.corals.colonies.push(colony);
            w.corals.adrift.remove(i);
            w.events.push(Event::PieceAttached { id, step, layer, x: foot.0, y: foot.1 });
            taken.push((layer, cells));
            continue;
        }
        w.corals.adrift[i] = piece;
        i += 1;
    }
    taken
}

/// Sets the anemone's piece `piece` down as a living colony of its id on the foot `foot` of
/// `layer`, its column standing out along `angle`: all its tissue on the foot, then spread over
/// the body it fills (`anemone::reshape`, as `World::new_polyp` builds one), its reserve and
/// its polyp's outputs as they were. Returns the fine cells it takes.
fn settle_anemone(w: &mut World, piece: &Piece, layer: Layer, foot: (usize, usize), angle: f32) -> Vec<(usize, usize)> {
    let mut colony = Colony {
        id: piece.id,
        species: piece.species,
        form: piece.form,
        parent: piece.parent,
        born_step: w.step,
        layer,
        behaviour: piece.behaviour.clone(),
        cells: vec![CoralCell { host_c: piece.host_c, sym_c: piece.sym_c, ..blank(foot.0, foot.1) }],
        tips: Vec::new(),
        stalks: Vec::new(),
        depth_m: 0.0,
        reserve_c: piece.reserve_c,
        skeleton_mol: 0.0,
        alive: true,
        last_spawn_step: 0,
    };
    colony.set_depth(&w.cfg, &w.corals.species[piece.species as usize]);
    let grid = if layer == Layer::Rock { &w.grid } else { &w.front };
    w.corals.occ[layer as usize].set(grid, foot.0, foot.1, SOFT);
    w.corals.colonies.push(colony);
    let i = w.corals.colonies.len() - 1;
    crate::coral::anemone::reshape(&mut w.corals, i, [&w.grid, &w.front], foot, angle);
    w.corals.colonies[i].cells.iter().map(|k| (k.x as usize, k.y as usize)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::current::Current;
    use crate::grid::CellKind;
    use crate::testutil::{frag_site, small_world, two_stalks};

    /// A piece of xenia with some tissue and reserve at a place.
    fn piece_at(w: &mut World, x: f32, y: f32, depth: f32) -> u32 {
        let id = w.corals.next_id;
        w.corals.next_id += 1;
        w.corals.adrift.push(Piece {
            id,
            species: 1,
            form: 0,
            parent: None,
            behaviour: CoralBehaviour::Network(crate::coral::brain::naive_net()),
            host_c: 3e-3,
            sym_c: 1e-4,
            reserve_c: 5e-4,
            x,
            y,
            depth,
            since_step: w.step,
        });
        // it came from outside the tank, as a frag does
        let made = w.corals.adrift.last().unwrap().elements();
        w.ledger.imported.add(made);
        id
    }

    /// An open water cell of the slice with rock directly below it, away from the glass.
    fn above_rock(w: &World) -> (usize, usize) {
        let g = &w.grid;
        (0..g.w * g.h)
            .map(|i| (i % g.w, i / g.w))
            .find(|(x, y)| {
                *x > 5
                    && *x < g.w - 5
                    && *y > 5
                    && *y + 1 < g.h
                    && g.kind(*x, *y) == CellKind::Water
                    && g.kind(*x, *y + 1) == CellKind::Rock
            })
            .unwrap()
    }

    fn still(w: &mut World) {
        w.current = Current::still(w.grid.w, w.grid.h);
    }

    /// The same current everywhere, m/s.
    fn uniform(w: &mut World, v: [f32; 3]) {
        w.current.v.fill(v);
    }

    #[test]
    fn letting_go_makes_a_piece_of_the_outer_stalk_and_nothing_is_lost() {
        let mut w = two_stalks();
        let start = w.inventory();
        let before = w.corals.colonies[0].clone();
        let (id, layer, freed) =
            let_go(&mut w.corals, 0, [&w.grid.clone(), &w.front.clone()], &w.cfg.clone(), 7, 100, &w.params.clone())
                .unwrap();
        w.shape_changed(layer, &freed);
        assert_eq!((layer, freed.len()), (Layer::Rock, 6), "a stalk of two steps");
        let c = &w.corals.colonies[0];
        assert_eq!((c.stalks.len(), c.cells.len()), (1, before.cells.len() - 6));
        assert!(freed.iter().all(|(x, y)| w.corals.occ[0].get(*x, *y) == FREE), "its cells are water again");
        let piece = &w.corals.adrift[0];
        assert_eq!((piece.id, piece.parent, piece.since_step), (id, Some(before.id), 100));
        assert!(piece.tissue_c() > 0.0 && piece.reserve_c > 0.0);
        assert!(matches!(piece.behaviour, CoralBehaviour::Network(_)));
        assert_ne!(piece.behaviour, before.behaviour);
        assert_eq!(c.behaviour, before.behaviour);
        assert!((c.tissue_c() + piece.tissue_c() - before.tissue_c()).abs() < 1e-15);
        assert!((c.reserve_c + piece.reserve_c - before.reserve_c).abs() < 1e-15);
        assert!((piece.depth - 0.55).abs() < 1e-6, "in the middle of the rock layer");
        assert!(w.drift_since(start) < 1e-12);
        w.check_shape().unwrap();
    }

    #[test]
    fn a_rule_colony_lets_go_a_rule_piece_with_mutated_dials() {
        let mut w = two_stalks();
        w.corals.use_rules();
        let parent = w.corals.colonies[0].behaviour.clone();
        let grids = [&w.grid.clone(), &w.front.clone()];
        let (cfg, p) = (w.cfg.clone(), w.params.clone());
        let_go(&mut w.corals, 0, grids, &cfg, 7, 100, &p).unwrap();
        let piece = &w.corals.adrift[0];
        assert!(matches!(piece.behaviour, CoralBehaviour::Rule(_)));
        assert_ne!(piece.behaviour, parent);
        assert_eq!(w.corals.colonies[0].behaviour, parent);
    }

    #[test]
    fn only_a_living_soft_colony_with_two_stalks_lets_go() {
        // one stalk
        let mut w = small_world(3);
        let (x, y) = frag_site(&w, 1, Layer::Rock, 0, 0);
        w.add_frag(1, 0, Layer::Rock, x, y).unwrap();
        let (grid, front, cfg, p) = (w.grid.clone(), w.front.clone(), w.cfg.clone(), w.params.clone());
        assert!(let_go(&mut w.corals, 0, [&grid, &front], &cfg, 7, 1, &p).is_none());
        // dead
        let mut w = two_stalks();
        w.corals.colonies[0].alive = false;
        assert!(let_go(&mut w.corals, 0, [&grid, &front], &cfg, 7, 1, &p).is_none());
        // stony
        let mut w = small_world(3);
        let (x, y) = frag_site(&w, 0, Layer::Rock, 0, 0);
        w.add_frag(0, 0, Layer::Rock, x, y).unwrap();
        assert!(let_go(&mut w.corals, 0, [&grid, &front], &cfg, 7, 1, &p).is_none());
        assert!(w.corals.adrift.is_empty());
    }

    #[test]
    fn a_crowded_well_fed_colony_lets_a_stalk_go() {
        let mut w = two_stalks();
        // no stalk may grow and no foot is within reach
        let crowd = |w: &mut World| {
            let so = w.corals.species[1].soft.as_mut().unwrap();
            (so.stalk_max_cells, so.spread_cells, so.let_go_per_day) = (2.0, 0.5, 1.0);
        };
        crowd(&mut w);
        // well fed
        for cell in &mut w.corals.colonies[0].cells {
            cell.host_c *= 2.0;
        }
        // an hour in which the seed lets it go, and one in which it does not
        let id = w.corals.colonies[0].id;
        let goes = (0..10_000u64).find(|step| lets_go(1.0, w.cfg.seed, id, *step)).unwrap();
        let stays = (0..10_000u64).find(|step| !lets_go(1.0, w.cfg.seed, id, *step)).unwrap();
        w.step = stays;
        w.grow_corals();
        assert!(w.corals.adrift.is_empty(), "not in this hour");
        w.step = goes;
        let start = w.inventory();
        assert!(w.grow_corals(), "a shape changed");
        assert_eq!(w.corals.adrift.len(), 1);
        assert_eq!(w.corals.colonies[0].stalks.len(), 1);
        let piece = w.corals.adrift[0].id;
        assert!(w.events.contains(&Event::PieceLetGo { parent: id, piece, step: goes }));
        assert!(w.drift_since(start) < 1e-12);
        w.check_shape().unwrap();
        // a colony that is not well fed keeps its stalks
        let mut hungry = two_stalks();
        crowd(&mut hungry);
        hungry.step = goes;
        hungry.grow_corals();
        assert!(hungry.corals.adrift.is_empty());
        // and the chance is the species': never, at none
        assert!(!lets_go(0.0, 7, 1, 2));
        assert!(lets_go(24.0, 7, 1, 2));
        let often = (0..24_000u64).filter(|step| lets_go(0.1, 7, 1, *step)).count();
        assert!((60..140).contains(&often), "about once in ten days of 24 hours: {often} in 1000 days");
    }

    #[test]
    fn a_piece_follows_the_current() {
        let mut w = small_world(3);
        // one cell along the tank per step, in the back layer, where nothing stands
        uniform(&mut w, [(CELL_M / DT_S) as f32, 0.0, 0.0]);
        piece_at(&mut w, 10.5, 20.5, 0.9);
        let mut piece = w.corals.adrift[0].clone();
        for _ in 0..5 {
            assert!(!carry(&mut piece, &w));
        }
        assert!((piece.x - 15.5).abs() < 1e-3 && (piece.y - 20.5).abs() < 1e-6 && (piece.depth - 0.9).abs() < 1e-6);
        // and towards the back
        let back = (w.cfg.depth_m * 0.01 / DT_S) as f32;
        uniform(&mut w, [0.0, 0.0, back]);
        carry(&mut piece, &w);
        assert!((piece.depth - 0.91).abs() < 1e-5, "{}", piece.depth);
    }

    #[test]
    fn a_piece_attaches_where_it_touches_rock() {
        let mut w = small_world(3);
        still(&mut w);
        w.corals.species[1].soft.as_mut().unwrap().attach_per_hour = 1.0;
        let (x, y) = above_rock(&w);
        let id = piece_at(&mut w, x as f32 + 0.5, y as f32 + 0.75, 0.55);
        let start = w.inventory();
        let piece = w.corals.adrift[0].clone();
        let taken = drift_step(&mut w);
        assert!(w.corals.adrift.is_empty());
        assert_eq!(taken.len(), 1);
        assert_eq!((taken[0].0, taken[0].1.len()), (Layer::Rock, 6));
        let c = w.corals.colonies.last().unwrap();
        assert_eq!((c.id, c.layer, c.stalks.len(), c.cells.len(), c.alive), (id, Layer::Rock, 1, 6, true));
        assert_eq!(c.behaviour, piece.behaviour, "attachment does not mutate the controller again");
        assert!((c.tissue_c() - piece.tissue_c()).abs() < 1e-15 && c.reserve_c == piece.reserve_c);
        let foot = c.stalks[0].foot();
        assert!(w.events.contains(&Event::PieceAttached {
            id,
            step: w.step,
            layer: Layer::Rock,
            x: foot.0,
            y: foot.1
        }));
        assert!(way_out(foot.0 as i64, foot.1 as i64, &Corals::new(&w.cfg).occ[0], &w.grid, None).is_some(), "on rock");
        for (layer, cells) in taken {
            w.shape_changed(layer, &cells);
        }
        w.check_shape().unwrap();
        assert!(w.drift_since(start) < 1e-12);
        // with no chance it stays adrift
        let mut w = small_world(3);
        still(&mut w);
        w.corals.species[1].soft.as_mut().unwrap().attach_per_hour = 0.0;
        piece_at(&mut w, x as f32 + 0.5, y as f32 + 0.75, 0.55);
        assert!(drift_step(&mut w).is_empty());
        assert_eq!(w.corals.adrift.len(), 1);
    }

    #[test]
    fn a_piece_in_the_back_slabs_attaches_nowhere() {
        let mut w = small_world(3);
        still(&mut w);
        w.corals.species[1].soft.as_mut().unwrap().attach_per_hour = 1.0;
        let (x, y) = above_rock(&w);
        piece_at(&mut w, x as f32 + 0.5, y as f32 + 0.75, 0.9);
        for _ in 0..20 {
            assert!(drift_step(&mut w).is_empty());
            w.step += 1;
        }
        assert_eq!(w.corals.adrift.len(), 1);
        assert_eq!(w.corals.colonies.len(), 0);
    }

    #[test]
    fn a_piece_in_the_front_layer_attaches_in_front_of_rock() {
        let mut w = small_world(3);
        still(&mut w);
        w.corals.species[1].soft.as_mut().unwrap().attach_per_hour = 1.0;
        // a place where the slice is rock and the front layer is open water
        let g = &w.grid;
        let (x, y) = (0..g.w * g.h)
            .map(|i| (i % g.w, i / g.w))
            .find(|(x, y)| {
                *x > 5 && *y > 5 && g.kind(*x, *y) == CellKind::Rock && w.front.kind(*x, *y) == CellKind::Water
            })
            .unwrap();
        piece_at(&mut w, x as f32 + 0.5, y as f32 + 0.5, 0.15);
        let taken = drift_step(&mut w);
        assert_eq!(taken.len(), 1);
        assert_eq!(taken[0].0, Layer::Front);
        assert_eq!(w.corals.colonies.last().unwrap().layer, Layer::Front);
    }

    #[test]
    fn a_piece_at_the_overflow_leaves_the_tank() {
        let mut w = small_world(3);
        still(&mut w);
        let out = w.equip.pumps.iter().find(|p| p.kind == crate::flow::PumpKind::Overflow).unwrap().clone();
        let id = piece_at(&mut w, out.x as f32 + 0.5, out.y as f32 + 0.5, 0.95);
        let start = w.inventory();
        let (made, exported) = (w.corals.adrift[0].elements(), w.ledger.exported);
        assert!(drift_step(&mut w).is_empty());
        assert!(w.corals.adrift.is_empty());
        assert!(w.events.contains(&Event::PieceLost { id, step: w.step, how: Lost::Overflow }));
        assert!((w.ledger.exported.c - exported.c - made.c).abs() < 1e-15, "booked as exported");
        assert!(w.drift_since(start) < 1e-12);
        // the same place in the rock layer's water is no overflow
        let mut w = small_world(3);
        still(&mut w);
        piece_at(&mut w, out.x as f32 + 0.5, out.y as f32 + 0.5, 0.5);
        drift_step(&mut w);
        assert_eq!(w.corals.adrift.len(), 1);
    }

    #[test]
    fn a_piece_dies_after_two_days() {
        let mut w = small_world(3);
        still(&mut w);
        let id = piece_at(&mut w, 10.5, 20.5, 0.9);
        w.step = 2 * STEPS_PER_DAY - 1;
        assert!(drift_step(&mut w).is_empty());
        assert_eq!(w.corals.adrift.len(), 1, "not yet");
        w.step += 1;
        let start = w.inventory();
        let (piece, pom, dom) =
            (w.corals.adrift[0].clone(), w.pool[Field::PomC as usize], w.pool[Field::DomLC as usize]);
        drift_step(&mut w);
        assert!(w.corals.adrift.is_empty());
        assert!(w.events.contains(&Event::PieceLost { id, step: w.step, how: Lost::Died }));
        assert!((w.pool[Field::PomC as usize] - pom - piece.tissue_c()).abs() < 1e-15, "its tissue is particles now");
        assert!((w.pool[Field::DomLC as usize] - dom - piece.reserve_c).abs() < 1e-15, "its reserve dissolved");
        assert!(w.drift_since(start) < 1e-12);
    }

    #[test]
    fn a_piece_never_leaves_the_tank() {
        let mut w = small_world(3);
        let (gw, gh) = (w.grid.w as f32, w.grid.h as f32);
        let fast = 0.5f32;
        // against each wall, the floor and the lid, with a current that pushes outward
        let cases = [
            ([-fast, 0.0, 0.0], (0.5, 10.5, 0.9)),
            ([fast, 0.0, 0.0], (gw - 0.5, 10.5, 0.9)),
            ([0.0, -fast, 0.0], (10.5, 0.5, 0.9)),
            ([0.0, fast, 0.0], (10.5, gh - 0.5, 0.9)),
            ([0.0, 0.0, -fast], (10.5, 10.5, 0.01)),
            ([0.0, 0.0, fast], (10.5, 10.5, 0.99)),
            ([fast, fast, fast], (10.5, 10.5, 0.5)),
            ([-fast, fast, -fast], (30.5, 10.5, 0.5)),
        ];
        for (v, (x, y, d)) in cases {
            uniform(&mut w, v);
            w.corals.adrift.clear();
            piece_at(&mut w, x, y, d);
            let mut piece = w.corals.adrift[0].clone();
            for _ in 0..1000 {
                carry(&mut piece, &w);
                assert!((0.0..gw).contains(&piece.x) && (0.0..gh).contains(&piece.y), "{v:?}: {piece:?}");
                assert!((0.0..=1.0).contains(&piece.depth), "{v:?}: {piece:?}");
                let cell = (piece.x as usize, piece.y as usize);
                assert!(
                    !is_solid(&w.grid, &w.front, slab_of(piece.depth), cell.0, cell.1),
                    "{v:?}: in rock or sand at {cell:?}"
                );
            }
        }
    }

    #[test]
    fn a_piece_does_not_pass_through_rock_when_the_current_quickens_on_its_way() {
        let mut w = small_world(3);
        let d = 0.5f32;
        let solid = |w: &World, x: usize, y: usize| is_solid(&w.grid, &w.front, slab_of(d), x, y);
        // every place with three cells of water and then rock to the right
        let mut tried = 0;
        for y in 0..w.grid.h {
            for x in 0..w.grid.w - 3 {
                if (0..3).any(|k| solid(&w, x + k, y)) || !solid(&w, x + 3, y) {
                    continue;
                }
                // slow where the piece starts, fast everywhere else, toward the rock
                uniform(&mut w, [0.3, 0.0, 0.0]);
                let (cw, ch) = (w.current.w, w.current.h);
                for s in 0..w.current.v.len() / (cw * ch) {
                    w.current.v[(s * ch + y) * cw + x] = [0.002, 0.0, 0.0];
                }
                w.corals.adrift.clear();
                piece_at(&mut w, x as f32 + 0.9, y as f32 + 0.5, d);
                let mut piece = w.corals.adrift[0].clone();
                for _ in 0..20 {
                    carry(&mut piece, &w);
                    assert!(piece.x < (x + 3) as f32, "from ({x}, {y}) to {piece:?}");
                }
                tried += 1;
            }
        }
        assert!(tried > 0, "the small world has rock with water to its left");
    }

    #[test]
    fn a_piece_survives_save_and_load_and_a_step() {
        let mut w = small_world(3);
        piece_at(&mut w, 10.5, 20.5, 0.9);
        w.check_shape().unwrap();
        let mut loaded = World::from_bytes(&w.to_bytes()).unwrap();
        loaded.check_shape().unwrap();
        assert_eq!(loaded.corals.adrift, w.corals.adrift);
        let start = w.inventory();
        for _ in 0..3 {
            w.step();
            loaded.step();
        }
        assert!(w.to_bytes() == loaded.to_bytes());
        assert!(w.corals.adrift[0].x != 10.5 || w.corals.adrift[0].y != 20.5, "the tank's current carried it");
        assert!(w.drift_since(start) < 1e-12);
    }

    #[test]
    fn a_piece_that_fits_no_tank_is_refused() {
        let mut w = small_world(3);
        piece_at(&mut w, 10.5, 20.5, 0.9);
        let good = w.corals.adrift[0].clone();
        for (what, spoil) in [
            ("species", (|p: &mut Piece| p.species = 0) as fn(&mut Piece)),
            ("id", |p| p.id = 4000),
            ("amount", |p| p.host_c = f64::NAN),
            ("place", |p| p.depth = 1.5),
        ] {
            w.corals.adrift[0] = good.clone();
            spoil(&mut w.corals.adrift[0]);
            let err = w.check_shape().unwrap_err();
            assert!(err.contains("the piece adrift"), "{what}: {err}");
        }
    }
}
