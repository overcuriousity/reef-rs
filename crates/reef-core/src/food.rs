//! A meal in the water (stage 4, design 2026-12-27-stage4-royal-gramma-design.md, section 1): it
//! enters at one place, the feeding ring, floats there a while, sinks and drifts, and crumbles
//! into the open water's particles as it goes. What comes to rest becomes detritus where it lies.

use serde::{Deserialize, Serialize};

use crate::animal::Layer3;
use crate::animal::drift::turbulent_step_at;
use crate::animal::senses::{Spot, where_is};
use crate::config::{DT_S, FINE, FINE_M};
use crate::current::FRONT_SLABS;
use crate::fields::Field;
use crate::flow::PumpKind;
use crate::inventory::{Elements, field_elements};
use crate::rng::Rng;
use crate::world::World;

/// Grams of dry food in a morsel, and the most morsels of a meal (author's call and design).
const MORSEL_G: f64 = 0.001;
pub const MOST_MORSELS: usize = 200;
/// How far from the ring's middle a morsel can float, fine cells (author's call: a ring 6 cm wide).
const RING_FINE: f64 = 10.0;
/// Mean and longest time a morsel floats, s (assumption: food soaks before it sinks).
const AFLOAT_S: f64 = 120.0;
const AFLOAT_MOST_S: f64 = 600.0;
/// How fast a soaked morsel sinks, m/s (assumption).
const SINK_M_S: f64 = 0.01;
/// Time in which half a morsel crumbles, s (design).
const HALF_S: f64 = 600.0;
/// A morsel of less carbon than this is gone, mol.
const GONE_C: f64 = 1e-7;
/// The part of a step in which the water carries a morsel at one speed, s.
const PART_S: f64 = 1.0;
const SALT_MEAL: u64 = 0xF00D_0001;
const SALT_DRIFT: u64 = 0xF00D_0002;

/// The particles a morsel crumbles into, in the order of `Morsel::left`.
pub(crate) const PARTICLES: [Field; 3] = [Field::PomC, Field::PomN, Field::PomP];

/// The elements of `left` mol of carbon, nitrogen and phosphorus of food.
pub fn food_elements(left: [f64; 3]) -> Elements {
    let mut e = Elements::default();
    for (f, v) in PARTICLES.into_iter().zip(left) {
        e.add(field_elements(f).scaled(v));
    }
    e
}

/// A piece of food in the front layer's water.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Morsel {
    /// Place in fine cells.
    pub x: f32,
    pub y: f32,
    /// How long it still floats in the ring, s.
    pub afloat_s: f32,
    /// Carbon, nitrogen and phosphorus left in it, mol.
    pub left: [f64; 3],
}

/// Where meals enter and the food that has not crumbled yet. Format 29.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Food {
    /// The middle of the feeding ring, fine cells along the tank.
    pub ring: u16,
    pub morsels: Vec<Morsel>,
}

impl Food {
    pub fn elements(&self) -> Elements {
        self.morsels.iter().fold(Elements::default(), |mut e, m| {
            e.add(food_elements(m.left));
            e
        })
    }

    /// Puts the particles of a meal of `grams`, `amount` of carbon, nitrogen and phosphorus, into
    /// the ring; the draws are those of `seed` and `step`.
    pub fn drop_in(&mut self, grams: f64, amount: [f64; 3], seed: u64, step: u64) {
        let n = ((grams / MORSEL_G).round() as usize).clamp(1, MOST_MORSELS);
        let mut rng = Rng::new(seed ^ SALT_MEAL, step, self.morsels.len() as u64);
        for _ in 0..n {
            self.morsels.push(Morsel {
                x: (f64::from(self.ring) + RING_FINE * (2.0 * rng.unit() - 1.0)).max(0.0) as f32,
                y: 0.5,
                afloat_s: (-AFLOAT_S * (1.0 - rng.unit()).ln()).min(AFLOAT_MOST_S) as f32,
                left: amount.map(|a| a / n as f64),
            });
        }
    }

