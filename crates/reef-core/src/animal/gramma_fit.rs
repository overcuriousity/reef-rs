//! The first grammas' network (stage 4, design 2026-12-27-stage4-royal-gramma-design.md, section
//! 4): fish on the written behaviour (`gramma::seed_rule`) are watched in a tank and a network is
//! fitted to what they chose, as the crab's (`crab_fit`), with the same gate. Run on demand by `reef
//! seed-gramma`; the program ships the result (`animals/gramma/stock.bin`) and what fish of another
//! tank met (`samples.bin`), on which the gate is checked.

use crate::animal::crab::SEED_DAY_LIGHT;
use crate::animal::crab_fit::{Kind, Sample};
use crate::animal::crab_net::N_CIN;
use crate::animal::gramma::{self, *};
use crate::rng::Rng;
use crate::world::World;

/// Puts `fish` grammas on the written behaviour into holes all over the rock, steps the world
/// `steps` steps, and returns what each met and the rule's choice there once a minute.
pub fn record(w: &mut World, fish: usize, steps: u64) -> Vec<Sample> {
    let holes = gramma::holes(w);
    for i in 0..fish {
        let slot = holes[(2 * i + 1) * holes.len() / (2 * fish)].0;
        gramma::add(w, slot).expect("a fish");
        w.animals.foragers.last_mut().expect("it").fish.as_mut().expect("a fish").written = true;
    }
    let mut all = Vec::new();
    for _ in 0..steps {
        w.step();
        if w.step.is_multiple_of(6) {
            let cache = w.build_cache();
            let seen = w.animals.foragers.iter().filter_map(|f| gramma::sense(w, &cache, f));
            all.extend(seen.map(|x| (x, seed_rule(&x).opt())));
        }
    }
    all
}

/// Where the choice matters most: food or prey in sight or food expected, by day, the light coming or going, and a person it is
/// shy of.
pub const HARD: [(&str, Kind); 5] = [
    ("food in sight", |x| x[GIN_FOOD] > SEED_FOOD && x[GIN_LIGHT] > SEED_DAY_LIGHT),
    ("food expected", |x| x[GIN_EXPECT] > SEED_EXPECT && x[GIN_LIGHT] > SEED_DAY_LIGHT),
    ("prey in sight", |x| x[GIN_PREY] > SEED_PREY && x[GIN_LIGHT] > SEED_DAY_LIGHT),
    ("dusk or dawn", |x| x[GIN_LIGHT] > 0.0 && x[GIN_LIGHT] < 3.0 * SEED_DAY_LIGHT),
    ("shy of who is there", |x| x[GIN_SHY] > SEED_SHY && x[GIN_LIGHT] > SEED_DAY_LIGHT),
];

/// Whether the choice at `x` matters most (`HARD`).
pub fn hard(x: &[f32; N_CIN]) -> bool {
    HARD.iter().any(|(_, is)| is(x))
}

/// `samples`, each followed by the same place met with another reserve and gut, at another thing,
/// one in three each with other food in sight, another expectation, other prey and a person there, and the rule's
/// choice then: a fish meets food for minutes of its day only.
pub fn varied(samples: &[Sample]) -> Vec<Sample> {
    let mut rng = Rng::new(0xF154, 1, 0);
    let mut out = Vec::with_capacity(2 * samples.len());
    for &(x, opt) in samples {
        out.push((x, opt));
        let mut y = x;
        let mut u = || rng.unit() as f32;
        (y[GIN_RESERVE], y[GIN_GUT], y[GIN_SINCE_MEAL]) = (u(), u(), u());
        if u() < 1.0 / 3.0 {
            (y[GIN_FOOD], y[GIN_FOOD_DISTANCE]) = (u(), u());
        }
        if u() < 1.0 / 3.0 {
            (y[GIN_EXPECT], y[GIN_EXPECT_DISTANCE]) = (u(), u());
            (y[GIN_EXPECT_X], y[GIN_EXPECT_Y]) = (2.0 * u() - 1.0, 2.0 * u() - 1.0);
        }
        if u() < 1.0 / 3.0 {
            y[GIN_PREY] = u();
        }
        if u() < 1.0 / 3.0 {
            y[GIN_SHY] = u();
        }
        y[GIN_DOING..GIN_DOING + Doing::ALL.len()].fill(0.0);
        y[GIN_DOING + (u() * Doing::ALL.len() as f32) as usize % Doing::ALL.len()] = 1.0;
        out.push((y, seed_rule(&y).opt()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::crab_fit::{AGREE, AGREE_HARD, agreement};

    #[test]
    fn watched_fish_follow_the_rule() {
        let mut w = crate::testutil::small_world(3);
        w.shift_clock(12 * 3600);
        let all = record(&mut w, 2, 12);
        assert_eq!(all.len(), 4, "two fish, two minutes");
        let more = varied(&[all[0]; 100]);
        assert_eq!(more.len(), 200);
        assert!(more.iter().all(|(x, opt)| seed_rule(x).opt() == *opt));
        for (what, is) in HARD[..3].iter().chain(&HARD[4..]) {
            assert!(more.iter().filter(|(x, _)| is(x)).count() > 15, "{what}");
        }
    }

    /// The gate of the shipped network, on fish it was not fitted to.
    #[test]
    fn the_shipped_network_agrees_with_the_written_behaviour() {
        let samples: Vec<Sample> = postcard::from_bytes(include_bytes!("../../animals/gramma/samples.bin")).unwrap();
        assert!(samples.len() >= 2_000 && samples.iter().all(|(x, opt)| seed_rule(x).opt() == *opt), "{}", samples.len());
        let def = &crate::animal::species::built_in_animals()[6];
        let g = starting_genome(def, def.gramma.as_ref().unwrap().seed);
        let of_hard: Vec<Sample> = samples.iter().copied().filter(|(x, _)| hard(x)).collect();
        assert!(of_hard.len() >= 200, "{}", of_hard.len());
        let (all, hard) = (agreement(&g, &samples), agreement(&g, &of_hard));
        assert!(all >= AGREE && hard >= AGREE_HARD, "{all:.3} of all, {hard:.3} of the hard ones");
        // and with a person there, of whom it is more or less shy
        let mut rng = Rng::new(7, 0, 0);
        let with: Vec<Sample> = samples.iter().step_by(4).map(|(x, _)| {
            let mut x = *x;
            x[GIN_SHY] = rng.unit() as f32;
            (x, seed_rule(&x).opt())
        }).collect();
        let of_shy: Vec<Sample> = with.iter().copied().filter(|(x, _)| HARD[4].1(x)).collect();
        let (all, shy) = (agreement(&g, &with), agreement(&g, &of_shy));
        assert!(of_shy.len() >= 200 && all >= AGREE && shy >= AGREE, "{all:.3} of all, {shy:.3} of {} shy ones", of_shy.len());
    }
}
