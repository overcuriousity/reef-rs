// The shop's cards, the network a frag comes with, the fit while dragging, and the command (shop.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { DragFit, Shop, addAnimalOf, addCoralOf, animalCardsOf, animalSurfaceNearby, brainOf, cardsOf, filterCards, placeUnder, verdictWords, waterUnder } from "../client/js/shop.js";
import { Scene } from "../client/js/scene.js";
import { DEPTH, project, unproject } from "../client/js/projection.js";
import { FakeDocument, build, settle } from "./fakedom.mjs";

const pocillopora = (over = {}) => ({
  kind: "coral",
  name: "pocillopora_damicornis",
  latin: "Pocillopora damicornis",
  origin: "Indo-Pacific reefs",
  sheet: { summary: "Fast-growing branching coral.", origin: "Indo-Pacific reefs", care: [{ text: "Strong light", source: "Veron 2000" }] },
  forms: [{ name: "pink" }, { name: "green" }],
  needs: { par_min: 104.2, par_stress: 314, flow_min: 0.118, temp_max_c: 30, feeds_on: ["particles", "drifting microbes"] },
  checks: [
    { need: "light", met: true, value: 220, places: 300 },
    { need: "current", met: true, value: 0.15, places: 500 },
    { need: "temperature", met: true, value: 25.5, places: 0 },
  ],
  places: { standable: 900, lit: 300, swept: 500, both: 212 },
  stock: 16,
  ...over,
});

const trochus = (over = {}) => ({
  kind: "animal",
  name: "trochus",
  latin: "Rochia nilotica",
  origin: "Indo-Pacific reefs",
  sheet: { summary: "Algae grazer.", origin: "Indo-Pacific reefs", care: [{ text: "Keep ammonia low", source: "Care sheet" }] },
  needs: { temp_min_c: 22, temp_max_c: 28, feeds_on: ["microalgae"] },
  checks: [
    { need: "temperature", met: true, value: 25.5, places: 0 },
    { need: "food", met: true, value: 0.02, places: 0 },
    { need: "stocking", met: true, value: 0, places: 0 },
  ],
  represents: 1,
  walks_glass: true,
  suggested: 5,
  current_heads: 2,
  suggested_heads: 5,
  stock: 8,
  ...over,
});

test("a_card_per_species_and_colour_form_and_sold_animals", () => {
  const cards = cardsOf([
    pocillopora(),
    { ...pocillopora(), name: "pulsing_xenia", latin: "Xenia sp.", forms: [{ name: "cream" }], stock: 0 },
    trochus(),
  ]);
  assert.deepEqual(cards.map((c) => `${c.species}/${c.form}`),
    ["pocillopora_damicornis/pink", "pocillopora_damicornis/green", "pulsing_xenia/cream", "trochus/"]);
  assert.equal(cards[0].latin, cards[1].latin);
  assert.equal(cards[0].title, "Pocillopora damicornis, pink");
  assert.equal(cards[0].portrait, "pocillopora_pink_portrait.png");
  assert.equal(cards[2].portrait, "xenia_cream_portrait.png");
  assert.equal(cards[3].portrait, "trochus_portrait.png");
  assert.equal(cards[0].checks.length, 3);
  assert.equal(cards[0].summary, "Fast-growing branching coral.");
  assert.equal(cards[0].fitLine, "Places: 212");
  assert.equal(cards[3].animal, true);
  assert.equal(cards[3].title, "Rochia nilotica");
  assert.equal(cards[3].fitLine, "2 / 5 heads");
  assert.equal(cards[3].walksGlass, true);
  assert.deepEqual([cards[0].stock, cards[2].stock, cards[3].stock], [16, 0, 8]);
});

test("filterCards_matches_all_tokens_case_insensitively", () => {
  const cards = cardsOf([
    pocillopora(),
    { ...pocillopora(), name: "pulsing_xenia", latin: "Xenia sp.", forms: [{ name: "cream" }] },
    trochus(),
  ]);
  assert.equal(filterCards(cards, "").length, 4);
  assert.deepEqual(filterCards(cards, "pink").map((c) => c.key), ["pocillopora_damicornis:pink"]);
  assert.deepEqual(filterCards(cards, "rochia microalgae").map((c) => c.key), ["trochus:"]);
  assert.deepEqual(filterCards(cards, "xenia cream").map((c) => c.key), ["pulsing_xenia:cream"]);
  assert.deepEqual(filterCards(cards, "nonexistent"), []);
});

test("a_card_says_why_no_place_suits", () => {
  const line = (places) => cardsOf([pocillopora({ places })])[0].fitLine;
  assert.equal(line({ standable: 0, lit: 0, swept: 0, both: 0 }), "Places: 0 (no footing)");
  assert.equal(line({ standable: 9, lit: 0, swept: 4, both: 0 }), "Places: 0 (light)");
  assert.equal(line({ standable: 9, lit: 3, swept: 0, both: 0 }), "Places: 0 (current)");
  assert.equal(line({ standable: 9, lit: 3, swept: 4, both: 0 }), "Places: 0 (light and current)");
  assert.equal(line({ standable: 9, lit: 3, swept: 4, both: 1 }), "Places: 1");
  assert.equal(line({ standable: 0, lit: 0, swept: 0, both: 0, full: true }), "Places: 0 (tank full)");
});

