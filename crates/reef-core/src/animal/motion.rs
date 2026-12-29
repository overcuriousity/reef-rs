//! How an animal moves (design section 4): carried by the current and its own swimming in open
//! water, crawling along a surface it holds, crossing between the layers where it asks to, leaving through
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

/// Where a crossing in depth takes an animal: its layer, whether on the face, whether on a
/// surface.
type Landing = (Layer3, bool, bool);

/// Where an animal at (x, y) crossing frontwards (`front`) or backwards lands, if it can
/// (design 2026-12-09, depth crossing). `crawling`: it holds a surface (or the face); `holds`:
/// it wants to hold. The back layer is closed to animals from the rock layer.
fn landing(w: &World, g: &Animal, front: bool, crawling: bool, holds: bool) -> Option<Landing> {
    let (x, y) = (g.x as f64, g.y as f64);
    let surface = |l: Layer3| matches!(spot_at(w, l, x, y), Spot::Surface { .. });
    let open = |l: Layer3| matches!(spot_at(w, l, x, y), Spot::Water | Spot::Surface { .. });
    let face = || matches!(face_at(w, x, y), Spot::Surface { .. });
    if crawling {
        return match (g.on_face, g.layer, front) {
            // the face's foot on a front-layer surface
            (true, _, true) => surface(Layer3::Front).then_some((Layer3::Front, false, true)),
            (true, _, false) => None,
            (false, Layer3::Rock, true) => surface(Layer3::Front).then_some((Layer3::Front, false, true)),
            (false, Layer3::Front, false) if surface(Layer3::Rock) => Some((Layer3::Rock, false, true)),
            (false, Layer3::Front, false) if face() => Some((Layer3::Rock, true, true)),
            _ => None,
        };
    }
    let into = |l: Layer3| open(l).then(|| (l, false, holds && surface(l)));
    match (g.layer, front) {
        (Layer3::Rock, true) => into(Layer3::Front),
        (Layer3::Front, false) if open(Layer3::Rock) => into(Layer3::Rock),
        // touching the face behind: it settles if it wants to hold
        (Layer3::Front, false) if holds && face() => Some((Layer3::Rock, true, true)),
        (Layer3::Back, true) => into(Layer3::Rock),
        _ => None,
    }
}

/// Crosses an animal between the layers when it asks to (output 6 above 0.75 frontwards, below
/// 0.25 backwards) and `landing` lets it, at once (design 2026-12-09, depth crossing: an animal
/// crosses because it wants to; the page draws the way across). Returns whether it crossed.
fn cross_depth(w: &World, g: &mut Animal, out: &[f32; S_OUT], wants_hold: bool) -> bool {
    let cross = out[SOUT_CROSS];
    let front = if cross > 0.75 {
        true
    } else if cross < 0.25 {
        false
    } else {
        return false;
    };
    let (x, y) = (g.x as f64, g.y as f64);
    let crawling =
        g.on_face || (wants_hold && g.layer != Layer3::Back && matches!(spot_at(w, g.layer, x, y), Spot::Surface { .. }));
    match landing(w, g, front, crawling, wants_hold) {
        Some((layer, face, surface)) => {
            (g.layer, g.on_face, g.on_surface) = (layer, face, surface);
            true
        }
        None => false,
    }
}

