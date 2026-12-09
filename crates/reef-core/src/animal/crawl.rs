//! How a forager moves (framework design, section 4): crawling on the inside of the front pane,
//! onto it and off it, between the rock and the front layer where the face continues, and
//! sinking when it lets go and cannot swim. Everything else is `motion::move_animal`.

use crate::animal::brain::{S_OUT, SOUT_CROSS, SOUT_DIR_X, SOUT_DIR_Y, SOUT_HOLD, SOUT_SPEED};
use crate::animal::motion::{Moved, move_animal};
use crate::animal::senses::{Spot, face_spot, glass_slot, where_is};
use crate::animal::{Forager, Layer3};
use crate::config::FINE_M;
use crate::world::World;

/// The longest part of a move, fine cells (as `motion`'s).
const PART_CELLS: f64 = 0.5;
/// The most parts a move is taken in.
const MOST_PARTS: usize = 1000;

/// The glass slot before a place of the front layer (`None` beyond the tank).
fn glass_at(w: &World, x: f64, y: f64) -> Option<usize> {
    if x < 0.0 || y < 0.0 { None } else { glass_slot(w, x as usize, y as usize) }
}

fn spot_at(w: &World, layer: Layer3, x: f64, y: f64) -> Spot {
    if x < 0.0 || y < 0.0 { Spot::Outside } else { where_is(w, layer, x as usize, y as usize) }
}

/// The direction outputs 0 and 1 ask for (each from 0 to 1, 0.5 = none), at most of length 1.
fn direction(out: &[f32; S_OUT]) -> ([f64; 2], f64) {
    let mut dir = [2.0 * out[SOUT_DIR_X] as f64 - 1.0, 2.0 * out[SOUT_DIR_Y] as f64 - 1.0];
    let len = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
    if len > 1.0 {
        dir = [dir[0] / len, dir[1] / len];
    }
    (dir, len)
}

/// A forager whose glass tile has closed (sand, rock or a coral grew behind the pane) leaves the
/// pane for the nearest water above it in the front layer's column, or else the rock layer's
/// water at its place; it stays where it is if there is none.
fn off_a_closed_tile(w: &World, f: &mut Forager) {
    f.on_glass = false;
    f.a.on_surface = false;
    let (x, y0) = (f.a.x as f64, f.a.y as f64);
    let open = |s: Spot| matches!(s, Spot::Water | Spot::Surface { .. });
    if open(spot_at(w, Layer3::Front, x, y0)) {
        return;
    }
    let mut y = y0.floor();
    while y >= 0.0 {
        if open(spot_at(w, Layer3::Front, x, y)) {
            f.a.y = (y + 0.5) as f32;
            return;
        }
        y -= 1.0;
    }
    if open(spot_at(w, Layer3::Rock, x, y0)) {
        f.a.layer = Layer3::Rock;
    }
}

