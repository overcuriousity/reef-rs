// Selecting a coral in the tank, removing it and cutting a xenia stalk (inspector.js:
// Selection, pickOf).
import { test } from "node:test";
import assert from "node:assert/strict";

import { readFileSync } from "node:fs";

import { Inspector, Selection, pickOf, currentLines, patchCellUnder } from "../client/js/inspector.js";
import { DEPTH, project } from "../client/js/projection.js";
import { FakeDocument, build, settle } from "./fakedom.mjs";

const HELLO = {
  species: [
    { name: "pocillopora_damicornis", latin: "Pocillopora damicornis", forms: [{ name: "pink" }, { name: "green" }] },
    { name: "pulsing_xenia", latin: "Xenia sp.", forms: [{ name: "cream" }] },
  ],
};
// colonies 0 (id 4, Pocillopora green), 1 (id 7, xenia), 2 (id 9, Pocillopora pink)
const ROWS = [
  { id: 4, species: 0, form: 1 },
  { id: 7, species: 1, form: 0 },
  { id: 9, species: 0, form: 0 },
];
// the shapes' stalks: one of another colony first, then three of colony 1
const STALKS = [{ colony: 5 }, { colony: 1 }, { colony: 1 }, { colony: 1 }];
const KEY = "k".repeat(24);

function selectionOn({ key = KEY } = {}) {
  const doc = new FakeDocument();
  const bar = build(doc, ["div", { id: "selection", hidden: "" },
    ["button", { type: "button", "data-sel": "remove" }, "Remove"],
    ["button", { type: "button", "data-sel": "cut" }, "Cut stalk"],
    ["span", { "data-sel": "note" }]]);
  doc.body.append(bar);
  const api = {
    posts: [],
    cuts: [],
    refuse: null,
    post(path, body, k) {
      this.posts.push({ path, body, key: k });
      return this.refuse ? Promise.reject(this.refuse) : Promise.resolve({ step: 1, saved: false });
    },
    cutStalk(id, stalk, k) {
      this.cuts.push({ id, stalk, key: k });
      return this.refuse ? Promise.reject(this.refuse) : Promise.resolve({ step: 1, saved: false });
    },
  };
  const selected = [];
  let rows = ROWS;
  let stalks = STALKS;
  const sel = new Selection(bar, api, () => key, {
    rowsNow: () => rows,
    helloNow: () => HELLO,
    stalksNow: () => stalks,
    onSelect: (pick) => selected.push(pick ? pick.id : null),
  });
  const part = (name) => bar.querySelector(`[data-sel="${name}"]`);
  return { doc, bar, api, sel, part, selected, setRows: (r) => (rows = r), setStalks: (st) => (stalks = st) };
}

test("a_pick_names_the_colony_its_species_and_its_stalk_among_its_own", () => {
  assert.deepEqual(pickOf({ colony: 2, stalk: null }, ROWS, HELLO, STALKS),
    { id: 9, stalk: null, name: "Pocillopora damicornis, pink", stalks: 0 });
  // the shapes' stalk 3 is colony 1's third
  assert.deepEqual(pickOf({ colony: 1, stalk: 3 }, ROWS, HELLO, STALKS),
    { id: 7, stalk: 2, name: "Xenia sp., cream", stalks: 3 });
  assert.equal(pickOf(null, ROWS, HELLO, STALKS), null);
  assert.equal(pickOf({ colony: 8, stalk: null }, ROWS, HELLO, STALKS), null, "no row, no pick");
});

test("clicking_a_coral_selects_it_and_opens_its_sheet", () => {
  const t = selectionOn();
  assert.ok(t.bar.hidden);
  t.sel.click({ colony: 0, stalk: null });
  assert.ok(!t.bar.hidden, "with the key its bar is shown");
  assert.equal(t.sel.id, 4);
  assert.equal(t.sel.colonyIndex(), 0);
  assert.deepEqual(t.selected, [4], "the sheet is asked for once");
  // the outline follows the colony by its id when the rows change
  t.setRows([ROWS[1], ROWS[0]]);
  assert.equal(t.sel.colonyIndex(), 1);
});

