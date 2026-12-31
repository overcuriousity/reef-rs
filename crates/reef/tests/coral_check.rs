//! The coral checks owed by stage 3 (`docs/gates-stage4.md`), on demand only; never part of the normal suite.

use std::io::Write;
use std::path::Path;

use reef::serve::maintenance::evaluation_meal;
use reef_core::config::{Layer, STEPS_PER_DAY};
use reef_core::coral::brain::naive_net;
use reef_core::coral::place::{CHECK_APART, Level, NoonLight, check_place, fit, places_and_spots};
use reef_core::coral::Corals;
use reef_core::coral::frag::Frag;
use reef_core::coral::species::read_stock;
use reef_core::equipment::Feeder;
use reef_core::fields::Field;
use reef_core::light::LightField;
use reef_core::world::World;
use serde_json::{Value, json};

fn number(name: &str, d: u64) -> u64 {
    std::env::var(name).map_or(d, |v| v.parse().unwrap_or_else(|_| panic!("{name} is a number")))
}

/// The colonies set for the check, by id: what lives of each and what it is made of.
fn frags(w: &World, set: &[(u32, String)]) -> Value {
    let row = |(id, what): &(u32, String)| {
        let Some(c) = w.corals.colonies.iter().find(|c| c.id == *id) else { return json!({ "id": id, "what": what, "alive": false }) };
        let sum = |of: &dyn Fn(&reef_core::coral::CoralCell) -> f64| c.cells.iter().map(of).sum::<f64>();
        let n = c.cells.len().max(1) as f64;
        json!({
            "id": id, "what": what, "alive": c.alive, "cells": c.cells.len(), "stalks": c.stalks.len(),
            "host": sum(&|k| k.host_c), "sym": sum(&|k| k.sym_c), "reserve": c.reserve_c, "skeleton": c.skeleton_mol,
            "stress": sum(&|k| f64::from(k.stress)) / n, "ext": sum(&|k| f64::from(k.ext)) / n, "pulse": sum(&|k| f64::from(k.pulse)) / n,
        })
    };
    set.iter().map(row).collect()
}

/// The mean noon light on the tissue of a frag of `sp` at a place, PAR: a cell under another of the frag gets the
/// scattered light only, a cell with no water beside it none, as once the frag stands there.
fn light_on_frag(w: &World, noon: &NoonLight, sp: usize, layer: Layer, (x, y): (usize, usize)) -> f64 {
    let fine = w.fine(layer);
    let behind = (layer == Layer::Front).then_some(&w.grid);
    let Ok(shape) = Corals::shape_of(&fine, behind, &w.corals.species[sp], x, y, Frag::Shop) else { return 0.0 };
    let (width, field) = (fine.occ.w, &noon.light[layer as usize].cell);
    let par = |x: usize, y: usize| LightField::par(&field[y * width + x]);
    let water = |x: usize, y: usize| fine.is_water(x, y) && !shape.cells.contains(&(x, y));
    let on = |(x, y): &(usize, usize)| {
        let (x, y) = (*x, *y);
        if y == 0 || water(x, y - 1) {
            par(x, y)
        } else if (x > 0 && water(x - 1, y)) || (x + 1 < width && water(x + 1, y)) || (y + 1 < fine.occ.h && water(x, y + 1)) {
            // the open water of its row, unshaded, times the scattered share
            let open = (0..width).map(|x| par(x, y)).fold(0.0, f64::max);
            par(x, y).min(open * w.params.light.scatter)
        } else {
            0.0
        }
    };
    shape.cells.iter().map(on).sum::<f64>() / shape.cells.len().max(1) as f64
}

/// Where a keeper who follows the page sets the frag: of the places with light and current enough (light enough, if
/// no place has both) the one in the fastest current, apart from the frags already set. With its current, m/s.
/// With `LIT` set, only places where the light on the whole frag (`light_on_frag`) is enough, not just at its brightest cell.
fn keepers_place(w: &World, sp: usize, taken: &[(usize, usize)]) -> Option<(Layer, (usize, usize), f64)> {
    let (needs, noon, speeds) = (w.corals.species[sp].needs(&w.params), NoonLight::of(w), w.speeds());
    let (count, spots) = places_and_spots(w, &noon, &speeds, &needs, sp);
    println!("{}: lives from {:?} m/s, grows from {:?}; {count:?}", w.corals.species[sp].name, needs.flow_min, needs.flow_grow);
    let lit = std::env::var("LIT").is_ok();
    let far = |x: usize, y: usize| taken.iter().all(|(a, b)| a.abs_diff(x) + b.abs_diff(y) >= CHECK_APART);
    spots
        .iter()
        .filter(|s| s.light == Level::Ok && far(s.x as usize, s.y as usize))
        .map(|s| {
            let at = (s.x as usize, s.y as usize);
            (s.layer, at, fit(w, &noon, &speeds, &needs, sp, s.layer, at.0, at.1).flow_m_s)
        })
        .filter(|(layer, at, _)| !lit || light_on_frag(w, &noon, sp, *layer, *at) >= needs.par_min.unwrap_or(f64::INFINITY))
        .max_by(|a, b| a.2.total_cmp(&b.2))
}

