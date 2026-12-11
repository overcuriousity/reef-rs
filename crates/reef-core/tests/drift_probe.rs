//! A probe, not a gate: where the free swimmers of a tank clump, and what the water does there
//! (plan 2026-12-11-swimmers-carried-by-water, Task 1; run again in Task 5). On demand only:
//!
//! ```text
//! WORLD=path/to/tank.reef STEPS=2160 LAYER=Front cargo test -p reef-core --release --test drift_probe -- --ignored --nocapture
//! ```
//!
//! Every `STEPS / 6` steps it prints, for the free swimmers (`!on_surface && !on_face`) of the
//! swarm:
//! - **swimmers:** their count in each layer;
//! - **clumping:** the share of `LAYER`'s free swimmers in the densest 2 % of its open-water
//!   environment cells (0.02 when they are spread evenly);
//! - **trap:** the mean, over `LAYER`'s free swimmers, of the in-plane convergence
//!   `-(du/dx + dv/dy)` of the flat field they read (`Current::band_vector` over the layer's
//!   slabs) at their cell, 1/s; positive where they sit where it converges;
//! - **depth flow:** the mean depth velocity `v[2]` across the front/rock boundary (slabs 2 and
//!   3) at the same cells, m/s, positive toward the back;
//! - **adrift and fed:** the mean steps since a free swimmer last stood on a surface (counted
//!   from the probe's start), and the mean reserve as a share of body carbon;
//! - **reached:** the share of the swimmers free at the start that have stood on a surface since.
//!
//! At the end it draws `LAYER`'s free swimmers as a map (two environment cells a character) and
//! asserts only that the books close.

use std::collections::{HashMap, HashSet};

use reef_core::animal::Layer3;
use reef_core::config::{CELL_M, FINE};
use reef_core::current::{FRONT_SLABS, ROCK_SLABS};
use reef_core::grid::{CellKind, Grid};
use reef_core::world::World;

fn free(a: &reef_core::animal::Animal) -> bool {
    !a.on_surface && !a.on_face
}

fn cell_of(a: &reef_core::animal::Animal, w: &World) -> (usize, usize) {
    let ex = (a.x.max(0.0) as usize / FINE).min(w.grid.w - 1);
    let ey = (a.y.max(0.0) as usize / FINE).min(w.grid.h - 1);
    (ex, ey)
}

/// The open-water grid of a layer (the back layer has none: every cell is open).
fn grid_of(w: &World, layer: Layer3) -> Option<&Grid> {
    match layer {
        Layer3::Front => Some(&w.front),
        Layer3::Rock => Some(&w.grid),
        Layer3::Back => None,
    }
}

fn open(w: &World, layer: Layer3, x: usize, y: usize) -> bool {
    grid_of(w, layer).is_none_or(|g| g.kind(x, y) == CellKind::Water)
}

/// `-(du/dx + dv/dy)` of the layer's flat field at (x, y), 1/s: central differences over open
/// neighbours, one-sided where only one side is open, nothing along an axis with neither.
fn convergence(w: &World, layer: Layer3, x: usize, y: usize) -> f64 {
    let slabs = if layer == Layer3::Front { FRONT_SLABS } else { ROCK_SLABS };
    let c = &w.current;
    let at = |x: usize, y: usize, k: usize| c.band_vector(slabs.clone(), x, y)[k] as f64;
    let mut div = 0.0;
    for (k, (dx, dy)) in [(0usize, (1i64, 0i64)), (1, (0, 1))] {
        let plus = (x as i64 + dx, y as i64 + dy);
        let minus = (x as i64 - dx, y as i64 - dy);
        let inside = |(px, py): (i64, i64)| {
            px >= 0 && py >= 0 && (px as usize) < c.w && (py as usize) < c.h && open(w, layer, px as usize, py as usize)
        };
        let (p, m) = (inside(plus), inside(minus));
        div += match (p, m) {
            (true, true) => {
                (at(plus.0 as usize, plus.1 as usize, k) - at(minus.0 as usize, minus.1 as usize, k)) / (2.0 * CELL_M)
            }
            (true, false) => (at(plus.0 as usize, plus.1 as usize, k) - at(x, y, k)) / CELL_M,
            (false, true) => (at(x, y, k) - at(minus.0 as usize, minus.1 as usize, k)) / CELL_M,
            (false, false) => 0.0,
        };
    }
    -div
}

struct Tracker {
    /// Steps since each animal last stood on a surface, by id.
    adrift: HashMap<u64, u64>,
    free_at_start: HashSet<u64>,
    reached: HashSet<u64>,
}

impl Tracker {
    fn new(w: &World) -> Tracker {
        let free_at_start = w.animals.list.iter().filter(|a| free(a)).map(|a| a.id).collect();
        Tracker { adrift: HashMap::new(), free_at_start, reached: HashSet::new() }
    }

