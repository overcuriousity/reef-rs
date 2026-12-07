//! What an animal senses (design section 2): light, food taste here and in four directions,
//! touch, crowding, current, its body, and the scent of the animals near it.

use crate::animal::body::{drift_weight, film_weight, o2_stress, particle_weight, reachable_c, tan_stress};
use crate::animal::brain::*;
use crate::animal::species::{AnimalDef, SCENT_LEN};
use crate::animal::{Animal, Animals, Layer3};
use crate::config::{FINE, Layer};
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
        for a in &animals.list {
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
    let strains: f64 = reachable_c(w, cache, slot, &def.diet)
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

fn log_scaled(value: f64, reference: f64) -> f32 {
    (1.0 + value.max(0.0) / reference).ln() as f32
}

/// The network's inputs for an animal (`SIN_*`), from the world, the step's cache and the
/// scent map. Every input is finite; an animal of a species the world does not know senses
/// nothing but the constant.
pub(crate) fn sense(w: &World, cache: &Cache, g: &Animal, scent: &ScentMap) -> [f32; S_IN] {
    let mut x = [0.0f32; S_IN];
    x[SIN_ONE] = 1.0;
    let Some(def) = w.animals.defs.get(g.species as usize) else { return x };
    let (fx, fy) = fine_cell(w, g.x, g.y);
    let (ex, ey) = (fx / FINE, fy / FINE);
    let (sx, sy) = (fx as i64, fy as i64);

    x[SIN_LIGHT] = log_scaled(par_at(w, g.layer, fx, fy), 100.0);
    let (ax, ay) = (g.heading.cos().round() as i64 * 2, g.heading.sin().round() as i64 * 2);
    let (hx, hy) = fine_cell(w, (sx + ax) as f32, (sy + ay) as f32);
    x[SIN_LIGHT_AHEAD] = log_scaled(par_at(w, g.layer, hx, hy), 100.0);

    let food = |dx: i64, dy: i64| log_scaled(food_at(w, cache, def, g.layer, sx + dx, sy + dy), 0.05);
    let here = food(0, 0);
    x[SIN_FOOD_HERE] = here;
    x[SIN_TASTE_UP] = food(0, -1) - here;
    x[SIN_TASTE_RIGHT] = food(1, 0) - here;
    x[SIN_TASTE_DOWN] = food(0, 1) - here;
    x[SIN_TASTE_LEFT] = food(-1, 0) - here;

    let spot_of = |dx: i64, dy: i64| {
        let (nx, ny) = (sx + dx, sy + dy);
        if nx < 0 || ny < 0 { Spot::Outside } else { where_is(w, g.layer, nx as usize, ny as usize) }
    };
    x[SIN_TOUCH_SOLID] = matches!(where_is(w, g.layer, fx, fy), Spot::Surface { .. }) as u8 as f32;
    x[SIN_TOUCH_CORAL] =
        [(0, 1), (-1, 0), (1, 0), (0, -1)].iter().any(|&(dx, dy)| spot_of(dx, dy) == Spot::Coral) as u8 as f32;
    x[SIN_CROWD] = log_scaled(scent.crowd_at(g.layer, ex, ey) as f64, 10.0);

    let v = current_of(w, g.layer, ex, ey);
    x[SIN_CURRENT] = log_scaled(((v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) as f64).sqrt(), 0.05);
    x[SIN_CURRENT_X] = v[0] / 0.1;
    x[SIN_CURRENT_Y] = v[1] / 0.1;

    let room = g.c * def.body.reserve_max;
    x[SIN_RESERVE] = if room > 0.0 { (g.reserve / room).clamp(0.0, 1.0) as f32 } else { 0.0 };
    x[SIN_HARM] = g.harm;
    let conc = water_conc(w, cache, g.layer, ex, ey);
    x[SIN_O2_STRESS] = o2_stress(def, conc[Field::O2 as usize]) as f32;
    x[SIN_TAN_STRESS] = tan_stress(def, conc[Field::Tan as usize]) as f32;
    x[SIN_SINCE_MEAL] = log_scaled(g.since_meal_s, 86_400.0);
    let last = def.stages.len().saturating_sub(1).max(1);
    x[SIN_STAGE] = (g.stage as f32 / last as f32).min(1.0);
    let s = scent.at(g.layer, ex, ey);
    for k in 0..SCENT_LEN {
        x[SIN_SCENT + k] = 0.1 * s[k];
    }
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

    #[test]
    fn the_inputs_are_finite_at_the_edges() {
        let w = crate::testutil::coral_world(3);
        let cache = w.build_cache();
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
        let mut a = w.animals.clone();
        a.list =
            places.iter().enumerate().map(|(i, &(layer, x, y))| Animal { layer, ..animal(i as u64, x, y) }).collect();
        a.list[5].on_surface = true;
        a.list[6].reserve = 0.0;
        let scent = ScentMap::build(&a, &w);
        for g in &a.list {
            let x = sense(&w, &cache, g, &scent);
            assert!(x.iter().all(|v| v.is_finite()), "{:?} at {} {}: {x:?}", g.layer, g.x, g.y);
            assert_eq!(x[SIN_ONE], 1.0);
            assert_eq!(x[SIN_STAGE], 1.0, "adult");
        }
        let lit = sense(&w, &cache, &a.list[4], &scent);
        assert!(lit[SIN_TOUCH_SOLID] == 0.0 || lit[SIN_TOUCH_SOLID] == 1.0);
        let on_rock = sense(&w, &cache, &a.list[5], &scent);
        assert_eq!(on_rock[SIN_TOUCH_SOLID], 1.0, "an animal above rock touches it");
        assert!(on_rock[SIN_SCENT..SIN_SCENT + SCENT_LEN].iter().any(|v| *v != 0.0), "it smells itself and the others");
    }
}
