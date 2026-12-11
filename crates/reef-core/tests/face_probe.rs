//! A probe, not a gate: where copepods and snails stand once the rock is one surface (the
//! animals-alive plan, Task 8, 2026-12-09). Run once, on demand:
//!
//! WORLD=path/to/run-in.reef LAMP=1000 FEED=0.18 DAYS=1 cargo test -p reef-core --release --test face_probe -- --ignored --nocapture
//!
//! It adds two trochus (stock network 0) on rock tops a third and two thirds along the tank,
//! sets the lamp and the feeder (two meals a day), runs the days and samples every minute of
//! tank time (6 steps): the copepods' share on the rock's face, on the rock layer's outline
//! (rock), on sand, on the glass (a side pane or the bottom), in open water and in the back
//! layer; how many copepod-minutes grazed a face slot against a back (outline) slot; the
//! snails' share of minutes on a face; the copepods by layer, and the front layer's share every
//! 4 hours of tank time (a drain into the front layer shows as a share that only grows). It prints the film carbon on the faces and on the backs
//! at the start and the end.

use reef_core::animal::Layer3;
use reef_core::animal::senses::{Spot, spot_of_animal, where_is};
use reef_core::config::FINE;
use reef_core::equipment::{BrainChoice, Command};
use reef_core::grid::CellKind;
use reef_core::world::World;

const PLACES: [&str; 6] = ["face", "rock outline", "sand", "glass", "open water", "back layer"];
const SAMPLE_EVERY: u64 = 6;

/// Where an animal of the swarm stands, as an index into `PLACES`.
fn place(w: &World, a: &reef_core::animal::Animal) -> usize {
    if a.on_face {
        return 0;
    }
    if a.layer == Layer3::Back {
        return 5;
    }
    match spot_of_animal(w, a) {
        Spot::Surface { slot } if slot == usize::MAX => 3,
        Spot::Surface { slot } => {
            let (grid, local) = if slot >= w.slot_base(reef_core::config::Layer::Front) {
                (&w.front, slot - w.slot_base(reef_core::config::Layer::Front))
            } else {
                (&w.grid, slot)
            };
            let (x, y) = grid.slot_xy(grid.surface_of(local));
            if grid.kind(x, y) == CellKind::Rock { 1 } else { 2 }
        }
        _ => 4,
    }
}

/// Film carbon (mol C) on the rock layer's faces and on its backs (the outline's rock slots).
fn films(w: &World) -> (f64, f64) {
    let g = &w.grid;
    let (mut face, mut back) = (0.0, 0.0);
    for slot in 0..g.n_slots() {
        let c: f64 = w.reg.strains.iter().map(|s| s.pore_c[slot]).sum();
        if g.is_face(slot) {
            face += c;
        } else if slot < g.n_porous() {
            let (x, y) = g.slot_xy(slot);
            if g.kind(x, y) == CellKind::Rock {
                back += c;
            }
        }
    }
    (face, back)
}

/// A water fine cell on the rock layer's rock top nearest the column `share` along the tank.
fn rock_top(w: &World, share: f64) -> (usize, usize) {
    let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
    let want = (share * fw as f64) as i64;
    (0..fw)
        .flat_map(|x| (0..fh - 1).map(move |y| (x, y)))
        .filter(|&(x, y)| {
            where_is(w, Layer3::Rock, x, y) == Spot::Water || matches!(where_is(w, Layer3::Rock, x, y), Spot::Surface { .. })
        })
        .filter(|&(x, y)| w.grid.kind(x / FINE, (y + 1) / FINE) == CellKind::Rock && w.grid.kind(x / FINE, y / FINE) == CellKind::Water)
        .min_by_key(|&(x, _)| (x as i64 - want).abs())
        .expect("a rock top")
}

