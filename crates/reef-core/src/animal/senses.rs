//! What an animal senses (design section 2): light, food taste here and in four directions,
//! touch, crowding, current, its body, and the scent of the animals near it.

use crate::animal::brain::S_IN;
use crate::animal::species::SCENT_LEN;
use crate::animal::{Animal, Animals, Layer3};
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

impl ScentMap {
    pub fn build(animals: &Animals, w: &World) -> ScentMap {
        let _ = (animals, w);
        unimplemented!()
    }

    /// The scent at an environment cell of a layer (nothing outside the tank).
    pub fn at(&self, layer: Layer3, ex: usize, ey: usize) -> [f32; SCENT_LEN] {
        let _ = (layer, ex, ey);
        unimplemented!()
    }

    /// The animals in an environment cell of a layer.
    pub fn crowd_at(&self, layer: Layer3, ex: usize, ey: usize) -> f32 {
        let _ = (layer, ex, ey);
        unimplemented!()
    }
}

pub fn where_is(w: &World, layer: Layer3, fx: usize, fy: usize) -> Spot {
    let _ = (w, layer, fx, fy);
    unimplemented!()
}

pub(crate) fn sense(w: &World, cache: &Cache, g: &Animal, scent: &ScentMap) -> [f32; S_IN] {
    let _ = (w, cache, g, scent);
    unimplemented!()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::animal::brain::*;
    use crate::animal::tests::animal;
    use crate::config::FINE;
    use crate::grid::CellKind;

    /// A water fine cell of the rock layer with rock right below it, and its rock's slot.
    pub(crate) fn above_rock(w: &World) -> ((usize, usize), usize) {
        let g = &w.grid;
        for ey in 1..g.h - 1 {
            for ex in 2..g.w - 2 {
                if g.kind(ex, ey) == CellKind::Water && g.kind(ex, ey + 1) == CellKind::Rock {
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
                let free = (ey - room..=ey + room)
                    .all(|y| (ex - room..=ex + room).all(|x| g.kind(x, y) == CellKind::Water && w.front.kind(x, y) == CellKind::Water));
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
            (2..w.front.w - 2).find(|&ex| w.front.kind(ex, ey) == CellKind::Water && w.front.kind(ex, ey + 1) != CellKind::Water).map(|ex| (ex, ey))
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
        a.list = places.iter().enumerate().map(|(i, &(layer, x, y))| Animal { layer, ..animal(i as u64, x, y) }).collect();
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