test("a_frag_comes_with_a_network_of_the_stock", () => {
  assert.equal(brainOf(0, () => 0.5), "Naive");
  assert.equal(brainOf(undefined, () => 0.5), "Naive");
  assert.deepEqual(brainOf(16, () => 0.99), { Stock: 15 });
  assert.deepEqual(brainOf(16, () => 0), { Stock: 0 });
  assert.deepEqual(brainOf(16, () => 1), { Stock: 15 }, "never past the stock");
});

test("verdictWords_good_weak_and_too_strong_light_and_current", () => {
  const fit = (light, flow) => ({ snapped: { layer: "rock", x: 1, y: 2 }, can_place: true, light, flow });
  assert.equal(verdictWords(fit("ok", "too little")), "light good, current weak");
  assert.equal(verdictWords(fit("too little", "ok")), "light weak, current good");
  assert.equal(verdictWords(fit("too much", "too much")), "light too strong, current too strong");
  assert.equal(verdictWords(fit("ok", "ok")), "light good, current good");
  // nothing snapped: there is no place within reach
  assert.equal(verdictWords({ snapped: null, can_place: false, light: "ok", flow: "ok", reason: "x" }), "no room here");
  assert.equal(verdictWords(null), "no room here");
});

test("the_command_names_species_form_network_and_place", () => {
  const card = { species: "pulsing_xenia", form: "cream" };
  assert.deepEqual(addCoralOf(card, { layer: "rock", x: 324, y: 49 }, { Stock: 3 }),
    { AddCoral: { species: "pulsing_xenia", form: "cream", brain: { Stock: 3 }, layer: "Rock", x: 324, y: 49 } });
  assert.equal(addCoralOf(card, { layer: "front", x: 1, y: 2 }, "Naive").AddCoral.layer, "Front");
});

test("the_answer_for_a_place_the_frag_has_left_is_dropped", async () => {
  const asked = [];
  const answers = [];
  const told = [];
  let nowMs = 0;
  const timers = [];
  const fit = new DragFit(
    (place) => new Promise((resolve) => {
      asked.push(place);
      answers.push(resolve);
    }),
    (place, f) => told.push([place.x, f]),
    { gapMs: 250, now: () => nowMs, setTimeout: (fn, ms) => timers.push([fn, ms]) });
  const A = { species: "s", layer: "rock", x: 1, y: 1 };
  const B = { species: "s", layer: "rock", x: 2, y: 1 };
  fit.at(A);
  fit.at(A);
  assert.equal(asked.length, 1, "the same place is asked once");
  fit.at(B);
  assert.equal(asked.length, 1, "one question at a time");
  answers[0]({ can_place: true });
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(told, [], "A's answer came after the frag left A");
  // B waits for the gap since A's question
  assert.equal(asked.length, 1);
  assert.equal(timers.length, 1);
  assert.equal(timers[0][1], 250);
  nowMs = 250;
  timers[0][0]();
  assert.equal(asked.length, 2);
  assert.equal(asked[1].x, 2);
  answers[1]({ can_place: false });
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(told, [[2, { can_place: false }]]);
  // off the tank: nothing is asked, and an answer still on its way is dropped
  nowMs = 1000;
  fit.at(A);
  fit.at(null);
  answers[2]({ can_place: true });
  await new Promise((r) => setImmediate(r));
  assert.equal(told.length, 1);
});

// ---- which place a pointer means ----

test("placeUnder_bed_rockface_water", () => {
  // a picture 400 art pixels wide: the bed from row 320 down, the rock's face in columns 100
  // to 199 from row 150, water elsewhere
  const scene = {
    width: 400,
    height: 360,
    faceAt: (px, py) => (px < 0 || py < 0 || px >= 400 || py >= 360 ? null :
      py >= 320 ? "bed" : px >= 100 && px < 200 && py >= 150 ? "rockface" : "water"),
    bedY: () => 320,
  };
  const fine = ([x, y]) => [Math.floor(x / 2), Math.floor(y / 2)];
  // open water: the rock layer, at the fine cell drawn there at the rock's depth
  {
    const [x, y] = fine(unproject(400, 50, 100, DEPTH.rock));
    assert.deepEqual(placeUnder(scene, 400, 50, 100), { layer: "rock", x, y });
  }
  // the rock's face, also its middle: the front layer, in front of the rock, at the fine cell
  // drawn there at the front layer's depth
  for (const [px, py] of [[150, 200], [150, 250], [101, 151]]) {
    const [x, y] = fine(unproject(400, px, py, DEPTH.front));
    assert.deepEqual(placeUnder(scene, 400, px, py), { layer: "front", x, y });
  }
  // the bed: the front layer, on the bed's top (the fine row above it)
  {
    const [x] = fine(unproject(400, 150, 340, DEPTH.front));
    assert.deepEqual(placeUnder(scene, 400, 150, 340), { layer: "front", x, y: 159 });
  }
  // beside the side glass the place stays inside the tank; outside the picture there is none
  assert.equal(placeUnder(scene, 400, 0, 100).x, 0);
  assert.equal(placeUnder(scene, 400, 399, 100).x, 199);
  assert.equal(placeUnder(scene, 400, -1, 100), null);
  assert.equal(placeUnder(scene, 400, 10, 360), null);
});

