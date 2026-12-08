//! A probe, not a gate: the light a tank's corals, rock faces and sand get at the lamp's
//! brightest step of the day, in µmol photons/m²/s (PAR).
//!
//! WORLD=path/to/world.reef cargo test -p reef-core --release --test light_probe -- --ignored --nocapture
//! Without WORLD a fresh reference tank (seed 7). SCALE multiplies the lamp's output.
use reef_core::light::LightField;
use reef_core::{Params, World, WorldConfig};

fn pct(mut v: Vec<f64>, q: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v[((v.len() - 1) as f64 * q) as usize]
}

#[test]
#[ignore]
fn light_probe() {
    let mut w = match std::env::var("WORLD") {
        Ok(path) => reef_core::save::load(std::path::Path::new(&path)).unwrap(),
        Err(_) => World::create(WorldConfig::reference(7), Params::default_params(), 0).unwrap(),
    };
    let scale: f64 = std::env::var("SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
    // the brightest step of the day
    let day0 = w.step - w.step % 8640;
    let noon = (day0..day0 + 8640)
        .step_by(30)
        .max_by(|a, b| {
            let par = |s: u64| w.lamp_at(s).iter().sum::<f64>();
            par(*a).total_cmp(&par(*b))
        })
        .unwrap();
    let mut top = w.lamp_at(noon);
    top.iter_mut().for_each(|v| *v *= scale);
    w.relight(&top);
    let top_par: f64 = LightField::par(&top.map(|v| v as f32));
    let rows = w.profile_rows();
    println!(
        "lamp at the surface {top_par:.0}; open water at the top row {:.0}, at the bottom row {:.0}",
        LightField::par(&rows[0]),
        LightField::par(rows.last().unwrap())
    );
    for (i, c) in w.corals.colonies.iter().enumerate() {
        let lit: Vec<f64> = w.face_light(i).iter().map(LightField::par).filter(|v| *v > 0.0).collect();
        let sp = &w.corals.species[c.species as usize];
        let needs = sp.needs(&w.params);
        println!(
            "colony {:2} {:24} {:?}: tissue PAR median {:4.0}, 90th {:4.0}  (needs at least {:?}, stress above {:?})",
            c.id,
            sp.name,
            c.layer,
            pct(lit.clone(), 0.5),
            pct(lit, 0.9),
            needs.par_min,
            needs.par_stress
        );
    }
    let light = w.surface_light();
    let g = &w.grid;
    let faces: Vec<f64> = g.face_pairs().iter().map(|&(_, f)| LightField::par(&light[f as usize])).collect();
    let sand: Vec<f64> = (0..g.n_porous())
        .filter(|&s| g.face_of(s).is_none() && g.water_faces(s) > 0)
        .map(|s| LightField::par(&light[s]))
        .collect();
    println!(
        "rock faces: p10 {:.0}, median {:.0}, p90 {:.0}; sand touching water: p10 {:.0}, median {:.0}, p90 {:.0}",
        pct(faces.clone(), 0.1),
        pct(faces.clone(), 0.5),
        pct(faces, 0.9),
        pct(sand.clone(), 0.1),
        pct(sand.clone(), 0.5),
        pct(sand, 0.9)
    );
}
