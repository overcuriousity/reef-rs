//! Living tank summary (`/api/living`): live state of corals, animals (including hidden pools)
//! and microbe functional groups combined with 30-day growth and death history from the
//! measurement log, cached per completed tank day.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use reef_core::World;
use reef_core::config::STEPS_PER_DAY;
use reef_core::measure::{MICROBE_GROUPS, microbe_group};
use serde_json::{Value, json};

/// History window shown in the Species panel, tank days.
pub const WINDOW_DAYS: u64 = 30;

#[derive(Clone, Debug, Default)]
struct CoralDaySnap {
    colonies: u32,
    cells: usize,
    carbon_c: f64,
    spawned: u32,
    split: u32,
    died: u32,
}

#[derive(Clone, Debug, Default)]
struct AnimalDaySnap {
    heads: f64,
    born: u64,
    settled: f64,
    died: u64,
}

#[derive(Clone, Debug, Default)]
struct MicrobeDaySnap {
    strains: u32,
    carbon_c: f64,
    died: u32,
}

#[derive(Clone, Debug, Default)]
struct DaySummary {
    file_len: u64,
    has_species_day: bool,
    corals: HashMap<String, CoralDaySnap>,
    animals: HashMap<String, AnimalDaySnap>,
    microbes: HashMap<String, MicrobeDaySnap>,
    /// Per-group strain births counted from `Born` events (kept separate so they never
    /// synthesize a `carbon_c: 0.0` baseline snapshot in `microbes`).
    microbe_born_by_group: HashMap<String, u32>,
    /// Total strain births/deaths in legacy logs where per-group ability wasn't on Extinct/Culled.
    microbe_events_born: u32,
    microbe_events_died: u32,
}

#[derive(Default)]
struct CacheInner {
    last_step: u64,
    days: HashMap<u64, DaySummary>,
}

/// Per-completed-day summary cache, invalidated on rollback or file growth.
#[derive(Default)]
pub struct LivingCache {
    inner: Mutex<CacheInner>,
}

impl LivingCache {
    pub fn new() -> LivingCache {
        LivingCache::default()
    }

    pub fn clear(&self) {
        let mut g = self.inner.lock().expect("living cache lock");
        g.days.clear();
        g.last_step = 0;
    }
}

