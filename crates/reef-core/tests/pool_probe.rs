//! A probe, not a gate: the copepods hidden in pools in a copy of the live tank (copepod pools
//! plan, Task 7, 2026-12-10). Run once, on demand, when the pools are complete:
//!
//! WORLD=path/to/live.reef LAMP=1000 FEED=0.18 DAYS=2 cargo test -p reef-core --release --test pool_probe -- --ignored --nocapture
//!
//! The tank is migrated to format 18 on load (a format-17 tank's copepods go into pools). It sets
//! the lamp and the feeder (two meals a day) and runs the days. Every 4 hours of tank time it
//! prints the copepods' total heads, the share outside (single animals), the film carbon on rock,
//! sand and glass, the corals' copepod catch so far that day and the drift of the books. It
//! asserts only that the books close.

use reef_core::equipment::Command;
use reef_core::grid::CellKind;
use reef_core::world::World;

const REPORT_EVERY: u64 = 1440;

/// Film carbon (mol C) on the rock and sand slots of both layers and on the glass.
fn films(w: &World) -> [f64; 3] {
    let mut out = [0.0; 3];
    let film = |slot: usize| w.reg.strains.iter().map(|s| s.pore_c[slot]).sum::<f64>();
    for (layer, grid) in [(reef_core::config::Layer::Rock, &w.grid), (reef_core::config::Layer::Front, &w.front)] {
        let base = w.slot_base(layer);
        for local in 0..grid.n_porous() {
            let (x, y) = grid.slot_xy(local);
            out[if grid.kind(x, y) == CellKind::Rock { 0 } else { 1 }] += film(base + local);
        }
    }
    out[2] = (w.glass_base()..w.n_slots()).map(film).sum();
    out
}

#[test]
#[ignore]
fn pool_probe() {
    let path = std::env::var("WORLD").expect("WORLD names a tank");
    let (mut w, format) = reef_core::save::load_any(std::path::Path::new(&path)).unwrap();
    let env = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    w.apply(Command::SetLampStrength { surface_par: env("LAMP", 1000.0) }).unwrap();
    let grams = env("FEED", 0.18);
    let times_s = if grams > 0.0 { vec![9 * 3600, 18 * 3600] } else { Vec::new() };
    w.apply(Command::SetFeeder { times_s, grams: grams / 2.0 }).unwrap();
    let start = w.inventory();
    let report = |w: &World| {
        let heads = w.animals.heads_of(0);
        let out = w.animals.list.iter().filter(|a| a.species == 0).count() as f64;
        let [rock, sand, glass] = films(w);
        println!(
            "day {:.2}: {heads:.0} copepods, {:.2} % outside, films rock {rock:.3e} sand {sand:.3e} glass {glass:.3e} mol C, \
             caught today {} ({:.2e} mol C), drift {:.1e}",
            w.step as f64 / 8640.0,
            100.0 * out / heads.max(1.0),
            w.animals.today.caught,
            w.animals.today.caught_c,
            w.drift_since(start)
        );
    };
    println!("read format {format}, {} pools", w.animals.pools.len());
    report(&w);
    let steps = (env("DAYS", 2.0) * 8640.0) as u64;
    for k in 1..=steps {
        w.step();
        if k % REPORT_EVERY == 0 {
            report(&w);
        }
    }
    assert!(w.drift_since(start) < 1e-9, "the books close: drift {}", w.drift_since(start));
}
