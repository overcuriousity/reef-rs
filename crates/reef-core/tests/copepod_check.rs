//! The multi-day side-world check of stage 3's first patch (`CLAUDE.md`, stage 3 exception; plan
//! `2026-12-07-stage3-patch1-framework-and-copepods.md`, Task 14 step 3, with the copepods of
//! `2026-12-08-stage3-swarm-rules-design.md`): the reference tank with a Pocillopora, once with
//! the copepods its rock brought and once without them, side by side for 30 tank days. Both are
//! fed the same meal at noon every day (`daily_meal_g`; first run of 2026-12-08 was unfed).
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

/// The day's meal both tanks get, g: the program's feeder rule (`serve::maintenance::
/// suggested_feed_g`) applied once to the tank with copepods at the start: the corals'
/// `feed_share_per_day` of their tissue carbon plus each animal species' `feed_share` of its
/// animals' carbon, as food of `food_c`, at most `feed_g_per_100l_day` for the tank's litres.
/// Held for all 30 days and given to both tanks, so they differ only by the copepods.
fn daily_meal_g(w: &World) -> f64 {
    let p = &w.params.equipment;
    let tissue: f64 = w.corals.colonies.iter().filter(|c| c.alive).map(|c| c.tissue_c()).sum();
    let mut c = p.feed_share_per_day * tissue;
    for (k, def) in w.animals.defs.iter().enumerate() {
        let of: f64 = w.animals.list.iter().filter(|a| usize::from(a.species) == k).map(|a| a.carbon()).sum::<f64>()
            + w.animals.pools.iter().filter(|p| usize::from(p.species) == k).map(|p| p.carbon()).sum::<f64>();
        c += def.body.feed_share * of;
    }
    (c / p.food_c).min(p.feed_g_per_100l_day * w.cfg.gross_litres() / 100.0)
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
    let mut with = tank();
    assert!(with.animals.heads_of(0) > 0.0, "the rock brought copepods");
    let grams = daily_meal_g(&with);
    println!("both tanks fed {grams:.4} g at noon every day");
    with.equip.feeder = reef_core::equipment::Feeder { times_s: vec![12 * 3600], grams };
    let mut without = with.clone();
    without.animals.list.clear();
    without.animals.pools.clear();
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
    assert!(w.animals.heads_of(0) >= 1.0, "copepods still live after 30 days");
    assert!(af_w > 0.5 * af_b, "films are not eaten bare");
}