/// Moves an animal through one step of `dt_s` seconds by its rule's outputs `out`.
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
/// - On the face and letting go or jumping, it goes into the front layer's water at its place
///   and moves on as any swimmer in this step.
/// - A face that closed under it lets it go (`off_a_closed_face`).
///
/// - Crossing between the layers is taken first (`cross_depth`; design 2026-12-09, depth
///   crossing): asked frontwards (output 6 above 0.75) or backwards (below 0.25), it crosses at
///   once where `landing` lets it (the same x and y); the back layer is closed to animals from
///   the rock layer.
/// - One that does not ask to cross may be carried between the front and the rock layer by
///   the water's depth flow and turbulence (`drift::carried_across`): same x and y, free.
/// - An animal holding a surface (output 4 above 0.5 on a surface; never in the back layer)
///   crawls at output 2 times its species' crawling speed, in the direction of outputs 0 and
///   1 (each from 0 to 1, 0.5 = none), staying on surfaces, with no drift: what the surface
///   refuses of a part of the move it drops (sliding along it), its heading becomes the way it
///   went, and held back to less than half its way it turns at random (design 2026-12-09).
/// - Otherwise it is carried by the current of its layer at its cell plus its own swimming at
///   output 2 times its swimming speed, and then takes the water's turbulent step there
///   (`drift::turbulent_step`; not in a jump, nor in the back layer).
/// - A jump (output 7 above 0.5) lets go of any surface and moves it its species' `jump_mm` in
///   the direction of outputs 0 and 1 at once, in place of its swimming: it takes milliseconds, so the
///   current does not hold it back. Landing on a surface it clings there; in open water the
///   current then carries it for the step.
/// - A move is taken in parts of at most half a fine cell and stops before rock, sand, coral,
///   the glass and the water's surface.
/// - An animal in the back layer within one environment cell of the overflow leaves the tank.
pub fn move_animal(w: &World, g: &mut Animal, out: &[f32; S_OUT], dt_s: f64) -> Moved {
    let Some(def) = w.animals.defs.get(g.species as usize) else { return Moved::Stayed };
    let before = (g.x, g.y, g.layer, g.on_face);
    let jumps = out[SOUT_JUMP] > 0.5;
    let wants_hold = out[SOUT_HOLD] > 0.5 && !jumps;

    // on the face: a closed face lets it go; letting go puts it into the front layer's water
    if g.on_face {
        if !matches!(face_at(w, g.x as f64, g.y as f64), Spot::Surface { .. }) {
            off_a_closed_face(w, g);
        } else if !wants_hold {
            (g.on_face, g.on_surface, g.layer) = (false, false, Layer3::Front);
        }
    }
    // depth: crossing between the layers when it asks to; one that does not ask may be carried
    // across by the water (`drift::carried_across`), keeping its place and staying free
    let asks = !(0.25..=0.75).contains(&out[SOUT_CROSS]);
    cross_depth(w, g, out, wants_hold);
    if !asks && let Some(to) = crate::animal::drift::carried_across(w, g, dt_s) {
        (g.layer, g.on_surface, g.on_face) = (to, false, false);
    }

    let (x0, y0) = (g.x as f64, g.y as f64);
    let on_face = g.on_face;
    let holds = |layer: Layer3| {
        on_face
            || (wants_hold && layer != Layer3::Back && matches!(spot_at(w, layer, x0, y0), Spot::Surface { .. }))
    };

    // the move
    let crawling = holds(g.layer);
    let mut dir = [2.0 * out[SOUT_DIR_X] as f64 - 1.0, 2.0 * out[SOUT_DIR_Y] as f64 - 1.0];
    let len = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
    if len > 1.0 || (jumps && len > 0.0) {
        dir = [dir[0] / len, dir[1] / len];
    }
    let scale = crate::animal::body::speed_scale(g.c, def.body.c_adult);
    let speed = out[SOUT_SPEED].clamp(0.0, 1.0) as f64
        * scale
        * if crawling { def.body.speed_crawl } else { def.body.speed_swim };
    // a jump is its whole distance at once, in place of its swimming
    let leaps = jumps && len > 0.0;
    let speed = if leaps { def.body.jump_mm / 1000.0 / dt_s } else { speed };
    let swim_v = [dir[0] * speed, dir[1] * speed];
    if speed > 0.0 && len > 0.0 && !crawling {
        g.heading = dir[1].atan2(dir[0]) as f32;
    }
    let (mut x, mut y) = (x0, y0);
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
    let (dx, dy) = if crawling {
        let (dx, dy) = (swim_v[0] * dt_s / FINE_M, swim_v[1] * dt_s / FINE_M);
        let parts = ((dx.abs().max(dy.abs()) / PART_CELLS).ceil() as usize).clamp(1, MOST_PARTS);
        let (px, py) = (dx / parts as f64, dy / parts as f64);
        for _ in 0..parts {
            let tries = [(px, py), (px, 0.0), (0.0, py)];
            match tries
                .iter()
                .filter(|&&(sx, sy)| sx != 0.0 || sy != 0.0)
                .find_map(|&(sx, sy)| ok(face, x + sx, y + sy).map(|f| (sx, sy, f)))
            {
                Some((sx, sy, f)) => (x, y, face) = (x + sx, y + sy, f),
                None => break,
            }
        }
        (dx, dy)
    } else {
        // Swimmers resample the local current at every sub-step (step <= PART_CELLS fine cells)
        // and slide along glass/rock/coral walls instead of freezing against a boundary.
        const MAX_SWIM_SUBSTEPS: usize = 4000;
        let mut t_left = dt_s;
        if leaps {
            let (jx, jy) = (swim_v[0] * dt_s / FINE_M, swim_v[1] * dt_s / FINE_M);
            let parts = ((jx.abs().max(jy.abs()) / PART_CELLS).ceil() as usize).clamp(1, MOST_PARTS);
            let (px, py) = (jx / parts as f64, jy / parts as f64);
            for _ in 0..parts {
                let tries = [(px, py), (px, 0.0), (0.0, py)];
                match tries
                    .iter()
                    .filter(|&&(ax, ay)| ax != 0.0 || ay != 0.0)
                    .find_map(|&(ax, ay)| ok(face, x + ax, y + ay).map(|f| (ax, ay, f)))
                {
                    Some((ax, ay, f)) => (x, y, face) = (x + ax, y + ay, f),
                    None => break,
                }
            }
            if layer != Layer3::Back && matches!(spot_at(w, layer, x, y), Spot::Surface { .. }) {
                t_left = 0.0;
            }
        }
        let swim_v = if leaps { [0.0; 2] } else { swim_v };
        for _ in 0..MAX_SWIM_SUBSTEPS {
            if t_left <= 1e-12 {
                break;
            }
            let ex = (x.max(0.0) as usize / FINE).min(w.grid.w.saturating_sub(1));
            let ey = (y.max(0.0) as usize / FINE).min(w.grid.h.saturating_sub(1));
            let c = current_of(w, layer, ex, ey);
            let vx = swim_v[0] + c[0] as f64;
            let vy = swim_v[1] + c[1] as f64;
            let vmax = vx.abs().max(vy.abs());
            if vmax <= 1e-12 {
                break;
            }
            let sub_dt = (PART_CELLS * FINE_M / vmax).min(t_left);
            let (sx, sy) = (vx * sub_dt / FINE_M, vy * sub_dt / FINE_M);
            let tries = [(sx, sy), (sx, 0.0), (0.0, sy)];
            match tries
                .iter()
                .filter(|&&(ax, ay)| ax != 0.0 || ay != 0.0)
                .find_map(|&(ax, ay)| ok(face, x + ax, y + ay).map(|f| (ax, ay, f)))
            {
                Some((ax, ay, f)) => {
                    (x, y, face) = (x + ax, y + ay, f);
                    t_left -= sub_dt;
                }
                None => break,
            }
        }
        // the water's turbulence (`drift`): one random step from the eddy viscosity where the
        // current has carried it, taken in parts and sliding as the current's move; not in a
        // jump, nor in the back layer
        if !jumps && layer != Layer3::Back {
            let (tx, ty) = crate::animal::drift::turbulent_step_at(w, g.id, layer, x, y, dt_s);
            if tx != 0.0 || ty != 0.0 {
                let parts = ((tx.abs().max(ty.abs()) / PART_CELLS).ceil() as usize).clamp(1, MOST_PARTS);
                let (px, py) = (tx / parts as f64, ty / parts as f64);
                for _ in 0..parts {
                    let tries = [(px, py), (px, 0.0), (0.0, py)];
                    match tries
                        .iter()
                        .filter(|&&(ax, ay)| ax != 0.0 || ay != 0.0)
                        .find_map(|&(ax, ay)| ok(face, x + ax, y + ay).map(|f| (ax, ay, f)))
                    {
                        Some((ax, ay, f)) => (x, y, face) = (x + ax, y + ay, f),
                        None => break,
                    }
                }
            }
        }
        (x - x0, y - y0)
    };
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
        // no turbulence: the test pins the current's own carrying (`a_ring_...` the turbulence)
        w.current.nu_t.iter_mut().for_each(|nu| *nu = 0.0);
        let (fx, fy) = open_water(&w, 5);
        let mut g = animal(0, fx as f32 + 0.5, fy as f32 + 0.5);
        let (x0, y0) = (g.x, g.y);
        move_animal(&w, &mut g, &outputs(1.0, 1.0, 0.0, 0.0, 0.5), DT_S);
        assert!(((g.x - x0) as f64 * FINE_M - v[0] as f64 * DT_S).abs() < 1e-6);
        assert!(((g.y - y0) as f64 * FINE_M - v[1] as f64 * DT_S).abs() < 1e-6);
        assert_eq!(g.layer, Layer3::Rock, "nothing crosses from the rock into the back layer");
    }

    #[test]
    fn crossing_layers_goes_where_the_other_layer_is_open() {
        let w = still(crate::testutil::small_world(3));
        let (fx, fy) = open_water(&w, 2);
        assert_eq!(where_is(&w, Layer3::Front, fx, fy), Spot::Water);
        let mut free = animal(1, fx as f32 + 0.5, fy as f32 + 0.5);
        assert_eq!(move_animal(&w, &mut free, &outputs(0.5, 0.5, 0.0, 0.0, 1.0), DT_S), Moved::Moved);
        assert_eq!(free.layer, Layer3::Front);
        move_animal(&w, &mut free, &outputs(0.5, 0.5, 0.0, 0.0, 1.0), DT_S);
        assert_eq!(free.layer, Layer3::Front, "nothing lies before the front");
        move_animal(&w, &mut free, &outputs(0.5, 0.5, 0.0, 0.0, 0.0), DT_S);
        assert_eq!(free.layer, Layer3::Rock);
        move_animal(&w, &mut free, &outputs(0.5, 0.5, 0.0, 0.0, 0.0), DT_S);
        assert_eq!(free.layer, Layer3::Rock, "the back layer is closed to animals");
        move_animal(&w, &mut free, &outputs(0.5, 0.5, 0.0, 0.0, 0.5), DT_S);
        assert_eq!(free.layer, Layer3::Rock, "not swimming and not asking, it stays");
        // an animal left in the back layer (an old tank) can come back
        let mut back = Animal { layer: Layer3::Back, ..animal(2, fx as f32 + 0.5, fy as f32 + 0.5) };
        move_animal(&w, &mut back, &outputs(0.5, 0.5, 0.0, 0.0, 1.0), DT_S);
        assert_eq!(back.layer, Layer3::Rock);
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
    fn a_jump_gets_away_against_the_current() {
        // a current of 5 cm/s, far faster than a jump's 8 mm spread over the step
        let w = with_current(crate::testutil::small_world(7), |_, _| [-0.05, 0.0, 0.0], 0.0);
        let f = w.grid.h * FINE;
        let floor = |x: usize| (0..f).find(|&y| matches!(where_is(&w, Layer3::Rock, x, y), Spot::Surface { .. }));
        let level = |x: usize| floor(x).filter(|&y| (0..4).all(|k| matches!(where_is(&w, Layer3::Rock, x + k, y), Spot::Surface { .. })));
        let x = (2..w.grid.w * FINE - 6).find(|&x| level(x).is_some()).expect("a level stretch");
        let mut g = animal(0, x as f32 + 0.5, level(x).unwrap() as f32 + 0.5);
        move_animal(&w, &mut g, &jump(1.0, 0.5), DT_S);
        let cells = w.animals.defs[0].body.jump_mm / 1000.0 / FINE_M;
        assert!((f64::from(g.x) - (x as f64 + 0.5) - cells).abs() < 0.01, "{} from {x}", g.x);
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

    /// Letting go of the face, a copepod and a forager alike fall into the front water before
    /// it (design 2026-12-09, depth crossing: fix (a) removed).
    #[test]
    fn letting_go_of_the_face_puts_it_in_the_front_water() {
        let w = still(crate::testutil::small_world(3));
        let (ex, ey) = rock_top_with_face(&w);
        let (x, y) = ((ex * FINE) as f32 + 0.5, (ey * FINE) as f32 + 1.5);
        for mut g in [animal(0, x, y), crate::animal::tests::forager(0, x, y).a] {
            (g.on_face, g.on_surface) = (true, true);
            move_animal(&w, &mut g, &outputs(0.5, 0.5, 0.0, 0.0, 0.5), DT_S);
            assert!(!g.on_face && g.layer == Layer3::Front && !g.on_surface);
            assert_eq!(where_is(&w, Layer3::Front, g.x as usize, g.y as usize), Spot::Water);
        }
    }

    /// A copepod swimming free in front with the rock layer's water behind it stays in front
    /// unless it crosses (fix (b) removed).
    #[test]
    fn a_free_copepod_in_front_stays_unless_it_crosses() {
        let w = still(crate::testutil::small_world(3));
        let (ex, ey) = rock_top_with_face(&w);
        let mut g = animal(0, (ex * FINE) as f32 + 0.5, (ey * FINE) as f32 - 1.5);
        g.layer = Layer3::Front;
        move_animal(&w, &mut g, &outputs(0.5, 0.5, 0.0, 0.0, 0.5), DT_S);
        assert_eq!(g.layer, Layer3::Front);
    }

    #[test]
    fn a_swimmer_in_front_lands_on_the_face_when_it_crosses_back_holding() {
        let w = still(crate::testutil::small_world(3));
        let (ex, ey) = rock_top_with_face(&w);
        let mut g = animal(0, (ex * FINE) as f32 + 0.5, (ey * FINE) as f32 + 1.5);
        g.layer = Layer3::Front;
        let mut free = g.clone();
        move_animal(&w, &mut g, &outputs(0.5, 0.5, 0.0, 1.0, 0.0), DT_S);
        assert!(g.on_face && g.layer == Layer3::Rock && g.on_surface);
        assert!(matches!(spot_of_animal(&w, &g), Spot::Surface { .. }));
        // one that does not hold touches the face and stays in front
        move_animal(&w, &mut free, &outputs(0.5, 0.5, 0.0, 0.0, 0.0), DT_S);
        assert!(!free.on_face && free.layer == Layer3::Front);
    }

    /// A crawler on the face steps onto a front-layer surface at its foot, and back.
    #[test]
    fn a_crawler_steps_between_the_face_and_the_front_sand_at_its_foot() {
        let w = still(crate::testutil::small_world(3));
        let (ex, ey) = rock_top_with_face(&w);
        let w = with_front_sand(w, ex, ey + 2);
        // the face's lowest fine row before the sand
        let (x, y) = ((ex * FINE) as f32 + 0.5, ((ey + 2) * FINE) as f32 - 0.5);
        assert!(matches!(face_at(&w, x as f64, y as f64), Spot::Surface { .. }));
        assert!(matches!(where_is(&w, Layer3::Front, x as usize, y as usize), Spot::Surface { .. }));
        let mut g = animal(0, x, y);
        (g.on_face, g.on_surface) = (true, true);
        move_animal(&w, &mut g, &outputs(0.5, 0.5, 0.0, 1.0, 1.0), DT_S);
        assert!(!g.on_face && g.layer == Layer3::Front && g.on_surface);
        move_animal(&w, &mut g, &outputs(0.5, 0.5, 0.0, 1.0, 0.0), DT_S);
        assert!(g.on_face && g.layer == Layer3::Rock && g.on_surface);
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

    #[test]
    fn high_flow_swimmer_slides_along_left_wall_and_resamples_current() {
        // Reproduces the prod tank front-left glass copepod pileup:
        // vx = -0.003 m/s (into left glass x=0), vy = -0.06 m/s (upward along wall)
        let mut w = still(crate::testutil::small_world(3));
        w.current.v.iter_mut().for_each(|c| *c = [-0.003, -0.06, 0.0]);
        let mut g = animal(0, 0.05, 30.0);
        g.layer = Layer3::Front;
        g.on_surface = false;
        let y0 = g.y;
        move_animal(&w, &mut g, &outputs(0.5, 0.5, 0.0, 0.0, 0.5), DT_S);
        assert!(g.y < y0 - 5.0, "swimmer pressed against left wall should slide up with vy=-0.06: y0={y0} after={}", g.y);
    }

    /// A world whose current is set to `v` in every slab with eddy viscosity `nu_t`.
    fn with_current(w: World, v: impl Fn(usize, usize) -> [f32; 3], nu_t: f32) -> World {
        let mut w = still(w);
        let (cw, ch) = (w.current.w, w.current.h);
        for s in 0..crate::current::SLABS {
            for y in 0..ch {
                for x in 0..cw {
                    w.current.v[(s * ch + y) * cw + x] = v(x, y);
                    w.current.nu_t[(s * ch + y) * cw + x] = nu_t;
                }
            }
        }
        w
    }

    /// The radii, environment cells from (cx, cy), of 64 front-layer swimmers set on a circle
    /// of 10 cells in water converging on that circle, after 100 neutral steps.
    fn ring_radii(nu_t: f32) -> Vec<f64> {
        let base = crate::testutil::small_world(3);
        // a centre with open front-layer water for 14 cells all round
        let (gw, gh) = (base.grid.w, base.grid.h);
        let room = 14i64;
        let (cx, cy) = (room..gh as i64 - room)
            .flat_map(|y| (room..gw as i64 - room).map(move |x| (x, y)))
            .find(|&(x, y)| {
                (-room..=room).all(|dy| {
                    (-room..=room).all(|dx| base.front.kind((x + dx) as usize, (y + dy) as usize) == CellKind::Water)
                })
            })
            .expect("open front water for the ring");
        let (cxf, cyf) = (cx as f64 + 0.5, cy as f64 + 0.5);
        let mut w = with_current(
            base,
            |x, y| {
                let (dx, dy) = (x as f64 + 0.5 - cxf, y as f64 + 0.5 - cyf);
                let r = (dx * dx + dy * dy).sqrt();
                if r < 1e-9 {
                    return [0.0; 3];
                }
                let u = -0.002 * (r - 10.0) / 10.0;
                [(u * dx / r) as f32, (u * dy / r) as f32, 0.0]
            },
            nu_t,
        );
        let mut swimmers: Vec<Animal> = (0..64)
            .map(|k| {
                let a = std::f64::consts::TAU * k as f64 / 64.0;
                let (ex, ey) = (cxf + 10.0 * a.cos(), cyf + 10.0 * a.sin());
                let mut g = animal(k, (ex * FINE as f64) as f32, (ey * FINE as f64) as f32);
                g.layer = Layer3::Front;
                g
            })
            .collect();
        let neutral = outputs(0.5, 0.5, 0.0, 0.0, 0.5);
        for _ in 0..100 {
            for g in &mut swimmers {
                // (the turbulence also carries some into the rock layer, whose water is the same)
                move_animal(&w, g, &neutral, DT_S);
            }
            w.step += 1;
        }
        swimmers
            .iter()
            .map(|g| {
                let (dx, dy) = (g.x as f64 / FINE as f64 - cxf, g.y as f64 / FINE as f64 - cyf);
                (dx * dx + dy * dy).sqrt()
            })
            .collect()
    }

    #[test]
    fn a_ring_does_not_hold_a_turbulent_swimmer() {
        let held = ring_radii(0.0);
        assert!(held.iter().all(|r| (r - 10.0).abs() <= 1.0), "without turbulence the ring holds: {held:?}");
        let spread = ring_radii(7e-5);
        let mean = spread.iter().sum::<f64>() / spread.len() as f64;
        let sd = (spread.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / spread.len() as f64).sqrt();
        assert!(sd > 3.0, "turbulence spreads the ring: sd {sd} cells");
    }

    #[test]
    fn a_turbulent_step_into_rock_slides_or_stays() {
        // K = 1e-3 m²/s: a step's standard deviation is about 47 fine cells
        let w0 = with_current(crate::testutil::small_world(3), |_, _| [0.0; 3], 7e-4);
        let ((fx, fy), _) = above_rock(&w0);
        let mut w = w0;
        let mut g = animal(5, fx as f32 + 0.5, fy as f32 + 0.5);
        let neutral = outputs(0.5, 0.5, 0.0, 0.0, 0.5);
        let mut moved = 0;
        for _ in 0..200 {
            let before = (g.x, g.y);
            move_animal(&w, &mut g, &neutral, DT_S);
            moved += usize::from((g.x, g.y) != before);
            assert!(!matches!(spot(&w, &g), Spot::Solid | Spot::Coral), "in rock at ({}, {})", g.x, g.y);
            w.step += 1;
        }
        assert!(moved > 100, "the turbulence moves it: {moved} of 200 steps");
    }

    #[test]
    fn turbulent_steps_are_the_same_on_any_thread_count() {
        let start = || {
            let mut w = crate::testutil::small_world(3);
            let (ox, oy) = open_water(&w, 2);
            for k in 0..24u64 {
                let mut g = animal(1000 + k, ox as f32 + 0.5 + (k % 4) as f32, oy as f32 + 0.5 + (k / 4) as f32);
                g.layer = if k % 2 == 0 { Layer3::Front } else { Layer3::Rock };
                w.animals.list.push(g);
            }
            w.animals.next_id = 2000;
            w
        };
        let run = |threads: usize| {
            rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
                let mut w = start();
                for _ in 0..20 {
                    w.step();
                }
                w.to_bytes()
            })
        };
        assert!(start().current.nu_t.iter().any(|&nu| nu > 0.0), "the small world's water is turbulent");
        assert!(run(1) == run(2), "the same tank on 1 and 2 threads");
    }
}