test("over_the_middle_of_a_rock_face_a_frag_goes_in_front_of_the_rock", () => {
  // a real scene: 40 x 90 cells of 6 mm, the bed in the bottom ten rows, a block of rock in
  // columns 10 to 29 and rows 50 to 79
  const W = 40, H = 90, B = 16;
  const kinds = new Uint8Array(W * H);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    kinds[y * W + x] = y >= H - 10 ? 2 : x >= 10 && x < 30 && y >= 50 && y < 80 ? 1 : 0;
  }
  const hello = {
    protocol: 15, cell_mm: 6, cfg: { length_cells: W, depth_m: 0.54, seed: 7 }, width: W, height: H,
    band_centres_nm: Array.from({ length: B }, (_, b) => 390 + 20 * b), band_full_umol: new Array(B).fill(20),
    scatter: 0.3, scatter_reach: 3,
  };
  const scene = new Scene(hello, kinds, { grain: 0, shafts: 0 });
  // the middle of the block, as drawn at the rock's depth
  const [px, py] = project(scene.width, 20 * 4, 65 * 4, DEPTH.rock);
  assert.equal(scene.faceAt(px, py), "rockface");
  const place = placeUnder(scene, scene.width, px, py);
  assert.equal(place.layer, "front");
  // the rock layer holds rock behind that fine cell (fine cells of 3 mm, cells of 6 mm)
  assert.equal(kinds[Math.floor(place.y / 2) * W + Math.floor(place.x / 2)], 1);
  // and it is drawn where the pointer is, within a fine cell
  const [gx, gy] = project(scene.width, 2 * place.x + 1, 2 * place.y + 1, DEPTH.front);
  assert.ok(Math.abs(gx - px) <= 2 && Math.abs(gy - py) <= 2, `${gx}, ${gy} against ${px}, ${py}`);
  // beside the rock, in open water, it goes on the rock in the rock layer
  const [ox, oy] = project(scene.width, 5 * 4, 40 * 4, DEPTH.rock);
  assert.equal(placeUnder(scene, scene.width, ox, oy).layer, "rock");
});

// ---- dragging a card ----

const CARD = {
  key: "pocillopora_damicornis:pink",
  species: "pocillopora_damicornis",
  animal: false,
  kind: "coral",
  form: "pink",
  title: "Pocillopora damicornis, pink",
  latin: "Pocillopora damicornis",
  origin: "Indo-Pacific reefs",
  originImage: null,
  summary: "Branching coral.",
  care: [{ text: "Strong light", source: "Veron" }],
  checks: [{ label: "Light", met: true, value: "220 µmol", note: "needs ≥ 104" }],
  fitLine: "Places: 212",
  stock: 0,
  soft: false,
  portrait: null,
  searchText: "pocillopora_damicornis pocillopora damicornis pink coral",
};

const SECOND_CARD = {
  ...CARD,
  key: "pulsing_xenia:cream",
  species: "pulsing_xenia",
  form: "cream",
  title: "Xenia sp., cream",
  latin: "Xenia sp.",
  searchText: "pulsing_xenia xenia sp. cream coral",
};

// The tank of the drag tests: 800 × 360 art pixels at one CSS pixel each, cells of 4 art
// pixels (200 to a row), no rock in the rock mask.
const TANK_W = 800;
const TANK_H = 360;
const SCENE = { width: TANK_W, height: TANK_H, cellsWide: 200, rockMask: new Uint8Array(200 * 90) };

// The fine cell the picture's art pixel (px, py) means at depth `d`.
const fineAt = (px, py, d) => unproject(TANK_W, px, py, d).map((v) => Math.floor(v / 2));

// The pointer over the tank at (300, 200) means, at the rock's depth, fine cell (145, 103);
// a rock layer place at (150, 104) is within 3 cm of it.
const PLACES = { rock: [150, 104, 1, 10, 10, 5], front: [100, 150, 5] };

const SNAPPED = {
  snapped: { layer: "rock", x: 150, y: 104 },
  cells: [[150, 104], [151, 104], [150, 103]],
  stalks: [],
  tips: [{ x: 150, y: 100, dir: 0 }],
  can_place: true, reason: null, light: "ok", flow: "too little",
};

