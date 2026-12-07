//! How a group moves (design section 4): carried by the current and its own swimming in open
//! water, crawling along a surface it holds, crossing layers in open water, leaving through
//! the overflow.

use crate::animal::Group;
use crate::animal::brain::S_OUT;
use crate::world::World;

/// What a move came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moved {
    Stayed,
    Moved,
    /// The group came to the overflow and left the tank.
    Exported,
}

pub fn move_group(w: &World, g: &mut Group, out: &[f32; S_OUT], dt_s: f64) -> Moved {
    let _ = (w, g, out, dt_s);
    unimplemented!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::Layer3;
    use crate::animal::brain::*;
    use crate::animal::senses::tests::{above_rock, open_water};
    use crate::animal::senses::{Spot, where_is};
    use crate::animal::tests::group;
    use crate::config::{DT_S, FINE, FINE_M};
    use crate::current::Current;

    fn outputs(dir_x: f32, dir_y: f32, speed: f32, hold: f32, cross: f32) -> [f32; S_OUT] {
        let mut o = [0.5; S_OUT];
        o[SOUT_DIR_X] = dir_x;
        o[SOUT_DIR_Y] = dir_y;
        o[SOUT_SPEED] = speed;
        o[SOUT_HOLD] = hold;
        o[SOUT_CROSS] = cross;
        o
    }

    fn still(mut w: World) -> World {
        w.current = Current::still(w.grid.w, w.grid.h);
        w
    }

    fn spot(w: &World, g: &Group) -> Spot {
        where_is(w, g.layer, g.x.floor() as usize, g.y.floor() as usize)
    }

    #[test]
    fn a_group_never_enters_rock_or_coral() {
        let w = crate::testutil::coral_world(3);
        // down onto rock, at full speed
        let ((fx, fy), _) = above_rock(&w);
        let mut g = group(0, 50, fx as f32 + 0.5, fy as f32 - 4.0);
        for _ in 0..50 {
            move_group(&w, &mut g, &outputs(0.5, 1.0, 1.0, 0.0, 0.5), DT_S);
            assert!(matches!(spot(&w, &g), Spot::Water | Spot::Surface { .. }), "{:?} at {} {}", spot(&w, &g), g.x, g.y);
        }
        // and into a coral, from above it
        let k = w.corals.colonies[0].cells.iter().min_by_key(|k| k.y).unwrap();
        let mut g = group(1, 50, k.x as f32 + 0.5, k.y as f32 - 6.0);
        for _ in 0..50 {
            move_group(&w, &mut g, &outputs(0.5, 1.0, 1.0, 0.0, 0.5), DT_S);
            assert!(matches!(spot(&w, &g), Spot::Water | Spot::Surface { .. }), "{:?} at {} {}", spot(&w, &g), g.x, g.y);
        }
        // and against every glass
        for (dx, dy) in [(0.0, 0.5), (1.0, 0.5), (0.5, 0.0), (0.5, 1.0)] {
            let (ox, oy) = open_water(&w, 2);
            let mut g = group(2, 50, ox as f32, oy as f32);
            for _ in 0..400 {
                move_group(&w, &mut g, &outputs(dx, dy, 1.0, 0.0, 0.5), DT_S);
                assert!(matches!(spot(&w, &g), Spot::Water | Spot::Surface { .. }), "{:?} at {} {}", spot(&w, &g), g.x, g.y);
            }
        }
    }

    #[test]
    fn a_group_in_still_water_moves_by_its_swimming_only() {
        let w = still(crate::testutil::small_world(3));
        let (fx, fy) = open_water(&w, 5);
        let mut g = group(0, 50, fx as f32 + 0.5, fy as f32 + 0.5);
        let (x0, y0) = (g.x, g.y);
        assert_eq!(move_group(&w, &mut g, &outputs(1.0, 0.5, 1.0, 0.0, 0.5), DT_S), Moved::Moved);
        let swim = w.animals.defs[0].body.speed_swim;
        assert!(((g.x - x0) as f64 * FINE_M - swim * DT_S).abs() < 1e-6, "{}", g.x - x0);
        assert!(((g.y - y0) as f64 * FINE_M).abs() < 1e-6);
        let mut idle = group(1, 50, fx as f32 + 0.5, fy as f32 + 0.5);
        assert_eq!(move_group(&w, &mut idle, &outputs(1.0, 0.5, 0.0, 0.0, 0.5), DT_S), Moved::Stayed);
    }

    #[test]
    fn a_drifting_group_follows_the_current() {
        let mut w = crate::testutil::small_world(3);
        let v = [0.002f32, -0.001, 0.0005];
        w.current.v.iter_mut().for_each(|c| *c = v);
        let (fx, fy) = open_water(&w, 5);
        let mut g = group(0, 50, fx as f32 + 0.5, fy as f32 + 0.5);
        let (x0, y0) = (g.x, g.y);
        move_group(&w, &mut g, &outputs(1.0, 1.0, 0.0, 0.0, 0.5), DT_S);
        assert!(((g.x - x0) as f64 * FINE_M - v[0] as f64 * DT_S).abs() < 1e-6);
        assert!(((g.y - y0) as f64 * FINE_M - v[1] as f64 * DT_S).abs() < 1e-6);
        assert_eq!(g.layer, Layer3::Rock, "the current does not cross layers");
    }

    #[test]
    fn crossing_layers_works_only_in_open_water() {
        let w = still(crate::testutil::small_world(3));
        let ((sx, sy), _) = above_rock(&w);
        let mut held = group(0, 50, sx as f32 + 0.5, sy as f32 + 0.5);
        move_group(&w, &mut held, &outputs(0.5, 0.5, 0.0, 1.0, 1.0), DT_S);
        assert_eq!(held.layer, Layer3::Rock);
        assert!(held.on_surface);
        let (fx, fy) = open_water(&w, 2);
        let mut free = group(1, 50, fx as f32 + 0.5, fy as f32 + 0.5);
        assert_eq!(move_group(&w, &mut free, &outputs(0.5, 0.5, 0.0, 0.0, 1.0), DT_S), Moved::Moved);
        assert_eq!(free.layer, Layer3::Front);
        move_group(&w, &mut free, &outputs(0.5, 0.5, 0.0, 0.0, 1.0), DT_S);
        assert_eq!(free.layer, Layer3::Front, "nothing lies before the front");
        for want in [Layer3::Rock, Layer3::Back, Layer3::Back] {
            move_group(&w, &mut free, &outputs(0.5, 0.5, 0.0, 0.0, 0.0), DT_S);
            assert_eq!(free.layer, want);
        }
        move_group(&w, &mut free, &outputs(0.5, 0.5, 0.0, 0.0, 0.5), DT_S);
        assert_eq!(free.layer, Layer3::Back, "between 0.25 and 0.75 it stays");
    }

    #[test]
    fn a_group_at_the_overflow_is_exported() {
        let w = still(crate::testutil::small_world(3));
        let over = w.equip.pumps.iter().find(|p| p.kind == crate::flow::PumpKind::Overflow).unwrap();
        let (x, y) = ((over.x * FINE) as f32 + 1.0, (over.y * FINE) as f32 + 1.0);
        let mut g = Group { layer: Layer3::Back, ..group(0, 50, x, y) };
        assert_eq!(move_group(&w, &mut g, &outputs(0.5, 0.5, 0.0, 0.0, 0.5), DT_S), Moved::Exported);
        let mut r = group(1, 50, x, y);
        assert_ne!(move_group(&w, &mut r, &outputs(0.5, 0.5, 0.0, 0.0, 0.5), DT_S), Moved::Exported, "only from the back layer");
    }

    #[test]
    fn the_back_layer_has_nothing_to_stand_on() {
        let w = still(crate::testutil::small_world(3));
        let ((sx, sy), _) = above_rock(&w);
        let mut g = Group { layer: Layer3::Back, ..group(0, 50, sx as f32 + 0.5, sy as f32 + 0.5) };
        for _ in 0..20 {
            move_group(&w, &mut g, &outputs(0.5, 1.0, 1.0, 1.0, 0.5), DT_S);
            assert!(!g.on_surface);
        }
        assert!(g.y > sy as f32 + 2.0, "it swims on down where the rock layer has rock");
    }
}
