//! A probe, not a gate: where a tank's particles lie after a few fed days, by kind of place,
//! and how much oxygen its rock insides keep. It reads only what every format since 9 has (the
//! grids, the pore water), so the same file runs on the program before the flow solve and
//! after it, for the comparison of the two settling rules.
//!
//! WORLD=path/to/world.reef LAMP=1000 FEED=0.18 DAYS=7 cargo test -p reef-core --release --test settle_probe -- --ignored --nocapture
//!
//! Places (upward-facing slots open to the water above; the rest is "elsewhere"):
//! - rock tops: the rock layer's rock;
//! - sand at the rock's foot: the rock layer's sand within 3 cells of rock along the row or the row above;
//! - sand in the corners: other sand within 4 cells of either end glass;
//! - open sand: the rock layer's other sand;
//! - front sand under the jet: the front layer's sand in the right third, where the turbine blows;
//! - front sand elsewhere.

use reef_core::equipment::Command;
use reef_core::fields::Field;
use reef_core::grid::{CellKind, Grid};

const PLACES: [&str; 7] = [
    "rock tops",
    "sand at the rock's foot",
    "sand in the corners",
    "open sand",
    "front sand under the jet",
    "front sand elsewhere",
    "elsewhere (sides, faces, insides, deeper sand)",
];

fn place_of(grid: &Grid, slot: usize, front: bool) -> usize {
    if slot >= grid.n_porous() || !grid.open_above(slot) {
        return 6;
    }
    let (x, y) = grid.slot_xy(slot);
    if front {
        return if x >= grid.w * 2 / 3 { 4 } else { 5 };
    }
    if grid.kind(x, y) == CellKind::Rock {
        return 0;
    }
    let near_rock = (x.saturating_sub(3)..(x + 4).min(grid.w))
        .any(|xx| grid.kind(xx, y) == CellKind::Rock || (y > 0 && grid.kind(xx, y - 1) == CellKind::Rock));
    if near_rock {
        1
    } else if x < 4 || x + 4 >= grid.w {
        2
    } else {
        3
    }
}

/// Particle carbon per place, mol, and the slot count of each.
fn tally(w: &reef_core::world::World) -> ([f64; 7], [usize; 7]) {
    let mut c = [0.0; 7];
    let mut n = [0usize; 7];
    let pom = &w.pore.f[Field::PomC as usize];
    let base = w.grid.n_slots();
    for slot in 0..w.grid.n_slots() {
        let k = place_of(&w.grid, slot, false);
        c[k] += pom[slot];
        n[k] += 1;
    }
    for slot in 0..w.front.n_slots() {
        let k = place_of(&w.front, slot, true);
        c[k] += pom[base + slot];
        n[k] += 1;
    }
    (c, n)
}

#[test]
#[ignore]
fn settle_probe() {
    let path = std::env::var("WORLD").expect("WORLD names a tank");
    let mut w = reef_core::save::load(std::path::Path::new(&path)).unwrap();
    let env = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    w.apply(Command::SetLampStrength { surface_par: env("LAMP", 1000.0) }).unwrap();
    let grams = env("FEED", 0.18);
    let times_s = if grams > 0.0 { vec![9 * 3600, 18 * 3600] } else { Vec::new() };
    w.apply(Command::SetFeeder { times_s, grams: grams / 2.0 }).unwrap();
    let days = env("DAYS", 7.0) as u64;
    let (before, n) = tally(&w);
    for _ in 0..days * 8640 {
        w.step();
    }
    let (after, _) = tally(&w);
    let gained: Vec<f64> = (0..7).map(|k| (after[k] - before[k]).max(0.0)).collect();
    let total: f64 = gained.iter().sum();
    let held: f64 = after.iter().sum();
    println!("{days} days; particle carbon in rock and sand {held:.4e} mol, of it gained {total:.4e} mol");
    for k in 0..7 {
        println!(
            "{:48} slots {:5}  holds {:5.1} %  of the gain {:5.1} %  per slot {:.3e} mol",
            PLACES[k],
            n[k],
            100.0 * after[k] / held.max(1e-300),
            100.0 * gained[k] / total.max(1e-300),
            after[k] / n[k].max(1) as f64
        );
    }
    // the rock insides' oxygen against the open water's (the k_trap fit: below 10 % saturation)
    let vol = w.volumes();
    let o2_open = w.conc_pool()[Field::O2 as usize];
    let insides: Vec<f64> = (w.grid.n_porous()..w.grid.n_porous() + w.grid.n_inside())
        .map(|s| w.pore.f[Field::O2 as usize][s] / vol.pore_water_m3[s])
        .collect();
    let low = insides.iter().filter(|c| **c < 0.1 * o2_open).count();
    let mean = insides.iter().sum::<f64>() / insides.len().max(1) as f64;
    println!(
        "rock insides: O2 mean {:.4} mol/m3 ({:.1} % of the open water's {:.4}); {} of {} below 10 %",
        mean,
        100.0 * mean / o2_open,
        o2_open,
        low,
        insides.len()
    );
}