// A shop panel on a fake page, with the Front | Middle toggle, the tank above, and an api
// whose answers the test gives. `frame` runs a frame's work (default: at once).
function shopOn({ key = "k".repeat(24), frame = (fn) => fn(), cards = [CARD], scene = SCENE } = {}) {
  let currentKey = key;
  const doc = new FakeDocument();
  const root = build(doc, ["section", { id: "shop" },
    ["p", { "data-shop": "readonly", class: "readonly-banner", hidden: true }, "Read-only · unlock to buy"],
    ["input", { type: "search", "data-shop": "search", placeholder: "Search species" }],
    ["p", { "data-shop": "result" }],
    ["p", { "data-shop": "note" }],
    ["div", { "data-shop": "layer" },
      ["button", { "data-layer": "front", "aria-pressed": "false" }, "Front"],
      ["button", { "data-layer": "rock", "aria-pressed": "true" }, "Middle"],
      ["span", { "data-shop": "layer-cue", class: "layer-cue" }, "Middle (rock)"]],
    ["div", { "data-shop": "cards" }]]);
  doc.body.append(root);
  const api = {
    fits: [],
    posts: [],
    gets: [],
    refuse: null,
    fit(name, layer, x, y) {
      return new Promise((resolve) => this.fits.push({ name, layer, x, y, resolve }));
    },
    places(name) {
      return new Promise((resolve, reject) => this.placesAsked.push({ name, resolve, reject }));
    },
    placesAsked: [],
    post(path, body, k) {
      this.posts.push({ path, body, key: k });
      return this.refuse ? Promise.reject(this.refuse) : Promise.resolve({ step: 1, saved: false });
    },
    get: async (path) => {
      api.gets.push(path);
      if (path.includes("/fit?")) return { can_place: true, par_noon: 240, light: "ok", flow_m_s: 0.2, flow: "ok" };
      return [];
    },
  };
  const tank = {
    artAt: (x, y) => (x >= 0 && x < TANK_W && y >= 0 && y < TANK_H ? { x, y } : null),
    scene,
    held: false,
    hold(on) {
      this.held = on;
    },
    live: true,
    ghosts: [],
    ghost(shape, form) {
      this.ghosts.push(shape ? { ...shape, form } : null);
    },
    get shownGhost() {
      return this.ghosts.length ? this.ghosts[this.ghosts.length - 1] : null;
    },
  };
  const shop = new Shop(root, api, "shop/", () => currentKey, () => tank, { setTimeout: () => 0, frame });
  shop.open = true;
  shop.cards = cards;
  shop.render();
  const card = root.querySelector(".card");
  // the press is on the card; moves and the release are followed on the page (`Shop.press`)
  const at = (type) => (x, y) =>
    (type === "pointerdown" ? card : doc).dispatch({ type, clientX: x, clientY: y, pointerId: 1, button: 0, isPrimary: true });
  const label = () => doc.body.querySelector(".ghost-label");
  const button = (layer) => root.querySelector(`[data-layer="${layer}"]`);
  const setKey = (k) => {
    currentKey = k;
    shop.keyChanged();
  };
  // starts a drag and gives the places
  const dragWith = async (places = PLACES) => {
    at("pointerdown")(900, 50);
    at("pointermove")(906, 50);
    api.placesAsked[api.placesAsked.length - 1].resolve(places);
    await settle();
  };
  return { doc, root, api, tank, shop, card, setKey, down: at("pointerdown"), move: at("pointermove"), up: at("pointerup"), label,
    button, dragWith };
}

test("dragging_a_card_starts_placing_and_hides_the_shop", () => {
  const t = shopOn();
  assert.ok(t.card.classList.contains("draggable"));
  t.down(900, 50);
  assert.ok(!t.root.classList.contains("away"));
  t.move(906, 50);
  assert.ok(t.shop.placing);
  assert.ok(t.root.classList.contains("away"), "the shop slides away");
  assert.ok(t.tank.held, "the tank does not drift while placing");
  assert.deepEqual(t.api.placesAsked.map((p) => p.name), ["pocillopora_damicornis"], "the places are asked once");
  t.move(300, 200);
  t.move(310, 200);
  assert.equal(t.api.placesAsked.length, 1);
});

test("a_click_without_movement_does_not_start_placing", async () => {
  const t = shopOn();
  t.down(900, 50);
  t.move(902, 52);
  t.up(902, 52);
  await settle();
  assert.ok(!t.shop.placing);
  assert.ok(!t.root.classList.contains("away"));
  assert.deepEqual([t.api.placesAsked.length, t.api.fits.length, t.api.posts.length, t.tank.ghosts.length], [0, 0, 0, 0]);
});

test("the_ghost_is_coloured_at_the_snapped_place_before_its_shape_comes", async () => {
  const t = shopOn();
  await t.dragWith();
  assert.deepEqual(fineAt(300, 200, DEPTH.rock), [145, 103]);
  t.move(300, 200);
  const ghost = t.tank.shownGhost;
  assert.equal(ghost.grey, false, "the place is judged: coloured");
  assert.equal(ghost.layer, "rock");
  assert.ok(ghost.cells.some(([x, y]) => x === 150 && y === 104), "its foot is the snapped place");
  assert.equal(t.label().textContent, "Middle · light good, current weak");
  assert.ok(!t.label().hidden);
  // the exact shape is asked for the snapped place
  assert.deepEqual(t.api.fits.map((f) => [f.name, f.layer, f.x, f.y]), [["pocillopora_damicornis", "rock", 150, 104]]);
});