/// The saved tank `TANK` with frags set as `FRAGS` says (`species:naive`, `species:stockN` or `species:oldN`,
/// comma-separated, each at the check's place, or with `KEEPER` set at the page's best (`keepers_place`); `name:colonyID` follows a colony the tank already has) for `DAYS` (10), fed as the page advises. One JSON line before the start and after each
/// day into `OUT`, and the tank itself at the end beside it. The networks of `stockN` are this program's,
/// those of `oldN` the earlier stock's in `OLD/<species>.bin`.
#[test]
#[ignore = "runs whole tank days"]
fn frags_in_a_full_tank() {
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
    let (days, day_steps) = (number("DAYS", 10), number("DAY_STEPS", STEPS_PER_DAY));
    let mut out = std::fs::File::create(var("OUT")).expect("a file to write");
    let (mut w, _) = reef_core::save::load_any(Path::new(&var("TANK"))).expect("a tank");
    let program = reef_core::coral::species::built_in();
    let (mut set, mut taken) = (Vec::new(), Vec::new());
    for what in var("FRAGS").split(',') {
        let (name, brain) = what.split_once(':').expect("species:brain");
        if let Some(id) = brain.strip_prefix("colony") {
            set.push((id.parse().expect("a colony's id"), what.to_string()));
            continue;
        }
        let sp = w.corals.species.iter().position(|s| s.name == name).expect("a species of the tank");
        let net = if let Some(n) = brain.strip_prefix("stock") {
            program.iter().find(|s| s.name == name).expect("a species").stock[n.parse::<usize>().expect("a number")].clone()
        } else if let Some(n) = brain.strip_prefix("old") {
            let bytes = std::fs::read(Path::new(&var("OLD")).join(format!("{name}.bin"))).expect("the earlier stock");
            read_stock(name, &bytes).expect("a stock")[n.parse::<usize>().expect("a number")].clone()
        } else {
            naive_net()
        };
        let (layer, at, flow) = if std::env::var("KEEPER").is_ok() {
            keepers_place(&w, sp, &taken)
        } else {
            check_place(&w, sp, &taken).map(|(at, flow)| (Layer::Rock, at, flow))
        }
        .expect("a place for the frag");
        let light = light_on_frag(&w, &NoonLight::of(&w), sp, layer, at);
        let id = w.add_shop_frag_with(sp, 0, net, layer, at.0, at.1).expect("a frag");
        println!("{what}: colony {id} at {at:?} of the {layer:?} layer, {flow:.3} m/s, {light:.0} PAR on its tissue at noon");
        taken.push(at);
        set.push((id, what.to_string()));
    }
    let (start, own) = (w.inventory(), Feeder { times_s: Vec::new(), grams: 0.0 });
    for day in 0..=days {
        let begun = std::time::Instant::now();
        // the day's mean phosphate, as it swings with the light and the meals
        let (mut po4, mut reads) = (0.0, 0u32);
        if day > 0 {
            evaluation_meal(&mut w, &own);
            for step in 0..day_steps {
                w.step();
                if step % 60 == 0 {
                    po4 += w.conc_pool()[Field::Po4 as usize];
                    reads += 1;
                }
            }
            w.drain_events();
        }
        let conc = w.conc_pool();
        let of = |f: Field| conc[f as usize];
        let line = json!({
            "day": day, "grams": w.equip.feeder.grams * w.equip.feeder.times_s.len() as f64, "drift": w.drift_since(start),
            "wall_s": begun.elapsed().as_secs_f64(), "frags": frags(&w, &set), "po4_mean": po4 / f64::from(reads.max(1)),
            "water": { "tan": of(Field::Tan), "no3": of(Field::No3), "po4": of(Field::Po4), "doc": of(Field::DomLC) },
        });
        writeln!(out, "{line}").expect("written");
    }
    reef_core::save::save(&w, Path::new(&format!("{}.end.reef", var("OUT")))).expect("saved");
    assert!(w.drift_since(start) < 1e-6, "the books close");
}