    fn after_step(&mut self, w: &World) {
        for a in &w.animals.list {
            let n = self.adrift.entry(a.id).or_insert(0);
            if free(a) {
                *n += 1;
            } else {
                *n = 0;
                if self.free_at_start.contains(&a.id) {
                    self.reached.insert(a.id);
                }
            }
        }
    }
}

fn report(w: &World, layer: Layer3, t: &Tracker, start: reef_core::inventory::Elements) {
    let list = &w.animals.list;
    let count = |l: Layer3| list.iter().filter(|a| free(a) && a.layer == l).count();
    let mine: Vec<_> = list.iter().filter(|a| free(a) && a.layer == layer).collect();
    // clumping
    let (gw, gh) = (w.grid.w, w.grid.h);
    let mut per = vec![0usize; gw * gh];
    for a in &mine {
        let (x, y) = cell_of(a, w);
        per[y * gw + x] += 1;
    }
    let mut counts: Vec<usize> = (0..gw * gh).filter(|&i| open(w, layer, i % gw, i / gw)).map(|i| per[i]).collect();
    counts.sort_unstable_by(|a, b| b.cmp(a));
    let top = ((0.02 * counts.len() as f64).ceil() as usize).max(1);
    let clumping = if mine.is_empty() { 0.0 } else { counts.iter().take(top).sum::<usize>() as f64 / mine.len() as f64 };
    // trap and depth flow
    let n = mine.len().max(1) as f64;
    let trap: f64 = mine.iter().map(|a| { let (x, y) = cell_of(a, w); convergence(w, layer, x, y) }).sum::<f64>() / n;
    let depth: f64 = mine
        .iter()
        .map(|a| {
            let (x, y) = cell_of(a, w);
            0.5 * (w.current.at(2, x, y)[2] as f64 + w.current.at(3, x, y)[2] as f64)
        })
        .sum::<f64>()
        / n;
    let adrift: f64 = mine.iter().map(|a| *t.adrift.get(&a.id).unwrap_or(&0) as f64).sum::<f64>() / n;
    let reserve: f64 = mine.iter().map(|a| a.reserve / a.c.max(1e-30)).sum::<f64>() / n;
    let reached = t.reached.len() as f64 / t.free_at_start.len().max(1) as f64;
    println!(
        "step {:>8}: swimmers front {} rock {} back {} | {layer:?}: clumping {clumping:.3} (even 0.02) trap {trap:+.3e} 1/s depth flow {depth:+.3e} m/s | adrift {adrift:.0} steps reserve {:.2} % | reached a surface {:.3} | drift {:.1e}",
        w.step,
        count(Layer3::Front),
        count(Layer3::Rock),
        count(Layer3::Back),
        100.0 * reserve,
        reached,
        w.drift_since(start),
    );
}

fn map(w: &World, layer: Layer3) {
    let (gw, gh) = (w.grid.w, w.grid.h);
    let (mw, mh) = (gw.div_ceil(2), gh.div_ceil(2));
    let mut per = vec![0usize; mw * mh];
    for a in w.animals.list.iter().filter(|a| free(a) && a.layer == layer) {
        let (x, y) = cell_of(a, w);
        per[(y / 2) * mw + x / 2] += 1;
    }
    println!("{layer:?} free swimmers, two environment cells a character (' ' none, '#' rock or sand, . 1, : 2-3, * 4-7, @ 8+):");
    for y in 0..mh {
        let row: String = (0..mw)
            .map(|x| match per[y * mw + x] {
                0 if !open(w, layer, (2 * x).min(gw - 1), (2 * y).min(gh - 1)) => '#',
                0 => ' ',
                1 => '.',
                2..=3 => ':',
                4..=7 => '*',
                _ => '@',
            })
            .collect();
        println!("|{row}|");
    }
}

#[test]
#[ignore]
fn drift_probe() {
    let path = std::env::var("WORLD").expect("WORLD names a tank");
    let steps: u64 = std::env::var("STEPS").ok().and_then(|v| v.parse().ok()).unwrap_or(2160);
    let layer = match std::env::var("LAYER").as_deref() {
        Ok("Rock") => Layer3::Rock,
        _ => Layer3::Front,
    };
    let (mut w, format) = reef_core::save::load_any(std::path::Path::new(&path)).unwrap();
    println!("{path}: format {format}, step {}, {} swimmers, {} steps, layer {layer:?}", w.step, w.animals.list.len(), steps);
    let start = w.inventory();
    let mut t = Tracker::new(&w);
    let every = (steps / 6).max(1);
    report(&w, layer, &t, start);
    for k in 1..=steps {
        w.step();
        t.after_step(&w);
        if k % every == 0 || k == steps {
            report(&w, layer, &t, start);
        }
    }
    map(&w, layer);
    assert!(w.drift_since(start) < 1e-9, "the books close: drift {}", w.drift_since(start));
}
