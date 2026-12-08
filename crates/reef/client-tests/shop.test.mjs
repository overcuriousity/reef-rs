// The shop's cards, the network a frag comes with, the fit while dragging, and the command (shop.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { DragFit, Shop, addCoralOf, brainOf, cardsOf, placeUnder, verdictWords } from "../client/js/shop.js";
import { Scene } from "../client/js/scene.js";
import { DEPTH, project, unproject } from "../client/js/projection.js";
import { FakeDocument, build, settle } from "./fakedom.mjs";

const pocillopora = (over = {}) => ({
  name: "pocillopora_damicornis",
  latin: "Pocillopora damicornis",
  origin: "Indo-Pacific reefs",
  forms: [{ name: "pink" }, { name: "green" }],
  needs: { par_min: 104.2, par_stress: 314, flow_min: 0.118, temp_max_c: 30, feeds_on: ["particles", "drifting microbes"] },
  places: { standable: 900, lit: 300, swept: 500, both: 212 },
  stock: 16,
  ...over,
});

test("a_card_per_species_and_colour_form", () => {
  const cards = cardsOf([pocillopora(), { ...pocillopora(), name: "pulsing_xenia", latin: "Xenia sp.", forms: [{ name: "cream" }], stock: 0 }]);
  assert.deepEqual(cards.map((c) => `${c.species}/${c.form}`),
    ["pocillopora_damicornis/pink", "pocillopora_damicornis/green", "pulsing_xenia/cream"]);
  assert.equal(cards[0].latin, cards[1].latin);
  assert.equal(cards[0].title, "Pocillopora damicornis, pink");
  assert.equal(cards[0].portrait, "pocillopora_pink_portrait.png");
  assert.equal(cards[2].portrait, "xenia_cream_portrait.png");
  assert.deepEqual(cards[0].needs, [
    "Light: ≥ 104 µmol; stress > 314",
    "Current: ≥ 0.12 m/s",
    "Temperature: ≤ 30 °C",
    "Food: particles and drifting microbes",
  ]);
  assert.equal(cards[0].fitLine, "Places: 212");
  assert.deepEqual([cards[0].stock, cards[2].stock], [16, 0]);
});

