//! The gramma among the other animals (stage 4; `docs/gates-stage4.md`), on demand only; never part of the
//! normal suite.

use std::io::Write;
use std::path::Path;

use reef::serve::maintenance::evaluation_meal;
use reef_core::animal::Layer3;
use reef_core::config::STEPS_PER_DAY;
use reef_core::equipment::{BrainChoice, Command, Feeder};
use reef_core::fields::Field;
use reef_core::world::World;
use serde_json::{Value, json};

fn number(name: &str, d: u64) -> u64 {
    std::env::var(name).map_or(d, |v| v.parse().unwrap_or_else(|_| panic!("{name} is a number")))
}

fn buy(w: &mut World, species: &str, glass: bool, x: usize, y: usize) -> bool {
    let brain = BrainChoice::Naive;
    w.apply(Command::AddAnimal { species: species.into(), brain, layer: Layer3::Front, glass, x, y }).is_ok()
}

/// Every species of the tank: how many live, their carbon, and what the day just ended did to them.
fn species(w: &World) -> Value {
    let carbon = w.animals.carbon_by_species();
    let animals = w.animals.defs.iter().enumerate().map(|(k, d)| {
        let day = w.animals.species_yesterday(k);
        let row = json!({
            "heads": w.animals.heads_of(k as u16), "carbon": carbon.get(k), "born": day.born, "died": day.died, "caught": day.caught,
            "by_crabs": day.by_crabs, "by_fish": day.by_fish, "by_crabs_c": day.by_crabs_c, "by_fish_c": day.by_fish_c, "eaten_c": day.eaten_c, "burnt_c": day.burnt_c,
        });
        (d.name.clone(), row)
    });
    let corals = w.corals.species.iter().enumerate().map(|(k, sp)| {
        let of: Vec<_> = w.corals.colonies.iter().filter(|c| c.alive && usize::from(c.species) == k).collect();
        (sp.name.clone(), json!({ "heads": of.len(), "carbon": of.iter().map(|c| c.tissue_c()).sum::<f64>() }))
    });
    animals.chain(corals).collect::<serde_json::Map<_, _>>().into()
}

/// The saved tank `TANK` with three snails and, unless `FISH=0`, a gramma, for `DAYS` (10), fed as the page
/// advises; one JSON line before the start and after each day into `OUT`.
#[test]
#[ignore = "runs whole tank days"]
fn fish_among_the_others() {
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
    let (days, with_fish, day_steps) = (number("DAYS", 10), number("FISH", 1) == 1, number("DAY_STEPS", STEPS_PER_DAY));
    let mut out = std::fs::File::create(var("OUT")).expect("a file to write");
    let (mut w, _) = reef_core::save::load_any(Path::new(&var("TANK"))).expect("a tank");
    let (fw, fh) = (2 * w.grid.w, 2 * w.grid.h);
    for k in 1..=3 {
        assert!(buy(&mut w, "trochus", true, k * fw / 4, fh / 2), "a snail on the glass");
    }
    if with_fish {
        assert!(buy(&mut w, "gramma", false, fw / 2, fh / 3), "a gramma");
    }
    let (start, own) = (w.inventory(), Feeder { times_s: Vec::new(), grams: 0.0 });
    let ring = f32::from(w.food.ring);
    writeln!(out, "{}", json!({ "day": 0, "fish": with_fish, "species": species(&w) })).expect("written");
    for day in 1..=days {
        evaluation_meal(&mut w, &own);
        let grams = w.equip.feeder.grams * w.equip.feeder.times_s.len() as f64;
        // steps in the dark and those of them hidden; at the ring and all, in the half hours before the meals
        let (mut dark, mut before, mut doing) = ([0u32; 2], [0u32; 2], [0u32; 5]);
        for _ in 0..day_steps {
            w.step();
            let Some(f) = w.animals.foragers.iter().find(|f| f.fish.is_some()) else { continue };
            let c = f.fish.as_ref().expect("a fish");
            doing[c.doing as usize] += 1;
            if w.lamp_at(w.step).iter().sum::<f64>() <= 0.0 {
                dark[0] += u32::from(c.hidden);
                dark[1] += 1;
            }
            let hour = f64::from(w.clock.second_of_day(w.step)) / 3600.0;
            if (9.5..10.0).contains(&hour) || (15.5..16.0).contains(&hour) {
                before[0] += u32::from((f.a.x - ring).abs() <= 100.0 / 3.0 && f.a.y < fh as f32 / 2.0);
                before[1] += 1;
            }
        }
        w.drain_events();
        let conc = w.conc_pool();
        let of = |f: Field| conc[f as usize];
        let fish = w.animals.foragers.iter().find(|f| f.fish.is_some());
        let line = json!({
            "day": day, "fish": with_fish, "grams": grams, "drift": w.drift_since(start), "species": species(&w),
            "water": { "tan": of(Field::Tan), "no2": of(Field::No2), "no3": of(Field::No3), "po4": of(Field::Po4), "o2": of(Field::O2) },
            "gramma": fish.map(|f| json!({ "carbon": f.a.carbon(), "harm": f.a.harm, "hidden_in_dark": dark, "at_ring_before_meals": before, "doing": doing })),
        });
        writeln!(out, "{line}").expect("written");
    }
    assert!(w.drift_since(start) < 1e-6, "the books close");
}