test("the_ghost_takes_the_frags_cells_when_they_come", async () => {
  const t = shopOn();
  await t.dragWith();
  t.move(300, 200);
  t.api.fits[0].resolve(SNAPPED);
  await settle();
  assert.deepEqual(t.tank.shownGhost, {
    layer: "rock", cells: SNAPPED.cells, stalks: SNAPPED.stalks, tips: SNAPPED.tips, grey: false, overRock: false,
    form: "pink",
  });
  // back at the same place later: the shape is kept, not asked again
  t.move(700, 50);
  t.move(300, 200);
  assert.equal(t.api.fits.filter((f) => f.x === 150 && f.y === 104).length, 1);
  assert.deepEqual(t.tank.shownGhost.cells, SNAPPED.cells);
});

test("where_nothing_fits_the_ghost_is_grey_and_a_drop_places_nothing", async () => {
  const t = shopOn();
  await t.dragWith();
  t.move(500, 300);
  const ghost = t.tank.shownGhost;
  assert.equal(ghost.grey, true);
  assert.equal(ghost.layer, "rock");
  const [fx, fy] = fineAt(500, 300, DEPTH.rock);
  assert.ok(ghost.cells.some(([x, y]) => x === fx && y === fy), "it stands at the pointer's own place");
  assert.equal(t.label().textContent, "no room here");
  // it follows the pointer
  t.move(510, 300);
  const [gx] = fineAt(510, 300, DEPTH.rock);
  assert.ok(t.tank.shownGhost.cells.some(([x, y]) => x === gx && y === fy));
  t.up(510, 300);
  await settle();
  assert.equal(t.api.posts.length, 0, "no AddCoral is sent");
  assert.ok(!t.root.classList.contains("away"), "the shop comes back");
  assert.equal(t.tank.shownGhost, null);
});

test("a_drop_sets_the_frag_at_the_snapped_place_without_waiting_for_its_shape", async () => {
  const t = shopOn();
  await t.dragWith();
  t.move(300, 200);
  t.up(300, 200);
  await settle();
  assert.deepEqual(t.api.posts, [{
    path: "api/command",
    body: { AddCoral: { species: "pocillopora_damicornis", form: "pink", brain: "Naive", layer: "Rock", x: 150, y: 104 } },
    key: "k".repeat(24),
  }]);
  assert.ok(!t.shop.placing);
  assert.ok(!t.root.classList.contains("away"));
  assert.equal(t.tank.shownGhost, null);
  assert.ok(!t.tank.held);
  assert.equal(t.label(), null, "the label goes with the ghost");
});

test("letting_go_outside_the_tank_cancels", async () => {
  const t = shopOn();
  await t.dragWith();
  t.move(300, 200);
  t.move(900, 500);
  assert.equal(t.tank.shownGhost, null, "no ghost outside the tank");
  t.up(900, 500);
  await settle();
  assert.equal(t.api.posts.length, 0);
  assert.ok(!t.root.classList.contains("away"));
  assert.ok(!t.shop.placing);
});

test("escape_cancels", async () => {
  const t = shopOn();
  await t.dragWith();
  t.move(300, 200);
  t.doc.dispatch({ type: "keydown", key: "Escape" });
  assert.ok(!t.shop.placing);
  assert.ok(!t.root.classList.contains("away"));
  assert.equal(t.tank.shownGhost, null);
  t.up(300, 200);
  await settle();
  assert.equal(t.api.posts.length, 0);
});

test("a_refused_placing_says_why", async () => {
  const t = shopOn();
  t.api.refuse = Object.assign(new Error("refused: fine cell (150, 104) is taken (status 422)"),
    { status: 422, text: "refused: fine cell (150, 104) is taken" });
  await t.dragWith();
  t.move(300, 200);
  t.up(300, 200);
  await settle();
  assert.equal(t.api.posts.length, 1);
  assert.equal(t.label().textContent, "refused: fine cell (150, 104) is taken");
  assert.ok(!t.root.classList.contains("away"), "the shop is back");
});

test("without_the_key_cards_do_not_drag", async () => {
  const t = shopOn({ key: null });
  assert.ok(!t.card.classList.contains("draggable"), "no drag cursor");
  t.down(900, 50);
  t.move(300, 200);
  t.up(300, 200);
  await settle();
  assert.ok(!t.shop.placing);
  assert.ok(!t.root.classList.contains("away"));
  assert.deepEqual([t.api.placesAsked.length, t.api.fits.length, t.api.posts.length], [0, 0, 0]);
  assert.equal(t.root.querySelector(".frag"), null, "no Take a frag button");
});

test("before_the_map_comes_the_frag_is_grey_and_a_drop_sets_nothing", async () => {
  for (const fails of [false, true]) {
    const t = shopOn();
    t.down(900, 50);
    t.move(906, 50);
    if (fails) {
      t.api.placesAsked[0].reject(new Error("busy"));
      await settle();
    }
    t.move(300, 200);
    assert.equal(t.tank.shownGhost.grey, true, `fails: ${fails}`);
    assert.equal(t.api.fits.length, 0, "no shape is asked without a snapped place");
    t.up(300, 200);
    await settle();
    assert.equal(t.api.posts.length, 0, "nothing is set");
    assert.equal(t.label().textContent, "not judged");
  }
});

