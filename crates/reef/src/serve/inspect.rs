//! The lens, the strain inspector, the equipment and the history of readings.

use std::path::Path;

use reef_core::World;
use reef_core::config::{Layer, STEPS_PER_DAY};
use reef_core::coral::brain::{INPUT_NAMES, OUTPUT_NAMES};
use reef_core::fields::Field;
use reef_core::grid::CellKind;
use reef_core::light::{LightField, N_BANDS, band_centre_nm};
use reef_core::strain::{Ability, Strain};
use serde_json::{Value, json};

/// What a viewer can ask about.
#[derive(Clone, Debug)]
pub enum Question {
    Cell {
        x: usize,
        y: usize,
    },
    Strain {
        id: u32,
    },
    /// A coral colony by id.
    Colony {
        id: u32,
    },
    /// A coral patch: a fine cell of a layer.
    Patch {
        layer: Layer,
        x: usize,
        y: usize,
    },
    /// A rectangle of cells for the lens: `w` and `h` from 1 to `MAX_REGION`.
    Region {
        x: usize,
        y: usize,
        w: usize,
        h: usize,
    },
    /// The equipment's settings.
    Equipment,
}

/// The widest and tallest region one question may ask for, in cells.
pub const MAX_REGION: usize = 48;
/// Strains listed per cell of a region, densest first.
const REGION_STRAINS: usize = 3;

/// Why a question could not be answered; the HTTP layer maps these to 404 and 400.
#[derive(Clone, Debug, PartialEq)]
pub enum InspectError {
    NotFound(String),
    BadRequest(String),
    /// Something went wrong on our side, such as an unreadable log file.
    Internal(String),
}

/// Most tank days one history request may span.
const MAX_DAYS: u64 = 60;
/// Most points one history answer holds.
const MAX_POINTS: usize = 2000;

/// Fields of a `chem` row besides the dissolved ones.
const DERIVED_FIELDS: [&str; 4] = ["ph", "omega_arag", "temp_c", "par_surface"];

/// Answers a question from the world as it stands. Reads only. `fast_forward` says whether a
/// fast forward is running, which the equipment answer passes on.
pub fn answer(world: &World, q: &Question, fast_forward: bool) -> Result<Value, InspectError> {
    match *q {
        Question::Cell { x, y } => cell(world, x, y),
        Question::Strain { id } => strain(world, id),
        Question::Colony { id } => colony(world, id),
        Question::Patch { layer, x, y } => patch(world, layer, x, y),
        Question::Region { x, y, w, h } => region(world, x, y, w, h),
        Question::Equipment => equipment(world, fast_forward),
    }
}

/// The densest living strains of each cell of a rectangle, clipped to the tank: `null` for
/// water, else up to three `[id, mol_c]`, densest first (ties by id), as `cell` orders them;
/// for rock, those of its surface (`grid.slot` is the surface), never of its inside.
/// The size is judged before the place: 0 or above `MAX_REGION` is a bad request; a corner
/// outside the tank is not found.
fn region(world: &World, x: usize, y: usize, w: usize, h: usize) -> Result<Value, InspectError> {
    if !(1..=MAX_REGION).contains(&w) || !(1..=MAX_REGION).contains(&h) {
        return Err(InspectError::BadRequest(format!("w and h must be between 1 and {MAX_REGION}")));
    }
    let g = &world.grid;
    if x >= g.w || y >= g.h {
        return Err(InspectError::NotFound(format!("no cell at ({x}, {y})")));
    }
    let (w, h) = (w.min(g.w - x), h.min(g.h - y));
    let mut cells = Vec::with_capacity(w * h);
    for cy in y..y + h {
        for cx in x..x + w {
            let Some(slot) = g.slot(cx, cy) else {
                cells.push(Value::Null);
                continue;
            };
            let mut here: Vec<(u32, f64)> =
                world.reg.strains.iter().map(|s| (s.id, s.pore_c[slot])).filter(|(_, c)| *c > 0.0).collect();
            here.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            here.truncate(REGION_STRAINS);
            cells.push(json!(here.iter().map(|(id, c)| json!([id, c])).collect::<Vec<_>>()));
        }
    }
    Ok(json!({ "x": x, "y": y, "w": w, "h": h, "cells": cells }))
}

/// The equipment as the world holds it, with the tank's UTC offset and whether a fast forward
/// runs it now (its own maintenance rules, not the key holder's settings).
fn equipment(world: &World, fast_forward: bool) -> Result<Value, InspectError> {
    let mut v = serde_json::to_value(&world.equip)
        .map_err(|e| InspectError::Internal(format!("the equipment does not serialise: {e}")))?;
    v["utc_offset_minutes"] = json!(world.clock.utc_offset_min);
    v["fast_forward"] = json!(fast_forward);
    Ok(v)
}

