//! The coral hatchery: starter networks for a species, found offline by selection with
//! mutation in side worlds. No gradients, no model of its own: the frag lives in the real
//! small tank, stepped with the corals alone in held water.

pub mod select;
pub mod side_world;

use std::io::Write;
use std::path::Path;

use rayon::prelude::*;
use reef_core::World;
use reef_core::coral::species::{BodyPlan, built_in, read_stock, write_stock};
use reef_core::net::Net;

pub use side_world::{Behaviour, Lived, Settings, Site, Tank, evaluate, side_world};

/// A stock has left a seeded behaviour when it differs from the seeded network's by more
/// than this share of the seeded network's own value (a stalk's patches below the crown do
/// not pulse, so a mean over the patches does not reach 1).
pub const LEFT_BEYOND: f64 = 0.25;

/// What one generation came to: the best and the median score (`side_world::score`: mol C of
/// tissue, reserve and skeleton laid down), how many frags were alive at the end, the skeleton
/// the best frag laid down (mol CaCO3), what it did over its last day, and the stock a run
/// ending with this generation gives (its best networks, best first).
#[derive(Clone, Debug, PartialEq)]
pub struct Generation {
    pub generation: u32,
    pub best: f64,
    pub median: f64,
    pub alive: usize,
    pub skeleton_gained: f64,
    pub behaviour: Behaviour,
    /// How often the crab bit the best frag.
    pub nips: u32,
    pub stock: Vec<Net>,
}

/// The side world of these settings: the smallest tank in the held water, with the tank's
/// lamp and parameters if the settings name a tank.
pub fn base_world(s: &Settings) -> World {
    side_world::side_world_of(s.seed, &s.water, s.tank.as_ref())
}

/// The seeded network of species `species` of `world` (spec section 7): polyps out at all
/// hours; pulsing at all hours if it is a soft coral, which pulses.
pub fn seeded_for(world: &World, species: usize) -> Net {
    reef_core::coral::brain::seeded_net(world.corals.species[species].soft.is_some())
}

/// Why these settings cannot run, if they cannot. `species` are the names the side world
/// knows.
fn check(s: &Settings, species: &[String]) -> Result<usize, String> {
    let Some(index) = species.iter().position(|name| *name == s.species) else {
        return Err(format!("there is no coral species {:?} (known: {})", s.species, species.join(", ")));
    };
    // an anemone has no network to hatch: its polyps' dials evolve in the tank
    if built_in().iter().any(|d| d.name == s.species && d.plan == BodyPlan::Anemone) {
        return Err(format!("{} is an anemone: its polyps' dials evolve in the tank; it has no hatchery", s.species));
    }
    if s.population == 0 {
        return Err("--population must be at least 1".into());
    }
    if s.generations == 0 {
        return Err("--generations must be at least 1".into());
    }
    if s.threads == 0 {
        return Err("--threads must be at least 1".into());
    }
    if s.frag_steps() == 0 {
        return Err("a frag must live at least one step (--days must be at least 1)".into());
    }
    Ok(index)
}

/// Runs the hatchery; calls `report` after every generation. Returns the best `s.stock`
/// networks of the last generation, best first.
pub fn run(s: &Settings, report: &mut dyn FnMut(&Generation)) -> Result<Vec<Net>, String> {
    check(s, &built_in().into_iter().map(|d| d.name).collect::<Vec<_>>())?;
    run_from(&base_world(s), s, report)
}

