//! On-demand tools for the crab (stage 3, patch 5); never part of the normal suite.

use reef_core::animal::crab_net::Opt;
use reef_core::animal::{Forager, Layer3, crab, crab_life};
use reef_core::animal::senses::{Spot, where_is};
use reef_core::equipment::{BrainChoice, Command};
use reef_core::fields::Field;
use reef_core::rng::Rng;
use reef_core::world::World;
use reef_core::{Params, WorldConfig};
use serde_json::json;

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// Buys `CRABS` (2) crabs for the tank `WORLD`, spread along the rock, and writes it to `OUT`;
/// with `BROOD` so many larvae of the first crab's are about to settle, and 1,300 drift.
#[test]
#[ignore = "a tool: writes a tank with crabs"]
fn add_crabs() {
    let (world, out) = (env("WORLD").expect("WORLD"), env("OUT").expect("OUT"));
    let n: usize = env("CRABS").map_or(2, |v| v.parse().expect("CRABS is a number"));
    let mut w = reef_core::load(std::path::Path::new(&world)).expect("a tank");
    let (fw, fh) = (w.corals.occ[0].w, w.corals.occ[0].h);
    // the rock's top at every column that has one
    let tops: Vec<(usize, usize)> = (0..fw)
        .filter_map(|x| (0..fh).find(|&y| where_is(&w, Layer3::Rock, x, y) != Spot::Water).map(|y| (x, y)))
        .filter(|&(x, y)| matches!(where_is(&w, Layer3::Rock, x, y), Spot::Surface { slot } if slot != usize::MAX))
        .collect();
    for i in 0..n {
        let (x, y) = tops[(2 * i + 1) * tops.len() / (2 * n)];
        let buy = Command::AddAnimal { species: "crab".into(), brain: BrainChoice::Naive, layer: Layer3::Rock, glass: false, x, y };
        w.apply(buy).expect("a crab can stand on the rock's top");
    }
    let brood: f64 = env("BROOD").map_or(0.0, |v| v.parse().expect("BROOD is a number"));
    if brood > 0.0 {
        let first = w.animals.foragers.iter().find(|f| f.crab.is_some()).expect("a crab").clone();
        let genome = first.crab.expect("a crab").genome;
        for (larvae, settled, c_each, days) in [(0.0, brood, 1.3e-6, 15.0), (1300.0, 0.0, 2.5e-7, 1.0)] {
            w.animals.water.cohorts.push(reef_core::animal::Cohort {
                species: first.a.species,
                mother: first.a.id,
                dials: first.a.dials,
                signature: first.a.signature,
                eggs: 0.0,
                larvae,
                c_each,
                age_s: days * 86_400.0,
                settled,
                parents: Some(Box::new((genome.clone(), genome.clone()))),
            });
        }
    }
    reef_core::save(&w, std::path::Path::new(&out)).expect("written");
    println!("{n} crabs and a brood of {brood} in {out}");
}

/// Runs the tank `WORLD` for `DAYS` (1) and prints, per tank hour, the share of its crabs'
/// time hidden and at each choice, and at the end each crab's reserve and what it learned.
#[test]
#[ignore = "a probe: runs whole tank days"]
fn watch_crabs() {
    let mut w = reef_core::load(std::path::Path::new(&env("WORLD").expect("WORLD"))).expect("a tank");
    let days: u64 = env("DAYS").map_or(1, |v| v.parse().expect("DAYS is a number"));
    let before = w.inventory();
    let (mut seen, mut hidden, mut opts) = ([0u32; 24], [0u32; 24], [[0u32; 6]; 24]);
    let (mut nips, mut moved) = (0, 0u32);
    let mut homes = std::collections::BTreeSet::new();
    for _ in 0..days * 8_640 {
        w.step();
        let hour = (w.clock.second_of_day(w.step) / 3600) as usize;
        for f in &w.animals.foragers {
            let Some(c) = &f.crab else { continue };
            seen[hour] += 1;
            hidden[hour] += u32::from(c.hidden);
            opts[hour][c.opt as usize] += 1;
            if let Some(h) = c.home {
                moved += u32::from(homes.insert((f.a.id, h)));
            }
        }
        nips += w.drain_events().iter().filter(|e| matches!(e, reef_core::Event::CoralNipped { .. })).count();
    }
    println!("hour hidden {:?}", Opt::ALL);
    for h in 0..24 {
        let share = |n: u32| 100.0 * f64::from(n) / f64::from(seen[h].max(1));
        let all: Vec<String> = opts[h].iter().map(|n| format!("{:5.1}", share(*n))).collect();
        println!("{h:4} {:5.1}  {}", share(hidden[h]), all.join(" "));
    }
    for f in &w.animals.foragers {
        let Some(c) = &f.crab else { continue };
        let learned: f32 = c.mind.now.0.iter().zip(&c.genome.start.0).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        println!(
            "crab {}: reserve {:.3} of its body, harm {:.2}, reward today {:.2}, yesterday {:.2} days of upkeep, greatest weight change {learned:.3}",
            f.a.id, f.a.reserve / f.a.c, f.a.harm, c.reward_today, c.reward_yesterday
        );
    }
    println!("{nips} nips, {moved} homes, drift {:.1e}", w.drift_since(before));
    assert!(w.drift_since(before) < 1e-6, "the books close");
}

