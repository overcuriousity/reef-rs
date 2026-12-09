//! How an animal moves (design section 4): carried by the current and its own swimming in open
//! water, crawling along a surface it holds, crossing layers in open water, leaving through
//! the overflow.

use crate::animal::brain::{S_OUT, SOUT_CROSS, SOUT_DIR_X, SOUT_DIR_Y, SOUT_HOLD, SOUT_JUMP, SOUT_SPEED};
use crate::animal::senses::{Spot, current_of, face_spot, where_is};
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

/// The rock's face at a place (`senses::face_spot`), `Outside` beyond the tank.
fn face_at(w: &World, x: f64, y: f64) -> Spot {
    if x < 0.0 || y < 0.0 {
        return Spot::Outside;
    }
    face_spot(w, x as usize, y as usize)
}

/// An animal whose face has closed (front sand, rock or a coral now before it) leaves the face
/// for the front layer's water at its place or the nearest above it in that column, or else
/// the rock layer's nearest water or surface within two fine cells (as `crawl`'s
/// `off_a_closed_tile` does for the glass); it stays where it is if there is none.
fn off_a_closed_face(w: &World, g: &mut Animal) {
    g.on_face = false;
    g.on_surface = false;
    let (x, y0) = (g.x as f64, g.y as f64);
    let open = |s: Spot| matches!(s, Spot::Water | Spot::Surface { .. });
    let mut y = y0.floor();
    while y >= 0.0 {
        if open(spot_at(w, Layer3::Front, x, y)) {
            g.layer = Layer3::Front;
            if y < y0.floor() {
                g.y = (y + 0.5) as f32;
            }
            return;
        }
        y -= 1.0;
    }
    for r in 1..=2i32 {
        for (dx, dy) in [(0, -r), (-r, 0), (r, 0), (0, r)] {
            let (nx, ny) = (x.floor() + dx as f64 + 0.5, y0.floor() + dy as f64 + 0.5);
            if open(spot_at(w, Layer3::Rock, nx, ny)) {
                (g.x, g.y) = (nx as f32, ny as f32);
                return;
            }
        }
    }
}

/// The rock layer's water or surface nearest fine cell (x, y), within 8 fine cells, upward
/// first at each distance: the centre of its fine cell.
fn rock_water_near(w: &World, x: f64, y: f64) -> Option<(f64, f64)> {
    let (cx, cy) = (x.floor(), y.floor());
    for r in 1..=8i32 {
        for d in 0..=r {
            for (dx, dy) in [(-d, -r), (d, -r), (-r, -d), (r, -d), (-r, d), (r, d), (-d, r), (d, r)] {
                let (nx, ny) = (cx + dx as f64 + 0.5, cy + dy as f64 + 0.5);
                if matches!(spot_at(w, Layer3::Rock, nx, ny), Spot::Water | Spot::Surface { .. }) {
                    return Some((nx, ny));
                }
            }
        }
    }
    None
}