/// Live snapshot of everything living in `world`, before 30-day history is attached.
pub fn world_part(world: &World) -> Value {
    let corals: Vec<Value> = world
        .corals
        .species
        .iter()
        .enumerate()
        .map(|(i, sp)| {
            let mut colonies = 0u32;
            let mut dead_colonies = 0u32;
            let mut cells = 0usize;
            let mut patches = 0usize;
            let mut carbon_c = 0.0f64;
            let mut skeleton_mol = 0.0f64;
            let mut reserve_sum = 0.0f64;
            let mut reserve_max_sum = 0.0f64;
            let mut stress_sum = 0.0f64;
            let mut ext_sum = 0.0f64;
            let mut bleached = 0usize;
            for c in world.corals.colonies.iter().filter(|c| usize::from(c.species) == i) {
                if c.alive {
                    colonies += 1;
                    cells += c.cells.len();
                    let tissue = c.tissue_c();
                    carbon_c += tissue + c.reserve_c;
                    reserve_sum += c.reserve_c;
                    reserve_max_sum += sp.body.reserve_max * tissue;
                    for k in &c.cells {
                        if k.host_c > 0.0 {
                            patches += 1;
                            stress_sum += f64::from(k.stress);
                            ext_sum += f64::from(k.ext);
                            if f64::from(k.stress) >= sp.body.bleach_at {
                                bleached += 1;
                            }
                        }
                    }
                } else {
                    dead_colonies += 1;
                }
                skeleton_mol += c.skeleton_mol;
            }
            let adrift_list: Vec<_> =
                world.corals.adrift.iter().filter(|p| usize::from(p.species) == i).collect();
            let adrift = adrift_list.len() as u32;
            for p in adrift_list {
                carbon_c += p.host_c + p.sym_c + p.reserve_c;
            }
            let d = world.corals.species_yesterday(i);
            let p_n = patches.max(1) as f64;
            json!({
                "name": sp.name,
                "latin": sp.latin,
                "colonies": colonies,
                "dead_colonies": dead_colonies,
                "adrift": adrift,
                "cells": cells,
                "patches": patches,
                "carbon_c": carbon_c,
                "skeleton_mol": skeleton_mol,
                "metabolism": {
                    "fixed_c": d.fixed_c,
                    "burnt_c": d.burnt_c,
                    "eaten_c": d.eaten_c,
                },
                "reproduction": {
                    "spawned": d.spawned,
                    "split": d.split,
                    "attached": 0u32,
                },
                "wellbeing": {
                    "reserve_share": if reserve_max_sum > 0.0 { reserve_sum / reserve_max_sum } else { 0.0 },
                    "stress": if patches > 0 { stress_sum / p_n } else { 0.0 },
                    "ext_mean": if patches > 0 { ext_sum / p_n } else { 0.0 },
                    "bleached_share": if patches > 0 { bleached as f64 / p_n } else { 0.0 },
                },
                "delta_30d": {
                    "days": 0u64,
                    "carbon_c": 0.0,
                    "carbon_pct": Value::Null,
                    "colonies": 0i64,
                    "cells": 0i64,
                    "died": 0u64,
                },
            })
        })
        .collect();

    let animals: Vec<Value> = world
        .animals
        .defs
        .iter()
        .enumerate()
        .map(|(i, def)| {
            let sp = i as u16;
            let rep = f64::from(def.represents);
            let mut visible = 0.0f64;
            let mut carbon_c = 0.0f64;
            let mut reserve_sum = 0.0f64;
            let mut reserve_max_sum = 0.0f64;
            let mut harm_weighted = 0.0f64;
            let mut brooding = 0u64;
            let mut resting = 0u64;
            let is_forager = def.plan == reef_core::animal::species::AnimalPlan::Forager;
            for a in world
                .animals
                .list
                .iter()
                .chain(world.animals.foragers.iter().map(|f| &f.a))
                .filter(|a| a.species == sp)
            {
                visible += rep;
                carbon_c += a.carbon();
                reserve_sum += a.reserve;
                reserve_max_sum += def.body.reserve_max * a.c;
                harm_weighted += f64::from(a.harm) * rep;
                if a.brood_s > 0.0 {
                    if is_forager {
                        resting += u64::from(def.represents);
                    } else {
                        brooding += u64::from(def.represents);
                    }
                }
            }
            let left = world.animals.shells.iter().filter(|s| s.species == sp).count() as u64;
            // a crab leaves its shell at every moult: most are no deaths
            let (shells, shed) = if def.crab.is_some() { (0, left) } else { (left, 0) };
            brooding += world
                .animals
                .foragers
                .iter()
                .filter(|f| f.a.species == sp && f.crab.as_ref().is_some_and(|c| c.brood.is_some()))
                .count() as u64
                * u64::from(def.represents);
            let mut hidden = 0.0f64;
            for p in world.animals.pools.iter().filter(|p| p.species == sp) {
                let h = p.heads();
                hidden += h;
                carbon_c += p.carbon();
                let struct_c = p.young.c + p.adult.c;
                reserve_sum += p.young.reserve + p.adult.reserve;
                reserve_max_sum += def.body.reserve_max * struct_c;
                harm_weighted += f64::from(p.young.harm) * p.young.n + f64::from(p.adult.harm) * p.adult.n;
            }
            let larvae: f64 = world
                .animals
                .water
                .cohorts
                .iter()
                .filter(|c| c.species == sp)
                .map(|c| {
                    carbon_c += c.carbon();
                    c.eggs + c.larvae + c.settled
                })
                .sum();
            // a slug's egg spirals and its young until they are slugs of their own
            let nursery = &world.animals.nursery;
            carbon_c += nursery.carbons().filter(|c| c.0 == sp).map(|c| c.1).sum::<f64>();
            let spirals = nursery.spirals.iter().filter(|s| s.species == sp).count();
            let young: f64 = nursery.groups.iter().filter(|g| g.species == sp).map(|g| g.n).sum();
            let heads = visible + hidden;
            let d = world.animals.species_yesterday(i);
            json!({
                "name": def.name,
                "latin": def.latin,
                "plan": format!("{:?}", def.plan),
                "heads": heads,
                "visible_heads": visible,
                "hidden_heads": hidden,
                "larvae": larvae,
                "spirals": spirals,
                "young": young,
                "shells": shells,
                "shed_shells": shed,
                "carbon_c": carbon_c,
                "metabolism": {
                    "eaten_c": d.eaten_c,
                    "burnt_c": d.burnt_c,
                },
                "reproduction": {
                    "born": d.born,
                    "eggs": d.eggs,
                    "settled": d.settled,
                    "brooding": brooding,
                    "resting": resting,
                },
                "wellbeing": {
                    "reserve_share": if reserve_max_sum > 0.0 { reserve_sum / reserve_max_sum } else { 0.0 },
                    "harm": if heads > 0.0 { harm_weighted / heads } else { 0.0 },
                },
                "delta_30d": {
                    "days": 0u64,
                    "heads": 0.0,
                    "heads_pct": Value::Null,
                    "born": 0u64,
                    "settled": 0.0,
                    "died": 0u64,
                },
            })
        })
        .collect();

    let mut group_strains = [0u32; 7];
    let mut group_c = [0.0f64; 7];
    let mut group_pool_c = [0.0f64; 7];
    for s in &world.reg.strains {
        let tot = s.total_c();
        if !(tot > 0.0) {
            continue;
        }
        let key = microbe_group(s.abilities);
        if let Some(idx) = MICROBE_GROUPS.iter().position(|&(k, _)| k == key) {
            group_strains[idx] += 1;
            group_c[idx] += tot;
            group_pool_c[idx] += s.pool_c;
        }
    }
    let microbes: Vec<Value> = MICROBE_GROUPS
        .iter()
        .enumerate()
        .filter(|&(idx, &(key, _))| key != "other" || group_strains[idx] > 0)
        .map(|(idx, &(key, label))| {
            let tot = group_c[idx];
            json!({
                "group": key,
                "label": label,
                "strains": group_strains[idx],
                "carbon_c": tot,
                "open_water_share": if tot > 0.0 { group_pool_c[idx] / tot } else { 0.0 },
                "delta_30d": {
                    "days": 0u64,
                    "carbon_c": 0.0,
                    "carbon_pct": Value::Null,
                    "born": 0u64,
                    "died": 0u64,
                },
            })
        })
        .collect();

    let shells_list: Vec<Value> = world
        .animals
        .shells
        .iter()
        .map(|s| {
            let name = world.animals.defs.get(usize::from(s.species)).map(|d| d.name.as_str()).unwrap_or("");
            let layer = match s.layer {
                reef_core::animal::Layer3::Rock => "rock",
                reef_core::animal::Layer3::Front => "front",
                reef_core::animal::Layer3::Back => "back",
            };
            json!({
                "species": name,
                "layer": layer,
                "x": s.x,
                "y": s.y,
                "shell_mol": s.shell_mol,
            })
        })
        .collect();
    json!({
        "step": world.step,
        "day": world.step / STEPS_PER_DAY,
        "window_days": WINDOW_DAYS,
        "corals": corals,
        "animals": animals,
        "shells": shells_list,
        "microbes": microbes,
    })
}

