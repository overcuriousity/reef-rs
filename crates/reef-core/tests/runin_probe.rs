//! A probe for tuning the run-in, not a gate: one unfed live-rock tank, printed day by day,
//! followed by the dose test (1 mg/L of ammonia, watched for two days).
//!
//! cargo test -p reef-core --release --test runin_probe -- --ignored --nocapture
//!
//! Switches (environment variables; unset means the default parameters):
//!   DAYS    tank days before the dose (default 20)
//!   SEED    world seed (default 11)
//!   MORT    microbe.mortality, 1/day
//!   DEAD    live_rock.dead_c, mol C per m3 pore water
//!   LEAN    1 = weak starting films: live_rock.c = [0.1, 0.05, 2, 2, 0.2, 0.1, 0.1, 0.1]
//!   REFUGE  microbe.graze_refuge
//!   AOX     multiplies microbe.kin.amm_ox.vmax
//!   NOX     multiplies microbe.kin.nit_ox.vmax
use reef_core::fields::Field;
use reef_core::{Params, World, WorldConfig};

const STEPS_PER_DAY: u64 = 8640;

fn env(key: &str, default: f64) -> f64 {
    std::env::var(key).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn micromolar(w: &World, f: Field) -> f64 {
    w.conc_pool()[f as usize] * 1e3
}

#[test]
#[ignore]
fn runin_probe() {
    let mut p = Params::default_params();
    p.microbe.graze_refuge = env("REFUGE", p.microbe.graze_refuge);
    p.microbe.mortality = env("MORT", p.microbe.mortality);
    p.live_rock.dead_c = env("DEAD", p.live_rock.dead_c);
    p.microbe.kin.amm_ox.vmax *= env("AOX", 1.0);
    p.microbe.kin.nit_ox.vmax *= env("NOX", 1.0);
    if env("LEAN", 0.0) == 1.0 {
        p.live_rock.c = [0.1, 0.05, 2.0, 2.0, 0.2, 0.1, 0.1, 0.1];
    }
    let days = env("DAYS", 20.0) as u64;
    let seed = env("SEED", 11.0) as u64;
    let mut w = World::create(WorldConfig { length_cells: 150, depth_m: 0.3, seed }, p, 0).unwrap();

    // strain ids: 0 ammonia oxidiser, 1 nitrite oxidiser, 2 heterotroph, 3 denitrifier,
    // 4 diatom, 5 cyanobacterium, 6 grazer, 7 green alga; totals in mol C
    for day in 0..=days {
        let strains: Vec<String> = w.reg.strains.iter().map(|s| format!("{}:{:.1e}", s.id, s.total_c())).collect();
        println!(
            "day {day:2}: TAN {:5.1} NO2 {:5.1} NO3 {:6.1} PO4 {:5.2} Si {:5.1} | {}",
            micromolar(&w, Field::Tan),
            micromolar(&w, Field::No2),
            micromolar(&w, Field::No3),
            micromolar(&w, Field::Po4),
            micromolar(&w, Field::Si),
            strains.join(" ")
        );
        if day < days {
            for _ in 0..STEPS_PER_DAY {
                w.step();
            }
        }
    }

    // crowding at the surfaces, mol C per m3 pore water
    let vol = w.volumes();
    let mut density: Vec<f64> = (0..w.grid.n_porous())
        .filter(|slot| w.grid.water_faces(*slot) > 0)
        .map(|slot| w.reg.strains.iter().map(|s| s.pore_c[slot]).sum::<f64>() / vol.pore_water_m3[slot])
        .collect();
    density.sort_by(|a, b| a.total_cmp(b));
    let at = |share: f64| density[((density.len() - 1) as f64 * share) as usize];
    println!("film density at surfaces: median {:.1}, 90th pct {:.1}, max {:.1} mol C/m3", at(0.5), at(0.9), at(1.0));

    // the dose: 1 mg/L of ammonia = 0.055 mol/m3, added as ammonia (raises alkalinity alike)
    let dose = 0.055 * vol.pool_m3;
    w.pool[Field::Tan as usize] += dose;
    w.pool[Field::Alk as usize] += dose;
    for quarter in 0..=8 {
        println!(
            "dose +{:2} h: TAN {:5.1} NO2 {:5.1} NO3 {:6.1}",
            quarter * 6,
            micromolar(&w, Field::Tan),
            micromolar(&w, Field::No2),
            micromolar(&w, Field::No3)
        );
        for _ in 0..STEPS_PER_DAY / 4 {
            w.step();
        }
    }
}