test("the_cards_are_not_rebuilt_under_a_drag", async () => {
  const t = shopOn();
  await t.dragWith();
  t.move(300, 200);
  t.shop.render();
  assert.equal(t.root.querySelector(".card"), t.card, "the card dragged stays");
  t.doc.dispatch({ type: "keydown", key: "Escape" });
  t.up(300, 200);
  await settle();
  assert.ok(!t.shop.placing);
  assert.notEqual(t.root.querySelector(".card"), t.card, "rebuilt once the drag is over");
});

test("a_placing_tells_the_page_it_was_accepted_or_refused", async () => {
  const t = shopOn();
  const told = [];
  t.shop.onAccepted = () => told.push("accepted");
  t.shop.onRefused = (err) => told.push(err.status);
  await t.dragWith();
  t.move(300, 200);
  t.up(300, 200);
  await settle();
  t.api.refuse = { status: 401, text: "" };
  await t.dragWith();
  t.move(300, 200);
  t.up(300, 200);
  await settle();
  assert.deepEqual(told, ["accepted", 401]);
});

test("the_toggle_decides_the_layer_and_is_kept", async () => {
  const t = shopOn();
  assert.equal(t.shop.layer, "rock", "Middle at first");
  t.button("front").dispatch({ type: "click" });
  assert.equal(t.shop.layer, "front");
  assert.equal(t.button("front").getAttribute("aria-pressed"), "true");
  assert.equal(t.button("rock").getAttribute("aria-pressed"), "false");
  // closing and opening the shop keeps it
  t.shop.setOpen(false);
  t.shop.setOpen(true);
  await settle();
  assert.equal(t.shop.layer, "front");
  // a drag now snaps to the front layer's places only: the front place at (100, 150), drawn
  // at the front layer's depth
  await t.dragWith();
  const [px, py] = project(TANK_W, 2 * 100 + 1, 2 * 150 + 1, DEPTH.front);
  t.move(Math.round(px), Math.round(py));
  const ghost = t.tank.shownGhost;
  assert.equal(ghost.layer, "front");
  assert.equal(ghost.grey, false);
  assert.ok(ghost.cells.some(([x, y]) => x === 100 && y === 150), JSON.stringify(ghost.cells.slice(0, 3)));
  assert.equal(t.label().textContent, "Front · light good, current good");
  t.up(Math.round(px), Math.round(py));
  await settle();
  assert.equal(t.api.posts[0].body.AddCoral.layer, "Front");
  // over the rock layer's place it finds nothing of the front layer
  await t.dragWith();
  t.move(300, 200);
  assert.equal(t.tank.shownGhost.grey, true);
});

// The server judges where a frag stands (`api/species/NAME/places`); a front place over the
// middle of a rock, with rock behind it all round, is one (2026-12-11: such drops were dropped
// by the snails' "surface nearby" check and nothing was set).
test("a_frag_dropped_in_front_of_a_rock_is_set", async () => {
  const cellsHigh = 100;
  const scene = { ...SCENE, cellsHigh, kinds: new Uint8Array(200 * cellsHigh).fill(1),
    frontKinds: new Uint8Array(200 * cellsHigh) };
  const t = shopOn({ scene });
  t.button("front").dispatch({ type: "click" });
  await t.dragWith();
  const [px, py] = project(TANK_W, 2 * 100 + 1, 2 * 150 + 1, DEPTH.front);
  t.move(Math.round(px), Math.round(py));
  t.up(Math.round(px), Math.round(py));
  await settle();
  assert.equal(t.api.posts.length, 1, t.label() && t.label().textContent);
  assert.deepEqual(t.api.posts[0].body.AddCoral, { species: "pocillopora_damicornis", form: "pink", brain: "Naive",
    layer: "Front", x: 100, y: 150 });
});

test("moves_in_one_frame_snap_once", async () => {
  const frames = [];
  const t = shopOn({ frame: (fn) => frames.push(fn) });
  await t.dragWith();
  const before = t.tank.ghosts.length;
  t.move(300, 200);
  t.move(301, 200);
  t.move(302, 201);
  assert.equal(frames.length, 1, "one frame asked for three moves");
  assert.equal(t.tank.ghosts.length, before, "nothing drawn before the frame");
  frames.shift()();
  assert.equal(t.tank.ghosts.length, before + 1, "drawn once");
  // a move within the same snapped place draws nothing new
  t.move(303, 201);
  frames.shift()();
  assert.equal(t.tank.ghosts.length, before + 1);
});

test("in_a_full_tank_the_label_says_so_and_a_drop_sets_nothing", async () => {
  const t = shopOn();
  await t.dragWith({ rock: [], front: [], full: true });
  t.move(300, 200);
  assert.equal(t.tank.shownGhost.grey, true);
  assert.equal(t.label().textContent, "tank full");
  t.up(300, 200);
  await settle();
  assert.equal(t.api.posts.length, 0);
  assert.equal(t.label().textContent, "tank full");
});

