// The coral under a click (corals.js: cellAt) and the species sheet's rows and fit (sheets.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { cellAt, parseShapes } from "../client/js/corals.js";
import { fitRows, livingSections, sheetRows, Sheets } from "../client/js/sheets.js";
import { FakeDocument } from "./fakedom.mjs";

// A shapes picture of the given cells, each [x, y, colony, layer], all patches; no stalks or tips.
function shapesOf(cells) {
  const b = [cells.length & 255, cells.length >> 8, 0, 0];
  for (const [x, y, colony, layer] of cells) b.push(x & 255, x >> 8, y & 255, y >> 8, colony, 0, layer, 1);
  b.push(0, 0, 0, 0);
  return parseShapes(Uint8Array.from(b));
}

// The answer of `api/species/pocillopora_damicornis` on the small test tank, cut to what the rows read.
function stony() {
  return {
    name: "pocillopora_damicornis",
    latin: "Pocillopora damicornis",
    plan: "StonyBranching",
    needs: {
      feeds_on: ["particles", "drifting microbes"],
      flow_min: 0.11787723536599515,
      omega_min: 1.0,
      par_min: 104.47671601468755,
      par_stress: 313.7640992190427,
      temp_max_c: 30.0,
    },
    checks: [
      { met: true, need: "light", places: 6137, value: 310.18457067012787 },
      { met: false, need: "current", places: 0, value: 0.0912 },
      { met: true, need: "temperature", places: null, value: 25.0 },
      { met: false, need: "saturation", places: null, value: 0.8 },
      { met: true, need: "food", places: null, value: 8e-6 },
    ],
    places: { both: 0, lit: 6137, standable: 6354, swept: 0 },
    stress_light_conditions: "a fully extended patch in even light at 0.18 m/s",
  };
}

// The same for xenia: a soft coral has no saturation need and no saturation check.
function soft() {
  const a = stony();
  a.name = "pulsing_xenia";
  a.plan = "SoftStalked";
  a.needs.omega_min = null;
  a.checks = a.checks.filter((c) => c.need !== "saturation");
  return a;
}

test("a_click_finds_the_front_coral_first", () => {
  // a rock colony (index 0) and a front colony (index 1) both at fine cell (10, 20)
  const shapes = shapesOf([[10, 20, 0, 0], [11, 20, 0, 0], [10, 20, 1, 1]]);
  // fine cell (10, 20) covers art pixels 20..21, 40..41
  assert.deepEqual(cellAt(shapes, 21, 41), { layer: 1, x: 10, y: 20, colony: 1 });
  assert.deepEqual(cellAt(shapes, 20, 40), { layer: 1, x: 10, y: 20, colony: 1 });
  // the rock colony where nothing stands in front of it
  assert.deepEqual(cellAt(shapes, 22, 40), { layer: 0, x: 11, y: 20, colony: 0 });
});

test("a_click_on_water_finds_nothing", () => {
  const shapes = shapesOf([[10, 20, 0, 0]]);
  assert.equal(cellAt(shapes, 19, 40), null);
  assert.equal(cellAt(shapes, 20, 42), null);
  assert.equal(cellAt(shapes, -1, -1), null);
  assert.equal(cellAt(null, 20, 40), null);
});

test("the_sheet_says_met_and_not_met", () => {
  const rows = sheetRows(stony());
  assert.deepEqual(rows.map((r) => r.label), ["light", "current", "temperature", "saturation", "food"]);
  assert.deepEqual(rows.map((r) => r.met), [true, false, true, false, true]);
  // a check without a verdict is not known
  const odd = stony();
  odd.checks[2].met = null;
  assert.equal(sheetRows(odd)[2].met, null);
  // the tank's own values are in the notes
  assert.match(rows[2].value, /≤ 30 °C/);
  assert.match(rows[2].note, /25/);
  assert.match(rows[3].note, /0\.8/);
  assert.match(rows[4].value, /particles, drifting microbes/);
  assert.match(rows[1].note, /^places 0\/6354/);
  assert.match(rows[1].value, /≥ 0\.12 m\/s/);
});

test("a_soft_coral_has_no_saturation_row", () => {
  const rows = sheetRows(soft());
  assert.deepEqual(rows.map((r) => r.label), ["light", "current", "temperature", "food"]);
  assert.ok(sheetRows(stony()).some((r) => r.label === "saturation"));
});