/// Moves a forager through one step of `dt_s` seconds by its outputs `out`
/// (`forager::to_outputs`), in this order:
///
/// 1. On the glass: where its tile is closed, or it lets go (output 4 at most 0.5), it leaves the
///    pane and goes on as an animal in the front layer's water. Asked backwards (output 6 below
///    0.25) where the front cell behind it is water or a surface, it steps off into the front
///    layer, holding. Otherwise it crawls on the pane at output 2 times its crawling speed in
///    the direction of outputs 0 and 1, in parts of at most half a fine cell, stopping before a
///    fine cell it cannot stand on, with no current.
/// 2. Onto the glass: in the front layer, holding (output 4 above 0.5) and asked frontwards
///    (output 6 above 0.75), where the pane before its cell can be stood on.
/// 3. Between the rock's face and the front layer, holding: on a surface of the front layer and
///    asked backwards where the rock behind has a standable face (`senses::face_spot`), it
///    steps onto the face; on the face and asked frontwards where the front layer's fine cell
///    at its place is water or a surface, it steps off into the front layer, holding where
///    there is a surface (never straight onto the glass). Between the rock and the front
///    layer, holding: asked frontwards or backwards where the other layer's fine cell at its
///    place is a surface (front rock or sand continuing the rock layer's face), it changes
///    layer and keeps holding.
/// 4. Otherwise `move_animal`; then an animal that holds nothing and cannot swim sinks by its
///    species' `sink_speed`, in parts, stopping on the first surface and before rock, sand,
///    coral and the bottom.
///
/// `blocked` is set when output 2 asked for more than 0.1 and its place did not change.
pub fn move_forager(w: &World, f: &mut Forager, out: &[f32; S_OUT], dt_s: f64) -> Moved {
    let Some(def) = w.animals.defs.get(f.a.species as usize) else { return Moved::Stayed };
    let before = (f.a.x, f.a.y, f.a.layer, f.on_glass, f.a.on_face);
    let holds = out[SOUT_HOLD] > 0.5;
    let cross = out[SOUT_CROSS];
    let moved = 'm: {
        // 1. on the glass
        if f.on_glass {
            let (x0, y0) = (f.a.x as f64, f.a.y as f64);
            if glass_at(w, x0, y0).is_none() {
                off_a_closed_tile(w, f);
            } else if !holds {
                f.on_glass = false;
                f.a.on_surface = false;
            } else if cross < 0.25 {
                if matches!(spot_at(w, Layer3::Front, x0, y0), Spot::Water | Spot::Surface { .. }) {
                    f.on_glass = false;
                    f.a.on_surface = matches!(spot_at(w, Layer3::Front, x0, y0), Spot::Surface { .. });
                }
                break 'm Moved::Stayed;
            } else {
                let (dir, len) = direction(out);
                let speed = out[SOUT_SPEED].clamp(0.0, 1.0) as f64 * def.body.speed_crawl;
                if speed > 0.0 && len > 0.0 {
                    f.a.heading = dir[1].atan2(dir[0]) as f32;
                }
                let (dx, dy) = (dir[0] * speed * dt_s / FINE_M, dir[1] * speed * dt_s / FINE_M);
                let parts = ((dx.abs().max(dy.abs()) / PART_CELLS).ceil() as usize).clamp(1, MOST_PARTS);
                let (mut x, mut y) = (x0, y0);
                for i in 1..=parts {
                    let (nx, ny) = (x0 + dx * i as f64 / parts as f64, y0 + dy * i as f64 / parts as f64);
                    if glass_at(w, nx as f32 as f64, ny as f32 as f64).is_none() {
                        break;
                    }
                    (x, y) = (nx, ny);
                }
                (f.a.x, f.a.y) = (x as f32, y as f32);
                f.a.on_surface = true;
                break 'm Moved::Moved;
            }
        }
        let (x0, y0) = (f.a.x as f64, f.a.y as f64);
        // 2. onto the glass
        if f.a.layer == Layer3::Front && holds && cross > 0.75 && glass_at(w, x0, y0).is_some() {
            f.on_glass = true;
            f.a.on_surface = true;
            break 'm Moved::Moved;
        }
        // 3. between the rock's face and the front layer, holding
        let face_here = matches!(
            if x0 < 0.0 || y0 < 0.0 { Spot::Outside } else { face_spot(w, x0 as usize, y0 as usize) },
            Spot::Surface { .. }
        );
        if holds && f.a.layer == Layer3::Front && cross < 0.25 && face_here
            && matches!(spot_at(w, Layer3::Front, x0, y0), Spot::Surface { .. })
        {
            (f.a.layer, f.a.on_face, f.a.on_surface) = (Layer3::Rock, true, true);
            break 'm Moved::Moved;
        }
        if holds && f.a.on_face && cross > 0.75 && face_here {
            let front = spot_at(w, Layer3::Front, x0, y0);
            if matches!(front, Spot::Water | Spot::Surface { .. }) {
                (f.a.layer, f.a.on_face) = (Layer3::Front, false);
                f.a.on_surface = matches!(front, Spot::Surface { .. });
                break 'm Moved::Moved;
            }
        }
        // between the rock and the front layer, holding
        let other = match f.a.layer {
            Layer3::Rock if cross > 0.75 => Some(Layer3::Front),
            Layer3::Front if cross < 0.25 => Some(Layer3::Rock),
            _ => None,
        };
        if let Some(to) = other
            && holds
            && matches!(spot_at(w, f.a.layer, x0, y0), Spot::Surface { .. })
            && matches!(spot_at(w, to, x0, y0), Spot::Surface { .. })
        {
            f.a.layer = to;
            f.a.on_surface = true;
            break 'm Moved::Moved;
        }
        // 4. as any animal, then sinking
        let m = move_animal(w, &mut f.a, out, dt_s);
        if m == Moved::Exported {
            break 'm Moved::Exported;
        }
        if !f.a.on_surface && def.body.speed_swim <= 0.0 && def.body.sink_speed > 0.0 {
            let (x, y0) = (f.a.x as f64, f.a.y as f64);
            let dy = def.body.sink_speed * dt_s / FINE_M;
            let parts = ((dy / PART_CELLS).ceil() as usize).clamp(1, MOST_PARTS);
            let mut y = y0;
            for i in 1..=parts {
                let ny = y0 + dy * i as f64 / parts as f64;
                match spot_at(w, f.a.layer, x, ny as f32 as f64) {
                    Spot::Water => y = ny,
                    Spot::Surface { .. } => {
                        y = ny;
                        break;
                    }
                    Spot::Solid | Spot::Coral | Spot::Outside => break,
                }
            }
            f.a.y = y as f32;
            f.a.on_surface = holds
                && f.a.layer != Layer3::Back
                && matches!(spot_at(w, f.a.layer, x, y), Spot::Surface { .. });
        }
        m
    };
    let after = (f.a.x, f.a.y, f.a.layer, f.on_glass, f.a.on_face);
    f.blocked = out[SOUT_SPEED] > 0.1 && (after.0, after.1) == (before.0, before.1);
    match moved {
        Moved::Exported => Moved::Exported,
        _ if after == before => Moved::Stayed,
        _ => Moved::Moved,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::senses::tests::{above_rock, open_face, open_front_cell, open_water};
    use crate::animal::senses::face_spot;
    use crate::animal::tests::forager;
    use crate::config::{DT_S, FINE};
    use crate::current::Current;
    use crate::grid::CellKind;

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

    /// The lowest fine cell of front water right above front sand, away from the side panes.
    fn above_front_sand(w: &World) -> (usize, usize) {
        let f = &w.front;
        for ey in 0..f.h - 1 {
            for ex in 2..f.w - 2 {
                if f.kind(ex, ey) == CellKind::Water && f.kind(ex, ey + 1) != CellKind::Water {
                    return (ex * FINE + 1, (ey + 1) * FINE - 1);
                }
            }
        }
        panic!("no front sand under water")
    }

    #[test]
    fn a_crawler_climbs_from_the_front_onto_the_glass_and_back() {
        let w = still(crate::testutil::small_world(7));
        let (fx, fy) = open_front_cell(&w);
        let mut f = forager(0, fx as f32 + 0.5, fy as f32 + 0.5);
        f.a.layer = Layer3::Front;
        move_forager(&w, &mut f, &outputs(0.5, 0.5, 0.0, 1.0, 1.0), DT_S);
        assert!(f.on_glass && f.a.layer == Layer3::Front && f.a.on_surface);
        // it crawls on the pane with no current and stays on it
        move_forager(&w, &mut f, &outputs(1.0, 0.5, 1.0, 1.0, 0.5), DT_S);
        assert!(f.on_glass && f.a.x > fx as f32 + 0.5);
        move_forager(&w, &mut f, &outputs(0.5, 0.5, 0.0, 1.0, 0.0), DT_S);
        assert!(!f.on_glass && f.a.layer == Layer3::Front, "back into the front layer");
    }

    #[test]
    fn a_crawler_on_a_closed_tile_drops_into_the_front_water() {
        let w = still(crate::testutil::small_world(7));
        let (sx, sy) = above_front_sand(&w);
        // standing on the pane before the sand below the water
        let mut f = forager(0, sx as f32 + 0.5, sy as f32 + 2.5);
        (f.a.layer, f.on_glass) = (Layer3::Front, true);
        assert_eq!(glass_slot(&w, sx, sy + 2), None);
        move_forager(&w, &mut f, &outputs(0.5, 0.5, 0.0, 1.0, 0.5), DT_S);
        assert!(!f.on_glass);
        let spot = where_is(&w, f.a.layer, f.a.x as usize, f.a.y as usize);
        assert!(matches!(spot, Spot::Water | Spot::Surface { .. }), "{spot:?}");
    }

    #[test]
    fn a_crawler_on_the_glass_stops_at_a_closed_tile() {
        let w = still(crate::testutil::small_world(7));
        let (sx, sy) = above_front_sand(&w);
        let mut f = forager(0, sx as f32 + 0.5, sy as f32 - 3.5);
        (f.a.layer, f.on_glass) = (Layer3::Front, true);
        for _ in 0..200 {
            move_forager(&w, &mut f, &outputs(0.5, 1.0, 1.0, 1.0, 0.5), DT_S);
            assert!(f.on_glass && glass_slot(&w, f.a.x as usize, f.a.y as usize).is_some(), "at {} {}", f.a.x, f.a.y);
        }
        assert!(f.blocked && f.a.y as usize == sy, "it waits on the last open fine cell: {}", f.a.y);
    }

    #[test]
    fn a_snail_that_lets_go_sinks() {
        let w = still(crate::testutil::small_world(7));
        let (fx, fy) = open_water(&w, 3);
        let mut f = forager(0, fx as f32 + 0.5, fy as f32 + 0.5);
        f.a.on_surface = false;
        let dt = 0.01;
        let y0 = f.a.y;
        move_forager(&w, &mut f, &outputs(0.5, 0.5, 0.0, 0.0, 0.5), dt);
        let sink = w.animals.defs[1].body.sink_speed;
        assert!(((f.a.y - y0) as f64 - sink * dt / FINE_M).abs() < 1e-4, "{}", f.a.y - y0);
        // a whole step carries it down onto the rock or sand below, never into it
        for _ in 0..5 {
            move_forager(&w, &mut f, &outputs(0.5, 0.5, 0.0, 1.0, 0.5), DT_S);
        }
        assert!(matches!(where_is(&w, f.a.layer, f.a.x as usize, f.a.y as usize), Spot::Surface { .. }));
        assert!(f.a.on_surface, "it holds where it lands");
    }

    #[test]
    fn a_crawler_crosses_from_rock_to_front_where_the_face_continues() {
        let w = still(crate::testutil::small_world(7));
        let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
        let both = (0..fw * fh).map(|i| (i % fw, i / fw)).find(|&(x, y)| {
            matches!(where_is(&w, Layer3::Rock, x, y), Spot::Surface { slot } if slot != usize::MAX)
                && matches!(where_is(&w, Layer3::Front, x, y), Spot::Surface { slot } if slot != usize::MAX)
        });
        let (x, y) = both.expect("a face that both layers share");
        let mut f = forager(0, x as f32 + 0.5, y as f32 + 0.5);
        move_forager(&w, &mut f, &outputs(0.5, 0.5, 0.0, 1.0, 1.0), DT_S);
        assert!(f.a.layer == Layer3::Front && f.a.on_surface && !f.on_glass);
        move_forager(&w, &mut f, &outputs(0.5, 0.5, 0.0, 1.0, 0.0), DT_S);
        assert_eq!(f.a.layer, Layer3::Rock);
        // not where the front layer has nothing to stand on
        let ((rx, ry), _) = above_rock(&w);
        if !matches!(where_is(&w, Layer3::Front, rx, ry), Spot::Surface { .. }) {
            let mut g = forager(1, rx as f32 + 0.5, ry as f32 + 0.5);
            move_forager(&w, &mut g, &outputs(0.5, 0.5, 0.0, 1.0, 1.0), DT_S);
            assert_eq!(g.a.layer, Layer3::Rock);
        }
    }

    #[test]
    fn a_snail_steps_between_the_front_sand_and_the_face() {
        let w = still(crate::testutil::small_world(7));
        let ((fx, fy), face) = open_face(&w);
        let (ex, ey) = (fx / FINE, fy / FINE);
        // front sand below the face's lower fine row, so the snail stands on it before the face
        let (gw, gh) = (w.front.w, w.front.h);
        let mut kinds: Vec<CellKind> = (0..gw * gh).map(|i| w.front.kind(i % gw, i / gw)).collect();
        kinds[(ey + 1) * gw + ex] = CellKind::Sand;
        let mut w = w;
        w.front = crate::grid::Grid::new(gw, gh, kinds);
        let (sx, sy) = (fx as f32 + 0.5, (fy + 1) as f32 + 0.5);
        let mut f = forager(0, sx, sy);
        (f.a.layer, f.a.on_surface) = (Layer3::Front, true);
        assert!(matches!(where_is(&w, Layer3::Front, fx, fy + 1), Spot::Surface { .. }));
        // backwards, holding: onto the face behind it
        move_forager(&w, &mut f, &outputs(0.5, 0.5, 0.0, 1.0, 0.0), DT_S);
        assert!(f.a.on_face && f.a.layer == Layer3::Rock && f.a.on_surface && !f.on_glass);
        assert_eq!(face_spot(&w, f.a.x as usize, f.a.y as usize), Spot::Surface { slot: face });
        // frontwards, holding: off the face into the front layer, holding, not onto the glass
        move_forager(&w, &mut f, &outputs(0.5, 0.5, 0.0, 1.0, 1.0), DT_S);
        assert!(!f.a.on_face && f.a.layer == Layer3::Front && f.a.on_surface && !f.on_glass);
    }
}
