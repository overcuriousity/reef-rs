//! On-demand tools for the crab (stage 3, patch 5); never part of the normal suite.

use reef_core::animal::Layer3;
use reef_core::animal::senses::{Spot, where_is};
use reef_core::equipment::{BrainChoice, Command};

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// Buys `CRABS` (2) crabs for the tank `WORLD`, spread along the rock, and writes it to `OUT`.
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
    reef_core::save(&w, std::path::Path::new(&out)).expect("written");
    println!("{n} crabs in {out}");
}