/// The lamp and the feeding of patch 4's 30-day check: 1,000 umol at the surface and `FEED_G`
/// (0.18) g a day in two meals, at 09:00 and 18:00.
fn as_patch_4_kept(w: &mut World, grams: f64) {
    let grams: f64 = env("FEED_G").map_or(grams, |v| v.parse().expect("FEED_G is a number"));
    w.apply(Command::SetLampStrength { surface_par: 1000.0 }).expect("a lamp");
    w.apply(Command::SetFeeder { times_s: vec![9 * 3600, 18 * 3600], grams: grams / 2.0 }).expect("a feeder");
}

/// What larvae can eat, mol C per m3 of open water: drifting cells and particles.
fn larvae_food(w: &World) -> [f64; 2] {
    let cells: f64 = w.reg.strains.iter().map(|s| s.pool_c.max(0.0)).sum();
    [cells / w.volumes().pool_m3, w.conc_pool()[Field::PomC as usize].max(0.0)]
}

/// Runs the tank `WORLD` for `DAYS` (1) of `HOURS` (24) hours, kept as in patch 4's check, and
/// prints for each the mean food of larvae, its lowest and highest hour, and the temperature.
#[test]
#[ignore = "a probe: runs whole tank days"]
fn watch_food() {
    let mut w = reef_core::load(std::path::Path::new(&env("WORLD").expect("WORLD"))).expect("a tank");
    as_patch_4_kept(&mut w, 0.18);
    let number = |name: &str, d: u64| env(name).map_or(d, |v| v.parse().expect("a number"));
    let (days, hours) = (number("DAYS", 1), number("HOURS", 24));
    let before = w.inventory();
    println!("day  cells  particles  together  lowest hour  highest hour (mol C per m3)  degrees C  drift");
    for day in 1..=days {
        let mut by_hour = Vec::new();
        let mut sum = [0.0; 2];
        for _ in 0..hours {
            let mut hour = 0.0;
            for _ in 0..60 {
                (0..6).for_each(|_| w.step());
                let [cells, particles] = larvae_food(&w);
                hour += (cells + particles) / 60.0;
                sum = [sum[0] + cells, sum[1] + particles];
            }
            by_hour.push(hour);
        }
        w.drain_events();
        let n = 60.0 * hours as f64;
        let (low, high) = by_hour.iter().fold((f64::MAX, 0.0f64), |(l, h), v| (l.min(*v), h.max(*v)));
        let drift = w.drift_since(before);
        println!(
            "{day:3}  {:.3e}  {:.3e}  {:.3e}  {low:.3e}  {high:.3e}  {:.2}  {drift:.1e}",
            sum[0] / n, sum[1] / n, (sum[0] + sum[1]) / n, w.temp_c
        );
        assert!(low > 0.0 && high.is_finite() && drift < 1e-6, "day {day}");
    }
}

/// The number `name` in the environment, or `d`.
fn number(name: &str, d: u64) -> u64 {
    env(name).map_or(d, |v| v.parse().unwrap_or_else(|_| panic!("{name} is a number")))
}

/// The place of the crab in the species' order.
fn crab_species(w: &World) -> usize {
    w.animals.defs.iter().position(|d| d.crab.is_some()).expect("a crab species")
}