test("clicking_water_closes_the_sheet", () => {
  const t = selectionOn();
  t.sel.click({ colony: 0, stalk: null });
  t.sel.click(null);
  assert.deepEqual(t.selected, [4, null]);
});

test("escape_deselects", () => {
  const t = selectionOn();
  t.sel.click({ colony: 0, stalk: null });
  t.doc.dispatch({ type: "keydown", key: "Escape" });
  assert.equal(t.sel.id, null);
  assert.deepEqual(t.selected, [4, null]);
  // with nothing selected Escape is not a deselection
  t.doc.dispatch({ type: "keydown", key: "Escape" });
  assert.deepEqual(t.selected, [4, null]);
});

test("the_page_has_no_name_button_in_the_bar", () => {
  const html = readFileSync(new URL("../client/index.html", import.meta.url), "utf8");
  assert.ok(!html.includes('data-sel="name"'));
});

test("the_inspector_says_whether_it_shows_a_colony", () => {
  const doc = new FakeDocument();
  const root = build(doc, ["section", { hidden: "" },
    ["button", { "data-i": "close" }], ["h2", { "data-i": "title" }], ["p", { "data-i": "note" }],
    ["div", { "data-i": "body" }]]);
  doc.body.append(root);
  const api = { get: () => new Promise(() => {}) };
  const inspector = new Inspector(root, api, () => null);
  assert.equal(inspector.showsColony(), false);
  inspector.showColony(4);
  assert.equal(inspector.showsColony(), true);
  inspector.showCell(1, 2);
  assert.equal(inspector.showsColony(), false, "a cell's sheet is no colony's");
  inspector.showColony(4);
  inspector.close();
  assert.equal(inspector.showsColony(), false);
});

test("with_the_key_remove_is_offered_and_sends_RemoveCoral_after_confirm", async () => {
  const t = selectionOn();
  t.sel.click({ colony: 2, stalk: null });
  assert.ok(!t.part("remove").hidden);
  assert.ok(t.part("cut").hidden, "a stony coral has no stalk to cut");
  t.part("remove").click();
  await settle();
  assert.deepEqual(t.doc.asked, ["Remove this coral?"]);
  assert.deepEqual(t.api.posts, [{ path: "api/command", body: { RemoveCoral: { id: 9 } }, key: KEY }]);
  assert.ok(t.bar.hidden, "the colony is gone: nothing is selected");
});

test("a_xenia_stalk_offers_cut_and_sends_CutStalk_with_its_index", async () => {
  const t = selectionOn();
  t.sel.click({ colony: 1, stalk: 3 });
  assert.equal(t.sel.stalkShapeIndex(), 3, "maps back to global stalk index in shapes");
  assert.ok(!t.part("cut").hidden);
  assert.ok(!t.part("remove").hidden);
  t.part("cut").click();
  await settle();
  assert.deepEqual(t.doc.asked, ["Cut this stalk?"]);
  assert.deepEqual(t.api.cuts, [{ id: 7, stalk: 2, key: KEY }]);
  assert.equal(t.api.posts.length, 0);
});

test("declining_the_confirmation_sends_nothing", async () => {
  const t = selectionOn();
  t.doc.answer = false;
  t.sel.click({ colony: 1, stalk: 1 });
  t.part("remove").click();
  t.part("cut").click();
  await settle();
  assert.equal(t.doc.asked.length, 2);
  assert.deepEqual([t.api.posts.length, t.api.cuts.length], [0, 0]);
  assert.ok(!t.bar.hidden, "still selected");
});

test("without_the_key_no_bar_is_shown", () => {
  const t = selectionOn({ key: null });
  t.sel.click({ colony: 1, stalk: 1 });
  assert.ok(t.bar.hidden, "the sheet opens; the bar is the key holder's");
  assert.deepEqual(t.selected, [7]);
  assert.ok(t.part("remove").hidden);
  assert.ok(t.part("cut").hidden);
});

test("clicking_water_deselects", () => {
  const t = selectionOn();
  t.sel.click({ colony: 1, stalk: 1 });
  t.sel.click(null);
  assert.ok(t.bar.hidden);
  assert.equal(t.sel.id, null);
  assert.equal(t.sel.colonyIndex(), -1);
});

