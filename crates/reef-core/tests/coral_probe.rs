//! A probe, not a gate: how a tank's corals fare over a few days under a lamp of a given
//! strength. Per species, each day: living colonies, host and symbiont carbon, symbionts per
//! host carbon, skeleton, the patches' light stress (mean, 90th percentile, most) and the share
//! of patches at or above the species' bleaching stress, the cells, live tips, stalks and the
//! symbionts' mean pigment share, and the open water's phosphate, ammonia and nitrate.
//!
//! FEED: grams of food a day from the automatic feeder, in two meals at 09:00 and 18:00 (unset:
//! the tank's own feeder as it is; 0: none).
//!
//! WORLD=path/to/world.reef LAMP=1000 DAYS=7 cargo test -p reef-core --release --test coral_probe -- --ignored --nocapture
//!
//! For patch 4's one multi-day check (Aiptasia), on demand only: `NEAR_FRAGS=species` puts, before
//! the run, one frag of that coral (stock network 0, first colour form) beside each polyp of the
//! rock layer (the first `NEAR_MAX` polyps if set), on the spot within 16 fine cells of its foot
//! whose cells come nearest the polyp's, stopping at the first within `NEAR_CELLS` (default 3)
//! fine cells. A frag is not set within 2 cells of another colony and the polyp's sting reaches 1
//! cell, so a frag starts out of its reach: reach comes as the polyp creeps or the coral grows.
//! `FAR_FRAGS=n` puts n more frags of it at least `FAR_CELLS` (default 60) fine cells from every
//! polyp's foot, as the control. Each day it then also prints the polyps by stage, how many have a
//! coral in reach, each placed frag with its distance to the nearest polyp, and the drift of the
//! books since the start.
use reef_core::Command;
use reef_core::config::{FINE, Layer};
use reef_core::equipment::BrainChoice;
use reef_core::world::World;

/// Fine cells between the nearest living cells of two colonies (by id); infinite if either has none.
fn apart(w: &World, a: u32, b: u32) -> f64 {
    let cells = |id: u32| -> Vec<(f64, f64)> {
        w.corals
            .colonies
            .iter()
            .filter(|c| c.id == id && c.alive)
            .flat_map(|c| &c.cells)
            .filter(|k| k.host_c > 0.0)
            .map(|k| (k.x as f64, k.y as f64))
            .collect()
    };
    let (ca, cb) = (cells(a), cells(b));
    ca.iter()
        .flat_map(|p| cb.iter().map(move |q| ((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).sqrt()))
        .fold(f64::INFINITY, f64::min)
}

/// The colony ids of the polyps standing on the rock layer.
fn polyp_colonies(w: &World) -> Vec<u32> {
    w.animals.polyps.iter().filter(|p| !p.adrift && p.layer == Layer::Rock).map(|p| p.colony).collect()
}

/// Sets a frag; its colony id, or `None` if refused.
fn add_frag(w: &mut World, sp: usize, x: usize, y: usize) -> Option<u32> {
    let s = &w.corals.species[sp];
    let brain = if s.stock.is_empty() { BrainChoice::Naive } else { BrainChoice::Stock(0) };
    let cmd =
        Command::AddCoral { species: s.name.clone(), form: s.forms[0].name.clone(), brain, layer: Layer::Rock, x, y };
    let before: Vec<u32> = w.corals.colonies.iter().map(|c| c.id).collect();
    w.apply(cmd).ok()?;
    w.corals.colonies.iter().map(|c| c.id).find(|id| !before.contains(id))
}

/// Places the frags `NEAR_FRAGS` and `FAR_FRAGS` ask for: (id, beside which polyp's colony, or none).
fn place_frags(w: &mut World) -> Vec<(u32, Option<u32>)> {
    let Ok(name) = std::env::var("NEAR_FRAGS") else { return Vec::new() };
    let sp =
        w.corals.species.iter().position(|s| s.name == name).expect("NEAR_FRAGS names a coral species of the tank");
    let near: f64 = std::env::var("NEAR_CELLS").ok().and_then(|v| v.parse().ok()).unwrap_or(3.0);
    let near_max = std::env::var("NEAR_MAX").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(usize::MAX);
    let mut placed = Vec::new();
    for pc in polyp_colonies(w).into_iter().take(near_max) {
        let foot = w.animals.polyps.iter().find(|p| p.colony == pc).unwrap().foot;
        let (fx, fy) = (foot.0 as i64, foot.1 as i64);
        let mut spots: Vec<(i64, i64)> = (-16..=16).flat_map(|dx| (-16..=16).map(move |dy| (dx, dy))).collect();
        spots.sort_by_key(|&(dx, dy)| (dx * dx + dy * dy, dy, dx));
        // the frag whose cells come nearest the polyp's, stopping at the first within NEAR_CELLS
        let mut best: Option<(u32, f64, i64, i64)> = None;
        for (dx, dy) in spots {
            let (x, y) = (fx + dx, fy + dy);
            if x < 0 || y < 0 {
                continue;
            }
            let Some(id) = add_frag(w, sp, x as usize, y as usize) else { continue };
            let d = apart(w, id, pc);
            match best {
                Some((_, bd, _, _)) if bd <= d => w.apply(Command::RemoveCoral { id }).unwrap(),
                _ => {
                    if let Some((old, ..)) = best {
                        w.apply(Command::RemoveCoral { id: old }).unwrap();
                    }
                    best = Some((id, d, x, y));
                }
            }
            if d <= near {
                break;
            }
        }
        match best {
            Some((id, d, x, y)) => {
                println!(
                    "frag {id} beside the polyp of colony {pc} (foot {fx},{fy}) at {x},{y}, {d:.1} fine cells apart"
                );
                placed.push((id, Some(pc)));
            }
            None => println!("no frag within 16 fine cells of the polyp of colony {pc}"),
        }
    }
    let far_n = std::env::var("FAR_FRAGS").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
    let far_cells: f64 = std::env::var("FAR_CELLS").ok().and_then(|v| v.parse().ok()).unwrap_or(60.0);
    let feet: Vec<(f64, f64)> = w.animals.polyps.iter().map(|p| (p.foot.0 as f64, p.foot.1 as f64)).collect();
    let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
    let mut far = 0;
    'rows: for y in 0..fh {
        for x in (0..fw).step_by(7) {
            if far == far_n {
                break 'rows;
            }
            if feet.iter().any(|f| ((f.0 - x as f64).powi(2) + (f.1 - y as f64).powi(2)).sqrt() < far_cells) {
                continue;
            }
            if placed.iter().any(|&(id, _)| {
                w.corals
                    .colonies
                    .iter()
                    .any(|c| c.id == id && c.cells.iter().any(|k| (k.x as i64 - x as i64).abs() < 30))
            }) {
                continue;
            }
            if let Some(id) = add_frag(w, sp, x, y) {
                println!("frag {id} far from every polyp at {x},{y}");
                placed.push((id, None));
                far += 1;
            }
        }
    }
    placed
}