fn cell(world: &World, x: usize, y: usize) -> Result<Value, InspectError> {
    let g = &world.grid;
    if x >= g.w || y >= g.h {
        return Err(InspectError::NotFound(format!("no cell at ({x}, {y})")));
    }
    let Some(slot) = g.slot(x, y) else {
        let cells = world.light_cells();
        let light = &cells.cell[y * g.w + x];
        return Ok(json!({
            "x": x, "y": y, "kind": "water",
            "light": light.iter().map(|v| *v as f64).collect::<Vec<_>>(),
            "band_nm": (0..N_BANDS).map(band_centre_nm).collect::<Vec<_>>(),
            "par": LightField::par(light),
        }));
    };
    let vol = world.volumes();
    let (pore, strains) = slot_readings(world, slot, vol.pore_water_m3[slot]);
    let kind = if g.kind(x, y) == CellKind::Rock { "rock" } else { "sand" };
    let mut v = json!({ "x": x, "y": y, "kind": kind, "pore": pore, "strains": strains });
    // a rock cell: the keys above are its surface's; the inside follows in the same form
    if let Some(inside) = g.inside_of(slot) {
        let (pore, strains) = slot_readings(world, inside, vol.pore_water_m3[inside]);
        v["inside"] = json!({ "pore": pore, "strains": strains });
    }
    Ok(v)
}

/// Concentrations of every field in a slot, mol per m³ of the slot's own `water_m3`, and its
/// living strains, `{"id","mol_c"}` densest first (ties by id).
fn slot_readings(world: &World, slot: usize, water_m3: f64) -> (Value, Value) {
    let mut pore = serde_json::Map::new();
    for f in Field::ALL {
        pore.insert(f.name().into(), json!(world.pore.f[f as usize][slot] / water_m3));
    }
    let mut strains: Vec<(u32, f64)> =
        world.reg.strains.iter().map(|s| (s.id, s.pore_c[slot])).filter(|(_, c)| *c > 0.0).collect();
    strains.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let strains: Vec<Value> = strains.iter().map(|(id, c)| json!({ "id": id, "mol_c": c })).collect();
    (Value::Object(pore), json!(strains))
}

fn layer_name(layer: Layer) -> &'static str {
    match layer {
        Layer::Rock => "rock",
        Layer::Front => "front",
    }
}

/// A coral colony: what it is, its stores, the flow round it and the mean of what its living
/// patches sense and answer (empty for a dead colony).
fn colony(world: &World, id: u32) -> Result<Value, InspectError> {
    let i = world
        .corals
        .colonies
        .iter()
        .position(|c| c.id == id)
        .ok_or_else(|| InspectError::NotFound(format!("no colony {id}")))?;
    let c = &world.corals.colonies[i];
    let sp = &world.corals.species[c.species as usize];
    let patches: Vec<(usize, usize)> =
        c.cells.iter().filter(|cell| cell.host_c > 0.0).map(|cell| (cell.x as usize, cell.y as usize)).collect();
    let (mut mean_in, mut mean_out) = (Vec::new(), Vec::new());
    if c.alive {
        let views: Vec<_> = patches.iter().filter_map(|(x, y)| world.patch_view(c.id, *x, *y)).collect();
        if !views.is_empty() {
            let n = views.len() as f32;
            mean_in = (0..INPUT_NAMES.len()).map(|k| views.iter().map(|v| v.0[k]).sum::<f32>() / n).collect();
            mean_out = (0..OUTPUT_NAMES.len()).map(|k| views.iter().map(|v| v.1[k]).sum::<f32>() / n).collect();
        }
    }
    let host: f64 = c.cells.iter().map(|cell| cell.host_c).sum();
    let sym: f64 = c.cells.iter().map(|cell| cell.sym_c).sum();
    let flow = world.colony_current(i);
    Ok(json!({
        "id": c.id,
        "species": sp.name,
        "latin": sp.latin,
        "form": c.form,
        "layer": layer_name(c.layer),
        "alive": c.alive,
        "cells": c.cells.len(),
        "patches": patches.len(),
        "born_step": c.born_step,
        "age_days": world.step.saturating_sub(c.born_step) as f64 / STEPS_PER_DAY as f64,
        "parent": c.parent,
        "depth_m": c.depth_m,
        "tissue_c": c.tissue_c(),
        "reserve_c": c.reserve_c,
        "skeleton_mol": c.skeleton_mol,
        "sym_per_host": if host > 0.0 { sym / host } else { 0.0 },
        "flow": flow,
        "mean_inputs": mean_in,
        "mean_outputs": mean_out,
        "input_names": INPUT_NAMES,
        "output_names": OUTPUT_NAMES,
    }))
}

/// One coral patch (a fine cell of a layer): its light, its tissue per m² of its face and
/// what its network senses and answers. A cell inside a branch or of a dead colony has no
/// tissue: its tissue values are 0 and `inputs` and `outputs` are empty.
fn patch(world: &World, layer: Layer, x: usize, y: usize) -> Result<Value, InspectError> {
    let occ = &world.corals.occ[layer as usize];
    if x >= occ.w || y >= occ.h {
        return Err(InspectError::NotFound(format!("no cell at ({x}, {y})")));
    }
    let found = world.corals.colonies.iter().enumerate().find_map(|(i, c)| {
        if c.layer != layer {
            return None;
        }
        let k = c.cells.iter().position(|cell| (cell.x as usize, cell.y as usize) == (x, y))?;
        Some((i, k))
    });
    let Some((i, k)) = found else {
        return Err(InspectError::NotFound(format!("no coral at ({x}, {y})")));
    };
    let c = &world.corals.colonies[i];
    let cell = &c.cells[k];
    let area = c.patch_area_m2(&world.corals.species[c.species as usize]);
    let light = world.face_light(i)[k];
    let view = if cell.host_c > 0.0 { world.patch_view(c.id, cell.x as usize, cell.y as usize) } else { None };
    let live = view.is_some();
    let tissue = |v: f64| if live && area > 0.0 { v / area } else { 0.0 };
    Ok(json!({
        "layer": layer_name(layer),
        "x": x,
        "y": y,
        "colony": c.id,
        "alive": c.alive,
        "light": light.iter().map(|v| *v as f64).collect::<Vec<_>>(),
        "par": LightField::par(&light),
        "ext": cell.ext,
        "pulse": cell.pulse,
        "sym_c_m2": tissue(cell.sym_c),
        "host_c_m2": tissue(cell.host_c),
        "stress": if live { cell.stress } else { 0.0 },
        "touch": if live { cell.touch } else { 0.0 },
        "light_mean": if live { cell.light_mean } else { 0.0 },
        "inputs": view.map(|v| v.0.to_vec()).unwrap_or_default(),
        "outputs": view.map(|v| v.1.to_vec()).unwrap_or_default(),
    }))
}

