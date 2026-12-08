//! A probe for tuning the run-in, not a gate: one live-rock tank (unfed unless GHOST), printed day by day,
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
//!   DOSE    1 = after FEED's days the dose test all the same, the feeder going on
//!   NOXK    microbe.kin.nit_ox.k0, mol/m3
//!   GHOST   ghost feeding from day 0: this share of the default ration, two meals a day
//!   NOB     live_rock.c of the nitrite oxidisers (strain 1), mol C per m3 pore water
//!   DIATOM  live_rock.c of the diatoms (strain 4), mol C per m3 pore water
//!   GREEN, CYANO  live_rock.c of the green algae (7) and the cyanobacteria (5)
//!   VMAX    microbe.kin.photo.vmax
//!   BACK    light.back_share
//!   ROCK_SI start.rock_si
//!   KDETACH microbe.k_detach, 1/day
//!   QY      light.quantum_yield
//!   PEAK    light.pigment_peak
//!   COSTPHOTO microbe.cost_photo
//!   MAINTPHOTO microbe.maint_photo
//!   LAMP    equipment.surface_par, µmol photons/m²/s at the surface at full power
//!   NODOSE  1 = stop after DAYS: no dose test (with FEED unset)
//!   FILMS   1 = each day also the drawn films: median and 10th percentile transmission at
//!           450/550/650 nm of the rock faces and of sand touching water, carbon per pigment
//!           on faces, backs and sand, in mg C per m2 of drawn area for faces and sand
use reef_core::config::Layer;
use reef_core::fields::Field;
use reef_core::grid::CellKind;
use reef_core::strain::{Pigment, pigment_absorption};
use reef_core::{Command, Params, World, WorldConfig};

/// The bands at 450, 550 and 650 nm.
const SHOWN: [usize; 3] = [3, 8, 13];

