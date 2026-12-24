//! On-demand tools for the crab (stage 3, patch 5); never part of the normal suite.

use reef_core::animal::Layer3;
use reef_core::animal::senses::{Spot, where_is};
use reef_core::equipment::{BrainChoice, Command};

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// Buys `CRABS` (2) crabs for the tank `WORLD`, spread along the rock, and writes it to `OUT`;
/// with `BROOD` so many larvae of the first crab's are about to settle, and 1,300 drift.
#[test]
#[ignore = "a tool: writes a tank with crabs"]
fn add_crabs() {
    let (world, out) = (env("WORLD").expect("WORLD"), env("OUT").expect("OUT"));
    let n: usize = env("CRABS").map_or(2, |v| v.parse().expect("CRABS is a number"));
    let mut w = reef_core::load(std::path::Path::new(&world)).expect("a tank");
    let (fw, fh) = (w.corals.occ[0].w, w.corals.occ[0].h);
    // the rock's top at every column that has one
    let tops: Vec<(usize, usize)> = (0..fw)
        .filter_map(|x| (0..fh).find(|&y| where_is(&w, Layer3::Rock, x, y) != Spot::Water).map(|y| (x, y)))
        .filter(|&(x, y)| matches!(where_is(&w, Layer3::Rock, x, y), Spot::Surface { slot } if slot != usize::MAX))
        .collect();
    for i in 0..n {
        let (x, y) = tops[(2 * i + 1) * tops.len() / (2 * n)];
        let buy = Command::AddAnimal { species: "crab".into(), brain: BrainChoice::Naive, layer: Layer3::Rock, glass: false, x, y };
        w.apply(buy).expect("a crab can stand on the rock's top");
    }
    let brood: f64 = env("BROOD").map_or(0.0, |v| v.parse().expect("BROOD is a number"));
    if brood > 0.0 {
        let first = w.animals.foragers.iter().find(|f| f.crab.is_some()).expect("a crab").clone();
        let genome = first.crab.expect("a crab").genome;
        for (larvae, settled, c_each, days) in [(0.0, brood, 1.3e-6, 15.0), (1300.0, 0.0, 2.5e-7, 1.0)] {
            w.animals.water.cohorts.push(reef_core::animal::Cohort {
                species: first.a.species,
                mother: first.a.id,
                dials: first.a.dials,
                signature: first.a.signature,
                eggs: 0.0,
                larvae,
                c_each,
                age_s: days * 86_400.0,
                settled,
                parents: Some(Box::new((genome.clone(), genome.clone()))),
            });
        }
    }
    reef_core::save(&w, std::path::Path::new(&out)).expect("written");
    println!("{n} crabs and a brood of {brood} in {out}");
}

/// Runs the tank `WORLD` for `DAYS` (1) and prints, per tank hour, the share of its crabs'
/// time hidden and at each choice, and at the end each crab's reserve and what it learned.
#[test]
#[ignore = "a probe: runs whole tank days"]
fn watch_crabs() {
    use reef_core::animal::crab_net::Opt;
    let mut w = reef_core::load(std::path::Path::new(&env("WORLD").expect("WORLD"))).expect("a tank");
    let days: u64 = env("DAYS").map_or(1, |v| v.parse().expect("DAYS is a number"));
    let before = w.inventory();
    let (mut seen, mut hidden, mut opts) = ([0u32; 24], [0u32; 24], [[0u32; 6]; 24]);
    let (mut nips, mut moved) = (0, 0u32);
    let mut homes = std::collections::BTreeSet::new();
    for _ in 0..days * 8_640 {
        w.step();
        let hour = (w.clock.second_of_day(w.step) / 3600) as usize;
        for f in &w.animals.foragers {
            let Some(c) = &f.crab else { continue };
            seen[hour] += 1;
            hidden[hour] += u32::from(c.hidden);
            opts[hour][c.opt as usize] += 1;
            if let Some(h) = c.home {
                moved += u32::from(homes.insert((f.a.id, h)));
            }
        }
        nips += w.drain_events().iter().filter(|e| matches!(e, reef_core::Event::CoralNipped { .. })).count();
    }
    println!("hour hidden {:?}", Opt::ALL);
    for h in 0..24 {
        let share = |n: u32| 100.0 * f64::from(n) / f64::from(seen[h].max(1));
        let all: Vec<String> = opts[h].iter().map(|n| format!("{:5.1}", share(*n))).collect();
        println!("{h:4} {:5.1}  {}", share(hidden[h]), all.join(" "));
    }
    for f in &w.animals.foragers {
        let Some(c) = &f.crab else { continue };
        let learned: f32 = c.mind.now.0.iter().zip(&c.genome.start.0).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        println!(
            "crab {}: reserve {:.3} of its body, harm {:.2}, reward today {:.2}, yesterday {:.2} days of upkeep, greatest weight change {learned:.3}",
            f.a.id, f.a.reserve / f.a.c, f.a.harm, c.reward_today, c.reward_yesterday
        );
    }
    println!("{nips} nips, {moved} homes, drift {:.1e}", w.drift_since(before));
    assert!(w.drift_since(before) < 1e-6, "the books close");
}