fn strain(world: &World, id: u32) -> Result<Value, InspectError> {
    let s: &Strain = world
        .reg
        .strains
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| InspectError::NotFound(format!("no living strain {id}")))?;
    let abilities: Vec<String> = Ability::ALL.iter().filter(|a| s.has(**a)).map(|a| format!("{a:?}")).collect();
    // Ancestors, nearest first, up to the seed; at most as many as there are records, so that
    // records that point in a circle cannot hold the simulation thread.
    let mut descent = Vec::new();
    let mut next = s.parent;
    while let Some(pid) = next
        && descent.len() < world.reg.ancestors.len()
    {
        let Some(rec) = world.reg.ancestors.iter().find(|r| r.id == pid) else { break };
        descent.push(json!({ "id": rec.id, "born_step": rec.born_step, "abilities": rec.abilities }));
        next = rec.parent;
    }
    // What the network senses and says in the open water, as the world works it out.
    let x = world.pool_inputs(s);
    let out = s.net.eval(&x);
    let total = s.total_c();
    Ok(json!({
        "id": s.id,
        "parent": s.parent,
        "born_step": s.born_step,
        "abilities": abilities,
        "pigment": format!("{:?}", s.pigment),
        "descent": descent,
        "total_c": total,
        "pool_c": s.pool_c,
        "open_water_share": if total > 0.0 { s.pool_c / total } else { 0.0 },
        "inputs": x.to_vec(),
        "outputs": out.to_vec(),
        "weights": { "w1": s.net.w1, "b1": s.net.b1, "w2": s.net.w2, "b2": s.net.b2 },
    }))
}

