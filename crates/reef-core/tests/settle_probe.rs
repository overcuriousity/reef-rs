//! A probe, not a gate: where a tank's particles lie after a few fed days, by kind of place,
//! and how much oxygen its rock insides keep. It reads only what every format since 9 has (the
//! grids, the pore water), so the same file runs on the program before the flow solve and
//! after it, for the comparison of the two settling rules.
//!
//! WORLD=path/to/world.reef LAMP=1000 FEED=0.18 DAYS=7 cargo test -p reef-core --release --test settle_probe -- --ignored --nocapture
//!
//! Places (upward-facing slots open to the water above; the rest is "elsewhere"):
//! - sheltered rock tops: the rock layer's rock with rock at least 4 cells higher within 8 cells
//!   on both sides (a valley's floor), or rock within 10 cells overhead (a cave's floor);
//! - exposed rock tops: the rock layer's other rock;
//! - sand at the rock's foot: the rock layer's sand within 3 cells of rock along the row or the row above;
//! - sand in the corners: other sand within 4 cells of either end glass;
//! - open sand: the rock layer's other sand;
//! - front sand under the jet: the front layer's sand in the right third, where the turbine blows;
//! - front sand elsewhere.

use reef_core::equipment::Command;
use reef_core::fields::Field;
use reef_core::grid::{CellKind, Grid};

const N: usize = 8;
/// The last place: everything that is no upward-facing slot open to the water.
const ELSEWHERE: usize = N - 1;
const PLACES: [&str; N] = [
    "rock tops, sheltered",
    "rock tops, exposed",
    "sand at the rock's foot",
    "sand in the corners",
    "open sand",
    "front sand under the jet",
    "front sand elsewhere",
    "elsewhere (sides, faces, insides, deeper sand)",
];

fn place_of(grid: &Grid, slot: usize, front: bool) -> usize {
    if slot >= grid.n_porous() || !grid.open_above(slot) {
        return ELSEWHERE;
    }
    let (x, y) = grid.slot_xy(slot);
    if front {
        return if x >= grid.w * 2 / 3 { 5 } else { 6 };
    }
    if grid.kind(x, y) == CellKind::Rock {
        return if sheltered(grid, x, y) { 0 } else { 1 };
    }
    let near_rock = (x.saturating_sub(3)..(x + 4).min(grid.w))
        .any(|xx| grid.kind(xx, y) == CellKind::Rock || (y > 0 && grid.kind(xx, y - 1) == CellKind::Rock));
    if near_rock {
        2
    } else if x < 4 || x + 4 >= grid.w {
        3
    } else {
        4
    }
}

/// Whether the rock top at (x, y) lies in a valley (rock at least 4 cells higher within 8
/// cells on both sides) or under an overhang (rock within 10 cells above it).
fn sheltered(grid: &Grid, x: usize, y: usize) -> bool {
    let higher = |xs: std::ops::Range<usize>| {
        xs.into_iter().any(|xx| (0..y.saturating_sub(3)).any(|yy| grid.kind(xx, yy) == CellKind::Rock))
    };
    let roof = (y.saturating_sub(10)..y.saturating_sub(1)).any(|yy| grid.kind(x, yy) == CellKind::Rock);
    (higher(x.saturating_sub(8)..x) && higher((x + 1)..(x + 9).min(grid.w))) || roof
}