/// As `run`, in copies of the side world `base`.
pub fn run_from(base: &World, s: &Settings, report: &mut dyn FnMut(&Generation)) -> Result<Vec<Net>, String> {
    let species = check(s, &base.corals.species.iter().map(|d| d.name.clone()).collect::<Vec<_>>())?;
    let at = side_world::site_for(base, species, s.tank.as_ref())?.at;
    side_world::place_at(&mut base.clone(), species, &reef_core::coral::brain::naive_net(), at)?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(s.threads)
        .build()
        .map_err(|e| format!("cannot start worker threads: {e}"))?;
    let steps = s.frag_steps();
    let keep = s.keep.clamp(1, s.population.max(1));
    let (done, mut nets) = match &s.resume {
        None => (0, select::first_generation(s.population, s.seed, &base.params, &seeded_for(base, species))),
        Some((done, best)) => {
            if best.len() < keep || *done == 0 || *done >= s.generations {
                return Err(format!(
                    "cannot take the run up after generation {done} of {} with {} networks ({keep} are kept)",
                    s.generations,
                    best.len()
                ));
            }
            (*done, select::from_kept(&best[..keep], s.population, s.seed, *done as u64, &base.params))
        }
    };
    for generation in done + 1..=s.generations {
        // every frag in its own copy of the side world; the order of the results is the
        // order of the networks, whatever thread ran which
        let lived: Vec<Lived> =
            pool.install(|| nets.par_iter().map(|net| evaluate(base, species, net, steps, s, at)).collect());
        let fitness: Vec<f64> = lived.iter().map(|l| l.score).collect();
        let order = select::ranking(&fitness);
        let ranked: Vec<f64> = order.iter().map(|i| if fitness[*i].is_finite() { fitness[*i] } else { 0.0 }).collect();
        let n = ranked.len();
        let stock: Vec<Net> = order.iter().take(s.stock.max(1)).map(|i| nets[*i].clone()).collect();
        report(&Generation {
            generation,
            best: ranked[0],
            median: 0.5 * (ranked[(n - 1) / 2] + ranked[n / 2]),
            alive: ranked.iter().filter(|f| **f > 0.0).count(),
            skeleton_gained: lived[order[0]].skeleton_gained,
            behaviour: lived[order[0]].did,
            nips: lived[order[0]].nips,
            stock: stock.clone(),
        });
        if generation == s.generations {
            return Ok(stock);
        }
        nets = select::next_generation(&nets, &fitness, s.keep, s.seed, generation as u64, &base.params);
    }
    unreachable!("the last generation returns")
}

/// Runs the hatchery and writes `out/stock.bin` (the stock, as the species' folder takes
/// it) and `out/hatch-log.jsonl` (a first line with every setting and the program's
/// version, then one line per generation). `water_from` says in words where the held water
/// comes from. The settings line names the frag's place and, with a tank, the tank's place
/// it stands for; every generation's line holds the skeleton its best frag laid down
/// (`skeleton_gained`, mol CaCO3) and what it did (`Behaviour`); the
/// last line compares the seeded network's behaviour in this side world with the stock's
/// best and says for each of the four numbers whether the stock kept it (`LEFT_BEYOND`).
/// The stock is read back before it counts as written. Returns the stock.
/// After every generation `out/stock-so-far.bin` holds the stock a run ending there would
/// give, so a run that is killed (the hatchery cannot resume) leaves what it had reached.
pub fn hatch(
    s: &Settings,
    water_from: &str,
    out: &Path,
    report: &mut dyn FnMut(&Generation),
) -> Result<Vec<Net>, String> {
    check(s, &built_in().into_iter().map(|d| d.name).collect::<Vec<_>>())?;
    let at = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    std::fs::create_dir_all(out).map_err(|e| at(out, e))?;
    let log_path = out.join("hatch-log.jsonl");
    let base = base_world(s);
    let species = check(s, &base.corals.species.iter().map(|d| d.name.clone()).collect::<Vec<_>>())?;
    let site = side_world::site_for(&base, species, s.tank.as_ref())?;
    if s.resume.is_some() {
        // the stopped run's verdict, if it wrote one, is not the whole run's
        let text = std::fs::read_to_string(&log_path).map_err(|e| at(&log_path, e))?;
        let kept: String = text.lines().filter(|l| !l.contains("\"seeded\"")).map(|l| format!("{l}\n")).collect();
        write_whole(&log_path, kept.as_bytes()).map_err(|e| at(&log_path, e))?;
    }
    // a run taken up again goes on in its log, which then reads as if it had never stopped
    let mut log = if s.resume.is_some() {
        std::fs::OpenOptions::new().append(true).open(&log_path).map_err(|e| at(&log_path, e))?
    } else {
        std::fs::File::create(&log_path).map_err(|e| at(&log_path, e))?
    };
    let settings = serde_json::json!({
        "species": s.species,
        "generations": s.generations,
        "population": s.population,
        "days": s.days,
        "steps": s.frag_steps(),
        "seed": s.seed,
        "keep": s.keep,
        "stock": s.stock,
        "crab": s.crab,
        "water": water_from,
        "conc": s.water.conc.to_vec(),
        "drift_c": s.water.drift_c,
        "temp_c": s.water.temp_c,
        "pom_c_course": s.course.as_ref().map(|c| c.pom.iter().map(|p| p[0]).collect::<Vec<_>>()),
        "drift_course": s.course.as_ref().map(|c| c.drift.clone()),
        "prey_course": s.course.as_ref().map(|c| c.prey.clone()),
        "tank_flow_m_s": s.tank.as_ref().map(|t| t.flow_m_s),
        "tank_noon_par": s.tank.as_ref().map(|t| t.noon_par),
        "tank_place": s.tank.as_ref().map(|t| [t.at.0, t.at.1]),
        "place": [site.at.0, site.at.1],
        "flow_m_s": site.flow_m_s,
        "noon_par": site.noon_par,
        "lamp_scale": s.tank.as_ref().map(|t| base.equip.lamp.channels.first().map_or(1.0, |c| c.max_umol)
            / t.equip.lamp.channels.first().map_or(1.0, |c| c.max_umol)),
        "version": env!("CARGO_PKG_VERSION"),
    });
    if s.resume.is_none() {
        writeln!(log, "{settings}").map_err(|e| at(&log_path, e))?;
    }
    let mut failed = None;
    let mut last = Behaviour::default();
    let nets = run_from(&base, s, &mut |g| {
        last = g.behaviour;
        let mut line = serde_json::json!({
            "generation": g.generation, "best": g.best, "median": g.median, "alive": g.alive,
            "skeleton_gained": g.skeleton_gained, "nips": g.nips,
        });
        for (name, value) in Behaviour::NAMES.iter().zip(g.behaviour.values()) {
            line[*name] = serde_json::json!(value);
        }
        if let Err(e) = writeln!(log, "{line}").and_then(|_| log.flush()) {
            failed.get_or_insert(e);
        }
        if let Err(e) = write_whole(&out.join("stock-so-far.bin"), &write_stock(&g.stock)) {
            failed.get_or_insert(e);
        }
        report(g);
    })?;
    if let Some(e) = failed {
        return Err(at(&log_path, e));
    }
    // whether the stock kept the seeded behaviour: the seeded network, alone, as every frag
    let seeded = evaluate(&base, species, &seeded_for(&base, species), s.frag_steps(), s, site.at);
    let verdict = verdict(&seeded.did, &last);
    let line = serde_json::json!({
        "seeded": behaviour_json(&seeded.did), "seeded_score": seeded.score,
        "seeded_skeleton_gained": seeded.skeleton_gained, "stock": behaviour_json(&last),
        "kept": Behaviour::NAMES.iter().zip(&verdict).map(|(n, k)| (n.to_string(), serde_json::json!(*k))).collect::<serde_json::Map<_, _>>(),
        "left_beyond": LEFT_BEYOND,
    });
    writeln!(log, "{line}").and_then(|_| log.flush()).map_err(|e| at(&log_path, e))?;
    // never a stock file this program could not read back
    let bytes = write_stock(&nets);
    if read_stock(&s.species, &bytes)? != nets {
        return Err(format!("{}: the stock does not read back as it was written", s.species));
    }
    let stock_path = out.join("stock.bin");
    std::fs::write(&stock_path, &bytes).map_err(|e| at(&stock_path, e))?;
    let back = std::fs::read(&stock_path).map_err(|e| at(&stock_path, e))?;
    if read_stock(&s.species, &back)? != nets {
        return Err(format!("{}: the file does not read back as the stock written", stock_path.display()));
    }
    Ok(nets)
}

