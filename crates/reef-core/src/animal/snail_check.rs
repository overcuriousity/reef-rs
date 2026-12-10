//! A check, not a gate: whether given snails of a tank get out of where they stand. Run on
//! demand (it is how the live snails were found stuck on 2026-12-10, `docs/tasks/
//! 2026-12-10-trochus-hatch.md`, and how a hatched stock is checked on the same places):
//!
//! WORLD=tank.reef IDS=13434,13435 STEPS=600 [STOCK=stock.bin STOCK_NET=0] [EVERY=60] \
//!   cargo test -p reef-core --release --lib snail_check -- --ignored --nocapture
//!
//! - `snail_trace`: the snails run their own brains (or, with `STOCK`, a fresh brain of that
//!   stock file's net `STOCK_NET`, as a snail bought with it); every `EVERY` steps a line of
//!   place, senses, the net's outputs and the trochus rule's outputs in the same place; at
//!   the end how far each moved and on how many steps it was blocked.
//! - `snail_by_rule`: the same snails driven by the trochus rule (`animal::seed::trochus_rule`)
//!   in place of their nets: the reference of what getting out looks like.
use crate::animal::forager::*;
use crate::animal::seed::trochus_rule;
use crate::animal::senses::{ScentMap, legacy_forager_senses, sense_forager, spot_of_animal};

#[test]
#[ignore]
fn snail_trace() {
    let path = std::env::var("WORLD").unwrap();
    let mut w = crate::save::load(std::path::Path::new(&path)).unwrap();
    let ids: Vec<u64> = std::env::var("IDS").unwrap().split(',').map(|s| s.parse().unwrap()).collect();
    let steps: usize = std::env::var("STEPS").ok().and_then(|s| s.parse().ok()).unwrap_or(600);
    if let Ok(stock) = std::env::var("STOCK") {
        let k: u32 = std::env::var("STOCK_NET").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        let nets = read_forager_stock("trochus", &std::fs::read(&stock).unwrap()).unwrap();
        let net = nets.get(k as usize).expect("STOCK_NET within the stock").clone();
        for f in w.animals.foragers.iter_mut().filter(|f| ids.contains(&f.a.id)) {
            f.brain = ForagerBrain::new(net.clone(), Some(k));
        }
        println!("brains: net {k} of {stock}");
    }
    let every: usize = std::env::var("EVERY").ok().and_then(|s| s.parse().ok()).unwrap_or(60);
    let mut moved = vec![0f64; ids.len()];
    let mut blocked = vec![0usize; ids.len()];
    let mut last: Vec<(f32, f32)> = vec![(0.0, 0.0); ids.len()];
    for k in 0..steps {
        let cache = w.build_cache();
        let scent = ScentMap::build(&w.animals, &w);
        let mut lines = Vec::new();
        for (n, id) in ids.iter().enumerate() {
            let Some(f) = w.animals.foragers.iter().find(|f| f.a.id == *id) else { continue };
            let def = &w.animals.defs[f.a.species as usize];
            let shared = sense_forager(&w, &cache, &scent, def, f);
            let x = legacy_forager_senses(&shared, f);
            let o = f.brain.clone().think(&x);
            let r = trochus_rule(&x);
            if k > 0 {
                moved[n] += (((f.a.x - last[n].0).powi(2) + (f.a.y - last[n].1).powi(2)) as f64).sqrt();
            }
            last[n] = (f.a.x, f.a.y);
            blocked[n] += f.blocked as usize;
            if k < 20 || k % every == 0 {
                lines.push(format!(
                    "#{id} k{k} ({:.1},{:.1}) {:?} surf{} face{} glass{} blk{} res{:.2} | food{:.2} tU{:.2} tR{:.2} tD{:.2} tL{:.2} tF{:.2} tB{:.2} coral{:.0} | net dx{:.2} dy{:.2} sp{:.2} eat{:.2} hold{:.2} cr{:.2} | rule dx{:.2} dy{:.2} sp{:.2} hold{:.2} cr{:.2} | {:?}",
                    f.a.x, f.a.y, f.a.layer, f.a.on_surface as u8, f.a.on_face as u8, f.on_glass as u8, f.blocked as u8,
                    x[FIN_RESERVE], x[FIN_FOOD_HERE], x[FIN_TASTE_UP], x[FIN_TASTE_RIGHT], x[FIN_TASTE_DOWN], x[FIN_TASTE_LEFT], x[FIN_TASTE_FRONT], x[FIN_TASTE_BACK], x[FIN_TOUCH_CORAL],
                    o[FOUT_DIR_X], o[FOUT_DIR_Y], o[FOUT_SPEED], o[FOUT_EAT], o[FOUT_HOLD], o[FOUT_CROSS],
                    r[FOUT_DIR_X], r[FOUT_DIR_Y], r[FOUT_SPEED], r[FOUT_HOLD], r[FOUT_CROSS],
                    spot_of_animal(&w, &f.a)
                ));
            }
        }
        for l in lines { println!("{l}"); }
        w.step();
    }
    for (n, id) in ids.iter().enumerate() {
        println!("#{id}: moved {:.1} fine cells in {steps} steps, blocked {} steps", moved[n], blocked[n]);
    }
}

/// The same snails driven by the trochus rule in place of their nets (taken out of the world
/// and moved by `move_forager`; the world steps without them).
#[test]
#[ignore]
fn snail_by_rule() {
    use crate::animal::crawl::move_forager;
    let path = std::env::var("WORLD").unwrap();
    let mut w = crate::save::load(std::path::Path::new(&path)).unwrap();
    let ids: Vec<u64> = std::env::var("IDS").unwrap().split(',').map(|s| s.parse().unwrap()).collect();
    let steps: usize = std::env::var("STEPS").ok().and_then(|s| s.parse().ok()).unwrap_or(600);
    let mut mine: Vec<crate::animal::Forager> = Vec::new();
    w.animals.foragers.retain(|f| if ids.contains(&f.a.id) { mine.push(f.clone()); false } else { true });
    let start: Vec<(f32, f32)> = mine.iter().map(|f| (f.a.x, f.a.y)).collect();
    let mut blocked = vec![0usize; mine.len()];
    for _ in 0..steps {
        let cache = w.build_cache();
        let scent = ScentMap::build(&w.animals, &w);
        for (n, f) in mine.iter_mut().enumerate() {
            let def = w.animals.defs[f.a.species as usize].clone();
            let shared = sense_forager(&w, &cache, &scent, &def, f);
            let x = legacy_forager_senses(&shared, f);
            let out = to_outputs(&trochus_rule(&x));
            move_forager(&w, f, &out, crate::config::DT_S);
            blocked[n] += f.blocked as usize;
        }
        w.step();
    }
    for (n, f) in mine.iter().enumerate() {
        println!("#{} by the rule: from ({:.1},{:.1}) to ({:.1},{:.1}) {:?} glass{} face{}, blocked {} of {steps} steps",
            f.a.id, start[n].0, start[n].1, f.a.x, f.a.y, f.a.layer, f.on_glass as u8, f.a.on_face as u8, blocked[n]);
    }
}