test("a_colony_gone_from_the_tank_is_no_longer_selected", () => {
  const t = selectionOn();
  t.sel.click({ colony: 2, stalk: null });
  t.setRows(ROWS.slice(0, 2));
  t.sel.frame();
  assert.ok(t.bar.hidden);
  assert.equal(t.sel.id, null);
});

test("a_refusal_is_shown_in_the_bar", async () => {
  const t = selectionOn();
  t.api.refuse = Object.assign(new Error("refused: colony 7 has no stalk 2 (status 422)"),
    { status: 422, text: "refused: colony 7 has no stalk 2" });
  t.sel.click({ colony: 1, stalk: 3 });
  t.part("cut").click();
  await settle();
  assert.equal(t.part("note").textContent, "refused: colony 7 has no stalk 2");
  assert.ok(!t.bar.hidden);
  // a new selection clears it
  t.sel.click({ colony: 0, stalk: null });
  assert.equal(t.part("note").textContent, "");
});

test("a_stalk_is_no_longer_picked_once_its_colony_gained_or_lost_one", () => {
  const t = selectionOn();
  t.sel.click({ colony: 1, stalk: 3 });
  assert.equal(t.sel.pick.stalk, 2);
  assert.ok(!t.part("cut").hidden);
  // the same stalks: the pick stays
  t.sel.frame();
  assert.equal(t.sel.pick.stalk, 2);
  // the colony's first stalk came adrift: index 2 would now be another stalk, or none
  t.setStalks([STALKS[0], STALKS[2], STALKS[3]]);
  t.sel.frame();
  assert.equal(t.sel.id, 7, "the colony stays selected");
  assert.equal(t.sel.pick.stalk, null);
  assert.ok(t.part("cut").hidden);
  t.sel.cut();
  assert.equal(t.api.cuts.length, 0);
});

test("remove_tells_the_page_it_was_accepted_or_refused", async () => {
  const t = selectionOn();
  const told = [];
  t.sel.onAccepted = () => told.push("accepted");
  t.sel.onRefused = (err) => told.push(err.status);
  t.sel.click({ colony: 2, stalk: null });
  t.part("remove").click();
  await settle();
  t.api.refuse = { status: 401, text: "" };
  t.sel.click({ colony: 0, stalk: null });
  t.part("remove").click();
  await settle();
  assert.deepEqual(told, ["accepted", 401]);
});

test("closing_the_sheet_says_whether_it_showed_a_colony", () => {
  const doc = new FakeDocument();
  const root = build(doc, ["section", { hidden: "" },
    ["button", { "data-i": "close" }], ["h2", { "data-i": "title" }], ["p", { "data-i": "note" }],
    ["div", { "data-i": "body" }]]);
  doc.body.append(root);
  const inspector = new Inspector(root, { get: () => new Promise(() => {}) }, () => null);
  const closed = [];
  inspector.onClose = (colony) => closed.push(colony);
  inspector.showColony(4);
  root.querySelector('[data-i="close"]').click();
  inspector.showCell(1, 2);
  doc.dispatch({ type: "keydown", key: "Escape" });
  assert.deepEqual(closed, [true, false]);
  assert.equal(root.hidden, true);
});

test("a_cell_lists_the_current_of_its_three_layers", () => {
  const lines = currentLines({ front: [-0.03, 0, 0.04], rock: null, back: [0.002, -0.001, 0] });
  assert.deepEqual(lines, [
    "front: 0.0500 m/s, to the left, toward the back",
    "rock: rock or sand",
    "back: 0.00224 m/s, to the right, up",
  ]);
  assert.deepEqual(currentLines(undefined), []);
});

test("an_animal_says_what_it_stands_for_and_shows_its_dials", () => {
  const doc = new FakeDocument();
  const root = build(doc, ["section", { hidden: "" },
    ["button", { "data-i": "close" }], ["h2", { "data-i": "title" }], ["p", { "data-i": "note" }],
    ["div", { "data-i": "body" }]]);
  doc.body.append(root);
  const api = { get: () => new Promise(() => {}) };
  const inspector = new Inspector(root, api, () => null);
  inspector.showAnimal(3);
  inspector.renderAnimal({
    id: 3, species: "tisbe", latin: "Tisbe sp.", stage: "adult", layer: "rock", on_surface: true,
    c: 2e-6, reserve_c: 4e-7, reserve_share: 0.33, age_days: 12, since_meal_h: 0.5, brooding: false,
    harm: 0, represents: 10,
    dials: [{ name: "night_light", value: 0.05 }, { name: "breed_reserve", value: 0.41234 }],
  });
  const text = root.querySelector('[data-i="body"]').textContent;
  assert.match(text, /stands for/);
  assert.match(text, /10 animals/);
  assert.match(text, /night_light/);
  assert.match(text, /0\.412/);
});

