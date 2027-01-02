//! What an animal senses (design section 2; design 2026-12-08, section 2): what its species'
//! rule reads (`sense_rule`), and the scent of the animals near it (`ScentMap`, available to
//! species whose rules read it; neither current species' forager path builds it).

use crate::animal::body::{drift_weight, film_weight, particle_weight, reachable_c};
use crate::animal::brain::*;
use crate::animal::rule::Rule;
use crate::animal::species::{AnimalDef, SCENT_LEN};
use crate::animal::{Animal, Animals, Forager, Layer3};
use crate::config::{FINE, FINE_M, Layer};
use crate::coral::FREE;
use crate::current::{BACK_SLABS, FRONT_SLABS, ROCK_SLABS};
use crate::fields::{Field, N_FIELDS};
use crate::grid::{CellKind, Grid};
use crate::light::LightField;
use crate::world::{Cache, World};

/// Where a fine cell of a layer stands for an animal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// Open water with nothing to stand on.
    Water,
    /// Free water beside rock, sand or a side pane: the slot whose film is in reach
    /// (`usize::MAX` for glass, which has no film until patch 2).
    Surface { slot: usize },
    /// Rock or sand.
    Solid,
    /// A cell a coral fills.
    Coral,
    /// Beyond the glass, the water's surface or the bottom.
    Outside,
}

/// The summed scent of the animals and how many stand in each cell, per layer (front, rock,
/// back) on the environment cells.
#[derive(Clone, Debug, PartialEq)]
pub struct ScentMap {
    pub w: usize,
    pub h: usize,
    pub scent: [Vec<[f32; SCENT_LEN]>; 3],
    pub crowd: [Vec<f32>; 3],
}