#[test]
#[ignore]
fn face_probe() {
    let path = std::env::var("WORLD").expect("WORLD names a tank");
    let mut w = reef_core::save::load(std::path::Path::new(&path)).unwrap();
    let env = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    w.apply(Command::SetLampStrength { surface_par: env("LAMP", 1000.0) }).unwrap();
    let grams = env("FEED", 0.18);
    let times_s = if grams > 0.0 { vec![9 * 3600, 18 * 3600] } else { Vec::new() };
    w.apply(Command::SetFeeder { times_s, grams: grams / 2.0 }).unwrap();
    for share in [1.0 / 3.0, 2.0 / 3.0] {
        let (x, y) = rock_top(&w, share);
        let added = w.apply(Command::AddAnimal {
            species: "trochus".into(),
            brain: BrainChoice::Stock(0),
            layer: Layer3::Rock,
            glass: false,
            x,
            y,
        });
        println!("trochus at fine cell ({x}, {y}): {:?}", added.map(|_| "added"));
    }
    let days = env("DAYS", 1.0);
    let (face0, back0) = films(&w);
    println!(
        "start: day {:.2}, {} copepods, {} foragers, film on faces {face0:.3e} mol C, on backs {back0:.3e} mol C",
        w.step as f64 / 8640.0,
        w.animals.list.len(),
        w.animals.foragers.len()
    );
    let mut at = [0u64; 6];
    // copepod-minutes by layer: front, rock (the face counted here), back
    let mut by_layer = [[0u64; 6]; 3];
    let (mut graze_face, mut graze_back) = (0u64, 0u64);
    let (mut snail_face, mut snail_all) = (0u64, 0u64);
    let steps = (days * 8640.0) as u64;
    let mut front_share: Vec<f64> = Vec::new();
    // per snail by id: minutes on a face, on the glass (a pane or the front glass), all
    let mut per_snail: std::collections::BTreeMap<u64, [u64; 3]> = Default::default();
    for k in 0..steps {
        w.step();
        if k % SAMPLE_EVERY != 0 {
            continue;
        }
        for a in &w.animals.list {
            let p = place(&w, a);
            at[p] += 1;
            let l = match a.layer {
                Layer3::Front => 0,
                Layer3::Rock => 1,
                Layer3::Back => 2,
            };
            by_layer[l][p] += 1;
            if a.on_surface {
                if p == 0 {
                    graze_face += 1;
                } else if p == 1 {
                    graze_back += 1;
                }
            }
        }
        for f in &w.animals.foragers {
            snail_all += 1;
            snail_face += f.a.on_face as u64;
            let e = per_snail.entry(f.a.id).or_default();
            e[0] += f.a.on_face as u64;
            e[1] += (f.a.on_glass || matches!(spot_of_animal(&w, &f.a), Spot::Surface { slot } if slot == usize::MAX)) as u64;
            e[2] += 1;
        }
        if k % 1440 == 0 {
            let n = w.animals.list.len().max(1);
            front_share.push(100.0 * w.animals.list.iter().filter(|a| a.layer == Layer3::Front).count() as f64 / n as f64);
        }
    }
    let total: u64 = at.iter().sum();
    println!("copepods' share of minutes by place:");
    for (name, n) in PLACES.iter().zip(at) {
        println!("  {name:13} {:6.2} %", 100.0 * n as f64 / total.max(1) as f64);
    }
    for (name, row) in ["front layer", "rock layer", "back layer"].iter().zip(by_layer) {
        let n: u64 = row.iter().sum();
        let parts: Vec<String> = PLACES.iter().zip(row).filter(|(_, k)| *k > 0).map(|(p, k)| format!("{p} {:.1} %", 100.0 * k as f64 / total.max(1) as f64)).collect();
        println!("  {name:12} {:6.2} % of all: {}", 100.0 * n as f64 / total.max(1) as f64, parts.join(", "));
    }
    // the front layer's share at the start and the end of each day, for a drain
    println!("front layer's share every 4 hours: {:?}", front_share.iter().map(|s| format!("{:.1} %", s)).collect::<Vec<_>>());
    println!("copepod-minutes on a surface: on a face {graze_face}, on the rock's outline {graze_back}");
    println!(
        "snails: {:.2} % of their minutes on a face ({} snails at the end)",
        100.0 * snail_face as f64 / snail_all.max(1) as f64,
        w.animals.foragers.len()
    );
    for (id, [face, glass, all]) in &per_snail {
        let now = w.animals.foragers.iter().find(|f| f.a.id == *id);
        let all = (*all).max(1) as f64;
        println!(
            "  snail #{id}: on a face {:.1} %, on glass {:.1} %; at the end {}",
            100.0 * *face as f64 / all,
            100.0 * *glass as f64 / all,
            now.map_or("gone".to_string(), |f| format!(
                "{:?} at ({:.0}, {:.0}), reserve {:.0} % of its most",
                f.a.layer,
                f.a.x,
                f.a.y,
                100.0 * f.a.reserve / w.animals.defs[f.a.species as usize].body.reserve_max / w.animals.defs[f.a.species as usize].body.c_adult
            ))
        );
    }
    let (face1, back1) = films(&w);
    println!(
        "end: day {:.2}, {} copepods, film on faces {face1:.3e} mol C, on backs {back1:.3e} mol C; eaten today {:.3e} mol C",
        w.step as f64 / 8640.0,
        w.animals.list.len(),
        w.animals.today.eaten_c
    );
}
