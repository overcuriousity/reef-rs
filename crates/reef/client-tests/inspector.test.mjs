// Selecting a coral in the tank, removing it and cutting a xenia stalk (inspector.js:
// Selection, pickOf).
import { test } from "node:test";
import assert from "node:assert/strict";

import { Selection, pickOf } from "../client/js/inspector.js";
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
    ["button", { type: "button", "data-sel": "name" }],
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
  const named = [];
  let rows = ROWS;
  let stalks = STALKS;
  const sel = new Selection(bar, api, () => key, {
    rowsNow: () => rows,
    helloNow: () => HELLO,
    stalksNow: () => stalks,
    onName: (id) => named.push(id),
  });
  const part = (name) => bar.querySelector(`[data-sel="${name}"]`);
  return { doc, bar, api, sel, part, named, setRows: (r) => (rows = r), setStalks: (st) => (stalks = st) };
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

test("clicking_a_coral_selects_it", () => {
  const t = selectionOn();
  assert.ok(t.bar.hidden);
  t.sel.click({ colony: 0, stalk: null });
  assert.ok(!t.bar.hidden);
  assert.equal(t.part("name").textContent, "Pocillopora damicornis, green");
  assert.equal(t.sel.id, 4);
  assert.equal(t.sel.colonyIndex(), 0);
  // the outline follows the colony by its id when the rows change
  t.setRows([ROWS[1], ROWS[0]]);
  assert.equal(t.sel.colonyIndex(), 1);
  // the name opens the inspector's colony view
  t.part("name").click();
  assert.deepEqual(t.named, [4]);
});

test("with_the_key_remove_is_offered_and_sends_RemoveCoral_after_confirm", async () => {
  const t = selectionOn();
  t.sel.click({ colony: 2, stalk: null });
  assert.ok(!t.part("remove").hidden);
  assert.ok(t.part("cut").hidden, "a stony coral has no stalk to cut");
  t.part("remove").click();
  await settle();
  assert.deepEqual(t.doc.asked, ["Remove this coral from the aquarium?"]);
  assert.deepEqual(t.api.posts, [{ path: "api/command", body: { RemoveCoral: { id: 9 } }, key: KEY }]);
  assert.ok(t.bar.hidden, "the colony is gone: nothing is selected");
});

test("a_xenia_stalk_offers_cut_and_sends_CutStalk_with_its_index", async () => {
  const t = selectionOn();
  t.sel.click({ colony: 1, stalk: 3 });
  assert.ok(!t.part("cut").hidden);
  assert.ok(!t.part("remove").hidden);
  t.part("cut").click();
  await settle();
  assert.deepEqual(t.doc.asked, ["Cut this stalk off?"]);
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

test("without_the_key_neither_is_shown", () => {
  const t = selectionOn({ key: null });
  t.sel.click({ colony: 1, stalk: 1 });
  assert.ok(!t.bar.hidden);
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
