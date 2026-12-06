// The shop's cards, the network a frag comes with, the fit while dragging, and the command (shop.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { DragFit, addCoralOf, brainOf, cardsOf, fitWords } from "../client/js/shop.js";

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
    "Light: at least 104 µmol photons at noon, stress above 314",
    "Current: at least 0.12 m/s",
    "Temperature: at most 30 °C",
    "Food: particles and drifting microbes",
  ]);
  assert.equal(cards[0].fitLine, "212 places suit it");
  assert.deepEqual([cards[0].stock, cards[2].stock], [16, 0]);
});

test("a_card_says_why_no_place_suits", () => {
  const line = (places) => cardsOf([pocillopora({ places })])[0].fitLine;
  assert.equal(line({ standable: 0, lit: 0, swept: 0, both: 0 }), "No place suits it: there is nowhere for a frag to stand");
  assert.equal(line({ standable: 9, lit: 0, swept: 4, both: 0 }), "No place suits it: no place has the light it needs");
  assert.equal(line({ standable: 9, lit: 3, swept: 0, both: 0 }), "No place suits it: no place has the current it needs");
  assert.equal(line({ standable: 9, lit: 3, swept: 4, both: 0 }), "No place suits it: no place has both the light and the current it needs");
  assert.equal(line({ standable: 9, lit: 3, swept: 4, both: 1 }), "1 place suits it");
});

test("a_frag_comes_with_a_network_of_the_stock", () => {
  assert.equal(brainOf(0, () => 0.5), "Naive");
  assert.equal(brainOf(undefined, () => 0.5), "Naive");
  assert.deepEqual(brainOf(16, () => 0.99), { Stock: 15 });
  assert.deepEqual(brainOf(16, () => 0), { Stock: 0 });
  assert.deepEqual(brainOf(16, () => 1), { Stock: 15 }, "never past the stock");
});

test("a_place_is_judged_in_words", () => {
  assert.equal(fitWords({ can_place: true, light: "ok", flow: "too little" }),
    "A frag can stand here. Light: right. Current: too little.");
  assert.equal(fitWords({ can_place: true, light: "too much", flow: "ok" }),
    "A frag can stand here. Light: too much. Current: right.");
  assert.equal(fitWords({ can_place: false, reason: "the cell is rock" }), "A frag cannot stand here: the cell is rock.");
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