fn behaviour_json(b: &Behaviour) -> serde_json::Value {
    Behaviour::NAMES
        .iter()
        .zip(b.values())
        .map(|(n, v)| (n.to_string(), serde_json::json!(v)))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

/// For each of a behaviour's four numbers, whether the stock's is within the share
/// `LEFT_BEYOND` of the seeded network's.
pub fn verdict(seeded: &Behaviour, stock: &Behaviour) -> [bool; 4] {
    let (a, b) = (seeded.values(), stock.values());
    std::array::from_fn(|i| (a[i] - b[i]).abs() <= LEFT_BEYOND * a[i].abs() + 1e-9)
}

/// Where a run that wrote to `out` stopped: the generations its log holds and the stock it
/// had reached (`stock-so-far.bin`), to go on from (`Settings::resume`). The log's settings
/// must be those of `s`, apart from the number of generations and the threads.
pub fn stopped_at(s: &Settings, out: &Path) -> Result<(u32, Vec<Net>), String> {
    let log_path = out.join("hatch-log.jsonl");
    let text = std::fs::read_to_string(&log_path).map_err(|e| format!("{}: {e}", log_path.display()))?;
    let rows: Vec<serde_json::Value> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let first = rows.first().ok_or_else(|| format!("{}: no settings line", log_path.display()))?;
    let ours = serde_json::json!({
        "species": s.species, "population": s.population, "steps": s.frag_steps(), "seed": s.seed,
        "keep": s.keep, "stock": s.stock, "crab": s.crab,
        "conc": s.water.conc.to_vec(), "drift_c": s.water.drift_c, "temp_c": s.water.temp_c,
        "pom_c_course": s.course.as_ref().map(|c| c.pom.iter().map(|p| p[0]).collect::<Vec<_>>()),
        "drift_course": s.course.as_ref().map(|c| c.drift.clone()),
        "prey_course": s.course.as_ref().map(|c| c.prey.clone()),
        "tank_flow_m_s": s.tank.as_ref().map(|t| t.flow_m_s),
        "tank_noon_par": s.tank.as_ref().map(|t| t.noon_par),
    });
    for (key, value) in ours.as_object().expect("an object") {
        if !same_setting(&first[key], value) {
            return Err(format!("{}: the run there had another {key}", log_path.display()));
        }
    }
    let done = rows.iter().filter_map(|r| r["generation"].as_u64()).max().unwrap_or(0) as u32;
    let stock_path = out.join("stock-so-far.bin");
    let bytes = std::fs::read(&stock_path).map_err(|e| format!("{}: {e}", stock_path.display()))?;
    Ok((done, read_stock(&s.species, &bytes)?))
}

/// Whether a setting read back from a log is the one given: numbers to 12 figures (a number
/// read back from text may differ in its last digit).
fn same_setting(a: &serde_json::Value, b: &serde_json::Value) -> bool {
    match (a, b) {
        (serde_json::Value::Array(x), serde_json::Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_setting(p, q))
        }
        _ => match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => (x - y).abs() <= 1e-12 * x.abs().max(y.abs()),
            _ => a == b,
        },
    }
}

