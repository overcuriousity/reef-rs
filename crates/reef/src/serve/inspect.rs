//! The layers, the strain inspector, the equipment and the history of readings.

use std::path::Path;

use reef_core::World;
use reef_core::animal::Layer3;
use reef_core::carbonate::solve;
use reef_core::config::{FINE, Layer, STEPS_PER_DAY};
use reef_core::coral::Corals;
use reef_core::coral::brain::{INPUT_NAMES, OUTPUT_NAMES};
use reef_core::coral::frag::{self, Frag};
use reef_core::coral::needs::Needs;
use reef_core::coral::place::{self, Level, NoonLight, Places, Spot};
use reef_core::fields::Field;
use reef_core::flow::Flow;
use reef_core::grid::CellKind;
use reef_core::light::{LightField, N_BANDS, band_centre_nm};
use reef_core::strain::{Ability, Strain};
use serde_json::{Value, json};

use super::corals::tip_dir;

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
    /// An animal by the low 32 bits of its id, as the animals picture gives it.
    Animal {
        id: u32,
    },
    /// A coral patch: a fine cell of a layer.
    Patch {
        layer: Layer,
        x: usize,
        y: usize,
    },
    /// One of the tank's layers (`LAYERS`), for the overlay.
    Layer {
        name: String,
    },
    /// The equipment's settings.
    Equipment,
    /// The keeper's advice, without the trends from the log (`advice::world_part`).
    Advice,
    /// The living-tank summary, without the 30-day history from the log (`living::world_part`).
    Living,
    /// Every species the tank knows.
    SpeciesList,
    /// A species' sheet, by name.
    Species {
        name: String,
    },
    /// How a frag of a species, by name, would fit fine cell (x, y) of a layer.
    Fit {
        name: String,
        layer: Layer,
        x: usize,
        y: usize,
    },
    /// Every place of both layers where a frag of a species, by name, can stand.
    Places {
        name: String,
    },
}

impl Question {
    /// Whether the answer is judged by a `Known`.
    pub fn needs_known(&self) -> bool {
        matches!(self, Question::Species { .. } | Question::Fit { .. } | Question::Places { .. })
    }
}

/// What the species questions are judged by: the noon light (`NoonLight`), every species'
/// needs and its places, in the order of the tank's species. Costly to make (a search per
/// species and a look at every fine cell), so the simulation keeps one while the tank day and
/// the shapes stay.
#[derive(Clone, Debug)]
pub struct Known {
    pub noon: NoonLight,
    pub needs: Vec<Needs>,
    pub places: Vec<Places>,
    /// Per species, every place a shop frag can stand (`place::places_and_spots`).
    pub spots: Vec<Vec<Spot>>,
    /// The current's speeds in both layers (`World::speeds`), for the fits.
    pub speeds: [Flow; 2],
}

impl Known {
    pub fn of(world: &World) -> Known {
        let noon = NoonLight::of(world);
        let speeds = world.speeds();
        let needs: Vec<Needs> = world.corals.species.iter().map(|sp| sp.needs(&world.params)).collect();
        let (places, spots) =
            needs.iter().enumerate().map(|(i, n)| place::places_and_spots(world, &noon, &speeds, n, i)).unzip();
        Known { noon, needs, places, spots, speeds }
    }
}

/// The conditions the stress light of `needs` holds for (`SpeciesDef::needs`): at a place
/// the fit judges the light as it falls there.
const STRESS_LIGHT_CONDITIONS: &str = "a fully extended patch in even light at 0.18 m/s";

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
        Question::Animal { id } => animal(world, id),
        Question::Patch { layer, x, y } => patch(world, layer, x, y),
        Question::Layer { ref name } => layer(world, name),
        Question::Equipment => equipment(world, fast_forward),
        Question::Advice => Ok(crate::serve::advice::world_part(world, fast_forward)),
        Question::Living => Ok(crate::serve::living::world_part(world)),
        Question::SpeciesList => Ok(species_list(world)),
        Question::Species { .. } | Question::Fit { .. } | Question::Places { .. } => {
            answer_known(world, &Known::of(world), q)
        }
    }
}

/// Answers a species question (`Question::needs_known`) by `known`, made of this world as
/// it stands or of one with the same day and shapes. Reads only.
pub fn answer_known(world: &World, known: &Known, q: &Question) -> Result<Value, InspectError> {
    match q {
        Question::Species { name } => species(world, known, name),
        Question::Fit { name, layer, x, y } => fit(world, known, name, *layer, *x, *y),
        Question::Places { name } => places_of(world, known, name),
        _ => Err(InspectError::Internal("not a species question".into())),
    }
}

/// The kept needs and places of species `i`; `Internal` if the `Known` was made of a tank with
/// fewer species.
fn kept(known: &Known, i: usize) -> Result<(&Needs, Places), InspectError> {
    match (known.needs.get(i), known.places.get(i)) {
        (Some(needs), Some(places)) => Ok((needs, *places)),
        _ => Err(InspectError::Internal(format!("nothing is known of species {i}"))),
    }
}

/// Whether the species a species question names is one of the tank's: `NotFound` if not.
/// Cheap: the simulation asks it before it makes a `Known`.
pub fn species_known(world: &World, q: &Question) -> Result<(), InspectError> {
    match q {
        Question::Species { name } => {
            if species_index(world, name).is_ok() || sold_animal_index(world, name).is_some() {
                Ok(())
            } else {
                Err(InspectError::NotFound(format!("no species {name}")))
            }
        }
        Question::Fit { name, .. } | Question::Places { name } => {
            if species_index(world, name).is_ok() {
                Ok(())
            } else if sold_animal_index(world, name).is_some() {
                Err(InspectError::BadRequest(format!("{name} is an animal; corals only")))
            } else {
                Err(InspectError::NotFound(format!("no species {name}")))
            }
        }
        _ => Ok(()),
    }
}

/// The index of the tank's coral species `name`.
fn species_index(world: &World, name: &str) -> Result<usize, InspectError> {
    world
        .corals
        .species
        .iter()
        .position(|sp| sp.name == name)
        .ok_or_else(|| InspectError::NotFound(format!("no species {name}")))
}

/// The index of a sold animal species `name` in `world.animals.defs`.
fn sold_animal_index(world: &World, name: &str) -> Option<usize> {
    world.animals.defs.iter().position(|d| d.name == name && d.forager.as_ref().is_some_and(|f| f.sold))
}

pub(crate) fn suggested_sim_animals(world: &World, def: &reef_core::animal::species::AnimalDef) -> Option<u32> {
    let f = def.forager.as_ref().filter(|f| f.sold)?;
    // (grammas are territorial: one a tank is advised, more can be bought)
    let most = if def.gramma.is_some() { 1 } else { u32::MAX };
    Some(((world.cfg.gross_litres() / (f.stocking_l_per_head * f64::from(def.represents))).round() as u32).min(most))
}

fn species_list(world: &World) -> Value {
    let mut out: Vec<Value> = world
        .corals
        .species
        .iter()
        // an anemone is no coral for the shop: it comes with the live rock, and has no stock
        .filter(|sp| sp.plan != reef_core::coral::species::BodyPlan::Anemone)
        .map(|sp| {
            json!({
                "kind": "coral",
                "name": sp.name,
                "latin": sp.latin,
                "plan": format!("{:?}", sp.plan),
                "forms": sp.forms.iter().map(|f| &f.name).collect::<Vec<_>>(),
            })
        })
        .collect();
    for def in world.animals.defs.iter().filter(|d| d.forager.as_ref().is_some_and(|f| f.sold)) {
        out.push(json!({
            "kind": "animal",
            "name": def.name,
            "latin": def.latin,
            "plan": format!("{:?}", def.plan),
            "forms": [],
            "represents": def.represents,
            "stock": 0usize,
            "suggested": suggested_sim_animals(world, def),
        }));
    }
    Value::Array(out)
}

fn animal_feeds_on(def: &reef_core::animal::species::AnimalDef) -> Vec<&'static str> {
    use reef_core::animal::species::Food;
    let mut labels: Vec<&'static str> = Vec::new();
    let mut push = |s: &'static str| {
        if !labels.contains(&s) {
            labels.push(s);
        }
    };
    for (food, w) in &def.diet.foods {
        if !(*w > 0.0) {
            continue;
        }
        match food {
            Food::Strains { ability: Ability::Photo } => push("microalgae films"),
            Food::Strains { ability: Ability::Shell } => push("diatoms"),
            Food::Strains { ability: Ability::AerobicHet } => push("bacterial films"),
            Food::Strains { ability: Ability::Graze } => push("microbe grazers"),
            Food::Strains { .. } => push("biofilms"),
            Food::Particles => push("detritus"),
            Food::DriftingCells => push("drifting cells"),
            Food::KeeperFood => push("added food"),
            Food::Species(_) if def.berghia.is_some() => push("glass anemones"),
            Food::Species(_) => push("small animals"),
        }
    }
    if def.gramma.is_some() {
        push("small animals");
    }
    if def.crab.is_some() {
        push("small animals");
        push("coral polyps");
    }
    labels
}

fn animal_grazeable_c(world: &World, def: &reef_core::animal::species::AnimalDef) -> f64 {
    use reef_core::animal::species::Food;
    let vol = world.volumes();
    let refuge = world.params.microbe.graze_refuge;
    let mut edible = 0.0f64;
    let edible_strain = |s: &Strain| -> bool {
        def.diet.foods.iter().any(|(food, w)| match food {
            Food::Strains { ability } if *w > 0.0 => s.has(*ability),
            _ => false,
        })
    };
    let n_slots = world.grid.n_slots() + world.front.n_slots()
        + if def.forager.as_ref().is_some_and(|f| f.walks_glass) {
            reef_core::glass::n_tiles(world.grid.w, world.grid.h)
        } else {
            0
        };
    let n_slots = n_slots.min(vol.crowd_m3.len());
    for slot in 0..n_slots {
        let crowd = vol.crowd_m3[slot];
        if !(crowd > 0.0) {
            continue;
        }
        let total: f64 = world.reg.strains.iter().map(|s| s.pore_c.get(slot).copied().unwrap_or(0.0)).sum();
        if total <= refuge * crowd {
            continue;
        }
        let open = (total - refuge * crowd) / total;
        for s in &world.reg.strains {
            if edible_strain(s) {
                edible += s.pore_c.get(slot).copied().unwrap_or(0.0) * open;
            }
        }
    }
    edible
}

/// How many living glass anemones the tank holds.
fn anemones(world: &World) -> usize {
    world.corals.colonies.iter().filter(|c| c.alive && world.corals.is_anemone(c)).count()
}

/// What a slug does and expects (see `wire`).
fn slug(
    world: &World,
    def: &reef_core::animal::species::AnimalDef,
    bd: &reef_core::animal::species::BerghiaDef,
    f: &reef_core::animal::Forager,
    c: &reef_core::animal::berghia::SlugState,
) -> Value {
    use reef_core::animal::berghia::{brown, length_mm};
    let young = &world.animals.nursery;
    let expects = |k: usize, size: &str| json!({ "size": size, "known": c.memory.known(k), "hurt": c.memory.hurt(k) });
    json!({
        "doing": format!("{:?}", c.doing).to_lowercase(),
        "hidden": c.hidden,
        "gut": c.gut[0] / (bd.gut_share * f.a.c),
        "length_mm": length_mm(def, f.a.c),
        "brown": brown(f.a.since_meal_s),
        "can_lay": c.spirals_left > 0,
        "spirals": c.spirals,
        "unhatched": young.spirals.iter().filter(|s| s.mother == f.a.id).count(),
        "stings": c.stings,
        "expects": [expects(0, "small"), expects(1, "middle"), expects(2, "large")],
    })
}

/// A sold animal species' sheet, needs, and live checks against the tank now.
fn animal_species(world: &World, idx: usize) -> Value {
    let def = &world.animals.defs[idx];
    let f = def.forager.as_ref().expect("sold animal has forager def");
    let conc = world.conc_pool();
    let at = |field: Field| conc[field as usize];
    let advice = crate::serve::advice::AdviceParams::builtin();
    let tan_limit = advice.tan_limit.min(0.1 * def.body.tan_tol);
    let no2_limit = advice.no2_limit.min(0.1 * def.body.no2_tol);
    let o2_safe = 2.0 * def.body.o2_min;
    let food_c = animal_grazeable_c(world, def);
    // a fish lives on what the feeder gives: half of what the advice names for it keeps it (author's call:
    // it burns about 4 % of its carbon a day, the advice is 10 %)
    let food = match &def.gramma {
        // a slug eats the tank's glass anemones, and nothing else
        None if def.berghia.is_some() => {
            let n = anemones(world);
            json!({ "need": "anemones", "met": n > 0, "value": n })
        }
        Some(gd) => {
            let c = gd.c_bought * (1.0 + 0.5 * def.body.reserve_max);
            let need = 0.5 * def.body.feed_share * c / world.params.equipment.food_c;
            let fed = world.equip.feeder.grams * world.equip.feeder.times_s.len() as f64;
            json!({ "need": "food", "met": fed >= need, "value": fed, "limit": need })
        }
        None => json!({ "need": "food", "met": food_c > 0.0, "value": food_c }),
    };
    let suggested = suggested_sim_animals(world, def).unwrap_or(0);
    let current_sim = world.animals.foragers.iter().filter(|x| usize::from(x.a.species) == idx).count() as u32;
    let rep = u32::from(def.represents);
    let current_heads = current_sim * rep;
    let suggested_heads = suggested * rep;
    let checks = vec![
        json!({ "need": "temperature", "met": world.temp_c >= def.body.temp_min && world.temp_c <= def.body.temp_max, "value": world.temp_c }),
        json!({ "need": "oxygen", "met": at(Field::O2) >= o2_safe, "value": at(Field::O2), "limit": o2_safe }),
        json!({ "need": "ammonia", "met": at(Field::Tan) <= tan_limit, "value": at(Field::Tan), "limit": tan_limit }),
        json!({ "need": "nitrite", "met": at(Field::No2) <= no2_limit, "value": at(Field::No2), "limit": no2_limit }),
        food,
        json!({ "need": "stocking", "met": current_sim < suggested, "value": current_heads, "limit": suggested_heads }),
    ];
    json!({
        "kind": "animal",
        "name": def.name,
        "latin": def.latin,
        "origin": def.origin,
        "plan": format!("{:?}", def.plan),
        "forms": [],
        "sheet": def.sheet,
        "represents": def.represents,
        "stock": 0usize,
        "suggested": suggested,
        "current_heads": current_heads,
        "suggested_heads": suggested_heads,
        "walks_glass": f.walks_glass,
        "swims": def.gramma.is_some(),
        "needs": {
            "temp_min_c": def.body.temp_min,
            "temp_max_c": def.body.temp_max,
            "o2_min": def.body.o2_min,
            "o2_safe": o2_safe,
            "tan_tol": def.body.tan_tol,
            "tan_limit": tan_limit,
            "no2_tol": def.body.no2_tol,
            "no2_limit": no2_limit,
            "stocking_l_per_head": f.stocking_l_per_head,
            "feeds_on": animal_feeds_on(def),
        },
        "checks": checks,
    })
}