test("a_drop_between_frames_sets_the_frag_where_it_is_drawn", async () => {
  const frames = [];
  const t = shopOn({ frame: (fn) => frames.push(fn) });
  await t.dragWith();
  t.move(700, 50);
  frames.splice(0).forEach((fn) => fn());
  // the pointer reaches the place and is let go before the next frame
  t.move(300, 200);
  t.up(300, 200);
  await settle();
  const drawn = t.tank.ghosts.filter(Boolean);
  const last = drawn[drawn.length - 1];
  assert.ok(last.cells.some(([x, y]) => x === 150 && y === 104) && !last.grey, "drawn at the place set");
  assert.deepEqual([t.api.posts[0].body.AddCoral.x, t.api.posts[0].body.AddCoral.y], [150, 104]);
});

test("a_shape_for_another_place_is_not_drawn", async () => {
  const t = shopOn();
  await t.dragWith({ rock: [150, 104, 1, 250, 104, 1], front: [] });
  t.move(300, 200);
  // the pointer moves on to the other place before the first shape comes
  const [px, py] = project(TANK_W, 2 * 250 + 1, 2 * 104 + 1, DEPTH.rock);
  t.move(Math.round(px), Math.round(py));
  t.api.fits[0].resolve(SNAPPED);
  await settle();
  assert.ok(!t.tank.shownGhost.cells.some(([x, y]) => x === 151 && y === 104), "not the first place's cells");
  assert.ok(t.tank.shownGhost.cells.some(([x, y]) => x === 250 && y === 104));
  // an answer that snapped elsewhere than asked (the tank changed) is not the shape
  t.api.fits[1].resolve({ ...SNAPPED, snapped: { layer: "rock", x: 251, y: 104 }, cells: [[251, 104], [999, 1]] });
  await settle();
  assert.ok(!t.tank.shownGhost.cells.some(([x]) => x === 999));
  assert.equal(t.tank.shownGhost.grey, false);
});

// ---- animals ----

test("only sold species get a card, and a drop on the pane goes on the glass", () => {
  const hello = {
    animal_species: [
      { name: "tisbe", latin: "Tisbe sp.", plan: "Swarm", stages: ["young", "adult"], sold: false, stock: 0, represents: 10,
        suggested: null },
      { name: "trochus", latin: "Rochia nilotica", plan: "Forager", stages: ["young", "adult"], sold: true, stock: 8,
        represents: 1, suggested: 15 },
    ],
  };
  const cards = animalCardsOf(hello);
  assert.equal(cards.length, 1);
  const [card] = cards;
  assert.equal(card.species, "trochus");
  assert.equal(card.animal, true);
  assert.equal(card.stock, 8);
  assert.equal(card.fitLine, "Suggested: 15");
  assert.deepEqual(animalCardsOf({}), []);
  assert.deepEqual(addAnimalOf(card, { layer: "glass", x: 3, y: 4 }, "Naive"),
    { AddAnimal: { species: "trochus", brain: "Naive", layer: "Front", glass: true, x: 3, y: 4 } });
  assert.deepEqual(addAnimalOf(card, { layer: "rock", x: 5, y: 6 }, { Stock: 2 }),
    { AddAnimal: { species: "trochus", brain: { Stock: 2 }, layer: "Rock", glass: false, x: 5, y: 6 } });
  assert.deepEqual(addAnimalOf(card, { layer: "front", x: 5, y: 6 }, "Naive").AddAnimal.layer, "Front");

  // where a snail goes: with the toggle at Front, open water is the glass, the bed the front
  // layer; with it at Middle, water and the rock's face are the rock layer
  const scene = {
    width: 400,
    height: 360,
    faceAt: (px, py) => (px < 0 || py < 0 || px >= 400 || py >= 360 ? null :
      py >= 320 ? "bed" : px >= 100 && px < 200 && py >= 150 ? "rockface" : "water"),
    bedY: () => 320,
  };
  const fine = ([x, y]) => [Math.floor(x / 2), Math.floor(y / 2)];
  {
    const [x, y] = fine(unproject(400, 50, 100, DEPTH.front));
    assert.deepEqual(placeUnder(scene, 400, 50, 100, { snail: true, glass: true }), { layer: "glass", x, y });
  }
  {
    const [x, y] = fine(unproject(400, 50, 100, DEPTH.rock));
    assert.deepEqual(placeUnder(scene, 400, 50, 100, { snail: true, glass: false }), { layer: "rock", x, y });
  }
  {
    const [x, y] = fine(unproject(400, 150, 200, DEPTH.front));
    assert.deepEqual(placeUnder(scene, 400, 150, 200, { snail: true, glass: true }), { layer: "glass", x, y });
  }
  {
    const [x, y] = fine(unproject(400, 150, 200, DEPTH.rock));
    assert.deepEqual(placeUnder(scene, 400, 150, 200, { snail: true, glass: false }), { layer: "rock", x, y });
  }
  assert.equal(placeUnder(scene, 400, 50, 340, { snail: true, glass: true }).layer, "front");
  assert.equal(placeUnder(scene, 400, 50, 100).layer, "rock", "a frag never goes on the glass");
  assert.equal(placeUnder(scene, 400, -5, 100, { snail: true, glass: true }), null);
});

