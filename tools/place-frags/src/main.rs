// place <in> <out> <species>:<naive|stockN> ...   — sets frags on lit, well-flushed rock
use reef_core::config::{FINE, Layer, STEPS_PER_DAY};
use reef_core::light::LightField;
use reef_core::{World, save};
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut w: World = save::load(Path::new(&a[1])).unwrap();
    // the light at the brightest step of the coming day, on a copy
    let noon = (0..STEPS_PER_DAY).step_by(60).map(|d| w.step + d).max_by(|x, y| {
        let s = |t: u64| w.lamp_at(t).iter().sum::<f64>();
        s(*x).partial_cmp(&s(*y)).unwrap()
    }).unwrap();
    let mut placed: Vec<(usize, usize)> = Vec::new();
    for spec in &a[3..] {
        let (sp, brain) = spec.split_once(':').unwrap();
        let sp: usize = sp.parse().unwrap();
        let net = if brain == "naive" { reef_core::coral::brain::naive_net() } else {
            w.corals.species[sp].stock[brain.trim_start_matches("stock").parse::<usize>().unwrap()].clone()
        };
        let occ = &w.corals.occ[Layer::Rock as usize];
        let (fw, fh) = (occ.w, occ.h);
        let gw = w.grid.w;
        let gh = fh / FINE;
        let speeds = w.speeds();
        let flow_at = |x: usize, y: usize| {
            let (ex, ey) = (x / FINE, y / FINE);
            let mut best = 0.0f32;
            for ny in ey.saturating_sub(1)..=(ey + 1).min(gh - 1) {
                for nx in ex.saturating_sub(1)..=(ex + 1).min(gw - 1) {
                    best = best.max(speeds[Layer::Rock as usize].speed[ny * gw + nx]);
                }
            }
            best
        };
        let mut sites: Vec<(usize, usize, f32)> = (0..fw * fh).map(|i| (i % fw, i / fw))
            .filter(|(x, y)| placed.iter().all(|(px, py)| (*px as i64 - *x as i64).abs() + (*py as i64 - *y as i64).abs() >= 16))
            .filter(|(x, y)| w.corals.can_place_shop([&w.grid, &w.front], sp, Layer::Rock, *x, *y, &w.params).is_ok())
            .map(|(x, y)| (x, y, flow_at(x, y))).collect();
        let fast: Vec<_> = sites.iter().filter(|s| s.2 >= 0.15).cloned().collect();
        if !fast.is_empty() { sites = fast; }
        // the highest of them; among equals the fastest water
        sites.sort_by(|p, q| p.1.cmp(&q.1).then(q.2.partial_cmp(&p.2).unwrap()));
        let (x, y, flow) = sites[0];
        let id = w.add_shop_frag_with(sp, 0, net, Layer::Rock, x, y).unwrap();
        placed.push((x, y));
        let mut lit = w.clone();
        lit.relight(&lit.lamp_at(noon));
        let k = lit.corals.colonies.len() - 1;
        let par: Vec<f64> = lit.face_light(k).iter().map(|l| LightField::par(l)).collect();
        let mean = par.iter().sum::<f64>() / par.len() as f64;
        let max = par.iter().cloned().fold(0.0, f64::max);
        println!("colony {id}: {} {brain} at fine ({x},{y}) of {fw}x{fh}; flow {flow:.3} m/s; noon PAR on its faces mean {mean:.0} max {max:.0}", w.corals.species[sp].name);
    }
    save::save(&w, Path::new(&a[2])).unwrap();
}