#[test]
#[ignore]
fn coral_probe() {
    let path = std::env::var("WORLD").expect("WORLD names a tank");
    let mut w = reef_core::save::load(std::path::Path::new(&path)).unwrap();
    let env = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    w.apply(Command::SetLampStrength { surface_par: env("LAMP", 1000.0) }).unwrap();
    if let Ok(v) = std::env::var("FEED") {
        let grams: f64 = v.parse().expect("FEED is grams a day");
        let times_s = if grams > 0.0 { vec![9 * 3600, 18 * 3600] } else { Vec::new() };
        w.apply(Command::SetFeeder { times_s, grams: grams / 2.0 }).unwrap();
    }
    // PO4_REACH=name:value sets one species' `po4_reach` for the run (calibration).
    if let Ok(v) = std::env::var("PO4_REACH") {
        let (name, value) = v.split_once(':').expect("PO4_REACH is species:value");
        let sp = w.corals.species.iter_mut().find(|s| s.name == name).expect("a species of the tank");
        sp.body.po4_reach = value.parse().expect("a number");
        println!("{name}: po4_reach {}", sp.body.po4_reach);
    }
    println!("feeder: {:?}", w.equip.feeder);
    let frags = place_frags(&mut w);
    let start = w.inventory();
    let days = env("DAYS", 7.0) as u64;
    for day in 0..=days {
        {
            let c = w.conc_pool();
            let m3 = w.volumes().pool_m3;
            let drift: f64 = w.reg.strains.iter().map(|s| s.pool_c).sum();
            println!(
                "day {day:2} water: particles {:.3e} mol C/m3 (N {:.3e}), drifting cells {:.3e} mol C/m3, dissolved organic C {:.3e} mol/m3, phosphate {:.3} umol/L, ammonia {:.3} umol/L, nitrate {:.3} umol/L",
                c[reef_core::fields::Field::PomC as usize],
                c[reef_core::fields::Field::PomN as usize],
                drift / m3,
                c[reef_core::fields::Field::DomLC as usize],
                1e3 * c[reef_core::fields::Field::Po4 as usize],
                1e3 * c[reef_core::fields::Field::Tan as usize],
                1e3 * c[reef_core::fields::Field::No3 as usize]
            );
        }
        for (s, sp) in w.corals.species.iter().enumerate() {
            let cols: Vec<_> = w.corals.colonies.iter().filter(|c| c.alive && c.species as usize == s).collect();
            let host: f64 = cols.iter().flat_map(|c| &c.cells).map(|c| c.host_c).sum();
            let sym: f64 = cols.iter().flat_map(|c| &c.cells).map(|c| c.sym_c).sum();
            let skel: f64 = cols.iter().map(|c| c.skeleton_mol).sum();
            let reserve: f64 = cols.iter().map(|c| c.reserve_c).sum();
            let mut stress: Vec<f64> = cols.iter().flat_map(|c| &c.cells).map(|c| c.stress as f64).collect();
            stress.sort_by(|a, b| a.total_cmp(b));
            let n = stress.len().max(1) as f64;
            let at =
                |q: f64| stress.get(((stress.len().saturating_sub(1)) as f64 * q) as usize).copied().unwrap_or(0.0);
            let bleaching = stress.iter().filter(|s| **s >= sp.body.bleach_at).count() as f64 / n;
            let cells: usize = cols.iter().map(|c| c.cells.len()).sum();
            let tips: usize = cols.iter().map(|c| c.tips.iter().filter(|t| t.live).count()).sum();
            let stalks: usize = cols.iter().map(|c| c.stalks.len()).sum();
            let lit: Vec<f32> =
                cols.iter().flat_map(|c| &c.cells).filter(|c| c.sym_c > 0.0).map(|c| c.pigment).collect();
            let pigment = lit.iter().sum::<f32>() / lit.len().max(1) as f32;
            println!(
                "day {day:2} {:24} alive {:2}  cells {:4}  live tips {:3}  stalks {:3}  pigment {:.3}  host {:.4e}  sym {:.4e}  sym/host {:.3}  reserve {:.3e}  skeleton {:.5e}  stress mean {:.3} p90 {:.3} max {:.3}  bleaching {:.1}%",
                sp.name,
                cols.len(),
                cells,
                tips,
                stalks,
                pigment,
                host,
                sym,
                if host > 0.0 { sym / host } else { 0.0 },
                reserve,
                skel,
                stress.iter().sum::<f64>() / n,
                at(0.9),
                at(1.0),
                100.0 * bleaching
            );
        }
        if std::env::var("NEAR_FRAGS").is_ok() {
            let by = |st: u8| w.animals.polyps.iter().filter(|p| p.stage == st && !p.adrift).count();
            let adrift = w.animals.polyps.iter().filter(|p| p.adrift).count();
            let in_reach = w
                .corals
                .colonies
                .iter()
                .enumerate()
                .filter(|(i, c)| c.alive && w.corals.is_anemone(c) && w.corals.reaches_another(*i))
                .count();
            let xs: Vec<u16> = w.animals.polyps.iter().filter(|p| !p.adrift).map(|p| p.foot.0).collect();
            println!(
                "day {day:2} polyps {} (piece {}, young {}, adult {}, adrift {adrift}), {in_reach} with a coral in reach, feet x {}..{} | drift {:.1e}",
                w.animals.polyps.len(),
                by(reef_core::animal::polyp::STAGE_PIECE),
                by(reef_core::animal::polyp::STAGE_YOUNG),
                by(reef_core::animal::polyp::STAGE_ADULT),
                xs.iter().min().copied().unwrap_or(0),
                xs.iter().max().copied().unwrap_or(0),
                w.drift_since(start)
            );
            let polyps = polyp_colonies(&w);
            for &(id, beside) in &frags {
                let Some(c) = w.corals.colonies.iter().find(|c| c.id == id) else {
                    println!("day {day:2} frag {id}: gone");
                    continue;
                };
                let host: f64 = c.cells.iter().map(|k| k.host_c).sum();
                let sym: f64 = c.cells.iter().map(|k| k.sym_c).sum();
                let stress = c.cells.iter().map(|k| k.stress as f64).sum::<f64>() / c.cells.len().max(1) as f64;
                let near = polyps.iter().map(|&p| apart(&w, id, p)).fold(f64::INFINITY, f64::min);
                println!(
                    "day {day:2} frag {id} ({}): alive {}  cells {}  host {:.4e}  sym {:.4e}  stress mean {:.3}  nearest polyp {near:.1} fine cells",
                    if beside.is_some() { "near" } else { "far" },
                    c.alive,
                    c.cells.len(),
                    host,
                    sym,
                    stress
                );
            }
        }
        if day < days {
            for _ in 0..8640 {
                w.step();
            }
        }
    }
}