/// Particle carbon per place, mol, and the slot count of each.
fn tally(w: &reef_core::world::World) -> ([f64; N], [usize; N]) {
    let mut c = [0.0; N];
    let mut n = [0usize; N];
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
    let gained: Vec<f64> = (0..N).map(|k| (after[k] - before[k]).max(0.0)).collect();
    let total: f64 = gained.iter().sum();
    let held: f64 = after.iter().sum();
    println!("{days} days; particle carbon in rock and sand {held:.4e} mol, of it gained {total:.4e} mol");
    for k in 0..N {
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

/// The bed shear by place, from the tank's solved current as loaded: no steps. For every
/// upward-facing slot open to the water, the speed of the layer's water above it, and whether
/// particles land there (below `tau_settle_pa`) or are lifted (above `tau_lift_pa`).
///
/// WORLD=path/to/world.reef cargo test -p reef-core --release --test settle_probe shear_probe -- --ignored --nocapture
#[test]
#[ignore]
fn shear_probe() {
    let w = load_world();
    let p = reef_core::params::Params::default_params();
    let [rock_flow, front_flow] = w.speeds();
    let mut rows: Vec<Vec<f64>> = vec![Vec::new(); N];
    for (grid, flow, front) in [(&w.grid, &rock_flow, false), (&w.front, &front_flow, true)] {
        for slot in 0..grid.n_porous() {
            let k = place_of(grid, slot, front);
            if k == ELSEWHERE {
                continue;
            }
            let (x, y) = grid.slot_xy(slot);
            rows[k].push(flow.speed[(y - 1) * grid.w + x] as f64);
        }
    }
    let tau =
        |u: f64| reef_core::hydro::bed_shear_pa(u, reef_core::transport::BED_HEIGHT_M, &p.hydro, p.physics.rho_sw);
    println!(
        "settle below {:.4} m/s, lift above {:.4} m/s",
        speed_at(&p, p.hydro.tau_settle_pa),
        speed_at(&p, p.hydro.tau_lift_pa)
    );
    for (k, u) in rows.iter_mut().enumerate().take(ELSEWHERE) {
        u.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let n = u.len().max(1) as f64;
        let settle: f64 = u.iter().map(|&v| (1.0 - tau(v) / p.hydro.tau_settle_pa).max(0.0)).sum::<f64>() / n;
        let lifts = u.iter().filter(|&&v| tau(v) > p.hydro.tau_lift_pa).count();
        let q = |f: f64| u.get(((u.len() as f64 - 1.0) * f) as usize).copied().unwrap_or(0.0);
        println!(
            "{:28} n {:4}  speed min {:.4} p25 {:.4} med {:.4} p75 {:.4} max {:.4}  mean settle share {:.3}  lifted {:4}",
            PLACES[k],
            u.len(),
            q(0.0),
            q(0.25),
            q(0.5),
            q(0.75),
            q(1.0),
            settle,
            lifts
        );
    }
}

fn speed_at(p: &reef_core::params::Params, tau: f64) -> f64 {
    let log = (reef_core::transport::BED_HEIGHT_M / p.hydro.z0_m).ln().max(1.0);
    (tau / p.physics.rho_sw).sqrt() * log / p.hydro.kappa
}

/// The speed of each layer's water by height above the bed, every 8th column: how fast the
/// water above rock and sand gets with distance, and the pumps.
#[test]
#[ignore]
fn height_probe() {
    let w = load_world();
    println!("grid {} x {}; pumps {:?}", w.grid.w, w.grid.h, w.equip.pumps);
    let [rock_flow, front_flow] = w.speeds();
    for (name, g, f) in [("rock", &w.grid, &rock_flow), ("front", &w.front, &front_flow)] {
        for x in (2..g.w).step_by(8) {
            let Some(top) = (0..g.h).find(|&y| g.kind(x, y) != CellKind::Water) else { continue };
            let ups: Vec<String> = [1usize, 2, 3, 4, 6, 8, 12, 16, 24]
                .iter()
                .filter(|&&d| d <= top)
                .map(|&d| format!("{:.3}", f.speed[(top - d) * g.w + x]))
                .collect();
            println!("{name} x {x:3} bed y {top:3} {:?}  up 1,2,3,4,6,8,12,16,24: {}", g.kind(x, top), ups.join(" "));
        }
    }
}

/// The corals' patches by the speed they meet (the day's solve over the colony's depth, as
/// `World::patch_envs` takes it) against their stress, and that speed against the fastest
/// water within 3 environment cells that no coral fills.
///
/// WORLD=path/to/world.reef cargo test -p reef-core --release --test settle_probe coral_flow_probe -- --ignored --nocapture
#[test]
#[ignore]
fn coral_flow_probe() {
    use reef_core::config::FINE;
    let w = load_world();
    let speeds = w.speeds();
    for (si, sp) in w.corals.species.iter().enumerate() {
        let bleach_at = sp.body.bleach_at;
        // bins of the speed met, m/s
        let edges = [0.0, 0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 1.0];
        let mut n = [0usize; 7];
        let mut stress = [0.0f64; 7];
        let mut over = [0usize; 7];
        let mut ratio = Vec::new();
        for c in w.corals.colonies.iter().filter(|c| c.alive && c.species as usize == si) {
            let half = c.depth_m / 2.0 / w.cfg.depth_m;
            let middle = reef_core::config::DRAW_DEPTH[c.layer as usize];
            let g = if c.layer as usize == 0 { &w.grid } else { &w.front };
            let flow = &speeds[c.layer as usize];
            for cell in &c.cells {
                let (ex, ey) = (cell.x as usize / FINE, cell.y as usize / FINE);
                let u = w.current.span_speed(middle - half, middle + half, ex, ey) as f64;
                let k = (0..7).find(|&k| u < edges[k + 1]).unwrap_or(6);
                n[k] += 1;
                stress[k] += cell.stress as f64;
                if cell.stress as f64 > bleach_at {
                    over[k] += 1;
                }
                // the fastest water nearby in the layer's band (the colony's own cells are in it too)
                let mut amb = 0.0f64;
                for yy in ey.saturating_sub(3)..(ey + 4).min(g.h) {
                    for xx in ex.saturating_sub(3)..(ex + 4).min(g.w) {
                        amb = amb.max(flow.speed[yy * g.w + xx] as f64);
                    }
                }
                if amb > 0.0 {
                    ratio.push(u / amb);
                }
            }
        }
        let total: usize = n.iter().sum();
        if total == 0 {
            continue;
        }
        let needs = sp.needs(&w.params);
        println!(
            "{}: {} patches, bleach_at {}; needs: flow_min {:?} m/s, par_min {:?}, par_stress {:?}",
            sp.name, total, bleach_at, needs.flow_min, needs.par_min, needs.par_stress
        );
        for k in 0..7 {
            println!(
                "  speed {:.3}-{:.3} m/s: {:5} patches ({:4.1} %), mean stress {:.3}, at or over bleach_at {:4}",
                edges[k],
                edges[k + 1],
                n[k],
                100.0 * n[k] as f64 / total as f64,
                stress[k] / n[k].max(1) as f64,
                over[k]
            );
        }
        ratio.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let q = |f: f64| ratio.get(((ratio.len() as f64 - 1.0) * f) as usize).copied().unwrap_or(0.0);
        let under = ratio.iter().filter(|&&r| r < 0.1).count();
        println!(
            "  speed met / fastest nearby: p10 {:.3} p25 {:.3} med {:.3}; under 0.1 (the old canopy_flow floor): {} of {}",
            q(0.1),
            q(0.25),
            q(0.5),
            under,
            ratio.len()
        );
    }
}

/// The tank named by `WORLD`; with `RESOLVE=1` its water solved anew by this program (cold),
/// with the layers' mean speeds before and after.
fn load_world() -> reef_core::world::World {
    let path = std::env::var("WORLD").expect("WORLD names a tank");
    let mut w = reef_core::save::load(std::path::Path::new(&path)).unwrap();
    if std::env::var("RESOLVE").is_ok_and(|v| v == "1") {
        let means = |w: &reef_core::world::World| {
            let [r, f] = w.speeds();
            let m = |v: &[f32]| {
                let open: Vec<f64> = v.iter().filter(|s| **s > 0.0).map(|s| *s as f64).collect();
                open.iter().sum::<f64>() / open.len().max(1) as f64
            };
            (m(&r.speed), m(&f.speed))
        };
        let before = means(&w);
        let t = std::time::Instant::now();
        let (current, _, report) = reef_core::hydro::solve_flow(&w.flow_input(), &w.params.hydro, None);
        w.current = current;
        let after = means(&w);
        println!(
            "solved anew in {:.1} s ({report:?}); mean speed rock layer {:.4} -> {:.4}, front layer {:.4} -> {:.4} m/s",
            t.elapsed().as_secs_f64(),
            before.0,
            after.0,
            before.1,
            after.1
        );
    }
    w
}
