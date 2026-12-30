//! The early learning test of the royal gramma (stage 4, part 2; `docs/gates-stage4.md`), on demand
//! only; never part of the normal suite.

use reef_core::animal::{Forager, gramma};
use reef_core::config::STEPS_PER_DAY;
use reef_core::equipment::Command;
use reef_core::fields::Field;
use reef_core::world::World;
use reef_core::{Params, WorldConfig};
use serde_json::json;

/// The number `name` in the environment, or `d`.
fn number(name: &str, d: u64) -> u64 {
    std::env::var(name).map_or(d, |v| v.parse().unwrap_or_else(|_| panic!("{name} is a number")))
}

/// 10 and 25 cm in fine cells of 3 mm.
const SPOT_FINE: f32 = 100.0 / 3.0;
const HOLE_FINE: f32 = 250.0 / 3.0;
const MEALS_H: [f64; 2] = [10.0, 16.0];

/// One fish of `SEED` (13) for `DAYS` (21), one JSON line a day into `OUT`; with `MEMORY=0` its
/// memory stays empty. The last day is without food.
#[test]
#[ignore = "the learning test: runs whole tank days"]
fn learning_test() {
    use std::io::Write;
    let (seed, days, remembers) = (number("SEED", 13), number("DAYS", 21), number("MEMORY", 1) == 1);
    let mut out = std::fs::File::create(std::env::var("OUT").expect("OUT")).expect("a file to write");
    let full = WorldConfig::reference(seed);
    let cfg = WorldConfig { length_cells: full.length_cells / 2, ..full };
    let mut w = World::create_without_rock_polyps(cfg, Params::default_params(), 0).expect("a tank");
    w.animals.foragers.clear(); // a young snail the rock may bring
    assert!(w.animals.polyps.is_empty());
    let (ring, half) = (f32::from(w.food.ring), w.grid.h as f32);
    let far = |c: gramma::Cell| (2.0 * f32::from(c.1) + 1.0 - ring).hypot(2.0 * f32::from(c.2) + 1.0);
    let holes = gramma::holes(&w).into_iter().filter(|h| (2.0 * f32::from(h.1.1) + 1.0 - ring).abs() >= HOLE_FINE);
    let (slot, door) = holes.min_by(|a, b| far(a.1).total_cmp(&far(b.1))).expect("a hole");
    let id = gramma::add(&mut w, slot).expect("a fish");
    let carbon = |f: &Forager| f.a.carbon();
    let start_c = carbon(w.animals.foragers.last().expect("the fish"));
    let grams = 0.1 * start_c / w.params.equipment.food_c / MEALS_H.len() as f64;
    let times_s = MEALS_H.map(|h| (h * 3600.0) as u32).to_vec();
    w.apply(Command::SetFeeder { times_s, grams }).expect("a feeder");
    let start = w.inventory();
    for day in 1..=days {
        if day == days {
            w.apply(Command::SetFeeder { times_s: Vec::new(), grams }).expect("a feeder");
        }
        let begun = std::time::Instant::now();
        // steps at the spot and all steps: before meals, and at other lit hours; per half hour of the
        // day the steps at the spot, and the steps of each thing it does
        let (mut before, mut other) = ([0u32; 2], [0u32; 2]);
        let (mut spot, mut doing, mut hidden) = ([0u32; 48], [[0u32; 5]; 48], [0u32; 48]);
        for _ in 0..STEPS_PER_DAY {
            w.step();
            let hour = f64::from(w.clock.second_of_day(w.step)) / 3600.0;
            let lit = w.lamp_at(w.step).iter().sum::<f64>() > 10.0;
            for c in w.animals.foragers.iter_mut().filter_map(|f| f.fish.as_mut()) {
                c.remembers = remembers;
            }
            let Some(f) = w.animals.foragers.iter().find(|f| f.a.id == id) else { continue };
            let c = f.fish.as_ref().expect("a fish");
            let there = (f.a.x - ring).abs() <= SPOT_FINE && f.a.y < half;
            let bin = (hour * 2.0) as usize % 48;
            spot[bin] += u32::from(there);
            hidden[bin] += u32::from(c.hidden);
            doing[bin][c.doing as usize] += 1;
            let of = if MEALS_H.iter().any(|m| (m - 0.5..*m).contains(&hour)) {
                &mut before
            } else if lit && MEALS_H.iter().all(|m| (m - hour).abs() >= 2.0) {
                &mut other
            } else {
                continue;
            };
            of[0] += u32::from(there);
            of[1] += 1;
        }
        w.drain_events();
        let fish = w.animals.foragers.iter().find(|f| f.a.id == id);
        let ring_place = |c: &gramma::FishState| c.memory.place_of(ring, 0.0);
        let line = json!({
            "seed": seed, "memory": remembers, "day": day, "wall_s": begun.elapsed().as_secs_f64(), "drift": w.drift_since(start),
            "home_kept": fish.and_then(|f| f.fish.as_ref()).map(|c| c.home == Some(slot)), "ring_fine": ring, "door": [door.1, door.2], "door_fine": far(door), "grams": grams, "tan": w.conc_pool()[Field::Tan as usize],
            "alive": fish.is_some(), "carbon": fish.map(carbon), "start_c": start_c, "reserve": fish.map(|f| f.a.reserve / f.a.c), "harm": fish.map(|f| f.a.harm),
            "before": before, "other": other, "spot_by_half_hour": spot.to_vec(), "hidden_by_half_hour": hidden.to_vec(), "doing_by_half_hour": doing.to_vec(),
            "expects_at_ring": fish.and_then(|f| f.fish.as_ref()).map(|c| (0..24).map(|h| c.memory.expects(ring_place(c), f64::from(h))).collect::<Vec<_>>()),
            "best_9_30": fish.and_then(|f| f.fish.as_ref()).and_then(|c| c.memory.best(9.5)), "ring_place": fish.and_then(|f| f.fish.as_ref()).map(|c| ring_place(c)),
        });
        writeln!(out, "{line}").expect("written");
    }
    assert!(w.drift_since(start) < 1e-6, "the books close");
}
