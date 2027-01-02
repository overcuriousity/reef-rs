//! The early test of fighting between grammas (`docs/gates-fighting.md`), on demand only; never part of the normal suite.

use std::collections::HashMap;
use std::io::Write;

use reef_core::animal::contest::Stance;
use reef_core::animal::gramma;
use reef_core::config::STEPS_PER_DAY;
use reef_core::equipment::Command;
use reef_core::fields::Field;
use reef_core::world::World;
use reef_core::{Params, WorldConfig};
use serde_json::json;

fn text(name: &str, d: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| d.to_string())
}

/// What a meal leaves in the water after a fifth has dissolved.
const FALLS: f64 = 0.8;

/// The half tank of `SEED` with a gramma of each of the `WEIGHTS` (shares of the bought one's), two meals a day that each hold
/// `FOOD` times what all their guts do, for `DAYS`, with `PREY=0` without its small animals; one JSON line a day into `OUT`.
#[test]
#[ignore = "the early test of fighting: runs whole tank days"]
fn rivals() {
    let seed: u64 = text("SEED", "13").parse().expect("SEED");
    let days: u64 = text("DAYS", "5").parse().expect("DAYS");
    let steps: u64 = text("DAY_STEPS", &STEPS_PER_DAY.to_string()).parse().expect("DAY_STEPS");
    let food: f64 = text("FOOD", "0.5").parse().expect("FOOD");
    let weights: Vec<f64> = text("WEIGHTS", "1,0.7,0.45").split(',').map(|v| v.parse().expect("WEIGHTS")).collect();
    let mut out = std::fs::File::create(std::env::var("OUT").expect("OUT")).expect("a file to write");
    let full = WorldConfig::reference(seed);
    let cfg = WorldConfig { length_cells: full.length_cells / 2, ..full };
    let mut w = World::create_without_rock_polyps(cfg, Params::default_params(), 0).expect("a tank");
    w.animals.foragers.clear();
    if text("PREY", "1") == "0" {
        w.animals.list.clear();
        w.animals.pools.clear();
        w.animals.water = Default::default();
    }
    let holes = gramma::holes(&w);
    let gut_share = w.animals.defs.iter().find_map(|d| d.gramma.as_ref()).expect("the gramma").gut_share;
    let trace = text("TRACE", "0") == "1";
    let mut guts = 0.0;
    for (i, by) in weights.iter().enumerate() {
        gramma::add(&mut w, holes[i * holes.len() / weights.len()].0).expect("a fish");
        let a = &mut w.animals.foragers.last_mut().expect("it").a;
        (a.c, a.reserve) = (a.c * by, a.reserve * by);
        guts += gut_share * a.c;
    }
    let grams = food * guts / FALLS / w.params.equipment.food_c;
    w.apply(Command::SetFeeder { times_s: vec![36_000, 57_600], grams }).expect("a feeder");
    let start = w.inventory();
    let mut before: HashMap<u64, (Option<u64>, Stance)> = HashMap::new();
    for day in 1..=days {
        let begun = std::time::Instant::now();
        // chases by a fish as heavy as its target or heavier, and by a lighter one; those over a hole's door; steps of each stance;
        // bites; chases by hour
        let (mut down, mut up, mut stances, mut bites, mut by_hour) = (0u32, 0u32, [0u32; 4], 0u32, [0u32; 24]);
        let mut pairs: HashMap<String, u32> = HashMap::new();
        let mut harm: HashMap<u64, f32> = HashMap::new();
        let mut fish_steps = 0u64;
        let mut homeless = 0u64;
        // who died: its harm a step before, and the hour
        let mut died = Vec::new();
        for _ in 0..steps {
            w.step();
            let hour = (w.clock.second_of_day(w.step) / 3600) as usize % 24;
            harm.retain(|id, was| {
                let lives = w.animals.foragers.iter().any(|f| f.a.id == *id);
                if !lives {
                    died.push(json!({"id": *id, "harm": *was, "hour": hour}));
                }
                lives
            });
            let of: HashMap<u64, f64> = w.animals.foragers.iter().map(|f| (f.a.id, f.a.c)).collect();
            for f in w.animals.foragers.iter().filter(|f| f.fish.is_some()) {
                let c = f.fish.as_ref().expect("a fish");
                fish_steps += 1;
                homeless += u64::from(c.home.is_none());
                stances[c.contest.stance as usize] += 1;
                let now = (c.contest.with, c.contest.stance);
                if now.1 == Stance::Attack && before.insert(f.a.id, now) != Some(now) {
                    let its = now.0.and_then(|id| of.get(&id)).copied().unwrap_or(0.0);
                    if f.a.c >= its { down += 1 } else { up += 1 }
                    by_hour[hour] += 1;
                    *pairs.entry(format!("{}>{}", f.a.id, now.0.unwrap_or(0))).or_default() += 1;
                }
                if trace && now.1 != Stance::LetBe {
                    let o = w.animals.foragers.iter().find(|o| Some(o.a.id) == now.0);
                    let at = o.map(|o| ((o.a.x - f.a.x).hypot(o.a.y - f.a.y), o.fish.as_ref().map(|k| (k.hidden, k.home, k.contest.stance))));
                    println!("{} {} {:?} hidden {} home {:?} doing {:?} pain {:.2} harm {:.2} rival {:?} {at:?}", w.step, f.a.id, now.1, c.hidden, c.home, c.doing, c.contest.pain, f.a.harm, now.0);
                }
                before.insert(f.a.id, now);
                let was = harm.insert(f.a.id, f.a.harm).unwrap_or(f.a.harm);
                bites += u32::from(f.a.harm - was > 1e-5 && c.contest.pain > 0.0);
            }
        }
        w.drain_events();
        let fish: Vec<_> = w.animals.foragers.iter().filter_map(|f| Some((f, f.fish.as_ref()?))).collect();
        let line = json!({
            "seed": seed, "day": day, "food": food, "weights": weights, "holes": holes.len(), "grams": grams, "wall_s": begun.elapsed().as_secs_f64(),
            "down": down, "up": up, "stances": stances, "bites": bites, "by_hour": by_hour, "pairs": pairs, "fish_days": fish_steps as f64 / steps as f64, "homeless": homeless as f64 / steps as f64,
            "alive": fish.len(), "died": died, "prey": w.animals.list.len(), "tan": w.conc_pool()[Field::Tan as usize],
            "fish": fish.iter().map(|(f, c)| json!({"id": f.a.id, "c": f.a.c, "reserve": f.a.reserve / f.a.c, "harm": f.a.harm, "home": c.home, "of_itself": c.contest.of_itself, "known": c.contest.known, "beaten": c.contest.beaten})).collect::<Vec<_>>(),
        });
        writeln!(out, "{line}").expect("written");
    }
    assert!(w.drift_since(start) < 1e-6, "the books close");
}
