//! Fixed, on-demand coral network-versus-rule evidence. This is never part of a normal long run.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use reef_core::World;
use reef_core::coral::controller::CoralBehaviour;
use reef_core::save::VERSION;
use serde::Serialize;

use crate::hatch::side_world::{self, Behaviour, Lived, Settings, Tank};

pub const CORAL_RULE_DAYS: u32 = 10;
pub const CORAL_RULE_SEEDS: [u64; 2] = [1, 2];
const HOUR_STEPS: u64 = 360;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Arm {
    Network,
    Rule,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct BehaviourComparison {
    pub ext_lit: f64,
    pub ext_dark: f64,
    pub pulse_lit: f64,
    pub pulse_dark: f64,
}

impl From<Behaviour> for BehaviourComparison {
    fn from(b: Behaviour) -> Self {
        Self { ext_lit: b.ext_lit, ext_dark: b.ext_dark, pulse_lit: b.pulse_lit, pulse_dark: b.pulse_dark }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ColonyComparison {
    pub seed: u64,
    pub colony_id: u32,
    pub species: String,
    pub arm: Arm,
    pub alive: bool,
    pub tissue_start: f64,
    pub tissue_end: f64,
    pub skeleton_gained: f64,
    pub sym_per_host_start: f64,
    pub sym_per_host_end: f64,
    pub stress_mean: f64,
    pub stress_max: f64,
    pub ext_lit: f64,
    pub ext_dark: f64,
    pub pulse_lit: f64,
    pub pulse_dark: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RunComparison {
    pub seed: u64,
    pub arm: Arm,
    pub survivors: usize,
    pub matter_drift: f64,
    pub side_world_score: BTreeMap<String, f64>,
    pub side_world_behaviour: BTreeMap<String, BehaviourComparison>,
    pub colonies: Vec<ColonyComparison>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MeanColonyComparison {
    pub colony_id: u32,
    pub species: String,
    pub survival: f64,
    pub tissue_start: f64,
    pub tissue_end: f64,
    pub skeleton_gained: f64,
    pub sym_per_host_start: f64,
    pub sym_per_host_end: f64,
    pub stress_mean: f64,
    pub stress_max: f64,
    pub ext_lit: f64,
    pub ext_dark: f64,
    pub pulse_lit: f64,
    pub pulse_dark: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MeanRunComparison {
    pub arm: Arm,
    pub survivors: f64,
    pub matter_drift: f64,
    pub side_world_score: BTreeMap<String, f64>,
    pub side_world_behaviour: BTreeMap<String, BehaviourComparison>,
    pub colonies: Vec<MeanColonyComparison>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Report {
    pub input_path: String,
    pub input_format: u32,
    pub output_format: u32,
    pub days: u32,
    pub seeds: [u64; 2],
    pub runs: Vec<RunComparison>,
    pub means: Vec<MeanRunComparison>,
}

#[derive(Clone)]
struct ColonyStart {
    species: String,
    tissue: f64,
    skeleton: f64,
    sym_per_host: f64,
}

#[derive(Clone, Default)]
struct Samples {
    stress_sum: f64,
    stress_n: usize,
    stress_max: f64,
    ext: [f64; 2],
    pulse: [f64; 2],
    behaviour_n: [usize; 2],
}

fn sym_per_host(c: &reef_core::coral::Colony) -> f64 {
    let (host, sym): (f64, f64) = c.cells.iter().map(|k| (k.host_c, k.sym_c)).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
    if host > 0.0 { sym / host } else { 0.0 }
}

fn sample_is_lit(w: &World, step: u64) -> bool {
    w.lamp_at(step).iter().sum::<f64>() > side_world::LIT_ABOVE
}

fn sample(w: &World, starts: &BTreeMap<u32, ColonyStart>, samples: &mut BTreeMap<u32, Samples>) {
    let lit = usize::from(!sample_is_lit(w, w.step));
    for c in &w.corals.colonies {
        if !starts.contains_key(&c.id) || !c.alive {
            continue;
        }
        let at = samples.entry(c.id).or_default();
        for cell in c.cells.iter().filter(|k| k.host_c > 0.0) {
            at.stress_sum += f64::from(cell.stress);
            at.stress_n += 1;
            at.stress_max = at.stress_max.max(f64::from(cell.stress));
            at.ext[lit] += f64::from(cell.ext);
            at.pulse[lit] += f64::from(cell.pulse);
            at.behaviour_n[lit] += 1;
        }
    }
}

fn run_side_worlds(
    reference: &World,
    seed: u64,
    arm: Arm,
    steps: u64,
    threads: usize,
) -> Result<(BTreeMap<String, f64>, BTreeMap<String, BehaviourComparison>), String> {
    let water = reference.held_water();
    let mut scores = BTreeMap::new();
    let mut behaviours = BTreeMap::new();
    for species in 0..reference.corals.species.len() {
        let def = &reference.corals.species[species];
        // an anemone has no stock and no rule of its own: its polyps decide for it
        if def.plan == reef_core::coral::species::BodyPlan::Anemone {
            continue;
        }
        let tank = Tank::of(reference, species)?;
        let base = side_world::side_world_of(seed, &water, Some(&tank));
        let site = side_world::site_for(&base, species, Some(&tank))?;
        let mut settings = Settings::new(def.name.clone(), 1, 1, CORAL_RULE_DAYS, seed, threads, water.clone());
        settings.steps = Some(steps);
        settings.tank = Some(tank);
        let behaviour = match arm {
            Arm::Network => CoralBehaviour::Network(
                def.stock.first().ok_or_else(|| format!("{} has no stock network", def.name))?.clone(),
            ),
            Arm::Rule => CoralBehaviour::Rule(reef_core::behaviour::starting_dials(&def.dials)),
        };
        let Lived { score, did, .. } = side_world::evaluate_behaviour(&base, species, &behaviour, steps, &settings, site.at);
        scores.insert(def.name.clone(), score);
        behaviours.insert(def.name.clone(), did.into());
    }
    Ok((scores, behaviours))
}

fn run_arm(
    reference: &World,
    seed: u64,
    arm: Arm,
    steps: u64,
    threads: usize,
) -> Result<RunComparison, String> {
    let mut w = reference.clone();
    w.cfg.seed = seed;
    if arm == Arm::Rule {
        w.corals.use_rules();
    }
    let initial = w.inventory();
    // a polyp's colony is the polyp's tissue, moved and torn by it: no coral to compare
    let starts: BTreeMap<u32, ColonyStart> = w
        .corals
        .colonies
        .iter()
        .filter(|c| !w.corals.is_anemone(c))
        .map(|c| {
            (c.id, ColonyStart {
                species: w.corals.species[c.species as usize].name.clone(),
                tissue: c.tissue_c(),
                skeleton: c.skeleton_mol,
                sym_per_host: sym_per_host(c),
            })
        })
        .collect();
    let mut samples = BTreeMap::new();
    for done in 0..steps {
        if done % HOUR_STEPS == 0 {
            sample(&w, &starts, &mut samples);
        }
        w.step();
    }
    let mut colonies = Vec::new();
    for (id, start) in &starts {
        let end = w.corals.colonies.iter().find(|c| c.id == *id);
        let read = samples.get(id).cloned().unwrap_or_default();
        let mean = |sum: f64, n: usize| if n > 0 { sum / n as f64 } else { 0.0 };
        colonies.push(ColonyComparison {
            seed,
            colony_id: *id,
            species: start.species.clone(),
            arm,
            alive: end.is_some_and(|c| c.alive),
            tissue_start: start.tissue,
            tissue_end: end.map_or(0.0, reef_core::coral::Colony::tissue_c),
            skeleton_gained: (end.map_or(start.skeleton, |c| c.skeleton_mol) - start.skeleton).max(0.0),
            sym_per_host_start: start.sym_per_host,
            sym_per_host_end: end.map_or(0.0, sym_per_host),
            stress_mean: mean(read.stress_sum, read.stress_n),
            stress_max: read.stress_max,
            ext_lit: mean(read.ext[0], read.behaviour_n[0]),
            ext_dark: mean(read.ext[1], read.behaviour_n[1]),
            pulse_lit: mean(read.pulse[0], read.behaviour_n[0]),
            pulse_dark: mean(read.pulse[1], read.behaviour_n[1]),
        });
    }
    let survivors = colonies.iter().filter(|c| c.alive).count();
    let matter_drift = w.drift_since(initial);
    let (side_world_score, side_world_behaviour) = run_side_worlds(reference, seed, arm, steps, threads)?;
    Ok(RunComparison { seed, arm, survivors, matter_drift, side_world_score, side_world_behaviour, colonies })
}

fn mean_behaviour(a: BehaviourComparison, b: BehaviourComparison) -> BehaviourComparison {
    BehaviourComparison {
        ext_lit: 0.5 * (a.ext_lit + b.ext_lit),
        ext_dark: 0.5 * (a.ext_dark + b.ext_dark),
        pulse_lit: 0.5 * (a.pulse_lit + b.pulse_lit),
        pulse_dark: 0.5 * (a.pulse_dark + b.pulse_dark),
    }
}

fn means(runs: &[RunComparison]) -> Vec<MeanRunComparison> {
    [Arm::Network, Arm::Rule]
        .into_iter()
        .map(|arm| {
            let pair: Vec<_> = runs.iter().filter(|r| r.arm == arm).collect();
            let (a, b) = (pair[0], pair[1]);
            let side_world_score = a.side_world_score.keys().map(|name| {
                (name.clone(), 0.5 * (a.side_world_score[name] + b.side_world_score[name]))
            }).collect();
            let side_world_behaviour = a.side_world_behaviour.keys().map(|name| {
                (name.clone(), mean_behaviour(a.side_world_behaviour[name], b.side_world_behaviour[name]))
            }).collect();
            let colonies = a.colonies.iter().zip(&b.colonies).map(|(x, y)| {
                let avg = |f: fn(&ColonyComparison) -> f64| 0.5 * (f(x) + f(y));
                MeanColonyComparison {
                    colony_id: x.colony_id,
                    species: x.species.clone(),
                    survival: 0.5 * (f64::from(u8::from(x.alive)) + f64::from(u8::from(y.alive))),
                    tissue_start: avg(|c| c.tissue_start),
                    tissue_end: avg(|c| c.tissue_end),
                    skeleton_gained: avg(|c| c.skeleton_gained),
                    sym_per_host_start: avg(|c| c.sym_per_host_start),
                    sym_per_host_end: avg(|c| c.sym_per_host_end),
                    stress_mean: avg(|c| c.stress_mean),
                    stress_max: avg(|c| c.stress_max),
                    ext_lit: avg(|c| c.ext_lit),
                    ext_dark: avg(|c| c.ext_dark),
                    pulse_lit: avg(|c| c.pulse_lit),
                    pulse_dark: avg(|c| c.pulse_dark),
                }
            }).collect();
            MeanRunComparison {
                arm,
                survivors: 0.5 * (a.survivors + b.survivors) as f64,
                matter_drift: 0.5 * (a.matter_drift + b.matter_drift),
                side_world_score,
                side_world_behaviour,
                colonies,
            }
        })
        .collect()
}

fn compare(reference: &World, input_path: String, input_format: u32, steps: u64, threads: usize) -> Result<Report, String> {
    if steps == 0 || threads == 0 {
        return Err("steps and threads must be at least 1".into());
    }
    let mut runs = Vec::new();
    for seed in CORAL_RULE_SEEDS {
        for arm in [Arm::Network, Arm::Rule] {
            runs.push(run_arm(reference, seed, arm, steps, threads)?);
        }
    }
    let means = means(&runs);
    Ok(Report {
        input_path,
        input_format,
        output_format: VERSION,
        days: CORAL_RULE_DAYS,
        seeds: CORAL_RULE_SEEDS,
        runs,
        means,
    })
}

#[cfg(test)]
fn compare_span(reference: &World, input_path: String, input_format: u32, steps: u64) -> Result<Report, String> {
    compare(reference, input_path, input_format, steps, 1)
}

pub fn run_files(world_path: &Path, out: &Path, threads: usize) -> Result<Report, String> {
    if threads == 0 {
        return Err("--threads must be at least 1".into());
    }
    let (world, from, _) = reef_core::save::load_noted(world_path).map_err(|e| format!("{}: {e}", world_path.display()))?;
    let tmp = out.with_extension("json.tmp");
    let result = (|| {
        let mut file = std::fs::File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
        let report = compare(&world, world_path.display().to_string(), from, CORAL_RULE_DAYS as u64 * 8640, threads)?;
        let mut text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
        text.push('\n');
        file.write_all(text.as_bytes()).and_then(|()| file.sync_all()).map_err(|e| format!("{}: {e}", tmp.display()))?;
        drop(file);
        std::fs::rename(&tmp, out).map_err(|e| format!("{}: {e}", out.display()))?;
        Ok(report)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}


#[cfg(test)]
mod tests {
    use super::*;

    fn small_report() -> Report {
        compare_span(&crate::test_world::corals(3), "tiny.reef".into(), 19, 12).unwrap()
    }

    #[test]
    fn a_small_run_has_paired_colonies_finite_metrics_and_fixed_metadata() {
        let report = small_report();
        assert_eq!((report.days, report.seeds), (10, [1, 2]));
        assert_eq!(report.runs.len(), 4);
        let original = crate::test_world::corals(3);
        for seed in CORAL_RULE_SEEDS {
            let network = report.runs.iter().find(|r| r.seed == seed && r.arm == Arm::Network).unwrap();
            let rule = report.runs.iter().find(|r| r.seed == seed && r.arm == Arm::Rule).unwrap();
            assert_eq!(network.colonies.len(), original.corals.colonies.len());
            assert_eq!(network.colonies.len(), rule.colonies.len());
            for (a, b) in network.colonies.iter().zip(&rule.colonies) {
                assert_eq!((a.colony_id, &a.species, a.tissue_start), (b.colony_id, &b.species, b.tissue_start));
                for value in [a.tissue_start, a.tissue_end, a.skeleton_gained, a.sym_per_host_end, a.stress_mean, a.stress_max,
                    a.ext_lit, a.ext_dark, a.pulse_lit, a.pulse_dark, b.tissue_end, b.stress_mean] {
                    assert!(value.is_finite());
                }
            }
            // every coral species, not the anemone, which has no rule or stock of its own
            let corals = original.corals.species.iter().filter(|d| d.plan != reef_core::coral::species::BodyPlan::Anemone).count();
            assert_eq!(corals, 3);
            assert_eq!(network.side_world_score.len(), corals);
            assert_eq!(rule.side_world_score.len(), corals);
            assert!(network.side_world_score.values().chain(rule.side_world_score.values()).all(|v| v.is_finite()));
        }
        assert_eq!(report.means.len(), 2);
        let text = serde_json::to_string_pretty(&report).unwrap();
        assert!(text.contains("\"days\": 10") && text.contains("\"seeds\": [\n    1,\n    2\n  ]"));
        assert!(serde_json::from_str::<serde_json::Value>(&text).unwrap().get("winner").is_none());
    }

    /// A reference that holds an Aiptasia polyp runs: its side worlds keep the polyp, and its
    /// colony, which the polyp moves, is not compared as a coral's.
    #[test]
    fn a_reference_with_a_polyp_runs_and_compares_its_corals_only() {
        let w = crate::test_world::with_polyp(3);
        let report = compare_span(&w, "polyp.reef".into(), 27, 3).unwrap();
        assert_eq!(report.runs.len(), 4);
        for run in &report.runs {
            assert!(run.colonies.is_empty(), "{:?}", run.colonies);
            assert_eq!(run.side_world_score.len(), 3);
        }
    }

    #[test]
    fn repeated_small_runs_have_identical_json() {
        let a = serde_json::to_string_pretty(&small_report()).unwrap();
        let b = serde_json::to_string_pretty(&small_report()).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn hourly_light_uses_the_side_world_threshold() {
        let w = crate::test_world::corals(3);
        for step in [0, 360, 3600] {
            assert_eq!(sample_is_lit(&w, step), w.lamp_at(step).iter().sum::<f64>() > crate::hatch::side_world::LIT_ABOVE);
        }
    }

    #[test]
    fn missing_input_and_unwritable_output_are_refused_before_a_run() {
        let dir = std::env::temp_dir().join(format!("reef-coral-rule-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let missing = dir.join("missing.reef");
        let out = dir.join("out.json");
        assert!(run_files(&missing, &out, 1).unwrap_err().contains("missing.reef"));
        let world = dir.join("tiny.reef");
        reef_core::save(&crate::test_world::corals(3), &world).unwrap();
        let before = std::fs::read(&world).unwrap();
        let bad = dir.join("absent").join("out.json");
        assert!(run_files(&world, &bad, 1).is_err());
        assert_eq!(std::fs::read(&world).unwrap(), before);
        assert!(!bad.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