    /// Names the first morsel whose numbers are none.
    pub fn check(&self) -> Result<(), String> {
        let sound = |m: &Morsel| {
            m.x.is_finite() && m.y.is_finite() && m.afloat_s.is_finite() && m.left.iter().all(|v| v.is_finite() && *v >= 0.0)
        };
        match self.morsels.iter().position(|m| !sound(m)) {
            Some(i) => Err(format!("morsel {i} of the food has a place or amount that is no quantity")),
            None => Ok(()),
        }
    }
}

/// Where a tank's feeding ring floats: over the calmest water of the front layer's surface, 10 cm
/// from both walls and a fifth of the tank's length from the overflow, so that food stays a while
/// and is not lost (author's call).
pub fn ring_place(w: &World) -> u16 {
    let (n, wall) = (w.grid.w, (0.1 / (FINE as f64 * FINE_M)) as usize);
    let overflow = w.equip.pumps.iter().find(|p| p.kind == PumpKind::Overflow).map(|p| p.x as f64);
    let far = |x: &usize| overflow.is_none_or(|o| (*x as f64 - o).abs() >= 0.2 * n as f64);
    let speed = |x: usize| (x.saturating_sub(3)..=(x + 3).min(n - 1)).map(|i| w.current.band_speed(FRONT_SLABS, i, 1, None)).sum::<f32>();
    let place = (wall..n.saturating_sub(wall)).filter(far).min_by(|&a, &b| speed(a).total_cmp(&speed(b)));
    (place.unwrap_or(n / 2) * FINE) as u16
}

impl World {
    /// A step of the food in the water: what floats waits in the ring, what has soaked sinks and is
    /// carried by the front layer's water; all of it crumbles into the open water's particles.
    /// What comes to rest on rock or sand becomes particles there.
    pub(crate) fn food_turn(&mut self) {
        let pom = PARTICLES.map(|f| f as usize);
        let crumbles = 1.0 - 0.5f64.powf(DT_S / HALF_S);
        let mut morsels = std::mem::take(&mut self.food.morsels);
        let mut i = 0u64;
        morsels.retain_mut(|m| {
            i += 1;
            let mut to_pool = m.left.map(|v| v * crumbles);
            let mut lies = None;
            if m.afloat_s > 0.0 {
                m.afloat_s -= DT_S as f32;
            } else {
                lies = sink(self, m, i);
            }
            let gone = m.left[0] - to_pool[0] < GONE_C;
            if gone {
                to_pool = m.left;
            }
            for k in 0..3 {
                m.left[k] -= to_pool[k];
                self.pool[pom[k]] += to_pool[k];
            }
            if let (Some(slot), false) = (lies, gone) {
                for k in 0..3 {
                    self.pore.f[pom[k]][slot] += m.left[k];
                }
            }
            !gone && lies.is_none()
        });
        self.food.morsels = morsels;
    }
}