/// One day's line of the drawn films: transmission percentiles of rock faces and wet sand, and
/// carbon per pigment.
fn films_line(w: &World) -> String {
    let vol = w.volumes();
    let g = &w.grid;
    let sand_area = w.cfg.face_m2_of(Layer::Rock);
    let face_area = vol.face_m2_of_cell;
    let pigments = [Pigment::Brown, Pigment::Green, Pigment::Red];
    let absorb: Vec<_> = w.reg.strains.iter().map(|s| pigment_absorption(s.pigment, &w.params)).collect();
    let transmission = |slot: usize, area: f64| -> [f64; 3] {
        SHOWN.map(|b| {
            let depth: f64 = w.reg.strains.iter().zip(&absorb).map(|(s, a)| a[b] as f64 * s.pore_c[slot]).sum();
            (-depth / area).exp()
        })
    };
    let faces: Vec<usize> = g.face_pairs().iter().map(|&(_, f)| f as usize).collect();
    let backs: Vec<usize> = g.face_pairs().iter().map(|&(b, _)| b as usize).collect();
    let sand: Vec<usize> = (0..g.n_porous()).filter(|&s| g.face_of(s).is_none() && g.water_faces(s) > 0).collect();
    let pct = |mut v: Vec<f64>, q: f64| {
        v.sort_by(|a, b| a.total_cmp(b));
        v[((v.len() - 1) as f64 * q) as usize]
    };
    let summary = |slots: &[usize], area: f64| -> String {
        let t: Vec<[f64; 3]> = slots.iter().map(|&s| transmission(s, area)).collect();
        (0..3)
            .map(|k| {
                let col: Vec<f64> = t.iter().map(|x| x[k]).collect();
                format!("{:.2}/{:.2}", pct(col.clone(), 0.5), pct(col, 0.1))
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    // mg C per m2 of drawn area (faces, sand) or mol C in all (backs), per pigment
    let carbon = |slots: &[usize], pig: Pigment| -> f64 {
        w.reg.strains.iter().filter(|s| s.pigment == pig).map(|s| slots.iter().map(|&x| s.pore_c[x]).sum::<f64>()).sum()
    };
    let per_m2 = |slots: &[usize], area: f64, pig: Pigment| carbon(slots, pig) * 12e3 / (slots.len() as f64 * area);
    let brown_green_red = |f: &dyn Fn(Pigment) -> f64| pigments.map(f).map(|v| format!("{v:.2}")).join("/");
    format!(
        "  faces T450/550/650 med/p10 {} | sand {} | mgC/m2 B/G/R faces {} sand {} | backs mol {}",
        summary(&faces, face_area),
        summary(&sand, sand_area),
        brown_green_red(&|p| per_m2(&faces, face_area, p)),
        brown_green_red(&|p| per_m2(&sand, sand_area, p)),
        pigments.map(|p| format!("{:.1e}", carbon(&backs, p))).join("/"),
    )
}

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
    p.microbe.kin.nit_ox.k0 = env("NOXK", p.microbe.kin.nit_ox.k0);
    p.physics.surface_rock = env("SURF_ROCK", p.physics.surface_rock);
    p.physics.surface_sand = env("SURF_SAND", p.physics.surface_sand);
    p.physics.flush_rock = env("FLUSH_ROCK", p.physics.flush_rock);
    p.physics.flush_sand = env("FLUSH_SAND", p.physics.flush_sand);
    if env("LEAN", 0.0) == 1.0 {
        p.live_rock.c = [0.1, 0.05, 2.0, 2.0, 0.2, 0.1, 0.1, 0.1];
    }
    p.live_rock.c[1] = env("NOB", p.live_rock.c[1]);
    p.live_rock.c[4] = env("DIATOM", p.live_rock.c[4]);
    p.live_rock.c[5] = env("CYANO", p.live_rock.c[5]);
    p.live_rock.c[7] = env("GREEN", p.live_rock.c[7]);
    p.microbe.kin.photo.vmax = env("VMAX", p.microbe.kin.photo.vmax);
    p.light.back_share = env("BACK", p.light.back_share);
    p.start.rock_si = env("ROCK_SI", p.start.rock_si);
    p.equipment.surface_par = env("LAMP", p.equipment.surface_par);
    p.microbe.k_detach = env("KDETACH", p.microbe.k_detach);
    p.light.quantum_yield = env("QY", p.light.quantum_yield);
    p.light.pigment_peak = env("PEAK", p.light.pigment_peak);
    p.microbe.cost_photo = env("COSTPHOTO", p.microbe.cost_photo);
    p.microbe.maint_photo = env("MAINTPHOTO", p.microbe.maint_photo);
    let films = env("FILMS", 0.0) == 1.0;
    let days = env("DAYS", 20.0) as u64;
    let seed = env("SEED", 11.0) as u64;
    let cfg = if env("REF", 0.0) == 1.0 {
        WorldConfig::reference(seed)
    } else {
        WorldConfig { length_cells: 75, depth_m: 0.3, seed }
    };
    let meal_grams = p.equipment.feed_g_per_100l_day * cfg.gross_litres() / 200.0;
    let mut w = World::create(cfg, p, 0).unwrap();
    // ghost feeding through the run-in: this share of the default ration, two meals a day
    let ghost = env("GHOST", 0.0);
    if ghost > 0.0 {
        w.apply(Command::SetFeeder { times_s: vec![9 * 3600, 18 * 3600], grams: meal_grams * ghost }).unwrap();
        println!("ghost feeding {:.3} g twice a day from day 0", meal_grams * ghost);
    }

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
        if films {
            println!("{}", films_line(&w));
        }
        if day < days {
            // the day's hourly peaks of ammonia and nitrite, µmol/L, and the hour of the nitrite peak
            let (mut tan_max, mut no2_max, mut no2_hour) = (0.0f64, 0.0f64, 0u64);
            for i in 0..STEPS_PER_DAY {
                w.step();
                if (i + 1) % 360 == 0 {
                    tan_max = tan_max.max(micromolar(&w, Field::Tan));
                    let no2 = micromolar(&w, Field::No2);
                    if no2 > no2_max {
                        no2_max = no2;
                        no2_hour = (i + 1) / 360;
                    }
                }
            }
            println!("  day {day:2} hourly peaks: TAN {tan_max:5.2} NO2 {no2_max:5.2} (hour {no2_hour})");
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
        if env("DOSE", 0.0) != 1.0 {
            return;
        }
        println!("and then the dose, the feeder going on");
    }

    if env("NODOSE", 0.0) == 1.0 {
        return;
    }

    // the dose: 1 mg/L of ammonia = 0.055 mol/m3, added as ammonia (raises alkalinity alike)
    let dose = 0.055 * vol.pool_m3;
    w.pool[Field::Tan as usize] += dose;
    w.pool[Field::Alk as usize] += dose;
    for quarter in 0..=8 {
        // the oxygen and ammonia where the ammonia oxidisers live, weighted by their carbon,
        // µmol/L; and their carbon
        let vol = w.volumes();
        let aob = &w.reg.strains[0];
        let at_aob = |f: Field| {
            let (mut sum, mut c) = (0.0, 0.0);
            for slot in 0..w.n_slots() {
                let b = aob.pore_c[slot];
                if b > 0.0 {
                    sum += b * w.pore.f[f as usize][slot] / vol.pore_water_m3[slot];
                    c += b;
                }
            }
            sum / c.max(1e-30) * 1e3
        };
        println!(
            "dose +{:2} h: TAN {:5.1} NO2 {:5.1} NO3 {:6.1} | at the ammonia oxidisers: O2 {:6.1} TAN {:5.1} | 0:{:.2e} 1:{:.2e}",
            quarter * 6,
            micromolar(&w, Field::Tan),
            micromolar(&w, Field::No2),
            micromolar(&w, Field::No3),
            at_aob(Field::O2),
            at_aob(Field::Tan),
            w.reg.strains[0].total_c(),
            w.reg.strains[1].total_c()
        );
        for _ in 0..STEPS_PER_DAY / 4 {
            w.step();
        }
    }
}
