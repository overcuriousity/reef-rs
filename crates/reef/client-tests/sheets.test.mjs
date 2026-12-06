// The coral under a click (corals.js: cellAt) and the species sheet's rows and fit (sheets.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { cellAt, parseShapes } from "../client/js/corals.js";
import { fitPlace, fitText, sheetRows } from "../client/js/sheets.js";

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
  assert.match(rows[2].value, /at most 30 °C/);
  assert.match(rows[2].note, /25/);
  assert.match(rows[3].note, /0\.8/);
  assert.match(rows[4].value, /particles and drifting microbes/);
  assert.match(rows[1].note, /met at 0 of 6354 places/);
  assert.match(rows[1].value, /at least 0\.12 m\/s/);
});

test("a_soft_coral_has_no_saturation_row", () => {
  const rows = sheetRows(soft());
  assert.deepEqual(rows.map((r) => r.label), ["light", "current", "temperature", "food"]);
  assert.ok(sheetRows(stony()).some((r) => r.label === "saturation"));
});

test("the_light_row_states_its_conditions", () => {
  const light = sheetRows(stony())[0];
  assert.equal(light.value, "at least 104 µmol; stress above 314 (a fully extended patch in even light at 0.18 m/s)");
  assert.match(light.note, /^met at 6137 of 6354 places/);
  // the brightest place's light, as the server's value says
  assert.match(light.note, /310 µmol/);
  // where no light is too much, it says so
  const a = stony();
  a.needs.par_stress = null;
  assert.match(sheetRows(a)[0].value, /no light is too much/);
  // without the conditions of the stress light, no empty brackets
  delete a.stress_light_conditions;
  assert.doesNotMatch(sheetRows(a)[0].value, /\(|undefined/);
});

test("the_fit_gives_the_servers_reason", () => {
  const reason = "the frag does not fit: fine cell (10, -1) is not open water";
  const no = { can_place: false, reason, par_noon: null, light: "too little", flow_m_s: 0.12, flow: "ok" };
  assert.equal(fitText(no), `A frag cannot stand here: ${reason}.`);
  const yes = { can_place: true, reason: null, par_noon: 240.3, light: "ok", flow_m_s: 0.2149, flow: "ok" };
  assert.equal(fitText(yes), "A frag can stand here. Light at noon 240: ok. Current 0.21 m/s: ok.");
  const dark = { can_place: true, reason: null, par_noon: 12, light: "too little", flow_m_s: 0.05, flow: "too little" };
  assert.equal(fitText(dark), "A frag can stand here. Light at noon 12: too little. Current 0.05 m/s: too little.");
  // a refusal without a reason
  assert.equal(fitText({ ...no, reason: null }), "A frag cannot stand here.");
});

test("a_click_on_the_front_bed_asks_the_front_layer_above_it", () => {
  // 4 x 4 cells, the front bed in the bottom row and in column 3 one row higher
  const front = new Uint8Array(16);
  front.set([2, 2, 2, 2], 12);
  front[11] = 1;
  // a cell is 4 art pixels: a click on the bed under column 1 asks the lowest fine row of the
  // water cell above it, in the front layer
  assert.deepEqual(fitPlace(front, 4, 4, 4, 5, 13), { layer: "front", x: 2, y: 5 });
  // on the bed where it is two cells high, above the higher one
  assert.deepEqual(fitPlace(front, 4, 4, 4, 13, 14), { layer: "front", x: 6, y: 3 });
  // in the water: the rock layer, at the fine cell clicked
  assert.deepEqual(fitPlace(front, 4, 4, 4, 5, 2), { layer: "rock", x: 2, y: 1 });
  // without the front layer's kinds: the rock layer
  assert.deepEqual(fitPlace(null, 4, 4, 4, 5, 13), { layer: "rock", x: 2, y: 6 });
});