/// Moves the soaked morsel `m`, the `i`th, through a step; the slot it comes to rest on, if it does.
fn sink(w: &World, m: &mut Morsel, i: u64) -> Option<usize> {
    let at = |x: f64, y: f64| if x < 0.0 || y < 0.0 { Spot::Outside } else { where_is(w, Layer3::Front, x as usize, y as usize) };
    let open = |x: f64, y: f64| matches!(at(x, y), Spot::Water | Spot::Surface { .. });
    let (mut x, mut y) = (f64::from(m.x), f64::from(m.y));
    let mut lies = None;
    for part in 0..(DT_S / PART_S) as u64 {
        let (ex, ey) = ((x as usize / FINE).min(w.grid.w - 1), (y as usize / FINE).min(w.grid.h - 1));
        let v = w.current.band_vector(FRONT_SLABS, ex, ey);
        let (tx, ty) = turbulent_step_at(w, SALT_DRIFT ^ (i << 8 | part), Layer3::Front, x, y, PART_S);
        let dx = f64::from(v[0]) * PART_S / FINE_M + tx;
        let dy = (f64::from(v[1]) + SINK_M_S) * PART_S / FINE_M + ty;
        let bits = dx.abs().max(dy.abs()).ceil().max(1.0);
        let (sx, sy) = (dx / bits, dy / bits);
        for _ in 0..bits as usize {
            if open(x + sx, y + sy) {
                (x, y) = (x + sx, y + sy);
                continue;
            }
            if sy > 0.0 && !open(x, y + sy) {
                if let Spot::Surface { slot } = at(x, y) && slot != usize::MAX {
                    lies = Some(slot);
                    break;
                }
            }
            if open(x + sx, y) {
                x += sx;
            } else if open(x, y + sy) {
                y += sy;
            } else {
                break;
            }
        }
        if lies.is_some() {
            break;
        }
    }
    (m.x, m.y) = (x as f32, y as f32);
    lies
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::equipment::Command;

    fn fed(grams: f64) -> World {
        let mut w = crate::testutil::small_world(3);
        w.apply(Command::Feed { grams }).unwrap();
        w
    }

    #[test]
    fn a_meal_starts_in_the_ring() {
        let empty = crate::testutil::small_world(3);
        let w = fed(0.05);
        assert_eq!(w.food.morsels.len(), 50, "one a milligram");
        let c = 0.05 * w.params.equipment.food_c;
        assert!((w.food.elements().c - 0.8 * c).abs() < 1e-12);
        let dissolved = w.pool[Field::DomLC as usize] - empty.pool[Field::DomLC as usize];
        assert!((dissolved - 0.2 * c).abs() < 1e-12);
        assert_eq!(w.pool[Field::PomC as usize], empty.pool[Field::PomC as usize]);
        assert!(w.food.morsels.iter().all(|m| (m.x - f32::from(w.food.ring)).abs() <= 13.0 && m.y < 1.0));
        assert_eq!(fed(0.5).food.morsels.len(), 200);
        assert_eq!(fed(0.0002).food.morsels.len(), 1);
        assert!(w.drift_since(empty.inventory()) < 1e-12);
    }

    #[test]
    fn food_sinks_and_crumbles() {
        let mut w = fed(0.05);
        let (before, start) = (w.inventory(), w.food.elements().c);
        for _ in 0..12 {
            w.food_turn();
        }
        assert!(w.food.morsels.iter().any(|m| m.afloat_s > 0.0), "some still float after two minutes");
        assert!(w.food.morsels.iter().any(|m| m.y > 5.0), "others have sunk");
        for _ in 12..60 {
            w.food_turn();
        }
        assert!(w.food.elements().c < 0.51 * start, "half has crumbled in ten minutes, or lies");
        for _ in 0..600 {
            w.food_turn();
        }
        assert!(w.food.morsels.is_empty());
        assert!(w.drift_since(before) < 1e-12);
        w.food.check().unwrap();
    }

    #[test]
    fn the_ring_keeps_off_the_overflow_and_the_walls() {
        let w = crate::testutil::small_world(3);
        let (ring, long) = (f64::from(w.food.ring), (w.grid.w * FINE) as f64);
        assert!(ring >= 31.0 && ring <= long - 31.0, "{ring} of {long}");
        let overflow = w.equip.pumps.iter().find(|p| p.kind == PumpKind::Overflow).unwrap();
        assert!((ring - (overflow.x * FINE) as f64).abs() >= 0.2 * long - 1.0);
    }

    #[test]
    fn food_in_closed_water_still_crumbles() {
        let mut w = fed(0.01);
        let before = w.inventory();
        // the ring's water filled with rock
        let kinds = vec![crate::grid::CellKind::Rock; w.front.w * w.front.h];
        let front = std::mem::replace(&mut w.front, crate::grid::Grid::new(w.grid.w, w.grid.h, kinds));
        for _ in 0..700 {
            w.food_turn();
        }
        w.front = front;
        assert!(w.food.morsels.is_empty() && w.drift_since(before) < 1e-12);
    }
}
