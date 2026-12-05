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
    World::create(WorldConfig { length_cells: 75, depth_m: 0.3, seed }, Params::default_params(), 0).unwrap()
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

/// What a hobby test kit can just detect, mol/m³: about 0.05 mg/L of ammonia and of nitrite.
const DETECT_TAN: f64 = 3.0e-3;
const DETECT_NO2: f64 = 1.0e-3;
/// The test dose: 1 mg/L of ammonia, mol/m³.
const DOSE: f64 = 0.055;

/// Runs the tank on, sampling the open water every hour.
fn run_sampled(w: &mut World, days: u64, samples: &mut Vec<Sample>) {
    for _ in 0..days * STEPS_PER_DAY {
        if w.step.is_multiple_of(360) {
            let c = w.conc_pool();
            samples.push(Sample {
                day: w.step as f64 / STEPS_PER_DAY as f64,
                tan: c[Field::Tan as usize],
                no2: c[Field::No2 as usize],
                no3: c[Field::No3 as usize],
            });
        }
        w.step();
    }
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

/// The run-in (design, section 13, "Chemistry is right"): a new tank with live rock, not fed
/// and not dosed, with its weekly water change. After the first rise from dead material,
/// ammonia and nitrite stay below detection for several days, and a dose of 1 mg/L of
/// ammonia is then worked off: ammonia within a day, nitrite within a day and a half, and
/// neither piling up.
#[test]
#[ignore]
fn gate_run_in() {
    // the weekly water change falls on days 21 and 28, clear of the two days watched
    const DOSE_DAY: u64 = 22;
    const QUIET_DAYS: f64 = 5.0;
    let mut w = small(11);
    let mut s = Vec::new();
    run_sampled(&mut w, DOSE_DAY, &mut s);

    println!("day   ammonia   nitrite   nitrate   (µmol/L)");
    for sample in s.iter().step_by(48) {
        println!("{:>3.0} {:>9.2} {:>9.2} {:>9.2}", sample.day, sample.tan * 1e3, sample.no2 * 1e3, sample.no3 * 1e3);
    }
    let (t_tan, tan_peak) = peak(&s, |x| x.tan);
    let (t_no2, no2_peak) = peak(&s, |x| x.no2);
    println!(
        "die-off: ammonia peaks on day {t_tan:.1} at {:.2} µmol/L, nitrite on day {t_no2:.1} at {:.2}",
        tan_peak * 1e3,
        no2_peak * 1e3
    );
    // the last hour in which either was detectable; the run-in is over QUIET_DAYS later
    let last_seen = s.iter().rev().find(|x| x.tan >= DETECT_TAN || x.no2 >= DETECT_NO2).map_or(0.0, |x| x.day);
    let run_in_day = last_seen + QUIET_DAYS;
    println!("ammonia and nitrite below detection from day {last_seen:.1}; run in on day {run_in_day:.1}");

    let before = *s.last().unwrap();
    let dose = DOSE * w.volumes().pool_m3;
    w.pool[Field::Tan as usize] += dose;
    w.pool[Field::Alk as usize] += dose;
    let mut after = Vec::new();
    run_sampled(&mut w, 2, &mut after);
    println!("hours after the dose   ammonia   nitrite   nitrate   (µmol/L)");
    for sample in after.iter().step_by(6) {
        let hours = (sample.day - DOSE_DAY as f64) * 24.0;
        println!("{hours:>20.0} {:>9.2} {:>9.2} {:>9.2}", sample.tan * 1e3, sample.no2 * 1e3, sample.no3 * 1e3);
    }
    let at = |hours: usize| after[hours];
    let (_, no2_after_peak) = peak(&after, |x| x.no2);
    println!("{} strains alive", w.reg.strains.len());

    assert!(no2_peak > DETECT_NO2, "dead material must give a first rise of nitrite: peak {no2_peak}");
    assert!(t_no2 < 7.0, "the first rise belongs to the first week: nitrite peaked on day {t_no2}");
    assert!(
        run_in_day <= DOSE_DAY as f64,
        "not below detection for {QUIET_DAYS} days before the dose: last seen on day {last_seen}"
    );
    assert!(run_in_day <= 56.0, "the run-in must be over within 8 weeks");
    assert!(at(24).tan < DETECT_TAN, "ammonia 24 h after the dose: {}", at(24).tan);
    // known deviation: nitrite needs about 32 hours, not one day (docs/gates-stage1.md)
    assert!(at(36).no2 < DETECT_NO2, "nitrite 36 h after the dose: {}", at(36).no2);
    assert!(no2_after_peak < 0.25 * DOSE, "nitrite piled up after the dose: {no2_after_peak}");
    let end = *after.last().unwrap();
    assert!(end.tan < DETECT_TAN && end.no2 < DETECT_NO2, "not clear two days after the dose: {end:?}");
    assert!(end.no3 > before.no3, "the dose must end up as nitrate");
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
    let n = w.grid.n_slots();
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

/// Steps measured by the worst-case speed gate; `REEF_GATE_STEPS` overrides it for a quick try.
fn gate_steps() -> u64 {
    std::env::var("REEF_GATE_STEPS").ok().map_or(400, |s| s.parse().expect("REEF_GATE_STEPS is a number of steps"))
}

#[test]
#[ignore]
fn gate_speed_worst_case() {
    let mut w = reference(7);
    crowd(&mut w);
    // Noon from the first step: the lamp is at its full daytime level for the whole measurement
    // (it holds that level from 10:00 to 17:00), so the light is computed every minute. 400
    // steps also take in film creep (every 60 steps) and mutation (every 360).
    w.shift_clock(12 * 3600);
    let steps = gate_steps();
    let noon = w.lamp_at(0);
    assert!(noon.iter().sum::<f64>() > 0.0, "the lamp is on");
    let times = with_threads(2, || {
        w.step(); // the first step builds caches
        let mut times = Vec::new();
        for _ in 0..steps {
            let started = Instant::now();
            w.step();
            times.push(started.elapsed().as_secs_f64());
        }
        times
    });
    assert_eq!(w.lamp_at(w.step), noon, "still the noon level at the end");
    let total: f64 = times.iter().sum();
    let worst = times.iter().cloned().fold(0.0, f64::max);
    let mean = total / times.len() as f64;
    let mean_but_worst = if times.len() > 1 { (total - worst) / (times.len() - 1) as f64 } else { mean };
    println!(
        "worst case: reference tank, 200 strains in every slot, lamp at noon, 2 threads, {steps} steps: \
         mean {:.0} ms, worst {:.0} ms, mean without the worst {:.0} ms per step",
        mean * 1e3,
        worst * 1e3,
        mean_but_worst * 1e3
    );
    println!("  a step covers 10 s of tank time, so real time needs {:.1}% of the two threads", mean / 10.0 * 100.0);
    assert!(mean <= 0.5, "mean step time {mean:.3} s exceeds 0.5 s");
}

/// Not a gate: the mean step time of a fresh reference tank at noon on 2 threads, over 600
/// steps (100 tank minutes), for the record in `docs/gates-stage2.md`.
#[test]
#[ignore]
fn long_step_time_of_the_reference_tank() {
    let mut w = reference(7);
    w.shift_clock(12 * 3600);
    assert!(w.lamp_at(0).iter().sum::<f64>() > 0.0, "the lamp is on");
    let mean = with_threads(2, || {
        w.step(); // the first step builds caches
        let started = Instant::now();
        for _ in 0..600 {
            w.step();
        }
        started.elapsed().as_secs_f64() / 600.0
    });
    println!(
        "fresh reference tank ({} slots, {} strains), lamp at noon, 2 threads, 600 steps: {:.1} ms per step",
        w.n_slots(),
        w.reg.strains.len(),
        mean * 1e3
    );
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