/// Puts a crab of `share` of a grown one's structural carbon and with `reserve` of the fullest
/// reserve at a shelter drawn by `rng`; a grown one at a drawn time of its moult cycle.
fn put_crab(w: &mut World, rng: &mut Rng, female: bool, share: f64, reserve: f64) -> u64 {
    let sp = crab_species(w);
    let def = w.animals.defs[sp].clone();
    let sites = crab::shelters(w);
    let (layer, face, x, y) = sites[(rng.next_u64() % sites.len() as u64) as usize];
    let id = w.animals.next_id;
    w.animals.next_id += 1;
    let mut f = Forager::of(&def, sp as u16, id);
    (f.a.layer, f.a.on_face, f.a.x, f.a.y) = (layer, face, f32::from(x) + 0.5, f32::from(y) + 0.5);
    f.a.female = female;
    f.a.c = share * def.body.c_adult;
    f.a.reserve = reserve * def.body.reserve_max * f.a.c;
    f.shell_mol = f.a.c * def.body.shell_mol_per_c;
    let grown = share >= 1.0;
    f.a.stage = if grown { def.stages.len() as u8 - 1 } else { 0 };
    f.a.age_s = if grown { def.stages.iter().rev().skip(1).map(|s| s.days).sum::<f64>() * 86_400.0 } else { 0.0 };
    let c = f.crab.as_mut().expect("a crab");
    c.size_c = f.a.c;
    c.moult_s = rng.unit() * crab_life::moult_due_s(&def, def.crab.as_ref().expect("a crab"), c.size_c);
    w.animals.foragers.push(f);
    id
}

/// How many settlers of 20 are caught in the first 5 hours of a night beside 2 grown crabs, in
/// the smallest tank, 3 seeds each, by settlers' reserve (none, 0.7 of the fullest) and by
/// network: that of the file `NET` and the one shipped.
#[test]
#[ignore = "a probe: 12 runs of 1,800 steps"]
fn watch_young() {
    let old: reef_core::animal::crab_net::Weights =
        postcard::from_bytes(&std::fs::read(env("NET").expect("NET")).expect("a file")).expect("a network");
    let run = |seed: u64, reserve: f64, old: Option<&reef_core::animal::crab_net::Weights>| {
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed };
        let mut w = World::create(cfg, Params::default_params(), 0).expect("a tank");
        w.animals.foragers.clear();
        w.shift_clock(20 * 3600);
        let mut rng = Rng::new(seed ^ 0x5C0E, 1, 0);
        for female in [true, false] {
            put_crab(&mut w, &mut rng, female, 1.0, 0.5);
        }
        let sp = crab_species(&w);
        let share = w.animals.defs[sp].larva().and_then(|l| l.feeding).expect("feeding larvae").settle_c / w.animals.defs[sp].body.c_adult;
        let young: Vec<u64> = (0..20).map(|i| put_crab(&mut w, &mut rng, i % 2 == 0, share, reserve)).collect();
        for c in w.animals.foragers.iter_mut().filter_map(|f| f.crab.as_mut()) {
            if let Some(net) = old {
                c.genome.start = net.clone();
                c.mind = reef_core::animal::crab_net::Mind::new(&c.genome);
            }
        }
        let mut hidden = 0;
        for _ in 0..1_800 {
            w.step();
            hidden += w.animals.foragers.iter().filter(|f| young.contains(&f.a.id) && f.crab.as_ref().is_some_and(|c| c.hidden)).count();
        }
        let caught = w.animals.today_by_species.get(sp).map_or(0, |d| d.caught);
        let left = w.animals.foragers.iter().filter(|f| young.contains(&f.a.id)).count();
        (caught, left, hidden as f64 / 1_800.0)
    };
    let mut cases = Vec::new();
    for (net, name) in [(Some(&old), "old"), (None, "new")] {
        for reserve in [0.0, 0.7] {
            for seed in [7, 8, 9] {
                cases.push((net, name, reserve, seed));
            }
        }
    }
    let done: Vec<_> = std::thread::scope(|t| {
        let all: Vec<_> = cases.iter().map(|&(net, _, reserve, seed)| t.spawn(move || run(seed, reserve, net))).collect();
        all.into_iter().map(|h| h.join().expect("a run")).collect()
    });
    println!("network, reserve, seed: caught of 20, left, mean hidden");
    for ((_, name, reserve, seed), (caught, left, hidden)) in cases.iter().zip(&done) {
        println!("{name} {reserve} {seed}: {caught} {left} {hidden:.1}");
    }
}

/// What the first crabs did since the start of the check.
#[derive(Default)]
struct Doings {
    moults: u32,
    matings: u32,
    broods: u32,
    hatched: u32,
    zoeae: f64,
    /// The carbon of the broods they released, mol.
    released_c: f64,
}

