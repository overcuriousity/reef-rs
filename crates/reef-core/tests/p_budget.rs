//! A probe, not a gate: where a tank's phosphorus sits, each day. FEED and LAMP as in coral_probe.
//!
//! WORLD=path LAMP=1000 FEED=0.18 DAYS=2 cargo test -p reef-core --release --test p_budget -- --ignored --nocapture
use reef_core::Command;
use reef_core::fields::Field;
use reef_core::inventory::{biomass_elements, field_elements};

#[test]
#[ignore]
fn p_budget() {
    let path = std::env::var("WORLD").expect("WORLD names a tank");
    let mut w = reef_core::save::load(std::path::Path::new(&path)).unwrap();
    let env = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    w.apply(Command::SetLampStrength { surface_par: env("LAMP", 1000.0) }).unwrap();
    let grams = env("FEED", 0.18);
    w.apply(Command::SetFeeder { times_s: vec![9 * 3600, 18 * 3600], grams: grams / 2.0 }).unwrap();
    let days = env("DAYS", 2.0) as u64;
    for day in 0..=days {
        let p_of = |f: Field| field_elements(f).p;
        let pool: Vec<(Field, f64)> = Field::ALL.iter().map(|f| (*f, w.pool[*f as usize] * p_of(*f))).filter(|x| x.1 > 0.0).collect();
        let pore: Vec<(Field, f64)> = Field::ALL.iter().map(|f| (*f, w.pore.f[*f as usize].iter().sum::<f64>() * p_of(*f))).filter(|x| x.1 > 0.0).collect();
        let bp = biomass_elements().p;
        let mut by_strain: Vec<(usize, f64)> = w.reg.strains.iter().enumerate().map(|(i, s)| (i, s.total_c() * bp)).collect();
        by_strain.sort_by(|a, b| b.1.total_cmp(&a.1));
        println!("day {day} P mol: open water {:?}", pool.iter().map(|(f, v)| format!("{f:?} {v:.3e}")).collect::<Vec<_>>());
        println!("day {day} P mol: pores {:?}", pore.iter().map(|(f, v)| format!("{f:?} {v:.3e}")).collect::<Vec<_>>());
        println!("day {day} P mol: microbes {:.3e} (largest strains {:?})", by_strain.iter().map(|x| x.1).sum::<f64>(), &by_strain[..by_strain.len().min(4)].iter().map(|(i, v)| format!("strain {i} {v:.3e}")).collect::<Vec<_>>());
        println!("day {day} P mol: corals {:.3e}  exported {:.3e}  imported {:.3e}  total {:.3e}", w.corals.elements().p, w.ledger.exported.p, w.ledger.imported.p, w.inventory().p);
        if day < days {
            for _ in 0..8640 {
                w.step();
            }
        }
    }
}
