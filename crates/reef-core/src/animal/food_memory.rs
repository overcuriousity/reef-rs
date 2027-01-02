//! Where and when a fish expects food (design 2026-12-27-stage4-royal-gramma-design.md, section
//! 4). The tank is divided into coarse places and the day into hours that overlap; for each the
//! memory holds how much food the fish expects to see there. Pure functions: no `World`.

use serde::{Deserialize, Serialize};

/// About how long a place is, fine cells (10 cm), and how many there are above each other.
const LONG_FINE: usize = 33;
const HEIGHTS: usize = 3;
const HOURS: usize = 24;
/// How far an hour reaches into its neighbours: the spread of a bell, h.
const SPREAD_H: f64 = 0.6;
/// The share of the way to what it sees that ten minutes of looking move an expectation.
const RATE: f64 = 0.2;
/// How far ahead it looks for food, h, and how finely.
const AHEAD_H: f64 = 0.5;
const AHEAD_PARTS: usize = 5;

/// What a fish expects to see, 0 (nothing) to 1 (more than it can eat), per place and hour.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoodMemory {
    /// The tank's length and height, fine cells.
    long: u16,
    high: u16,
    expected: Vec<f32>,
}

/// How much each hour counts at `hour`, together 1.
fn weights(hour: f64) -> [f64; HOURS] {
    let w: [f64; HOURS] = std::array::from_fn(|i| {
        let d = (hour - i as f64).rem_euclid(24.0);
        let d = d.min(24.0 - d);
        (-d * d / (2.0 * SPREAD_H * SPREAD_H)).exp()
    });
    let sum: f64 = w.iter().sum();
    w.map(|v| v / sum)
}

impl FoodMemory {
    /// The empty memory of a fish in a tank of `long` by `high` fine cells.
    pub fn new(long: usize, high: usize) -> FoodMemory {
        let mut m = FoodMemory { long: long as u16, high: high as u16, expected: Vec::new() };
        m.expected = vec![0.0; m.places() * HOURS];
        m
    }

    fn columns(&self) -> usize {
        ((f64::from(self.long) / LONG_FINE as f64).round() as usize).max(1)
    }

    /// How many places the tank has.
    pub fn places(&self) -> usize {
        self.columns() * HEIGHTS
    }

    /// The middle of `place`, fine cells.
    pub fn middle(&self, place: usize) -> (f32, f32) {
        let (long, high) = self.size();
        (((place % self.columns()) as f32 + 0.5) * long, ((place / self.columns()) as f32 + 0.5) * high)
    }

    /// The length and height of a place, fine cells.
    pub fn size(&self) -> (f32, f32) {
        (f32::from(self.long) / self.columns() as f32, f32::from(self.high) / HEIGHTS as f32)
    }

    /// The place the point (x, y) lies in; one outside the tank lies in the nearest.
    pub fn place_of(&self, x: f32, y: f32) -> usize {
        let (long, high) = self.size();
        let col = ((x / long).max(0.0) as usize).min(self.columns() - 1);
        col + self.columns() * ((y / high).max(0.0) as usize).min(HEIGHTS - 1)
    }

    /// How much food it expects to see at `place` at `hour` of the day.
    pub fn expects(&self, place: usize, hour: f64) -> f32 {
        weights(hour).iter().zip(&self.expected[place * HOURS..]).map(|(w, v)| w * f64::from(*v)).sum::<f64>() as f32
    }

    /// The strongest expectation of each hour in each column of places along the tank, heights together.
    pub fn map(&self) -> Vec<[f32; HOURS]> {
        let mut map = vec![[0.0f32; HOURS]; self.columns()];
        for (i, v) in self.expected.iter().enumerate() {
            let cell = &mut map[i / HOURS % self.columns()][i % HOURS];
            *cell = cell.max(*v);
        }
        map
    }

    /// It looks at `place` for `dt_s` seconds at `hour` and sees `amount` of food, 0 to 1: what it
    /// expects there at this hour moves toward it, up or down.
    pub fn see(&mut self, place: usize, hour: f64, amount: f32, dt_s: f64) {
        let surprise = f64::from(amount.clamp(0.0, 1.0) - self.expects(place, hour));
        let w = weights(hour);
        let by = (1.0 - (1.0 - RATE).powf(dt_s / 600.0)) * surprise / w.iter().map(|v| v * v).sum::<f64>();
        for (v, w) in self.expected[place * HOURS..].iter_mut().zip(w) {
            *v = (f64::from(*v) + by * w).clamp(0.0, 1.0) as f32;
        }
    }

