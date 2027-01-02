//! Corpses in whole tanks (`docs/gates-corpses.md`), on demand only; never part of the normal suite.

use std::io::Write;
use std::path::Path;

use reef::serve::maintenance::evaluation_meal;
use reef_core::animal::Layer3;
use reef_core::animal::body::{o2_stress, tan_stress};
use reef_core::config::{Layer, STEPS_PER_DAY};
use reef_core::equipment::{BrainChoice, Command, Feeder};
use reef_core::fields::Field;
use reef_core::world::World;
use serde_json::{Value, json};

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name}"))
}

fn tank() -> World {
    reef_core::save::load_any(Path::new(&var("TANK"))).expect("a tank").0
}

/// The bacteria and the oxygen of every surface slot of the tank `TANK`, in tenths of the slots that have any.
#[test]
#[ignore = "reads a saved tank"]
fn bacteria_on_the_surfaces() {
    let w = tank();
    let n = w.reg.strains[0].pore_c.len() as u32;
    let at: Vec<(f64, f64)> = (0..n).map(|s| w.bacteria_and_oxygen(&[s])).collect();
    let tenths = |mut v: Vec<f64>| -> Vec<f64> {
        v.retain(|v| *v > 0.0);
        v.sort_by(f64::total_cmp);
        (1..10).map(|k| v[k * v.len() / 10]).collect()
    };
    println!("bacteria {:.2?}", tenths(at.iter().map(|v| v.0).collect()));
    println!("oxygen {:.3?}", tenths(at.iter().map(|v| v.1).collect()));
}

/// Puts an animal of `name` with `c` mol of body at the `k`th of `of` places over the rock and lets it die there.
fn dead(w: &mut World, name: &str, c: Option<f64>, k: usize, of: usize) -> u64 {
    let sites = w.rock_sites();
    let (x, y) = sites[(2 * k + 1) * sites.len() / (2 * of)];
    w.apply(Command::AddAnimal { species: name.into(), brain: BrainChoice::Naive, layer: Layer3::Rock, glass: false, x, y }).expect("bought");
    let f = w.animals.foragers.last_mut().expect("it is there");
    if let Some(c) = c {
        // (it comes in heavier than the shop's)
        let per_c = f.bone_mol / f.a.c;
        let mut more = reef_core::inventory::biomass_elements().scaled(c - f.a.c);
        more.add(reef_core::animal::corpse::bone_elements(per_c * c - f.bone_mol));
        (f.a.c, f.bone_mol) = (c, per_c * c);
        w.ledger.imported.add(more);
    }
    let id = f.a.id;
    assert!(w.kill(id));
    id
}