/// Cheaply extracts `"step":<u64>` from a JSONL measurement row without full JSON parsing,
/// so step regressions are detected even across skipped `"chem"` rows.
fn line_step(line: &str) -> Option<u64> {
    let idx = line.find("\"step\"")?;
    let rest = line[idx + 6..].trim_start().strip_prefix(':')?.trim_start();
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    if end == 0 {
        return None;
    }
    rest[..end].parse().ok()
}

/// Parses one day's measurement log file into a `DaySummary`, preferring `"species_day"` rows
/// and backfilling corals/microbes from `"corals"`, `"strains"`, and `"event"` rows when
/// `"species_day"` is absent. Rows with `step > max_step` are ignored, and any step regression
/// (same-day rollback or restart) discards abandoned timeline rows at `kept_step >= step`.
fn parse_day_file(path: &Path, max_step: u64) -> Option<DaySummary> {
    let meta = std::fs::metadata(path).ok()?;
    let text = std::fs::read_to_string(path).ok()?;
    let mut timeline: Vec<(u64, Value)> = Vec::new();
    let mut last_seen_step: Option<u64> = None;

    for line in text.lines() {
        let Some(step) = line_step(line) else { continue };
        // Step regression in the append-only log means a rollback or restart; drop the
        // abandoned branch at or above `step` so only the winning timeline survives.
        if last_seen_step.is_some_and(|last| step < last) {
            while timeline.last().is_some_and(|(s, _)| *s >= step) {
                timeline.pop();
            }
        }
        last_seen_step = Some(step);
        if step > max_step {
            continue;
        }
        if !(line.contains("\"species_day\"")
            || line.contains("\"corals\"")
            || line.contains("\"strains\"")
            || line.contains("\"event\""))
        {
            continue;
        }
        let Ok(row) = serde_json::from_str::<Value>(line) else { continue };
        timeline.push((step, row));
    }

    let mut summary = DaySummary { file_len: meta.len(), ..Default::default() };
    let mut has_species_day = false;
    let mut last_corals: Option<Value> = None;
    let mut last_strains: Option<Value> = None;
    let mut coral_species_by_id: HashMap<u64, String> = HashMap::new();
    let mut coral_died_ids: Vec<u64> = Vec::new();
    let mut coral_spawned_parents: Vec<u64> = Vec::new();
    let mut coral_split_parents: Vec<u64> = Vec::new();

    for (_, row) in timeline {
        match row["kind"].as_str() {
            Some("species_day") => {
                has_species_day = true;
                summary.corals.clear();
                summary.animals.clear();
                summary.microbes.clear();
                if let Some(arr) = row["corals"].as_array() {
                    for c in arr {
                        let Some(name) = c["name"].as_str() else { continue };
                        summary.corals.insert(
                            name.to_string(),
                            CoralDaySnap {
                                colonies: c["colonies"].as_u64().unwrap_or(0) as u32,
                                cells: c["cells"].as_u64().unwrap_or(0) as usize,
                                carbon_c: c["carbon_c"].as_f64().unwrap_or(0.0),
                                spawned: c["spawned"].as_u64().unwrap_or(0) as u32,
                                split: c["split"].as_u64().unwrap_or(0) as u32,
                                died: c["died"].as_u64().unwrap_or(0) as u32,
                            },
                        );
                    }
                }
                if let Some(arr) = row["animals"].as_array() {
                    for a in arr {
                        let Some(name) = a["name"].as_str() else { continue };
                        summary.animals.insert(
                            name.to_string(),
                            AnimalDaySnap {
                                heads: a["heads"].as_f64().unwrap_or(0.0),
                                born: a["born"].as_u64().unwrap_or(0),
                                settled: a["settled"].as_f64().unwrap_or(0.0),
                                died: a["died"].as_u64().unwrap_or(0),
                            },
                        );
                    }
                }
                if let Some(arr) = row["microbes"].as_array() {
                    for m in arr {
                        let Some(group) = m["group"].as_str() else { continue };
                        summary.microbes.insert(
                            group.to_string(),
                            MicrobeDaySnap {
                                strains: m["strains"].as_u64().unwrap_or(0) as u32,
                                carbon_c: m["carbon_c"].as_f64().unwrap_or(0.0),
                                died: 0,
                            },
                        );
                    }
                }
            }
            Some("corals") => {
                if let Some(cols) = row["colonies"].as_array() {
                    for c in cols {
                        if let (Some(id), Some(sp)) = (c["id"].as_u64(), c["species"].as_str()) {
                            coral_species_by_id.insert(id, sp.to_string());
                        }
                    }
                }
                last_corals = Some(row);
            }
            Some("strains") => {
                last_strains = Some(row);
            }
            Some("event") => {
                let ev = &row["event"];
                if let Some(b) = ev.get("Born") {
                    summary.microbe_events_born += 1;
                    if let Some(ab) = b["abilities"].as_u64() {
                        let g = microbe_group(ab as u8);
                        *summary.microbe_born_by_group.entry(g.to_string()).or_insert(0) += 1;
                    }
                } else if ev.get("Extinct").is_some() || ev.get("Culled").is_some() {
                    summary.microbe_events_died += 1;
                } else if let Some(d) = ev.get("CoralDied") {
                    if let Some(id) = d["id"].as_u64() {
                        coral_died_ids.push(id);
                    }
                } else if let Some(s) = ev.get("CoralSpawned") {
                    if let Some(id) = s["parent"].as_u64() {
                        coral_spawned_parents.push(id);
                    }
                } else if let Some(s) = ev.get("CoralSplit") {
                    if let Some(id) = s["parent"].as_u64() {
                        coral_split_parents.push(id);
                    }
                } else if let Some(a) = ev.get("CoralAdded") {
                    if let (Some(id), Some(sp)) = (a["id"].as_u64(), a["species"].as_str()) {
                        coral_species_by_id.insert(id, sp.to_string());
                    }
                }
            }
            _ => {}
        }
    }
    summary.has_species_day = has_species_day;

    if !has_species_day {
        if let Some(row) = last_corals
            && let Some(cols) = row["colonies"].as_array()
        {
            for c in cols {
                let Some(sp) = c["species"].as_str() else { continue };
                let entry = summary.corals.entry(sp.to_string()).or_default();
                if c["alive"].as_bool().unwrap_or(false) {
                    entry.colonies += 1;
                    entry.cells += c["cells"].as_u64().unwrap_or(0) as usize;
                    entry.carbon_c += c["host_c"].as_f64().unwrap_or(0.0)
                        + c["sym_c"].as_f64().unwrap_or(0.0)
                        + c["reserve_c"].as_f64().unwrap_or(0.0);
                }
            }
        }
        for id in coral_died_ids {
            if let Some(sp) = coral_species_by_id.get(&id) {
                summary.corals.entry(sp.clone()).or_default().died += 1;
            }
        }
        for id in coral_spawned_parents {
            if let Some(sp) = coral_species_by_id.get(&id) {
                summary.corals.entry(sp.clone()).or_default().spawned += 1;
            }
        }
        for id in coral_split_parents {
            if let Some(sp) = coral_species_by_id.get(&id) {
                summary.corals.entry(sp.clone()).or_default().split += 1;
            }
        }
        if let Some(row) = last_strains
            && let Some(list) = row["strains"].as_array()
        {
            for s in list {
                let tot = s["pool_c"].as_f64().unwrap_or(0.0) + s["pore_c"].as_f64().unwrap_or(0.0);
                if !(tot > 0.0) {
                    continue;
                }
                let ab = s["abilities"].as_u64().unwrap_or(0) as u8;
                let g = microbe_group(ab);
                let entry = summary.microbes.entry(g.to_string()).or_default();
                entry.strains += 1;
                entry.carbon_c += tot;
            }
        }
    }

    Some(summary)
}