    /// The place with the strongest expectation from `hour` to half an hour later, and how strong
    /// it is; `None` where nothing is expected.
    pub fn best(&self, hour: f64) -> Option<(usize, f32)> {
        self.best_by(hour, |_| 1.0)
    }

    /// The same with what it expects at each place times `counts` of it.
    pub fn best_by(&self, hour: f64, counts: impl Fn(usize) -> f32) -> Option<(usize, f32)> {
        let most = |place: usize| {
            (0..=AHEAD_PARTS).map(|i| self.expects(place, hour + AHEAD_H * i as f64 / AHEAD_PARTS as f64)).fold(0.0, f32::max)
        };
        (0..self.places()).map(|p| (p, most(p) * counts(p))).max_by(|a, b| a.1.total_cmp(&b.1)).filter(|b| b.1 > 0.0)
    }

    /// Whether it is the memory of a tank of `long` by `high` fine cells with every number in its
    /// range.
    pub fn check(&self, long: usize, high: usize) -> Result<(), String> {
        let fits = usize::from(self.long) == long && usize::from(self.high) == high && long > 0 && high > 0;
        if !fits || self.expected.len() != self.places() * HOURS || !self.expected.iter().all(|v| (0.0..=1.0).contains(v)) {
            return Err("a fish's memory of food has a number missing or out of range".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Days of looking at the places 2 and 9 from 8:00 to 19:00, a minute at a time; at place 2
    /// food lies from `at` for a quarter of an hour.
    fn days(m: &mut FoodMemory, n: usize, at: Option<f64>) {
        for minute in (0..n).flat_map(|_| 8 * 60..19 * 60) {
            let hour = f64::from(minute) / 60.0;
            let food = at.is_some_and(|a| (a..a + 0.25).contains(&hour));
            m.see(2, hour, if food { 0.9 } else { 0.0 }, 60.0);
            m.see(9, hour, 0.0, 60.0);
        }
    }

    #[test]
    fn it_learns_the_hour_and_the_place() {
        let mut m = FoodMemory::new(216, 200);
        assert_eq!(m.places(), 21);
        days(&mut m, 14, Some(10.0));
        let (place, strong) = m.best(9.75).unwrap();
        assert_eq!(place, 2);
        assert!(strong > 5.0 * m.expects(2, 14.0) && strong > 0.03, "{strong} at the meal, {} at 14:00", m.expects(2, 14.0));
        assert_eq!(m.expects(9, 10.0), 0.0);
        m.check(216, 200).unwrap();
    }

    #[test]
    fn it_forgets_what_stops_coming() {
        let mut m = FoodMemory::new(216, 200);
        days(&mut m, 14, Some(10.0));
        let before = m.expects(2, 10.0);
        days(&mut m, 7, None);
        assert!(m.expects(2, 10.0) < 0.5 * before);
    }

    #[test]
    fn an_empty_memory_expects_nothing() {
        assert_eq!(FoodMemory::new(150, 200).best(10.0), None);
    }

    #[test]
    fn midnight_is_no_edge() {
        let mut m = FoodMemory::new(150, 200);
        (0..10).for_each(|_| m.see(4, 23.8, 1.0, 60.0));
        assert!((m.expects(4, 0.2) - m.expects(4, 23.8)).abs() < 0.3 * m.expects(4, 23.8));
    }

    #[test]
    fn a_place_holds_its_middle() {
        let m = FoodMemory::new(150, 200);
        for p in 0..m.places() {
            let (x, y) = m.middle(p);
            assert_eq!(m.place_of(x, y), p);
        }
        assert_eq!((m.place_of(-3.0, -1.0), m.place_of(900.0, 900.0)), (0, m.places() - 1));
    }

    #[test]
    fn a_wrong_memory_is_named() {
        let m = FoodMemory::new(150, 200);
        assert!(m.check(151, 200).is_err());
        let mut bad = m.clone();
        bad.expected[3] = f32::NAN;
        assert!(bad.check(150, 200).is_err());
    }
}
