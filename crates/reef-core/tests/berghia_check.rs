//! The early learning test of the nudibranch Berghia (part 2; `docs/gates-berghia.md`), on demand
//! only; never part of the normal suite.

use reef_core::animal::sting_memory::SIZES;
use reef_core::animal::{Layer3, berghia, berghia_fit};
use reef_core::config::STEPS_PER_DAY;
use reef_core::fields::Field;
use reef_core::world::World;
use reef_core::{Params, WorldConfig};
use serde_json::json;

/// The number `name` in the environment, or `d`.
fn number(name: &str, d: u64) -> u64 {
    std::env::var(name).map_or(d, |v| v.parse().unwrap_or_else(|_| panic!("{name} is a number")))
}

/// One slug of `SEED` (13) for `DAYS` (10) among nine anemones, three of each size, all put in fresh every
/// noon; one JSON line a day, from noon to noon, into `OUT`. With `MEMORY=0` its memory stays empty.
#[test]
#[ignore = "the learning test: runs whole tank days"]
fn learning_test() {
    use std::io::Write;
    let (seed, days, remembers) = (number("SEED", 13), number("DAYS", 10), number("MEMORY", 1) == 1);
    let mut out = std::fs::File::create(std::env::var("OUT").expect("OUT")).expect("a file to write");
    let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed };
    let mut w = World::create_without_rock_polyps(cfg, Params::default_params(), 0).expect("a tank");
    w.animals.foragers.clear(); // a young snail the rock may bring
    w.shift_clock(12 * 3600);
    let feet = berghia_fit::feet(&w, 9);
    let sites = w.rock_sites();
    let (x, y) = sites[sites.len() / 2];
    let id = berghia::add(&mut w, Layer3::Rock, false, x as u16, y as u16).expect("a slug");
    w.animals.foragers.last_mut().expect("it").slug.as_mut().expect("a slug").remembers = remembers;
    let start = w.inventory();
    let mut before = ([0.0; SIZES], [0.0; SIZES], [0u32; SIZES]);
    for day in 1..=days {
        let begun = std::time::Instant::now();
        let stand = berghia_fit::lay_out(&mut w, &feet);
        let (mut doing, mut hidden, mut lit_out) = ([[0u32; 4]; 24], [0u32; 24], 0u32);
        for _ in 0..STEPS_PER_DAY {
            w.step();
            let Some(f) = w.animals.foragers.iter().find(|f| f.a.id == id) else { break };
            let c = f.slug.as_ref().expect("a slug");
            let hour = w.clock.second_of_day(w.step) as usize / 3600;
            doing[hour][c.doing as usize] += 1;
            hidden[hour] += u32::from(c.hidden);
            lit_out += u32::from(!c.hidden && w.lamp_at(w.step).iter().sum::<f64>() > 10.0);
        }
        w.drain_events();
        let slug = w.animals.foragers.iter().find(|f| f.a.id == id);
        let c = slug.and_then(|f| f.slug.as_ref());
        let now = c.map_or(before, |c| (c.ate_c, c.stung, c.stings));
        let ate: Vec<f64> = (0..SIZES).map(|k| now.0[k] - before.0[k]).collect();
        let stung: Vec<f64> = (0..SIZES).map(|k| now.1[k] - before.1[k]).collect();
        let stings: Vec<u32> = (0..SIZES).map(|k| now.2[k] - before.2[k]).collect();
        before = now;
        let line = json!({
            "seed": seed, "memory": remembers, "day": day, "wall_s": begun.elapsed().as_secs_f64(), "drift": w.drift_since(start), "stand": stand,
            "alive": slug.is_some(), "ate_c": ate, "stung": stung, "stings": stings, "c": slug.map(|f| f.a.c), "reserve": slug.map(|f| f.a.reserve / f.a.c),
            "harm": slug.map(|f| f.a.harm), "hurt": c.map(|c| (0..SIZES).map(|k| c.memory.hurt(k)).collect::<Vec<_>>()),
            "tan": w.conc_pool()[Field::Tan as usize], "doing_by_hour": doing.to_vec(), "hidden_by_hour": hidden.to_vec(), "steps_out_in_light": lit_out,
        });
        writeln!(out, "{line}").expect("written");
        if slug.is_none() {
            break;
        }
    }
    assert!(w.drift_since(start) < 1e-6, "the books close");
}