/// The one multi-day check of patch 5 (design, section 9), one JSON line a tank day into `OUT`:
/// the default tank of `SEED` (7), kept as in patch 4's check with 6 frags of Pocillopora along
/// the rock, the rock's own pair taken out and 4 grown crabs of each sex put in; with `LEARN=0`
/// no crab learns. The tank is kept after days 3, 10, 20 and `DAYS` beside `OUT`. `DAYS` (30) of `HOURS` (24).
/// With `HALF=1` the tank is half as long, with half the crabs, frags and food.
#[test]
#[ignore = "the 30-day check: runs whole tank days"]
fn crab_check() {
    use std::io::Write;
    let (seed, days, hours, learn) = (number("SEED", 7), number("DAYS", 30), number("HOURS", 24), number("LEARN", 1) == 1);
    let mut out = std::fs::File::create(env("OUT").expect("OUT")).expect("a file to write");
    // half of everything: as dense, and 2.2 times as fast (plan 5d)
    let half = number("HALF", 0) == 1;
    let full = WorldConfig::reference(seed);
    let cfg = WorldConfig { length_cells: if half { full.length_cells / 2 } else { full.length_cells }, ..full };
    let mut w = World::create(cfg, Params::default_params(), 0).expect("a tank");
    as_patch_4_kept(&mut w, if half { 0.09 } else { 0.18 });
    let sp = crab_species(&w);
    w.animals.foragers.retain(|f| f.crab.is_none());
    let frags = put_frags(&mut w, if half { 3 } else { 6 });
    let mut rng = Rng::new(seed ^ 0x5C0E, 0, 0);
    let first: Vec<u64> = (0..if half { 4 } else { 8 }).map(|i| put_crab(&mut w, &mut rng, i % 2 == 0, 1.0, 0.5)).collect();
    w.drain_events();
    let start = w.inventory();
    let worth = |f: &Forager| f.a.carbon() + f.crab.as_ref().and_then(|c| c.brood.as_ref()).map_or(0.0, |b| b.carbon());
    let at_start: f64 = w.animals.foragers.iter().filter(|f| first.contains(&f.a.id)).map(worth).sum();
    let mut did = Doings::default();
    let (mut settled, mut nips, mut nipped_c) = (0u32, vec![0u32; frags.len()], vec![0.0f64; frags.len()]);
    // corals touched to be bitten; one that pulls in in time gives nothing and is no nip
    let mut touched = vec![0u32; frags.len()];
    // before a step: per crab its id, time since its moult, the broods its sperm still lasts for,
    // whether it is about to bite a coral, the eggs and their carbon
    type Before = (u64, f64, u8, bool, Option<(f64, f64)>);
    for day in 1..=days {
        let begun = std::time::Instant::now();
        let (mut seen, mut outside, mut chose, mut lit) = ([0u32; 24], [0u32; 24], [[0u32; 6]; 24], [0u32; 24]);
        let (mut food, mut prefer) = ([0.0f64; 2], Vec::new());
        // by whether a crab's reserve is above 0.8 of its fullest, where its appetite falls: the
        // minutes of each choice, and those outside; per crab its minutes outside, above 0.8 and
        // above 0.99
        let (mut chose_by_fed, mut outside_by_fed) = ([[0u32; 6]; 2], [0u32; 2]);
        let mut minutes_of = vec![[0u32; 3]; first.len()];
        for minute in 0..hours * 60 {
            for _ in 0..6 {
                for c in w.animals.foragers.iter_mut().filter_map(|f| f.crab.as_mut()) {
                    c.learning = learn;
                }
                let before: Vec<Before> = w
                    .animals
                    .foragers
                    .iter()
                    .filter_map(|f| {
                        let c = f.crab.as_ref()?;
                        Some((f.a.id, c.moult_s, c.broods_left, c.bite.is_some(), c.brood.as_ref().map(|b| (b.eggs, b.carbon()))))
                    })
                    .collect();
                w.step();
                for f in &w.animals.foragers {
                    let Some(c) = &f.crab else { continue };
                    let Some((_, moult_s, broods_left, biting, brood)) = before.iter().find(|b| b.0 == f.a.id) else {
                        settled += 1;
                        continue;
                    };
                    if let (Some(b), false) = (&c.bite, biting)
                        && let Some(k) = frags.iter().position(|id| *id == b.colony)
                    {
                        touched[k] += 1;
                    }
                    if !first.contains(&f.a.id) {
                        continue;
                    }
                    did.moults += u32::from(c.moult_s < *moult_s);
                    did.matings += u32::from(c.broods_left > *broods_left);
                    did.broods += u32::from(c.brood.is_some() && brood.is_none());
                    if let (None, Some((eggs, carbon))) = (&c.brood, brood) {
                        did.hatched += 1;
                        did.zoeae += eggs;
                        did.released_c += carbon;
                    }
                }
                for e in w.drain_events() {
                    if let reef_core::Event::CoralNipped { colony, lost_c, .. } = e
                        && let Some(k) = frags.iter().position(|id| *id == colony)
                    {
                        nips[k] += 1;
                        nipped_c[k] += lost_c;
                    }
                }
            }
            let hour = (w.clock.second_of_day(w.step) / 3600) as usize;
            lit[hour] += u32::from(w.lamp_at(w.step).iter().sum::<f64>() > 10.0);
            for f in w.animals.foragers.iter().filter(|f| first.contains(&f.a.id)) {
                let Some(c) = &f.crab else { continue };
                seen[hour] += 1;
                outside[hour] += u32::from(!c.hidden);
                chose[hour][c.opt as usize] += 1;
                let full = f.a.reserve / (w.animals.defs[sp].body.reserve_max * f.a.c);
                let fed = usize::from(full > 0.8);
                chose_by_fed[fed][c.opt as usize] += 1;
                outside_by_fed[fed] += u32::from(!c.hidden);
                let k = first.iter().position(|id| *id == f.a.id).expect("a first crab");
                for (n, is) in minutes_of[k].iter_mut().zip([!c.hidden, full > 0.8, full > 0.99]) {
                    *n += u32::from(is);
                }
            }
            let now = larvae_food(&w);
            food = [food[0] + now[0], food[1] + now[1]];
            if minute % 720 == 719 || minute + 1 == hours * 60 {
                let crabs: Vec<_> = w.animals.foragers.iter().filter(|f| first.contains(&f.a.id)).map(|f| crab::preferences(&w, f)).collect();
                let mean = |of: fn(&(Opt, f32, f32)) -> f32| -> Vec<f64> {
                    (0..6).map(|k| crabs.iter().map(|p| f64::from(of(&p[k]))).sum::<f64>() / crabs.len().max(1) as f64).collect()
                };
                prefer.push(json!({ "second_of_day": w.clock.second_of_day(w.step), "now": mean(|p| p.1), "at_first": mean(|p| p.2) }));
            }
        }
        let minutes = (hours * 60) as f64;
        let of_species: Vec<_> = w
            .animals
            .defs
            .iter()
            .enumerate()
            .map(|(k, def)| {
                let rep = u64::from(def.represents);
                let listed = w.animals.list.iter().chain(w.animals.foragers.iter().map(|f| &f.a)).filter(|a| usize::from(a.species) == k);
                let (young, grown): (Vec<_>, Vec<_>) = listed.partition(|a| usize::from(a.stage) + 1 < def.stages.len());
                let pooled: f64 = w.animals.pools.iter().filter(|p| usize::from(p.species) == k).map(|p| p.young.n + p.adult.n).sum();
                // (a whole day's counts are yesterday's by now; a shorter one's still today's)
                let day = |d: &[reef_core::animal::AnimalSpeciesDay]| d.get(k).copied().unwrap_or_default();
                let (a, b) = (day(&w.animals.today_by_species), day(&w.animals.yesterday_by_species));
                json!({ "name": def.name, "young": young.len() as u64 * rep, "adults": grown.len() as u64 * rep, "pooled": pooled,
                    "eaten_c": a.eaten_c + b.eaten_c, "caught": a.caught + b.caught,
                    "by_crabs": a.by_crabs + b.by_crabs, "by_crabs_c": a.by_crabs_c + b.by_crabs_c,
                    "over_c": a.over_c + b.over_c, "burnt_c": a.burnt_c + b.burnt_c, "died": a.died + b.died, "born": a.born + b.born })
            })
            .collect();
        let crabs: Vec<_> = first
            .iter()
            .map(|id| match w.animals.foragers.iter().find(|f| f.a.id == *id) {
                None => json!({ "id": id, "alive": false }),
                Some(f) => {
                    let c = f.crab.as_ref().expect("a crab");
                    let learned = c.mind.now.0.iter().zip(&c.genome.start.0).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
                    json!({ "id": id, "alive": true, "female": f.a.female, "c": f.a.c, "reserve": f.a.reserve, "harm": f.a.harm,
                        "eggs_c": c.brood.as_ref().map_or(0.0, |b| b.carbon()), "reward": c.reward_yesterday + c.reward_today, "learned": learned })
                }
            })
            .collect();
        let have: f64 = w.animals.foragers.iter().filter(|f| first.contains(&f.a.id)).map(|f| {
            f.a.carbon() + f.crab.as_ref().and_then(|c| c.brood.as_ref()).map_or(0.0, |b| b.carbon())
        }).sum();
        let later = w.animals.foragers.iter().filter(|f| f.crab.is_some() && !first.contains(&f.a.id)).count();
        let larvae: Vec<_> = w.animals.water.cohorts.iter().filter(|c| usize::from(c.species) == sp)
            .map(|c| json!({ "age_days": c.age_s / 86_400.0, "larvae": c.larvae, "settled": c.settled, "c_each": c.c_each })).collect();
        let corals: Vec<_> = frags.iter().enumerate().map(|(k, id)| {
            let c = w.corals.colonies.iter().find(|c| c.id == *id);
            json!({ "id": id, "alive": c.is_some_and(|c| c.alive), "tissue_c": c.map_or(0.0, |c| c.tissue_c()), "touched": touched[k], "nips": nips[k], "nipped_c": nipped_c[k] })
        }).collect();
        let share: Vec<f64> = (0..24).map(|h| f64::from(outside[h]) / f64::from(seen[h].max(1))).collect();
        let line = json!({
            "seed": seed, "learn": learn, "length_cells": w.cfg.length_cells, "day": day, "wall_s": begun.elapsed().as_secs_f64(), "drift": w.drift_since(start), "temp_c": w.temp_c,
            "start_c": at_start, "gain_c": have + did.released_c - at_start, "released_c": did.released_c,
            "moults": did.moults, "matings": did.matings, "broods": did.broods, "hatched": did.hatched, "zoeae": did.zoeae,
            "settled": settled, "later_alive": later, "larvae": larvae, "crabs": crabs, "outside_by_hour": share, "lit_minutes_by_hour": lit, "chose_by_hour": chose,
            "chose_hungry_fed": chose_by_fed, "outside_hungry_fed": outside_by_fed, "minutes_out_fed_full": minutes_of,
            "prefer": prefer, "food": { "cells": food[0] / minutes, "particles": food[1] / minutes }, "species": of_species, "corals": corals,
        });
        writeln!(out, "{line}").expect("written");
        // the tank itself, so that the crabs can be asked more after the run
        if [3, 10, 20, days].contains(&day) {
            let to = format!("{}.day{day}.reef", env("OUT").expect("OUT"));
            reef_core::save(&w, std::path::Path::new(&to)).expect("written");
        }
        assert!(w.drift_since(start) < 1e-6 && w.check_finite().is_ok(), "day {day}");
    }
}

