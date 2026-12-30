//! `reef seed-crab`: the first crabs' network (`reef_core::animal::crab_fit`). Crabs on the
//! written behaviour are watched in two small tanks; the network is fitted to those of the
//! first and checked on those of the second. Run on demand, when the behaviour, the senses or
//! the network's shape change.

use std::path::Path;

use reef_core::animal::crab_fit::{AGREE, AGREE_HARD, Sample, agreement, fit, HARD, hard, record, varied, write};
use reef_core::animal::crab_net::{N_CIN, Opt};
use reef_core::config::{Layer, STEPS_PER_DAY};
use reef_core::{Params, World, WorldConfig};

/// How the crabs are watched.
pub struct Settings {
    /// Days the tank runs before the crabs come, so that films and small animals have grown.
    pub run_in_days: f64,
    /// Days the crabs are watched.
    pub days: f64,
    pub crabs: usize,
    pub epochs: usize,
}

/// The samples kept for the gate's test, at most.
const KEPT: usize = 4_000;

/// Frags in each tank, so that the crabs meet some.
const CORALS: usize = 8;

/// A small tank of `seed` with its rock's animals but no crab, `CORALS` frags spread along the rock and a feeder, run in.
fn tank(seed: u64, run_in: u64) -> World {
    let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed };
    let mut w = World::create(cfg, Params::default_params(), 0).expect("the smallest tank can be made");
    // the rock's own pair of crabs would live by the network that is being replaced
    w.animals.foragers.retain(|f| f.crab.is_none());
    w.equip.feeder.times_s = vec![10 * 3600, 20 * 3600];
    for i in 0..CORALS {
        let species = i % 3;
        let occ = &w.corals.occ[Layer::Rock as usize];
        let (fw, fh) = (occ.w, occ.h);
        let grids = [&w.grid, &w.front];
        let free = |x: usize, y: usize| w.corals.can_place_shop(grids, species, Layer::Rock, x, y, &w.params).is_ok();
        // the free place nearest to the frag's own part of the tank's length
        let at = (2 * i + 1) * fw / (2 * CORALS);
        let places = (0..fw * fh).map(|k| (k % fw, k / fw)).filter(|&(x, y)| free(x, y));
        if let Some((x, y)) = places.min_by_key(|&(x, _)| x.abs_diff(at)) {
            let net = reef_core::coral::brain::naive_net();
            w.add_shop_frag_with(species, 0, net, Layer::Rock, x, y).expect("the place is free");
        }
    }
    for _ in 0..run_in {
        w.step();
    }
    w.drain_events();
    w
}

/// Watches the crabs of the two tanks, side by side.
fn watch(s: &Settings) -> [Vec<Sample>; 2] {
    let steps = |days: f64| (days * STEPS_PER_DAY as f64) as u64;
    let of = |seed: u64| {
        let mut w = tank(seed, steps(s.run_in_days));
        let all = record(&mut w, s.crabs, steps(s.days));
        let left: Vec<String> = w
            .animals
            .foragers
            .iter()
            .filter(|f| f.crab.is_some())
            .map(|f| format!("{:.2}", f.a.reserve / f.a.c))
            .collect();
        eprintln!("tank {seed}: {} samples, {} crabs left with reserves {}", all.len(), left.len(), left.join(" "));
        all
    };
    let (a, b) = std::thread::scope(|t| {
        let a = t.spawn(|| of(11));
        let b = of(12);
        (a.join().expect("the first tank"), b)
    });
    [a, b]
}

/// How often each option was chosen, and the spread of every sense.
fn report(samples: &[Sample]) {
    for opt in Opt::ALL {
        let n = samples.iter().filter(|(_, o)| *o == opt).count();
        eprintln!("  {opt:?}: {:.1} %", 100.0 * n as f64 / samples.len().max(1) as f64);
    }
    for i in 0..N_CIN {
        let mut v: Vec<f32> = samples.iter().map(|(x, _)| x[i]).collect();
        v.sort_by(f32::total_cmp);
        let q = |q: f64| v.get((q * v.len() as f64) as usize).copied().unwrap_or(0.0);
        eprintln!("  input {i:2}: {:.3} {:.3} {:.3} {:.3} {:.3}", q(0.01), q(0.25), q(0.5), q(0.75), q(0.99));
    }
}

/// Watches, fits, and writes `stock.bin` and `samples.bin` into `out`; refused, with nothing
/// written, if the network misses the gate.
pub fn run(out: &Path, s: &Settings) -> Result<String, String> {
    let learn = reef_core::animal::species::built_in_animals()
        .into_iter()
        .find_map(|d| d.crab.map(|c| c.seed))
        .ok_or("no crab species")?;
    let [seen, new] = watch(s);
    report(&seen);
    if seen.is_empty() || new.is_empty() {
        return Err("no crab was watched".into());
    }
    let g = fit(&varied(&seen), learn, s.epochs, hard);
    let every = new.len().div_ceil(KEPT).max(1);
    let kept: Vec<Sample> = new.iter().copied().step_by(every).collect();
    let of_hard: Vec<Sample> = kept.iter().copied().filter(|(x, _)| hard(x)).collect();
    let (all, on_hard) = (agreement(&g, &kept), agreement(&g, &of_hard));
    let line = format!(
        "agrees with the written behaviour in {:.1} % of {} samples of another tank, in {:.1} % of the {} hard ones",
        100.0 * all,
        kept.len(),
        100.0 * on_hard,
        of_hard.len()
    );
    for (name, part) in HARD {
        let of: Vec<Sample> = kept.iter().copied().filter(|(x, _)| part(x)).collect();
        eprintln!("  {name}: {:.1} % of {}", 100.0 * agreement(&g, &of), of.len());
    }
    if all < AGREE || on_hard < AGREE_HARD {
        return Err(format!("the network {line}: too little, nothing is written"));
    }
    write(out, &g, &kept).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(line)
}
