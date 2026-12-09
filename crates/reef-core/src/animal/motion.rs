//! How an animal moves (design section 4): carried by the current and its own swimming in open
//! water, crawling along a surface it holds, crossing layers in open water, leaving through
//! the overflow.

use crate::animal::brain::{S_OUT, SOUT_CROSS, SOUT_DIR_X, SOUT_DIR_Y, SOUT_HOLD, SOUT_JUMP, SOUT_SPEED};
use crate::animal::senses::{Spot, current_of, where_is};
use crate::animal::{Animal, Layer3};
use crate::config::{FINE, FINE_M};
use crate::world::World;

/// The longest part of a move, fine cells: a move is taken in parts so it cannot pass
/// through a thin wall.
const PART_CELLS: f64 = 0.5;
/// The most parts a move is taken in.
const MOST_PARTS: usize = 1000;
/// The salt of the turn of a crawler held back by the surface.
const TURN_SALT: u64 = 0xA41B_0011;

/// What a move came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moved {
    Stayed,
    Moved,
    /// The animal came to the overflow and left the tank.
    Exported,
}

/// The spot of the fine cell a place lies in, `Outside` beyond the tank.
fn spot_at(w: &World, layer: Layer3, x: f64, y: f64) -> Spot {
    if x < 0.0 || y < 0.0 {
        return Spot::Outside;
    }
    where_is(w, layer, x as usize, y as usize)
}