/// Moves an animal through one step of `dt_s` seconds by its network's outputs `out`.
///
/// The rock is one round surface (owner, 2026-12-09): its top and sides are the rock layer's
/// outline, its front the rock cells' faces (`senses::face_spot`), on which an animal stands
/// with `on_face`:
/// - Holding and crawling in the rock layer, a part of the move into rock with a standable
///   face puts it on the face there instead of being refused.
/// - On the face and holding, a part into another standable face moves over it, a part into
///   the rock layer's water or surface takes it off the face onto that place (the rock's top
///   and sides); coral, covered rock and the tank's edge refuse it (it slides, as on any
///   surface). No current carries it and it does not sink.
/// - On the face and letting go or jumping, a forager goes into the front layer's water at its
///   place, a drifter of the swarm (a species without a forager's brain, which never asks to
///   cross) into the rock layer's water nearest (`rock_water_near`); either moves on as any
///   swimmer in this step.
/// - A drifter swimming free (not holding) in the front layer where the rock layer's water is
///   behind it, not asking to cross (output 6 from 0.25 to 0.75), goes back into the rock layer (owner, 2026-12-09: the face and the front layer
///   must not drain the swarm out of the rock layer).
/// - In the front layer's water where the rock behind has a standable face, crossing backwards
///   (output 6 below 0.25) or holding (output 3 above 0.5, as on any surface it touches), it
///   lands on the face, holding: the way back from the front layer, so a copepod that let go
///   of the face at dusk settles on it again by day (owner, 2026-12-09).
/// - A face that closed under it lets it go (`off_a_closed_face`).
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
    let before = (g.x, g.y, g.layer, g.on_face);
    let jumps = out[SOUT_JUMP] > 0.5;
    let wants_hold = out[SOUT_HOLD] > 0.5 && !jumps;

    // a drifter of the swarm (no forager's brain) never asks to cross: the face and the front
    // layer must not hold it for good (owner, 2026-12-09)
    let drifter = def.forager.is_none();
    // on the face: a closed face lets it go; letting go puts a forager into the front layer's
    // water, a drifter into the rock layer's water nearest
    if g.on_face {
        if !matches!(face_at(w, g.x as f64, g.y as f64), Spot::Surface { .. }) {
            off_a_closed_face(w, g);
        } else if !wants_hold {
            (g.on_face, g.on_surface, g.layer) = (false, false, Layer3::Front);
            if drifter && let Some((nx, ny)) = rock_water_near(w, g.x as f64, g.y as f64) {
                (g.x, g.y, g.layer) = (nx as f32, ny as f32, Layer3::Rock);
            }
        }
    }
    let (x0, y0) = (g.x as f64, g.y as f64);
    let on_face = g.on_face;
    let holds = |layer: Layer3| {
        on_face
            || (wants_hold && layer != Layer3::Back && matches!(spot_at(w, layer, x0, y0), Spot::Surface { .. }))
    };

    // landing on the face from the front layer's water: crossing backwards, or holding as on
    // any surface it touches (the way back from the front layer; owner, 2026-12-09)
    if !holds(g.layer)
        && g.layer == Layer3::Front
        && (out[SOUT_CROSS] < 0.25 || wants_hold)
        && !matches!(spot_at(w, Layer3::Rock, x0, y0), Spot::Water | Spot::Surface { .. })
        && matches!(face_at(w, x0, y0), Spot::Surface { .. })
    {
        (g.layer, g.on_face, g.on_surface) = (Layer3::Rock, true, true);
        return Moved::Moved;
    }

    // a drifter swimming free in the front layer with the rock layer's water behind it, not
    // asking to cross, goes back into the rock layer
    if drifter
        && g.layer == Layer3::Front
        && (0.25..=0.75).contains(&out[SOUT_CROSS])
        && !holds(Layer3::Front)
        && matches!(spot_at(w, Layer3::Rock, x0, y0), Spot::Water | Spot::Surface { .. })
    {
        g.layer = Layer3::Rock;
    }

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
    // whether a place can be taken, and whether it is on the face there
    let layer = g.layer;
    let ok = |face: bool, nx: f64, ny: f64| -> Option<bool> {
        if face {
            if matches!(face_at(w, nx, ny), Spot::Surface { .. }) {
                return Some(true);
            }
            return match spot_at(w, Layer3::Rock, nx, ny) {
                Spot::Water | Spot::Surface { .. } => Some(false),
                _ => None,
            };
        }
        match spot_at(w, layer, nx, ny) {
            Spot::Surface { .. } => Some(false),
            Spot::Water if !crawling => Some(false),
            Spot::Solid if crawling && layer == Layer3::Rock && matches!(face_at(w, nx, ny), Spot::Surface { .. }) => {
                Some(true)
            }
            _ => None,
        }
    };
    let mut face = on_face;
    for _ in 0..parts {
        // a crawler slides along the surface: what the surface refuses of a part, it drops
        let tries: &[(f64, f64)] = if crawling { &[(px, py), (px, 0.0), (0.0, py)] } else { &[(px, py)] };
        match tries
            .iter()
            .filter(|&&(sx, sy)| sx != 0.0 || sy != 0.0)
            .find_map(|&(sx, sy)| ok(face, x + sx, y + sy).map(|f| (sx, sy, f)))
        {
            Some((sx, sy, f)) => (x, y, face) = (x + sx, y + sy, f),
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
    let (fx, fy) = (x as f32 as f64, y as f32 as f64);
    if ok(face, fx, fy) == Some(face) || (!face && matches!(spot_at(w, g.layer, fx, fy), Spot::Water)) {
        (g.x, g.y, g.on_face) = (x as f32, y as f32, face);
    }
    g.on_surface = g.on_face
        || (wants_hold
            && g.layer != Layer3::Back
            && matches!(spot_at(w, g.layer, g.x as f64, g.y as f64), Spot::Surface { .. }));

    if g.layer == Layer3::Back
        && let Some(o) = w.equip.pumps.iter().find(|p| p.kind == crate::flow::PumpKind::Overflow)
    {
        let (ex, ey) = (g.x as f64 / FINE as f64, g.y as f64 / FINE as f64);
        if (ex - (o.x as f64 + 0.5)).abs() <= 1.0 && (ey - (o.y as f64 + 0.5)).abs() <= 1.0 {
            return Moved::Exported;
        }
    }
    if (g.x, g.y, g.layer, g.on_face) == before { Moved::Stayed } else { Moved::Moved }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::Layer3;
    use crate::animal::senses::tests::{above_rock, open_water};
    use crate::animal::senses::{Spot, face_spot, spot_of_animal, where_is};
    use crate::grid::CellKind;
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
        crate::animal::senses::spot_of_animal(w, g)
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

    /// `above_rock`'s fine cell with front sand before the rock below it and its neighbours:
    /// no face to crawl onto there.
    fn above_covered_rock(w: World) -> ((usize, usize), World) {
        let ((fx, fy), _) = above_rock(&w);
        let (ex, ey) = (fx / FINE, fy / FINE + 1);
        let w = (ex.saturating_sub(2)..=ex + 2).fold(w, |w, x| with_front_sand(w, x, ey));
        ((fx, fy), w)
    }

    #[test]
    fn a_crawl_slides_along_the_surface_and_heads_the_way_it_went() {
        // (on rock whose face front sand covers: the rock refuses the downward part there)
        let ((fx, fy), w) = above_covered_rock(still(crate::testutil::small_world(3)));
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
        // (on rock whose face front sand covers: the rock refuses the way down there)
        let ((fx, fy), w) = above_covered_rock(still(crate::testutil::small_world(3)));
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

    /// A rock cell of the rock layer with water above it in the rock layer and water before it
    /// and before the cell above in the front layer, away from the side panes: the rock cell
    /// (environment cells).
    fn rock_top_with_face(w: &World) -> (usize, usize) {
        let (g, f) = (&w.grid, &w.front);
        for ey in 1..g.h {
            for ex in 3..g.w - 3 {
                if g.kind(ex, ey) == CellKind::Rock
                    && g.kind(ex, ey - 1) == CellKind::Water
                    && f.kind(ex, ey) == CellKind::Water
                    && f.kind(ex, ey - 1) == CellKind::Water
                    && g.kind(ex, ey + 1) == CellKind::Rock
                    && f.kind(ex, ey + 1) == CellKind::Water
                {
                    return (ex, ey);
                }
            }
        }
        panic!("no rock top with an open face below it")
    }

    fn with_front_sand(mut w: World, ex: usize, ey: usize) -> World {
        let (gw, gh) = (w.front.w, w.front.h);
        let mut kinds: Vec<CellKind> = (0..gw * gh).map(|i| w.front.kind(i % gw, i / gw)).collect();
        kinds[ey * gw + ex] = CellKind::Sand;
        w.front = crate::grid::Grid::new(gw, gh, kinds);
        w
    }

    #[test]
    fn a_crawler_on_the_rocks_top_crawls_onto_the_face() {
        let w = still(crate::testutil::small_world(3));
        let (ex, ey) = rock_top_with_face(&w);
        // standing in the water just above the rock, holding, crawling down
        let mut g = animal(0, (ex * FINE) as f32 + 0.5, (ey * FINE) as f32 - 0.5);
        g.on_surface = true;
        // (a crawl is about 1.7 fine cells a step: two steps reach the face, not its foot)
        for _ in 0..2 {
            move_animal(&w, &mut g, &outputs(0.5, 1.0, 1.0, 1.0, 0.5), DT_S);
        }
        assert!(g.on_face && g.layer == Layer3::Rock && g.on_surface, "on the face: {} {} from cell {ex} {ey} {:?}", g.x, g.y, g.layer);
        assert!(g.y > (ey * FINE) as f32, "below the rock's top");
        assert!(matches!(face_spot(&w, g.x as usize, g.y as usize), Spot::Surface { .. }));
    }

    #[test]
    fn a_crawler_on_the_face_crawls_back_onto_the_top() {
        let w = still(crate::testutil::small_world(3));
        let (ex, ey) = rock_top_with_face(&w);
        let mut g = animal(0, (ex * FINE) as f32 + 0.5, (ey * FINE) as f32 + 1.5);
        (g.on_face, g.on_surface) = (true, true);
        for _ in 0..20 {
            move_animal(&w, &mut g, &outputs(0.5, 0.0, 1.0, 1.0, 0.5), DT_S);
        }
        assert!(!g.on_face && g.layer == Layer3::Rock, "off the face: {} {}", g.x, g.y);
        assert!(g.y < (ey * FINE) as f32 && g.on_surface, "on the rock's top");
    }

    #[test]
    fn the_face_does_not_continue_under_sand() {
        let w = still(crate::testutil::small_world(3));
        let (ex, ey) = rock_top_with_face(&w);
        let w = with_front_sand(w, ex, ey + 1);
        let mut g = animal(0, (ex * FINE) as f32 + 0.5, (ey * FINE) as f32 + 0.5);
        (g.on_face, g.on_surface) = (true, true);
        for _ in 0..20 {
            move_animal(&w, &mut g, &outputs(0.5, 1.0, 1.0, 1.0, 0.5), DT_S);
            assert!(g.on_face, "still on the face");
            assert!(g.y < ((ey + 1) * FINE) as f32, "never on the covered face: {}", g.y);
        }
    }

    /// A forager (the trochus) letting go of the face falls into the front water before it.
    #[test]
    fn letting_go_of_the_face_puts_it_in_the_front_water() {
        let w = still(crate::testutil::small_world(3));
        let (ex, ey) = rock_top_with_face(&w);
        let mut g = crate::animal::tests::forager(0, (ex * FINE) as f32 + 0.5, (ey * FINE) as f32 + 1.5).a;
        assert!(w.animals.defs[g.species as usize].forager.is_some());
        (g.on_face, g.on_surface) = (true, true);
        move_animal(&w, &mut g, &outputs(0.5, 0.5, 0.0, 0.0, 0.5), DT_S);
        assert!(!g.on_face && g.layer == Layer3::Front && !g.on_surface);
        assert_eq!(where_is(&w, Layer3::Front, g.x as usize, g.y as usize), Spot::Water);
    }

    /// (a) A copepod, which never asks to cross, letting go of the face drops into the rock
    /// layer's water near it, not into the front layer (owner, 2026-12-09: the face drained
    /// the swarm into the front layer).
    #[test]
    fn a_copepod_letting_go_of_the_face_drops_into_the_rock_layers_water() {
        let w = still(crate::testutil::small_world(3));
        let (ex, ey) = rock_top_with_face(&w);
        let mut g = animal(0, (ex * FINE) as f32 + 0.5, (ey * FINE) as f32 + 1.5);
        assert!(w.animals.defs[g.species as usize].forager.is_none());
        (g.on_face, g.on_surface) = (true, true);
        move_animal(&w, &mut g, &outputs(0.5, 0.5, 0.0, 0.0, 0.5), DT_S);
        assert!(!g.on_face && g.layer == Layer3::Rock, "in the rock layer: {:?}", g.layer);
        assert!(matches!(where_is(&w, Layer3::Rock, g.x as usize, g.y as usize), Spot::Water | Spot::Surface { .. }));
        assert!((g.y - ((ey * FINE) as f32 + 1.5)).abs() < 9.0, "near where it was: {}", g.y);
    }

    /// (b, wider) A copepod swimming free in the front layer where the rock layer's water is
    /// behind it goes back into the rock layer; one holding the front glass or sand stays.
    #[test]
    fn a_free_copepod_in_front_goes_back_to_the_rock_layer() {
        let w = still(crate::testutil::small_world(3));
        let (ex, ey) = rock_top_with_face(&w);
        // above the rock's top: water in both layers
        let (x, y) = ((ex * FINE) as f32 + 0.5, (ey * FINE) as f32 - 1.5);
        assert_eq!(where_is(&w, Layer3::Rock, x as usize, y as usize - 1), Spot::Water);
        let mut g = animal(0, x, y);
        g.layer = Layer3::Front;
        move_animal(&w, &mut g, &outputs(0.5, 0.5, 0.0, 0.0, 0.5), DT_S);
        assert_eq!(g.layer, Layer3::Rock, "back in the rock layer");
        let mut f = crate::animal::tests::forager(0, x, y).a;
        f.layer = Layer3::Front;
        move_animal(&w, &mut f, &outputs(0.5, 0.5, 0.0, 0.0, 0.5), DT_S);
        assert_eq!(f.layer, Layer3::Front, "a forager stays in front");
    }

    #[test]
    fn a_swimmer_in_front_lands_on_the_face_when_it_crosses_back() {
        let w = still(crate::testutil::small_world(3));
        let (ex, ey) = rock_top_with_face(&w);
        let mut g = animal(0, (ex * FINE) as f32 + 0.5, (ey * FINE) as f32 + 1.5);
        g.layer = Layer3::Front;
        move_animal(&w, &mut g, &outputs(0.5, 0.5, 0.0, 0.0, 0.0), DT_S);
        assert!(g.on_face && g.layer == Layer3::Rock && g.on_surface);
        assert!(matches!(spot_of_animal(&w, &g), Spot::Surface { .. }));
    }

    /// The way back from the front layer (owner, 2026-12-09, review of the face): an animal
    /// in the front layer's water before a standable face that wants to hold settles on the
    /// face as on any surface it touches, without asking to cross; one that does not hold does
    /// not.
    #[test]
    fn a_holder_in_front_settles_on_the_face_without_crossing() {
        let w = still(crate::testutil::small_world(3));
        let (ex, ey) = rock_top_with_face(&w);
        let mut g = animal(0, (ex * FINE) as f32 + 0.5, (ey * FINE) as f32 + 1.5);
        g.layer = Layer3::Front;
        let mut free = g.clone();
        move_animal(&w, &mut g, &outputs(0.5, 0.5, 0.0, 1.0, 0.5), DT_S);
        assert!(g.on_face && g.layer == Layer3::Rock && g.on_surface, "settled on the face");
        move_animal(&w, &mut free, &outputs(0.5, 0.5, 0.0, 0.0, 0.5), DT_S);
        assert!(!free.on_face && free.layer == Layer3::Front, "a swimmer that does not hold stays in front");
    }

    #[test]
    fn the_current_does_not_move_an_animal_on_the_face() {
        let mut w = crate::testutil::small_world(3);
        w.current.v.iter_mut().for_each(|c| *c = [0.01, 0.01, 0.0]);
        let (ex, ey) = rock_top_with_face(&w);
        let mut g = animal(0, (ex * FINE) as f32 + 0.5, (ey * FINE) as f32 + 1.5);
        (g.on_face, g.on_surface) = (true, true);
        let (x0, y0) = (g.x, g.y);
        assert_eq!(move_animal(&w, &mut g, &outputs(0.5, 0.5, 0.0, 1.0, 0.5), DT_S), Moved::Stayed);
        assert_eq!((g.x, g.y), (x0, y0));
        assert!(g.on_face);
    }

    #[test]
    fn a_covered_face_lets_its_animal_go() {
        let w = still(crate::testutil::small_world(3));
        let (ex, ey) = rock_top_with_face(&w);
        let w = with_front_sand(w, ex, ey);
        let mut g = animal(0, (ex * FINE) as f32 + 0.5, (ey * FINE) as f32 + 1.5);
        (g.on_face, g.on_surface) = (true, true);
        move_animal(&w, &mut g, &outputs(0.5, 0.5, 0.0, 1.0, 0.5), DT_S);
        assert!(!g.on_face, "off the covered face");
        assert!(matches!(spot_of_animal(&w, &g), Spot::Water | Spot::Surface { .. }), "{:?}", spot_of_animal(&w, &g));
    }
}
