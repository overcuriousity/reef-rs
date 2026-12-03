//! The stage 1 gates: the checks that are right or wrong without judgment.
//!
//! They are long runs, so they are ignored by default. Run them in release:
//!
//! ```text
//! cargo test -p reef-core --release --test gates -- --ignored --nocapture --test-threads 1
//! ```

use std::time::Instant;

use reef_core::fields::Field;
use reef_core::strain::{Strain, seed_registry};
use reef_core::{Command, Params, World, WorldConfig};

const STEPS_PER_DAY: u64 = 8640;

/// The smallest allowed tank.
fn small(seed: u64) -> World {
    World::create(WorldConfig { length_cells: 150, depth_m: 0.3, seed }, Params::default_params(), 0).unwrap()
}

fn reference(seed: u64) -> World {
    World::create(WorldConfig::reference(seed), Params::default_params(), 0).unwrap()
}

fn with_threads<T: Send>(threads: usize, work: impl FnOnce() -> T + Send) -> T {
    rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(work)
}

#[derive(Clone, Copy, Debug)]
struct Sample {
    day: f64,
    tan: f64,
    no2: f64,
    no3: f64,
}

/// A new tank with default equipment (the feeder drops food twice a day), sampled hourly.
fn cycle_run(days: u64) -> (Vec<Sample>, World) {
    let mut w = small(11);
    let mut samples = Vec::new();
    for step in 0..days * STEPS_PER_DAY {
        if step % 360 == 0 {
            let c = w.conc_pool();
            samples.push(Sample {
                day: step as f64 / STEPS_PER_DAY as f64,
                tan: c[Field::Tan as usize],
                no2: c[Field::No2 as usize],
                no3: c[Field::No3 as usize],
            });
        }
        w.step();
    }
    (samples, w)
}

fn peak(samples: &[Sample], of: impl Fn(&Sample) -> f64) -> (f64, f64) {
    let best = samples.iter().max_by(|a, b| of(a).total_cmp(&of(b))).unwrap();
    (best.day, of(best))
}

#[test]
#[ignore]
fn gate_conservation_30_days() {
    let mut w = small(11);
    let start = w.inventory();
    let mut worst: f64 = 0.0;
    for day in 0..30 {
        for _ in 0..STEPS_PER_DAY {
            w.step();
        }
        if day == 10 {
            w.apply(Command::WaterChange { fraction: 0.2 }).unwrap();
        }
        worst = worst.max(w.drift_since(start));
    }
    w.check_finite().unwrap();
    println!("conservation: largest drift over 30 tank days {worst:.3e}; {} strains alive", w.reg.strains.len());
    println!("  inventory at start {start:?}");
    println!("  inventory at end   {:?}", w.inventory());
    assert!(worst < 1e-9, "matter drifted by {worst:.3e}");
}

#[test]
#[ignore]
fn gate_cycle_sequence() {
    let days = 60;
    let (s, w) = cycle_run(days);
    println!("day   ammonia   nitrite   nitrate   (µmol/L)");
    for sample in s.iter().step_by(24) {
        println!("{:>3.0} {:>9.2} {:>9.2} {:>9.2}", sample.day, sample.tan * 1e3, sample.no2 * 1e3, sample.no3 * 1e3);
    }
    let (t_tan, tan_peak) = peak(&s, |x| x.tan);
    let (t_no2, no2_peak) = peak(&s, |x| x.no2);
    let last = *s.last().unwrap();
    let t_no3_half = s.iter().find(|x| x.no3 >= 0.5 * last.no3).unwrap().day;
    println!("ammonia peaks on day {t_tan:.1} at {:.1} µmol/L", tan_peak * 1e3);
    println!("nitrite peaks on day {t_no2:.1} at {:.1} µmol/L", no2_peak * 1e3);
    println!("nitrate reaches half its final {:.1} µmol/L on day {t_no3_half:.1}", last.no3 * 1e3);
    println!("{} strains alive after {days} days", w.reg.strains.len());
    assert!(t_tan < t_no2, "ammonia must peak before nitrite: day {t_tan} vs day {t_no2}");
    assert!(t_no2 < days as f64 - 5.0, "nitrite must have peaked and fallen before the end");
    assert!(t_tan < t_no3_half, "nitrate must build up after ammonia peaks");
    assert!((3.0..=30.0).contains(&t_tan), "ammonia peak on day {t_tan}");
    assert!((7.0..=45.0).contains(&t_no2), "nitrite peak on day {t_no2}");
    assert!(last.tan < 0.05 * tan_peak, "ammonia must be gone at the end: {} of peak {}", last.tan, tan_peak);
    assert!(last.no2 < 0.05 * no2_peak, "nitrite must be gone at the end: {} of peak {}", last.no2, no2_peak);
    assert!(last.no3 > 0.0);
}