fn pct_change(now: f64, then: f64) -> Value {
    if then > 0.0 && now.is_finite() && then.is_finite() {
        json!(((now - then) / then) * 100.0)
    } else {
        Value::Null
    }
}

/// Attaches 30-day growth and death history from `log_dir` (cached per completed day in `cache`)
/// onto `live` (`world_part`).
pub fn with_history(mut live: Value, log_dir: &Path, current_step: u64, cache: &LivingCache) -> Value {
    let current_day = current_step / STEPS_PER_DAY;
    let from_day = current_day.saturating_sub(WINDOW_DAYS);

    // Collect day summaries for `from_day..=current_day`, caching completed days (< current_day)
    // and invalidating automatically on step regression or file growth.
    let mut days: Vec<(u64, DaySummary)> = Vec::new();
    {
        let mut guard = cache.inner.lock().expect("living cache lock");
        if current_step < guard.last_step {
            guard.days.clear();
        }
        guard.last_step = current_step;
        for day in from_day..=current_day {
            let path = log_dir.join(format!("measurements-day-{day:06}.jsonl"));
            let Ok(meta) = std::fs::metadata(&path) else { continue };
            let len = meta.len();
            let completed = day < current_day;
            if completed
                && let Some(cached) = guard.days.get(&day)
                && cached.file_len == len
            {
                days.push((day, cached.clone()));
                continue;
            }
            if let Some(parsed) = parse_day_file(&path, current_step) {
                if completed {
                    guard.days.insert(day, parsed.clone());
                }
                days.push((day, parsed));
            }
        }
    }

    // Days whose log carries a `species_day` row (written at step 8640 * d, carrying day d - 1's
    // `species_yesterday` event totals). When day `d + 1` has `species_day`, do not double-count
    // day `d`'s event-backfilled coral died/spawned/split counts.
    let species_day_days: std::collections::HashSet<u64> =
        days.iter().filter(|(_, d)| d.has_species_day).map(|(day, _)| *day).collect();

    // Merge coral 30-day deltas
    if let Some(corals) = live["corals"].as_array_mut() {
        for c in corals.iter_mut() {
            let Some(name) = c["name"].as_str().map(str::to_string) else { continue };
            let snaps: Vec<(u64, bool, &CoralDaySnap)> = days
                .iter()
                .filter_map(|(day, d)| d.corals.get(&name).map(|s| (*day, d.has_species_day, s)))
                .collect();
            if let Some((_, _, first)) = snaps.first() {
                let now_c = c["carbon_c"].as_f64().unwrap_or(0.0);
                let now_cols = c["colonies"].as_u64().unwrap_or(0) as i64;
                let now_cells = c["cells"].as_u64().unwrap_or(0) as i64;
                let count_events = |&(day, has_sd, _): &(u64, bool, &CoralDaySnap)| {
                    has_sd || !species_day_days.contains(&(day + 1))
                };
                let died: u64 = snaps.iter().filter(|x| count_events(x)).map(|(_, _, s)| u64::from(s.died)).sum();
                let spawned: u64 =
                    snaps.iter().filter(|x| count_events(x)).map(|(_, _, s)| u64::from(s.spawned)).sum();
                let split: u64 = snaps.iter().filter(|x| count_events(x)).map(|(_, _, s)| u64::from(s.split)).sum();
                c["reproduction"]["spawned_30d"] = json!(spawned);
                c["reproduction"]["split_30d"] = json!(split);
                c["delta_30d"] = json!({
                    "days": snaps.len() as u64,
                    "carbon_c": now_c - first.carbon_c,
                    "carbon_pct": pct_change(now_c, first.carbon_c),
                    "colonies": now_cols - i64::from(first.colonies),
                    "cells": now_cells - first.cells as i64,
                    "died": died,
                });
            }
        }
    }

    // Merge animal 30-day deltas
    if let Some(animals) = live["animals"].as_array_mut() {
        for a in animals.iter_mut() {
            let Some(name) = a["name"].as_str().map(str::to_string) else { continue };
            let snaps: Vec<&AnimalDaySnap> = days.iter().filter_map(|(_, d)| d.animals.get(&name)).collect();
            if let Some(first) = snaps.first() {
                let now_h = a["heads"].as_f64().unwrap_or(0.0);
                let born: u64 = snaps.iter().map(|s| s.born).sum();
                let settled: f64 = snaps.iter().map(|s| s.settled).sum();
                let died: u64 = snaps.iter().map(|s| s.died).sum();
                a["delta_30d"] = json!({
                    "days": snaps.len() as u64,
                    "heads": now_h - first.heads,
                    "heads_pct": pct_change(now_h, first.heads),
                    "born": born,
                    "settled": settled,
                    "died": died,
                });
            }
        }
    }

    // Merge microbe 30-day deltas
    let total_died_events: u64 = days.iter().map(|(_, d)| u64::from(d.microbe_events_died)).sum();
    if let Some(microbes) = live["microbes"].as_array_mut() {
        for m in microbes.iter_mut() {
            let Some(group) = m["group"].as_str().map(str::to_string) else { continue };
            let snaps: Vec<&MicrobeDaySnap> = days.iter().filter_map(|(_, d)| d.microbes.get(&group)).collect();
            let born: u64 = days
                .iter()
                .map(|(_, d)| u64::from(*d.microbe_born_by_group.get(&group).unwrap_or(&0)))
                .sum();
            if let Some(first) = snaps.first() {
                let now_c = m["carbon_c"].as_f64().unwrap_or(0.0);
                let died: u64 = snaps.iter().map(|s| u64::from(s.died)).sum();
                m["delta_30d"] = json!({
                    "days": snaps.len() as u64,
                    "carbon_c": now_c - first.carbon_c,
                    "carbon_pct": pct_change(now_c, first.carbon_c),
                    "born": born,
                    "died": died,
                });
            } else if born > 0 {
                m["delta_30d"]["born"] = json!(born);
            }
        }
    }
    live["microbe_events_30d"] = json!({
        "born": days.iter().map(|(_, d)| u64::from(d.microbe_events_born)).sum::<u64>(),
        "died": total_died_events,
    });

    // Omit corals with 0 live colonies, 0 dead colonies, 0 adrift, and 0 30-day history so the
    // summary lists only what lives (or recently lived) in the tank.
    if let Some(corals) = live["corals"].as_array_mut() {
        corals.retain(|c| {
            c["colonies"].as_u64().unwrap_or(0) > 0
                || c["dead_colonies"].as_u64().unwrap_or(0) > 0
                || c["adrift"].as_u64().unwrap_or(0) > 0
                || c["delta_30d"]["days"].as_u64().unwrap_or(0) > 0
        });
    }
    if let Some(animals) = live["animals"].as_array_mut() {
        animals.retain(|a| {
            a["heads"].as_f64().unwrap_or(0.0) > 0.0
                || a["larvae"].as_f64().unwrap_or(0.0) > 0.0
                || a["delta_30d"]["days"].as_u64().unwrap_or(0) > 0
        });
    }

    live
}

