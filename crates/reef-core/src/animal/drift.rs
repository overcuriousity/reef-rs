//! Carried by the water (plan 2026-12-11, swimmers carried by the water): the two parts of the
//! water an animal adrift feels besides the flat current of its layer.
//!
//! - **Turbulence:** a random step from the eddy viscosity of the solved flow
//!   (`Current::band_nu_t`), with diffusivity `K = nu_t / SC_T`.
//! - **Depth:** being carried between the front and the rock layer by the mean depth flow at
//!   their boundary and the turbulent exchange across it. Never into or out of the back layer
//!   (owner, 2026-12-09: the back layer is closed to animals from the rock layer).
//!
//! Both act on every free swimmer of every species (not on a holder, the face or the back
//! layer); a species' rule decides only its own swimming. The draws come from
//! `rng::hash64(DRIFT_SALT, id, step, k)`, the same on any thread count.

use crate::animal::senses::{Spot, where_is};
use crate::animal::{Animal, Layer3};
use crate::config::{FINE, FINE_M, Layer};
use crate::current::{BACK_SLABS, FRONT_SLABS, ROCK_SLABS};
use crate::rng;
use crate::world::World;

/// The turbulent Schmidt number: eddy viscosity over eddy diffusivity. Tominaga & Stathopoulos
/// 2007, Atmos. Environ. 41:8091, review turbulent Schmidt numbers of 0.2 to 1.3 in CFD of
/// dispersion; 0.7 is the common default (owner decision D1 of the plan, as recommended).
pub const SC_T: f64 = 0.7;

/// The salt of the drift's draws: k = 0 and 1 the turbulent step, 2 the carried crossing.
const DRIFT_SALT: u64 = 0xD41F_7C01;

/// The environment cell of an animal's place.
fn cell_of(w: &World, g: &Animal) -> (usize, usize) {
    let ex = (g.x.max(0.0) as usize / FINE).min(w.grid.w.saturating_sub(1));
    let ey = (g.y.max(0.0) as usize / FINE).min(w.grid.h.saturating_sub(1));
    (ex, ey)
}

/// The eddy diffusivity of a layer's water at environment cell (ex, ey), m²/s: the mean
/// turbulent eddy viscosity over the layer's slabs over `SC_T`. 0 outside the field.
pub fn eddy_diffusivity(w: &World, layer: Layer3, ex: usize, ey: usize) -> f64 {
    let slabs = match layer {
        Layer3::Front => FRONT_SLABS,
        Layer3::Rock => ROCK_SLABS,
        Layer3::Back => BACK_SLABS,
    };
    if ex >= w.current.w || ey >= w.current.h {
        return 0.0;
    }
    w.current.band_nu_t(slabs, ex, ey).max(0.0) as f64 / SC_T
}

/// The turbulent step of an animal adrift over `dt_s` seconds, fine cells along x and y: two
/// independent normal draws (Box–Muller) of standard deviation `sqrt(2 K dt_s) / FINE_M`, with
/// `K` the eddy diffusivity of its layer at its cell. (0, 0) in still water.
pub fn turbulent_step(w: &World, g: &Animal, dt_s: f64) -> (f64, f64) {
    turbulent_step_at(w, g.id, g.layer, g.x as f64, g.y as f64, dt_s)
}

/// `turbulent_step` of the animal `id` in `layer` at fine place (x, y): `move_animal` takes it
/// where the current has carried the animal in the step.
pub(crate) fn turbulent_step_at(w: &World, id: u64, layer: Layer3, x: f64, y: f64, dt_s: f64) -> (f64, f64) {
    let ex = (x.max(0.0) as usize / FINE).min(w.grid.w.saturating_sub(1));
    let ey = (y.max(0.0) as usize / FINE).min(w.grid.h.saturating_sub(1));
    let k = eddy_diffusivity(w, layer, ex, ey);
    if k <= 0.0 || dt_s <= 0.0 {
        return (0.0, 0.0);
    }
    let sd = (2.0 * k * dt_s).sqrt() / FINE_M;
    let u1 = rng::unit(rng::hash64(DRIFT_SALT, id, w.step, 0));
    let u2 = rng::unit(rng::hash64(DRIFT_SALT, id, w.step, 1));
    // 1 - u1 lies in (0, 1], so the logarithm is finite
    let r = (-2.0 * (1.0 - u1).ln()).sqrt();
    let theta = std::f64::consts::TAU * u2;
    (sd * r * theta.cos(), sd * r * theta.sin())
}

