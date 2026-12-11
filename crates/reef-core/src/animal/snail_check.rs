//! On-demand checks of trochus behaviour on a loaded tank copy. No check saves the tank.
//!
//! WORLD=tank.reef IDS=13434,13435 STEPS=600 [EVERY=60] \
//!   cargo test -p reef-core --release --lib snail_trace -- --ignored --nocapture
//!
//! `snail_trace` runs the real `World::step`; `snail_by_rule` is a movement-only diagnostic.

use crate::animal::brain::*;
use crate::animal::rule::Rule;
use crate::animal::senses::{sense_forager, spot_of_animal};

#[test]
#[ignore]
fn snail_trace() {
    let path = std::env::var("WORLD").unwrap();
    let mut w = crate::save::load(std::path::Path::new(&path)).unwrap();
    let ids: Vec<u64> = std::env::var("IDS").unwrap().split(',').map(|s| s.parse().unwrap()).collect();
    let steps: usize = std::env::var("STEPS").ok().and_then(|s| s.parse().ok()).unwrap_or(600);
    let every: usize = std::env::var("EVERY").ok().and_then(|s| s.parse().ok()).unwrap_or(60);
    let start: Vec<(f32, f32)> = ids
        .iter()
        .map(|id| {
            let f = w.animals.foragers.iter().find(|f| f.a.id == *id).unwrap_or_else(|| panic!("snail {id} not found"));
            (f.a.x, f.a.y)
        })
        .collect();
    let mut blocked = vec![0usize; ids.len()];
    for k in 0..steps {
        if k < 20 || k % every == 0 {
            let cache = w.build_cache();
            for id in &ids {
                let Some(f) = w.animals.foragers.iter().find(|f| f.a.id == *id) else { continue };
                let def = &w.animals.defs[f.a.species as usize];
                let x = sense_forager(&w, &cache, def, f);
                let o = def.rule.expect("forager rule").decide(&x, &f.a.dials, &def.body, &mut f.state.clone());
                assert!(o.iter().all(|v| v.is_finite()), "snail {id}: non-finite rule output {o:?}");
                println!(
                    "#{id} k{k} ({:.1},{:.1}) {:?} surf{} face{} glass{} blk{} res{:.6e} | food{:.2} tU{:.2} tR{:.2} tD{:.2} tL{:.2} tF{:.2} tB{:.2} coral{:.0} | dx{:.2} dy{:.2} sp{:.2} eat{:.2} hold{:.2} cr{:.2} breed{:.2} | {:?}",
                    f.a.x, f.a.y, f.a.layer, f.a.on_surface as u8, f.a.on_face as u8, f.a.on_glass as u8, f.blocked as u8,
                    f.a.reserve, x[SIN_FOOD_HERE], x[SIN_TASTE_UP], x[SIN_TASTE_RIGHT], x[SIN_TASTE_DOWN], x[SIN_TASTE_LEFT],
                    x[SIN_TASTE_FRONT], x[SIN_TASTE_BACK], x[SIN_TOUCH_CORAL], o[SOUT_DIR_X], o[SOUT_DIR_Y], o[SOUT_SPEED],
                    o[SOUT_EAT], o[SOUT_HOLD], o[SOUT_CROSS], o[SOUT_BREED], spot_of_animal(&w, &f.a)
                );
            }
        }
        w.step();
        for (n, id) in ids.iter().enumerate() {
            if let Some(f) = w.animals.foragers.iter().find(|f| f.a.id == *id) {
                blocked[n] += f.blocked as usize;
            }
        }
    }
    for (n, id) in ids.iter().enumerate() {
        let f = w.animals.foragers.iter().find(|f| f.a.id == *id).unwrap_or_else(|| panic!("snail {id} died"));
        let distance = ((f.a.x - start[n].0).powi(2) + (f.a.y - start[n].1).powi(2)).sqrt();
        println!(
            "#{id}: from ({:.1},{:.1}) to ({:.1},{:.1}), distance {distance:.1} fine cells, {:?} glass{} face{}, blocked {} of {steps} steps, final reserve {:.6e} mol C",
            start[n].0, start[n].1, f.a.x, f.a.y, f.a.layer, f.a.on_glass as u8, f.a.on_face as u8, blocked[n], f.a.reserve
        );
    }
}

/// The same snails driven by their own trochus dials and state, taken out of the world and moved
/// by `move_forager`; the world steps without them.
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
        for (n, f) in mine.iter_mut().enumerate() {
            let def = w.animals.defs[f.a.species as usize].clone();
            let x = sense_forager(&w, &cache, &def, f);
            let out = Rule::Trochus.decide(&x, &f.a.dials, &def.body, &mut f.state);
            move_forager(&w, f, &out, crate::config::DT_S);
            blocked[n] += f.blocked as usize;
        }
        w.step();
    }
    for (n, f) in mine.iter().enumerate() {
        println!("#{} by the rule: from ({:.1},{:.1}) to ({:.1},{:.1}) {:?} glass{} face{}, blocked {} of {steps} steps",
            f.a.id, start[n].0, start[n].1, f.a.x, f.a.y, f.a.layer, f.a.on_glass as u8, f.a.on_face as u8, blocked[n]);
    }
}