#[cfg(test)]
thread_local! {
    /// How many animals `ScentMap::build` looked at on this thread (a test's hook).
    pub(crate) static VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The layer with cells a layer of depth is, and its grid; `None` for the back layer.
pub(crate) fn cell_layer(w: &World, layer: Layer3) -> Option<(Layer, &Grid)> {
    match layer {
        Layer3::Front => Some((Layer::Front, &w.front)),
        Layer3::Rock => Some((Layer::Rock, &w.grid)),
        Layer3::Back => None,
    }
}

/// The current's mean vector over a layer's slabs at an environment cell, m/s (0 in solids).
pub(crate) fn current_of(w: &World, layer: Layer3, ex: usize, ey: usize) -> [f32; 3] {
    let slabs = match layer {
        Layer3::Front => FRONT_SLABS,
        Layer3::Rock => ROCK_SLABS,
        Layer3::Back => BACK_SLABS,
    };
    if ex >= w.current.w || ey >= w.current.h {
        return [0.0; 3];
    }
    w.current.band_vector(slabs, ex, ey)
}

impl ScentMap {
    /// Every animal adds its species' scent and its own signature to its environment cell
    /// and the cells within `animal.scent_reach_cells`, weighted 1 / (1 + distance), centred
    /// one cell downstream where the current runs; and counts itself in its cell's crowd.
    /// Each animal is looked at once.
    pub fn build(animals: &Animals, w: &World) -> ScentMap {
        let (gw, gh) = (w.grid.w, w.grid.h);
        let mut map = ScentMap {
            w: gw,
            h: gh,
            scent: std::array::from_fn(|_| vec![[0.0; SCENT_LEN]; gw * gh]),
            crowd: std::array::from_fn(|_| vec![0.0; gw * gh]),
        };
        let reach = w.params.animal.scent_reach_cells.max(0.0);
        let r = reach.ceil() as i64;
        // (a forager on the glass is in its front-layer cell)
        for a in animals.list.iter().chain(animals.foragers.iter().map(|f| &f.a)) {
            #[cfg(test)]
            VISITS.with(|v| v.set(v.get() + 1));
            let li = a.layer as usize;
            let (ex, ey) = env_cell(w, a.x, a.y);
            map.crowd[li][ey * gw + ex] += 1.0;
            let species = animals.defs.get(a.species as usize).map_or([0.0; SCENT_LEN], |d| d.scent);
            let own: [f32; SCENT_LEN] = std::array::from_fn(|k| species[k] + a.signature[k]);
            let v = current_of(w, a.layer, ex, ey);
            let downstream = |c: f32| {
                if c > 1e-4 {
                    1
                } else if c < -1e-4 {
                    -1
                } else {
                    0
                }
            };
            let (cx, cy) = (ex as i64 + downstream(v[0]), ey as i64 + downstream(v[1]));
            for dy in -r..=r {
                for dx in -r..=r {
                    let d = ((dx * dx + dy * dy) as f64).sqrt();
                    let (x, y) = (cx + dx, cy + dy);
                    if d > reach || x < 0 || y < 0 || x >= gw as i64 || y >= gh as i64 {
                        continue;
                    }
                    let weight = (1.0 / (1.0 + d)) as f32;
                    let cell = &mut map.scent[li][y as usize * gw + x as usize];
                    for k in 0..SCENT_LEN {
                        cell[k] += weight * own[k];
                    }
                }
            }
        }
        map
    }

    /// The scent at an environment cell of a layer (nothing outside the tank).
    pub fn at(&self, layer: Layer3, ex: usize, ey: usize) -> [f32; SCENT_LEN] {
        if ex >= self.w || ey >= self.h {
            return [0.0; SCENT_LEN];
        }
        self.scent[layer as usize][ey * self.w + ex]
    }

    /// The animals in an environment cell of a layer.
    pub fn crowd_at(&self, layer: Layer3, ex: usize, ey: usize) -> f32 {
        if ex >= self.w || ey >= self.h {
            return 0.0;
        }
        self.crowd[layer as usize][ey * self.w + ex]
    }
}

/// The fine cell an animal at (x, y) is in, clamped into the tank.
pub(crate) fn fine_cell(w: &World, x: f32, y: f32) -> (usize, usize) {
    let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
    ((x.max(0.0) as usize).min(fw - 1), (y.max(0.0) as usize).min(fh - 1))
}

fn env_cell(w: &World, x: f32, y: f32) -> (usize, usize) {
    let (fx, fy) = fine_cell(w, x, y);
    (fx / FINE, fy / FINE)
}

/// What the fine cell (fx, fy) of a layer is for an animal. A free water cell is a surface
/// when rock or sand of its layer lies beside it (below first, then left, right, above), or a
/// side pane or the bottom; the water's surface is none. The back layer is water throughout.
pub fn where_is(w: &World, layer: Layer3, fx: usize, fy: usize) -> Spot {
    let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
    if fx >= fw || fy >= fh {
        return Spot::Outside;
    }
    let Some((cl, grid)) = cell_layer(w, layer) else { return Spot::Water };
    if grid.kind(fx / FINE, fy / FINE) != CellKind::Water {
        return Spot::Solid;
    }
    let occ = &w.corals.occ[cl as usize];
    // (an occupancy of another size, as some tests build, holds no coral here)
    if occ.w == fw && occ.h == fh && occ.get(fx, fy) != FREE {
        return Spot::Coral;
    }
    let near = [
        (fx as i64, fy as i64 + 1),
        (fx as i64 - 1, fy as i64),
        (fx as i64 + 1, fy as i64),
        (fx as i64, fy as i64 - 1),
    ];
    let mut glass = false;
    for (nx, ny) in near {
        if ny < 0 {
            continue; // the water's surface
        }
        if nx < 0 || nx >= fw as i64 || ny >= fh as i64 {
            glass = true;
            continue;
        }
        let (ex, ey) = (nx as usize / FINE, ny as usize / FINE);
        if grid.kind(ex, ey) != CellKind::Water {
            let slot = w.slot_base(cl) + grid.slot(ex, ey).expect("rock and sand have slots");
            return Spot::Surface { slot };
        }
    }
    if glass { Spot::Surface { slot: usize::MAX } } else { Spot::Water }
}

/// The rock's front face at fine cell (fx, fy) of the rock layer (format 9: every rock cell has
/// a drawn front face slot with its own film and light): `Surface` with the face slot of the
/// rock cell there where an animal can stand on it, that is where the rock layer's cell is
/// rock, the front layer's fine cell before it is water (front sand, rock or a coral there
/// covers the face) and no coral of the rock layer fills the fine cell; else `Solid`;
/// `Outside` beyond the tank. The rock is one round surface (owner, 2026-12-09): its top and
/// sides are the rock layer's outline (`where_is`), its front this face.
pub fn face_spot(w: &World, fx: usize, fy: usize) -> Spot {
    let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
    if fx >= fw || fy >= fh {
        return Spot::Outside;
    }
    let (ex, ey) = (fx / FINE, fy / FINE);
    if w.grid.kind(ex, ey) != CellKind::Rock || w.front.kind(ex, ey) != CellKind::Water {
        return Spot::Solid;
    }
    for layer in [Layer::Front, Layer::Rock] {
        let occ = &w.corals.occ[layer as usize];
        // (an occupancy of another size, as some tests build, holds no coral here)
        if occ.w == fw && occ.h == fh && occ.get(fx, fy) != FREE {
            return Spot::Solid;
        }
    }
    let back = w.grid.slot(ex, ey).expect("rock has a slot");
    match w.grid.face_of(back) {
        Some(face) => Spot::Surface { slot: w.slot_base(Layer::Rock) + face },
        None => Spot::Solid,
    }
}

/// What animal `a` stands on: the rock's face at its fine cell when it is on the face
/// (`face_spot`), else what its layer holds there (`where_is`). Motion, crawling, senses, eating
/// and the picture ask this of an animal's own place.
pub fn spot_of_animal(w: &World, a: &Animal) -> Spot {
    let (fx, fy) = fine_cell(w, a.x, a.y);
    if a.on_glass {
        // on the pane: its tile's glass slot; a closed tile cannot be stood on
        glass_slot(w, fx, fy).map_or(Spot::Solid, |slot| Spot::Surface { slot })
    } else if a.on_face {
        face_spot(w, fx, fy)
    } else {
        where_is(w, a.layer, fx, fy)
    }
}

/// What a fine cell is to an animal on the rock's face looking about it (signed
/// coordinates): a coral of either layer there is `Coral`; a standable face is `Surface` with
/// the face slot; the rock layer's water or outline is what `where_is` says (free to step to);
/// anything else (covered rock, sand) is `Solid`; beyond the tank `Outside`.
pub(crate) fn face_neighbour(w: &World, fx: i64, fy: i64) -> Spot {
    let (fw, fh) = ((w.grid.w * FINE) as i64, (w.grid.h * FINE) as i64);
    if fx < 0 || fy < 0 || fx >= fw || fy >= fh {
        return Spot::Outside;
    }
    let (x, y) = (fx as usize, fy as usize);
    for layer in [Layer::Rock, Layer::Front] {
        let occ = &w.corals.occ[layer as usize];
        if occ.w == fw as usize && occ.h == fh as usize && occ.get(x, y) != FREE {
            return Spot::Coral;
        }
    }
    match face_spot(w, x, y) {
        s @ Spot::Surface { .. } => s,
        _ => match where_is(w, Layer3::Rock, x, y) {
            s @ (Spot::Water | Spot::Surface { .. }) => s,
            _ => Spot::Solid,
        },
    }
}

/// The light on the rock's face at fine cell (fx, fy), µmol photons per m² per s: the light
/// the face's film grows by (`faces::FaceShares::on_face`); none where no face is lit.
fn face_par(w: &World, fx: usize, fy: usize) -> f64 {
    let Some(row) = w.light_profile.get(fy) else { return 0.0 };
    w.faces.on_face(fx, fy, row).map_or(0.0, |b| LightField::par(&b))
}

/// The film food on the rock's face at fine cell (fx, fy) (signed coordinates): the face
/// slot's, none where the face cannot be stood on.
fn face_food(w: &World, cache: &Cache, def: &AnimalDef, fx: i64, fy: i64) -> f64 {
    if fx < 0 || fy < 0 {
        return 0.0;
    }
    match face_spot(w, fx as usize, fy as usize) {
        Spot::Surface { slot } => film_food(w, cache, def, slot),
        _ => 0.0,
    }
}

/// The glass slot a forager in front of the front layer's fine cell (fx, fy) stands on: the
/// slot of the pane's tile there. `None` beyond the tank, where the front cell is not water or a
/// coral fills the fine cell (a tile with no open share is never stood on).
pub fn glass_slot(w: &World, fx: usize, fy: usize) -> Option<usize> {
    let (fw, fh) = (w.front.w * FINE, w.front.h * FINE);
    if fx >= fw || fy >= fh || w.front.kind(fx / FINE, fy / FINE) != CellKind::Water {
        return None;
    }
    let occ = &w.corals.occ[Layer::Front as usize];
    if occ.w == fw && occ.h == fh && occ.get(fx, fy) != FREE {
        return None;
    }
    Some(w.glass_base() + crate::glass::tile_of(fx / FINE, fy / FINE, w.front.w))
}

/// How light it is at a fine cell of the front layer's open water, as an animal reads it.
pub(crate) fn front_light(w: &World, fx: usize, fy: usize) -> f32 {
    log_scaled(par_at(w, Layer3::Front, fx, fy), 100.0)
}

/// Photosynthetically active light at a fine cell of a layer, µmol photons per m² per s: the
/// layer's light, or in the back layer the unshadowed light of the row.
fn par_at(w: &World, layer: Layer3, fx: usize, fy: usize) -> f64 {
    let fw = w.grid.w * FINE;
    let field = match layer {
        Layer3::Front => Some(&w.light_front),
        Layer3::Rock => Some(&w.light),
        Layer3::Back => None,
    };
    let bands = match field {
        Some(f) => f.cell.get(fy * fw + fx).copied(),
        None => w.light_profile.get(fy).copied(),
    };
    bands.map_or(0.0, |b| LightField::par(&b))
}

/// The open water's concentrations at an environment cell of a layer, mol per m³: the pool
/// with the corals' plume there (no plume in the back layer).
pub(crate) fn water_conc(w: &World, cache: &Cache, layer: Layer3, ex: usize, ey: usize) -> [f64; N_FIELDS] {
    let pool_m3 = cache.vol.pool_m3;
    let conc: [f64; N_FIELDS] = std::array::from_fn(|f| if pool_m3 > 0.0 { w.pool[f] / pool_m3 } else { 0.0 });
    match cell_layer(w, layer) {
        // (a plume's shape is checked when a tank is read, `World::check_shape`)
        Some((cl, _)) if !w.plume.is_empty() => crate::plume::over_pool(&conc, &w.plume.excess(cl, ex, ey, None)),
        _ => conc,
    }
}

/// Food in the open water a diet weighs, mol C per m³: particles and drifting cells.
fn water_food(w: &World, cache: &Cache, def: &AnimalDef, conc: &[f64; N_FIELDS]) -> f64 {
    let pool_m3 = cache.vol.pool_m3;
    let cells: f64 = if pool_m3 > 0.0 {
        w.reg.strains.iter().map(|s| drift_weight(&def.diet, s) * s.pool_c.max(0.0)).sum::<f64>() / pool_m3
    } else {
        0.0
    };
    particle_weight(&def.diet) * conc[Field::PomC as usize].max(0.0) + cells
}

/// Food in a slot's film a diet weighs, mol C per m³ of the slot's water: what it can reach
/// of the strains, and the pore water's particles.
fn film_food(w: &World, cache: &Cache, def: &AnimalDef, slot: usize) -> f64 {
    let (Some(&crowd), Some(&pore)) = (cache.vol.crowd_m3.get(slot), cache.vol.pore_water_m3.get(slot)) else {
        return 0.0;
    };
    let strains: f64 = reachable_c(w, cache, slot, &def.diet, !def.deposit)
        .iter()
        .map(|(i, c)| film_weight(&def.diet, &w.reg.strains[*i]) * c)
        .sum();
    let pom = w.pore.f[Field::PomC as usize].get(slot).copied().unwrap_or(0.0).max(0.0);
    let mut food = 0.0;
    if crowd > 0.0 {
        food += strains / crowd;
    }
    if pore > 0.0 {
        food += particle_weight(&def.diet) * pom / pore;
        if def.body.carrion > 0.0 && !w.animals.corpses.is_empty() {
            food += def.body.carrion * crate::animal::corpse::at_slot(w, slot).map(|(_, t)| t[0]).sum::<f64>() / pore;
        }
    }
    food
}

/// The food an animal tastes at a fine cell (signed coordinates; beyond the tank, nothing):
/// the open water's, and where a film is in reach (or the cell is rock or sand with a film),
/// that film's too.
fn food_at(w: &World, cache: &Cache, def: &AnimalDef, layer: Layer3, fx: i64, fy: i64) -> f64 {
    if fx < 0 || fy < 0 {
        return 0.0;
    }
    let (fx, fy) = (fx as usize, fy as usize);
    let water = |w: &World| {
        let conc = water_conc(w, cache, layer, fx / FINE, fy / FINE);
        water_food(w, cache, def, &conc)
    };
    match where_is(w, layer, fx, fy) {
        Spot::Water | Spot::Surface { slot: usize::MAX } => water(w),
        Spot::Surface { slot } => water(w) + film_food(w, cache, def, slot),
        Spot::Solid => match cell_layer(w, layer) {
            Some((cl, grid)) => {
                grid.slot(fx / FINE, fy / FINE).map_or(0.0, |s| film_food(w, cache, def, w.slot_base(cl) + s))
            }
            None => 0.0,
        },
        Spot::Coral | Spot::Outside => 0.0,
    }
}

/// What a swarm animal at fine cell (fx, fy) of `layer` (on the rock's face when `face`) senses
/// of the light (`SIN_LIGHT`), as its rule compares it with its `night_light` dial.
pub(crate) fn light_sense(w: &World, layer: Layer3, face: bool, fx: usize, fy: usize) -> f32 {
    log_scaled(if face { face_par(w, fx, fy) } else { par_at(w, layer, fx, fy) }, 100.0)
}

fn log_scaled(value: f64, reference: f64) -> f32 {
    (1.0 + value.max(0.0) / reference).ln() as f32
}

/// The highest a swarm animal senses itself above the surface below it, metres: the top of the
/// range of Tisbe's `rise_height` (design 2026-12-09, section 2).
pub const HEIGHT_CAP_M: f64 = 1.0;
/// How near, in fine cells, an animal that eats it must come for a swarm animal to sense it
/// (`SIN_PREDATOR`). Assumption (2026-12-09, owner's predator sense): two fine cells (6 mm),
/// a few body lengths of a copepod, the order at which copepods sense a predator's water
/// disturbance (Kiørboe et al. 2010, J. R. Soc. Interface 7:1591, read 2026-12-09, for the
/// escape itself); no distance for Tisbe was found. No species of the tank eats an animal yet,
/// so it changes nothing today.
pub const PREDATOR_REACH_FINE: f32 = 2.0;

/// The way away from the nearest animal within `PREDATOR_REACH_FINE` of `g` whose species eats
/// `g`'s species (`AnimalDef::eats_animals`), as a unit vector (x along the tank, y down, z
/// frontwards; straight up when it stands on the same spot); `None` with none near. It is
/// looked for in `g`'s layer and in the layers it could cross to (`depth_place`): one there
/// within reach in x and y counts as at the boundary, `PREDATOR_REACH_FINE` away in depth
/// (author's call, 2026-12-09: depth inside a layer is not simulated). Free when no species
/// eats it.
pub(crate) fn away_from_eater(w: &World, def: &AnimalDef, g: &Animal) -> Option<(f32, f32, f32)> {
    let eaters: Vec<u16> = w
        .animals
        .defs
        .iter()
        .enumerate()
        .filter(|(_, d)| d.eats_animals.iter().any(|n| n == &def.name))
        .map(|(i, _)| i as u16)
        .collect();
    if eaters.is_empty() {
        return None;
    }
    let (fx, fy) = fine_cell(w, g.x, g.y);
    let layer_of = |front: bool| match depth_place(w, g, fx, fy, front) {
        Some(Depth::Layer(l)) => Some(l),
        Some(Depth::Face) => Some(Layer3::Rock),
        _ => None,
    };
    let (before, behind) = (layer_of(true), layer_of(false));
    // its own place in depth: on the face it is the rock layer's front
    // (a crab in its shelter is out of sight)
    let out = |f: &&Forager| !f.crab.as_ref().is_some_and(|c| c.hidden) && !f.fish.as_ref().is_some_and(|c| c.hidden);
    let all = w.animals.list.iter().chain(w.animals.foragers.iter().filter(out).map(|f| &f.a));
    let near = all
        .filter(|a| a.id != g.id && eaters.contains(&a.species))
        .filter_map(|a| {
            let dz = if a.layer == g.layer && a.on_face == g.on_face {
                0.0
            } else if Some(a.layer) == before {
                PREDATOR_REACH_FINE
            } else if Some(a.layer) == behind {
                -PREDATOR_REACH_FINE
            } else {
                return None;
            };
            Some((a.x - g.x, a.y - g.y, dz))
        })
        .map(|(dx, dy, dz)| (dx * dx + dy * dy, dx, dy, dz))
        .filter(|(d2, ..)| *d2 <= PREDATOR_REACH_FINE * PREDATOR_REACH_FINE)
        .min_by(|a, b| (a.0 + a.3 * a.3).total_cmp(&(b.0 + b.3 * b.3)))?;
    let (d2, dx, dy, dz) = near;
    let d = (d2 + dz * dz).sqrt();
    if d == 0.0 {
        return Some((0.0, -1.0, 0.0));
    }
    Some((-dx / d, -dy / d, -dz / d))
}

/// The place in depth at fine cell (fx, fy) an animal `g` could cross to frontwards (`front`) or
/// backwards (owner, 2026-12-09: every animal that moves senses depth): from the rock layer or
/// the face, the front layer's water or surface there; from the front layer, the rock layer's
/// water or surface there, else the rock's standable face behind it; from the back layer (an old
/// tank), the rock layer's. Before the front layer the pane where its tile is open, for a
/// species that walks the glass (owner, 2026-12-11), and from the pane the front layer's water
/// or surface behind it. Nothing behind the rock layer: the back layer is closed to animals
/// (design 2026-12-09, depth crossing).
pub(crate) fn depth_place(w: &World, g: &Animal, fx: usize, fy: usize, front: bool) -> Option<Depth> {
    let open = |l: Layer3| matches!(where_is(w, l, fx, fy), Spot::Water | Spot::Surface { .. });
    if g.on_glass {
        return (!front && open(Layer3::Front)).then_some(Depth::Layer(Layer3::Front));
    }
    let walks_glass = || w.animals.defs.get(g.species as usize).is_some_and(|d| d.walks_glass());
    match (g.on_face, g.layer, front) {
        (false, Layer3::Front, true) => (walks_glass() && glass_slot(w, fx, fy).is_some()).then_some(Depth::Glass),
        (true, _, true) | (false, Layer3::Rock, true) => open(Layer3::Front).then_some(Depth::Layer(Layer3::Front)),
        (false, Layer3::Front, false) if open(Layer3::Rock) => Some(Depth::Layer(Layer3::Rock)),
        (false, Layer3::Front, false) => {
            matches!(face_spot(w, fx, fy), Spot::Surface { .. }).then_some(Depth::Face)
        }
        (false, Layer3::Back, true) => open(Layer3::Rock).then_some(Depth::Layer(Layer3::Rock)),
        _ => None,
    }
}

/// The salt of an animal's turn of its own (`SIN_TURN`).
const TURN_SALT: u64 = 0xA41B_0010;
/// The salt of an animal's draw of its own (`SIN_CHANCE`), held for a window offset by its id.
const CHANCE_SALT: u64 = 0xA41B_0012;
/// Steps an animal's own draw (`SIN_CHANCE`) holds: a minute, so that a choice made on it lasts
/// long enough to be carried out (an amphipod's way back down to a surface; review of plan 3b).
pub(crate) const CHANCE_WINDOW_STEPS: u64 = 6;

/// The way away from the coral among an animal's four neighbours, in the order down, left,
/// right, up: the negated sum of their offsets, as a unit vector (x along the tank, y down);
/// straight up when they cancel, (0, 0) without coral; and when no neighbour that way is free
/// (`free`: water or a surface), toward the first free neighbour, up, left, right, down.
pub(crate) fn away_from_coral(coral: [bool; 4], free: [bool; 4]) -> (f32, f32) {
    const OFFSETS: [(f32, f32); 4] = [(0.0, 1.0), (-1.0, 0.0), (1.0, 0.0), (0.0, -1.0)];
    if !coral.iter().any(|&c| c) {
        return (0.0, 0.0);
    }
    let (mut x, mut y) = (0.0f32, 0.0f32);
    for (&(dx, dy), &c) in OFFSETS.iter().zip(&coral) {
        if c {
            x -= dx;
            y -= dy;
        }
    }
    let len = (x * x + y * y).sqrt();
    let away = if len == 0.0 { (0.0, -1.0) } else { (x / len, y / len) };
    // the neighbours it leads toward (down, left, right, up); if none of them is free, the first
    // free neighbour, up first (a jump into a wall would be repeated every step)
    let toward = [away.1 > 1e-6, away.0 < -1e-6, away.0 > 1e-6, away.1 < -1e-6];
    if toward.iter().zip(&free).any(|(&t, &f)| t && f) {
        return away;
    }
    [3, 1, 2, 0].iter().find(|&&k| free[k]).map_or(away, |&k| OFFSETS[k])
}

/// What an animal senses for its species' rule (design 2026-12-08, section 2): only the senses
/// the rule reads; every other entry is 0. Tisbe reads the light at its cell, the food where it
/// stands, whether it stands on a surface, whether a coral is beside it and which way is away
/// from it, its reserve as a share of the most it holds, its heading, a turn of its own drawn
/// from its id and the step, its height above the rock, sand or coral below it (design
/// 2026-12-09), an animal that eats it, and along the depth axis the food and light of the
/// places it could cross to (design 2026-12-09, depth crossing).
pub(crate) fn sense_rule(w: &World, cache: &Cache, def: &AnimalDef, g: &Animal) -> [f32; S_IN] {
    let mut x = [0.0f32; S_IN];
    match def.rule {
        None | Some(Rule::Trochus | Rule::Aiptasia | Rule::Crab | Rule::Gramma | Rule::Berghia) => {}
        Some(Rule::Tisbe | Rule::Capitella | Rule::Amphipod) => {
            let (fx, fy) = fine_cell(w, g.x, g.y);
            let (sx, sy) = (fx as i64, fy as i64);
            // (on the rock's face: the face's light and film, and its neighbours by the face's rule;
            // on the pane: the glass's light and film, its neighbours the front layer's)
            let face = g.on_face;
            let glass = g.on_glass;
            x[SIN_LIGHT] = log_scaled(
                if glass {
                    forager_light(w, Depth::Glass, sx, sy)
                } else if face {
                    face_par(w, fx, fy)
                } else {
                    par_at(w, g.layer, fx, fy)
                },
                100.0,
            );
            let food = |dx: i64, dy: i64| {
                let c = if glass {
                    forager_food(w, cache, def, Depth::Glass, sx + dx, sy + dy)
                } else if face {
                    face_food(w, cache, def, sx + dx, sy + dy)
                } else {
                    food_at(w, cache, def, g.layer, sx + dx, sy + dy)
                };
                log_scaled(c, 0.05)
            };
            x[SIN_FOOD_HERE] = food(0, 0);
            let spot_of = |dx: i64, dy: i64| {
                let (nx, ny) = (sx + dx, sy + dy);
                if face {
                    face_neighbour(w, nx, ny)
                } else if nx < 0 || ny < 0 {
                    Spot::Outside
                } else {
                    where_is(w, g.layer, nx as usize, ny as usize)
                }
            };
            // (a bare side pane, `usize::MAX`, has nothing to eat and no hiding place: an animal on it goes on down
            // as from open water, to the sand or rock at its foot)
            x[SIN_TOUCH_SOLID] =
                matches!(spot_of_animal(w, g), Spot::Surface { slot } if slot != usize::MAX) as u8 as f32;
            let coral = [(0, 1), (-1, 0), (1, 0), (0, -1)].map(|(dx, dy)| spot_of(dx, dy) == Spot::Coral);
            let diag_coral = [(-1, -1), (1, -1), (-1, 1), (1, 1), (0, 0)]
                .iter()
                .any(|&(dx, dy)| spot_of(dx, dy) == Spot::Coral);
            x[SIN_TOUCH_CORAL] = (coral.iter().any(|&c| c) || diag_coral) as u8 as f32;
            let free = [(0, 1), (-1, 0), (1, 0), (0, -1)]
                .map(|(dx, dy)| matches!(spot_of(dx, dy), Spot::Water | Spot::Surface { .. }));
            let (mut cx, mut cy) = away_from_coral(coral, free);
            if !coral.iter().any(|&c| c) && diag_coral {
                let (mut ax, mut ay) = (0.0f32, 0.0f32);
                for &(dx, dy) in &[(-1i64, -1i64), (1, -1), (-1, 1), (1, 1)] {
                    if spot_of(dx, dy) == Spot::Coral {
                        ax -= dx as f32;
                        ay -= dy as f32;
                    }
                }
                let len = (ax * ax + ay * ay).sqrt();
                if len > 0.0 {
                    (cx, cy) = (ax / len, ay / len);
                }
            }
            (x[SIN_CORAL_X], x[SIN_CORAL_Y]) = (cx, cy);
            x[SIN_HEADING] = g.heading;
            x[SIN_TURN] = (2.0 * crate::rng::unit(crate::rng::hash64(TURN_SALT, g.id, w.step, 0)) - 1.0) as f32;
            let window = (w.step + g.id) / CHANCE_WINDOW_STEPS;
            x[SIN_CHANCE] = crate::rng::unit(crate::rng::hash64(CHANCE_SALT, g.id, window, 0)) as f32;
            // down its column to the first rock, sand or coral, or the tank's floor; on the face,
            // down the face to its first fine cell that cannot be stood on
            let most = (HEIGHT_CAP_M / FINE_M) as usize;
            let below = (1..=most)
                .find(|&k| {
                    if face {
                        !matches!(face_spot(w, fx, fy + k), Spot::Surface { .. })
                    } else {
                        !matches!(spot_of(0, k as i64), Spot::Water | Spot::Surface { .. })
                    }
                })
                .map_or(most, |k| k - 1);
            x[SIN_HEIGHT] = (below as f64 * FINE_M).min(HEIGHT_CAP_M) as f32;
            let room = g.c * def.body.reserve_max;
            x[SIN_RESERVE] = if room > 0.0 { (g.reserve / room).clamp(0.0, 1.0) as f32 } else { 0.0 };
            if let Some((ax, ay, az)) = away_from_eater(w, def, g) {
                (x[SIN_PREDATOR], x[SIN_PREDATOR_X], x[SIN_PREDATOR_Y], x[SIN_PREDATOR_Z]) = (1.0, ax, ay, az);
            }
            // the depth axis: the place it could cross to frontwards and backwards
            x[SIN_ON_GLASS] = glass as u8 as f32;
            let here_at = if glass {
                Depth::Glass
            } else if face {
                Depth::Face
            } else {
                Depth::Layer(g.layer)
            };
            let here = log_scaled(forager_food(w, cache, def, here_at, sx, sy), 0.05);
            for (front, taste, light) in [(true, SIN_TASTE_FRONT, SIN_LIGHT_FRONT), (false, SIN_TASTE_BACK, SIN_LIGHT_BACK)] {
                if let Some(at) = depth_place(w, g, fx, fy, front) {
                    x[taste] = log_scaled(forager_food(w, cache, def, at, sx, sy), 0.05) - here;
                    x[light] = log_scaled(forager_light(w, at, sx, sy), 100.0);
                }
            }
        }
    }
    for v in &mut x {
        if !v.is_finite() {
            *v = 0.0;
        }
    }
    x[SIN_ONE] = 1.0;
    x
}

/// Where an animal is in depth for its senses: a layer, the glass before the front layer (a
/// forager's), or the rock's face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Depth {
    Layer(Layer3),
    Glass,
    /// The rock's front face (`Animal::on_face`).
    Face,
}

