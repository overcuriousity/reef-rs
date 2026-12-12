//! A probe, not a gate: patch 3's one multi-day side-world check (stage 3 cast design, section
//! 10; plan 3b, Task 7, 2026-12-11). Run once, on demand, when the patch is complete:
//!
//! WORLD=path/to/tank.world DAYS=30 FEED=0.18 LAMP=1000 cargo test -p reef-core --release --test detritus_probe -- --ignored --nocapture
//!
//! `SAVE=path` writes the tank at the end, for a second leg.
//!
//! It sets the lamp and the feeder (`FEED` grams a day in two meals, 0 for none) and runs the
//! days. At every tank noon and midnight it prints, for each species that hides in pools, its
//! heads and the share outside; the swarm and forager animals on the front glass; the carbon of
//! the grazer strains and of all strains in the films of the rock's insides, the rock's surfaces
//! (rock cells beside water) and the deep sand (sand cells not beside water); the particles in
//! the pores of rock and sand; the open water's phosphate; and the drift of the books. It
//! asserts only that the books close.

use reef_core::equipment::Command;
use reef_core::fields::Field;
use reef_core::grid::{CellKind, Grid};
use reef_core::strain::Ability;
use reef_core::world::World;

/// Where a slot lies, for the sums: 0 rock inside, 1 rock surface, 2 deep sand, 3 top sand.
fn place(g: &Grid, x: usize, y: usize) -> usize {
    let open = g.neighbours(x, y).any(|(nx, ny)| g.kind(nx, ny) == CellKind::Water);
    match (g.kind(x, y), open) {
        (CellKind::Rock, false) => 0,
        (CellKind::Rock, true) => 1,
        (_, false) => 2,
        _ => 3,
    }
}

/// Sums of `of(slot)` over the four places of both layers' slots.
fn by_place(w: &World, of: &dyn Fn(usize) -> f64) -> [f64; 4] {
    let mut out = [0.0; 4];
    for (layer, grid) in [(reef_core::config::Layer::Rock, &w.grid), (reef_core::config::Layer::Front, &w.front)] {
        let base = w.slot_base(layer);
        for local in 0..grid.n_slots() {
            let (x, y) = grid.cell_of(local);
            out[place(grid, x, y)] += of(base + local);
        }
    }
    out
}

/// The animals on the front glass, by species index.
fn on_glass(w: &World) -> Vec<usize> {
    let mut n = vec![0; w.animals.defs.len()];
    // GLASS-COUNT: the base program keeps the flag on the forager only (patch 3b moved it).
    for a in w.animals.list.iter().chain(w.animals.foragers.iter().map(|f| &f.a)).filter(|a| a.on_glass) {
        n[a.species as usize] += 1;
    }
    // GLASS-COUNT END
    n
}

