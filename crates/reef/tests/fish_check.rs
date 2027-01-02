//! The gramma among the other animals (stage 4; `docs/gates-stage4.md`), on demand only; never part of the
//! normal suite.

use std::io::Write;
use std::path::Path;

use reef::serve::maintenance::evaluation_meal;
use reef_core::behaviour::HidingSpread;
use reef_core::animal::{Layer3, gramma};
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

/// How readily copepods and amphipods hide on the mean: come out, go in (logarithms), over all of them.
fn hiding(w: &World) -> Value {
    let of = |name: &str| {
        let sp = w.animals.defs.iter().position(|d| d.name == name).expect("the species") as u16;
        let hidden = w.animals.pools.iter().filter(|p| p.species == sp).map(|p| (p.heads(), p.hiding));
        let out = w.animals.list.iter().filter(|a| a.species == sp).map(|a| (1.0, HidingSpread::of(&a.hiding)));
        let (n, sum) = hidden.chain(out).fold((0.0, [0.0; 2]), |(n, s), (k, h)| (n + k, [s[0] + k * h.mean[0], s[1] + k * h.mean[1]]));
        sum.map(|s| s / n)
    };
    json!({ "tisbe": of("tisbe"), "elasmopus": of("elasmopus") })
}

/// The 30-day check of the whole fish: the saved tank `TANK` with three snails for `DAYS` (30), fed as the
/// page advises, the last day without food. `FISH=0`: no fish; `FISH=1`: a gramma in the hole the learning
/// test would give it; `FISH=2`: the same, its memory staying empty. One JSON line before the start and
/// after each day into `OUT`, and the tank itself every tenth day beside it.
#[test]
#[ignore = "the 30-day check: runs whole tank days"]
fn the_whole_fish() {
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
    let (days, kind, day_steps) = (number("DAYS", 30), number("FISH", 1), number("DAY_STEPS", STEPS_PER_DAY));
    let mut out = std::fs::File::create(var("OUT")).expect("a file to write");
    let (mut w, _) = reef_core::save::load_any(Path::new(&var("TANK"))).expect("a tank");
    let (fw, fh) = (2 * w.grid.w, 2 * w.grid.h);
    for k in 1..=3 {
        assert!(buy(&mut w, "trochus", true, k * fw / 4, fh / 2), "a snail on the glass");
    }
    let ring = f32::from(w.food.ring);
    let along = |c: gramma::Cell| (2.0 * f32::from(c.1) + 1.0 - ring).abs();
    let far = |c: gramma::Cell| along(c).hypot(2.0 * f32::from(c.2) + 1.0);
    let holes = gramma::holes(&w).into_iter().filter(|h| along(h.1) >= 250.0 / 3.0);
    let (slot, door) = holes.min_by(|a, b| far(a.1).total_cmp(&far(b.1))).expect("a hole 25 cm from the ring");
    if kind > 0 {
        gramma::add(&mut w, slot).expect("a gramma");
        w.animals.foragers.iter_mut().filter_map(|f| f.fish.as_mut()).for_each(|c| c.remembers = kind == 1);
    }
    let (start, own) = (w.inventory(), Feeder { times_s: Vec::new(), grams: 0.0 });
    let first = json!({ "day": 0, "fish": kind, "species": species(&w), "hiding": hiding(&w), "ring_fine": ring, "door_along_fine": along(door), "door": [door.1, door.2] });
    writeln!(out, "{first}").expect("written");
    for day in 1..=days {
        let begun = std::time::Instant::now();
        evaluation_meal(&mut w, &own);
        if day == days {
            w.equip.feeder = Feeder { times_s: Vec::new(), grams: 0.0 };
        }
        let grams = w.equip.feeder.grams * w.equip.feeder.times_s.len() as f64;
        // steps in the dark, hidden and all; at the spot and all, before each meal and at other lit hours
        let (mut dark, mut before, mut other, mut doing) = ([0u32; 2], [[0u32; 2]; 2], [0u32; 2], [0u32; 5]);
        for _ in 0..day_steps {
            w.step();
            let Some(f) = w.animals.foragers.iter().find(|f| f.fish.is_some()) else { continue };
            let c = f.fish.as_ref().expect("a fish");
            doing[c.doing as usize] += 1;
            let lamp = w.lamp_at(w.step).iter().sum::<f64>();
            if lamp <= 0.0 {
                dark[0] += u32::from(c.hidden);
                dark[1] += 1;
            }
            let hour = f64::from(w.clock.second_of_day(w.step)) / 3600.0;
            let of = if let Some(k) = [10.0, 16.0].iter().position(|m| (m - 0.5..*m).contains(&hour)) {
                &mut before[k]
            } else if lamp > 10.0 && [10.0, 16.0].iter().all(|m: &f64| (m - hour).abs() >= 2.0) {
                &mut other
            } else {
                continue;
            };
            of[0] += u32::from((f.a.x - ring).abs() <= 100.0 / 3.0 && f.a.y < fh as f32 / 2.0);
            of[1] += 1;
        }
        w.drain_events();
        let conc = w.conc_pool();
        let of = |f: Field| conc[f as usize];
        let fish = w.animals.foragers.iter().find_map(|f| f.fish.as_ref().map(|c| (f, c)));
        let line = json!({
            "day": day, "fish": kind, "grams": grams, "drift": w.drift_since(start), "wall_s": begun.elapsed().as_secs_f64(),
            "species": species(&w), "hiding": hiding(&w),
            "water": { "tan": of(Field::Tan), "no2": of(Field::No2), "no3": of(Field::No3), "po4": of(Field::Po4), "o2": of(Field::O2) },
            "gramma": fish.map(|(f, c)| json!({ "carbon": f.a.carbon(), "harm": f.a.harm, "home_kept": c.home == Some(slot), "remembers": c.remembers,
                "hidden_in_dark": dark, "before": before, "other": other, "doing": doing })),
        });
        writeln!(out, "{line}").expect("written");
        if day % 10 == 0 {
            reef_core::save::save(&w, Path::new(&format!("{}.day{day}.reef", var("OUT")))).expect("saved");
        }
    }
    assert!(w.drift_since(start) < 1e-6, "the books close");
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

/// The 30-day check of a group (`docs/gates-fighting.md`): into the saved tank `TANK` the shop sets `FISH` grammas of its one
/// size in one go, fed as the page advises, for `DAYS`; one JSON line a day into `OUT`, and the tank itself every fifth day beside it. `FROM`: that
/// many days are done already, and `TANK` is the tank saved then.
#[test]
#[ignore = "the 30-day check of a group: runs whole tank days"]
fn a_group_of_grammas() {
    use reef_core::animal::contest::Stance;
    use std::collections::BTreeMap;
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
    let (days, n, from, day_steps) = (number("DAYS", 30), number("FISH", 3), number("FROM", 0), number("DAY_STEPS", STEPS_PER_DAY));
    let mut out = std::fs::OpenOptions::new().create(true).append(true).open(var("OUT")).expect("a file to write");
    let (mut w, _) = reef_core::save::load_any(Path::new(&var("TANK"))).expect("a tank");
    let (fw, fh) = (2 * w.grid.w, 2 * w.grid.h);
    if from == 0 {
        for k in 0..n as usize {
            assert!(buy(&mut w, "gramma", false, (2 * k + 1) * fw / (2 * n as usize), fh / 3), "a gramma");
        }
        writeln!(out, "{}", json!({ "day": 0, "fish": n, "holes": gramma::holes(&w).len(), "species": species(&w) })).expect("written");
    }
    let (start, own) = (w.inventory(), Feeder { times_s: Vec::new(), grams: 0.0 });
    for day in from + 1..=days {
        let begun = std::time::Instant::now();
        evaluation_meal(&mut w, &own);
        let grams = w.equip.feeder.grams * w.equip.feeder.times_s.len() as f64;
        // attacks begun, by who on whom; steps of each stance by fish; steps without a hole; who died, its harm and reserve before
        let (mut pairs, mut stances, mut homeless) = (BTreeMap::<String, u32>::new(), BTreeMap::<u64, [u32; 4]>::new(), 0u32);
        let (mut before, mut alive, mut died) = (BTreeMap::new(), BTreeMap::<u64, (f32, f64)>::new(), Vec::new());
        let (mut bites, mut steps) = (0u32, 0u32);
        for _ in 0..day_steps {
            w.step();
            let mut now = BTreeMap::new();
            for (f, c) in w.animals.foragers.iter().filter_map(|f| Some((f, f.fish.as_ref()?))) {
                now.insert(f.a.id, (f.a.harm, f.a.reserve / f.a.c));
                steps += 1;
                homeless += u32::from(c.home.is_none());
                let doing = (c.contest.with, c.contest.stance);
                stances.entry(f.a.id).or_default()[doing.1 as usize] += 1;
                if before.insert(f.a.id, doing) != Some(doing) && doing.1 == Stance::Attack {
                    *pairs.entry(format!("{}>{}", f.a.id, doing.0.unwrap_or(0))).or_default() += 1;
                }
                bites += u32::from(c.contest.pain > 0.0 && alive.get(&f.a.id).is_some_and(|a| f.a.harm - a.0 > 1e-5));
            }
            for (id, a) in alive.iter().filter(|(id, _)| !now.contains_key(id)) {
                died.push(json!({ "id": id, "harm": a.0, "reserve": a.1, "step": w.step }));
            }
            alive = now;
        }
        w.drain_events();
        let conc = w.conc_pool();
        let of = |f: Field| conc[f as usize];
        let fish: Vec<_> = w.animals.foragers.iter().filter_map(|f| Some((f, f.fish.as_ref()?))).map(|(f, c)| json!({
            "id": f.a.id, "c": f.a.c, "reserve": f.a.reserve / f.a.c, "harm": f.a.harm, "home": c.home, "known": c.contest.known, "of_itself": c.contest.of_itself,
        })).collect();
        let line = json!({
            "day": day, "fish": n, "grams": grams, "drift": w.drift_since(start), "wall_s": begun.elapsed().as_secs_f64(), "attacks": pairs, "stances": stances,
            "bites": bites, "homeless": f64::from(homeless) / f64::from(steps.max(1)), "died": died, "each": fish, "species": species(&w),
            "water": { "tan": of(Field::Tan), "no2": of(Field::No2), "no3": of(Field::No3), "po4": of(Field::Po4), "o2": of(Field::O2) },
        });
        writeln!(out, "{line}").expect("written");
        if day % 5 == 0 {
            reef_core::save::save(&w, Path::new(&format!("{}.day{day}.reef", var("OUT")))).expect("saved");
        }
    }
    assert!(w.drift_since(start) < 1e-6, "the books close");
}