/// Writes a file through a temporary one beside it, so a kill leaves the old or the new.
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::side_world::tests::base;
    use super::*;
    use reef_core::coral::species::{read_stock, write_stock};

    fn run_on(threads: usize) -> (Vec<Net>, Vec<Generation>) {
        let (world, mut s) = base();
        s.threads = threads;
        let mut log = Vec::new();
        let nets = run_from(&world, &s, &mut |g| log.push(g.clone())).unwrap();
        (nets, log)
    }

    #[test]
    fn a_run_repeats_on_any_thread_count() {
        let (one, log) = run_on(1);
        let (three, log3) = run_on(3);
        assert_eq!(one, three);
        assert_eq!(log, log3);
        assert_eq!(one.len(), 2, "the stock asked for");
        assert_eq!(log.iter().map(|g| g.generation).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn a_run_taken_up_again_ends_as_one_that_never_stopped() {
        let dir = std::env::temp_dir().join(format!("reef-hatch-resume-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (_, mut s) = base();
        s.threads = 2;
        s.generations = 3;
        let whole = hatch(&s, "w", &dir.join("whole"), &mut |_| {}).unwrap();
        // the same run stopped after its first generation
        let part = dir.join("part");
        s.generations = 1;
        hatch(&s, "w", &part, &mut |_| {}).unwrap();
        std::fs::remove_file(part.join("stock.bin")).unwrap();
        s.generations = 3;
        s.resume = Some(stopped_at(&s, &part).unwrap());
        assert_eq!(s.resume.as_ref().unwrap().0, 1);
        let mut seen = Vec::new();
        let again = hatch(&s, "w", &part, &mut |g| seen.push(g.generation)).unwrap();
        assert_eq!(again, whole);
        assert_eq!(seen, [2, 3]);
        let log = |d: &Path| std::fs::read_to_string(d.join("hatch-log.jsonl")).unwrap();
        assert_eq!(
            log(&part).lines().skip(1).collect::<Vec<_>>(),
            log(&dir.join("whole")).lines().skip(1).collect::<Vec<_>>()
        );
        // another seed is another run
        s.seed += 1;
        assert!(stopped_at(&s, &part).unwrap_err().contains("another seed"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_best_never_gets_worse() {
        let (_, log) = run_on(2);
        assert!(log[1].best >= log[0].best, "{log:?}");
        assert!(log.iter().all(|g| g.alive == 4 && g.median <= g.best && g.median > 0.0), "{log:?}");
    }

    #[test]
    fn the_stock_reads_back() {
        let (nets, _) = run_on(2);
        let dir = std::env::temp_dir().join(format!("reef-hatch-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (_, mut s) = base();
        s.threads = 2;
        let mut lines = 0;
        let written = hatch(&s, "the water of a new small tank", &dir, &mut |_| lines += 1).unwrap();
        assert_eq!(written, nets, "the same run, to files");
        assert_eq!(lines, 2);
        let bytes = std::fs::read(dir.join("stock.bin")).unwrap();
        assert_eq!(bytes, write_stock(&nets));
        assert_eq!(read_stock("x", &bytes).unwrap(), nets);
        assert_eq!(std::fs::read(dir.join("stock-so-far.bin")).unwrap(), bytes, "the last generation's");
        let log = std::fs::read_to_string(dir.join("hatch-log.jsonl")).unwrap();
        let rows: Vec<serde_json::Value> = log.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(rows.len(), 4, "the settings, one line per generation, the seeded behaviour");
        assert!(rows[0]["tank_flow_m_s"].is_null() && rows[0]["flow_m_s"].as_f64().unwrap() > 0.0);
        assert!(rows[2]["ext_dark"].as_f64().unwrap() > 0.0, "what the best frag did");
        for name in Behaviour::NAMES {
            assert!(rows[3]["seeded"][name].is_number() && rows[3]["stock"][name].is_number(), "{name}");
            assert!(rows[3]["kept"][name].is_boolean(), "{name}");
        }
        assert_eq!(rows[3]["stock"]["ext_dark"], rows[2]["ext_dark"]);
        assert_eq!(rows[0]["species"], "pocillopora_damicornis");
        assert_eq!(rows[0]["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(rows[0]["water"], "the water of a new small tank");
        for key in ["generations", "population", "days", "steps", "seed", "keep", "stock", "crab", "conc"] {
            assert!(!rows[0][key].is_null(), "{key}");
        }
        assert_eq!(rows[0].get("threads"), None, "the result does not depend on the threads");
        assert_eq!((rows[2]["generation"].as_u64(), rows[2]["alive"].as_u64()), (Some(2), Some(4)));
        assert!(rows[2]["best"].as_f64().unwrap() >= rows[2]["median"].as_f64().unwrap());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_stock_has_left_a_behaviour_beyond_a_quarter() {
        let seeded = Behaviour { ext_lit: 0.95, ext_dark: 0.95, pulse_lit: 0.95, pulse_dark: 0.95 };
        let stock = Behaviour { ext_lit: 0.95, ext_dark: 0.72, pulse_lit: 1.0, pulse_dark: 0.7 };
        assert_eq!(verdict(&seeded, &stock), [true, true, true, false]);
        assert_eq!(verdict(&seeded, &seeded), [true; 4]);
        // a behaviour the seed does not show is kept only at nothing
        let none = Behaviour::default();
        assert_eq!(verdict(&none, &Behaviour { pulse_lit: 0.01, ..none }), [true, true, false, true]);
    }

    /// The seeded network is the first generation's second network, of the species' kind.
    #[test]
    fn the_seed_pulses_for_a_soft_coral_only() {
        use reef_core::coral::brain::seeded_net;
        let (world, _) = base();
        assert_eq!(seeded_for(&world, 0), seeded_net(false));
        assert_eq!(seeded_for(&world, 1), seeded_net(true));
    }

    #[test]
    fn the_hatchery_skips_the_anemone() {
        let (world, good) = base();
        let mut s = good.clone();
        s.species = "exaiptasia_diaphana".into();
        let err = run_from(&world, &s, &mut |_| ()).unwrap_err();
        assert!(err.contains("is an anemone"), "{err}");
        assert!(run(&s, &mut |_| ()).unwrap_err().contains("is an anemone"), "the name check refuses it before any world is made");
        // the corals with a network are hatched as before
        for name in ["pocillopora_damicornis", "pulsing_xenia", "montipora_capricornis"] {
            s.species = name.into();
            assert!(check(&s, &built_in().into_iter().map(|d| d.name).collect::<Vec<_>>()).is_ok(), "{name}");
        }
    }

    #[test]
    fn settings_that_cannot_run_are_refused() {
        let (world, good) = base();
        let refused = |edit: &dyn Fn(&mut Settings)| {
            let mut s = good.clone();
            edit(&mut s);
            run_from(&world, &s, &mut |_| ()).unwrap_err()
        };
        assert!(refused(&|s| s.species = "acropora".into()).contains("no coral species \"acropora\""));
        assert!(refused(&|s| s.population = 0).contains("--population"));
        assert!(refused(&|s| s.generations = 0).contains("--generations"));
        assert!(refused(&|s| s.threads = 0).contains("--threads"));
        assert!(refused(&|s| s.steps = Some(0)).contains("step"));
    }

    #[test]
    fn the_defaults_follow_the_population() {
        let (_, s) = base();
        let d = Settings::new("pulsing_xenia".into(), 50, 32, 10, 1, 4, s.water.clone());
        assert_eq!((d.keep, d.stock, d.crab, d.steps), (8, 16, true, None));
        let small = Settings::new("pulsing_xenia".into(), 1, 2, 10, 1, 4, s.water);
        assert_eq!((small.keep, small.stock), (1, 2));
    }
}