/// A species' sheet: its definition, prose and needs, and each need checked against the tank
/// now. Temperature, saturation (stony corals only) and food are the tank's; light and current
/// belong to a place, and are met where at least one place a frag can stand has them.
fn species(world: &World, known: &Known, name: &str) -> Result<Value, InspectError> {
    if let Some(a_idx) = sold_animal_index(world, name) {
        return Ok(animal_species(world, a_idx));
    }
    let i = species_index(world, name)?;
    let sp = &world.corals.species[i];
    let (needs, places) = kept(known, i)?;
    let conc = world.conc_pool();
    let at = |f: Field| conc[f as usize];
    let ph = &world.params.physics;
    let omega = solve(at(Field::Dic), at(Field::Alk), at(Field::Ca), world.temp_c, ph.salinity, ph.rho_sw).omega_arag;
    let food = at(Field::PomC) + world.held_water().drift_c;
    let check = |need: &str, met: bool, value: f64, places: Option<u32>| json!({ "need": need, "met": met, "value": value, "places": places });
    let mut checks = vec![
        check("light", places.lit > 0, places.par_most, Some(places.lit)),
        check("current", places.swept > 0, places.flow_most, Some(places.swept)),
        check("temperature", world.temp_c <= needs.temp_max_c, world.temp_c, None),
    ];
    if let Some(least) = needs.omega_min {
        checks.push(check("saturation", omega >= least, omega, None));
    }
    checks.push(check("food", food > 0.0, food, None));
    Ok(json!({
        "kind": "coral",
        "name": sp.name,
        "latin": sp.latin,
        "origin": sp.origin,
        "plan": format!("{:?}", sp.plan),
        "forms": sp.forms.iter().map(|f| json!({ "name": f.name, "pigments": f.pigments })).collect::<Vec<_>>(),
        "sheet": sp.sheet,
        "needs": {
            "par_min": needs.par_min,
            "par_stress": needs.par_stress,
            "flow_min": needs.flow_min,
            "flow_grow": needs.flow_grow,
            "temp_max_c": needs.temp_max_c,
            "omega_min": needs.omega_min,
            "feeds_on": needs.feeds_on,
        },
        "checks": checks,
        "places": {
            "standable": places.standable, "lit": places.lit, "swept": places.swept, "both": places.both,
            "full": places.full,
        },
        // how many starter networks the species' stock holds: a frag from the shop takes one
        "stock": sp.stock.len(),
        "stress_light_conditions": STRESS_LIGHT_CONDITIONS,
    }))
}

fn level_name(level: Level) -> &'static str {
    match level {
        Level::TooLittle => "too little",
        Level::Ok => "ok",
        Level::TooMuch => "too much",
    }
}

/// How far from the asked place the fit looks for a place a shop frag can stand, in fine
/// cells (10 × 3 mm = 3 cm; spec of stage 2's completion, 6.1).
pub const SNAP_CELLS: usize = 10;

/// How a frag of species `name` would fit near fine cell (x, y) of `layer`: the nearest place
/// within `SNAP_CELLS` where a shop frag can stand (`snapped`, null without one), the frag's
/// cells, stalks and tips there, whether it can stand and why not, and the place's noon light
/// and current against the species' needs, all for the snapped place (for the asked one
/// without a snap).
fn fit(world: &World, known: &Known, name: &str, layer: Layer, x: usize, y: usize) -> Result<Value, InspectError> {
    if sold_animal_index(world, name).is_some() {
        return Err(InspectError::BadRequest(format!("{name} is an animal; corals only")));
    }
    let i = species_index(world, name)?;
    let occ = &world.corals.occ[layer as usize];
    if x >= occ.w || y >= occ.h {
        return Err(InspectError::NotFound(format!("no cell at ({x}, {y})")));
    }
    let (needs, _) = kept(known, i)?;
    let snapped =
        frag::nearest_place(&world.corals, [&world.grid, &world.front], i, layer, x, y, SNAP_CELLS, &world.params);
    let (px, py) = snapped.unwrap_or((x, y));
    let f = place::fit(world, &known.noon, &known.speeds, needs, i, layer, px, py);
    let behind = (layer == Layer::Front).then_some(&world.grid);
    let shape = snapped.and_then(|(sx, sy)| {
        Corals::shape_of(&world.fine(layer), behind, &world.corals.species[i], sx, sy, Frag::Shop).ok()
    });
    let (cells, stalks, tips) = match &shape {
        Some(s) => (
            s.cells.iter().map(|(cx, cy)| json!([cx, cy])).collect::<Vec<_>>(),
            s.stalks
                .iter()
                .map(|st| json!({ "steps": st.steps.iter().map(|p| json!([p.x, p.y])).collect::<Vec<_>>(), "angle": st.angle }))
                .collect::<Vec<_>>(),
            s.tips
                .iter()
                .map(|t| json!({ "x": t.x.round().max(0.0) as u16, "y": t.y.round().max(0.0) as u16, "dir": tip_dir(t.angle) }))
                .collect::<Vec<_>>(),
        ),
        None => (Vec::new(), Vec::new(), Vec::new()),
    };
    Ok(json!({
        "snapped": snapped.map(|(sx, sy)| json!({ "layer": layer_name(layer), "x": sx, "y": sy })),
        "cells": cells,
        "stalks": stalks,
        "tips": tips,
        "can_place": f.can_place.is_ok(),
        "reason": f.can_place.err(),
        "par_noon": f.par_noon,
        "par_min": needs.par_min,
        "par_stress": needs.par_stress,
        "light": level_name(f.light),
        "flow_m_s": f.flow_m_s,
        "flow_min": needs.flow_min,
        "flow_grow": needs.flow_grow,
        "flow": level_name(f.flow),
    }))
}

/// Every place where a frag of species `name` can stand (`Known::spots`), per layer a flat
/// list of numbers, three to a place: its fine cell's x and y, and a code of the light (0 too
/// little, 1 enough, 2 too much) plus 4 for current enough plus 8 for a front place over rock:
/// `{ "rock": [x, y, code, ...], "front": [...], "full": bool }`, `full` when the tank holds as
/// many coral patches as it may (`Places::full`).
fn places_of(world: &World, known: &Known, name: &str) -> Result<Value, InspectError> {
    if sold_animal_index(world, name).is_some() {
        return Err(InspectError::BadRequest(format!("{name} is an animal; corals only")));
    }
    let i = species_index(world, name)?;
    let spots = known.spots.get(i).ok_or_else(|| InspectError::Internal(format!("no places kept for species {i}")))?;
    let list = |layer: Layer| -> Vec<u32> {
        spots
            .iter()
            .filter(|s| s.layer == layer)
            .flat_map(|s| {
                let light = match s.light {
                    Level::TooLittle => 0,
                    Level::Ok => 1,
                    Level::TooMuch => 2,
                };
                let code = light + 4 * u32::from(s.flow == Level::Ok) + 8 * u32::from(s.over_rock);
                [u32::from(s.x), u32::from(s.y), code]
            })
            .collect()
    };
    // (a tank at its coral patch cap takes no frag anywhere: the browser says so)
    let full = known.places.get(i).is_some_and(|p| p.full);
    Ok(json!({ "rock": list(Layer::Rock), "front": list(Layer::Front), "full": full }))
}

/// The equipment as the world holds it, with the tank's UTC offset and whether a fast forward
/// runs it now (its own maintenance rules, not the key holder's settings).
fn equipment(world: &World, fast_forward: bool) -> Result<Value, InspectError> {
    let mut v = serde_json::to_value(&world.equip)
        .map_err(|e| InspectError::Internal(format!("the equipment does not serialise: {e}")))?;
    v["utc_offset_minutes"] = json!(world.clock.utc_offset_min);
    v["fast_forward"] = json!(fast_forward);
    // the day's programme a lamp held by hand is given back to
    v["schedule_default"] = json!(reef_core::light::default_schedule());
    // the lamp's strength and what the key holder may set it to (the Lamp panel's slider)
    v["lamp_strength"] = json!(world.equip.lamp.strength());
    v["lamp_strength_min"] = json!(reef_core::light::LAMP_STRENGTH_MIN);
    v["lamp_strength_max"] = json!(reef_core::light::LAMP_STRENGTH_MAX);
    v["turbines"] = json!(turbines(world));
    v["turbine_max"] = json!(reef_core::equipment::MAX_TURBINE_TURNOVER);
    Ok(v)
}

/// The tank's stream turbines in the order `SetTurbine` counts them: each with its flow in tank
/// volumes an hour (the Care panel's fields).
fn turbines(world: &World) -> Vec<Value> {
    let litres = world.cfg.gross_litres();
    world
        .equip
        .pumps
        .iter()
        .filter(|p| p.kind == reef_core::flow::PumpKind::Turbine)
        .map(|p| {
            json!({ "x": p.x, "y": p.y, "depth": p.depth, "dir": p.dir, "turnover_per_h": p.rate_m3_s * 3600.0 / (litres / 1000.0) })
        })
        .collect()
}

/// The layers the overlay can show: the light, the current, the microbes of one kind, the
/// corals' reserve and stress, and the animals.
pub const LAYERS: [&str; 9] =
    ["light", "current", "phototrophs", "nitrifiers", "denitrifiers", "heterotrophs", "reserve", "stress", "animals"];

/// A layer's byte for "nothing to show here".
pub const LAYER_NONE: u8 = 255;
/// How far below its largest value a layer on a logarithmic scale reaches.
const LAYER_LOG_SPAN: f64 = 1.0e4;

/// A value on a layer's scale as a byte, 0 at `lo` to 254 at `hi`.
fn layer_byte(v: f64, lo: f64, hi: f64, log: bool) -> u8 {
    let t = if log { (v.max(lo) / lo).ln() / (hi / lo).ln() } else { (v - lo) / (hi - lo) };
    (254.0 * t.clamp(0.0, 1.0)).round() as u8
}

/// A layer of the tank by name. For the light, the current and the microbes: one byte per
/// environment cell, row-major, `LAYER_NONE` where the layer has nothing (the current in rock
/// and sand, the microbes in open water), else 0 at `lo` to 254 at `hi`, along the logarithm
/// where `log` is true; `cells` the rock layer's, `front` the front layer's sand on the same
/// scale (`LAYER_NONE` elsewhere, and everywhere for the current and the animals). For the
/// corals' reserve and stress: `[id, byte]` per living colony. For the animals: the cells as
/// for the light, the heads of every species in a cell (all three layers, the back layer's by
/// its place in the rock layer's coordinates), and `"species":[{"name","heads":[...]}]`, each
/// species' heads per cell, row-major.
fn layer(world: &World, name: &str) -> Result<Value, InspectError> {
    let g = &world.grid;
    let fg = &world.front;
    // `glass`: per tile of the front glass, on the same scale (empty where the layer has none)
    let cells_with =
        |values: Vec<Option<f64>>, front: Vec<Option<f64>>, glass: Vec<Option<f64>>, unit: &str, log: bool| {
            let most = values.iter().chain(&front).chain(&glass).flatten().fold(0.0f64, |m, v| m.max(*v));
            let hi = if most > 0.0 { most } else { 1.0 };
            let lo = if log { hi / LAYER_LOG_SPAN } else { 0.0 };
            let bytes = |values: &[Option<f64>]| -> Vec<u8> {
                values.iter().map(|v| v.map_or(LAYER_NONE, |v| layer_byte(v, lo, hi, log))).collect()
            };
            json!({ "name": name, "w": g.w, "h": g.h, "unit": unit, "lo": lo, "hi": hi, "log": log,
            "cells": bytes(&values), "front": bytes(&front), "glass": bytes(&glass),
            "glass_tile": reef_core::glass::GLASS_TILE })
        };
    let cells = |values: Vec<Option<f64>>, front: Vec<Option<f64>>, unit: &str, log: bool| {
        cells_with(values, front, Vec::new(), unit, log)
    };
    // per cell of the front layer, `value` of its sand slot (numbered in the front layer)
    let front_sand = |value: &dyn Fn(usize) -> f64| -> Vec<Option<f64>> {
        (0..fg.w * fg.h)
            .map(|i| {
                let (x, y) = (i % fg.w, i / fg.w);
                (fg.kind(x, y) == CellKind::Sand).then(|| fg.slot(x, y).map(value)).flatten()
            })
            .collect()
    };
    let microbes = |abilities: &[Ability]| {
        let of: Vec<&reef_core::strain::Strain> =
            world.reg.strains.iter().filter(|s| abilities.iter().any(|a| s.has(*a))).collect();
        let at = |slot: usize| of.iter().map(|s| s.pore_c[slot]).sum::<f64>();
        let values = (0..g.w * g.h)
            .map(|i| {
                g.slot(i % g.w, i / g.w)
                    .map(|slot| at(slot) + g.inside_of(slot).map_or(0.0, at) + g.face_of(slot).map_or(0.0, at))
            })
            .collect();
        // the front layer's slots are numbered on from the slice's, the glass's after them
        let base = g.n_slots();
        let glass_base = world.glass_base();
        let glass = (0..reef_core::glass::n_tiles(g.w, g.h))
            .map(|t| (reef_core::glass::open_share(fg, None, t) > 0.0).then(|| at(glass_base + t)))
            .collect();
        cells_with(values, front_sand(&|s| at(base + s)), glass, "mol C", true)
    };
    let colonies = |value: &dyn Fn(usize) -> f64| {
        let rows: Vec<Value> = world
            .corals
            .colonies
            .iter()
            .enumerate()
            // an anemone's colony is a polyp's body, drawn and asked as an animal
            .filter(|(_, c)| c.alive && !world.corals.is_anemone(c))
            .map(|(i, c)| json!([c.id, layer_byte(value(i), 0.0, 1.0, false)]))
            .collect();
        json!({ "name": name, "unit": "share", "lo": 0.0, "hi": 1.0, "log": false, "colonies": rows })
    };
    Ok(match name {
        "light" => {
            let water = world.light_cells();
            let surface = world.surface_light();
            let values = (0..g.w * g.h)
                .map(|i| {
                    // a rock cell shows the light on its drawn face
                    let light = match g.slot(i % g.w, i / g.w) {
                        Some(slot) => &surface[g.face_of(slot).unwrap_or(slot)],
                        None => &water.cell[i],
                    };
                    Some(LightField::par(light))
                })
                .collect();
            let front = world.front_surface_light();
            cells(values, front_sand(&|s| LightField::par(&front[s])), "µmol/m²/s", false)
        }
        "current" => {
            let speeds = world.speeds();
            let values = (0..g.w * g.h)
                .map(|i| (g.kind(i % g.w, i / g.w) == CellKind::Water).then(|| speeds[0].speed[i] as f64))
                .collect();
            cells(values, vec![None; fg.w * fg.h], "m/s", false)
        }
        "phototrophs" => microbes(&[Ability::Photo]),
        "nitrifiers" => microbes(&[Ability::AmmOx, Ability::NitOx]),
        "denitrifiers" => microbes(&[Ability::Denit]),
        "heterotrophs" => microbes(&[Ability::AerobicHet]),
        "reserve" => colonies(&|i| {
            let c = &world.corals.colonies[i];
            let full = world.corals.species[c.species as usize].body.reserve_max * c.tissue_c();
            if full > 0.0 { c.reserve_c / full } else { 0.0 }
        }),
        "stress" => colonies(&|i| {
            let live: Vec<f64> =
                world.corals.colonies[i].cells.iter().filter(|c| c.host_c > 0.0).map(|c| c.stress as f64).collect();
            if live.is_empty() { 0.0 } else { live.iter().sum::<f64>() / live.len() as f64 }
        }),
        "animals" => {
            let defs = &world.animals.defs;
            let mut heads = vec![vec![0.0f64; g.w * g.h]; defs.len()];
            for a in world.animals.list.iter().chain(world.animals.foragers.iter().map(|f| &f.a)) {
                let (x, y) = (a.x.max(0.0) as usize / FINE, a.y.max(0.0) as usize / FINE);
                let sp = usize::from(a.species);
                if let Some(per) = heads.get_mut(sp)
                    && x < g.w
                    && y < g.h
                {
                    let rep = defs.get(sp).map_or(1, |d| d.represents);
                    per[y * g.w + x] += f64::from(rep);
                }
            }
            // a settled polyp at its foot's cell (one adrift is a piece in the water, not counted)
            for p in world.animals.polyps.iter().filter(|p| !p.adrift) {
                let (x, y) = (usize::from(p.foot.0) / FINE, usize::from(p.foot.1) / FINE);
                if let Some(per) = heads.get_mut(usize::from(p.species))
                    && x < g.w
                    && y < g.h
                {
                    per[y * g.w + x] += 1.0;
                }
            }
            for p in &world.animals.pools {
                let sp = usize::from(p.species);
                let Some(per) = heads.get_mut(sp) else { continue };
                let (x, y) = match world.slot_place(p.slot as usize) {
                    reef_core::world::SlotPlace::Rock(s) if s < g.n_slots() => g.cell_of(s),
                    reef_core::world::SlotPlace::Front(s) if s < fg.n_slots() => fg.cell_of(s),
                    _ => continue,
                };
                if x < g.w && y < g.h {
                    per[y * g.w + x] += p.heads();
                }
            }
            let rounded: Vec<Vec<u32>> = heads.iter().map(|h| whole_heads(h)).collect();
            let values = (0..g.w * g.h).map(|i| Some(heads.iter().map(|h| h[i]).sum::<f64>())).collect();
            // every layer's animals are counted in the rock layer's cells: the front has none
            let mut v = cells(values, vec![None; fg.w * fg.h], "animals", false);
            v["species"] =
                Value::Array(defs.iter().zip(&rounded).map(|(d, h)| json!({ "name": d.name, "heads": h })).collect());
            v
        }
        _ => return Err(InspectError::NotFound(format!("no layer {name}"))),
    })
}