#[test]
#[ignore]
fn gate_repeatable() {
    let run = |threads: usize| {
        with_threads(threads, || {
            let mut w = small(21);
            for _ in 0..5 * STEPS_PER_DAY {
                w.step();
            }
            w.to_bytes()
        })
    };
    let one = run(1);
    assert!(one == run(1), "two runs with the same seed differ");
    assert!(one == run(6), "one thread and six threads differ");
    println!("repeatable: 5 tank days give identical worlds, run twice and with 1 or 6 threads ({} bytes)", one.len());
}

/// Fills the registry with 200 strains, copies of the seeds, present in every slot.
fn crowd(w: &mut World) {
    let n = w.grid.n_porous();
    let seeds = seed_registry(n, 1.0, &w.params).strains;
    let mut strains: Vec<Strain> = Vec::new();
    for i in 0..200usize {
        let mut s = seeds[i % seeds.len()].clone();
        s.id = i as u32;
        s.pool_c = 1e-6;
        s.pore_c = vec![1e-6; n];
        s.active.iter_mut().for_each(|a| *a = true);
        strains.push(s);
    }
    w.reg.strains = strains;
    w.reg.next_id = 200;
}

#[test]
#[ignore]
fn gate_speed_worst_case() {
    let mut w = reference(7);
    crowd(&mut w);
    let (mean, worst) = with_threads(2, || {
        w.step(); // the first step builds caches
        let mut times = Vec::new();
        for _ in 0..20 {
            let started = Instant::now();
            w.step();
            times.push(started.elapsed().as_secs_f64());
        }
        (times.iter().sum::<f64>() / times.len() as f64, times.iter().cloned().fold(0.0, f64::max))
    });
    println!(
        "worst case: reference tank, 200 strains in every slot, 2 threads: mean {:.0} ms, worst {:.0} ms per step",
        mean * 1e3,
        worst * 1e3
    );
    println!("  a step covers 10 s of tank time, so real time needs {:.1}% of the two threads", mean / 10.0 * 100.0);
    assert!(mean <= 0.5, "mean step time {mean:.3} s exceeds 0.5 s");
}

#[test]
#[ignore]
fn gate_speed_warmup() {
    let (per_step, strains) = with_threads(6, || {
        let mut w = reference(7);
        for _ in 0..29 * STEPS_PER_DAY {
            w.step();
        }
        let started = Instant::now();
        for _ in 0..STEPS_PER_DAY {
            w.step();
        }
        (started.elapsed().as_secs_f64() / STEPS_PER_DAY as f64, w.reg.strains.len())
    });
    let hours = per_step * 180.0 * STEPS_PER_DAY as f64 / 3600.0;
    println!("warm-up: reference tank on day 30, {strains} strains, 6 threads: {:.2} ms per step", per_step * 1e3);
    println!("  six tank months at that rate take {hours:.1} hours");
    assert!(hours <= 24.0, "a six-month warm-up would take {hours:.1} hours");
}