test("a_forager_can_be_taken_out_with_the_key_and_a_copepod_cannot", async () => {
  const doc = new FakeDocument();
  const root = build(doc, ["section", { hidden: "" },
    ["button", { "data-i": "close" }], ["h2", { "data-i": "title" }], ["p", { "data-i": "note" }],
    ["div", { "data-i": "body" }]]);
  doc.body.append(root);
  const posts = [];
  const api = { get: () => new Promise(() => {}), post: async (path, body, key) => posts.push({ path, body, key }) };
  const inspector = new Inspector(root, api, () => null);
  inspector.keyNow = () => "k".repeat(24);
  const snail = {
    id: 12, species: "trochus", latin: "Rochia nilotica", stage: "adult", layer: "glass", on_surface: true,
    c: 2e-3, reserve_c: 3e-4, reserve_share: 0.5, age_days: 90, since_meal_h: 1, brooding: true, harm: 0,
    represents: 1, sex: "female", brain: { from_stock: 2, learned_change: 0.01, last_signal: 0.3 },
  };
  inspector.showAnimal(12);
  inspector.renderAnimal(snail);
  const text = root.querySelector('[data-i="body"]').textContent;
  assert.match(text, /front glass/);
  assert.match(text, /stock 2/);
  assert.match(text, /since purchase/);
  assert.match(text, /1 animals/);
  assert.match(text, /sexfemale/);
  assert.match(text, /resting after spawningyes/);
  assert.doesNotMatch(text, /carrying eggs/, "a snail spawns into the water, it carries none");
  const out = root.querySelector('[data-i="take-out"]');
  assert.ok(out, "a forager has Take out");
  out.click();
  await settle();
  assert.equal(doc.asked.length, 1);
  assert.deepEqual(posts, [{ path: "api/command", body: { RemoveAnimal: { id: 12 } }, key: "k".repeat(24) }]);
  // a copepod (no brain or sex) has none, and neither has a forager without the key
  inspector.renderAnimal({ ...snail, id: 3, species: "tisbe", sex: undefined, brain: undefined, dials: [] });
  assert.equal(root.querySelector('[data-i="take-out"]'), null);
  inspector.keyNow = () => null;
  inspector.renderAnimal(snail);
  assert.equal(root.querySelector('[data-i="take-out"]'), null);
});

test("the_inspector_says_on_the_rocks_face", () => {
  const doc = new FakeDocument();
  const root = build(doc, ["section", { hidden: "" },
    ["button", { "data-i": "close" }], ["h2", { "data-i": "title" }], ["p", { "data-i": "note" }],
    ["div", { "data-i": "body" }]]);
  doc.body.append(root);
  const inspector = new Inspector(root, { get: () => new Promise(() => {}) }, () => null);
  inspector.showAnimal(3);
  inspector.renderAnimal({
    id: 3, species: "tisbe", latin: "Tisbe sp.", stage: "adult", layer: "face", on_surface: true,
    c: 2e-6, reserve_c: 4e-7, reserve_share: 0.33, age_days: 12, since_meal_h: 0.5, brooding: false,
    harm: 0, represents: 10, dials: [],
  });
  assert.match(root.querySelector('[data-i="body"]').textContent, /on the rock/);
});