/// `heads` per cell as whole animals whose sum is the rounded sum of all: each cell gets its
/// whole part, and the animals left over go to the cells with the largest remainders (the first
/// such cell first). Thinly spread hidden animals, a fraction of one per cell such as the worms
/// in the rock, are so counted where they are most, not rounded away.
fn whole_heads(heads: &[f64]) -> Vec<u32> {
    let clean: Vec<f64> = heads.iter().map(|&v| if v.is_finite() && v > 0.0 { v } else { 0.0 }).collect();
    let mut whole: Vec<u32> = clean.iter().map(|v| v.floor() as u32).collect();
    let total = clean.iter().sum::<f64>().round() as u64;
    let given: u64 = whole.iter().map(|&v| u64::from(v)).sum();
    let mut order: Vec<usize> = (0..clean.len()).collect();
    order.sort_by(|&a, &b| (clean[b] - clean[b].floor()).total_cmp(&(clean[a] - clean[a].floor())).then(a.cmp(&b)));
    for &i in order.iter().take(total.saturating_sub(given) as usize) {
        whole[i] += 1;
    }
    whole
}

/// An animal by the low 32 bits of its id: what it is, where, its body and its day; its rule,
/// inherited dials, and a forager's explicit blocked-step state; `"layer": "glass"` for one on
/// the front glass and `"layer": "face"` for one on the rock's front face (protocol 11).
fn animal(world: &World, id: u32) -> Result<Value, InspectError> {
    let forager = world.animals.foragers.iter().find(|f| f.a.id as u32 == id);
    let a = match forager {
        Some(f) => &f.a,
        None => match world.animals.list.iter().find(|a| a.id as u32 == id) {
            Some(a) => a,
            None => {
                return match world.animals.polyps.iter().position(|p| p.id as u32 == id) {
                    Some(i) => Ok(polyp(world, i)),
                    None => Err(InspectError::NotFound(format!("no animal {id}"))),
                };
            }
        },
    };
    let def = &world.animals.defs[usize::from(a.species)];
    let full = def.body.reserve_max * a.c;
    let layer = match (a.layer, a.on_glass) {
        (_, true) => "glass",
        _ if a.on_face => "face",
        (Layer3::Rock, _) => "rock",
        (Layer3::Front, _) => "front",
        (Layer3::Back, _) => "back",
    };
    let is_forager = def.plan == reef_core::animal::species::AnimalPlan::Forager;
    let mut v = json!({
        "id": id,
        "species": def.name,
        "latin": def.latin,
        "stage": def.stages.get(usize::from(a.stage)).map(|s| s.name.as_str()),
        "layer": layer,
        "x": a.x,
        "y": a.y,
        "on_surface": a.on_surface,
        "c": a.c,
        "reserve_c": a.reserve,
        "reserve_share": if full > 0.0 { a.reserve / full } else { 0.0 },
        "age_days": a.age_s / 86_400.0,
        "since_meal_h": a.since_meal_s / 3_600.0,
        "brooding": !is_forager && a.brood_s > 0.0,
        "resting": is_forager && a.brood_s > 0.0,
        "harm": a.harm,
        "represents": def.represents,
    });
    v["dials"] = Value::Array(
        def.dials.iter().zip(a.dials.0).map(|(d, v)| json!({ "name": d.name, "value": v })).collect(),
    );
    v["rule"] = json!(def.rule.map(|r| format!("{r:?}")));
    if let Some(f) = forager {
        v["sex"] = json!(if f.a.female { "female" } else { "male" });
        v["blocked_steps"] = json!(f.state.blocked_steps);
        v["shell_mol"] = json!(f.shell_mol);
        if let (Some(cd), Some(c)) = (&def.crab, &f.crab) {
            v["crab"] = crab(world, def, cd, f, c);
        }
        if let (Some(gd), Some(c)) = (&def.gramma, &f.fish) {
            v["fish"] = json!({
                "doing": format!("{:?}", c.doing).to_lowercase(),
                "hidden": c.hidden,
                "startled": c.startled_s > 0.0,
                "gut": c.gut[0] / (gd.gut_share * f.a.c),
                "length_mm": reef_core::animal::gramma::length_mm(def, f.a.c),
                "expects": c.memory.map(),
                "trust": c.keeper.trust,
                "shy": c.keeper.shy,
                "rival": rival(c),
                "rivals": rivals(world, def, f, c),
            });
        }
        if let (Some(bd), Some(c)) = (&def.berghia, &f.slug) {
            v["slug"] = slug(world, def, bd, f, c);
        }
    }
    Ok(v)
}

/// The rival a fish does something about now, and what.
fn rival(c: &reef_core::animal::gramma::FishState) -> Value {
    use reef_core::animal::contest::Stance;
    match c.contest.with.filter(|_| c.contest.stance != Stance::LetBe) {
        Some(id) => json!({ "id": id as u32, "does": format!("{:?}", c.contest.stance).to_lowercase() }),
        None => Value::Null,
    }
}

/// The rivals a fish remembers that still live, the largest first, and how sure it is to beat each, -1 to 1.
fn rivals(world: &World, def: &reef_core::animal::species::AnimalDef, f: &reef_core::animal::Forager, c: &reef_core::animal::gramma::FishState) -> Value {
    use reef_core::animal::{contest, gramma};
    let knows = |o: &&reef_core::animal::Forager| c.contest.known.iter().any(|k| k.0 == o.a.id);
    let mut all: Vec<_> = world.animals.foragers.iter().filter(knows).collect();
    all.sort_by(|a, b| b.a.c.total_cmp(&a.a.c));
    let row = |o: &reef_core::animal::Forager| json!({
        "id": o.a.id as u32, "length_mm": gramma::length_mm(def, o.a.c),
        "odds": c.contest.belief(o.a.id, contest::heavier(f.a.c, o.a.c)),
    });
    all.into_iter().map(row).collect()
}

/// What a crab does, how its body is, and what it tends to choose for what it senses now, by its
/// network as learned and as it was born with.
fn crab(
    world: &World,
    def: &reef_core::animal::species::AnimalDef,
    cd: &reef_core::animal::species::CrabDef,
    f: &reef_core::animal::Forager,
    c: &reef_core::animal::crab::CrabState,
) -> Value {
    const DAY: f64 = 86_400.0;
    let warm = def.body.q10.powf((world.temp_c - 25.0) / 10.0);
    let due_s = reef_core::animal::crab_life::moult_due_s(def, cd, c.size_c) - c.moult_s;
    let choices: Vec<Value> = reef_core::animal::crab::preferences(world, f)
        .into_iter()
        .map(|(o, now, first)| json!({ "name": format!("{o:?}").to_lowercase(), "now": now, "at_first": first }))
        .collect();
    json!({
        "doing": format!("{:?}", c.opt).to_lowercase(),
        "hidden": c.hidden,
        "soft_h": c.soft_s / 3_600.0,
        "next_moult_days": due_s.max(0.0) / DAY,
        "reward_today": c.reward_today,
        "reward_yesterday": c.reward_yesterday,
        "eggs": c.brood.as_ref().map_or(0.0, |b| b.eggs),
        "hatch_days": c.brood.as_ref().map(|b| b.left_s / warm / DAY),
        "choices": choices,
    })
}

/// A polyp (`Animals::polyps[i]`): labels and values only. `stage` is `"piece"`, `"young"` or
/// `"adult"`; `tissue`, `symbionts` (a part of it) and `reserve` are mol C of its colony (or,
/// adrift, of its piece); `extension` is its crown's mean (0 to 1, the tissue's whole mean while
/// it has no crown), `stress` its cells' highest (0 to 1) and `age` days. A polyp adrift has
/// no cells: its extension and stress answer 0.
fn polyp(world: &World, i: usize) -> Value {
    use reef_core::animal::polyp::{STAGE_ADULT, STAGE_YOUNG};
    let p = &world.animals.polyps[i];
    let def = &world.animals.defs[usize::from(p.species)];
    let stage = match p.stage {
        STAGE_ADULT => "adult",
        STAGE_YOUNG => "young",
        _ => "piece",
    };
    let colony = world.corals.colonies.iter().find(|c| c.id == p.colony);
    let piece = world.corals.adrift.iter().find(|q| q.id == p.colony);
    let (host, symbionts, reserve) = match (colony, piece) {
        (Some(c), _) => (
            c.cells.iter().map(|k| k.host_c).sum::<f64>(),
            c.cells.iter().map(|k| k.sym_c).sum::<f64>(),
            c.reserve_c,
        ),
        (None, Some(q)) => (q.host_c, q.sym_c, q.reserve_c),
        (None, None) => (0.0, 0.0, 0.0),
    };
    let (extension, stress) = colony.map_or((0.0, 0.0), |c| {
        let below = world.corals.species[c.species as usize].anemone.as_ref().map_or(0, reef_core::coral::anemone::below_crown);
        let crown = if c.cells.len() > below { &c.cells[below..] } else { &c.cells[..] };
        (
            crown.iter().map(|k| f64::from(k.ext)).sum::<f64>() / crown.len().max(1) as f64,
            c.cells.iter().map(|k| f64::from(k.stress)).fold(0.0, f64::max),
        )
    });
    json!({
        "kind": "polyp",
        "id": p.id as u32,
        "species": def.name,
        "latin": def.latin,
        "stage": stage,
        "layer": if p.layer == Layer::Rock { "rock" } else { "front" },
        "x": p.foot.0,
        "y": p.foot.1,
        "tissue": host + symbionts,
        "symbionts": symbionts,
        "reserve": reserve,
        "extension": extension,
        "stress": stress,
        "age": p.age_s / 86_400.0,
        "adrift": p.adrift,
    })
}

fn cell(world: &World, x: usize, y: usize) -> Result<Value, InspectError> {
    let g = &world.grid;
    if x >= g.w || y >= g.h {
        return Err(InspectError::NotFound(format!("no cell at ({x}, {y})")));
    }
    let vol = world.volumes();
    // the film on the glass in front of the cell, where water lies behind the pane
    let tile = reef_core::glass::tile_of(x, y, g.w);
    let glass = (reef_core::glass::open_share(&world.front, None, tile) > 0.0).then(|| {
        let slot = world.glass_base() + tile;
        let (pore, strains) = slot_readings(world, slot, vol.pore_water_m3[slot]);
        json!({ "tile": tile, "pore": pore, "strains": strains })
    });
    let Some(slot) = g.slot(x, y) else {
        let cells = world.light_cells();
        let light = &cells.cell[y * g.w + x];
        return Ok(json!({
            "x": x, "y": y, "kind": "water",
            "light": light.iter().map(|v| *v as f64).collect::<Vec<_>>(),
            "band_nm": (0..N_BANDS).map(band_centre_nm).collect::<Vec<_>>(),
            "par": LightField::par(light),
            "current": current_at(world, x, y),
            "glass": glass,
        }));
    };
    // a rock cell: the keys at the top are its drawn face's; its back and inside follow in
    // the same form
    let drawn = g.face_of(slot).unwrap_or(slot);
    let (pore, strains) = slot_readings(world, drawn, vol.pore_water_m3[drawn]);
    let kind = if g.kind(x, y) == CellKind::Rock { "rock" } else { "sand" };
    let mut v = json!({ "x": x, "y": y, "kind": kind, "pore": pore, "strains": strains,
        "current": current_at(world, x, y), "glass": glass });
    if let Some(c) = copepods(world, drawn) {
        v["copepods"] = c;
    }
    if drawn != slot {
        let (pore, strains) = slot_readings(world, slot, vol.pore_water_m3[slot]);
        v["back"] = json!({ "pore": pore, "strains": strains });
        if let Some(c) = copepods(world, slot) {
            v["back"]["copepods"] = c;
        }
    }
    if let Some(inside) = g.inside_of(slot) {
        let (pore, strains) = slot_readings(world, inside, vol.pore_water_m3[inside]);
        v["inside"] = json!({ "pore": pore, "strains": strains });
    }
    Ok(v)
}

