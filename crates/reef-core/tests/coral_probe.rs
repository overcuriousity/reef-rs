//! A probe, not a gate: how a tank's corals fare over a few days under a lamp of a given
//! strength. Per species, each day: living colonies, host and symbiont carbon, symbionts per
//! host carbon, skeleton, the patches' light stress (mean, 90th percentile, most) and the share
//! of patches at or above the species' bleaching stress.
//!
//! FEED: grams of food a day from the automatic feeder, in two meals at 09:00 and 18:00 (unset:
//! the tank's own feeder as it is; 0: none).
//!
//! WORLD=path/to/world.reef LAMP=1000 DAYS=7 cargo test -p reef-core --release --test coral_probe -- --ignored --nocapture
use reef_core::Command;

#[test]
#[ignore]
fn coral_probe() {
    let path = std::env::var("WORLD").expect("WORLD names a tank");
    let mut w = reef_core::save::load(std::path::Path::new(&path)).unwrap();
    let env = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    w.apply(Command::SetLampStrength { surface_par: env("LAMP", 1000.0) }).unwrap();
    if let Ok(v) = std::env::var("FEED") {
        let grams: f64 = v.parse().expect("FEED is grams a day");
        let times_s = if grams > 0.0 { vec![9 * 3600, 18 * 3600] } else { Vec::new() };
        w.apply(Command::SetFeeder { times_s, grams: grams / 2.0 }).unwrap();
    }
    println!("feeder: {:?}", w.equip.feeder);
    let days = env("DAYS", 7.0) as u64;
    for day in 0..=days {
        {
            let c = w.conc_pool();
            let m3 = w.volumes().pool_m3;
            let drift: f64 = w.reg.strains.iter().map(|s| s.pool_c).sum();
            println!(
                "day {day:2} water: particles {:.3e} mol C/m3 (N {:.3e}), drifting cells {:.3e} mol C/m3, dissolved organic C {:.3e} mol/m3",
                c[reef_core::fields::Field::PomC as usize],
                c[reef_core::fields::Field::PomN as usize],
                drift / m3,
                c[reef_core::fields::Field::DomLC as usize]
            );
        }
        for (s, sp) in w.corals.species.iter().enumerate() {
            let cols: Vec<_> = w.corals.colonies.iter().filter(|c| c.alive && c.species as usize == s).collect();
            let host: f64 = cols.iter().flat_map(|c| &c.cells).map(|c| c.host_c).sum();
            let sym: f64 = cols.iter().flat_map(|c| &c.cells).map(|c| c.sym_c).sum();
            let skel: f64 = cols.iter().map(|c| c.skeleton_mol).sum();
            let reserve: f64 = cols.iter().map(|c| c.reserve_c).sum();
            let mut stress: Vec<f64> = cols.iter().flat_map(|c| &c.cells).map(|c| c.stress as f64).collect();
            stress.sort_by(|a, b| a.total_cmp(b));
            let n = stress.len().max(1) as f64;
            let at =
                |q: f64| stress.get(((stress.len().saturating_sub(1)) as f64 * q) as usize).copied().unwrap_or(0.0);
            let bleaching = stress.iter().filter(|s| **s >= sp.body.bleach_at).count() as f64 / n;
            println!(
                "day {day:2} {:24} alive {:2}  host {:.4e}  sym {:.4e}  sym/host {:.3}  reserve {:.3e}  skeleton {:.5e}  stress mean {:.3} p90 {:.3} max {:.3}  bleaching {:.1}%",
                sp.name,
                cols.len(),
                host,
                sym,
                if host > 0.0 { sym / host } else { 0.0 },
                reserve,
                skel,
                stress.iter().sum::<f64>() / n,
                at(0.9),
                at(1.0),
                100.0 * bleaching
            );
        }
        if day < days {
            for _ in 0..8640 {
                w.step();
            }
        }
    }
}
