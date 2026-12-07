// place <in> <out> <species>:<naive|stockN> ...   — sets frags on lit, well-flushed rock
// A stock network is taken from the tank file, not from this program: carry the tank over with the
// program that holds the stocks to be compared (`reef migrate`) before setting `stockN` frags.
use reef_core::config::{Layer, STEPS_PER_DAY};
use reef_core::coral::place::check_place;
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
        let (fw, fh) = { let occ = &w.corals.occ[Layer::Rock as usize]; (occ.w, occ.h) };
        // the checks' place (`reef_core::coral::place::check_place`), the one the hatchery breeds for
        let ((x, y), flow) = check_place(&w, sp, &placed).expect("no place takes this frag");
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