test("cell_inspector_shows_pore_back_glass_and_copepods", async () => {
  const doc = new FakeDocument();
  const root = build(doc, ["section", { hidden: "" },
    ["button", { "data-i": "close" }], ["h2", { "data-i": "title" }], ["p", { "data-i": "note" }],
    ["div", { "data-i": "body" }]]);
  doc.body.append(root);
  const api = {
    get: async () => ({
      x: 5, y: 10, kind: "rock",
      pore: { O2: 0.2, Tan: 0.001, Alk: 2.3 },
      strains: [{ id: 1, mol_c: 1e-4 }],
      copepods: { young: 12, adult: 4, c: 2e-5 },
      back: { strains: [{ id: 2, mol_c: 5e-5 }], copepods: { young: 3, adult: 1, c: 5e-6 }, pore: { O2: 0.1 } },
      inside: { strains: [{ id: 3, mol_c: 1e-5 }], pore: { No3: 0.005 } },
      glass: { tile: 0, strains: [{ id: 4, mol_c: 2e-5 }] },
      current: { front: [0.02, 0, 0], rock: null, back: [0.01, 0, 0] },
    }),
  };
  const inspector = new Inspector(root, api, () => null);
  await inspector.showCell(5, 10);
  const text = root.querySelector('[data-i="body"]').textContent;
  assert.match(text, /Rock surface/);
  assert.match(text, /Rock back/);
  assert.match(text, /Rock inside/);
  assert.match(text, /Front glass/);
  assert.match(text, /copepods/i);
  assert.match(text, /200 µmol\/L/);
});

test("colony_sheet_has_no_duplicate_take_out_and_forager_callbacks_fire", async () => {
  const doc = new FakeDocument();
  const root = build(doc, ["section", { hidden: "" },
    ["button", { "data-i": "close" }], ["h2", { "data-i": "title" }], ["p", { "data-i": "note" }],
    ["div", { "data-i": "body" }]]);
  doc.body.append(root);
  let fail = false;
  const api = {
    get: () => new Promise(() => {}),
    post: async () => {
      if (fail) throw Object.assign(new Error("401"), { status: 401, text: "wrong key" });
      return { step: 1, saved: true };
    },
  };
  const inspector = new Inspector(root, api, () => null);
  inspector.keyNow = () => KEY;
  const events = [];
  inspector.onAccepted = () => events.push("ok");
  inspector.onRefused = (e) => events.push(e.status);
  inspector.showColony(4);
  inspector.renderColony({ id: 4, species: "pocillopora_damicornis", latin: "Pocillopora damicornis", form: 0, layer: "rock", alive: true, cells: 10, patches: 5 });
  assert.equal(root.querySelector('[data-i="take-out"]'), null, "coral removal lives only in #selection");
  inspector.showAnimal(12);
  inspector.renderAnimal({
    id: 12, species: "trochus", latin: "Rochia nilotica", stage: "adult", layer: "glass", on_surface: true,
    c: 6e-3, reserve_c: 9e-4, reserve_share: 0.5, age_days: 90, since_meal_h: 1, brooding: false, harm: 0,
    represents: 1, sex: "male",
    brain: {
      from_stock: 0, learned_change: 0.01, last_signal: 0.2,
      inputs: new Array(32).fill(0.5),
      outputs: [0.5, 0.5, 0.2, 0.8, 0.9, 0.1, 0.5],
      input_names: ["light", "light_ahead", "taste_up", "taste_right", "taste_down", "taste_left", "food_here"],
      output_names: ["dir_x", "dir_y", "speed", "eat", "hold", "breed", "cross"],
    },
  });
  const body = root.querySelector('[data-i="body"]').textContent;
  assert.match(body, /Key senses/);
  assert.match(body, /Brain outputs/);
  root.querySelector('[data-i="take-out"]').click();
  await settle();
  fail = true;
  root.querySelector('[data-i="take-out"]').click();
  await settle();
  assert.deepEqual(events, ["ok", 401]);
});

test("patchCellUnder_reads_typed_array_shapes_and_uses_colonyDepth", () => {
  const shapes = {
    cells: {
      n: 3,
      x: Uint16Array.of(20, 40, 60),
      y: Uint16Array.of(30, 50, 70),
      colony: Uint16Array.of(0, 1, 1),
      layer: Uint8Array.of(0, 1, 1),
      flags: Uint8Array.of(1, 1, 1),
    },
  };
  const tankW = 400;
  // Colony 1 is a front-layer colony anchored on rock -> drawn at DEPTH.rock
  const colonyDepth = [DEPTH.rock, DEPTH.rock];
  const [px, py] = project(tankW, 2 * 60 + 1, 2 * 70 + 1, DEPTH.rock);
  assert.deepEqual(patchCellUnder(shapes, 1, tankW, px, py, colonyDepth), { layer: "front", x: 60, y: 70 });
  assert.equal(patchCellUnder(shapes, 9, tankW, px, py, colonyDepth), null);
});