/// Whether the water carries a free swimmer across the front/rock boundary in this step of
/// `dt_s` seconds, and into which layer.
///
/// `w_b`, the depth velocity at the boundary (the mean of slabs 2 and 3 at its cell, positive
/// toward the back), carries it at rate `max(0, w_b) / h_front` from the front layer and
/// `max(0, -w_b) / h_rock` from the rock layer; the turbulent exchange adds `K / h²`, `K` the
/// mean eddy diffusivity of both layers at the cell and `h` the layer's depth. It is carried
/// with chance `1 - exp(-rate dt_s)`. None for a holder, an animal on the face, any animal in
/// the back layer, and a crossing whose landing in the other layer is not open water.
pub fn carried_across(w: &World, g: &Animal, dt_s: f64) -> Option<Layer3> {
    if g.on_surface || g.on_face {
        return None;
    }
    let (to, from_front) = match g.layer {
        Layer3::Front => (Layer3::Rock, true),
        Layer3::Rock => (Layer3::Front, false),
        Layer3::Back => return None,
    };
    let (ex, ey) = cell_of(w, g);
    if ex >= w.current.w || ey >= w.current.h {
        return None;
    }
    let w_b = 0.5 * (w.current.at(2, ex, ey)[2] as f64 + w.current.at(3, ex, ey)[2] as f64);
    let k = 0.5 * (eddy_diffusivity(w, Layer3::Front, ex, ey) + eddy_diffusivity(w, Layer3::Rock, ex, ey));
    let (h, advect) = if from_front {
        (w.cfg.layer_depth_m(Layer::Front), w_b.max(0.0))
    } else {
        (w.cfg.layer_depth_m(Layer::Rock), (-w_b).max(0.0))
    };
    let rate = advect / h + k / (h * h);
    if rate <= 0.0 {
        return None;
    }
    let chance = 1.0 - (-rate * dt_s).exp();
    if rng::unit(rng::hash64(DRIFT_SALT, g.id, w.step, 2)) >= chance {
        return None;
    }
    if g.x < 0.0 || g.y < 0.0 {
        return None;
    }
    matches!(where_is(w, to, g.x as usize, g.y as usize), Spot::Water).then_some(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::senses::tests::open_water;
    use crate::animal::tests::animal;
    use crate::config::DT_S;
    use crate::current::Current;

    /// The small world with still water whose eddy viscosity is `nu_t` everywhere.
    pub(crate) fn turbulent(nu_t: f32) -> World {
        let mut w = crate::testutil::small_world(3);
        w.current = Current::still(w.grid.w, w.grid.h);
        w.current.nu_t.iter_mut().for_each(|nu| *nu = nu_t);
        w
    }

    #[test]
    fn still_water_gives_no_turbulent_step() {
        let w = turbulent(0.0);
        let (ox, oy) = open_water(&w, 2);
        let mut g = animal(1, ox as f32 + 0.5, oy as f32 + 0.5);
        for layer in [Layer3::Front, Layer3::Rock, Layer3::Back] {
            g.layer = layer;
            assert_eq!(turbulent_step(&w, &g, DT_S), (0.0, 0.0));
        }
    }

    #[test]
    fn the_spread_matches_the_diffusivity() {
        let w = turbulent(7e-5);
        let (ox, oy) = open_water(&w, 2);
        let k = 7e-5f32 as f64 / SC_T;
        assert!((k - 1e-4).abs() < 1e-9);
        let n = 2000;
        let want = 2.0 * k * DT_S / (FINE_M * FINE_M);
        for axis in 0..2 {
            let d: Vec<f64> = (0..n)
                .map(|id| {
                    let mut g = animal(id, ox as f32 + 0.5, oy as f32 + 0.5);
                    g.layer = Layer3::Front;
                    let (dx, dy) = turbulent_step(&w, &g, DT_S);
                    if axis == 0 { dx } else { dy }
                })
                .collect();
            let mean = d.iter().sum::<f64>() / n as f64;
            let msd = d.iter().map(|v| v * v).sum::<f64>() / n as f64;
            assert!((msd / want - 1.0).abs() < 0.10, "axis {axis}: msd {msd} against {want}");
            let se = (want / n as f64).sqrt();
            assert!(mean.abs() < 3.0 * se, "axis {axis}: mean {mean}, standard error {se}");
        }
    }

    /// `turbulent(nu_t)` with the depth velocity `w_b` in slabs 2 and 3 everywhere.
    fn deep(nu_t: f32, w_b: f32) -> World {
        let mut w = turbulent(nu_t);
        let (cw, ch) = (w.current.w, w.current.h);
        for s in 2..4 {
            for i in 0..cw * ch {
                w.current.v[s * cw * ch + i][2] = w_b;
            }
        }
        w
    }

    fn free_in(w: &World, id: u64, layer: Layer3) -> Animal {
        let (ox, oy) = open_water(w, 2);
        let mut g = animal(id, ox as f32 + 0.5, oy as f32 + 0.5);
        g.layer = layer;
        g
    }

    #[test]
    fn still_water_carries_nobody_across() {
        let mut w = turbulent(0.0);
        for layer in [Layer3::Front, Layer3::Rock] {
            let g = free_in(&w, 3, layer);
            for _ in 0..1000 {
                assert_eq!(carried_across(&w, &g, DT_S), None);
                w.step += 1;
            }
        }
    }

    #[test]
    fn the_depth_flow_carries_front_swimmers_into_the_rock_layer() {
        let w = deep(0.0, 0.001);
        let h_front = w.cfg.layer_depth_m(Layer::Front);
        let want = 1.0 - (-0.001 / h_front * DT_S).exp();
        let n = 4000u64;
        let carried = (0..n).filter(|&id| carried_across(&w, &free_in(&w, id, Layer3::Front), DT_S) == Some(Layer3::Rock)).count();
        let share = carried as f64 / n as f64;
        assert!((share / want - 1.0).abs() < 0.10, "carried share {share} against {want}");
        assert!((0..n).all(|id| carried_across(&w, &free_in(&w, id, Layer3::Rock), DT_S).is_none()), "none against the flow");
    }

    #[test]
    fn holders_and_the_back_layer_are_never_carried() {
        let mut w = deep(7e-4, 0.01);
        let mut holder = free_in(&w, 1, Layer3::Front);
        holder.on_surface = true;
        let mut on_face = free_in(&w, 2, Layer3::Rock);
        on_face.on_face = true;
        let back = free_in(&w, 3, Layer3::Back);
        let free = free_in(&w, 4, Layer3::Front);
        let mut any = false;
        for _ in 0..1000 {
            for g in [&holder, &on_face, &back] {
                assert_eq!(carried_across(&w, g, DT_S), None);
            }
            any |= carried_across(&w, &free, DT_S).is_some();
            w.step += 1;
        }
        assert!(any, "a free swimmer in the same water is carried");
    }

    #[test]
    fn nobody_is_carried_into_rock() {
        let mut w = deep(7e-4, 0.01);
        let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
        let (fx, fy) = (0..fw * fh)
            .map(|i| (i % fw, i / fw))
            .find(|&(x, y)| where_is(&w, Layer3::Front, x, y) == Spot::Water && where_is(&w, Layer3::Rock, x, y) == Spot::Solid)
            .expect("front water before rock");
        let mut g = animal(9, fx as f32 + 0.5, fy as f32 + 0.5);
        g.layer = Layer3::Front;
        for _ in 0..1000 {
            assert_eq!(carried_across(&w, &g, DT_S), None);
            w.step += 1;
        }
    }

    #[test]
    fn carried_crossing_conserves_the_books() {
        let mut w = crate::testutil::small_world(3);
        let (cw, ch) = (w.current.w, w.current.h);
        for s in 2..4 {
            for i in 0..cw * ch {
                w.current.v[s * cw * ch + i][2] = 0.005;
            }
        }
        let (ox, oy) = open_water(&w, 2);
        for k in 0..24u64 {
            let mut g = animal(100 + k, ox as f32 + 0.5 + (k % 4) as f32, oy as f32 + 0.5 + (k / 4) as f32);
            g.layer = Layer3::Front;
            w.animals.list.push(g);
        }
        w.animals.next_id = 200;
        let start = w.inventory();
        for _ in 0..20 {
            w.step();
        }
        assert!(w.animals.list.iter().any(|a| a.layer == Layer3::Rock), "the depth flow carried some into the rock layer");
        assert!(w.drift_since(start) < 1e-12, "the books close: {}", w.drift_since(start));
    }
}