/// The copepods (Tisbe) hidden in a slot's pool, `{"young","adult","c"}` (heads of each stage
/// and their carbon, mol C), or `None` where the slot holds no copepod pool. The other species'
/// pools at the slot (worms, amphipods) are not counted.
fn copepods(world: &World, slot: usize) -> Option<Value> {
    let tisbe = world.animals.defs.iter().position(|d| d.name == "tisbe").map(|i| i as u16);
    let mut held = world.animals.pools.iter().filter(|p| p.slot as usize == slot && Some(p.species) == tisbe).peekable();
    held.peek()?;
    let (mut young, mut adult, mut c) = (0.0, 0.0, 0.0);
    for p in held {
        young += p.young.n;
        adult += p.adult.n;
        c += p.carbon();
    }
    Some(json!({ "young": young, "adult": adult, "c": c }))
}

/// The current at a cell, `{"front","rock","back"}`: each layer's mean over its slabs,
/// `[vx, vy, vz]` m/s (along the tank, down, front to back), `null` where the layer is rock
/// or sand.
fn current_at(world: &World, x: usize, y: usize) -> Value {
    use reef_core::current::{BACK_SLABS, FRONT_SLABS, ROCK_SLABS};
    let mean = |slabs: std::ops::Range<usize>, open: bool| {
        if !open {
            return Value::Null;
        }
        let n = slabs.len() as f64;
        let mut m = [0.0f64; 3];
        for s in slabs {
            let v = world.current.at(s, x, y);
            (0..3).for_each(|k| m[k] += v[k] as f64 / n);
        }
        json!(m)
    };
    json!({
        "front": mean(FRONT_SLABS, world.front.kind(x, y) == CellKind::Water),
        "rock": mean(ROCK_SLABS, world.grid.kind(x, y) == CellKind::Water),
        "back": mean(BACK_SLABS, true),
    })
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

/// The entry of the polyp whose body colony `id` is (`polyp`), or None for a coral's colony: an
/// anemone's colony and its cells are asked as the animal (design, section 7).
fn polyp_of(world: &World, id: u32) -> Option<Value> {
    world.animals.polyps.iter().position(|p| p.colony == id).map(|i| polyp(world, i))
}

/// A coral colony: what it is, its stores, the flow round it and the mean of what its living
/// patches sense and answer (empty for a dead colony). A polyp's colony answers the polyp's
/// entry (`polyp`).
fn colony(world: &World, id: u32) -> Result<Value, InspectError> {
    let i = world
        .corals
        .colonies
        .iter()
        .position(|c| c.id == id)
        .ok_or_else(|| InspectError::NotFound(format!("no colony {id}")))?;
    let c = &world.corals.colonies[i];
    if let Some(v) = polyp_of(world, c.id) {
        return Ok(v);
    }
    let sp = &world.corals.species[c.species as usize];
    let patches = c.cells.iter().filter(|cell| cell.host_c > 0.0).count();
    let (mut mean_in, mut mean_out) = (Vec::new(), Vec::new());
    // one pass over the colony; the means are over its patches that hold tissue
    let views: Vec<_> =
        world.colony_views(i).into_iter().zip(&c.cells).filter(|(_, cell)| cell.host_c > 0.0).map(|(v, _)| v).collect();
    if !views.is_empty() {
        let n = views.len() as f32;
        mean_in = (0..INPUT_NAMES.len()).map(|k| views.iter().map(|v| v.inputs[k]).sum::<f32>() / n).collect();
        mean_out = (0..OUTPUT_NAMES.len()).map(|k| views.iter().map(|v| v.outputs[k]).sum::<f32>() / n).collect();
    }
    let host: f64 = c.cells.iter().map(|cell| cell.host_c).sum();
    let sym: f64 = c.cells.iter().map(|cell| cell.sym_c).sum();
    let flow = world.colony_current(i);
    let controller = match &c.behaviour {
        reef_core::coral::controller::CoralBehaviour::Network(_) => "network",
        reef_core::coral::controller::CoralBehaviour::Rule(_) => "rule",
        reef_core::coral::controller::CoralBehaviour::Polyp(_) => "polyp",
    };
    let mut v = json!({
        "id": c.id,
        "species": sp.name,
        "latin": sp.latin,
        "form": c.form,
        "layer": layer_name(c.layer),
        "alive": c.alive,
        "cells": c.cells.len(),
        "patches": patches,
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
        "controller": controller,
    });
    if let reef_core::coral::controller::CoralBehaviour::Rule(dials) = &c.behaviour {
        v["dials"] = Value::Array(
            sp.dials.iter().zip(dials.0).map(|(d, v)| json!({ "name": d.name, "value": v })).collect(),
        );
    }
    Ok(v)
}

/// One coral patch (a fine cell of a layer): its light, its tissue per m² of its face and
/// what its network senses and answers. A cell inside a branch or of a dead colony has no
/// tissue: its tissue values are 0 and `inputs` and `outputs` are empty. A cell of a polyp's
/// body answers the polyp's entry (`polyp`).
fn patch(world: &World, layer: Layer, x: usize, y: usize) -> Result<Value, InspectError> {
    let occ = &world.corals.occ[layer as usize];
    if x >= occ.w || y >= occ.h {
        return Err(InspectError::NotFound(format!("no cell at ({x}, {y})")));
    }
    if occ.get(x, y) == reef_core::coral::FREE {
        return Err(InspectError::NotFound(format!("no coral at ({x}, {y})")));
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
    if let Some(v) = polyp_of(world, c.id) {
        return Ok(v);
    }
    let cell = &c.cells[k];
    let area = c.patch_area_m2(&world.corals.species[c.species as usize]);
    // one pass over the colony gives the light and the network's view of every cell
    let mut views = world.colony_views(i);
    // a dead colony has no views, but its cells still have light
    let (light, view) = if k < views.len() {
        let v = views.swap_remove(k);
        (v.light, if cell.host_c > 0.0 { Some(v) } else { None })
    } else {
        (world.face_light(i)[k], None)
    };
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
        "inputs": view.as_ref().map(|v| v.inputs.to_vec()).unwrap_or_default(),
        "outputs": view.as_ref().map(|v| v.outputs.to_vec()).unwrap_or_default(),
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
/// Hands every chem row of the measurement log's day files `from_day..=to_day` to `row`, in
/// the files' order. A missing day file is skipped; any other read failure is an error in words.
pub fn chem_rows(log_dir: &Path, from_day: u64, to_day: u64, mut row: impl FnMut(&Value)) -> Result<(), String> {
    for day in from_day..=to_day {
        let path = log_dir.join(format!("measurements-day-{day:06}.jsonl"));
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
        };
        for line in text.lines() {
            // Cheap test first: most rows are not chem rows.
            if !line.contains("\"chem\"") {
                continue;
            }
            let Ok(r) = serde_json::from_str::<Value>(line) else { continue };
            if r["kind"] == "chem" {
                row(&r);
            }
        }
    }
    Ok(())
}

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
    chem_rows(log_dir, from_day, to_day, |row| {
        if let (Some(step), Some(v)) = (row["step"].as_u64(), row[field].as_f64()) {
            if step > current_step {
                return;
            }
            while points.last().is_some_and(|(kept, _)| *kept >= step) {
                points.pop();
            }
            points.push((step, v));
        }
    })
    .map_err(InspectError::Internal)?;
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
    use reef_core::animal::Animal;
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
    fn cell_answers_face_back_and_inside() {
        let mut w = world(7);
        let (surface, inside) = w.grid.inside_pairs()[0];
        let (surface, inside) = (surface as usize, inside as usize);
        let face = w.grid.face_of(surface).unwrap();
        let (x, y) = w.grid.slot_xy(surface);
        assert_eq!(w.grid.kind(x, y), CellKind::Rock);
        for s in &mut w.reg.strains {
            for slot in [surface, inside, face] {
                s.pore_c[slot] = 0.0;
            }
        }
        let (a, b) = (w.reg.strains[0].id as u64, w.reg.strains[1].id as u64);
        w.reg.strains[0].pore_c[face] = 2e-9;
        w.reg.strains[1].pore_c[face] = 1e-9;
        w.reg.strains[0].pore_c[surface] = 7e-9;
        w.reg.strains[1].pore_c[inside] = 5e-9;
        let vol = w.volumes();
        // different amounts, so that one slot read as another would show
        w.pore.f[Field::O2 as usize][face] = 0.2 * vol.pore_water_m3[face];
        w.pore.f[Field::O2 as usize][surface] = 0.15 * vol.pore_water_m3[surface];
        w.pore.f[Field::O2 as usize][inside] = 0.01 * vol.pore_water_m3[inside];
        w.pore.f[Field::No3 as usize][inside] = 3e-3 * vol.pore_water_m3[inside];
        let v = answer(&w, &Question::Cell { x, y }, false).unwrap();
        assert_eq!(v["kind"], "rock");
        // the top-level keys are the drawn face's, per m³ of the face's own water
        assert!((v["pore"]["O2"].as_f64().unwrap() - 0.2).abs() < 1e-12, "{v}");
        assert_eq!(listed(&v["strains"]), vec![(a, 2e-9), (b, 1e-9)]);
        // the hidden back in the same form
        let back = &v["back"];
        assert!(back.is_object(), "{v}");
        assert!((back["pore"]["O2"].as_f64().unwrap() - 0.15).abs() < 1e-12, "{v}");
        assert_eq!(listed(&back["strains"]), vec![(a, 7e-9)]);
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
        assert!(sand.get("inside").is_none() && sand.get("back").is_none(), "{sand}");
        let water = answer(&w, &Question::Cell { x: 5, y: 0 }, false).unwrap();
        assert!(water.get("inside").is_none() && water.get("back").is_none(), "{water}");
    }

    #[test]
    fn the_phototroph_layer_counts_a_rock_cells_face() {
        let mut w = world(7);
        for s in &mut w.reg.strains {
            s.pore_c.iter_mut().for_each(|c| *c = 0.0);
        }
        let i = w.reg.strains.iter().position(|s| s.has(Ability::Photo)).expect("a phototroph");
        let (back, _) = w.grid.inside_pairs()[0];
        let face = w.grid.face_of(back as usize).unwrap();
        w.reg.strains[i].pore_c[face] = 1e-9;
        let (x, y) = w.grid.slot_xy(back as usize);
        let v = answer(&w, &Question::Layer { name: "phototrophs".into() }, false).unwrap();
        assert_eq!(v["hi"].as_f64().unwrap(), 1e-9, "the face's carbon is counted: {}", v["hi"]);
        assert_eq!(v["cells"][y * w.grid.w + x].as_u64().unwrap(), 254);
    }

    #[test]
    fn a_layer_is_a_byte_per_cell_on_its_own_scale() {
        assert_eq!(layer_byte(0.5, 0.0, 1.0, false), 127);
        assert_eq!(layer_byte(7.0, 0.0, 1.0, false), 254);
        assert_eq!(layer_byte(1.0e-2, 1.0e-4, 1.0, true), 127);
        assert_eq!(layer_byte(0.0, 1.0e-4, 1.0, true), 0);
        let w = world(7);
        let g = &w.grid;
        for name in LAYERS {
            let v = answer(&w, &Question::Layer { name: name.into() }, false).unwrap();
            assert_eq!(v["name"], name);
            if ["reserve", "stress"].contains(&name) {
                assert!(v["colonies"].is_array(), "{name}");
                continue;
            }
            let cells = v["cells"].as_array().unwrap();
            assert_eq!(cells.len(), g.w * g.h, "{name}");
            assert!(v["hi"].as_f64().unwrap() > v["lo"].as_f64().unwrap(), "{name}");
            // microbes live in rock and sand, the current runs in the water
            for (i, b) in cells.iter().enumerate() {
                let water = g.kind(i % g.w, i / g.w) == CellKind::Water;
                let none = b.as_u64().unwrap() == LAYER_NONE as u64;
                match name {
                    "light" | "animals" => assert!(!none),
                    "current" => assert_eq!(none, !water, "{name} at {i}"),
                    _ => assert_eq!(none, water, "{name} at {i}"),
                }
            }
        }
        assert!(matches!(answer(&w, &Question::Layer { name: "no".into() }, false), Err(InspectError::NotFound(_))));
    }

    #[test]
    fn a_cell_layer_shows_the_front_layers_sand_on_the_same_scale() {
        let mut w = world(7);
        for s in &mut w.reg.strains {
            s.pore_c.iter_mut().for_each(|c| *c = 0.0);
        }
        let i = w.reg.strains.iter().position(|s| s.has(Ability::Photo)).expect("a phototroph");
        let fg = &w.front;
        // the most carbon is on the front layer's sand: its cell gets the top of the scale
        let j = 3;
        w.reg.strains[i].pore_c[w.grid.n_slots() + j] = 1e-9;
        let (x, y) = fg.slot_xy(j);
        let v = answer(&w, &Question::Layer { name: "phototrophs".into() }, false).unwrap();
        assert_eq!(v["hi"].as_f64().unwrap(), 1e-9);
        let front = v["front"].as_array().unwrap();
        assert_eq!(front.len(), fg.w * fg.h);
        assert_eq!(front[y * fg.w + x].as_u64().unwrap(), 254);
        for (c, b) in front.iter().enumerate() {
            let sand = fg.kind(c % fg.w, c / fg.w) == CellKind::Sand;
            assert_eq!(b.as_u64().unwrap() == LAYER_NONE as u64, !sand, "front cell {c}");
        }
        // the front sand's light: the light of the open water right above its top, unshadowed
        let v = answer(&w, &Question::Layer { name: "light".into() }, false).unwrap();
        let top = (0..fg.h).find(|&y| fg.kind(x, y) == CellKind::Sand).unwrap();
        assert!(v["front"][top * fg.w + x].as_u64().unwrap() != LAYER_NONE as u64);
    }

    #[test]
    fn a_microbe_layer_shows_the_glass_on_the_same_scale() {
        let mut w = world(7);
        for s in &mut w.reg.strains {
            s.pore_c.iter_mut().for_each(|c| *c = 0.0);
        }
        let i = w.reg.strains.iter().position(|s| s.has(Ability::Photo)).expect("a phototroph");
        let tiles = reef_core::glass::n_tiles(w.grid.w, w.grid.h);
        let t = (0..tiles).find(|&t| reef_core::glass::open_share(&w.front, None, t) == 1.0).unwrap();
        let g = w.glass_base();
        w.reg.strains[i].pore_c[g + t] = 1e-9;
        let v = answer(&w, &Question::Layer { name: "phototrophs".into() }, false).unwrap();
        assert_eq!(v["hi"].as_f64().unwrap(), 1e-9, "the glass counts toward the scale");
        let glass = v["glass"].as_array().unwrap();
        assert_eq!(glass.len(), tiles);
        assert_eq!(glass[t].as_u64().unwrap(), 254);
        assert_eq!(v["glass_tile"], reef_core::glass::GLASS_TILE);
        let closed = (0..tiles).find(|&t| reef_core::glass::open_share(&w.front, None, t) == 0.0).unwrap();
        assert_eq!(glass[closed].as_u64().unwrap(), LAYER_NONE as u64, "no glass film behind sand");
        // a cell's answer holds the film on the glass in front of it
        let (x, y) = reef_core::glass::tile_cells(t, w.grid.w, w.grid.h).next().unwrap();
        let c = answer(&w, &Question::Cell { x, y }, false).unwrap();
        assert_eq!(c["glass"]["tile"], t);
        assert_eq!(c["glass"]["strains"][0]["mol_c"].as_f64().unwrap(), 1e-9);
    }

    #[test]
    fn the_animals_layer_counts_heads_per_cell() {
        let mut w = world(7);
        let g = w.grid.clone();
        let one = w.animals.list[0].clone();
        w.animals.list.clear();
        w.animals.pools.clear();
        // three in fine cells (4.5, 2.9) and (5.9, 3.1) of cell (2, 1), one in cell (0, 0)
        for (id, x, y) in [(1, 4.5, 2.9), (2, 5.9, 3.1), (3, 5.0, 2.0), (4, 0.2, 0.2)] {
            w.animals.list.push(Animal { id, x, y, ..one.clone() });
        }
        let v = answer(&w, &Question::Layer { name: "animals".into() }, false).unwrap();
        let heads = v["species"][0]["heads"].as_array().unwrap();
        assert_eq!(v["species"][0]["name"], "tisbe");
        assert_eq!(heads.len(), g.w * g.h);
        assert_eq!((heads[g.w + 2].as_u64(), heads[0].as_u64()), (Some(3), Some(1)));
        assert_eq!(heads.iter().map(|h| h.as_u64().unwrap()).sum::<u64>(), 4);
        assert_eq!(v["hi"], 3.0);
        assert_eq!((v["cells"][g.w + 2].as_u64(), v["cells"][1].as_u64()), (Some(254), Some(0)));
    }

    #[test]
    fn animal_answer_names_its_representation_and_dials() {
        let w = world(7);
        let a = &w.animals.list[2];
        let v = answer(&w, &Question::Animal { id: a.id as u32 }, false).unwrap();
        assert_eq!(v["represents"], 1);
        let dials = v["dials"].as_array().unwrap();
        let names: Vec<&str> = dials.iter().map(|d| d["name"].as_str().unwrap()).collect();
        assert_eq!(names, reef_core::animal::rule::Rule::Tisbe.dial_names());
        for (d, want) in dials.iter().zip(a.dials.0) {
            assert_eq!(d["value"].as_f64(), Some(f64::from(want)));
        }
    }

    #[test]
    fn a_copepod_on_the_glass_is_on_the_glass() {
        let mut w = world(7);
        let a = &mut w.animals.list[2];
        (a.layer, a.on_glass) = (Layer3::Front, true);
        let id = a.id as u32;
        let v = answer(&w, &Question::Animal { id }, false).unwrap();
        assert_eq!(v["layer"].as_str(), Some("glass"));
    }

    /// A trochus adult of id `id` at fine (x, y) of the rock layer, with starting dials.
    fn snail(w: &World, id: u64, x: f32, y: f32) -> reef_core::animal::Forager {
        let sp = w.animals.defs.iter().position(|d| d.name == "trochus").unwrap();
        let mut f = reef_core::animal::Forager::of(&w.animals.defs[sp], sp as u16, id);
        (f.a.x, f.a.y) = (x, y);
        f
    }

    #[test]
    fn a_forager_answer_tells_its_rule_and_dials() {
        let mut w = world(7);
        w.animals.foragers.clear();
        let id = w.animals.next_id;
        let mut f = snail(&w, id, 10.0, 10.0);
        f.state.blocked_steps = 7;
        let expected = f.a.dials;
        w.animals.foragers.push(f);
        let v = answer(&w, &Question::Animal { id: id as u32 }, false).unwrap();
        assert_eq!((v["species"].as_str(), v["represents"].as_u64()), (Some("trochus"), Some(1)));
        assert_eq!((v["layer"].as_str(), v["stage"].as_str()), (Some("rock"), Some("adult")));
        assert_eq!(v["rule"].as_str(), Some("Trochus"));
        assert_eq!(v["blocked_steps"].as_u64(), Some(7));
        let dials = v["dials"].as_array().unwrap();
        let names: Vec<&str> = dials.iter().map(|d| d["name"].as_str().unwrap()).collect();
        assert_eq!(names, reef_core::animal::rule::Rule::Trochus.dial_names());
        for (d, want) in dials.iter().zip(expected.0) {
            assert_eq!(d["value"].as_f64(), Some(f64::from(want)));
        }
        assert!(v.get("brain").is_none());
        w.animals.foragers[0].a.on_glass = true;
        w.animals.foragers[0].a.layer = Layer3::Front;
        let v = answer(&w, &Question::Animal { id: id as u32 }, false).unwrap();
        assert_eq!(v["layer"].as_str(), Some("glass"));
    }

    #[test]
    fn add_animal_brain_choices_give_the_same_starting_rule_dials() {
        use reef_core::equipment::BrainChoice;
        let w = world(7);
        let (x, y) = w.rock_sites()[0];
        let add = |brain| {
            let mut w = w.clone();
            w.animals.foragers.clear();
            w.apply(reef_core::Command::AddAnimal {
                species: "trochus".into(), brain, layer: Layer3::Rock, glass: false, x, y,
            }).unwrap();
            w.animals.foragers[0].a.dials
        };
        let naive = add(BrainChoice::Naive);
        assert_eq!(naive, add(BrainChoice::Stock(0)));
        assert_eq!(naive, reef_core::animal::rule::starting_dials(&w.animals.defs[1].dials));
    }

    #[test]
    fn api_animal_says_face() {
        let mut w = world(7);
        w.animals.foragers.clear();
        let id = w.animals.next_id;
        let mut f = snail(&w, id, 10.0, 10.0);
        f.a.on_face = true;
        w.animals.foragers.push(f);
        let v = answer(&w, &Question::Animal { id: id as u32 }, false).unwrap();
        assert_eq!(v["layer"].as_str(), Some("face"));
        let a = &mut w.animals.list[0];
        a.on_face = true;
        let low = a.id as u32;
        let v = answer(&w, &Question::Animal { id: low }, false).unwrap();
        assert_eq!(v["layer"].as_str(), Some("face"), "a copepod too");
    }

    #[test]
    fn api_animal_says_sex() {
        let mut w = world(7);
        w.animals.foragers.clear();
        for (k, female) in [(0, true), (1, false)] {
            let id = w.animals.next_id + k;
            let mut f = snail(&w, id, 10.0, 10.0);
            f.a.female = female;
            w.animals.foragers.push(f);
            let v = answer(&w, &Question::Animal { id: id as u32 }, false).unwrap();
            assert_eq!(v["sex"].as_str(), Some(if female { "female" } else { "male" }));
        }
        let low = w.animals.list[0].id as u32;
        let v = answer(&w, &Question::Animal { id: low }, false).unwrap();
        assert!(v.get("sex").is_none(), "a copepod has none");
    }

    /// A tank with one crab of the first network, and the crab's id.
    fn with_a_crab() -> (World, u32) {
        let mut w = world(7);
        let id = w.animals.next_id;
        w.animals.next_id += 1;
        let mut f = reef_core::animal::Forager::of(&w.animals.defs[5].clone(), 5, id);
        (f.a.x, f.a.y, f.a.on_surface) = (10.0, 10.0, true);
        w.animals.foragers = vec![f];
        (w, id as u32)
    }

    fn asked(w: &World, id: u32) -> Value {
        answer(w, &Question::Animal { id }, false).unwrap()["crab"].clone()
    }

    #[test]
    fn a_crab_answers_what_it_does_and_prefers() {
        let (mut w, id) = with_a_crab();
        let chances = |v: &Value, which: &str| -> Vec<f64> {
            v["choices"].as_array().unwrap().iter().map(|c| c[which].as_f64().unwrap()).collect()
        };
        let v = asked(&w, id);
        assert_eq!((v["doing"].as_str(), v["hidden"].as_bool()), (Some("shelter"), Some(false)));
        let names: Vec<&str> = v["choices"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["shelter", "graze", "hunt", "nip", "explore", "mate"]);
        let (now, first) = (chances(&v, "now"), chances(&v, "at_first"));
        assert!((now.iter().sum::<f64>() - 1.0).abs() < 1e-5 && (first.iter().sum::<f64>() - 1.0).abs() < 1e-5);
        assert_eq!(now, first, "it has learned nothing yet");

        let c = w.animals.foragers[0].crab.as_mut().unwrap();
        // the bias of its second choice, to graze
        c.mind.now.0[reef_core::animal::crab_net::BP + 1] += 1.0;
        let v = asked(&w, id);
        let (now, still) = (chances(&v, "now"), chances(&v, "at_first"));
        assert_eq!(still, first, "what it was born with stays");
        assert!(now[1] > first[1] && (now.iter().sum::<f64>() - 1.0).abs() < 1e-5, "{now:?} {first:?}");

        let c = f_crab(&mut w);
        let father = Box::new(c.genome.clone());
        c.brood = Some(reef_core::animal::crab::Brood { eggs: 700.0, c_each: 1e-7, left_s: 2.0 * 86_400.0, father });
        (c.soft_s, c.reward_yesterday) = (7_200.0, 1.5);
        w.temp_c = 25.0;
        let v = asked(&w, id);
        assert_eq!((v["eggs"].as_f64(), v["hatch_days"].as_f64()), (Some(700.0), Some(2.0)));
        assert_eq!((v["soft_h"].as_f64(), v["reward_yesterday"].as_f64()), (Some(2.0), Some(1.5)));

        let low = w.animals.list[0].id as u32;
        assert!(asked(&w, low).is_null(), "a copepod has no such answer");
    }

    #[test]
    fn every_crab_answers_finite_numbers() {
        let numbers = |v: &Value| {
            for name in ["soft_h", "next_moult_days", "reward_today", "reward_yesterday", "eggs"] {
                assert!(v[name].as_f64().is_some_and(|x| x.is_finite() && x >= 0.0), "{name}: {v}");
            }
            let choices = v["choices"].as_array().unwrap();
            assert!(choices.len() == 6 && choices.iter().all(|c| c["now"].is_number() && c["at_first"].is_number()), "{v}");
        };
        let (mut w, id) = with_a_crab();
        numbers(&asked(&w, id));
        // one just settled: tiny, without a reserve or a shell
        let f = &mut w.animals.foragers[0];
        (f.a.c, f.a.reserve, f.a.stage, f.shell_mol) = (1e-9, 0.0, 0, 0.0);
        f.crab.as_mut().unwrap().size_c = 1e-9;
        numbers(&asked(&w, id));
        // one whose moult is long overdue
        f_crab(&mut w).moult_s = 1e9;
        numbers(&asked(&w, id));
        assert_eq!(asked(&w, id)["next_moult_days"], 0.0);
        assert!(asked(&w, id)["hatch_days"].is_null(), "no eggs, no day of hatching");
    }

    fn f_crab(w: &mut World) -> &mut reef_core::animal::crab::CrabState {
        w.animals.foragers[0].crab.as_mut().unwrap()
    }

    #[test]
    fn the_animals_layer_counts_foragers_too() {
        let mut w = world(7);
        w.animals.list.clear();
        w.animals.foragers.clear();
        w.animals.foragers.push(snail(&w, 5, 4.5, 2.9));
        let v = answer(&w, &Question::Layer { name: "animals".into() }, false).unwrap();
        let heads = v["species"][1]["heads"].as_array().unwrap();
        assert_eq!(v["species"][1]["name"], "trochus");
        assert_eq!(heads.iter().map(|h| h.as_u64().unwrap()).sum::<u64>(), 1);
        assert_eq!(heads[w.grid.w + 2].as_u64(), Some(1));
    }

    #[test]
    fn the_animals_layer_counts_hidden_amphipods() {
        let w = world(7);
        let sp = w.animals.defs.iter().position(|d| d.name == "elasmopus").unwrap();
        let rep = f64::from(w.animals.defs[sp].represents);
        let hidden: f64 = w.animals.pools.iter().filter(|p| usize::from(p.species) == sp).map(|p| p.heads()).sum();
        let out = w.animals.list.iter().filter(|a| usize::from(a.species) == sp).count() as f64 * rep;
        assert!(hidden > 0.0, "a new tank's rock brings amphipods");
        let v = answer(&w, &Question::Layer { name: "animals".into() }, false).unwrap();
        assert_eq!(v["species"][sp]["name"], "elasmopus");
        let heads = v["species"][sp]["heads"].as_array().unwrap();
        let sum: u64 = heads.iter().map(|h| h.as_u64().unwrap()).sum();
        assert_eq!(sum, (hidden + out).round() as u64);
    }

    #[test]
    fn whole_heads_keep_the_sum_and_go_where_most_are() {
        assert_eq!(whole_heads(&[0.3, 0.3, 0.3, 0.1]), vec![1, 0, 0, 0]);
        assert_eq!(whole_heads(&[0.2, 0.45, 0.35]), vec![0, 1, 0]);
        assert_eq!(whole_heads(&[2.6, 0.4, 1.0]), vec![3, 0, 1]);
        assert_eq!(whole_heads(&[f64::NAN, -1.0, 0.4]), vec![0, 0, 0]);
        assert!(whole_heads(&[]).is_empty());
    }

    #[test]
    fn the_animals_layer_counts_hidden_worms() {
        let w = world(7);
        let worm = w.animals.defs.iter().position(|d| d.name == "capitella").unwrap();
        let want = w.animals.heads_of(worm as u16);
        assert!(want > 1.0, "{want} worms");
        let v = answer(&w, &Question::Layer { name: "animals".into() }, false).unwrap();
        assert_eq!(v["species"][worm]["name"], "capitella");
        let heads: u64 = v["species"][worm]["heads"].as_array().unwrap().iter().map(|h| h.as_u64().unwrap()).sum();
        assert_eq!(heads, want.round() as u64, "every worm counted, hidden ones too");
    }

    #[test]
    fn inspect_animals_layer_includes_represents_and_hidden_pools_and_separates_resting() {
        let mut w = world(7);
        let mut t = w.animals.list[0].clone();
        w.animals.list.clear();
        w.animals.foragers.clear();
        w.animals.pools.clear();
        let mut f = snail(&w, 55, 4.5, 2.9);
        f.a.female = false;
        f.a.brood_s = 3600.0;
        w.animals.foragers.push(f);
        let a_info = answer(&w, &Question::Animal { id: 55 }, false).unwrap();
        assert_eq!(a_info["brooding"], false);
        assert_eq!(a_info["resting"], true);

        // Add 1 visible Tisbe + 500 pooled Tisbe in rock slot 0.
        t.id = 100;
        t.x = 4.5;
        t.y = 2.9;
        w.animals.list.push(t);
        w.animals.pools.push(reef_core::animal::pool::Pool {
            slot: 0,
            species: 0,
            young: reef_core::animal::pool::Heads { n: 200.0, c: 1e-6, reserve: 1e-7, harm: 0.0 },
            adult: reef_core::animal::pool::Heads { n: 300.0, c: 2e-6, reserve: 2e-7, harm: 0.0 },
            dials: reef_core::behaviour::Dials([0.0; reef_core::behaviour::N_DIALS]),
            hiding: Default::default(),
            waiting: 0.0,
        });
        let v = answer(&w, &Question::Layer { name: "animals".into() }, false).unwrap();
        let tisbe_heads: u64 = v["species"][0]["heads"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h.as_u64().unwrap())
            .sum();
        assert_eq!(tisbe_heads, 501, "1 visible + 500 hidden pool heads");
    }

    #[test]
    fn inspect_answers_an_animal() {
        let w = world(7);
        let a = &w.animals.list[3];
        let v = answer(&w, &Question::Animal { id: a.id as u32 }, false).unwrap();
        assert_eq!(v["id"], a.id);
        assert_eq!((v["species"].as_str(), v["layer"].as_str()), (Some("tisbe"), Some("rock")));
        let stage = &w.animals.defs[0].stages[usize::from(a.stage)].name;
        assert_eq!(v["stage"].as_str(), Some(stage.as_str()));
        assert_eq!(v["c"], a.c);
        let share = v["reserve_share"].as_f64().unwrap();
        assert!(share > 0.0 && share <= 1.0, "{share}");
        assert_eq!((v["x"].as_f64(), v["on_surface"].as_bool()), (Some(f64::from(a.x)), Some(a.on_surface)));
        assert!(matches!(answer(&w, &Question::Animal { id: u32::MAX }, false), Err(InspectError::NotFound(_))));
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
            let _ = answer(&a, &Question::Layer { name: "phototrophs".into() }, false);
            let _ = answer(&a, &Question::Equipment, false);
        }
        assert_eq!(a.to_bytes(), b.to_bytes());
        a.step();
        b.step();
        assert_eq!(a.to_bytes(), b.to_bytes());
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
        equip["schedule_default"] = json!(reef_core::light::default_schedule());
        equip["lamp_strength"] = json!(w.equip.lamp.strength());
        equip["lamp_strength_min"] = json!(reef_core::light::LAMP_STRENGTH_MIN);
        equip["lamp_strength_max"] = json!(reef_core::light::LAMP_STRENGTH_MAX);
        equip["turbines"] = json!(turbines(&w));
        equip["turbine_max"] = json!(reef_core::equipment::MAX_TURBINE_TURNOVER);
        assert_eq!(v, equip);
        // two turbines, each at its default flow, and a set one at what was set
        let t = v["turbines"].as_array().unwrap();
        assert_eq!(t.len(), 2);
        let p = &w.params.hydro;
        for (turbine, want) in [(0, p.turbine_turnover_per_h), (1, p.upper_turnover_per_h)] {
            assert!((t[turbine]["turnover_per_h"].as_f64().unwrap() - want).abs() < 1e-9, "{turbine}");
        }
        w.apply(reef_core::Command::SetTurbine { turbine: 1, turnover_per_h: 18.0 }).unwrap();
        let v = answer(&w, &Question::Equipment, false).unwrap();
        assert!((v["turbines"][1]["turnover_per_h"].as_f64().unwrap() - 18.0).abs() < 1e-9);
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
        assert_eq!(v["controller"], "network");
        assert!(v.get("dials").is_none());
        assert_eq!(v["mean_inputs"].as_array().unwrap().len(), INPUT_NAMES.len());
        assert_eq!(v["mean_outputs"].as_array().unwrap().len(), OUTPUT_NAMES.len());
        assert_eq!(v["input_names"].as_array().unwrap().len(), INPUT_NAMES.len());
        assert_eq!(answer(&w, &Question::Colony { id: w.corals.colonies[2].id }, false).unwrap()["layer"], "front");
        let mut rules = w.clone();
        rules.corals.use_rules();
        let v = answer(&rules, &Question::Colony { id: rules.corals.colonies[0].id }, false).unwrap();
        assert_eq!(v["controller"], "rule");
        let names: Vec<&str> = v["dials"].as_array().unwrap().iter().map(|d| d["name"].as_str().unwrap()).collect();
        assert_eq!(names, rules.corals.species[0].rule.dial_names());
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

    fn sheet(w: &World, known: &Known, name: &str) -> Value {
        answer_known(w, known, &Question::Species { name: name.into() }).unwrap()
    }

    fn checks(v: &Value) -> Vec<(String, bool)> {
        v["checks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| (c["need"].as_str().unwrap().to_string(), c["met"].as_bool().unwrap()))
            .collect()
    }

    #[test]
    fn a_sheet_checks_each_need() {
        let mut w = coral_tank();
        // so little alkalinity that aragonite is undersaturated
        w.pool[Field::Alk as usize] *= 0.2;
        let known = Known::of(&w);
        let poc = sheet(&w, &known, "pocillopora_damicornis");
        assert!(poc["sheet"]["summary"].as_str().unwrap().contains("Cauliflower coral"));
        assert!(poc["sheet"]["care"][0]["source"].is_null(), "a source is for the sheet's file only");
        assert!(!poc["sheet"]["care"].as_array().unwrap().is_empty());
        assert_eq!(poc["stress_light_conditions"], STRESS_LIGHT_CONDITIONS);
        assert_eq!(poc["forms"][0]["name"], "pink");
        let needs = |v: &Value| checks(v).into_iter().map(|(n, _)| n).collect::<Vec<_>>();
        assert_eq!(needs(&poc), ["light", "current", "temperature", "saturation", "food"]);
        let met = |v: &Value, need: &str| checks(v).into_iter().find(|(n, _)| n == need).unwrap().1;
        assert!(!met(&poc, "saturation"));
        assert!(met(&poc, "temperature") && met(&poc, "food"));
        let saturation = &poc["checks"][3];
        assert!(saturation["value"].as_f64().unwrap() < 1.0 && saturation["places"].is_null());
        // light and current count the places where a frag can stand and has them
        assert_eq!(poc["checks"][0]["places"], poc["places"]["lit"]);
        assert_eq!(poc["checks"][1]["places"], poc["places"]["swept"]);
        assert_eq!(met(&poc, "light"), known.places[0].lit > 0);
        // their values are the brightest noon light and the fastest current where a frag can stand
        assert_eq!(poc["checks"][0]["value"].as_f64().unwrap(), known.places[0].par_most);
        assert_eq!(poc["checks"][1]["value"].as_f64().unwrap(), known.places[0].flow_most);
        assert!(known.places[0].par_most > 0.0 && known.places[0].flow_most > 0.0);
        assert!(poc["places"]["standable"].as_u64().unwrap() > 0);
        assert_eq!(poc["needs"]["omega_min"], 1.0);
        assert_eq!(poc["stock"].as_u64(), Some(w.corals.species[0].stock.len() as u64), "the stock is counted");
        assert!(poc["stock"].as_u64().unwrap() > 0 && poc["places"]["both"].is_number());
        // a soft coral lays down no skeleton: nothing to check against the saturation
        let xenia = sheet(&w, &known, "pulsing_xenia");
        assert_eq!(needs(&xenia), ["light", "current", "temperature", "food"]);
        assert!(xenia["needs"]["omega_min"].is_null());
        // the list names both
        let list = answer(&w, &Question::SpeciesList, false).unwrap();
        assert_eq!(list[0]["name"], "pocillopora_damicornis");
        assert_eq!(list[1]["plan"], "SoftStalked");
        assert_eq!(list[0]["forms"], json!(["pink", "green", "brown"]));
    }

    #[test]
    fn a_full_tank_says_so_in_its_places_and_its_species() {
        let w = coral_tank();
        let known = Known::of(&w);
        let ask = |w: &World, known: &Known, q: Question| answer_known(w, known, &q).unwrap();
        let places = || Question::Places { name: "pocillopora_damicornis".into() };
        let species = || Question::Species { name: "pocillopora_damicornis".into() };
        assert_eq!(ask(&w, &known, places())["full"], false);
        assert_eq!(ask(&w, &known, species())["places"]["full"], false);
        let mut full = w.clone();
        full.params.coral.max_patches = full.corals.n_patches();
        let known = Known::of(&full);
        let v = ask(&full, &known, places());
        assert_eq!((v["full"].clone(), v["rock"].clone(), v["front"].clone()), (json!(true), json!([]), json!([])));
        assert_eq!(ask(&full, &known, species())["places"]["full"], true);
    }

    #[test]
    fn places_answer_is_the_kept_spots() {
        let w = coral_tank();
        let known = Known::of(&w);
        let v = answer_known(&w, &known, &Question::Places { name: "pocillopora_damicornis".into() }).unwrap();
        let triples = |name: &str| -> Vec<(u64, u64, u64)> {
            let a = v[name].as_array().unwrap();
            assert_eq!(a.len() % 3, 0);
            a.chunks(3).map(|t| (t[0].as_u64().unwrap(), t[1].as_u64().unwrap(), t[2].as_u64().unwrap())).collect()
        };
        let (rock, front) = (triples("rock"), triples("front"));
        assert_eq!(rock.len() + front.len(), known.places[0].standable as usize);
        let code = |s: &place::Spot| {
            let light = match s.light {
                Level::TooLittle => 0,
                Level::Ok => 1,
                Level::TooMuch => 2,
            };
            light + 4 * u64::from(s.flow == Level::Ok) + 8 * u64::from(s.over_rock)
        };
        let want = |layer| {
            known.spots[0]
                .iter()
                .filter(|s| s.layer == layer)
                .map(|s| (s.x as u64, s.y as u64, code(s)))
                .collect::<Vec<_>>()
        };
        assert_eq!(rock, want(Layer::Rock));
        assert_eq!(front, want(Layer::Front));
        assert!(front.iter().any(|t| t.2 & 8 != 0), "some front places lie over rock");
    }

    #[test]
    fn fit_uses_the_kept_speeds() {
        let w = coral_tank();
        let mut known = Known::of(&w);
        for f in known.speeds.iter_mut() {
            f.speed.iter_mut().for_each(|v| *v = 9.0);
        }
        let s = known.spots[1][0];
        let q = Question::Fit { name: "pulsing_xenia".into(), layer: s.layer, x: s.x as usize, y: s.y as usize };
        let v = answer_known(&w, &known, &q).unwrap();
        assert_eq!(v["flow_m_s"], 9.0);
    }

    #[test]
    fn the_fit_names_why_a_frag_cannot_stand() {
        let w = coral_tank();
        let known = Known::of(&w);
        let fit = |layer, x, y| answer_known(&w, &known, &Question::Fit { name: "pulsing_xenia".into(), layer, x, y });
        // a place with nothing to stand on near it
        let (x, y) = nowhere_near(&w, 1, Layer::Rock);
        let v = fit(Layer::Rock, x, y).unwrap();
        assert_eq!(v["can_place"], false);
        let why = w.corals.can_place_shop([&w.grid, &w.front], 1, Layer::Rock, x, y, &w.params).unwrap_err();
        assert_eq!(v["reason"], why);
        for key in ["par_noon", "par_min", "par_stress", "flow_m_s", "flow_min", "flow_grow"] {
            assert!(v.get(key).is_some(), "{key}");
        }
        // where a frag can stand
        let (x, y) = crate::test_world::shop_site(&w, 1, Layer::Rock);
        let v = fit(Layer::Rock, x, y).unwrap();
        assert_eq!((v["can_place"].as_bool(), v["reason"].is_null()), (Some(true), true));
        assert!(v["par_noon"].as_f64().unwrap() > 0.0);
        assert!(["too little", "ok", "too much"].contains(&v["light"].as_str().unwrap()));
        assert!(matches!(fit(Layer::Front, 100_000, 3), Err(InspectError::NotFound(_))));
    }

    /// A fine cell of `layer` with no place for a shop frag of `species` within `SNAP_CELLS`:
    /// near the surface, where the water is open.
    fn nowhere_near(w: &World, species: usize, layer: Layer) -> (usize, usize) {
        let occ = &w.corals.occ[layer as usize];
        (0..occ.w)
            .map(|x| (x, 1))
            .find(|&(x, y)| {
                frag::nearest_place(&w.corals, [&w.grid, &w.front], species, layer, x, y, SNAP_CELLS, &w.params)
                    .is_none()
            })
            .expect("open water below the surface")
    }

    #[test]
    fn the_fit_answers_with_the_snapped_place_and_the_frags_cells() {
        let w = coral_tank();
        let known = Known::of(&w);
        for (species, name) in [(1, "pulsing_xenia"), (0, "pocillopora_damicornis")] {
            let (sx, sy) = crate::test_world::shop_site(&w, species, Layer::Rock);
            // asked a little above a place where a frag can stand: in the water
            let (ax, ay) = (sx, sy.saturating_sub(4));
            let v = answer_known(&w, &known, &Question::Fit { name: name.into(), layer: Layer::Rock, x: ax, y: ay })
                .unwrap();
            let (px, py) = frag::nearest_place(
                &w.corals,
                [&w.grid, &w.front],
                species,
                Layer::Rock,
                ax,
                ay,
                SNAP_CELLS,
                &w.params,
            )
            .expect("a place within reach");
            assert!(px.abs_diff(ax) <= SNAP_CELLS && py.abs_diff(ay) <= SNAP_CELLS);
            assert_eq!(v["snapped"], json!({ "layer": "rock", "x": px, "y": py }), "{name}");
            // the frag's cells there, as the tank would set them
            let shape =
                Corals::shape_of(&w.fine(Layer::Rock), None, &w.corals.species[species], px, py, Frag::Shop).unwrap();
            let cells: Vec<(usize, usize)> = v["cells"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| (c[0].as_u64().unwrap() as usize, c[1].as_u64().unwrap() as usize))
                .collect();
            assert_eq!(cells, shape.cells);
            assert_eq!(v["stalks"].as_array().unwrap().len(), shape.stalks.len());
            assert_eq!(v["tips"].as_array().unwrap().len(), shape.tips.len());
            if species == 1 {
                assert!(!shape.stalks.is_empty() && shape.tips.is_empty());
                let st = &shape.stalks[0];
                let steps = &v["stalks"][0]["steps"];
                assert_eq!(steps.as_array().unwrap().len(), st.steps.len());
                assert_eq!(
                    (steps[0][0].as_u64(), steps[0][1].as_u64()),
                    (Some(st.steps[0].x as u64), Some(st.steps[0].y as u64))
                );
                assert!((v["stalks"][0]["angle"].as_f64().unwrap() - st.angle as f64).abs() < 1e-6);
            } else {
                assert!(!shape.tips.is_empty() && shape.stalks.is_empty());
                let t = &shape.tips[0];
                assert_eq!(
                    v["tips"][0],
                    json!({ "x": t.x.round() as u16, "y": t.y.round() as u16, "dir": tip_dir(t.angle) })
                );
            }
            // the verdict is the snapped place's
            let f = place::fit(&w, &known.noon, &w.speeds(), &known.needs[species], species, Layer::Rock, px, py);
            assert_eq!((v["can_place"].as_bool(), v["reason"].is_null()), (Some(true), true));
            assert_eq!(v["par_noon"], json!(f.par_noon));
            assert_eq!(v["flow_m_s"], json!(f.flow_m_s));
        }
        // asked where a frag can stand, the place is its own snap
        let (sx, sy) = crate::test_world::shop_site(&w, 1, Layer::Rock);
        let v =
            answer_known(&w, &known, &Question::Fit { name: "pulsing_xenia".into(), layer: Layer::Rock, x: sx, y: sy })
                .unwrap();
        assert_eq!(v["snapped"], json!({ "layer": "rock", "x": sx, "y": sy }));
    }

    /// The middle of the rock's face as seen from the front: a rock layer cell with rock all
    /// round it for two cells, the front layer open water there; its middle fine cell.
    fn middle_of_the_rock_face(w: &World) -> (usize, usize) {
        let fine = reef_core::config::FINE;
        let rock = |x: usize, y: usize| w.grid.kind(x, y) == CellKind::Rock;
        (2..w.grid.h - 2)
            .flat_map(|y| (2..w.grid.w - 2).map(move |x| (x, y)))
            .find(|&(x, y)| {
                (y - 2..=y + 2).all(|cy| (x - 2..=x + 2).all(|cx| rock(cx, cy)))
                    && (y - 2..=y + 2).all(|cy| (x - 2..=x + 2).all(|cx| w.front.kind(cx, cy) == CellKind::Water))
            })
            .map(|(x, y)| (x * fine + fine / 2, y * fine + fine / 2))
            .expect("the small tank's rock has a face with open water in front of it")
    }

    #[test]
    fn a_frag_asked_for_in_front_of_the_middle_of_the_rock_snaps_there_and_can_be_placed() {
        let fine = reef_core::config::FINE;
        for (species, name) in [(1, "pulsing_xenia"), (0, "pocillopora_damicornis")] {
            let mut w = coral_tank();
            let known = Known::of(&w);
            let (x, y) = middle_of_the_rock_face(&w);
            let v = answer_known(&w, &known, &Question::Fit { name: name.into(), layer: Layer::Front, x, y }).unwrap();
            let snapped = &v["snapped"];
            assert_eq!(snapped["layer"], "front", "{name}: {v}");
            let (sx, sy) = (snapped["x"].as_u64().unwrap() as usize, snapped["y"].as_u64().unwrap() as usize);
            assert!(sx.abs_diff(x) <= SNAP_CELLS && sy.abs_diff(y) <= SNAP_CELLS, "{name}");
            assert_eq!(
                w.grid.kind(sx / fine, sy / fine),
                CellKind::Rock,
                "{name}: the snapped place is in front of rock"
            );
            assert_eq!(v["can_place"], true, "{name}");
            assert!(!v["cells"].as_array().unwrap().is_empty(), "{name}");
            let before = w.corals.colonies.len();
            w.apply(reef_core::Command::AddCoral {
                species: name.into(),
                form: w.corals.species[species].forms[0].name.clone(),
                brain: reef_core::equipment::BrainChoice::Naive,
                layer: Layer::Front,
                x: sx,
                y: sy,
            })
            .unwrap();
            assert_eq!(w.corals.colonies.len(), before + 1, "{name}");
            assert_eq!(w.corals.colonies[before].layer, Layer::Front, "{name}");
        }
    }

    #[test]
    fn the_fit_of_a_place_with_nothing_near_has_no_snap() {
        let w = coral_tank();
        let known = Known::of(&w);
        let (x, y) = nowhere_near(&w, 1, Layer::Front);
        let v = answer_known(&w, &known, &Question::Fit { name: "pulsing_xenia".into(), layer: Layer::Front, x, y })
            .unwrap();
        assert_eq!(v["snapped"], Value::Null);
        assert_eq!((v["cells"].clone(), v["stalks"].clone(), v["tips"].clone()), (json!([]), json!([]), json!([])));
        assert_eq!(v["can_place"], false);
        let why = w.corals.can_place_shop([&w.grid, &w.front], 1, Layer::Front, x, y, &w.params).unwrap_err();
        assert_eq!(v["reason"], why);
    }

    #[test]
    fn a_known_of_fewer_species_is_an_internal_error() {
        let w = coral_tank();
        let mut known = Known::of(&w);
        known.needs.truncate(1);
        known.places.truncate(1);
        for q in [
            Question::Species { name: "pulsing_xenia".into() },
            Question::Fit { name: "pulsing_xenia".into(), layer: Layer::Rock, x: 3, y: 3 },
        ] {
            let r = answer_known(&w, &known, &q);
            assert!(matches!(r, Err(InspectError::Internal(_))), "{r:?}");
        }
        assert!(answer_known(&w, &known, &Question::Species { name: "pocillopora_damicornis".into() }).is_ok());
    }

    #[test]
    fn an_unknown_species_is_not_found() {
        let w = coral_tank();
        for q in [
            Question::Species { name: "a_stranger".into() },
            Question::Fit { name: "a_stranger".into(), layer: Layer::Rock, x: 3, y: 3 },
        ] {
            let r = answer(&w, &q, false);
            assert!(matches!(r, Err(InspectError::NotFound(_))), "{r:?}");
            assert_eq!(species_known(&w, &q), r.map(|_| ()));
        }
        assert_eq!(species_known(&w, &Question::Species { name: "pulsing_xenia".into() }), Ok(()));
    }

    #[test]
    fn a_front_layer_patch_is_answered() {
        let w = coral_tank();
        let (layer, x, y) = a_patch_of(&w, 2);
        assert_eq!(layer, Layer::Front);
        let v = answer(&w, &Question::Patch { layer, x, y }, false).unwrap();
        assert_eq!(v["layer"], "front");
        assert_eq!(v["colony"], w.corals.colonies[2].id);
        assert_eq!(v["inputs"].as_array().unwrap().len(), INPUT_NAMES.len());
        // the same place in the rock layer holds no colony of the front layer
        let r = answer(&w, &Question::Patch { layer: Layer::Rock, x, y }, false);
        assert!(r.is_err() || r.unwrap()["colony"] != w.corals.colonies[2].id);
    }

    #[test]
    fn a_cell_without_tissue_still_reports_its_light() {
        let mut w = coral_tank();
        let (layer, x, y) = a_patch_of(&w, 0);
        let cell = w.corals.colonies[0].cells.iter_mut().find(|c| (c.x as usize, c.y as usize) == (x, y)).unwrap();
        cell.host_c = 0.0;
        cell.sym_c = 0.0;
        let v = answer(&w, &Question::Patch { layer, x, y }, false).unwrap();
        assert!(v["inputs"].as_array().unwrap().is_empty());
        assert!(v["outputs"].as_array().unwrap().is_empty());
        for key in ["host_c_m2", "sym_c_m2", "stress", "touch", "light_mean"] {
            assert_eq!(v[key].as_f64().unwrap(), 0.0, "{key}");
        }
        assert_eq!(v["light"].as_array().unwrap().len(), N_BANDS);
        assert_eq!(
            v["light"],
            json!(
                w.face_light(0)
                    [w.corals.colonies[0].cells.iter().position(|c| (c.x as usize, c.y as usize) == (x, y)).unwrap()]
                .iter()
                .map(|v| *v as f64)
                .collect::<Vec<_>>()
            )
        );
    }

    /// Prints how long one colony answer and one patch answer take for a colony made big by
    /// copying its cells along the layer (not a valid colony, only a size for timing).
    #[test]
    #[ignore = "timing only"]
    fn timing_of_the_coral_answers() {
        let mut w = coral_tank();
        let (layer, x, y) = a_patch_of(&w, 0);
        let c = &mut w.corals.colonies[0];
        let base = c.cells.clone();
        let width = w.corals.occ[layer as usize].w;
        for dx in 1..width / 14 {
            for cell in &base {
                let mut cell = cell.clone();
                cell.x = (cell.x as usize + dx * 14).min(width - 1) as u16;
                w.corals.colonies[0].cells.push(cell);
            }
        }
        let id = w.corals.colonies[0].id;
        let n = w.corals.colonies[0].cells.len();
        let t = std::time::Instant::now();
        answer(&w, &Question::Colony { id }, false).unwrap();
        let colony_ms = t.elapsed().as_secs_f64() * 1e3;
        let t = std::time::Instant::now();
        answer(&w, &Question::Patch { layer, x, y }, false).unwrap();
        println!("TIMING cells {n}: colony {colony_ms:.1} ms, patch {:.1} ms", t.elapsed().as_secs_f64() * 1e3);
    }

    #[test]
    fn a_cell_answers_its_hidden_copepods() {
        let w = crate::test_world::small(3, 0);
        let g = &w.grid;
        // Tisbe's pool; other species may share its slot (the amphipods do), and are not copepods
        let tisbe = w.animals.defs.iter().position(|d| d.name == "tisbe").unwrap() as u16;
        let p = w.animals.pools.iter().find(|p| p.species == tisbe && p.heads() > 0.0 && (p.slot as usize) < g.n_slots()).unwrap();
        assert!(w.animals.pools.iter().any(|q| q.slot == p.slot && q.species != tisbe), "the slot is shared");
        let (x, y) = (0..g.w * g.h).map(|i| (i % g.w, i / g.w)).find(|&(x, y)| g.slot(x, y) == Some(p.slot as usize)).unwrap();
        let v = answer(&w, &Question::Cell { x, y }, false).unwrap();
        // the pool of the cell's own slot: under "back" when the cell has a drawn face
        let at = if g.face_of(p.slot as usize).is_some() { &v["back"]["copepods"] } else { &v["copepods"] };
        assert_eq!(at["young"].as_f64().unwrap(), p.young.n, "{v}");
        assert_eq!(at["adult"].as_f64().unwrap(), p.adult.n);
        assert_eq!(at["c"].as_f64().unwrap(), p.carbon());
        // a water cell has none
        let water = answer(&w, &Question::Cell { x: 5, y: 0 }, false).unwrap();
        assert!(water.get("copepods").is_none());
    }

    #[test]
    fn advice_answers_feeding_and_water() {
        let w = crate::test_world::small(3, 0);
        let v = answer(&w, &Question::Advice, false).unwrap();
        assert_eq!(v["feeding"]["groups"][0]["group"], "corals", "{v}");
        assert_eq!(v["feeding"]["groups"][0]["count"], 0);
        // no corals: the copepods and amphipods the live rock brought are what ask for food
        assert_eq!(v["feeding"]["groups"][1]["group"], "tisbe");
        assert_eq!(v["feeding"]["groups"][1]["count"], w.animals.heads_of(0).round() as usize, "real copepods, hidden ones too");
        assert_eq!(v["feeding"]["groups"][3]["group"], "elasmopus");
        let g = |k: usize| v["feeding"]["groups"][k]["suggested_g_day"].as_f64().unwrap();
        let cap = v["feeding"]["cap_g_day"].as_f64().unwrap();
        assert_eq!(v["feeding"]["suggested_g_day"].as_f64().unwrap(), (g(1) + g(2) + g(3)).min(cap));
        assert!(v["feeding"]["cap_g_day"].as_f64().unwrap() > 0.0);
        assert_eq!(v["water"]["readings"].as_array().unwrap().len(), 4);
        assert_eq!(v["water"]["readings"][0]["field"], "No3");
        assert_eq!(v["water"]["due"], false);
        assert!(v["water"]["suggested_fraction"].is_null());
        assert_eq!(v["step"], w.step);
    }

    #[test]
    fn advice_names_its_trend_window_and_no_next_change_during_a_fast_forward() {
        let mut w = crate::test_world::small(3, 0);
        w.equip.changer = reef_core::equipment::WaterChanger { every_days: 7.0, fraction: 0.1 };
        let v = answer(&w, &Question::Advice, false).unwrap();
        assert_eq!(v["water"]["trend_days"], crate::serve::advice::AdviceParams::builtin().trend_days);
        assert!(v["water"]["next_change_step"].is_u64());
        // the changer then is the run's, not the keeper's
        let v = answer(&w, &Question::Advice, true).unwrap();
        assert!(v["water"]["next_change_step"].is_null(), "{v}");
    }

    #[test]
    fn advice_is_due_when_nitrate_is_over() {
        let mut w = crate::test_world::small(3, 0);
        let limit = crate::serve::advice::AdviceParams::builtin().no3_limit;
        let f = reef_core::fields::Field::No3 as usize;
        w.pool[f] *= 2.0 * limit / w.conc_pool()[f];
        let v = answer(&w, &Question::Advice, false).unwrap();
        assert_eq!(v["water"]["due"], true);
        assert_eq!(v["water"]["suggested_fraction"], 0.25);
        assert_eq!(v["water"]["readings"][0]["over"], true);
    }

    #[test]
    fn a_cell_reads_the_current_in_three_layers() {
        use reef_core::current::{BACK_SLABS, FRONT_SLABS, ROCK_SLABS};
        let w = world(7);
        let mean = |slabs: std::ops::Range<usize>, x: usize, y: usize| {
            let n = slabs.len() as f64;
            let mut m = [0.0f64; 3];
            for s in slabs {
                let v = w.current.at(s, x, y);
                (0..3).for_each(|k| m[k] += v[k] as f64 / n);
            }
            m
        };
        let close = |got: &Value, want: [f64; 3]| {
            let got: Vec<f64> = got.as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
            (0..3).all(|k| (got[k] - want[k]).abs() < 1e-6)
        };
        // a water cell of the slice: all three layers move
        let (x, y) = (w.grid.w / 2, 5);
        let water = answer(&w, &Question::Cell { x, y }, false).unwrap();
        for (name, slabs) in [("front", FRONT_SLABS), ("rock", ROCK_SLABS), ("back", BACK_SLABS)] {
            assert!(close(&water["current"][name], mean(slabs, x, y)), "{name}: {}", water["current"]);
        }
        // a rock cell: no current in the rock layer, the water before and behind it moves
        let (rx, ry) = first_cell(&w, CellKind::Rock, 0);
        let rock = answer(&w, &Question::Cell { x: rx, y: ry }, false).unwrap();
        assert!(rock["current"]["rock"].is_null(), "{}", rock["current"]);
        assert!(close(&rock["current"]["back"], mean(BACK_SLABS, rx, ry)));
        // the front layer's sand
        let fy = (0..w.front.h).find(|&y| w.front.kind(x, y) != CellKind::Water).unwrap();
        let sand = answer(&w, &Question::Cell { x, y: fy }, false).unwrap();
        assert!(sand["current"]["front"].is_null(), "{}", sand["current"]);
    }

    #[test]
    fn species_list_includes_corals_and_sold_animals() {
        let w = crate::test_world::small(3, 0);
        let list = answer(&w, &Question::SpeciesList, false).unwrap();
        let arr = list.as_array().unwrap();
        let poc = arr.iter().find(|s| s["name"] == "pocillopora_damicornis").unwrap();
        assert_eq!(poc["kind"], "coral");
        let tro = arr.iter().find(|s| s["name"] == "trochus").expect("trochus in species list");
        assert_eq!(tro["kind"], "animal");
        assert!(tro["represents"].as_u64().unwrap() >= 1);
        assert!(arr.iter().all(|s| s["name"] != "tisbe"), "unsold tisbe not listed");
    }

    #[test]
    fn every_animal_in_the_shop_has_a_picture() {
        let w = crate::test_world::small(3, 0);
        let list = answer(&w, &Question::SpeciesList, false).unwrap();
        for s in list.as_array().unwrap().iter().filter(|s| s["kind"] == "animal") {
            // the name the page asks for (client/js/shop.js cardsOf)
            let file = format!("{}/client/shop/{}_portrait.png", env!("CARGO_MANIFEST_DIR"), s["name"].as_str().unwrap());
            assert!(std::path::Path::new(&file).is_file(), "{file}");
        }
    }

    #[test]
    fn the_shop_sells_the_crab() {
        let w = crate::test_world::small(3, 0);
        let v = answer(&w, &Question::Species { name: "crab".into() }, false).unwrap();
        assert_eq!((v["kind"].as_str(), v["walks_glass"].as_bool()), (Some("animal"), Some(false)));
        let eats: Vec<&str> = v["needs"]["feeds_on"].as_array().unwrap().iter().filter_map(|s| s.as_str()).collect();
        assert!(eats.contains(&"small animals") && eats.contains(&"coral polyps"), "{eats:?}");
    }

    #[test]
    fn a_gramma_answers_what_it_does_and_expects() {
        let mut w = crate::test_world::small(3, 0);
        let card = answer(&w, &Question::Species { name: "gramma".into() }, false).unwrap();
        assert_eq!((card["swims"].as_bool(), card["walks_glass"].as_bool()), (Some(true), Some(false)));
        assert!(card["suggested"].as_u64().unwrap() <= 1, "one a tank");
        let hole = reef_core::animal::gramma::holes(&w)[0].0;
        let id = reef_core::animal::gramma::add(&mut w, hole).unwrap() as u32;
        w.animals.foragers.last_mut().unwrap().fish.as_mut().unwrap().memory.see(0, 10.0, 1.0, 600.0);
        let v = answer(&w, &Question::Animal { id }, false).unwrap()["fish"].clone();
        assert_eq!((v["doing"].as_str(), v["hidden"].as_bool(), v["startled"].as_bool()), (Some("hide"), Some(true), Some(false)));
        assert!((v["length_mm"].as_f64().unwrap() - 50.0).abs() < 1.0 && v["gut"].as_f64() == Some(0.0));
        assert_eq!((v["trust"].as_f64(), v["shy"].as_f64()), (Some(0.0), Some(1.0)), "a new fish knows nobody");
        assert!(v["rival"].is_null() && v["rivals"] == json!([]));
        let other = reef_core::animal::gramma::add(&mut w, hole).unwrap();
        w.animals.foragers.last_mut().unwrap().a.c *= 0.5;
        let c = w.animals.foragers.iter_mut().find(|f| f.a.id as u32 == id).unwrap().fish.as_mut().unwrap();
        (c.contest.with, c.contest.stance) = (Some(other), reef_core::animal::contest::Stance::GiveWay);
        c.contest.known = vec![(other, 0.1), (999, 0.3)];
        let fight = answer(&w, &Question::Animal { id }, false).unwrap()["fish"].clone();
        assert_eq!(fight["rival"], json!({ "id": other, "does": "giveway" }));
        let known = fight["rivals"].as_array().unwrap();
        assert!(known.len() == 1 && known[0]["id"] == other && known[0]["odds"].as_f64() == Some(1.0), "{known:?}");
        let map = v["expects"].as_array().unwrap();
        assert!(map.iter().all(|c| c.as_array().unwrap().len() == 24));
        assert!(map[0][10].as_f64().unwrap() > 0.1 && map[0][20].as_f64().unwrap() < 1e-3);
    }

    #[test]
    fn the_shop_says_a_slug_needs_anemones_and_a_slug_answers_what_it_does() {
        let sheet = |w: &World| answer(w, &Question::Species { name: "berghia".into() }, false).unwrap();
        let food = |v: &Value| v["checks"].as_array().unwrap().iter().find(|c| c["need"] == "anemones").unwrap().clone();
        let none = sheet(&crate::test_world::small(3, 0));
        assert_eq!((food(&none)["met"].as_bool(), none["needs"]["feeds_on"][0].as_str()), (Some(false), Some("glass anemones")));
        let mut w = crate::test_world::with_polyp(3);
        assert_eq!((food(&sheet(&w))["met"].as_bool(), food(&sheet(&w))["value"].as_u64()), (Some(true), Some(1)));
        let id = reef_core::animal::berghia::add(&mut w, Layer3::Rock, false, 10, 20).unwrap() as u32;
        w.animals.foragers.last_mut().unwrap().slug.as_mut().unwrap().memory.met(2, 0.01, 2.0);
        let v = answer(&w, &Question::Animal { id }, false).unwrap()["slug"].clone();
        assert_eq!((v["doing"].as_str(), v["can_lay"].as_bool(), v["length_mm"].as_f64().unwrap().round()), (Some("rest"), Some(false), 12.0));
        assert!(v["expects"][2]["hurt"].as_f64().unwrap() > 0.3 && v["expects"][0]["known"].as_f64() == Some(0.0));
    }

    #[test]
    fn the_shop_sells_no_aiptasia() {
        let w = crate::test_world::with_polyp(3);
        assert!(w.animals.defs.iter().any(|d| d.name == "aiptasia"), "the tank knows the animal");
        assert!(w.corals.species.iter().any(|s| s.name == "exaiptasia_diaphana"), "and its tissue");
        let list = answer(&w, &Question::SpeciesList, false).unwrap();
        let names: Vec<&str> = list.as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap()).collect();
        assert!(names.contains(&"pocillopora_damicornis") && names.contains(&"trochus"));
        assert!(!names.contains(&"aiptasia") && !names.contains(&"exaiptasia_diaphana"), "{names:?}");
        // and no sheet of either is a sold one
        assert!(sold_animal_index(&w, "aiptasia").is_none());
    }

    #[test]
    fn a_polyp_is_inspected_by_its_id() {
        let mut w = crate::test_world::with_polyp(3);
        let id = w.animals.polyps[0].id;
        let (tissue, symbionts, reserve) = {
            let c = &w.corals.colonies[0];
            (c.tissue_c(), c.cells.iter().map(|k| k.sym_c).sum::<f64>(), c.reserve_c)
        };
        w.animals.polyps[0].age_s = 3.0 * 86_400.0;
        for cell in &mut w.corals.colonies[0].cells {
            cell.ext = 0.5;
            cell.stress = 0.25;
        }
        let v = answer(&w, &Question::Animal { id: id as u32 }, false).unwrap();
        assert_eq!((v["kind"].as_str(), v["species"].as_str(), v["stage"].as_str()), (Some("polyp"), Some("aiptasia"), Some("adult")));
        assert!((v["tissue"].as_f64().unwrap() - tissue).abs() < 1e-12 * tissue);
        assert_eq!(v["symbionts"].as_f64(), Some(symbionts));
        assert_eq!(v["reserve"].as_f64(), Some(reserve));
        assert_eq!((v["extension"].as_f64(), v["stress"].as_f64(), v["age"].as_f64()), (Some(0.5), Some(0.25), Some(3.0)));
        assert!(matches!(answer(&w, &Question::Animal { id: u32::MAX }, false), Err(InspectError::NotFound(_))));
    }

    #[test]
    fn a_polyps_colony_and_cells_answer_the_polyp_not_a_coral() {
        let w = crate::test_world::with_polyp(3);
        let p = &w.animals.polyps[0];
        let c = w.corals.colonies.iter().find(|c| c.id == p.colony).unwrap();
        assert!(w.corals.is_anemone(c));
        // the colony asked by its id: the polyp's entry
        let v = answer(&w, &Question::Colony { id: c.id }, false).unwrap();
        assert_eq!((v["kind"].as_str(), v["id"].as_u64()), (Some("polyp"), Some(u64::from(p.id as u32))));
        // a cell of its body (the foot and the crown alike): the polyp's entry
        for cell in [&c.cells[0], c.cells.last().unwrap()] {
            let v = answer(&w, &Question::Patch { layer: c.layer, x: cell.x as usize, y: cell.y as usize }, false).unwrap();
            assert_eq!(v["kind"], "polyp", "{v}");
        }
        // the corals' layers leave it out
        for name in ["reserve", "stress"] {
            let v = answer(&w, &Question::Layer { name: name.into() }, false).unwrap();
            let ids: Vec<u64> = v["colonies"].as_array().unwrap().iter().map(|r| r[0].as_u64().unwrap()).collect();
            let corals = w.corals.colonies.iter().filter(|k| k.alive && !w.corals.is_anemone(k)).count();
            assert!(!ids.contains(&u64::from(c.id)) && ids.len() == corals, "{name}: {ids:?}");
        }
        // the animals layer counts it at its foot, as one of its species
        let v = answer(&w, &Question::Layer { name: "animals".into() }, false).unwrap();
        let sp = usize::from(p.species);
        assert_eq!(v["species"][sp]["name"], "aiptasia");
        let g = &w.grid;
        let at = (p.foot.1 as usize / FINE) * g.w + p.foot.0 as usize / FINE;
        assert_eq!(v["species"][sp]["heads"][at].as_u64(), Some(1));
        let all: u64 = v["species"][sp]["heads"].as_array().unwrap().iter().map(|h| h.as_u64().unwrap()).sum();
        assert_eq!(all, 1);
    }

    #[test]
    fn a_fish_needs_a_feeder_that_feeds_enough() {
        let mut w = crate::test_world::small(3, 0);
        let mut food = |grams: f64, times_s: Vec<u32>| {
            w.equip.feeder = reef_core::equipment::Feeder { grams, times_s };
            let v = answer(&w, &Question::Species { name: "gramma".into() }, false).unwrap();
            v["checks"].as_array().unwrap().iter().find(|c| c["need"] == "food").unwrap()["met"] == true
        };
        assert!(!food(0.05, vec![]) && !food(0.001, vec![36_000]));
        assert!(food(0.025, vec![36_000, 57_600]));
    }

    #[test]
    fn animal_species_sheet_checks_thresholds_accurately() {
        let mut w = crate::test_world::small(3, 0);
        w.animals.foragers.clear();
        // Give one rock slot rich grazeable film above graze_refuge so food is met
        let vol = w.volumes();
        let slot = (0..w.grid.n_slots()).find(|&s| vol.crowd_m3[s] > 0.0).unwrap();
        if let Some(st) = w.reg.strains.iter_mut().find(|s| s.has(Ability::Photo)) {
            st.pore_c[slot] = 10.0 * w.params.microbe.graze_refuge * vol.crowd_m3[slot];
        }
        let v = answer(&w, &Question::Species { name: "trochus".into() }, false).unwrap();
        assert_eq!(v["kind"], "animal");
        assert!(!v["sheet"]["summary"].as_str().unwrap_or("").is_empty());
        let check = |v: &Value, name: &str| {
            v["checks"].as_array().unwrap().iter().find(|c| c["need"] == name).unwrap().clone()
        };
        assert_eq!(check(&v, "temperature")["met"], true);
        assert_eq!(check(&v, "oxygen")["met"], true);
        assert_eq!(check(&v, "ammonia")["met"], true);
        assert_eq!(check(&v, "nitrite")["met"], true);
        assert_eq!(check(&v, "food")["met"], true);
        assert_eq!(check(&v, "stocking")["met"], true);

        // Elevated TAN above advice limit (0.0118) fails ammonia check even though below tan_tol (1.2)
        let f_tan = Field::Tan as usize;
        w.pool[f_tan] = 0.02 * vol.pool_m3;
        // Low O2 (0.09 < 2 * o2_min = 0.12) fails oxygen check
        let f_o2 = Field::O2 as usize;
        w.pool[f_o2] = 0.09 * vol.pool_m3;
        let bad = answer(&w, &Question::Species { name: "trochus".into() }, false).unwrap();
        assert_eq!(check(&bad, "ammonia")["met"], false);
        assert_eq!(check(&bad, "oxygen")["met"], false);
    }

    #[test]
    fn species_fit_and_places_reject_animal_species_cleanly() {
        let w = crate::test_world::small(3, 0);
        let fit = answer(&w, &Question::Fit { name: "trochus".into(), layer: Layer::Rock, x: 0, y: 0 }, false);
        assert!(matches!(fit, Err(InspectError::BadRequest(_))), "{fit:?}");
        let places = answer(&w, &Question::Places { name: "trochus".into() }, false);
        assert!(matches!(places, Err(InspectError::BadRequest(_))), "{places:?}");
    }
}