/// Sets `n` frags of Pocillopora with their stock's first network, spread along the rock.
fn put_frags(w: &mut World, n: usize) -> Vec<u32> {
    let sp = w.corals.species.iter().position(|s| s.name == "pocillopora_damicornis").expect("Pocillopora");
    (0..n)
        .map(|i| {
            let occ = &w.corals.occ[0];
            let (fw, fh) = (occ.w, occ.h);
            let at = (2 * i + 1) * fw / (2 * n);
            let free = |x: usize, y: usize| w.corals.can_place_shop([&w.grid, &w.front], sp, reef_core::config::Layer::Rock, x, y, &w.params).is_ok();
            let places = (0..fw * fh).map(|k| (k % fw, k / fw)).filter(|&(x, y)| free(x, y));
            let (x, y) = places.min_by_key(|&(x, _)| x.abs_diff(at)).expect("a place for a frag");
            let s = &w.corals.species[sp];
            let brain = if s.stock.is_empty() { BrainChoice::Naive } else { BrainChoice::Stock(0) };
            let (species, form) = (s.name.clone(), s.forms[0].name.clone());
            let before: Vec<u32> = w.corals.colonies.iter().map(|c| c.id).collect();
            w.apply(Command::AddCoral { species, form, brain, layer: reef_core::config::Layer::Rock, x, y }).expect("the place is free");
            w.corals.colonies.iter().map(|c| c.id).find(|id| !before.contains(id)).expect("a frag")
        })
        .collect()
}
