//! `reef seed-gramma`: the first grammas' network (`reef_core::animal::gramma_fit`). Fish on the
//! written behaviour are watched in two small tanks; the network is fitted to those of the first and
//! checked on those of the second. Run on demand, when the behaviour, the senses or the network's
//! shape change.

use std::path::Path;

use reef_core::animal::crab_fit::{AGREE, AGREE_HARD, Sample, agreement, fit, fit_sense, write};
use reef_core::animal::gramma::{Doing, GIN_SHY, starting_genome};
use reef_core::animal::gramma_fit::{HARD, hard, record, varied};
use reef_core::config::STEPS_PER_DAY;
use reef_core::{Params, World, WorldConfig};

/// How the fish are watched.
pub struct Settings {
    pub days: f64,
    pub fish: usize,
    pub epochs: usize,
    /// Keep the shipped network and fit only what it makes of a person at the glass.
    pub person_only: bool,
}

/// The samples kept for the gate's test, at most.
const KEPT: usize = 4_000;
/// Dry food a meal gives each fish, g: half a day's of a 5 cm one (its species' `feed_share`).
const MEAL_G: f64 = 0.019;

/// Watches the fish of the two tanks, side by side.
fn watch(s: &Settings) -> [Vec<Sample>; 2] {
    let steps = (s.days * STEPS_PER_DAY as f64) as u64;
    let of = |seed: u64| {
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed };
        let mut w = World::create(cfg, Params::default_params(), 0).expect("the smallest tank can be made");
        w.animals.foragers.clear();
        w.equip.feeder.times_s = vec![10 * 3600, 16 * 3600];
        w.equip.feeder.grams = MEAL_G * s.fish as f64;
        record(&mut w, s.fish, steps)
    };
    std::thread::scope(|t| {
        let a = t.spawn(|| of(11));
        let b = of(12);
        [a.join().expect("the first tank"), b]
    })
}

/// Watches, fits, and writes `stock.bin` and `samples.bin` into `out`; refused, with nothing
/// written, if the network misses the gate.
pub fn run(out: &Path, s: &Settings) -> Result<String, String> {
    let def = reef_core::animal::species::built_in_animals().into_iter().find(|d| d.gramma.is_some()).ok_or("no gramma species")?;
    let learn = def.gramma.as_ref().ok_or("no gramma species")?.seed;
    let [seen, new] = watch(s);
    if seen.is_empty() || new.is_empty() {
        return Err("no fish was watched".into());
    }
    for doing in Doing::ALL {
        let n = seen.iter().filter(|(_, o)| *o == doing.opt()).count();
        eprintln!("  {doing:?}: {:.1} %", 100.0 * n as f64 / seen.len() as f64);
    }
    let g = if s.person_only {
        fit_sense(&starting_genome(&def, learn), GIN_SHY, &varied(&seen), s.epochs, hard)
    } else {
        fit(&varied(&seen), learn, s.epochs, hard)
    };
    let every = (2 * new.len()).div_ceil(KEPT).max(1);
    let mut kept: Vec<Sample> = varied(&new.iter().copied().step_by(every).collect::<Vec<_>>());
    if s.person_only {
        kept.retain(|(x, _)| x[GIN_SHY] > 0.0); // with nobody there it chooses as the shipped one, to the bit
    }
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
    if s.person_only {
        // (the shipped samples still hold: nobody is there in them)
        std::fs::write(out.join("stock.bin"), reef_core::animal::crab_fit::stored(&g))
    } else {
        write(out, &g, &kept)
    }
    .map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(line)
}