/// The tank `TANK` for `DAYS` (10) with the dead of `CASE`: `none`, `few` (a gramma of 5 cm and a crab), `many` (six grown
/// grammas) or `removed` (the same six, taken out after six hours). One JSON line an hour into `OUT`.
#[test]
#[ignore = "the early check: runs whole tank days"]
fn the_dead() {
    let (case, out) = (var("CASE"), var("OUT"));
    let hours = std::env::var("HOURS").map_or(240, |v| v.parse::<u64>().expect("a number"));
    let mut log = std::fs::File::create(&out).expect("a file to write");
    let mut w = tank();
    // where the few lie, also looked at in the tank without them
    // (with the share of their surface, which goes through the whole depth of its layer, that the body covers:
    // 5 by 1.5 cm of fish, 1.2 by 0.8 cm of crab)
    let places: Vec<(Vec<u32>, f64)> = {
        let mut t = w.clone();
        let (a, b) = (dead(&mut t, "gramma", None, 0, 2), dead(&mut t, "crab", None, 1, 2));
        [(a, 7.5e-4), (b, 0.96e-4)]
            .map(|(id, m2)| {
                let c = t.animals.corpses.iter().find(|c| c.id == id).expect("it lies there");
                let layer = if c.layer == Layer3::Front { Layer::Front } else { Layer::Rock };
                (c.slots.clone(), (m2 / (c.slots.len() as f64 * t.cfg.face_m2_of(layer))).min(1.0))
            })
            .into()
    };
    let grown = w.animals.defs.iter().find(|d| d.gramma.is_some()).expect("the species").body.c_adult;
    let ids: Vec<u64> = match case.as_str() {
        "none" => Vec::new(),
        "few" => vec![dead(&mut w, "gramma", None, 0, 2), dead(&mut w, "crab", None, 1, 2)],
        "many" | "removed" => (0..6).map(|k| dead(&mut w, "gramma", Some(grown), k, 6)).collect(),
        other => panic!("no case {other}"),
    };
    let (start, own) = (w.inventory(), Feeder { times_s: Vec::new(), grams: 0.0 });
    let heads = |w: &World| -> Value {
        w.animals.defs.iter().enumerate().map(|(k, d)| (d.name.clone(), json!(w.animals.heads_of(k as u16)))).collect::<serde_json::Map<_, _>>().into()
    };
    for hour in 0..=hours {
        // the most any kind suffers from ammonia and from want of oxygen in the hour (the anemone feels neither)
        let (mut by_tan, mut by_o2, mut tan_most, mut o2_least) = (0.0f64, 0.0f64, 0.0f64, f64::MAX);
        for _ in 0..if hour == 0 { 0 } else { STEPS_PER_DAY / 24 } {
            if w.clock.second_of_day(w.step) < 10 {
                evaluation_meal(&mut w, &own);
            }
            w.step();
            let conc = w.conc_pool();
            let (tan, o2) = (conc[Field::Tan as usize], conc[Field::O2 as usize]);
            (tan_most, o2_least) = (tan_most.max(tan), o2_least.min(o2));
            for d in w.animals.defs.iter().filter(|d| d.body.tan_tol > 0.0) {
                (by_tan, by_o2) = (by_tan.max(tan_stress(d, tan)), by_o2.max(o2_stress(d, o2)));
            }
        }
        w.drain_events();
        if case == "removed" && hour == 6 {
            for &id in &ids {
                w.apply(Command::RemoveAnimal { id }).expect("taken out");
            }
        }
        let of = |id: &u64| w.animals.corpses.iter().find(|c| c.id == *id);
        let left: Vec<f64> = ids.iter().map(|id| of(id).map_or(0.0, |c| c.left())).collect();
        let bones: Vec<f64> = ids.iter().map(|id| of(id).map_or(0.0, |c| c.bone_mol)).collect();
        // at each place: the bacteria of the film there and of it under the body alone, mol C
        let crowd = |slots: &[u32]| slots.iter().map(|&s| w.volumes().crowd_m3[s as usize]).sum::<f64>();
        let at: Vec<(f64, f64)> = places.iter().map(|(s, share)| (w.bacteria_and_oxygen(s).0 * crowd(s), *share)).map(|(c, q)| (c, c * q)).collect();
        let germs: Vec<f64> = ids.iter().map(|id| of(id).map_or(0.0, |c| c.germs)).collect();
        let conc = w.conc_pool();
        let water: serde_json::Map<_, _> =
            [("tan", Field::Tan), ("no2", Field::No2), ("no3", Field::No3), ("po4", Field::Po4), ("o2", Field::O2)].map(|(n, f)| (n.to_string(), json!(conc[f as usize]))).into_iter().collect();
        let line = json!({ "hour": hour, "left": left, "bones": bones, "shells": w.animals.shells.len(), "places": at, "germs": germs, "water": water, "tan_most": tan_most,
            "o2_least": o2_least, "stress_tan": by_tan, "stress_o2": by_o2, "heads": heads(&w), "drift": w.drift_since(start) });
        writeln!(log, "{line}").expect("written");
    }
    assert!(w.drift_since(start) < 1e-6, "the books close");
}