/// Moves an animal through one step of `dt_s` seconds by its network's outputs `out`.
///
/// - Crossing (output 6 above 0.75 frontwards, below 0.25 backwards) is taken first, only by
///   an animal that does not hold a surface, and only into free water of the next layer.
/// - An animal holding a surface (output 4 above 0.5 on a surface; never in the back layer)
///   crawls at output 2 times its species' crawling speed, in the direction of outputs 0 and
///   1 (each from 0 to 1, 0.5 = none), staying on surfaces, with no drift: what the surface
///   refuses of a part of the move it drops (sliding along it), its heading becomes the way it
///   went, and held back to less than half its way it turns at random (design 2026-12-09).
/// - Otherwise it is carried by the current of its layer at its cell plus its own swimming at
///   output 2 times its swimming speed.
/// - A jump (output 7 above 0.5) lets go of any surface and moves it its species' `jump_mm` in
///   the direction of outputs 0 and 1 in this step, in place of its swimming, plus the current.
/// - A move is taken in parts of at most half a fine cell and stops before rock, sand, coral,
///   the glass and the water's surface.
/// - An animal in the back layer within one environment cell of the overflow leaves the tank.
pub fn move_animal(w: &World, g: &mut Animal, out: &[f32; S_OUT], dt_s: f64) -> Moved {
    let Some(def) = w.animals.defs.get(g.species as usize) else { return Moved::Stayed };
    let before = (g.x, g.y, g.layer);
    let (x0, y0) = (g.x as f64, g.y as f64);
    let jumps = out[SOUT_JUMP] > 0.5;
    let wants_hold = out[SOUT_HOLD] > 0.5 && !jumps;
    let holds = |layer: Layer3| {
        wants_hold && layer != Layer3::Back && matches!(spot_at(w, layer, x0, y0), Spot::Surface { .. })
    };

    // crossing, in open water only
    if !holds(g.layer) {
        let cross = out[SOUT_CROSS];
        let to = if cross > 0.75 {
            match g.layer {
                Layer3::Back => Some(Layer3::Rock),
                Layer3::Rock => Some(Layer3::Front),
                Layer3::Front => None,
            }
        } else if cross < 0.25 {
            match g.layer {
                Layer3::Front => Some(Layer3::Rock),
                Layer3::Rock => Some(Layer3::Back),
                Layer3::Back => None,
            }
        } else {
            None
        };
        if let Some(to) = to
            && matches!(spot_at(w, to, x0, y0), Spot::Water | Spot::Surface { .. })
        {
            g.layer = to;
        }
    }

    // the move
    let crawling = holds(g.layer);
    let mut dir = [2.0 * out[SOUT_DIR_X] as f64 - 1.0, 2.0 * out[SOUT_DIR_Y] as f64 - 1.0];
    let len = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
    if len > 1.0 || (jumps && len > 0.0) {
        dir = [dir[0] / len, dir[1] / len];
    }
    let speed =
        out[SOUT_SPEED].clamp(0.0, 1.0) as f64 * if crawling { def.body.speed_crawl } else { def.body.speed_swim };
    // a jump is its whole distance in this step, in place of its swimming
    let speed = if jumps && len > 0.0 { def.body.jump_mm / 1000.0 / dt_s } else { speed };
    let mut v = [dir[0] * speed, dir[1] * speed];
    if speed > 0.0 && len > 0.0 && !crawling {
        g.heading = dir[1].atan2(dir[0]) as f32;
    }
    if !crawling {
        let c = current_of(w, g.layer, x0 as usize / FINE, y0 as usize / FINE);
        v[0] += c[0] as f64;
        v[1] += c[1] as f64;
    }
    let (dx, dy) = (v[0] * dt_s / FINE_M, v[1] * dt_s / FINE_M);
    let parts = ((dx.abs().max(dy.abs()) / PART_CELLS).ceil() as usize).clamp(1, MOST_PARTS);
    let (mut x, mut y) = (x0, y0);
    let (px, py) = (dx / parts as f64, dy / parts as f64);
    let ok = |nx: f64, ny: f64| match spot_at(w, g.layer, nx, ny) {
        Spot::Surface { .. } => true,
        Spot::Water => !crawling,
        Spot::Solid | Spot::Coral | Spot::Outside => false,
    };
    for _ in 0..parts {
        // a crawler slides along the surface: what the surface refuses of a part, it drops
        let tries: &[(f64, f64)] = if crawling { &[(px, py), (px, 0.0), (0.0, py)] } else { &[(px, py)] };
        match tries.iter().find(|&&(sx, sy)| (sx != 0.0 || sy != 0.0) && ok(x + sx, y + sy)) {
            Some(&(sx, sy)) => (x, y) = (x + sx, y + sy),
            None => break,
        }
    }
    // a crawler heads the way it went; one held back to less than half its way turns at random
    // (from its id and the step, the same on any thread count)
    if crawling && speed > 0.0 && len > 0.0 {
        let (tx, ty) = (x - x0, y - y0);
        if (tx * tx + ty * ty).sqrt() >= 0.5 * (dx * dx + dy * dy).sqrt() {
            g.heading = ty.atan2(tx) as f32;
        } else {
            let u = crate::rng::unit(crate::rng::hash64(TURN_SALT, g.id, w.step, 1));
            g.heading = (dir[1].atan2(dir[0]) + std::f64::consts::PI * (2.0 * u - 1.0)) as f32;
        }
    }
    // (kept as f32: a place that rounds into rock or beyond the glass is not taken)
    if matches!(spot_at(w, g.layer, x as f32 as f64, y as f32 as f64), Spot::Water | Spot::Surface { .. }) {
        (g.x, g.y) = (x as f32, y as f32);
    }
    g.on_surface = wants_hold
        && g.layer != Layer3::Back
        && matches!(spot_at(w, g.layer, g.x as f64, g.y as f64), Spot::Surface { .. });

    if g.layer == Layer3::Back
        && let Some(o) = w.equip.pumps.iter().find(|p| p.kind == crate::flow::PumpKind::Overflow)
    {
        let (ex, ey) = (g.x as f64 / FINE as f64, g.y as f64 / FINE as f64);
        if (ex - (o.x as f64 + 0.5)).abs() <= 1.0 && (ey - (o.y as f64 + 0.5)).abs() <= 1.0 {
            return Moved::Exported;
        }
    }
    if (g.x, g.y, g.layer) == before { Moved::Stayed } else { Moved::Moved }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::Layer3;
    use crate::animal::senses::tests::{above_rock, open_water};
    use crate::animal::senses::{Spot, where_is};
    use crate::animal::tests::animal;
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

    fn spot(w: &World, g: &Animal) -> Spot {
        where_is(w, g.layer, g.x.floor() as usize, g.y.floor() as usize)
    }

    #[test]
    fn an_animal_never_enters_rock_or_coral() {
        let w = crate::testutil::coral_world(3);
        // down onto rock, at full speed
        let ((fx, fy), _) = above_rock(&w);
        let mut g = animal(0, fx as f32 + 0.5, fy as f32 - 4.0);
        for _ in 0..50 {
            move_animal(&w, &mut g, &outputs(0.5, 1.0, 1.0, 0.0, 0.5), DT_S);
            assert!(
                matches!(spot(&w, &g), Spot::Water | Spot::Surface { .. }),
                "{:?} at {} {}",
                spot(&w, &g),
                g.x,
                g.y
            );
        }
        // and into a coral, from above it
        let k = w.corals.colonies[0].cells.iter().min_by_key(|k| k.y).unwrap();
        let mut g = animal(1, k.x as f32 + 0.5, k.y as f32 - 6.0);
        for _ in 0..50 {
            move_animal(&w, &mut g, &outputs(0.5, 1.0, 1.0, 0.0, 0.5), DT_S);
            assert!(
                matches!(spot(&w, &g), Spot::Water | Spot::Surface { .. }),
                "{:?} at {} {}",
                spot(&w, &g),
                g.x,
                g.y
            );
        }
        // and against every glass
        for (dx, dy) in [(0.0, 0.5), (1.0, 0.5), (0.5, 0.0), (0.5, 1.0)] {
            let (ox, oy) = open_water(&w, 2);
            let mut g = animal(2, ox as f32, oy as f32);
            for _ in 0..400 {
                move_animal(&w, &mut g, &outputs(dx, dy, 1.0, 0.0, 0.5), DT_S);
                assert!(
                    matches!(spot(&w, &g), Spot::Water | Spot::Surface { .. }),
                    "{:?} at {} {}",
                    spot(&w, &g),
                    g.x,
                    g.y
                );
            }
        }
    }

    #[test]
    fn an_animal_in_still_water_moves_by_its_swimming_only() {
        let w = still(crate::testutil::small_world(3));
        let (fx, fy) = open_water(&w, 5);
        let mut g = animal(0, fx as f32 + 0.5, fy as f32 + 0.5);
        let (x0, y0) = (g.x, g.y);
        assert_eq!(move_animal(&w, &mut g, &outputs(1.0, 0.5, 1.0, 0.0, 0.5), DT_S), Moved::Moved);
        let swim = w.animals.defs[0].body.speed_swim;
        assert!(((g.x - x0) as f64 * FINE_M - swim * DT_S).abs() < 1e-6, "{}", g.x - x0);
        assert!(((g.y - y0) as f64 * FINE_M).abs() < 1e-6);
        let mut idle = animal(1, fx as f32 + 0.5, fy as f32 + 0.5);
        assert_eq!(move_animal(&w, &mut idle, &outputs(1.0, 0.5, 0.0, 0.0, 0.5), DT_S), Moved::Stayed);
    }

    #[test]
    fn a_drifting_animal_follows_the_current() {
        let mut w = crate::testutil::small_world(3);
        let v = [0.002f32, -0.001, 0.0005];
        w.current.v.iter_mut().for_each(|c| *c = v);
        let (fx, fy) = open_water(&w, 5);
        let mut g = animal(0, fx as f32 + 0.5, fy as f32 + 0.5);
        let (x0, y0) = (g.x, g.y);
        move_animal(&w, &mut g, &outputs(1.0, 1.0, 0.0, 0.0, 0.5), DT_S);
        assert!(((g.x - x0) as f64 * FINE_M - v[0] as f64 * DT_S).abs() < 1e-6);
        assert!(((g.y - y0) as f64 * FINE_M - v[1] as f64 * DT_S).abs() < 1e-6);
        assert_eq!(g.layer, Layer3::Rock, "the current does not cross layers");
    }

    #[test]
    fn crossing_layers_works_only_in_open_water() {
        let w = still(crate::testutil::small_world(3));
        let ((sx, sy), _) = above_rock(&w);
        let mut held = animal(0, sx as f32 + 0.5, sy as f32 + 0.5);
        move_animal(&w, &mut held, &outputs(0.5, 0.5, 0.0, 1.0, 1.0), DT_S);
        assert_eq!(held.layer, Layer3::Rock);
        assert!(held.on_surface);
        let (fx, fy) = open_water(&w, 2);
        let mut free = animal(1, fx as f32 + 0.5, fy as f32 + 0.5);
        assert_eq!(move_animal(&w, &mut free, &outputs(0.5, 0.5, 0.0, 0.0, 1.0), DT_S), Moved::Moved);
        assert_eq!(free.layer, Layer3::Front);
        move_animal(&w, &mut free, &outputs(0.5, 0.5, 0.0, 0.0, 1.0), DT_S);
        assert_eq!(free.layer, Layer3::Front, "nothing lies before the front");
        for want in [Layer3::Rock, Layer3::Back, Layer3::Back] {
            move_animal(&w, &mut free, &outputs(0.5, 0.5, 0.0, 0.0, 0.0), DT_S);
            assert_eq!(free.layer, want);
        }
        move_animal(&w, &mut free, &outputs(0.5, 0.5, 0.0, 0.0, 0.5), DT_S);
        assert_eq!(free.layer, Layer3::Back, "between 0.25 and 0.75 it stays");
    }

    #[test]
    fn an_animal_at_the_overflow_is_exported() {
        let w = still(crate::testutil::small_world(3));
        let over = w.equip.pumps.iter().find(|p| p.kind == crate::flow::PumpKind::Overflow).unwrap();
        let (x, y) = ((over.x * FINE) as f32 + 1.0, (over.y * FINE) as f32 + 1.0);
        let mut g = Animal { layer: Layer3::Back, ..animal(0, x, y) };
        assert_eq!(move_animal(&w, &mut g, &outputs(0.5, 0.5, 0.0, 0.0, 0.5), DT_S), Moved::Exported);
        let mut r = animal(1, x, y);
        assert_ne!(
            move_animal(&w, &mut r, &outputs(0.5, 0.5, 0.0, 0.0, 0.5), DT_S),
            Moved::Exported,
            "only from the back layer"
        );
    }

    #[test]
    fn a_crawl_slides_along_the_surface_and_heads_the_way_it_went() {
        let w = still(crate::testutil::small_world(3));
        let ((fx, fy), _) = above_rock(&w);
        let mut g = animal(0, fx as f32 + 0.5, fy as f32 + 0.5);
        g.on_surface = true;
        let x0 = g.x;
        // down and to the right: the rock takes the downward part, it crawls on to the right
        assert_eq!(move_animal(&w, &mut g, &outputs(1.0, 1.0, 1.0, 1.0, 0.5), DT_S), Moved::Moved);
        assert!(g.x > x0 + 0.5, "{} to {}", x0, g.x);
        assert!(g.on_surface && matches!(spot(&w, &g), Spot::Surface { .. }));
        assert!(g.heading.cos() > 0.9, "it heads the way it went, to the right: {}", g.heading);
    }

    #[test]
    fn a_blocked_crawl_turns_its_heading() {
        let w = still(crate::testutil::small_world(3));
        let ((fx, fy), _) = above_rock(&w);
        let at = |id: u64| {
            let mut g = animal(id, fx as f32 + 0.5, fy as f32 + 0.5);
            g.on_surface = true;
            g.heading = std::f32::consts::FRAC_PI_2;
            // straight down into the rock
            let m = move_animal(&w, &mut g, &outputs(0.5, 1.0, 1.0, 1.0, 0.5), DT_S);
            (m, g.heading)
        };
        let (_, h) = at(0);
        assert!((h - std::f32::consts::FRAC_PI_2).abs() > 1e-3 && h.is_finite(), "it turns: {h}");
        assert_eq!(at(0).1, h, "the same animal and step, the same turn");
        assert_ne!(at(1).1, h, "another animal, another turn");
    }

    fn jump(dir_x: f32, dir_y: f32) -> [f32; S_OUT] {
        let mut o = outputs(dir_x, dir_y, 0.0, 1.0, 0.5);
        o[SOUT_JUMP] = 1.0;
        o
    }

    #[test]
    fn a_jump_carries_the_animal_its_jump_distance() {
        let w = still(crate::testutil::small_world(3));
        let (fx, fy) = open_water(&w, 5);
        let mut g = animal(0, fx as f32 + 0.5, fy as f32 + 0.5);
        let y0 = g.y;
        assert_eq!(move_animal(&w, &mut g, &jump(0.5, 0.0), DT_S), Moved::Moved);
        let cells = w.animals.defs[0].body.jump_mm / 1000.0 / FINE_M;
        assert!(((y0 - g.y) as f64 - cells).abs() < 1e-4, "{} against {cells}", y0 - g.y);
        assert!(!g.on_surface, "a jump lets go");
        // a short direction still jumps the whole distance
        let mut short = animal(2, fx as f32 + 0.5, fy as f32 + 0.5);
        move_animal(&w, &mut short, &jump(0.5, 0.4), DT_S);
        assert!(((y0 - short.y) as f64 - cells).abs() < 1e-4, "{}", y0 - short.y);
        // 0.5 (every default) is no jump
        let mut idle = animal(1, fx as f32 + 0.5, fy as f32 + 0.5);
        assert_eq!(move_animal(&w, &mut idle, &outputs(0.5, 0.0, 0.0, 0.0, 0.5), DT_S), Moved::Stayed);
    }

    #[test]
    fn a_jump_stops_before_rock_and_the_water_surface() {
        let w = still(crate::testutil::small_world(3));
        let ((fx, fy), _) = above_rock(&w);
        let mut g = animal(0, fx as f32 + 0.5, fy as f32 - 1.5);
        move_animal(&w, &mut g, &jump(0.5, 1.0), DT_S);
        assert!(matches!(spot(&w, &g), Spot::Water | Spot::Surface { .. }), "{:?}", spot(&w, &g));
        assert!(g.y < (fy + 1) as f32, "before the rock");
        let (ox, _) = open_water(&w, 2);
        let mut top = animal(1, ox as f32 + 0.5, 0.5);
        move_animal(&w, &mut top, &jump(0.5, 0.0), DT_S);
        assert!(top.y >= 0.0 && matches!(spot(&w, &top), Spot::Water | Spot::Surface { .. }), "under the surface");
    }

    #[test]
    fn a_jump_in_the_back_layer_at_the_overflow_exports() {
        let w = still(crate::testutil::small_world(3));
        let over = w.equip.pumps.iter().find(|p| p.kind == crate::flow::PumpKind::Overflow).unwrap();
        let (x, y) = ((over.x * FINE) as f32 + 1.0, (over.y * FINE) as f32 + 1.0);
        let mut g = Animal { layer: Layer3::Back, ..animal(0, x, y) };
        assert_eq!(move_animal(&w, &mut g, &jump(0.5, 0.5), DT_S), Moved::Exported);
    }

    #[test]
    fn the_back_layer_has_nothing_to_stand_on() {
        let w = still(crate::testutil::small_world(3));
        let ((sx, sy), _) = above_rock(&w);
        let mut g = Animal { layer: Layer3::Back, ..animal(0, sx as f32 + 0.5, sy as f32 + 0.5) };
        for _ in 0..20 {
            move_animal(&w, &mut g, &outputs(0.5, 1.0, 1.0, 1.0, 0.5), DT_S);
            assert!(!g.on_surface);
        }
        assert!(g.y > sy as f32 + 2.0, "it swims on down where the rock layer has rock");
    }
}