#[cfg(test)]
mod tests {
    use super::*;
    use reef_core::config::STEPS_PER_DAY;
    use serde_json::json;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("reef-living-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn living_empty_tank_returns_valid_zeroes_without_logs() {
        let dir = scratch("empty");
        let w = crate::test_world::small(3, 0);
        let cache = LivingCache::new();
        let live = world_part(&w);
        let out = with_history(live, &dir, w.step, &cache);
        assert_eq!(out["window_days"], 30);
        assert_eq!(out["corals"].as_array().unwrap().len(), 0);
        let microbes = out["microbes"].as_array().unwrap();
        assert!(!microbes.is_empty());
        let sum_c: f64 = microbes.iter().map(|m| m["carbon_c"].as_f64().unwrap()).sum();
        let real_c: f64 = w.reg.strains.iter().map(|s| s.total_c()).sum();
        assert!((sum_c - real_c).abs() <= 1e-12 * real_c.max(1.0));
        assert_eq!(microbes[0]["delta_30d"]["days"], 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn living_aggregates_species_day_and_backfills_legacy_logs() {
        let dir = scratch("history");
        let mut w = crate::test_world::small(3, 0);
        w.step = 3 * STEPS_PER_DAY + 100;
        let d1 = format!(
            "{}\n{}\n",
            json!({"step": STEPS_PER_DAY + 60, "kind": "strains", "strains": [
                {"id": 1, "abilities": 16u8, "pool_c": 0.01, "pore_c": 0.09},
                {"id": 2, "abilities": 16u8 | 128u8, "pool_c": 0.0, "pore_c": 0.05}
            ]}),
            json!({"step": STEPS_PER_DAY + 120, "kind": "event", "event": {"Extinct": {"id": 9, "step": STEPS_PER_DAY + 120}}})
        );
        std::fs::write(dir.join("measurements-day-000001.jsonl"), d1).unwrap();
        let d2 = format!(
            "{}\n",
            json!({
                "step": 2 * STEPS_PER_DAY,
                "day": 2,
                "kind": "species_day",
                "corals": [{"name": "pocillopora_damicornis", "colonies": 2, "dead_colonies": 0, "adrift": 0,
                    "cells": 40, "patches": 30, "carbon_c": 0.02, "skeleton_mol": 0.1,
                    "fixed_c": 0.001, "burnt_c": 0.0005, "eaten_c": 0.0002, "spawned": 1, "split": 0, "died": 1}],
                "animals": [{"name": "tisbe", "heads": 500.0, "visible_heads": 5.0, "hidden_heads": 495.0,
                    "larvae": 0.0, "carbon_c": 0.001, "eaten_c": 0.0001, "burnt_c": 0.00005,
                    "born": 80, "died": 30, "eggs": 0.0, "settled": 0.0}],
                "microbes": [
                    {"group": "phototrophs", "strains": 2, "carbon_c": 0.15, "pool_c": 0.02},
                    {"group": "diatoms", "strains": 1, "carbon_c": 0.04, "pool_c": 0.0}
                ]
            })
        );
        std::fs::write(dir.join("measurements-day-000002.jsonl"), d2).unwrap();
        let cache = LivingCache::new();
        let out = with_history(world_part(&w), &dir, w.step, &cache);
        let tisbe = out["animals"].as_array().unwrap().iter().find(|a| a["name"] == "tisbe").unwrap();
        assert_eq!(tisbe["delta_30d"]["born"], 80);
        assert_eq!(tisbe["delta_30d"]["died"], 30);
        assert!(tisbe["delta_30d"]["days"].as_u64().unwrap() >= 1);
        assert_eq!(out["microbe_events_30d"]["died"], 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn living_cache_invalidates_after_rollback() {
        let dir = scratch("rollback");
        let mut w = crate::test_world::small(3, 0);
        let make_row = |day: u64, born: u64| {
            format!(
                "{}\n",
                json!({
                    "step": day * STEPS_PER_DAY, "day": day, "kind": "species_day",
                    "corals": [], "microbes": [],
                    "animals": [{"name": "tisbe", "heads": 100.0, "visible_heads": 2.0, "hidden_heads": 98.0,
                        "larvae": 0.0, "carbon_c": 0.001, "eaten_c": 0.0, "burnt_c": 0.0,
                        "born": born, "died": 0, "eggs": 0.0, "settled": 0.0}]
                })
            )
        };
        std::fs::write(dir.join("measurements-day-000001.jsonl"), make_row(1, 50)).unwrap();
        std::fs::write(dir.join("measurements-day-000002.jsonl"), make_row(2, 999)).unwrap();
        let cache = LivingCache::new();
        w.step = 3 * STEPS_PER_DAY;
        let first = with_history(world_part(&w), &dir, w.step, &cache);
        let born1 = first["animals"].as_array().unwrap().iter().find(|a| a["name"] == "tisbe").unwrap()["delta_30d"]["born"].as_u64().unwrap();
        assert_eq!(born1, 1049);
        cache.clear();
        w.step = 2 * STEPS_PER_DAY - 10;
        let second = with_history(world_part(&w), &dir, w.step, &cache);
        let born2 = second["animals"].as_array().unwrap().iter().find(|a| a["name"] == "tisbe").unwrap()["delta_30d"]["born"].as_u64().unwrap();
        assert_eq!(born2, 50, "day 2 from abandoned timeline must not leak after rollback");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn living_handles_same_day_rollback_rerun() {
        let dir = scratch("same_day_rollback");
        let mut w = crate::test_world::small(3, 0);
        // Timeline 1 runs to step 500 with 2 Extinct events; then rolls back to step 100 and
        // re-runs to step 300 with 0 Extinct events.
        let d0 = format!(
            "{}\n{}\n{}\n{}\n",
            json!({"step": 100, "kind": "event", "event": {"Extinct": {"id": 1, "step": 100}}}),
            json!({"step": 500, "kind": "event", "event": {"Extinct": {"id": 2, "step": 500}}}),
            json!({"step": 100, "kind": "strains", "strains": [{"id": 1, "abilities": 16u8, "pool_c": 0.05, "pore_c": 0.0}]}),
            json!({"step": 300, "kind": "strains", "strains": [{"id": 1, "abilities": 16u8, "pool_c": 0.06, "pore_c": 0.0}]}),
        );
        std::fs::write(dir.join("measurements-day-000000.jsonl"), d0).unwrap();
        let cache = LivingCache::new();
        w.step = 300;
        let out = with_history(world_part(&w), &dir, w.step, &cache);
        assert_eq!(out["microbe_events_30d"]["died"], 0, "abandoned timeline events must be dropped");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn day_0_coral_events_are_not_double_counted_with_day_1_species_day() {
        let dir = scratch("day0_no_double");
        let mut w = crate::test_world::small(3, 0);
        // Day 0 has a CoralAdded + CoralDied event (no species_day row yet).
        let d0 = format!(
            "{}\n{}\n{}\n",
            json!({"step": 10, "kind": "corals", "colonies": [
                {"id": 1, "species": "pocillopora_damicornis", "alive": true, "cells": 20, "host_c": 0.01, "sym_c": 0.002, "reserve_c": 0.001}
            ]}),
            json!({"step": 100, "kind": "event", "event": {"CoralDied": {"id": 1, "step": 100, "cause": "starved"}}}),
            json!({"step": 200, "kind": "event", "event": {"Born": {"id": 99, "parent": 1, "step": 200, "abilities": 16u8}}}),
        );
        std::fs::write(dir.join("measurements-day-000000.jsonl"), d0).unwrap();
        // Day 1 starts at step 8640 with species_day carrying Day 0's `species_yesterday` (`died: 1`).
        let d1 = format!(
            "{}\n",
            json!({
                "step": STEPS_PER_DAY, "day": 1, "kind": "species_day",
                "corals": [{"name": "pocillopora_damicornis", "colonies": 0, "dead_colonies": 1, "adrift": 0,
                    "cells": 0, "patches": 0, "carbon_c": 0.0, "skeleton_mol": 0.0,
                    "fixed_c": 0.0, "burnt_c": 0.0, "eaten_c": 0.0, "spawned": 0, "split": 0, "died": 1}],
                "animals": [],
                "microbes": [{"group": "phototrophs", "strains": 2, "carbon_c": 0.1, "pool_c": 0.01}]
            })
        );
        std::fs::write(dir.join("measurements-day-000001.jsonl"), d1).unwrap();
        let cache = LivingCache::new();
        w.step = STEPS_PER_DAY + 60;
        let out = with_history(world_part(&w), &dir, w.step, &cache);
        let poc = out["corals"].as_array().unwrap().iter().find(|c| c["name"] == "pocillopora_damicornis").unwrap();
        assert_eq!(poc["delta_30d"]["died"], 1, "Day 0 death must not be counted twice");
        let photo = out["microbes"].as_array().unwrap().iter().find(|m| m["group"] == "phototrophs").unwrap();
        assert_eq!(photo["delta_30d"]["born"], 1);
        assert_eq!(photo["delta_30d"]["days"], 1, "Born event must not synthesize a 0.0 carbon Day 0 baseline");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_moult_is_no_dead_crab() {
        let mut w = crate::test_world::small(3, 0);
        let mut f = reef_core::animal::Forager::of(&w.animals.defs[5].clone(), 5, 99);
        let c = f.crab.as_mut().unwrap();
        let father = Box::new(c.genome.clone());
        c.brood = Some(reef_core::animal::crab::Brood { eggs: 9.0, c_each: 1e-7, left_s: 60.0, father });
        w.animals.foragers = vec![f];
        w.animals.shells.push(reef_core::animal::EmptyShell {
            species: 5,
            layer: reef_core::animal::Layer3::Rock,
            x: 10.0,
            y: 10.0,
            shell_mol: 1.0e-4,
        });
        let out = world_part(&w);
        let crab = out["animals"].as_array().unwrap().iter().find(|a| a["name"] == "crab").unwrap();
        assert_eq!((crab["shells"].as_u64(), crab["shed_shells"].as_u64()), (Some(0), Some(1)));
        assert_eq!(crab["reproduction"]["brooding"], 1);
    }

    #[test]
    fn resting_male_trochus_reports_resting_and_not_brooding_and_exposes_shells() {
        let mut w = crate::test_world::small(3, 0);
        w.animals.foragers.clear();
        let def = w.animals.defs[1].clone();
        let mut f = reef_core::animal::Forager::of(&def, 1, 99);
        f.a.female = false;
        f.a.brood_s = 3600.0;
        w.animals.foragers.push(f);
        w.animals.shells.push(reef_core::animal::EmptyShell {
            species: 1,
            layer: reef_core::animal::Layer3::Rock,
            x: 10.0,
            y: 10.0,
            shell_mol: 0.02,
        });
        let out = world_part(&w);
        let trochus = out["animals"].as_array().unwrap().iter().find(|a| a["name"] == "trochus").unwrap();
        assert_eq!(trochus["reproduction"]["brooding"], 0);
        assert_eq!(trochus["reproduction"]["resting"], 1);
        assert_eq!(trochus["shells"], 1);
        assert_eq!(out["shells"].as_array().unwrap().len(), 1);
    }
}