test("accordion_cards_are_retracted_by_default_and_single_open", () => {
  const t = shopOn({ cards: [CARD, SECOND_CARD] });
  const heads = () => t.root.querySelectorAll(".card-head");
  assert.equal(heads().length, 2);
  assert.equal(heads()[0].getAttribute("aria-expanded"), "false");
  assert.equal(heads()[1].getAttribute("aria-expanded"), "false");
  assert.equal(t.root.querySelector(".card-body"), null);

  heads()[0].dispatch({ type: "click" });
  assert.equal(heads()[0].getAttribute("aria-expanded"), "true");
  assert.equal(heads()[1].getAttribute("aria-expanded"), "false");
  assert.ok(t.root.querySelector(".card-body"));

  heads()[1].dispatch({ type: "click" });
  assert.equal(heads()[0].getAttribute("aria-expanded"), "false");
  assert.equal(heads()[1].getAttribute("aria-expanded"), "true");

  heads()[1].dispatch({ type: "click" });
  assert.equal(t.root.querySelector(".card-body"), null);
});

test("readonly_banner_and_layer_cue_follow_key_and_layer", () => {
  const t = shopOn({ key: null });
  const ro = t.root.querySelector('[data-shop="readonly"]');
  const toggle = t.root.querySelector('[data-shop="layer"]');
  const cue = t.root.querySelector('[data-shop="layer-cue"]');
  assert.equal(ro.hidden, false);
  assert.equal(toggle.hidden, true);

  t.setKey("k".repeat(24));
  assert.equal(ro.hidden, true);
  assert.equal(toggle.hidden, false);
  assert.equal(cue.textContent, "Middle (rock)");

  t.button("front").dispatch({ type: "click" });
  assert.equal(cue.textContent, "Front (foreground / glass)");
});

test("check_place_toggle_queries_fit_only_when_active", async () => {
  const t = shopOn({ key: null });
  assert.equal(t.shop.checkingFit, false);
  t.root.querySelector(".card-head").dispatch({ type: "click" });
  assert.equal(t.shop.checkingFit, false);
  const btn = t.root.querySelector('[data-shop="check-place"]');
  assert.ok(btn);
  btn.dispatch({ type: "click" });
  assert.equal(t.shop.checkingFit, true);
  await t.shop.fitAt("rock", 12, 34);
  assert.ok(t.api.gets.some((p) => p === "api/species/pocillopora_damicornis/fit?layer=rock&x=12&y=34"));
  const fitText = t.root.querySelector('[data-shop="fit"]').textContent;
  assert.ok(fitText.includes("rock 12, 34"));
});

test("animalSurfaceNearby_detects_glass_and_nearby_solid_cells", () => {
  const kinds = new Uint8Array(20 * 10);
  kinds[5 * 20 + 10] = 1; // rock at coarse (10, 5) => fine (20..21, 10..11)
  const scene = { cellsWide: 20, cellsHigh: 10, kinds };
  assert.equal(animalSurfaceNearby(scene, "glass", 0, 0), true);
  assert.equal(animalSurfaceNearby(scene, "rock", 20, 9), true);
  assert.equal(animalSurfaceNearby(scene, "rock", 8, 4), false); // away from the rock and the side panes
});

test("the_shop_offers_the_crab_and_not_on_the_glass", () => {
  const [card] = cardsOf([trochus({ name: "crab", latin: "Leptodius sp.", walks_glass: false,
    needs: { feeds_on: ["small animals", "coral polyps"] } })]);
  assert.deepEqual([card.animal, card.walksGlass, card.fitLine], [true, false, "2 / 5 heads"]);
  assert.deepEqual(filterCards([card], "coral polyps"), [card]);
  // with the toggle at Front, open water still gives the rock, never the pane (`animalPlaceAt`)
  const shop = Object.create(Shop.prototype);
  const scene = { width: 400, height: 360, faceAt: () => "water", bedY: () => 320 };
  Object.assign(shop, { layer: "front", drag: { card }, tankNow: () => ({ scene, artAt: () => ({ x: 50, y: 100 }) }) });
  assert.equal(shop.animalPlaceAt(50, 100).layer, "rock");
});

test("a_fish_is_let_into_open_water_not_set_on_a_surface", () => {
  const scene = { width: 40, height: 40, cellsWide: 10, cellsHigh: 10, kinds: new Uint8Array(100), frontKinds: new Uint8Array(100) };
  const at = waterUnder(scene, 40, 20, 20, "front");
  assert.deepEqual([at.layer, at.open], ["front", true]);
  assert.equal(waterUnder({ ...scene, kinds: new Uint8Array(100).fill(1) }, 40, 20, 20, "rock").open, false);
  assert.equal(cardsOf([{ kind: "animal", name: "gramma", latin: "Gramma loreto", swims: true }])[0].swims, true);
});