test("a_polyp_shows_its_stage_tissue_and_extension_and_can_be_removed", async () => {
  const doc = new FakeDocument();
  const root = build(doc, ["section", { hidden: "" },
    ["button", { "data-i": "close" }], ["h2", { "data-i": "title" }], ["p", { "data-i": "note" }],
    ["div", { "data-i": "body" }]]);
  doc.body.append(root);
  const posts = [];
  const api = { get: () => new Promise(() => {}), post: async (path, body, key) => posts.push({ path, body, key }) };
  const inspector = new Inspector(root, api, () => null);
  inspector.keyNow = () => "k".repeat(24);
  const polyp = {
    kind: "polyp", id: 41, species: "aiptasia", latin: "Exaiptasia diaphana", stage: "adult", layer: "rock",
    x: 20, y: 150, tissue: 6.3e-4, symbionts: 1.2e-4, reserve: 2e-5, extension: 0.75, stress: 0.125, age: 12.5,
    adrift: false,
  };
  inspector.showAnimal(41);
  inspector.renderAnimal(polyp);
  const text = root.querySelector('[data-i="body"]').textContent;
  assert.match(text, /Exaiptasia diaphana, adult/);
  assert.match(text, /stageadult/);
  assert.match(text, /tissue0\.000630 mol C/);
  assert.match(text, /symbionts0\.000120 mol C/);
  assert.match(text, /reserve0\.0000200 mol C/);
  assert.match(text, /extension75\.0 %/);
  assert.match(text, /stress0\.125/);
  assert.match(text, /age12\.5 days/);
  assert.match(text, /rock layer/);
  assert.doesNotMatch(text, /stands for|last meal/, "no forager's lines");
  const out = root.querySelector('[data-i="take-out"]');
  assert.ok(out, "a polyp can be removed");
  assert.equal(out.textContent, "Remove");
  out.click();
  await settle();
  assert.match(doc.asked[0], /piece of its foot may regrow/);
  assert.deepEqual(posts, [{ path: "api/command", body: { RemoveAnimal: { id: 41 } }, key: "k".repeat(24) }]);
  // adrift: no place on the rock
  inspector.renderAnimal({ ...polyp, adrift: true });
  assert.match(root.querySelector('[data-i="body"]').textContent, /adrift/);
});

const CRAB = {
  id: 21, species: "crab", latin: "Leptodius sp.", stage: "adult", layer: "face", on_surface: true,
  c: 2e-3, reserve_c: 3e-4, reserve_share: 0.5, age_days: 90, since_meal_h: 1, brooding: false, resting: false,
  harm: 0, represents: 1, sex: "female", rule: "Crab", blocked_steps: 0, dials: [{ name: "night_light", value: 0.05 }],
  crab: {
    doing: "hunt", hidden: false, soft_h: 0, next_moult_days: 12.4, reward_today: 0.31, reward_yesterday: 1.24,
    eggs: 650, hatch_days: 3.2,
    choices: [["shelter", 0.2, 0.3], ["graze", 0.412, 0.349], ["hunt", 0.2, 0.2], ["nip", 0.1, 0.1], ["explore", 0.05, 0.03],
      ["mate", 0.038, 0.021]].map(([name, now, at_first]) => ({ name, now, at_first })),
  },
};

function crabCard(get = () => new Promise(() => {})) {
  const doc = new FakeDocument();
  const root = build(doc, ["section", { hidden: "" },
    ["button", { "data-i": "close" }], ["h2", { "data-i": "title" }], ["p", { "data-i": "note" }],
    ["div", { "data-i": "body" }]]);
  doc.body.append(root);
  const inspector = new Inspector(root, { get }, () => null);
  return { inspector, body: () => root.querySelector('[data-i="body"]').textContent,
    note: () => root.querySelector('[data-i="note"]').textContent };
}

