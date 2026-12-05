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
//!   SURF_ROCK, SURF_SAND    physics.surface_rock, physics.surface_sand
//!   FLUSH_ROCK, FLUSH_SAND  physics.flush_rock, physics.flush_sand
//!   REF     1 = the reference tank (432 cells long, 0.65 m deep) instead of the smallest
//!   FEED    tank days of feeding the default ration (two meals a day) after DAYS, watched
//!           every 6 hours, in place of the dose test
use reef_core::fields::Field;
use reef_core::grid::CellKind;
use reef_core::{Command, Params, World, WorldConfig};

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
    p.physics.surface_rock = env("SURF_ROCK", p.physics.surface_rock);
    p.physics.surface_sand = env("SURF_SAND", p.physics.surface_sand);
    p.physics.flush_rock = env("FLUSH_ROCK", p.physics.flush_rock);
    p.physics.flush_sand = env("FLUSH_SAND", p.physics.flush_sand);
    if env("LEAN", 0.0) == 1.0 {
        p.live_rock.c = [0.1, 0.05, 2.0, 2.0, 0.2, 0.1, 0.1, 0.1];
    }
    let days = env("DAYS", 20.0) as u64;
    let seed = env("SEED", 11.0) as u64;
    let cfg = if env("REF", 0.0) == 1.0 {
        WorldConfig::reference(seed)
    } else {
        WorldConfig { length_cells: 75, depth_m: 0.3, seed }
    };
    let meal_grams = p.equipment.feed_g_per_100l_day * cfg.gross_litres() / 200.0;
    let mut w = World::create(cfg, p, 0).unwrap();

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

    // where the nitrifiers live: rock against sand (sand starts bare), and how much of each
    // the tank has per litre of open water
    let is_sand = |slot: usize| {
        let (x, y) = w.grid.slot_xy(slot);
        w.grid.kind(x, y) == CellKind::Sand
    };
    let n = w.grid.n_porous();
    let sand_slots = (0..n).filter(|s| is_sand(*s)).count();
    let surface =
        |sand: bool| (0..n).filter(|s| is_sand(*s) == sand).map(|s| w.grid.water_faces(s) as usize).sum::<usize>();
    println!(
        "tank: {:.1} L open water; rock {} cells with {} faces to water, sand {} cells with {} faces to water",
        vol.pool_m3 * 1e3,
        n - sand_slots,
        surface(false),
        sand_slots,
        surface(true)
    );
    for (name, strain) in [("ammonia oxidisers", &w.reg.strains[0]), ("nitrite oxidisers", &w.reg.strains[1])] {
        let in_sand: f64 = (0..n).filter(|s| is_sand(*s)).map(|s| strain.pore_c[s]).sum();
        let in_rock: f64 = (0..n).filter(|s| !is_sand(*s)).map(|s| strain.pore_c[s]).sum();
        println!(
            "{name} (strain {}): rock {in_rock:.2e}, sand {in_sand:.2e}, water {:.2e} mol C",
            strain.id, strain.pool_c
        );
    }

    // feeding instead of the dose: the default ration in two meals, at 9:00 and 18:00
    let feed_days = env("FEED", 0.0) as u64;
    if feed_days > 0 {
        w.apply(Command::SetFeeder { times_s: vec![9 * 3600, 18 * 3600], grams: meal_grams }).unwrap();
        println!("feeding {meal_grams:.3} g twice a day");
        for quarter in 0..=feed_days * 4 {
            let total = |id: usize| w.reg.strains[id].total_c();
            println!(
                "fed +{:5.2} d: TAN {:5.1} NO2 {:5.1} NO3 {:6.1} PO4 {:5.2} | 0:{:.2e} 1:{:.2e}",
                quarter as f64 / 4.0,
                micromolar(&w, Field::Tan),
                micromolar(&w, Field::No2),
                micromolar(&w, Field::No3),
                micromolar(&w, Field::Po4),
                total(0),
                total(1)
            );
            for _ in 0..STEPS_PER_DAY / 4 {
                w.step();
            }
        }
        return;
    }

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
