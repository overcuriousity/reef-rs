//! Whether hunting moves how readily copepods hide, and what hiding costs them (stage 4, part 4;
//! `docs/gates-stage4.md`), on demand only; never part of the normal suite.

use std::io::Write;

use reef_core::animal::gramma;
use reef_core::behaviour::HidingSpread;
use reef_core::config::STEPS_PER_DAY;
use reef_core::equipment::Command;
use reef_core::fields::Field;
use reef_core::rng::Rng;
use reef_core::world::World;
use reef_core::{Params, WorldConfig};
use serde_json::json;

fn number(name: &str, d: f64) -> f64 {
    std::env::var(name).map_or(d, |v| v.parse().unwrap_or_else(|_| panic!("{name} is a number")))
}

/// The smallest tank of `SEED` for `DAYS` (20), one JSON line a day into `OUT`. `HUNT`: 0 no fish, 1 a gramma,
/// 2 one that never fills and never misses. All copepods and amphipods start `SHY` times as shy (1): they come out
/// that much less and go in that much sooner; `SIGMA` (the tank's) is how much their young differ.
/// `RATION=1`: a fish is fed 10 % of its carbon a day on top of the two meals of `GRAMS` (0.02).
#[test]
#[ignore = "runs whole tank days"]
fn hiding_under_hunting() {
    let (seed, days, hunt, shy) = (number("SEED", 1.0) as u64, number("DAYS", 20.0) as u64, number("HUNT", 0.0), number("SHY", 1.0) as f32);
    let mut out = std::fs::File::create(std::env::var("OUT").expect("OUT")).expect("a file to write");
    let mut params = Params::default_params();
    params.animal.mutation_sigma = number("SIGMA", params.animal.mutation_sigma);
    let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed };
    let mut w = World::create_without_rock_polyps(cfg, params, 0).expect("a tank");
    w.animals.foragers.clear();
    let ln = f64::from(shy).ln();
    let start = HidingSpread { mean: [-ln, ln], var: [number("SPREAD", 0.0).powi(2); 2] };
    let rng = Rng::new(seed, 0, 0);
    w.animals.pools.iter_mut().for_each(|p| p.hiding = start);
    w.animals.list.iter_mut().for_each(|a| a.hiding = start.one(&rng, a.id));
    w.apply(Command::SetFeeder { times_s: vec![36_000, 57_600], grams: number("GRAMS", 0.02) }).expect("a feeder");
    if hunt > 0.0 {
        let hole = gramma::holes(&w)[0].0;
        gramma::add(&mut w, hole).expect("a fish");
    }
    if number("RATION", 0.0) > 0.0 {
        // the fish's own share of the food on top, as the page advises: 10 % of its carbon a day
        let carbon: f64 = w.animals.foragers.iter().filter(|f| f.fish.is_some()).map(|f| f.a.carbon()).sum();
        let grams = number("GRAMS", 0.02) + 0.1 * carbon / w.params.equipment.food_c / 2.0;
        w.apply(Command::SetFeeder { times_s: vec![36_000, 57_600], grams }).expect("a feeder");
    }
    if hunt > 1.0 {
        let d = w.animals.defs.iter_mut().find(|d| d.gramma.is_some()).expect("the gramma");
        let g = d.gramma.as_mut().expect("a gramma");
        g.catch = vec![1.0; g.catch.len()];
        g.gut_share = 10.0;
    }
    let start = w.inventory();
    for day in 1..=days {
        let mut noon = [0.0f64; 2];
        for _ in 0..number("DAY_STEPS", STEPS_PER_DAY as f64) as u64 {
            w.step();
            if (43_200..43_210).contains(&w.clock.second_of_day(w.step)) {
                noon = [0, 1].map(|k| w.animals.list.iter().filter(|a| w.animals.defs[usize::from(a.species)].name == ["tisbe", "elasmopus"][k]).count() as f64);
            }
        }
        w.drain_events();
        let of = |name: &str, k: usize| {
            let sp = w.animals.defs.iter().position(|d| d.name == name).expect("the species") as u16;
            let hidden = w.animals.pools.iter().filter(|p| p.species == sp).map(|p| (p.heads(), p.hiding));
            let all: Vec<_> = hidden.chain(w.animals.list.iter().filter(|a| a.species == sp).map(|a| (1.0, HidingSpread::of(&a.hiding)))).collect();
            let n: f64 = all.iter().map(|a| a.0).sum();
            let mean = all.iter().fold((HidingSpread::default(), 0.0), |(s, m), (k, h)| (s.mixed(m, h, *k), m + k)).0;
            let (var, mean) = (mean.var, mean.mean);
            let (r, c) = w.animals.pools.iter().filter(|p| p.species == sp).fold((0.0, 0.0), |s, p| (s.0 + p.adult.reserve, s.1 + p.adult.c));
            let d = w.animals.species_yesterday(usize::from(sp));
            json!({ "heads": n, "log_out": mean[0], "log_in": mean[1], "var": var, "out_at_noon": noon[k], "by_fish": d.by_fish, "caught": d.caught, "hidden_reserve": r / c, "born": d.born, "died": d.died, "eaten_c": d.eaten_c })
        };
        let fish = w.animals.foragers.iter().find(|f| f.fish.is_some()).map(|f| f.a.carbon());
        let harm = w.animals.foragers.iter().find(|f| f.fish.is_some()).map(|f| f.a.harm);
        let line = json!({ "seed": seed, "hunt": hunt, "shy": shy, "day": day, "tisbe": of("tisbe", 0), "elasmopus": of("elasmopus", 1), "fish_c": fish, "harm": harm, "tan": w.conc_pool()[Field::Tan as usize], "grams": w.equip.feeder.grams, "drift": w.drift_since(start) });
        writeln!(out, "{line}").expect("written");
        if day % 20 == 0 {
            let path = format!("{}.day{day}.reef", std::env::var("OUT").expect("OUT"));
            reef_core::save::save(&w, std::path::Path::new(&path)).expect("saved");
        }
    }
    assert!(w.drift_since(start) < 1e-6, "the books close");
}