#[test]
#[ignore]
fn detritus_probe() {
    let path = std::env::var("WORLD").expect("WORLD names a tank");
    let (mut w, format) = reef_core::save::load_any(std::path::Path::new(&path)).unwrap();
    let env = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    w.apply(Command::SetLampStrength { surface_par: env("LAMP", 1000.0) }).unwrap();
    let grams = env("FEED", 0.18);
    let times_s = if grams > 0.0 { vec![9 * 3600, 18 * 3600] } else { Vec::new() };
    w.apply(Command::SetFeeder { times_s, grams: grams / 2.0 }).unwrap();
    let start = w.inventory();
    let report = |w: &World| {
        let mut line = format!("day {:6.2}", w.step as f64 / 8640.0);
        for (sp, d) in w.animals.defs.iter().enumerate() {
            if d.pool.is_none() {
                continue;
            }
            let heads = w.animals.heads_of(sp as u16);
            let out = w.animals.list.iter().filter(|a| a.species as usize == sp).count() as f64 * f64::from(d.represents);
            line += &format!(" | {} {heads:.0} ({:.2} % out)", d.name, 100.0 * out / heads.max(1.0));
        }
        let glass = on_glass(w);
        let names: Vec<String> =
            w.animals.defs.iter().zip(&glass).filter(|(_, n)| **n > 0).map(|(d, n)| format!("{} {n}", d.name)).collect();
        line += &format!(" | glass [{}]", names.join(", "));
        let grazers: Vec<_> = w.reg.strains.iter().filter(|s| s.has(Ability::Graze)).collect();
        let g = by_place(w, &|slot| grazers.iter().map(|s| s.pore_c[slot]).sum());
        let all = by_place(w, &|slot| w.reg.strains.iter().map(|s| s.pore_c[slot]).sum());
        let pom = by_place(w, &|slot| w.pore.f[Field::PomC as usize][slot]);
        let gw: f64 = grazers.iter().map(|s| s.pool_c).sum();
        let po4_um = 1e6 * w.pool[Field::Po4 as usize] / w.volumes().pool_m3 / 1000.0;
        line += &format!(
            " | grazers in/surf/deep/water {:.2e} {:.2e} {:.2e} {:.2e} | films in/surf/deep {:.2e} {:.2e} {:.2e} \
             | pom rock {:.2e} sand {:.2e} | po4 {po4_um:.3} uM | drift {:.1e}",
            g[0],
            g[1],
            g[2],
            gw,
            all[0],
            all[1],
            all[2],
            pom[0] + pom[1],
            pom[2] + pom[3],
            w.drift_since(start)
        );
        println!("{line}");
    };
    println!("read format {format}, {} pools, {} strains", w.animals.pools.len(), w.reg.strains.len());
    report(&w);
    let steps = (env("DAYS", 30.0) * 8640.0) as u64;
    for _ in 0..steps {
        w.step();
        let s = w.clock.second_of_day(w.step);
        if s < 10 || (43_200..43_210).contains(&s) {
            report(&w);
        }
    }
    assert!(w.drift_since(start) < 1e-9, "the books close: drift {}", w.drift_since(start));
    // SAVE names a file for the tank at the end, so a long run can go on in a second leg.
    if let Ok(out) = std::env::var("SAVE") {
        reef_core::save::save(&w, std::path::Path::new(&out)).unwrap();
    }
}

/// Makes a variant of the default tank for the cause search of patch 3's findings (owner,
/// 2026-12-11; run on demand only):
///
/// OUT=tank.world DEAD_C_SCALE=1.0 WORMS=1 AMPHIPODS=1 cargo test -p reef-core --release --test detritus_probe -- --ignored --nocapture make_variant
///
/// The tank of `reef new --seed 7 --start-unix 0`, with the live rock's dead material
/// (`live_rock.dead_c`) scaled by `DEAD_C_SCALE`, and the worms' and the amphipods' seeding
/// densities kept (1) or set to none (0). It prints the dead material left in the pores.
#[test]
#[ignore]
fn make_variant() {
    let env = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let mut params = reef_core::params::Params::default_params();
    params.live_rock.dead_c *= env("DEAD_C_SCALE", 1.0);
    params.animal.worms_per_l_rock *= env("WORMS", 1.0);
    params.animal.amphipods_per_l_rock *= env("AMPHIPODS", 1.0);
    let cfg = reef_core::config::WorldConfig { length_cells: 216, depth_m: 0.65, seed: 7 };
    let w = World::create(cfg, params, 0).unwrap();
    let pom = by_place(&w, &|slot| w.pore.f[Field::PomC as usize][slot]);
    let heads: Vec<String> = w
        .animals
        .defs
        .iter()
        .enumerate()
        .filter(|(_, d)| d.pool.is_some())
        .map(|(sp, d)| format!("{} {:.0}", d.name, w.animals.heads_of(sp as u16)))
        .collect();
    println!("pom rock {:.4} sand {:.4} | {}", pom[0] + pom[1], pom[2] + pom[3], heads.join(", "));
    let out = std::env::var("OUT").expect("OUT names the tank to write");
    reef_core::save::save(&w, std::path::Path::new(&out)).unwrap();
}