/// The named field of the `chem` rows for tank days `from_day..=to_day`, thinned evenly.
///
/// The log only appends, so after a rollback, a stopped fast forward or a restart after a kill
/// it holds steps more than once, and steps of a timeline that no longer holds. The rows are read
/// in file order (day files in day order, each from the top); a row whose step is not above the
/// last point kept takes the place of every kept point from its step on (the latest written
/// wins), and rows above `current_step`, the tank's step now, are left out.
pub fn history(
    log_dir: &Path,
    field: &str,
    from_day: u64,
    to_day: u64,
    current_step: u64,
) -> Result<Value, InspectError> {
    if !Field::ALL.iter().any(|f| f.name() == field) && !DERIVED_FIELDS.contains(&field) {
        return Err(InspectError::BadRequest(format!("unknown field {field}")));
    }
    if from_day > to_day {
        return Err(InspectError::BadRequest("from_day is after to_day".into()));
    }
    if to_day - from_day >= MAX_DAYS {
        return Err(InspectError::BadRequest(format!("at most {MAX_DAYS} days")));
    }
    let mut points: Vec<(u64, f64)> = Vec::new();
    for day in from_day..=to_day {
        let path = log_dir.join(format!("measurements-day-{day:06}.jsonl"));
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(InspectError::Internal(format!("cannot read {}: {e}", path.display()))),
        };
        for line in text.lines() {
            // Cheap test first: most rows are not chem rows.
            if !line.contains("\"chem\"") {
                continue;
            }
            let Ok(row) = serde_json::from_str::<Value>(line) else { continue };
            if row["kind"] != "chem" {
                continue;
            }
            if let (Some(step), Some(v)) = (row["step"].as_u64(), row[field].as_f64()) {
                if step > current_step {
                    continue;
                }
                while points.last().is_some_and(|(kept, _)| *kept >= step) {
                    points.pop();
                }
                points.push((step, v));
            }
        }
    }
    let n = points.len();
    let thinned: Vec<Value> = if n <= MAX_POINTS {
        points.iter().map(|(s, v)| json!([s, v])).collect()
    } else {
        (0..MAX_POINTS)
            .map(|i| {
                let (s, v) = points[i * (n - 1) / (MAX_POINTS - 1)];
                json!([s, v])
            })
            .collect()
    };
    Ok(json!({ "field": field, "points": thinned }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use reef_core::strain::LineageRecord;

    fn world(seed: u64) -> World {
        crate::test_world::small(seed, 0)
    }

    fn first_cell(w: &World, kind: CellKind, with_strains: usize) -> (usize, usize) {
        for slot in 0..w.grid.n_porous() {
            let (x, y) = w.grid.slot_xy(slot);
            let n = w.reg.strains.iter().filter(|s| s.pore_c[slot] > 0.0).count();
            if w.grid.kind(x, y) == kind && n >= with_strains {
                return (x, y);
            }
        }
        panic!("no such cell");
    }

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("reef-inspect-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_question_can_cross_threads() {
        fn is_send<T: Send + Clone + std::fmt::Debug>() {}
        is_send::<Question>();
    }

    #[test]
    fn a_rock_cell_lists_its_strains_densest_first() {
        let w = world(7);
        let (x, y) = first_cell(&w, CellKind::Rock, 2);
        let v = answer(&w, &Question::Cell { x, y }, false).unwrap();
        assert_eq!(v["kind"], "rock");
        for f in Field::ALL {
            assert!(v["pore"][f.name()].is_number(), "pore lacks {}", f.name());
        }
        let list = v["strains"].as_array().unwrap();
        assert!(list.len() >= 2);
        let carbon: Vec<f64> = list.iter().map(|s| s["mol_c"].as_f64().unwrap()).collect();
        assert!(carbon.windows(2).all(|p| p[0] >= p[1]), "not densest first: {carbon:?}");
        assert!(carbon.iter().all(|c| *c > 0.0));
        assert!(list[0]["id"].is_u64());
    }

    /// Strain ids and carbon of a `strains` list.
    fn listed(v: &Value) -> Vec<(u64, f64)> {
        v.as_array().unwrap().iter().map(|s| (s["id"].as_u64().unwrap(), s["mol_c"].as_f64().unwrap())).collect()
    }

    #[test]
    fn a_rock_cell_reports_surface_and_inside() {
        let mut w = world(7);
        let (surface, inside) = w.grid.inside_pairs()[0];
        let (surface, inside) = (surface as usize, inside as usize);
        let (x, y) = w.grid.slot_xy(surface);
        assert_eq!(w.grid.kind(x, y), CellKind::Rock);
        for s in &mut w.reg.strains {
            s.pore_c[surface] = 0.0;
            s.pore_c[inside] = 0.0;
        }
        let (a, b) = (w.reg.strains[0].id as u64, w.reg.strains[1].id as u64);
        w.reg.strains[0].pore_c[surface] = 2e-9;
        w.reg.strains[1].pore_c[surface] = 1e-9;
        w.reg.strains[1].pore_c[inside] = 5e-9;
        let vol = w.volumes();
        // different amounts, so that a surface read as the inside would show
        w.pore.f[Field::O2 as usize][surface] = 0.2 * vol.pore_water_m3[surface];
        w.pore.f[Field::O2 as usize][inside] = 0.01 * vol.pore_water_m3[inside];
        w.pore.f[Field::No3 as usize][inside] = 3e-3 * vol.pore_water_m3[inside];
        let v = answer(&w, &Question::Cell { x, y }, false).unwrap();
        assert_eq!(v["kind"], "rock");
        // the surface, per m³ of the surface's own water, as before
        assert!((v["pore"]["O2"].as_f64().unwrap() - 0.2).abs() < 1e-12, "{v}");
        assert_eq!(listed(&v["strains"]), vec![(a, 2e-9), (b, 1e-9)]);
        // the inside, per m³ of the inside's own water
        let ins = &v["inside"];
        assert!(ins.is_object(), "{v}");
        for f in Field::ALL {
            let want = w.pore.f[f as usize][inside] / vol.pore_water_m3[inside];
            assert_eq!(ins["pore"][f.name()].as_f64().unwrap(), want, "{}", f.name());
        }
        assert!((ins["pore"]["O2"].as_f64().unwrap() - 0.01).abs() < 1e-12);
        assert!((ins["pore"]["No3"].as_f64().unwrap() - 3e-3).abs() < 1e-12);
        assert_eq!(listed(&ins["strains"]), vec![(b, 5e-9)]);
        // sand and water have no inside
        let (sx, sy) = first_cell(&w, CellKind::Sand, 0);
        let sand = answer(&w, &Question::Cell { x: sx, y: sy }, false).unwrap();
        assert_eq!(sand["kind"], "sand");
        assert!(sand.get("inside").is_none(), "{sand}");
        let water = answer(&w, &Question::Cell { x: 5, y: 0 }, false).unwrap();
        assert!(water.get("inside").is_none(), "{water}");
    }

    #[test]
    fn the_lens_shows_the_surface() {
        let mut w = world(7);
        let (surface, inside) = w.grid.inside_pairs()[0];
        let (surface, inside) = (surface as usize, inside as usize);
        let (x, y) = w.grid.slot_xy(surface);
        for s in &mut w.reg.strains {
            s.pore_c[surface] = 0.0;
            s.pore_c[inside] = 0.0;
        }
        let id = w.reg.strains[2].id as u64;
        w.reg.strains[2].pore_c[inside] = 1e-6;
        let v = answer(&w, &region(x, y, 1, 1), false).unwrap();
        assert_eq!(v["cells"], json!([[]]), "what lives inside the rock is not on the lens");
        w.reg.strains[2].pore_c[surface] = 1e-9;
        let v = answer(&w, &region(x, y, 1, 1), false).unwrap();
        assert_eq!(v["cells"], json!([[[id, 1e-9]]]));
    }

    #[test]
    fn a_water_cell_reports_light() {
        let w = world(7);
        let v = answer(&w, &Question::Cell { x: 5, y: 0 }, false).unwrap();
        assert_eq!(v["kind"], "water");
        assert_eq!(v["light"].as_array().unwrap().len(), N_BANDS);
        assert_eq!(v["band_nm"].as_array().unwrap().len(), N_BANDS);
        assert!(v["par"].as_f64().unwrap() >= 0.0);
    }

    #[test]
    fn a_cell_outside_the_tank_is_not_found() {
        let w = world(7);
        for (x, y) in [(w.grid.w, 0), (0, w.grid.h), (usize::MAX, usize::MAX)] {
            assert!(matches!(answer(&w, &Question::Cell { x, y }, false), Err(InspectError::NotFound(_))));
        }
    }

    #[test]
    fn a_strain_reports_its_line_of_descent() {
        let mut w = world(7);
        let mut child = w.reg.strains[4].clone();
        child.id = w.reg.next_id;
        child.parent = Some(4);
        child.born_step = 100;
        let mut grand = child.clone();
        grand.id = child.id + 1;
        grand.parent = Some(child.id);
        grand.born_step = 200;
        for s in [&child, &grand] {
            w.reg.ancestors.push(LineageRecord {
                id: s.id,
                parent: s.parent,
                born_step: s.born_step,
                abilities: s.abilities,
            });
        }
        let (gid, cid) = (grand.id, child.id);
        w.reg.next_id += 2;
        w.reg.strains.push(child);
        w.reg.strains.push(grand);

        let v = answer(&w, &Question::Strain { id: gid }, false).unwrap();
        let chain: Vec<u64> = v["descent"].as_array().unwrap().iter().map(|r| r["id"].as_u64().unwrap()).collect();
        assert_eq!(chain, vec![cid as u64, 4], "ends at the seed");
        assert_eq!(v["parent"], cid);
        assert_eq!(v["born_step"], 200);
        assert!(v["abilities"].as_array().unwrap().iter().any(|a| a == "Photo"));
        assert_eq!(v["pigment"], "Brown");
        assert_eq!(v["inputs"].as_array().unwrap().len(), reef_core::net::N_IN);
        assert_eq!(v["outputs"].as_array().unwrap().len(), reef_core::net::N_OUT);
        assert_eq!(v["weights"]["w1"].as_array().unwrap().len(), reef_core::net::N_HID);
        assert!(v["total_c"].as_f64().unwrap() > 0.0);
        let share = v["open_water_share"].as_f64().unwrap();
        assert!((0.0..=1.0).contains(&share));

        let seed = answer(&w, &Question::Strain { id: 4 }, false).unwrap();
        assert!(seed["descent"].as_array().unwrap().is_empty());
    }

    #[test]
    fn ancestor_records_in_a_circle_end_the_walk() {
        let mut w = world(7);
        let id = w.reg.strains[4].id;
        let (a, b) = (w.reg.next_id, w.reg.next_id + 1);
        w.reg.strains[4].parent = Some(a);
        for (me, parent) in [(a, b), (b, a)] {
            w.reg.ancestors.push(LineageRecord { id: me, parent: Some(parent), born_step: 1, abilities: 0 });
        }
        let v = answer(&w, &Question::Strain { id }, false).unwrap();
        assert!(v["descent"].as_array().unwrap().len() <= w.reg.ancestors.len());
    }

    #[test]
    fn a_strain_answer_shows_what_the_world_feeds_its_network() {
        let mut w = world(7);
        w.shift_clock(12 * 3600); // lamp on
        w.step();
        assert!(LightField::par(&w.pool_light()) > 0.0, "the light is on");
        for id in [3, 4] {
            let v = answer(&w, &Question::Strain { id }, false).unwrap();
            let s = w.reg.strains.iter().find(|s| s.id == id).unwrap();
            let x = w.pool_inputs(s);
            let out = s.net.eval(&x);
            let got =
                |k: &str| -> Vec<f32> { v[k].as_array().unwrap().iter().map(|n| n.as_f64().unwrap() as f32).collect() };
            assert_eq!(got("inputs"), x.to_vec());
            assert_eq!(got("outputs"), out.to_vec());
        }
    }

    #[test]
    fn an_extinct_strain_is_not_found() {
        let mut w = world(7);
        w.reg.strains.retain(|s| s.id != 3); // its record stays among the ancestors
        assert!(matches!(answer(&w, &Question::Strain { id: 3 }, false), Err(InspectError::NotFound(_))));
        assert!(matches!(answer(&w, &Question::Strain { id: 999 }, false), Err(InspectError::NotFound(_))));
    }

    fn write_day(dir: &Path, day: u64, steps: std::ops::Range<u64>) {
        let mut text = String::new();
        for step in steps {
            text.push_str(&json!({ "step": step, "kind": "chem", "O2": step as f64 * 0.5, "ph": 8.1 }).to_string());
            text.push('\n');
            text.push_str(&json!({ "step": step, "kind": "strains", "strains": [] }).to_string());
            text.push('\n');
        }
        std::fs::write(dir.join(format!("measurements-day-{day:06}.jsonl")), text).unwrap();
    }

    #[test]
    fn history_returns_at_most_two_thousand_points_in_step_order() {
        let dir = temp_dir("history");
        write_day(&dir, 0, 0..1440);
        write_day(&dir, 1, 8640..10080);
        // day 2 is missing and skipped
        write_day(&dir, 3, 25920..27360);
        let v = history(&dir, "O2", 0, 3, u64::MAX).unwrap();
        assert_eq!(v["field"], "O2");
        let pts = v["points"].as_array().unwrap();
        assert_eq!(pts.len(), MAX_POINTS);
        let steps: Vec<u64> = pts.iter().map(|p| p[0].as_u64().unwrap()).collect();
        assert!(steps.windows(2).all(|p| p[0] < p[1]));
        assert_eq!(steps[0], 0);
        assert_eq!(*steps.last().unwrap(), 27359);
        assert_eq!(pts[10][1].as_f64().unwrap(), steps[10] as f64 * 0.5);
        // few points are passed through whole
        let small = history(&dir, "ph", 1, 1, u64::MAX).unwrap();
        assert_eq!(small["points"].as_array().unwrap().len(), 1440);
        // a range with no files is empty, not an error
        assert!(history(&dir, "O2", 10, 12, u64::MAX).unwrap()["points"].as_array().unwrap().is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Appends chem rows every sixth step of `steps` to the file of `day`, each with O2 `value`.
    fn append_rows(dir: &Path, day: u64, steps: std::ops::Range<u64>, value: f64) {
        use std::io::Write;
        let path = dir.join(format!("measurements-day-{day:06}.jsonl"));
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
        for step in steps.filter(|s| s % 6 == 0) {
            writeln!(f, "{}", json!({ "step": step, "kind": "chem", "O2": value })).unwrap();
        }
    }

    fn points(v: &Value) -> Vec<(u64, f64)> {
        v["points"].as_array().unwrap().iter().map(|p| (p[0].as_u64().unwrap(), p[1].as_f64().unwrap())).collect()
    }

    #[test]
    fn history_after_a_rollback_keeps_only_the_timeline_that_holds() {
        let dir = temp_dir("rolled-back");
        // the tank ran to day 1, was rolled back to step 6000 and ran on to step 6601
        append_rows(&dir, 0, 0..8640, 1.0);
        append_rows(&dir, 1, 8640..9000, 1.0);
        append_rows(&dir, 0, 6000..6601, 2.0);
        let pts = points(&history(&dir, "O2", 0, 1, 6601).unwrap());
        assert!(pts.windows(2).all(|p| p[0].0 < p[1].0), "in step order, each step once");
        assert_eq!(pts.last().unwrap().0, 6600, "nothing of the abandoned timeline above the tank's step");
        assert!(pts.iter().all(|(s, v)| *v == if *s < 6000 { 1.0 } else { 2.0 }), "the latest written wins");
        assert_eq!(pts.len(), 6601usize.div_ceil(6));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn history_after_re_logged_steps_has_each_step_once() {
        let dir = temp_dir("re-logged");
        // killed at step 180 after a save at step 60: steps 60 to 180 are logged again
        append_rows(&dir, 0, 0..180, 1.0);
        append_rows(&dir, 0, 60..240, 2.0);
        let pts = points(&history(&dir, "O2", 0, 0, 240).unwrap());
        let steps: Vec<u64> = pts.iter().map(|p| p.0).collect();
        assert_eq!(steps, (0..240).step_by(6).collect::<Vec<u64>>());
        assert!(pts.iter().all(|(s, v)| *v == if *s < 60 { 1.0 } else { 2.0 }));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn history_of_an_unknown_field_is_bad_request() {
        let dir = temp_dir("field");
        for f in ["nope", "step", "kind", ""] {
            assert!(matches!(history(&dir, f, 0, 0, u64::MAX), Err(InspectError::BadRequest(_))), "{f}");
        }
        for f in ["O2", "DomLC", "ph", "omega_arag", "temp_c", "par_surface"] {
            assert!(history(&dir, f, 0, 0, u64::MAX).is_ok(), "{f}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_range_over_sixty_days_or_reversed_is_bad_request() {
        let dir = temp_dir("range");
        assert!(history(&dir, "O2", 0, 59, u64::MAX).is_ok());
        assert!(matches!(history(&dir, "O2", 0, 60, u64::MAX), Err(InspectError::BadRequest(_))));
        assert!(matches!(history(&dir, "O2", 5, 4, u64::MAX), Err(InspectError::BadRequest(_))));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn history_reads_what_the_log_writer_wrote() {
        let dir = temp_dir("writer");
        let mut w = world(3);
        let mut log = reef_core::LogWriter::open(&dir).unwrap();
        for _ in 0..60 {
            let events = w.drain_events();
            log.record(&w, &events).unwrap();
            w.step();
        }
        drop(log);
        let v = history(&dir, "Tan", 0, 0, u64::MAX).unwrap();
        assert_eq!(v["points"].as_array().unwrap().len(), 10);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn inspecting_does_not_change_the_tank() {
        let mut a = world(7);
        let b = world(7);
        for _ in 0..5 {
            a.step();
        }
        let mut b = b;
        for _ in 0..5 {
            b.step();
        }
        let (rx, ry) = first_cell(&a, CellKind::Rock, 1);
        for i in 0..20usize {
            let _ = answer(&a, &Question::Cell { x: rx, y: ry }, false);
            let _ = answer(&a, &Question::Cell { x: i * 3, y: i }, false);
            let _ = answer(&a, &Question::Strain { id: (i % 8) as u32 }, false);
            let _ =
                answer(&a, &Question::Region { x: rx.saturating_sub(i), y: ry.saturating_sub(i), w: 48, h: 48 }, false);
            let _ = answer(&a, &Question::Equipment, false);
        }
        assert_eq!(a.to_bytes(), b.to_bytes());
        a.step();
        b.step();
        assert_eq!(a.to_bytes(), b.to_bytes());
    }

    /// A rock or sand cell with water above it and at least `with_strains` strains.
    fn edge_cell(w: &World, with_strains: usize) -> (usize, usize) {
        for slot in 0..w.grid.n_porous() {
            let n = w.reg.strains.iter().filter(|s| s.pore_c[slot] > 0.0).count();
            if w.grid.open_above(slot) && n >= with_strains {
                return w.grid.slot_xy(slot);
            }
        }
        panic!("no such cell");
    }

    fn region(x: usize, y: usize, w: usize, h: usize) -> Question {
        Question::Region { x, y, w, h }
    }

    #[test]
    fn a_region_lists_the_densest_strains_per_cell() {
        let w = world(7);
        let (ex, ey) = edge_cell(&w, 4);
        let (x0, y0) = (ex - 3, ey - 3);
        let v = answer(&w, &region(x0, y0, 7, 7), false).unwrap();
        assert_eq!(
            (v["x"].as_u64(), v["y"].as_u64(), v["w"].as_u64(), v["h"].as_u64()),
            (Some(x0 as u64), Some(y0 as u64), Some(7), Some(7))
        );
        let cells = v["cells"].as_array().unwrap();
        assert_eq!(cells.len(), 49);
        let (mut water, mut porous) = (0, 0);
        for (i, c) in cells.iter().enumerate() {
            let (x, y) = (x0 + i % 7, y0 + i / 7);
            let Some(slot) = w.grid.slot(x, y) else {
                assert!(c.is_null(), "water at ({x}, {y}): {c}");
                water += 1;
                continue;
            };
            porous += 1;
            // the same strains, in the same order, as the cell answer, cut at three
            let whole = answer(&w, &Question::Cell { x, y }, false).unwrap();
            let whole: Vec<(u64, f64)> = whole["strains"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| (s["id"].as_u64().unwrap(), s["mol_c"].as_f64().unwrap()))
                .collect();
            let list: Vec<(u64, f64)> =
                c.as_array().unwrap().iter().map(|p| (p[0].as_u64().unwrap(), p[1].as_f64().unwrap())).collect();
            assert_eq!(list.len(), whole.len().min(3), "({x}, {y})");
            assert_eq!(list, whole[..list.len()], "({x}, {y})");
            assert!(list.windows(2).all(|p| p[0].1 >= p[1].1));
            let living = w.reg.strains.iter().filter(|s| s.pore_c[slot] > 0.0).count();
            assert_eq!(list.len(), living.min(3));
        }
        assert!(water > 0 && porous > 0, "the region spans the edge");
        let (i, j) = (ex - x0, ey - y0);
        assert_eq!(cells[j * 7 + i].as_array().unwrap().len(), 3, "the edge cell is cut at three");
    }

    #[test]
    fn a_region_with_nothing_living_has_empty_lists() {
        let mut w = world(7);
        let (ex, ey) = edge_cell(&w, 1);
        for s in &mut w.reg.strains {
            s.pore_c.iter_mut().for_each(|c| *c = 0.0);
        }
        let v = answer(&w, &region(ex, ey, 1, 1), false).unwrap();
        assert_eq!(v["cells"], json!([[]]));
    }

    #[test]
    fn a_region_is_clipped_to_the_tank() {
        let w = world(7);
        let (gw, gh) = (w.grid.w, w.grid.h);
        let v = answer(&w, &region(gw - 10, gh - 5, 48, 48), false).unwrap();
        assert_eq!(v["x"], gw - 10);
        assert_eq!(v["y"], gh - 5);
        assert_eq!(v["w"], 10);
        assert_eq!(v["h"], 5);
        assert_eq!(v["cells"].as_array().unwrap().len(), 50);
        // the bottom rows are sand: every cell listed
        assert!(v["cells"].as_array().unwrap().iter().all(|c| c.is_array()));
        // far past the end, no overflow
        let v = answer(&w, &region(gw - 1, 0, 48, 1), false).unwrap();
        assert_eq!(v["w"], 1);
        assert_eq!(v["cells"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_region_outside_the_tank_is_not_found() {
        let w = world(7);
        for (x, y) in [(w.grid.w, 0), (0, w.grid.h), (usize::MAX, usize::MAX)] {
            assert!(matches!(answer(&w, &region(x, y, 4, 4), false), Err(InspectError::NotFound(_))), "({x}, {y})");
        }
    }

    #[test]
    fn an_oversized_region_is_a_bad_request() {
        let w = world(7);
        for (rw, rh) in [(49, 4), (4, 49), (0, 4), (4, 0), (usize::MAX, 1)] {
            assert!(
                matches!(answer(&w, &region(0, 0, rw, rh), false), Err(InspectError::BadRequest(_))),
                "{rw} x {rh}"
            );
            // the size is judged before the place
            assert!(
                matches!(answer(&w, &region(usize::MAX, 0, rw, rh), false), Err(InspectError::BadRequest(_))),
                "{rw} x {rh}"
            );
        }
        assert!(answer(&w, &region(0, 0, 48, 48), false).is_ok());
        assert!(answer(&w, &region(0, 0, 1, 1), false).is_ok());
    }

    #[test]
    fn equipment_reports_the_water_changer() {
        let mut w = world(7);
        w.apply(reef_core::Command::SetWaterChanger { every_days: 3.0, fraction: 0.2 }).unwrap();
        w.apply(reef_core::Command::SetUtcOffset { minutes: -300 }).unwrap();
        let v = answer(&w, &Question::Equipment, false).unwrap();
        assert_eq!(v["changer"]["every_days"], 3.0);
        assert_eq!(v["changer"]["fraction"], 0.2);
        assert_eq!(v["utc_offset_minutes"], -300);
        // the rest of the equipment, as the world holds it
        let mut equip = serde_json::to_value(&w.equip).unwrap();
        equip["utc_offset_minutes"] = json!(-300);
        equip["fast_forward"] = json!(false);
        assert_eq!(v, equip);
        // during a fast forward the answer says so
        let v = answer(&w, &Question::Equipment, true).unwrap();
        assert_eq!(v["fast_forward"], true);
        for k in ["heater", "skimmer", "doser", "feeder", "lamp_caps", "schedule", "lamp"] {
            assert!(!v[k].is_null(), "{k}");
        }
    }

    #[test]
    fn an_unreadable_day_file_is_an_internal_error() {
        let dir = temp_dir("unreadable");
        std::fs::create_dir(dir.join("measurements-day-000000.jsonl")).unwrap();
        assert!(matches!(history(&dir, "O2", 0, 0, u64::MAX), Err(InspectError::Internal(_))));
    }

    fn coral_tank() -> World {
        crate::test_world::corals(3)
    }

    fn a_patch_of(w: &World, colony: usize) -> (Layer, usize, usize) {
        let c = &w.corals.colonies[colony];
        let cell = c.cells.iter().find(|cell| cell.host_c > 0.0).expect("a frag has a patch");
        (c.layer, cell.x as usize, cell.y as usize)
    }

    #[test]
    fn a_colony_reports_its_stores() {
        let w = coral_tank();
        let c = &w.corals.colonies[1];
        let v = answer(&w, &Question::Colony { id: c.id }, false).unwrap();
        assert_eq!(v["id"], c.id);
        assert_eq!(v["species"], w.corals.species[c.species as usize].name);
        assert_eq!(v["cells"], c.cells.len());
        assert_eq!(v["tissue_c"].as_f64().unwrap(), c.tissue_c());
        assert_eq!(v["layer"], "rock");
        assert_eq!(v["mean_inputs"].as_array().unwrap().len(), INPUT_NAMES.len());
        assert_eq!(v["mean_outputs"].as_array().unwrap().len(), OUTPUT_NAMES.len());
        assert_eq!(v["input_names"].as_array().unwrap().len(), INPUT_NAMES.len());
        assert_eq!(answer(&w, &Question::Colony { id: w.corals.colonies[2].id }, false).unwrap()["layer"], "front");
    }

    #[test]
    fn a_patch_reports_what_its_network_senses() {
        let w = coral_tank();
        let (layer, x, y) = a_patch_of(&w, 0);
        let v = answer(&w, &Question::Patch { layer, x, y }, false).unwrap();
        let (inputs, outputs) = w.patch_view(w.corals.colonies[0].id, x, y).unwrap();
        let got =
            |key: &str| -> Vec<f32> { v[key].as_array().unwrap().iter().map(|n| n.as_f64().unwrap() as f32).collect() };
        assert_eq!(got("inputs"), inputs.to_vec());
        assert_eq!(got("outputs"), outputs.to_vec());
        assert_eq!(v["colony"], w.corals.colonies[0].id);
        assert_eq!(v["light"].as_array().unwrap().len(), N_BANDS);
        assert!(v["host_c_m2"].as_f64().unwrap() > 0.0);
    }

    #[test]
    fn a_place_without_coral_is_not_found() {
        let w = coral_tank();
        // the top row of the tank holds no colony
        let r = answer(&w, &Question::Patch { layer: Layer::Rock, x: 0, y: 0 }, false);
        assert!(matches!(r, Err(InspectError::NotFound(_))), "{r:?}");
    }

    #[test]
    fn a_place_outside_the_tank_is_not_found() {
        let w = coral_tank();
        for (x, y) in [(100_000, 0), (0, 100_000)] {
            let r = answer(&w, &Question::Patch { layer: Layer::Rock, x, y }, false);
            assert!(matches!(r, Err(InspectError::NotFound(_))), "{r:?}");
        }
    }

    #[test]
    fn an_unknown_colony_is_not_found() {
        let w = coral_tank();
        let r = answer(&w, &Question::Colony { id: 987_654 }, false);
        assert!(matches!(r, Err(InspectError::NotFound(_))), "{r:?}");
    }

    #[test]
    fn a_dead_colony_answers_without_means() {
        let mut w = coral_tank();
        let (layer, x, y) = a_patch_of(&w, 0);
        w.corals.colonies[0].alive = false;
        let id = w.corals.colonies[0].id;
        let v = answer(&w, &Question::Colony { id }, false).unwrap();
        assert_eq!(v["alive"], false);
        assert!(v["mean_inputs"].as_array().unwrap().is_empty());
        assert!(v["mean_outputs"].as_array().unwrap().is_empty());
        let p = answer(&w, &Question::Patch { layer, x, y }, false).unwrap();
        assert!(p["inputs"].as_array().unwrap().is_empty());
        assert_eq!(p["host_c_m2"].as_f64().unwrap(), 0.0);
    }

    #[test]
    fn inspecting_corals_does_not_change_the_tank() {
        let w = coral_tank();
        let before = w.clone();
        let (layer, x, y) = a_patch_of(&w, 0);
        answer(&w, &Question::Colony { id: w.corals.colonies[0].id }, false).unwrap();
        answer(&w, &Question::Patch { layer, x, y }, false).unwrap();
        assert_eq!(w.corals, before.corals);
        assert_eq!(w.step, before.step);
    }
}
