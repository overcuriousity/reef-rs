//! A probe, not a gate: for each living soft colony of a tank, its tissue against what its
//! stalks hold, and what `coral::soft::reshape` would do with it now (on copies).
//!
//! WORLD=path/to/world.reef cargo test -p reef-core --release --test xenia_why -- --ignored --nocapture
use reef_core::config::Layer;
use reef_core::coral::soft::{Reshaped, cell_c, reshape};

#[test]
#[ignore]
fn xenia_why() {
    let path = std::env::var("WORLD").expect("WORLD names a tank");
    let w = reef_core::save::load(std::path::Path::new(&path)).unwrap();
    for c in w.corals.colonies.iter().filter(|c| c.alive) {
        let sp = &w.corals.species[c.species as usize];
        let Some(so) = &sp.soft else { continue };
        let full = cell_c(c.depth_m, so);
        let per_cell: Vec<f64> = c.cells.iter().map(|x| x.host_c / full).collect();
        let at_cap = per_cell.iter().filter(|r| **r >= 1.0 + 2.0 * so.grow_margin - 1e-6).count();
        let xs = c.cells.iter().map(|x| x.x);
        let width = xs.clone().max().unwrap() - xs.min().unwrap() + 1;
        let (grid, behind, light) = match c.layer {
            Layer::Rock => (&w.grid, None, &w.light),
            Layer::Front => (&w.front, Some(&w.grid), &w.light_front),
        };
        let mut col = c.clone();
        let mut occ = w.corals.occ[c.layer as usize].clone();
        let out = reshape(&mut col, &mut occ, grid, behind, &w.cfg, light, sp, w.cfg.seed, w.step, 20_000);
        let what = match &out {
            Reshaped::Same => "Same".to_string(),
            Reshaped::Crowded => "Crowded".to_string(),
            Reshaped::Grew(cells, stalk) => format!("Grew {} cells (new stalk: {})", cells.len(), stalk.is_some()),
            Reshaped::Shrank(cells) => format!("Shrank {} cells", cells.len()),
        };
        println!(
            "colony {:3} cells {:3} stalks {:2} width {:2} fine cells, depth {:.3} m  tissue/(cells x full) {:.3}  cells at their cap {}/{}  reshape: {}  depth after {:.3}",
            c.id,
            c.cells.len(),
            c.stalks.len(),
            width,
            c.depth_m,
            c.tissue_c() / (full * c.cells.len() as f64),
            at_cap,
            c.cells.len(),
            what,
            col.depth_m
        );
    }
}