test("a_crabs_card_reads_plainly", () => {
  const { inspector, body } = crabCard();
  inspector.showAnimal(21);
  inspector.renderAnimal(CRAB);
  const text = body();
  for (const said of [/doinghunting/, /shellhard/, /next moultin 12 days/, /carrying eggs650, hatching in 3\.20 days/,
    /graze41 % \(first 35 %\)/, /sexfemale/]) assert.match(text, said);
  assert.doesNotMatch(text, /resting after spawning|night_light|rule|NaN|undefined/);
  inspector.renderAnimal({ ...CRAB, sex: "male", crab: { ...CRAB.crab, doing: "shelter", hidden: true, soft_h: 20, next_moult_days: 0,
    eggs: 0, hatch_days: null } });
  assert.match(body(), /doinghidden in its shelter/);
  assert.match(body(), /shellsoft, 20 h left/);
  assert.match(body(), /next moultdue/);
  assert.doesNotMatch(body(), /carrying eggs/, "a male carries none");
});

test("a_crab_that_died_is_gone", async () => {
  const { inspector, note } = crabCard(() => Promise.reject(Object.assign(new Error("no animal 21"), { status: 404 })));
  inspector.isLive = () => true;
  inspector.showAnimal(21);
  await settle();
  assert.equal(note(), "animal 21: gone");
});

test("a_fishs_card_reads_plainly_and_shows_what_it_expects", () => {
  const { inspector, body } = crabCard();
  inspector.showAnimal(21);
  const { crab: _, ...plain } = CRAB;
  const nothing = Array.from({ length: 4 }, () => new Array(24).fill(0));
  const fish = { doing: "wait", hidden: false, startled: false, gut: 0.42, length_mm: 51.2, expects: nothing, shy: 0.81, trust: 0.06 };
  const a = { ...plain, species: "gramma", latin: "Gramma loreto", rule: "Gramma", dials: [], fish };
  inspector.renderAnimal(a);
  for (const said of [/doingwaiting for food/, /length5\.1 cm/, /full42 %/, /shy of you81 %/, /expects food from you6 %/, /so farnothing/]) assert.match(body(), said);
  assert.doesNotMatch(body(), /rule|sex|blocked|NaN|undefined/);
  const expects = nothing.map((r) => [...r]);
  expects[2][10] = 0.3;
  inspector.renderAnimal({ ...a, fish: { ...fish, hidden: true, startled: true, expects } });
  assert.match(body(), /hidden, startled/);
  assert.match(body(), /most at10:00/);
  assert.match(body(), /place from left3 of 4/);
  assert.doesNotMatch(body(), /Rivals/);
  const rivals = [{ id: 9, length_mm: 61, odds: -0.8 }, { id: 12, length_mm: 51, odds: 0.1 }, { id: 14, length_mm: 42, odds: 0.7 }];
  inspector.renderAnimal({ ...a, fish: { ...fish, rival: { id: 9, does: "giveway" }, rivals } });
  for (const said of [/doingfleeing from gramma 9/, /gramma 9, 6\.1 cmstronger/, /gramma 12, 5\.1 cmits equal/, /gramma 14, 4\.2 cmweaker/]) assert.match(body(), said);
});

test("a_slugs_card_reads_plainly_and_shows_what_it_expects_of_anemones", () => {
  const { inspector, body } = crabCard();
  inspector.showAnimal(21);
  const { crab: _, ...plain } = CRAB;
  const slug = { doing: "follow", hidden: false, gut: 0.42, length_mm: 12.2, brown: 1, can_lay: true, spirals: 3, unhatched: 2,
    stings: [1, 0, 4], expects: [{ size: "small", known: 0.5, hurt: 0.05 }, { size: "middle", known: 0, hurt: 0 }, { size: "large", known: 0.7, hurt: 0.8 }] };
  const a = { ...plain, species: "berghia", latin: "Berghia stephanieae", rule: "Berghia", dials: [], since_meal_h: 60, slug };
  inspector.renderAnimal(a);
  for (const said of [/doingfollowing the smell of an anemone/, /length12 mm/, /full42 %/, /last meal2\.5 days ago/, /stings5/,
    /egg spirals3 \(2 unhatched\)/, /smallharmless/, /middleunknown/, /largesting a lot/]) assert.match(body(), said);
  assert.doesNotMatch(body(), /rule|sex|blocked|NaN|undefined/);
});