/// The food a forager tastes at a fine cell of a place in depth (signed coordinates): on the
/// glass the film of the tile there (none where it cannot stand); elsewhere as `food_at`.
fn forager_food(w: &World, cache: &Cache, def: &AnimalDef, at: Depth, fx: i64, fy: i64) -> f64 {
    match at {
        Depth::Layer(layer) => food_at(w, cache, def, layer, fx, fy),
        Depth::Glass if fx >= 0 && fy >= 0 => {
            glass_slot(w, fx as usize, fy as usize).map_or(0.0, |slot| film_food(w, cache, def, slot))
        }
        Depth::Glass => 0.0,
        Depth::Face => face_food(w, cache, def, fx, fy),
    }
}

/// The light a forager meets at a fine cell (signed): its layer's, or on the glass the front
/// layer's times the share an open vertical face receives (`faces::vertical_share`), as the
/// glass's film is lit.
fn forager_light(w: &World, at: Depth, fx: i64, fy: i64) -> f64 {
    let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
    if fx < 0 || fy < 0 || fx as usize >= fw || fy as usize >= fh {
        return 0.0;
    }
    let (fx, fy) = (fx as usize, fy as usize);
    match at {
        Depth::Layer(layer) => par_at(w, layer, fx, fy),
        Depth::Face => face_par(w, fx, fy),
        Depth::Glass => {
            par_at(w, Layer3::Front, fx, fy) * crate::faces::vertical_share(w.params.light.scatter)
        }
    }
}