test("a_card_says_why_no_place_suits", () => {
  const line = (places) => cardsOf([pocillopora({ places })])[0].fitLine;
  assert.equal(line({ standable: 0, lit: 0, swept: 0, both: 0 }), "Places: 0 (no footing)");
  assert.equal(line({ standable: 9, lit: 0, swept: 4, both: 0 }), "Places: 0 (light)");
  assert.equal(line({ standable: 9, lit: 3, swept: 0, both: 0 }), "Places: 0 (current)");
  assert.equal(line({ standable: 9, lit: 3, swept: 4, both: 0 }), "Places: 0 (light and current)");
  assert.equal(line({ standable: 9, lit: 3, swept: 4, both: 1 }), "Places: 1");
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
    protocol: 7, cell_mm: 6, cfg: { length_cells: W, depth_m: 0.54, seed: 7 }, width: W, height: H,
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

const CARD = { species: "pocillopora_damicornis", form: "pink", title: "Pocillopora damicornis, pink", latin: "",
  origin: "", needs: [], fitLine: "", stock: 0, portrait: null };

const SNAPPED = {
  snapped: { layer: "rock", x: 150, y: 104 },
  cells: [[150, 104], [151, 104], [150, 103]],
  stalks: [],
  tips: [{ x: 150, y: 100, dir: 0 }],
  can_place: true, reason: null, light: "ok", flow: "too little",
};
const NOTHING = { snapped: null, cells: [], stalks: [], tips: [], can_place: false, reason: "no", light: "ok", flow: "ok" };

// A shop panel on a fake page, a tank 800 x 360 art pixels at one CSS pixel each (the rock
// layer's fine cell under the pointer is the place), and an api whose answers the test gives.
function shopOn({ key = "k".repeat(24) } = {}) {
  const doc = new FakeDocument();
  const root = build(doc, ["section", { id: "shop" }, ["p", { "data-shop": "result" }], ["p", { "data-shop": "note" }],
    ["div", { "data-shop": "cards" }]]);
  doc.body.append(root);
  const api = {
    fits: [],
    posts: [],
    refuse: null,
    fit(name, layer, x, y) {
      return new Promise((resolve) => this.fits.push({ name, layer, x, y, resolve }));
    },
    post(path, body, k) {
      this.posts.push({ path, body, key: k });
      return this.refuse ? Promise.reject(this.refuse) : Promise.resolve({ step: 1, saved: false });
    },
    get: async () => [],
  };
  const tank = {
    artAt: (x, y) => (x >= 0 && x < 800 && y >= 0 && y < 360 ? { x, y } : null),
    placeOf: (art) => ({ layer: "rock", x: Math.floor(art.x / 2), y: Math.floor(art.y / 2) }),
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
  const shop = new Shop(root, api, "shop/", () => key, () => tank, { gapMs: 0, setTimeout: () => 0 });
  shop.open = true;
  shop.cards = [CARD];
  shop.render();
  const card = root.querySelector(".card");
  const at = (type) => (x, y) => card.dispatch({ type, clientX: x, clientY: y, pointerId: 1, button: 0, isPrimary: true });
  const label = () => doc.body.querySelector(".ghost-label");
  return { doc, root, api, tank, shop, card, down: at("pointerdown"), move: at("pointermove"), up: at("pointerup"), label };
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
  // over the tank, the place is asked
  t.move(300, 200);
  assert.deepEqual(t.api.fits.map((f) => [f.name, f.layer, f.x, f.y]), [["pocillopora_damicornis", "rock", 150, 100]]);
});

test("a_click_without_movement_does_not_start_placing", async () => {
  const t = shopOn();
  t.down(900, 50);
  t.move(902, 52);
  t.up(902, 52);
  await settle();
  assert.ok(!t.shop.placing);
  assert.ok(!t.root.classList.contains("away"));
  assert.deepEqual([t.api.fits.length, t.api.posts.length, t.tank.ghosts.length], [0, 0, 0]);
});

test("the_ghost_is_the_frags_cells_at_the_snapped_place", async () => {
  const t = shopOn();
  t.down(900, 50);
  t.move(300, 200);
  t.api.fits[0].resolve(SNAPPED);
  await settle();
  assert.deepEqual(t.tank.shownGhost, {
    layer: "rock", cells: SNAPPED.cells, stalks: SNAPPED.stalks, tips: SNAPPED.tips, grey: false, form: "pink",
  });
  assert.equal(t.label().textContent, "light good, current weak");
  assert.ok(!t.label().hidden);
});

test("where_nothing_fits_the_ghost_is_grey_and_a_drop_places_nothing", async () => {
  const t = shopOn();
  t.down(900, 50);
  t.move(300, 200);
  t.api.fits[0].resolve(NOTHING);
  await settle();
  const ghost = t.tank.shownGhost;
  assert.equal(ghost.grey, true);
  assert.equal(ghost.layer, "rock");
  assert.ok(ghost.cells.length > 0, "a frag's shape all the same");
  // it stands at the pointer's own place: its foot is the place's fine cell
  assert.ok(ghost.cells.some(([x, y]) => x === 150 && y === 100), JSON.stringify(ghost.cells));
  assert.equal(t.label().textContent, "no room here");
  // it follows the pointer
  t.move(310, 200);
  assert.ok(t.tank.shownGhost.cells.some(([x, y]) => x === 155 && y === 100));
  t.up(310, 200);
  await settle();
  assert.equal(t.api.posts.length, 0, "no AddCoral is sent");
  assert.ok(!t.root.classList.contains("away"), "the shop comes back");
  assert.equal(t.tank.shownGhost, null);
});

test("letting_go_places_at_the_snapped_place", async () => {
  const t = shopOn();
  t.down(900, 50);
  t.move(300, 200);
  t.api.fits[0].resolve(SNAPPED);
  await settle();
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
  t.down(900, 50);
  t.move(300, 200);
  t.api.fits[0].resolve(SNAPPED);
  await settle();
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
  t.down(900, 50);
  t.move(300, 200);
  t.api.fits[0].resolve(SNAPPED);
  await settle();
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
  t.down(900, 50);
  t.move(300, 200);
  t.api.fits[0].resolve(SNAPPED);
  await settle();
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
  assert.deepEqual([t.api.fits.length, t.api.posts.length], [0, 0]);
  assert.equal(t.root.querySelector(".frag"), null, "no Take a frag button");
});

test("a_drop_where_the_place_is_not_yet_judged_sets_nothing", async () => {
  const t = shopOn();
  t.down(900, 50);
  t.move(300, 200);
  t.api.fits[0].resolve(SNAPPED);
  await settle();
  // the pointer moves on and lets go before the server has judged the new place
  t.move(500, 300);
  t.up(500, 300);
  await settle();
  assert.equal(t.api.posts.length, 0, "the frag is not set at the place left behind");
  assert.equal(t.label().textContent, "not judged");
});

test("the_cards_are_not_rebuilt_under_a_drag", async () => {
  const t = shopOn();
  t.down(900, 50);
  t.move(300, 200);
  t.shop.render();
  assert.equal(t.root.querySelector(".card"), t.card, "the card dragged stays");
  t.api.fits[0].resolve(NOTHING);
  await settle();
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
  t.down(900, 50);
  t.move(300, 200);
  t.api.fits[0].resolve(SNAPPED);
  await settle();
  t.up(300, 200);
  await settle();
  t.api.refuse = { status: 401, text: "" };
  t.down(900, 50);
  t.move(300, 200);
  t.api.fits[1].resolve(SNAPPED);
  await settle();
  t.up(300, 200);
  await settle();
  assert.deepEqual(told, ["accepted", 401]);
});