test("the_light_row_states_its_conditions", () => {
  const light = sheetRows(stony())[0];
  assert.equal(light.value, "≥ 104 µmol; stress > 314 (a fully extended patch in even light at 0.18 m/s)");
  assert.match(light.note, /^places 6137\/6354/);
  // the brightest place's light, as the server's value says
  assert.match(light.note, /310 µmol/);
  // where no light is too much, it says so
  const a = stony();
  a.needs.par_stress = null;
  assert.match(sheetRows(a)[0].value, /no stress/);
  // without the conditions of the stress light, no empty brackets
  delete a.stress_light_conditions;
  assert.doesNotMatch(sheetRows(a)[0].value, /\(|undefined/);
});

test("the_fit_gives_the_servers_reason", () => {
  const reason = "the frag does not fit: fine cell (10, -1) is not open water";
  const no = { can_place: false, reason, par_noon: null, light: "too little", flow_m_s: 0.12, flow: "ok" };
  assert.deepEqual(fitRows(no), [["Fits", `no (${reason})`]]);
  const yes = { can_place: true, reason: null, par_noon: 240.3, light: "ok", flow_m_s: 0.2149, flow: "ok" };
  assert.deepEqual(fitRows(yes), [["Fits", "yes"], ["Noon light", "240 µmol (ok)"], ["Current", "0.21 m/s (ok)"]]);
  const dark = { can_place: true, reason: null, par_noon: 12, light: "too little", flow_m_s: 0.05, flow: "too little" };
  assert.deepEqual(fitRows(dark), [["Fits", "yes"], ["Noon light", "12 µmol (too little)"], ["Current", "0.05 m/s (too little)"]]);
  // a refusal without a reason
  assert.deepEqual(fitRows({ ...no, reason: null }), [["Fits", "no"]]);
});

test("a_current_it_lives_in_can_be_too_slow_to_grow_in", () => {
  const a = soft();
  Object.assign(a.needs, { flow_min: 0.0247, flow_grow: 0.119 });
  assert.equal(sheetRows(a).find((r) => r.label === "current").value, "≥ 0.02 m/s; grows from 0.12");
  const at = (flow_m_s) => fitRows({ can_place: true, par_noon: 240, light: "ok", flow_m_s, flow: "ok", flow_grow: 0.119 })[2][1];
  assert.equal(at(0.05), "0.05 m/s (ok, slow growth)");
  assert.equal(at(0.15), "0.15 m/s (ok)");
});

test("living_sections_formats_corals_animals_and_microbes", () => {
  const s = livingSections({
    window_days: 30,
    corals: [{
      name: "pocillopora_damicornis", latin: "Pocillopora damicornis",
      colonies: 2, dead_colonies: 0, adrift: 0, carbon_c: 0.05,
      metabolism: { fixed_c: 0.002, eaten_c: 0.0005, burnt_c: 0.001 },
      reproduction: { spawned: 1, split: 0 },
      wellbeing: { reserve_share: 0.6, stress: 0.02, ext_mean: 0.85 },
      delta_30d: { days: 10, carbon_c: 0.01, carbon_pct: 25, died: 1 },
    }],
    animals: [{
      name: "tisbe", latin: "Tisbe sp.", plan: "Swarm",
      heads: 500, visible_heads: 5, hidden_heads: 495, larvae: 0, carbon_c: 0.001,
      metabolism: { eaten_c: 0.0002, burnt_c: 0.0001 },
      reproduction: { born: 40, brooding: 12 },
      wellbeing: { reserve_share: 0.5, harm: 0.01 },
      delta_30d: { days: 5, heads: 100, heads_pct: 25, born: 200, died: 100 },
    }],
    microbes: [{
      group: "diatoms", label: "Diatoms", strains: 3, carbon_c: 0.1, open_water_share: 0.05,
      delta_30d: { days: 0, carbon_c: 0, carbon_pct: null },
    }],
  });
  assert.equal(s.corals.length, 1);
  assert.match(s.corals[0].rows[4][1], /\+0\.01.*died 1/);
  assert.equal(s.animals.length, 1);
  assert.match(s.animals[0].rows[0][1], /500 \(5 out, 495 hid\)/);
  assert.match(s.animals[0].rows[4][1], /\+100.*\+200 \/ −100/);
  assert.equal(s.microbes[0].rows[2][1], "no history yet");
});

test("sheets_panel_fetches_living_summary_on_open", async () => {
  const doc = new FakeDocument();
  const root = doc.createElement("section");
  const note = doc.createElement("p");
  note.setAttribute("data-s", "note");
  const body = doc.createElement("div");
  body.setAttribute("data-s", "body");
  root.append(note, body);
  let asked = null;
  const api = {
    async get(path) {
      asked = path;
      return { window_days: 30, corals: [], animals: [], microbes: [] };
    },
  };
  const panel = new Sheets(root, api, () => true);
  panel.setOpen(true);
  await new Promise((r) => setTimeout(r, 0));
  assert.equal(asked, "api/living");
  assert.ok(body.children.length > 0);
  panel.setOpen(false);
});

test("a_slugs_sheet_says_how_many_anemones_there_are_and_that_it_starves_without", () => {
  const row = (value) => sheetRows({ kind: "animal", checks: [{ need: "anemones", met: value > 0, value }] })[0];
  assert.deepEqual(row(12), { label: "food", value: "glass anemones only", met: true, note: "tank: 12" });
  assert.match(row(0).note, /none, it would starve/);
  const berghia = { name: "berghia", plan: "Forager", heads: 2, spirals: 3, young: 41 };
  assert.match(JSON.stringify(livingSections({ animals: [berghia] })), /egg spirals 3 · young under 3 mm 41/);
});
