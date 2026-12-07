// A throwaway probe for the corals' bodies (Plan B2's follow-up, 2026-12-06). Not a test.
// probe-frags site <water.reef> <species index>
//     the hatchery's frag place in its side world: flow and noon light on the frag's faces
// probe-frags run <tank.reef> <water.reef> <days> <lamp factor> <mode> [colony ids to print...]
//     the colonies of <tank.reef> alone in the held open water of <water.reef>
//     (`World::step_corals_only`), the lamp's strength multiplied by <lamp factor>.
//     mode: what every colony's polyps do
//       own       its own network
//       out       polyps fully out, pulsing as the naive network
//       still     polyps fully out, no pulsing
//       pulse     polyps fully out, pulsing fully
//       daypulse  polyps fully out, pulsing fully under the lamp and not at all in the dark
//       dayonly   as daypulse, and the polyps drawn in in the dark
// Known limit: the flow field is not refreshed in a corals-only step, so after a colony
// changes shape its new cells meet a stale current. Read results after a growth event with care.
use reef_core::config::{FINE, STEPS_PER_DAY};
use reef_core::coral::brain::{COUT_EXTEND, COUT_PULSE, NAIVE};
use reef_core::light::LightField;
use reef_core::net::Net;
use reef_core::{Event, World, save};
use std::path::Path;

fn noon_step(w: &World) -> u64 {
    (0..STEPS_PER_DAY).step_by(60).map(|d| w.step + d).max_by(|x, y| {
        let s = |t: u64| w.lamp_at(t).iter().sum::<f64>();
        s(*x).partial_cmp(&s(*y)).unwrap()
    }).unwrap()
}

fn face_par(w: &World, k: usize) -> (f64, f64) {
    let mut lit = w.clone();
    lit.relight(&lit.lamp_at(noon_step(w)));
    let par: Vec<f64> = lit.face_light(k).iter().map(|l| LightField::par(l)).filter(|p| *p > 0.0).collect();
    (par.iter().sum::<f64>() / par.len().max(1) as f64, par.iter().cloned().fold(0.0, f64::max))
}

fn flow_at(w: &World, k: usize) -> f64 {
    let c = &w.corals.colonies[k];
    let gw = w.grid.w;
    let speeds = w.speeds();
    let mut best = 0.0f32;
    for cell in &c.cells {
        let (ex, ey) = (cell.x as usize / FINE, cell.y as usize / FINE);
        for ny in ey.saturating_sub(1)..=(ey + 1).min(w.grid.h - 1) {
            for nx in ex.saturating_sub(1)..=(ex + 1).min(gw - 1) {
                best = best.max(speeds[0].speed[ny * gw + nx]);
            }
        }
    }
    best as f64
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut water = save::load(Path::new(&a[if a[1] == "site" { 2 } else { 3 }])).unwrap().held_water();
    // PROBE_N and PROBE_P multiply the held water's nitrogen (ammonia, nitrate) and phosphate
    let times = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0);
    for f in [reef_core::fields::Field::Tan, reef_core::fields::Field::No3] {
        water.conc[f as usize] *= times("PROBE_N");
    }
    water.conc[reef_core::fields::Field::Po4 as usize] *= times("PROBE_P");
    if a[1] == "site" {
        let sp: usize = a[3].parse().unwrap();
        let mut w = reef::hatch::side_world(1, &water);
        let (_, (x, y)) = reef::hatch::side_world::place(&mut w, sp, &reef_core::coral::brain::naive_net()).unwrap();
        let (mean, max) = face_par(&w, 0);
        println!("hatchery side world, species {sp}: frag at fine ({x},{y}), grid {}x{}; flow {:.3} m/s; noon PAR on its faces mean {mean:.0} max {max:.0}; surface lamp {:.0}",
            w.grid.w, w.grid.h, flow_at(&w, 0), w.lamp_at(noon_step(&w)).iter().sum::<f64>());
        return;
    }
    let mut w: World = save::load(Path::new(&a[2])).unwrap();
    // water of another file: held
    let days: u64 = a[4].parse().unwrap();
    let scale: f64 = a[5].parse().unwrap();
    let mode = a[6].as_str();
    let keep: Vec<u32> = a[7..].iter().map(|s| s.parse().unwrap()).collect();
    for ch in &mut w.equip.lamp.channels {
        ch.max_umol *= scale;
    }
    let top = w.lamp_at(w.step);
    w.relight(&top);
    let n = w.corals.colonies.len();
    for k in 0..n {
        let (mean, max) = face_par(&w, k);
        let c = &w.corals.colonies[k];
        println!("colony {} {} flow {:.3} noon PAR mean {mean:.0} max {max:.0}{}", c.id, w.corals.species[c.species as usize].name, flow_at(&w, k),
            if keep.is_empty() || keep.contains(&c.id) { "" } else { " (not printed)" });
    }
    let flat = |ext: f32, pulse: f32| {
        let mut l = NAIVE;
        l[COUT_EXTEND] = ext;
        l[COUT_PULSE] = pulse;
        Net::flat(l)
    };
    let mut grew = 0u32;
    println!("day id alive cells tissue_mmol sym/host reserve_mmol skel_mmol stress ext pulse | tank fixed burnt eaten mmol f/b");
    for d in 0..days {
        for s in 0..STEPS_PER_DAY {
            if mode != "own" && s % 60 == 0 {
                let lit = w.lamp_at(w.step).iter().sum::<f64>() > 50.0;
                let net = match mode {
                    "still" => flat(1.0, 0.0),
                    "pulse" => flat(1.0, 1.0),
                    "out" => flat(1.0, NAIVE[COUT_PULSE]),
                    "daypulse" => if lit { flat(1.0, 1.0) } else { flat(1.0, 0.0) },
                    "dayonly" => if lit { flat(1.0, 1.0) } else { flat(0.0, 0.0) },
                    _ => panic!("mode"),
                };
                for c in &mut w.corals.colonies {
                    c.net = net.clone();
                }
            }
            w.step_corals_only(&water);
        }
        for e in w.drain_events() {
            if let Event::CoralGrew { .. } = e {
                grew += 1;
            }
        }
        let every = if days > 60 { 20 } else if days > 12 { 5 } else { 1 };
        if (d + 1) % every == 0 || d == 0 {
            let t = w.corals.yesterday;
            for c in &w.corals.colonies {
                if !(keep.is_empty() || keep.contains(&c.id)) { continue; }
                let host: f64 = c.cells.iter().map(|x| x.host_c).sum();
                let sym: f64 = c.cells.iter().map(|x| x.sym_c).sum();
                let nn = c.cells.len().max(1) as f64;
                println!("{:3} {} {} {:3} {:.4} {:.3} {:.4} {:.3} {:.2} {:.2} {:.2} | {:.4} {:.4} {:.4} {:.2} grew {}", d + 1, c.id, c.alive, c.cells.len(), (host + sym) * 1e3, sym / host.max(1e-30), c.reserve_c * 1e3, c.skeleton_mol * 1e3,
                    c.cells.iter().map(|x| x.stress as f64).sum::<f64>() / nn, c.cells.iter().map(|x| x.ext as f64).sum::<f64>() / nn, c.cells.iter().map(|x| x.pulse as f64).sum::<f64>() / nn,
                    t.fixed_c * 1e3, t.burnt_c * 1e3, t.eaten_c * 1e3, t.fixed_c / t.burnt_c.max(1e-30), grew);
            }
        }
    }
}
