//! A probe, not a gate: one solve of a tank's water, timed, with the speeds per layer and a
//! map of the rock layer's middle slab.
//!
//! WORLD=path/to/world.reef cargo test -p reef-core --release --test flow_probe -- --ignored --nocapture
//! Without WORLD a fresh reference tank's rock (seed 7), or LEN cells long and DEPTH m deep.
//! MERGE=1 or 2 overrides `hydro.cell_merge`, ITER the iteration cap, TOL the tolerance.
use reef_core::current::{BACK_SLABS, Current, FRONT_SLABS, ROCK_SLABS, is_solid};
use reef_core::grid::Grid;
use reef_core::hydro::{FlowInput, solve_flow};
use reef_core::{Params, WorldConfig};

fn pct(mut v: Vec<f64>, q: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v[((v.len() - 1) as f64 * q) as usize]
}

/// Speeds of the water cells of a layer's slabs.
fn layer_speeds(c: &Current, rock: &Grid, front: &Grid, slabs: std::ops::Range<usize>) -> Vec<f64> {
    let mut out = Vec::new();
    for s in slabs {
        for y in 0..c.h {
            for x in 0..c.w {
                if !is_solid(rock, front, s, x, y) {
                    out.push(c.speed(s, x, y) as f64);
                }
            }
        }
    }
    out
}

/// CPU seconds this process has used (user and system), from /proc; clock ticks of 1/100 s.
fn cpu_s() -> f64 {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let after = stat.rsplit(')').next().unwrap_or("");
    let f: Vec<&str> = after.split_whitespace().collect();
    let tick = |k: usize| f.get(k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    (tick(11) + tick(12)) / 100.0
}

#[test]
#[ignore]
fn flow_probe() {
    let mut p = Params::default_params();
    let input = match std::env::var("WORLD") {
        Ok(path) => {
            let w = reef_core::save::load(std::path::Path::new(&path)).unwrap();
            p = w.params.clone();
            w.flow_input()
        }
        Err(_) => {
            let mut cfg = WorldConfig::reference(7);
            if let Some(n) = std::env::var("LEN").ok().and_then(|v| v.parse().ok()) {
                cfg.length_cells = n;
            }
            if let Some(d) = std::env::var("DEPTH").ok().and_then(|v| v.parse().ok()) {
                cfg.depth_m = d;
            }
            let rock = reef_core::generate_layout(&cfg);
            let front = reef_core::layout::front_bed(&rock);
            let pumps = reef_core::flow::default_pumps(&rock, &front, &cfg, &p.hydro);
            FlowInput { height_m: rock.h as f64 * 0.006, rock, front, depth_m: cfg.depth_m, corals: Vec::new(), pumps }
        }
    };
    if let Some(m) = std::env::var("MERGE").ok().and_then(|v| v.parse().ok()) {
        p.hydro.cell_merge = m;
    }
    if let Some(m) = std::env::var("ITER").ok().and_then(|v| v.parse().ok()) {
        p.hydro.max_iter = m;
    }
    if let Some(t) = std::env::var("TOL").ok().and_then(|v| v.parse().ok()) {
        p.hydro.tol = t;
    }
    for pump in &input.pumps {
        println!("pump {pump:?}");
    }
    let started = std::time::Instant::now();
    let cpu0 = cpu_s();
    let (c, field, report) = solve_flow(&input, &p.hydro, None);
    let secs = started.elapsed().as_secs_f64();
    let cpu = cpu_s() - cpu0;
    println!(
        "tank {} x {} cells, {} corals; merge {}; solve {secs:.1} s ({cpu:.1} s of CPU), {} iterations, converged {}, residual {:.2e}",
        c.w,
        c.h,
        input.corals.len(),
        p.hydro.cell_merge,
        report.iterations,
        report.converged,
        report.residual
    );
    let warm = std::time::Instant::now();
    let (_, _, again) = solve_flow(&input, &p.hydro, Some(&field));
    println!("warm start: {:.1} s, {} iterations", warm.elapsed().as_secs_f64(), again.iterations);
    for (name, slabs) in [("front", FRONT_SLABS), ("rock", ROCK_SLABS), ("back", BACK_SLABS)] {
        let v = layer_speeds(&c, &input.rock, &input.front, slabs);
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        println!(
            "{name:>5}: mean {:.3} m/s, 10 % {:.3}, 50 % {:.3}, 90 % {:.3}, max {:.3}",
            mean,
            pct(v.clone(), 0.1),
            pct(v.clone(), 0.5),
            pct(v.clone(), 0.9),
            pct(v, 1.0)
        );
    }
    // the rock layer's middle slab, every second cell: ' ' still, '.' < 1 cm/s, ':' < 3, '-' < 6,
    // '=' < 10, '#' faster; 'X' rock or sand
    let s = ROCK_SLABS.start + 1;
    println!("rock layer, middle slab:");
    for y in (0..c.h).step_by(2) {
        let row: String = (0..c.w)
            .step_by(2)
            .map(|x| {
                if is_solid(&input.rock, &input.front, s, x, y) {
                    return 'X';
                }
                let v = c.speed(s, x, y);
                match v {
                    v if v < 0.001 => ' ',
                    v if v < 0.01 => '.',
                    v if v < 0.03 => ':',
                    v if v < 0.06 => '-',
                    v if v < 0.10 => '=',
                    _ => '#',
                }
            })
            .collect();
        println!("{row}");
    }
}
