//! The multi-day side-world check of stage 3's first patch (`CLAUDE.md`, stage 3 exception; plan
//! `2026-12-07-stage3-patch1-framework-and-copepods.md`, Task 14 step 3, with the copepods of
//! `2026-12-08-stage3-swarm-rules-design.md`): the reference tank with a Pocillopora, once with
//! the copepods its rock brought and once without them, side by side for 30 tank days, unfed.
//! It prints a line a day for each; the findings go into `docs/gates-stage3.md`.
//!
//! On demand only, once per completed patch, in release:
//!
//! ```text
//! cargo test -p reef-core --release --test copepod_check -- --ignored --nocapture
//! ```

use reef_core::config::Layer;
use reef_core::strain::Ability;
use reef_core::{Params, World, WorldConfig};

const STEPS_PER_DAY: u64 = 8640;
const DAYS: u64 = 30;

/// The reference tank with one naive Pocillopora frag at the checks' place.
fn tank() -> World {
    let mut w = World::create(WorldConfig::reference(7), Params::default_params(), 1_765_000_000).unwrap();
    let sp = w.corals.species.iter().position(|s| s.name == "pocillopora_damicornis").unwrap();
    let ((x, y), _) = reef_core::coral::place::check_place(&w, sp, &[]).expect("a place for the frag");
    w.add_shop_frag_with(sp, 0, reef_core::coral::brain::naive_net(), Layer::Rock, x, y).unwrap();
    w
}

/// Carbon of the grazing strains and of all strains, in the open water and in pores and films, mol C.
fn microbes(w: &World) -> (f64, f64, f64, f64) {
    let (mut gp, mut gf, mut ap, mut af) = (0.0, 0.0, 0.0, 0.0);
    for s in &w.reg.strains {
        let film: f64 = s.pore_c.iter().sum();
        ap += s.pool_c;
        af += film;
        if s.has(Ability::Graze) {
            gp += s.pool_c;
            gf += film;
        }
    }
    (gp, gf, ap, af)
}

fn line(name: &str, day: u64, w: &World, drift: f64) -> String {
    let a = &w.animals;
    let real = a.list.len() as u64 * a.represented(0);
    let y = &a.yesterday;
    let (gp, gf, ap, af) = microbes(w);
    let coral = &w.corals.colonies[0];
    format!(
        "{name} day {day:2}: copepods {} ({real} real), yesterday born {} died {} caught {} exported {} ate {:.3e} mol C | grazers water {gp:.3e} films {gf:.3e} | all strains water {ap:.3e} films {af:.3e} | coral alive {} tissue {:.3e} caught c {:.3e} | drift {drift:.1e}",
        a.list.len(),
        y.born,
        y.died,
        y.caught,
        y.exported,
        y.eaten_c,
        coral.alive,
        coral.tissue_c(),
        y.caught_c,
    )
}

fn run(name: &'static str, mut w: World, threads: usize) -> (World, f64, u64) {
    rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
        let start = w.inventory();
        let mut worst: f64 = 0.0;
        let mut caught = 0;
        for day in 1..=DAYS {
            for _ in 0..STEPS_PER_DAY {
                w.step();
            }
            worst = worst.max(w.drift_since(start));
            let l = line(name, day, &w, worst);
            println!("{l}");
            caught += w.animals.yesterday.caught;
        }
        w.check_finite().unwrap();
        (w, worst, caught)
    })
}

#[test]
#[ignore]
fn copepods_thirty_days() {
    let with = tank();
    assert!(!with.animals.list.is_empty(), "the rock brought copepods");
    let mut without = with.clone();
    without.animals.list.clear();
    let ((w, drift, caught), (b, drift_b, _)) = rayon::join(|| run("with", with, 4), || run("without", without, 4));
    let (gp_w, gf_w, _, af_w) = microbes(&w);
    let (gp_b, gf_b, _, af_b) = microbes(&b);
    println!(
        "end: grazers in water {gp_w:.3e} with copepods, {gp_b:.3e} without; in films {gf_w:.3e} against {gf_b:.3e}"
    );
    println!("end: all film carbon {af_w:.3e} with copepods, {af_b:.3e} without");
    println!(
        "end: largest drift {drift:.1e} with copepods, {drift_b:.1e} without; real copepods caught by the coral {caught}"
    );
    assert!(drift < 1e-9 && drift_b < 1e-9, "the books close");
    assert!(caught > 0, "Pocillopora caught copepods");
    assert!(!w.animals.list.is_empty(), "copepods still live after 30 days");
    assert!(af_w > 0.5 * af_b, "films are not eaten bare");
}
