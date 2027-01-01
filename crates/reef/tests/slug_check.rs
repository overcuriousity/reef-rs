//! The nudibranch Berghia in whole tanks (part 4; `docs/gates-berghia.md`), on demand only; never part of the
//! normal suite.

use std::io::Write;
use std::path::Path;

use reef::serve::maintenance::evaluation_meal;
use reef_core::animal::{Forager, Layer3};
use reef_core::config::STEPS_PER_DAY;
use reef_core::equipment::{BrainChoice, Command, Feeder};
use reef_core::fields::Field;
use reef_core::world::World;
use serde_json::{Value, json};

fn number(name: &str, d: u64) -> u64 {
    std::env::var(name).map_or(d, |v| v.parse().unwrap_or_else(|_| panic!("{name} is a number")))
}

fn slugs(w: &World) -> impl Iterator<Item = &Forager> {
    w.animals.foragers.iter().filter(|f| f.slug.is_some())
}

/// The anemones, the corals, each slug, its eggs and young, and every other species' number.
fn state(w: &World) -> Value {
    let live = || w.corals.colonies.iter().filter(|c| c.alive);
    let anemones: Vec<f64> = live().filter(|c| w.corals.is_anemone(c)).map(|c| c.tissue_c()).collect();
    let corals: Vec<_> = live().filter(|c| !w.corals.is_anemone(c)).map(|c| (c.id, c.tissue_c())).collect();
    let each: Vec<_> = slugs(w)
        .map(|f| {
            let c = f.slug.as_ref().expect("a slug");
            json!({ "id": f.a.id, "c": f.a.c, "reserve": f.a.reserve / f.a.c, "harm": f.a.harm, "unfed_days": f.a.since_meal_s / 86_400.0,
                "ate_c": c.ate_c, "stung": c.stung, "stings": c.stings, "spirals": c.spirals })
        })
        .collect();
    let n = &w.animals.nursery;
    let heads: serde_json::Map<_, _> =
        w.animals.defs.iter().enumerate().map(|(k, d)| (d.name.clone(), json!(w.animals.heads_of(k as u16)))).collect();
    let young = n.groups.iter().map(|g| g.n).sum::<f64>();
    // (the crabs, and what each has learned of slugs)
    let sp = w.animals.defs.iter().position(|d| d.name == "berghia").unwrap_or(0) as u16;
    let crabs: Vec<Value> = w.animals.foragers.iter().filter(|f| f.crab.is_some())
        .map(|f| json!({ "id": f.a.id, "harm": f.a.harm, "reserve": f.a.reserve / f.a.c, "of_slugs": f.prey.expects(sp, 0.0) })).collect();
    json!({ "crabs": crabs, "anemones": anemones, "corals": corals, "slugs": each, "spirals": n.spirals.len(), "young": young, "heads": heads })
}

/// The saved tank `TANK` with `SLUGS` (5) slugs from the shop, spread over the rock, until day `DAYS` (30), fed as the
/// page advises. One JSON line before the start and after each day into `OUT`, and the tank every fifth day beside it;
/// with `FROM` a day so saved, it goes on from there.
#[test]
#[ignore = "the 30-day check: runs whole tank days"]
fn the_whole_slug() {
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
    let (out, from, days, n) = (var("OUT"), number("FROM", 0), number("DAYS", 30), number("SLUGS", 5) as usize);
    let day_steps = number("DAY_STEPS", STEPS_PER_DAY);
    let saved = |day: u64| format!("{out}.day{day}.reef");
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open(&out).expect("a file to write");
    let tank = if from == 0 { var("TANK") } else { saved(from) };
    let (mut w, _) = reef_core::save::load_any(Path::new(&tank)).expect("a tank");
    if from == 0 {
        let sites = w.rock_sites();
        for k in 0..n {
            let (x, y) = sites[(2 * k + 1) * sites.len() / (2 * n)];
            let (species, brain) = ("berghia".into(), BrainChoice::Naive);
            w.apply(Command::AddAnimal { species, brain, layer: Layer3::Rock, glass: false, x, y }).expect("a slug");
        }
        writeln!(log, "{}", json!({ "day": 0, "state": state(&w) })).expect("written");
    }
    let (start, own) = (w.inventory(), Feeder { times_s: Vec::new(), grams: 0.0 });
    let sp = w.animals.defs.iter().position(|d| d.name == "berghia").expect("the species");
    for day in from + 1..=days {
        let begun = std::time::Instant::now();
        evaluation_meal(&mut w, &own);
        // fine cells crawled outside the shelter without and with lamp light (moonlight is no lamp light)
        let mut crawled = [0.0f64; 2];
        for _ in 0..day_steps {
            let before: Vec<(u64, f32, f32)> = slugs(&w).map(|f| (f.a.id, f.a.x, f.a.y)).collect();
            w.step();
            // (the full moon is 13 umol/m2/s, the lamp up to 1,050)
            let lit = usize::from(w.lamp_at(w.step).iter().sum::<f64>() > 50.0);
            for f in slugs(&w).filter(|f| !f.slug.as_ref().expect("a slug").hidden) {
                if let Some(b) = before.iter().find(|b| b.0 == f.a.id) {
                    crawled[lit] += f64::from((f.a.x - b.1).hypot(f.a.y - b.2));
                }
            }
        }
        w.drain_events();
        let d = w.animals.species_yesterday(sp);
        let conc = w.conc_pool();
        let line = json!({
            "day": day, "state": state(&w), "crawled": crawled, "drift": w.drift_since(start), "wall_s": begun.elapsed().as_secs_f64(),
            "slug_day": { "born": d.born, "died": d.died, "by_crabs": d.by_crabs, "by_fish": d.by_fish, "caught": d.caught, "exported": d.exported,
                "eggs": d.eggs, "settled": d.settled },
            "water": { "tan": conc[Field::Tan as usize], "no2": conc[Field::No2 as usize], "no3": conc[Field::No3 as usize] },
        });
        writeln!(log, "{line}").expect("written");
        if day % 5 == 0 {
            reef_core::save::save(&w, Path::new(&saved(day))).expect("saved");
        }
    }
    assert!(w.drift_since(start) < 1e-6, "the books close");
}
