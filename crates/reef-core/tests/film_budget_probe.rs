//! A probe, not a gate: where the diatoms on the drawn rock faces put their carbon over one
//! tank day. Builds the fresh reference tank, runs `START` days, then for one day samples every
//! 10 minutes the diatoms' own budget on every face (the same `metabolism::budget` the step
//! uses, with the step's light and the face's water) and compares it with what their carbon
//! on the faces actually did; the difference is what transport and grazers did.
//!
//! RAYON_NUM_THREADS=2 START=3 VMAX=4.8 DIATOM=1.56 \
//!   cargo test -p reef-core --release --test film_budget_probe -- --ignored --nocapture
use reef_core::fields::{Field, N_FIELDS};
use reef_core::light::LightField;
use reef_core::metabolism::{CellEnv, budget};
use reef_core::{Params, World, WorldConfig};

const STEPS_PER_DAY: u64 = 8640;
const EVERY: u64 = 60;
const DIATOM: usize = 4;

fn env(key: &str, default: f64) -> f64 {
    std::env::var(key).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

#[derive(Default, Clone, Copy)]
struct Acc {
    built: f64,
    lysed: f64,
    net: f64,
    fixed_dic: f64,
    par_c: f64,
    c: f64,
}

#[test]
#[ignore]
fn film_budget() {
    let mut p = Params::default_params();
    p.microbe.kin.photo.vmax = env("VMAX", p.microbe.kin.photo.vmax);
    p.live_rock.c[DIATOM] = env("DIATOM", p.live_rock.c[DIATOM]);
    p.light.quantum_yield = env("QY", p.light.quantum_yield);
    p.light.pigment_peak = env("PEAK", p.light.pigment_peak);
    p.microbe.k_detach = env("KDETACH", p.microbe.k_detach);
    p.equipment.surface_par = env("LAMP", p.equipment.surface_par);
    let start = env("START", 3.0) as u64;
    let mut w = World::create(WorldConfig::reference(env("SEED", 7.0) as u64), p, 0).unwrap();
    for _ in 0..start * STEPS_PER_DAY {
        w.step();
    }
    let faces: Vec<usize> = w.grid.face_pairs().iter().map(|&(_, f)| f as usize).collect();
    let face_c = |w: &World| faces.iter().map(|&f| w.reg.strains[DIATOM].pore_c[f]).sum::<f64>();
    let c0 = face_c(&w);
    // the faces sorted into thirds by their light at noon of the first sampled day are fixed
    // below on first sight; here: per third, per hour of day
    let mut per_face = vec![Acc::default(); faces.len()];
    let mut hourly = vec![(0.0f64, 0.0f64, 0.0f64); 24];
    let vol = w.volumes();
    let mut noon_par: Vec<f64> = Vec::new();
    for k in 0..STEPS_PER_DAY {
        if k % EVERY == 0 {
            let light = w.surface_light();
            let s = &w.reg.strains[DIATOM];
            let outs = w.strain_outputs(s);
            let expr: std::collections::HashMap<usize, _> = outs.slots.into_iter().collect();
            if k == STEPS_PER_DAY / 2 {
                noon_par = faces.iter().map(|&f| LightField::par(&light[f])).collect();
            }
            let hour = (k * 24 / STEPS_PER_DAY) as usize;
            for (i, &f) in faces.iter().enumerate() {
                let bio = s.pore_c[f];
                let Some(e) = expr.get(&f) else { continue };
                let water = vol.pore_water_m3[f];
                let conc: [f64; N_FIELDS] = std::array::from_fn(|q| w.pore.f[q][f] / water);
                let total: f64 = w.reg.strains.iter().map(|x| x.pore_c[f]).sum();
                let crowd = vol.crowd_m3[f];
                // faces are grazed by animals, so no stand-in death (`CellEnv::stand_in`), as in
                // the step; it changes only a grazer's budget, never a diatom's
                let cell = CellEnv {
                    conc,
                    water_m3: crowd,
                    light: light[f],
                    temp_c: w.temp_c,
                    total_c_m3: total / crowd,
                    prey_c: 0.0,
                    sheltered_c: w.params.microbe.graze_refuge * crowd,
                    grip: 1.0,
                    stand_in: false,
                };
                let b = budget(s.abilities, s.pigment, e, bio, &cell, 1.0, &w.params);
                let scale = EVERY as f64;
                hourly[hour].0 += b.d_biomass_c * scale;
                hourly[hour].1 += bio;
                hourly[hour].2 += LightField::par(&light[f]) * bio;
                {
                    let a = &mut per_face[i];
                    a.built += b.new_c * scale;
                    a.lysed += b.lysed_c * scale;
                    a.net += b.d_biomass_c * scale;
                    a.fixed_dic += -b.d_field[Field::Dic as usize] * scale;
                    a.par_c += LightField::par(&light[f]) * bio;
                    a.c += bio;
                }
            }
        }
        w.step();
    }
    let c1 = face_c(&w);
    let mut order: Vec<usize> = (0..faces.len()).collect();
    order.sort_by(|&a, &b| noon_par[a].total_cmp(&noon_par[b]));
    let mut by_third = [Acc::default(); 3];
    for (rank, &i) in order.iter().enumerate() {
        let a = &mut by_third[rank * 3 / faces.len()];
        let f = per_face[i];
        a.built += f.built;
        a.lysed += f.lysed;
        a.net += f.net;
        a.fixed_dic += f.fixed_dic;
        a.par_c += f.par_c;
        a.c += f.c;
    }
    let budget_day: f64 = hourly.iter().map(|h| h.0).sum();
    let mean_c = (c0 + c1) / 2.0;
    println!("faces {}, diatom carbon on faces {:.4e} -> {:.4e} mol over day {start}", faces.len(), c0, c1);
    println!(
        "actual net {:+.3}/day; own budget {:+.3}/day; the rest (transport, grazers) {:+.3}/day",
        (c1 / c0).ln(),
        budget_day / mean_c,
        (c1 / c0).ln() - budget_day / mean_c
    );
    let mut sorted = noon_par.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let q = |x: f64| sorted[((sorted.len() - 1) as f64 * x) as usize];
    println!("noon PAR on faces: p10 {:.0}, p50 {:.0}, p90 {:.0} µmol/m²/s", q(0.1), q(0.5), q(0.9));
    for (t, a) in by_third.iter().enumerate() {
        let samples_c = a.c / (STEPS_PER_DAY / EVERY) as f64; // mean carbon over the day
        let per_day = |x: f64| x / samples_c;
        println!(
            "third {t} (by noon light): mean PAR {:.0} | per C per day: built {:.3}, lysed {:.3}, own net {:+.3}, net DIC taken {:.3}",
            a.par_c / a.c,
            per_day(a.built),
            per_day(a.lysed),
            per_day(a.net),
            per_day(a.fixed_dic)
        );
    }
    for (h, (net, c, par)) in hourly.iter().enumerate() {
        let samples = (STEPS_PER_DAY / 24 / EVERY) as f64;
        println!("hour {h:2}: PAR {:6.1}  own net {:+.3}/day", par / c, net / (c / samples) * 24.0);
    }
}

/// The diatom of a new tank in the culture of Mikhail & Gergis (2008, Egypt. J. Aquat. Biol.
/// Fish. 12(4):185): 70 to 80 µmol photons/m²/s of white light, 12 h light and 12 h dark,
/// 20 °C, nutrients plenty; their best daily growth was 1.6 per day (1.18 in continuous light).
/// Prints the model diatom's budget in that culture with the parameters as they are, then its
/// net growth per day for a grid of parameters, and its rate while lit at tank noon (275 µmol).
///
/// RAYON_NUM_THREADS=2 cargo test -p reef-core --release --test film_budget_probe diatom_in_culture -- --ignored --nocapture
/// `MAINT` overrides `microbe.maint` (kJ per C-mol per h at 25 °C).
#[test]
#[ignore]
fn diatom_in_culture() {
    let mut base = Params::default_params();
    base.microbe.maint = env("MAINT", base.microbe.maint);
    let w = World::create(WorldConfig { length_cells: 75, depth_m: 0.3, seed: 7 }, base.clone(), 0).unwrap();
    let face = w.grid.face_pairs()[0].1 as usize;
    let s = &w.reg.strains[DIATOM];
    let outs = w.strain_outputs(s);
    let expr = outs.slots.iter().find(|(f, _)| *f == face).map(|(_, e)| *e).expect("diatoms on a face");
    let vol = w.volumes();
    let water = vol.pore_water_m3[face];
    let mut conc: [f64; N_FIELDS] = std::array::from_fn(|q| w.pore.f[q][face] / water);
    conc[Field::No3 as usize] = conc[Field::No3 as usize].max(0.5);
    conc[Field::Po4 as usize] = conc[Field::Po4 as usize].max(0.05);
    conc[Field::Si as usize] = conc[Field::Si as usize].max(0.1);
    println!("expression {:?}", expr);
    let white = |par: f32| -> [f32; reef_core::light::N_BANDS] {
        std::array::from_fn(|b| if (1..16).contains(&b) { par / 15.0 } else { 0.0 })
    };
    let bio = 1e-9;
    let rate = |p: &Params, light: [f32; reef_core::light::N_BANDS], temp: f64| {
        let crowd = vol.crowd_m3[face];
        let cell = CellEnv {
            conc,
            water_m3: crowd,
            light,
            temp_c: temp,
            total_c_m3: bio / crowd,
            prey_c: 0.0,
            sheltered_c: p.microbe.graze_refuge * crowd,
            grip: 1.0,
            stand_in: false,
        };
        let b = budget(s.abilities, s.pigment, &expr, bio, &cell, 1.0, p);
        b.d_biomass_c / bio * 8640.0
    };
    {
        let p = base.clone();
        for (name, light, temp) in
            [("cont 75 20C", white(75.0), 20.0), ("lit 275 25C", white(275.0), 25.0), ("dark 20C", white(0.0), 20.0)]
        {
            let crowd = vol.crowd_m3[face];
            let cell = CellEnv {
                conc,
                water_m3: crowd,
                light,
                temp_c: temp,
                total_c_m3: bio / crowd,
                prey_c: 0.0,
                sheltered_c: p.microbe.graze_refuge * crowd,
                grip: 1.0,
                stand_in: false,
            };
            let b = budget(s.abilities, s.pigment, &expr, bio, &cell, 1.0, &p);
            let d = |f: Field| b.d_field[f as usize] / bio * 8640.0;
            println!(
                "{name}: biomass {:+.3} new {:.3} lysed {:.3} | DIC {:+.3} O2 {:+.3} DomLC {:+.3} NO3 {:+.4} per C per day",
                b.d_biomass_c / bio * 8640.0,
                b.new_c / bio * 8640.0,
                b.lysed_c / bio * 8640.0,
                d(Field::Dic),
                d(Field::O2),
                d(Field::DomLC),
                d(Field::No3)
            );
        }
        println!("PAR of white(75) = {:.1}", LightField::par(&white(75.0)));
    }
    for vmax in [3.0, 4.8] {
        for cost_photo in [base.microbe.cost_het, base.microbe.cost_photo] {
            for peak in [5.0, 12.0] {
                let mut p = base.clone();
                p.microbe.kin.photo.vmax = vmax;
                p.microbe.cost_photo = cost_photo;
                p.light.pigment_peak = peak;
                let day = 0.5 * rate(&p, white(75.0), 20.0) + 0.5 * rate(&p, white(0.0), 20.0);
                let cont = rate(&p, white(75.0), 20.0);
                println!(
                    "vmax {vmax:3.1} cost_photo {cost_photo:3.0} peak {peak:4.1}: 12:12 at 75 -> {day:+.2}/day, continuous 75 -> {cont:+.2}/day, lit at 275 (25 °C) -> {:+.2}/day",
                    rate(&p, white(275.0), 25.0)
                );
            }
        }
    }
}