/// What a forager senses: the shared animal fields its rule reads, plus glass, blocked, surface
/// and moon state. On the glass it tastes the glass's film, breathes and smells the front layer's
/// water behind it and meets no current. Every entry is finite.
pub(crate) fn sense_forager(w: &World, cache: &Cache, def: &AnimalDef, f: &Forager) -> [f32; S_IN] {
    use crate::animal::body::{o2_stress, tan_stress};
    let a = &f.a;
    let mut x = [0.0f32; S_IN];
    let (fx, fy) = fine_cell(w, a.x, a.y);
    let (ex, ey) = (fx / FINE, fy / FINE);
    let (sx, sy) = (fx as i64, fy as i64);
    // (on the glass or the rock's face the water about it is the front layer's)
    let layer = if f.a.on_glass || a.on_face { Layer3::Front } else { a.layer };
    let at = if f.a.on_glass {
        Depth::Glass
    } else if a.on_face {
        Depth::Face
    } else {
        Depth::Layer(a.layer)
    };
    let (hx, hy) = (a.heading.cos(), a.heading.sin());
    x[SIN_LIGHT] = log_scaled(forager_light(w, at, sx, sy), 100.0);
    let (ax, ay) = (sx + hx.round() as i64, sy + hy.round() as i64);
    x[SIN_LIGHT_AHEAD] = log_scaled(forager_light(w, at, ax, ay), 100.0);
    let taste = |at: Depth, dx: i64, dy: i64| log_scaled(forager_food(w, cache, def, at, sx + dx, sy + dy), 0.05);
    let here = taste(at, 0, 0);
    x[SIN_FOOD_HERE] = here;
    x[SIN_TASTE_UP] = taste(at, 0, -1) - here;
    x[SIN_TASTE_RIGHT] = taste(at, 1, 0) - here;
    x[SIN_TASTE_DOWN] = taste(at, 0, 1) - here;
    x[SIN_TASTE_LEFT] = taste(at, -1, 0) - here;
    let (front, back) = match at {
        Depth::Glass => (None, Some(Depth::Layer(Layer3::Front))),
        Depth::Layer(Layer3::Front) => {
            let behind = if w.grid.kind(ex, ey) == CellKind::Rock {
                Depth::Face
            } else {
                Depth::Layer(Layer3::Rock)
            };
            (Some(Depth::Glass), Some(behind))
        }
        Depth::Layer(Layer3::Rock) | Depth::Face => (Some(Depth::Layer(Layer3::Front)), None),
        Depth::Layer(Layer3::Back) => (Some(Depth::Layer(Layer3::Rock)), None),
    };
    x[SIN_TASTE_FRONT] = front.map_or(0.0, |d| taste(d, 0, 0) - here);
    x[SIN_TASTE_BACK] = back.map_or(0.0, |d| taste(d, 0, 0) - here);
    x[SIN_TOUCH_SOLID] = match at {
        Depth::Glass => glass_slot(w, fx, fy).is_some(),
        Depth::Layer(_) | Depth::Face => matches!(spot_of_animal(w, a), Spot::Surface { .. }),
    } as u8 as f32;
    x[SIN_ON_GLASS] = f.a.on_glass as u8 as f32;
    let spot_of = |dx: i64, dy: i64| {
        let (nx, ny) = (sx + dx, sy + dy);
        if at == Depth::Face {
            face_neighbour(w, nx, ny)
        } else if nx < 0 || ny < 0 {
            Spot::Outside
        } else {
            where_is(w, layer, nx as usize, ny as usize)
        }
    };
    x[SIN_TOUCH_CORAL] =
        [(0, 1), (-1, 0), (1, 0), (0, -1)].iter().any(|&(dx, dy)| spot_of(dx, dy) == Spot::Coral) as u8 as f32;
    if !f.a.on_glass {
        let v = current_of(w, layer, ex, ey);
        let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        x[SIN_CURRENT] = log_scaled(speed as f64, 0.01);
        if speed > 0.0 {
            (x[SIN_CURRENT_X], x[SIN_CURRENT_Y]) = (v[0] / speed, v[1] / speed);
        }
    }
    let room = a.c * def.body.reserve_max;
    x[SIN_RESERVE] = if room > 0.0 { (a.reserve / room).clamp(0.0, 1.0) as f32 } else { 0.0 };
    x[SIN_HARM] = a.harm;
    let conc = water_conc(w, cache, layer, ex, ey);
    x[SIN_O2_STRESS] = o2_stress(def, conc[Field::O2 as usize]) as f32;
    x[SIN_TAN_STRESS] = tan_stress(def, conc[Field::Tan as usize]) as f32;
    x[SIN_SINCE_MEAL] = (1.0 + a.since_meal_s.max(0.0) / 3600.0).ln() as f32;
    x[SIN_STAGE] = a.stage as f32;
    (x[SIN_HEADING_X], x[SIN_HEADING_Y]) = (hx, hy);
    x[SIN_BLOCKED] = f.blocked as u8 as f32;
    x[SIN_DEPTH] = match at {
        Depth::Glass => 1.0,
        Depth::Layer(Layer3::Front) => 0.5,
        Depth::Layer(_) | Depth::Face => 0.0,
    };
    x[SIN_AT_WATER_SURFACE] = (fy == 0) as u8 as f32;
    x[SIN_MOON_LIT] = crate::light::moon_lit(w.clock.unix_s(w.step)) as f32;
    for v in &mut x {
        if !v.is_finite() {
            *v = 0.0;
        }
    }
    x[SIN_ONE] = 1.0;
    x
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::animal::tests::animal;

    /// A water fine cell of the rock layer with rock right below it and no coral in it or
    /// beside it, and its rock's slot.
    pub(crate) fn above_rock(w: &World) -> ((usize, usize), usize) {
        let g = &w.grid;
        let clear = |fx: usize, fy: usize| {
            (fx - 2..=fx + 2).all(|x| (fy - 2..=fy).all(|y| where_is(w, Layer3::Rock, x, y) != Spot::Coral))
        };
        for ey in 1..g.h - 1 {
            for ex in 2..g.w - 2 {
                if g.kind(ex, ey) == CellKind::Water
                    && g.kind(ex, ey + 1) == CellKind::Rock
                    && clear(ex * FINE, ey * FINE + 1)
                {
                    return ((ex * FINE, ey * FINE + 1), g.slot(ex, ey + 1).unwrap());
                }
            }
        }
        panic!("no rock top in the small world")
    }

    /// A water fine cell of the rock layer with open water for `room` environment cells all round.
    pub(crate) fn open_water(w: &World, room: usize) -> (usize, usize) {
        let g = &w.grid;
        for ey in room + 1..g.h - room - 1 {
            for ex in room + 1..g.w - room - 1 {
                let free = (ey - room..=ey + room).all(|y| {
                    (ex - room..=ex + room)
                        .all(|x| g.kind(x, y) == CellKind::Water && w.front.kind(x, y) == CellKind::Water)
                });
                if free {
                    return (ex * FINE, ey * FINE);
                }
            }
        }
        panic!("no open water in the small world")
    }

    #[test]
    fn where_is_tells_water_surface_rock_and_beyond() {
        let w = crate::testutil::small_world(3);
        let ((fx, fy), slot) = above_rock(&w);
        assert_eq!(where_is(&w, Layer3::Rock, fx, fy), Spot::Surface { slot });
        assert_eq!(where_is(&w, Layer3::Rock, fx, fy + 1), Spot::Solid);
        assert_eq!(where_is(&w, Layer3::Back, fx, fy + 1), Spot::Water, "the back layer has no rock");
        let (ox, oy) = open_water(&w, 2);
        assert_eq!(where_is(&w, Layer3::Rock, ox, oy), Spot::Water);
        let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
        assert_eq!(where_is(&w, Layer3::Rock, fw, 5), Spot::Outside);
        assert_eq!(where_is(&w, Layer3::Rock, 5, fh), Spot::Outside);
        // the side pane is a surface without a film; the water's surface is not, and the back
        // layer has nothing to stand on
        assert_eq!(where_is(&w, Layer3::Front, 0, 10), Spot::Surface { slot: usize::MAX });
        assert_eq!(where_is(&w, Layer3::Front, 10, 0), Spot::Water);
        assert_eq!(where_is(&w, Layer3::Back, 0, 10), Spot::Water);
        // a front-layer slot is numbered after the slice's
        let fb = (0..w.front.h).rev().find_map(|ey| {
            (2..w.front.w - 2)
                .find(|&ex| w.front.kind(ex, ey) == CellKind::Water && w.front.kind(ex, ey + 1) != CellKind::Water)
                .map(|ex| (ex, ey))
        });
        let (ex, ey) = fb.expect("water above the front bed");
        let want = w.slot_base(crate::config::Layer::Front) + w.front.slot(ex, ey + 1).unwrap();
        assert_eq!(where_is(&w, Layer3::Front, ex * FINE, ey * FINE + 1), Spot::Surface { slot: want });
    }

    /// A rock cell of the rock layer with water in the front layer before it, away from the
    /// side panes: its fine cell's top left and its face slot.
    pub(crate) fn open_face(w: &World) -> ((usize, usize), usize) {
        let g = &w.grid;
        for ey in 0..g.h {
            for ex in 2..g.w - 2 {
                if g.kind(ex, ey) == CellKind::Rock && w.front.kind(ex, ey) == CellKind::Water {
                    let face = g.face_of(g.slot(ex, ey).unwrap()).unwrap();
                    return ((ex * FINE, ey * FINE), w.slot_base(Layer::Rock) + face);
                }
            }
        }
        panic!("no open rock face in the world")
    }

    #[test]
    fn a_rock_cell_with_water_in_front_has_a_face_to_stand_on() {
        let w = crate::testutil::small_world(3);
        let ((fx, fy), face) = open_face(&w);
        assert_eq!(face_spot(&w, fx, fy), Spot::Surface { slot: face });
        assert_eq!(face_spot(&w, fx + 1, fy + 1), Spot::Surface { slot: face }, "every fine cell of the rock cell");
        let back = w.grid.slot(fx / FINE, fy / FINE).unwrap();
        assert_ne!(face, back, "the face, not the back");
        // water and beyond the tank have no face
        let (ox, oy) = open_water(&w, 2);
        assert_eq!(face_spot(&w, ox, oy), Spot::Solid);
        assert_eq!(face_spot(&w, w.grid.w * FINE, 0), Spot::Outside);
    }

    #[test]
    fn sand_or_coral_in_front_covers_the_face() {
        let mut w = crate::testutil::small_world(3);
        let ((fx, fy), _) = open_face(&w);
        let (gw, gh) = (w.front.w, w.front.h);
        let mut kinds: Vec<CellKind> = (0..gw * gh).map(|i| w.front.kind(i % gw, i / gw)).collect();
        kinds[(fy / FINE) * gw + fx / FINE] = CellKind::Sand;
        w.front = crate::grid::Grid::new(gw, gh, kinds);
        assert_eq!(face_spot(&w, fx, fy), Spot::Solid, "front sand covers it");
        let w = crate::testutil::coral_world(3);
        let k = &w.corals.colonies[0].cells[0];
        assert_eq!(face_spot(&w, k.x as usize, k.y as usize), Spot::Solid, "a coral of the rock layer fills it");
    }

    #[test]
    fn an_animal_on_the_face_stands_on_the_face_slot() {
        let w = crate::testutil::small_world(3);
        let ((fx, fy), face) = open_face(&w);
        let mut a = animal(0, fx as f32 + 0.5, fy as f32 + 0.5);
        a.on_face = true;
        assert_eq!(spot_of_animal(&w, &a), Spot::Surface { slot: face });
    }

    #[test]
    fn an_animal_off_the_face_is_where_it_was() {
        let w = crate::testutil::small_world(3);
        let ((fx, fy), _) = above_rock(&w);
        let a = animal(0, fx as f32 + 0.5, fy as f32 + 0.5);
        assert!(!a.on_face);
        assert_eq!(spot_of_animal(&w, &a), where_is(&w, a.layer, fx, fy));
    }

    #[test]
    fn a_cell_a_coral_fills_is_coral() {
        let w = crate::testutil::coral_world(3);
        let k = &w.corals.colonies[0].cells[0];
        assert_eq!(where_is(&w, Layer3::Rock, k.x as usize, k.y as usize), Spot::Coral);
    }

    #[test]
    fn scent_is_stronger_near_more_animals() {
        let w = crate::testutil::small_world(3);
        let (fx, fy) = open_water(&w, 4);
        let at = |n: u64| {
            let mut a = w.animals.clone();
            a.list = (0..n).map(|i| animal(i, fx as f32 + 0.5, fy as f32 + 0.5)).collect();
            ScentMap::build(&a, &w)
        };
        let norm = |s: [f32; SCENT_LEN]| s.iter().map(|v| v * v).sum::<f32>().sqrt();
        let (ex, ey) = (fx / FINE, fy / FINE);
        let (few, many) = (at(4), at(100));
        let near: f32 = (0..3).map(|dx| norm(many.at(Layer3::Rock, ex + dx - 1, ey))).fold(0.0, f32::max);
        assert!(near > 2.0 * (0..3).map(|dx| norm(few.at(Layer3::Rock, ex + dx - 1, ey))).fold(0.0, f32::max));
        assert!(norm(many.at(Layer3::Rock, ex + 4, ey + 4)) < near, "weaker further away");
        assert_eq!(norm(many.at(Layer3::Front, ex, ey)), 0.0, "scent stays in its layer");
        assert_eq!(many.crowd_at(Layer3::Rock, ex, ey), 100.0);
        assert_eq!(many.at(Layer3::Rock, 10_000, 3), [0.0; SCENT_LEN]);
    }

    #[test]
    fn stepping_cost_is_linear_in_animals() {
        let w = crate::testutil::small_world(3);
        let (fx, fy) = open_water(&w, 1);
        let mut a = w.animals.clone();
        a.list = (0..37).map(|i| animal(i, fx as f32 + (i % 3) as f32, fy as f32)).collect();
        VISITS.with(|v| v.set(0));
        ScentMap::build(&a, &w);
        assert_eq!(VISITS.with(|v| v.get()), 37);
    }

    /// The senses of copepod `a` in world `w`.
    fn tisbe_senses(w: &World, a: &Animal) -> [f32; S_IN] {
        let cache = w.build_cache();
        sense_rule(w, &cache, &w.animals.defs[0], a)
    }

    /// `w` with no films anywhere and the particles of the slots' water `pom` at `slot` only.
    fn food_only_at(mut w: World, slot: usize, pom: f64) -> World {
        for s in &mut w.reg.strains {
            s.pore_c.iter_mut().for_each(|c| *c = 0.0);
        }
        let f = &mut w.pore.f[crate::fields::Field::PomC as usize];
        f.iter_mut().for_each(|c| *c = 0.0);
        f[slot] = pom;
        w.pool[crate::fields::Field::PomC as usize] = 0.0;
        w.reg.strains.iter_mut().for_each(|s| s.pool_c = 0.0);
        w
    }

    #[test]
    fn on_the_face_it_senses_the_face_film_not_the_back() {
        let w = crate::testutil::small_world_with_copepods(3);
        let ((fx, fy), face) = open_face(&w);
        let back = w.grid.slot(fx / FINE, fy / FINE).unwrap();
        let mut a = animal(1, fx as f32 + 0.5, fy as f32 + 0.5);
        (a.on_face, a.on_surface) = (true, true);
        let at_face = tisbe_senses(&food_only_at(w.clone(), face, 1e-4), &a)[SIN_FOOD_HERE];
        let at_back = tisbe_senses(&food_only_at(w.clone(), back, 1e-4), &a)[SIN_FOOD_HERE];
        assert!(at_face > 0.0, "the face's film is tasted");
        assert_eq!(at_back, 0.0, "the back's is not");
    }

    /// Depth: in the front water before the rock's face, it tastes the face's film behind it.
    #[test]
    fn in_front_of_the_face_it_tastes_the_face_behind() {
        let w = crate::testutil::small_world_with_copepods(3);
        let ((fx, fy), face) = open_face(&w);
        let mut a = animal(1, fx as f32 + 0.5, fy as f32 + 0.5);
        a.layer = Layer3::Front;
        assert_eq!(depth_place(&w, &a, fx, fy, false), Some(Depth::Face));
        let x = tisbe_senses(&food_only_at(w.clone(), face, 1e-4), &a);
        assert!(x[SIN_TASTE_BACK] > 0.0, "the face's film behind it");
        // before it the pane where its tile is open: Tisbe walks the glass (owner, 2026-12-11)
        let pane = glass_slot(&w, fx, fy).map(|_| Depth::Glass);
        assert_eq!(depth_place(&w, &a, fx, fy, true), pane);
        assert_eq!(x[SIN_TASTE_FRONT], 0.0, "no film on the pane there");
        assert!(x[SIN_LIGHT_BACK] > 0.0 && (x[SIN_LIGHT_FRONT] > 0.0) == pane.is_some());
    }

    /// Depth: from the rock layer the front layer is sensed, the back layer is closed.
    #[test]
    fn from_the_rock_layer_it_senses_the_front_not_the_back() {
        let w = crate::testutil::small_world_with_copepods(3);
        let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
        let (x, y, front) = (0..fw * fh)
            .map(|i| (i % fw, i / fw))
            .find_map(|(x, y)| match (where_is(&w, Layer3::Rock, x, y), where_is(&w, Layer3::Front, x, y)) {
                (Spot::Surface { slot: r }, Spot::Surface { slot: f }) if r != usize::MAX && f != usize::MAX && r != f => {
                    Some((x, y, f))
                }
                _ => None,
            })
            .expect("a surface both layers share");
        let a = animal(1, x as f32 + 0.5, y as f32 + 0.5);
        assert_eq!(depth_place(&w, &a, x, y, true), Some(Depth::Layer(Layer3::Front)));
        assert_eq!(depth_place(&w, &a, x, y, false), None, "the back layer is closed");
        let s = tisbe_senses(&food_only_at(w.clone(), front, 1e-4), &a);
        assert!(s[SIN_TASTE_FRONT] > 0.0, "the front sand's film before it");
        assert_eq!((s[SIN_TASTE_BACK], s[SIN_LIGHT_BACK]), (0.0, 0.0));
    }

    #[test]
    fn on_the_face_it_feels_the_face_light() {
        let w = crate::testutil::small_world_with_copepods(3);
        let ((fx, fy), _) = open_face(&w);
        let mut a = animal(1, fx as f32 + 0.5, fy as f32 + 0.5);
        (a.on_face, a.on_surface) = (true, true);
        let lit = w.faces.on_face(fx, fy, &w.light_profile[fy]).expect("the face is lit");
        let want = log_scaled(LightField::par(&lit), 100.0);
        assert!(want > 0.0);
        assert_eq!(tisbe_senses(&w, &a)[SIN_LIGHT], want);
    }

    #[test]
    fn a_coral_beside_the_face_is_felt() {
        let w = crate::testutil::coral_world(3);
        let occ = &w.corals.occ[Layer::Rock as usize];
        // a standable face fine cell with a coral of the rock layer beside it
        let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
        let near = (1..fh - 1)
            .flat_map(|y| (1..fw - 1).map(move |x| (x, y)))
            .find(|&(x, y)| {
                matches!(face_spot(&w, x, y), Spot::Surface { .. })
                    && [(0i64, 1i64), (-1, 0), (1, 0), (0, -1)]
                        .iter()
                        .any(|&(dx, dy)| occ.get((x as i64 + dx) as usize, (y as i64 + dy) as usize) != FREE)
            })
            .expect("a face beside a coral");
        let mut a = animal(1, near.0 as f32 + 0.5, near.1 as f32 + 0.5);
        (a.on_face, a.on_surface) = (true, true);
        let def = crate::animal::species::built_in_animals()[0].clone();
        let cache = w.build_cache();
        assert_eq!(sense_rule(&w, &cache, &def, &a)[SIN_TOUCH_CORAL], 1.0);
    }

    #[test]
    fn tisbe_senses_its_heading_and_a_turn_of_its_own() {
        let mut w = crate::testutil::small_world_with_copepods(3);
        let ((fx, fy), _) = above_rock(&w);
        let (x, y) = (fx as f32 + 0.5, fy as f32 + 0.5);
        let mut a = animal(7, x, y);
        a.heading = 1.25;
        let b = animal(8, x, y);
        let (sa, sb) = (tisbe_senses(&w, &a), tisbe_senses(&w, &b));
        assert_eq!(sa[SIN_HEADING], 1.25);
        assert!((-1.0..=1.0).contains(&sa[SIN_TURN]) && (-1.0..=1.0).contains(&sb[SIN_TURN]));
        assert_ne!(sa[SIN_TURN], sb[SIN_TURN], "each its own turn");
        assert_eq!(tisbe_senses(&w, &a)[SIN_TURN], sa[SIN_TURN], "the same animal and step, the same turn");
        w.step += 1;
        assert_ne!(tisbe_senses(&w, &a)[SIN_TURN], sa[SIN_TURN], "another step, another turn");
    }

    #[test]
    fn the_chance_sense_is_its_own_per_animal_and_window() {
        let mut w = crate::testutil::small_world_with_copepods(3);
        let ((fx, fy), _) = above_rock(&w);
        let (x, y) = (fx as f32 + 0.5, fy as f32 + 0.5);
        let (a, b) = (animal(7, x, y), animal(8, x, y));
        // the first step of animal 7's window
        w.step = 10 * CHANCE_WINDOW_STEPS - 7;
        let (ca, cb) = (tisbe_senses(&w, &a)[SIN_CHANCE], tisbe_senses(&w, &b)[SIN_CHANCE]);
        w.step += CHANCE_WINDOW_STEPS - 1;
        let held = tisbe_senses(&w, &a)[SIN_CHANCE];
        w.step += 1;
        let next = tisbe_senses(&w, &a)[SIN_CHANCE];
        for c in [ca, cb, next] {
            assert!((0.0..1.0).contains(&c), "{c}");
        }
        assert_eq!(ca, held, "it holds through the window");
        assert!(ca != cb && ca != next, "{ca} {cb} {next}");
        assert!(ca != tisbe_senses(&w, &a)[SIN_TURN].abs(), "not the turn's draw");
    }

    #[test]
    fn tisbe_senses_its_height_above_the_surface_below() {
        let w = crate::testutil::small_world_with_copepods(3);
        let ((fx, fy), _) = above_rock(&w);
        let at = |k: usize| tisbe_senses(&w, &animal(1, fx as f32 + 0.5, (fy - k) as f32 + 0.5))[SIN_HEIGHT];
        assert_eq!(at(0), 0.0, "right on the rock");
        let k = (1..fy).take_while(|&k| where_is(&w, Layer3::Rock, fx, fy - k) != Spot::Solid).last().unwrap().min(5);
        assert!((at(k) as f64 - k as f64 * FINE_M).abs() < 1e-6, "{} at {k} cells", at(k));
        // no solid within reach below: the cap
        let open = |w: &World| {
            (0..w.grid.w * FINE).find(|&x| (0..w.grid.h * FINE).all(|y| where_is(w, Layer3::Back, x, y) != Spot::Solid))
        };
        let x = open(&w).expect("a back column without solid");
        let top = tisbe_senses(&w, &{
            let mut a = animal(1, x as f32 + 0.5, 0.5);
            a.layer = Layer3::Back;
            a
        })[SIN_HEIGHT];
        let reach = (w.grid.h * FINE - 1) as f64 * FINE_M;
        assert!((top as f64 - reach.min(HEIGHT_CAP_M)).abs() < 1e-6, "{top}");
        assert!(top as f64 <= HEIGHT_CAP_M);
    }

    #[test]
    fn the_way_away_from_coral() {
        // neighbours in the order down, left, right, up
        let free = [true; 4];
        assert_eq!(away_from_coral([false, false, true, false], free), (-1.0, 0.0), "coral right: left");
        assert_eq!(away_from_coral([true, false, false, false], free), (0.0, -1.0), "coral below: up");
        assert_eq!(away_from_coral([false, true, true, false], free), (0.0, -1.0), "left and right cancel: up");
        assert_eq!(away_from_coral([false; 4], free), (0.0, 0.0), "no coral: none");
        let (x, y) = away_from_coral([true, false, true, false], free);
        assert!((x * x + y * y - 1.0).abs() < 1e-6 && x < 0.0 && y < 0.0, "below and right: up and left");
        // the way away is blocked: to a free neighbour
        let below_above = [true, false, false, true];
        assert_eq!(
            away_from_coral(below_above, [false, true, true, false]),
            (-1.0, 0.0),
            "coral above and below: aside"
        );
        let overhang = [false, false, false, true];
        assert_eq!(away_from_coral(overhang, [false, false, true, false]), (1.0, 0.0), "under a coral on rock: aside");
        assert_eq!(away_from_coral(overhang, [false; 4]), (0.0, 1.0), "nowhere free: away as before");
    }

    #[test]
    fn tisbe_senses_an_animal_that_eats_it_and_the_way_away() {
        let mut w = crate::testutil::small_world(3);
        w.animals.list.clear();
        w.animals.foragers.clear();
        let ((fx, fy), _) = above_rock(&w);
        let (x, y) = (fx as f32 + 0.5, fy as f32 + 0.5);
        let me = animal(1, x, y);
        assert_eq!(tisbe_senses(&w, &me)[SIN_PREDATOR], 0.0, "nothing near");
        // a trochus beside it eats no animal
        let mut snail = crate::animal::tests::forager(2, x + 1.0, y);
        snail.a.layer = Layer3::Rock;
        w.animals.foragers.push(snail);
        let s = tisbe_senses(&w, &me);
        assert_eq!((s[SIN_PREDATOR], s[SIN_PREDATOR_X], s[SIN_PREDATOR_Y]), (0.0, 0.0, 0.0));
        // a species that eats copepods, one fine cell to its right
        let mut hunter = w.animals.defs[0].clone();
        hunter.name = "hunter".into();
        hunter.eats_animals = vec!["tisbe".into()];
        w.animals.defs.push(hunter);
        let mut h = animal(3, x + 1.0, y);
        h.species = (w.animals.defs.len() - 1) as u16;
        w.animals.list.push(h.clone());
        let s = tisbe_senses(&w, &me);
        assert_eq!((s[SIN_PREDATOR], s[SIN_PREDATOR_X], s[SIN_PREDATOR_Y]), (1.0, -1.0, 0.0), "away is left");
        // in another layer, or beyond its reach, it is not sensed
        w.animals.list[0].layer = Layer3::Back;
        assert_eq!(tisbe_senses(&w, &me)[SIN_PREDATOR], 0.0);
        w.animals.list[0] = Animal { x: x + PREDATOR_REACH_FINE as f32 + 1.0, ..h };
        assert_eq!(tisbe_senses(&w, &me)[SIN_PREDATOR], 0.0);
    }

    #[test]
    fn tisbe_senses_which_side_a_coral_touches() {
        let w = crate::testutil::coral_world(3);
        let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
        let spot = |x: usize, y: usize| where_is(&w, Layer3::Rock, x, y);
        let (x, y) = (1..fw - 1)
            .flat_map(|x| (1..fh - 1).map(move |y| (x, y)))
            .find(|&(x, y)| {
                matches!(spot(x, y), Spot::Water | Spot::Surface { .. })
                    && spot(x + 1, y) == Spot::Coral
                    && [spot(x - 1, y), spot(x, y + 1), spot(x, y - 1)].iter().all(|s| *s != Spot::Coral)
            })
            .expect("a cell with coral only to its right");
        let s = tisbe_senses(&w, &animal(1, x as f32 + 0.5, y as f32 + 0.5));
        assert_eq!((s[SIN_TOUCH_CORAL], s[SIN_CORAL_X], s[SIN_CORAL_Y]), (1.0, -1.0, 0.0));
        let ((fx, fy), _) = above_rock(&w);
        let s = tisbe_senses(&w, &animal(1, fx as f32 + 0.5, fy as f32 + 0.5));
        assert_eq!((s[SIN_TOUCH_CORAL], s[SIN_CORAL_X], s[SIN_CORAL_Y]), (0.0, 0.0, 0.0));
    }

    #[test]
    fn a_copepod_on_a_bare_side_pane_goes_down_it() {
        let w = crate::testutil::small_world_with_copepods(3);
        let x = (w.grid.w * FINE) as f32 - 0.5;
        let y = (0..w.grid.h * FINE)
            .find(|&y| where_is(&w, Layer3::Rock, x as usize, y) == Spot::Surface { slot: usize::MAX })
            .expect("a pane in open water");
        let mut a = animal(1, x, y as f32 + 0.5);
        a.on_surface = true;
        let mut s = tisbe_senses(&w, &a);
        assert_eq!(s[SIN_TOUCH_SOLID], 0.0);
        s[SIN_LIGHT] = 1.0;
        let def = &w.animals.defs[0];
        let out = Rule::Tisbe.decide(&s, &a.dials, &def.body, &mut crate::animal::rule::RuleState::default());
        crate::animal::crawl::move_swarm(&w, &mut a, &out, 60.0);
        assert!(a.y > y as f32 + 5.0 && a.x == x, "{} from {y}", a.y);
    }

    #[test]
    fn tisbe_no_longer_tastes_around_it() {
        let w = crate::testutil::small_world_with_copepods(3);
        let ((fx, fy), _) = above_rock(&w);
        let s = tisbe_senses(&w, &animal(1, fx as f32 + 0.5, fy as f32 + 0.5));
        assert_eq!([s[SIN_TASTE_UP], s[SIN_TASTE_RIGHT], s[SIN_TASTE_DOWN], s[SIN_TASTE_LEFT]], [0.0; 4]);
        assert!(s[SIN_FOOD_HERE] > 0.0, "the food where it stands is still tasted");
    }

    #[test]
    fn the_inputs_are_finite_at_the_edges() {
        let w = crate::testutil::coral_world(3);
        let cache = w.build_cache();
        let def = &w.animals.defs[0];
        let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
        let ((sx, sy), _) = above_rock(&w);
        let over = w.equip.pumps.iter().find(|p| p.kind == crate::flow::PumpKind::Overflow).unwrap();
        let places = [
            (Layer3::Rock, 0.0, 0.0),
            (Layer3::Rock, fw as f32 - 0.01, 0.0),
            (Layer3::Front, 0.0, fh as f32 - 0.01),
            (Layer3::Back, fw as f32 - 0.01, fh as f32 - 0.01),
            (Layer3::Rock, fw as f32 / 2.0, 0.0),
            (Layer3::Rock, sx as f32 + 0.5, sy as f32 + 0.5),
            (Layer3::Back, (over.x * FINE) as f32 + 0.5, (over.y * FINE) as f32 + 0.5),
        ];
        let mut list: Vec<Animal> =
            places.iter().enumerate().map(|(i, &(layer, x, y))| Animal { layer, ..animal(i as u64, x, y) }).collect();
        list[5].on_surface = true;
        list[6].reserve = 0.0;
        for g in &list {
            let x = sense_rule(&w, &cache, def, g);
            assert!(x.iter().all(|v| v.is_finite()), "{:?} at {} {}: {x:?}", g.layer, g.x, g.y);
            assert_eq!(x[SIN_ONE], 1.0);
        }
        let lit = sense_rule(&w, &cache, def, &list[4]);
        assert!(lit[SIN_TOUCH_SOLID] == 0.0 || lit[SIN_TOUCH_SOLID] == 1.0);
        let on_rock = sense_rule(&w, &cache, def, &list[5]);
        assert_eq!(on_rock[SIN_TOUCH_SOLID], 1.0, "an animal above rock touches it");
    }

    #[test]
    fn the_rule_reads_only_its_senses() {
        let mut w = crate::testutil::small_world_with_copepods(2);
        crate::animal::pool::bring_out(&mut w, 40);
        let cache = w.build_cache();
        let def = &w.animals.defs[0];
        assert!(!w.animals.list.is_empty());
        let unread = [
            SIN_LIGHT_AHEAD,
            SIN_CROWD,
            SIN_CURRENT,
            SIN_CURRENT_X,
            SIN_CURRENT_Y,
            SIN_HARM,
            SIN_O2_STRESS,
            SIN_TAN_STRESS,
            SIN_SINCE_MEAL,
            SIN_STAGE,
        ];
        for a in &w.animals.list {
            let x = sense_rule(&w, &cache, def, a);
            assert_eq!(x[SIN_ONE], 1.0);
            for &k in unread.iter().chain(&[SIN_SCENT, SIN_SCENT + 1, SIN_SCENT + 2, SIN_SCENT + 3]) {
                assert_eq!(x[k], 0.0, "sense {k} is not read by the rule");
            }
            let surface = matches!(spot_of_animal(&w, a), Spot::Surface { .. });
            assert_eq!(x[SIN_TOUCH_SOLID], surface as u8 as f32);
            assert!((0.0..=1.0).contains(&x[SIN_RESERVE]));
        }
    }

    /// A front-layer water fine cell, with no coral in it, whose four neighbours are front
    /// water too, under open water in the rock layer.
    pub(crate) fn open_front_cell(w: &World) -> (usize, usize) {
        let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
        for fy in 2 * FINE..fh - 2 * FINE {
            for fx in 2 * FINE..fw - 2 * FINE {
                let all = [(0, 0), (0, -1), (1, 0), (0, 1), (-1, 0)]
                    .iter()
                    .all(|&(dx, dy)| glass_slot(w, (fx as i64 + dx) as usize, (fy as i64 + dy) as usize).is_some());
                if all && where_is(w, Layer3::Front, fx, fy) == Spot::Water {
                    return (fx, fy);
                }
            }
        }
        panic!("no open front water in the small world")
    }

    /// A front fine cell whose front cell is sand (or rock).
    pub(crate) fn front_sand_cell(w: &World) -> (usize, usize) {
        let f = &w.front;
        for ey in 0..f.h {
            for ex in 0..f.w {
                if f.kind(ex, ey) != CellKind::Water {
                    return (ex * FINE, ey * FINE);
                }
            }
        }
        panic!("no front sand in the small world")
    }

    /// Puts `c` mol C of a phototroph strain into `slot`'s film.
    pub(crate) fn put_phototroph_film(w: &mut World, slot: usize, c: f64) {
        let i = w.reg.strains.iter().position(|s| s.has(crate::strain::Ability::Photo)).expect("a phototroph");
        w.reg.strains[i].pore_c[slot] = c;
    }

    /// The cache of `w` with every strain's attach wish evaluated as loose.
    pub(crate) fn loose_cache(w: &World) -> Box<Cache> {
        let mut cache = Box::new(w.build_cache());
        cache.attach_slot = vec![vec![0.0; w.n_slots()]; w.reg.strains.len()];
        cache
    }

    #[test]
    fn the_glass_is_stood_on_where_water_lies_behind_it() {
        let w = crate::testutil::small_world(7);
        let (fx, fy) = open_front_cell(&w);
        let tile = crate::glass::tile_of(fx / FINE, fy / FINE, w.grid.w);
        assert_eq!(glass_slot(&w, fx, fy), Some(w.glass_base() + tile));
        let (sx, sy) = front_sand_cell(&w);
        assert_eq!(glass_slot(&w, sx, sy), None);
        assert_eq!(glass_slot(&w, usize::MAX / 4, 0), None);
        assert_eq!(glass_slot(&w, 0, w.grid.h * FINE), None);
    }

    #[test]
    fn a_coral_in_the_front_cell_closes_the_glass_before_it() {
        let w = crate::testutil::coral_world(3);
        let k = &w.corals.colonies[2].cells[0];
        assert_eq!(glass_slot(&w, k.x as usize, k.y as usize), None, "the front xenia stands before the pane");
    }

    #[test]
    fn a_forager_senses_the_shared_glass_heading_blocked_surface_and_moon_fields() {
        let w = crate::testutil::small_world(7);
        let (fx, fy) = open_front_cell(&w);
        let cache = w.build_cache();
        let mut f = crate::animal::tests::forager(0, fx as f32 + 0.5, fy as f32 + 0.5);
        f.a.layer = Layer3::Front;
        f.a.heading = 1.25;
        f.a.on_glass = true;
        f.blocked = true;
        let x: [f32; S_IN] = sense_forager(&w, &cache, &w.animals.defs[1], &f);
        assert_eq!((x[SIN_ON_GLASS], x[SIN_DEPTH], x[SIN_BLOCKED]), (1.0, 1.0, 1.0));
        assert_eq!((x[SIN_HEADING_X], x[SIN_HEADING_Y]), (1.25f32.cos(), 1.25f32.sin()));
        assert_eq!(x[SIN_MOON_LIT], crate::light::moon_lit(w.clock.unix_s(w.step)) as f32);
        assert_eq!(x[SIN_AT_WATER_SURFACE], 0.0);
        f.blocked = false;
        assert_eq!(sense_forager(&w, &cache, &w.animals.defs[1], &f)[SIN_BLOCKED], 0.0);
        f.a.y = 0.5;
        assert_eq!(sense_forager(&w, &cache, &w.animals.defs[1], &f)[SIN_AT_WATER_SURFACE], 1.0);
    }

    #[test]
    fn a_forager_on_glass_tastes_the_glass_film_and_senses_the_front_behind() {
        let mut w = crate::testutil::small_world(7);
        let (fx, fy) = open_front_cell(&w);
        let slot = glass_slot(&w, fx, fy).unwrap();
        let cache = loose_cache(&w);
        let rich = 10.0 * w.params.microbe.graze_refuge * cache.vol.crowd_m3[slot];
        put_phototroph_film(&mut w, slot, rich);
        let mut f = crate::animal::tests::forager(0, fx as f32 + 0.5, fy as f32 + 0.5);
        (f.a.layer, f.a.on_glass) = (Layer3::Front, true);
        let x = sense_forager(&w, &cache, &w.animals.defs[1], &f);
        assert_eq!((x[SIN_ON_GLASS], x[SIN_DEPTH], x[SIN_ONE], x[SIN_TOUCH_SOLID]), (1.0, 1.0, 1.0, 1.0));
        assert!(x[SIN_FOOD_HERE] > 0.0 && x[SIN_TASTE_BACK] < 0.0, "the glass is richer than the water behind: {x:?}");
        assert_eq!((x[SIN_CURRENT], x[SIN_TASTE_FRONT]), (0.0, 0.0));
        assert!(x.iter().all(|v| v.is_finite()));
        // from the front layer's water before it, the glass tastes richer frontwards
        f.a.on_glass = false;
        let y = sense_forager(&w, &cache, &w.animals.defs[1], &f);
        assert!(y[SIN_TASTE_FRONT] > 0.0 && y[SIN_DEPTH] == 0.5 && y[SIN_ON_GLASS] == 0.0);
    }

    #[test]
    fn senses_on_a_closed_tile_are_finite() {
        let w = crate::testutil::small_world(7);
        let cache = w.build_cache();
        let (sx, sy) = front_sand_cell(&w);
        let mut f = crate::animal::tests::forager(0, sx as f32 + 0.5, sy as f32 + 0.5);
        (f.a.layer, f.a.on_glass) = (Layer3::Front, true);
        let x = sense_forager(&w, &cache, &w.animals.defs[1], &f);
        assert_eq!((x[SIN_TOUCH_SOLID], x[SIN_FOOD_HERE]), (0.0, 0.0));
        assert!(x.iter().all(|v| v.is_finite()), "{x:?}");
        // and at the tank's edges, in every layer
        let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
        for (layer, x0, y0) in [(Layer3::Rock, 0.0, 0.0), (Layer3::Back, fw as f32 - 0.01, fh as f32 - 0.01)] {
            let mut g = crate::animal::tests::forager(1, x0, y0);
            g.a.layer = layer;
            let x = sense_forager(&w, &cache, &w.animals.defs[1], &g);
            assert!(x.iter().all(|v| v.is_finite()), "{layer:?}: {x:?}");
        }
    }

    #[test]
    fn foragers_are_in_the_scent_map_on_the_glass_in_the_front_layer() {
        let w = crate::testutil::small_world(7);
        let (fx, fy) = open_front_cell(&w);
        let mut a = w.animals.clone();
        let mut f = crate::animal::tests::forager(0, fx as f32 + 0.5, fy as f32 + 0.5);
        (f.a.layer, f.a.on_glass) = (Layer3::Front, true);
        a.foragers.push(f);
        let map = ScentMap::build(&a, &w);
        assert_eq!(map.crowd_at(Layer3::Front, fx / FINE, fy / FINE), 1.0);
        assert_eq!(map.crowd_at(Layer3::Rock, fx / FINE, fy / FINE), 0.0);
        assert!(map.at(Layer3::Front, fx / FINE, fy / FINE).iter().any(|v| *v != 0.0));
    }

    #[test]
    fn front_layer_forager_tastes_rock_face_not_back_slot() {
        let mut w = crate::testutil::small_world(7);
        let ((fx, fy), face) = open_face(&w);
        let (ex, ey) = (fx / FINE, fy / FINE);
        let back = w.grid.slot(ex, ey).unwrap();
        let photo = w.reg.strains.iter().position(|s| s.has(crate::strain::Ability::Photo)).unwrap();
        // Zero out back slot, put rich film on rock face slot
        for s in &mut w.reg.strains {
            s.pore_c[back] = 0.0;
            s.pore_c[face] = 0.0;
        }
        w.pore.f[crate::fields::Field::PomC as usize][back] = 0.0;
        w.pore.f[crate::fields::Field::PomC as usize][face] = 0.0;
        w.reg.strains[photo].pore_c[face] = 1e-3;
        let mut cache = w.build_cache();
        cache.attach_slot = vec![vec![0.0; w.n_slots()]; w.reg.strains.len()];
        let mut f = crate::animal::tests::forager(0, fx as f32 + 0.5, fy as f32 + 0.5);
        (f.a.layer, f.a.on_glass, f.a.on_face) = (Layer3::Front, false, false);
        let x = sense_forager(&w, &cache, &w.animals.defs[1], &f);
        assert!(x[SIN_TASTE_BACK] > 0.0, "front forager should taste rock face film, got {}", x[SIN_TASTE_BACK]);
    }

    #[test]
    fn diagonal_coral_is_sensed_by_tisbe_rule() {
        let mut w = crate::testutil::small_world(7);
        let (fx, fy) = open_water(&w, 3);
        // Place CORAL diagonally at (fx + 1, fy + 1)
        let occ = &mut w.corals.occ[crate::config::Layer::Rock as usize];
        occ.set(&w.grid, fx + 1, fy + 1, crate::coral::CORAL);
        let cache = w.build_cache();
        let a = crate::animal::tests::animal(0, fx as f32 + 0.5, fy as f32 + 0.5);
        let x = sense_rule(&w, &cache, &w.animals.defs[0], &a);
        assert_eq!(x[SIN_TOUCH_CORAL], 1.0, "copepod must sense diagonal coral to match catch_animals");
    }

    #[test]
    fn a_copepod_on_the_glass_tastes_the_glass_film() {
        let mut w = crate::testutil::small_world(7);
        let (fx, fy) = open_front_cell(&w);
        let slot = glass_slot(&w, fx, fy).unwrap();
        let cache = loose_cache(&w);
        let rich = 10.0 * w.params.microbe.graze_refuge * cache.vol.crowd_m3[slot];
        put_phototroph_film(&mut w, slot, rich);
        let def = w.animals.defs[0].clone();
        let mut a = crate::animal::tests::animal(0, fx as f32 + 0.5, fy as f32 + 0.5);
        (a.layer, a.on_glass, a.on_surface) = (Layer3::Front, true, true);
        assert_eq!(spot_of_animal(&w, &a), Spot::Surface { slot });
        let x = sense_rule(&w, &cache, &def, &a);
        let want = log_scaled(film_food(&w, &cache, &def, slot), 0.05);
        assert_eq!((x[SIN_FOOD_HERE], x[SIN_TOUCH_SOLID], x[SIN_ON_GLASS]), (want, 1.0, 1.0));
        assert!(want > 0.0);
        assert_eq!(x[SIN_TASTE_FRONT], 0.0, "nothing before the pane");
        assert!(x[SIN_TASTE_BACK] < 0.0, "the front water behind is poorer");
        // from the front water before it, the pane is the place frontwards
        a.on_glass = false;
        let y = sense_rule(&w, &cache, &def, &a);
        assert!(y[SIN_TASTE_FRONT] > 0.0 && y[SIN_ON_GLASS] == 0.0);
        // a worm does not walk the glass: no place frontwards for it
        let worm = w.animals.defs.iter().position(|d| d.name == "capitella").unwrap();
        a.species = worm as u16;
        let z = sense_rule(&w, &cache, &w.animals.defs[worm].clone(), &a);
        assert_eq!(z[SIN_TASTE_FRONT], 0.0);
    }
}
