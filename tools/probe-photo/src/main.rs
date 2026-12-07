// A throwaway probe (2026-12-07): where the phototrophs sit on the rock and the bed, and the
// light their places get at noon. probe-photo <tank.reef>
use reef_core::config::STEPS_PER_DAY;
use reef_core::grid::CellKind;
use reef_core::light::LightField;
use reef_core::strain::Ability;
use reef_core::{World, save};
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut w: World = save::load(Path::new(&a[1])).unwrap();
    let noon = (0..STEPS_PER_DAY).step_by(60).map(|d| w.step + d).max_by(|x, y| {
        let s = |t: u64| w.lamp_at(t).iter().sum::<f64>();
        s(*x).partial_cmp(&s(*y)).unwrap()
    }).unwrap();
    let top = w.lamp_at(noon);
    w.relight(&top);
    let light = w.surface_light();
    let g = &w.grid;
    let photo = |slot: usize| -> f64 { w.reg.strains.iter().filter(|s| s.has(Ability::Photo)).map(|s| s.pore_c[slot]).sum() };
    let all = |slot: usize| -> f64 { w.reg.strains.iter().map(|s| s.pore_c[slot]).sum() };
    println!("grid {}x{}; strains {} of which photo {}", g.w, g.h, w.reg.strains.len(), w.reg.strains.iter().filter(|s| s.has(Ability::Photo)).count());
    // a map: one character per cell
    for y in 0..g.h {
        let mut row = String::new();
        for x in 0..g.w {
            row.push(match g.slot(x, y) {
                None => ' ',
                Some(s) => {
                    let p = photo(s);
                    let rock = g.kind(x, y) == CellKind::Rock;
                    if p > 1e-6 { if rock { '#' } else { '=' } } else if p > 1e-9 { '+' } else if LightField::par(&light[s]) > 1.0 { if rock { 'o' } else { '-' } } else { '.' }
                }
            });
        }
        println!("{row}");
    }
    // classes of rock cells by noon light
    let mut bins = vec![(0usize, 0.0f64, 0.0f64); 6];
    for y in 0..g.h { for x in 0..g.w {
        if g.kind(x, y) != CellKind::Rock { continue; }
        let Some(s) = g.slot(x, y) else { continue };
        let par = LightField::par(&light[s]);
        let b = if par <= 0.0 { 0 } else if par < 1.0 { 1 } else if par < 10.0 { 2 } else if par < 50.0 { 3 } else if par < 150.0 { 4 } else { 5 };
        bins[b].0 += 1; bins[b].1 += photo(s); bins[b].2 += all(s);
    } }
    // which rock cells have a phototroph as their densest strain, and among their three densest
    let (mut top, mut top3, mut n, mut tip_top, mut tip_n) = (0, 0, 0, 0, 0);
    for y in 0..g.h { for x in 0..g.w {
        if g.kind(x, y) != CellKind::Rock { continue; }
        let Some(s) = g.slot(x, y) else { continue };
        let mut v: Vec<(f64, bool)> = w.reg.strains.iter().map(|st| (st.pore_c[s], st.has(Ability::Photo))).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        n += 1;
        if v[0].1 { top += 1; }
        if v.iter().take(3).any(|e| e.1) { top3 += 1; }
        if LightField::par(&light[s]) > 150.0 { tip_n += 1; if v[0].1 { tip_top += 1; } }
    } }
    println!("rock cells {n}: densest strain is a phototroph in {top}, one of the three densest in {top3}; of the {tip_n} brightest cells in {tip_top}");
    for (i, name) in ["0", "<1", "1-10", "10-50", "50-150", ">150"].iter().enumerate() {
        println!("rock cells with noon PAR {name}: {} cells, photo C {:.3e} mol, all C {:.3e} mol", bins[i].0, bins[i].1, bins[i].2);
    }
}
