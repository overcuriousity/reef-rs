// The Fast forward panel (fastforward.js): days, feeding, water change, what it starts.
import { test } from "node:test";
import assert from "node:assert/strict";

import { FastForward, estimate, fastForwardBody } from "../client/js/fastforward.js";
import { FakeDocument, build, settle } from "./fakedom.mjs";

test("the_body_holds_the_choices", () => {
  assert.deepEqual(fastForwardBody({ days: 7, feeding: "livestock", water: "due" }), { days: 7, feeding: "livestock", water: "due" });
  assert.deepEqual(fastForwardBody({ days: 2, feeding: "feeder", water: "changer" }), { days: 2, feeding: "feeder", water: "changer" });
  assert.deepEqual(fastForwardBody({ days: 1, feeding: "none", water: "none" }), { days: 1, feeding: "none", water: "none" });
  assert.deepEqual(fastForwardBody({ days: 3, feeding: "livestock", water: "custom", everyDays: "7", percent: "15" }),
    { days: 3, feeding: "livestock", water: { every_days: 7, fraction: 0.15 } });
});

test("days_are_whole_and_one_or_more", () => {
  for (const days of [0, 1.5, NaN, -2]) assert.throws(() => fastForwardBody({ days, feeding: "none", water: "none" }), /days/);
  assert.throws(() => fastForwardBody({ days: 1, feeding: "none", water: "custom", everyDays: "", percent: "10" }), /every/);
});

const ADVICE = { feeding: { suggested_g_day: 0.15 } };
const EQUIPMENT = { feeder: { times_s: [32400, 64800], grams: 0.075 }, changer: { every_days: 7, fraction: 0.1 } };

test("what_a_run_will_use_is_estimated", () => {
  const e = (choice) => estimate({ advice: ADVICE, equipment: EQUIPMENT, ...choice });
  assert.ok(Math.abs(e({ days: 7, feeding: "livestock", water: "due" }).foodG - 1.05) < 1e-12);
  assert.ok(Math.abs(e({ days: 7, feeding: "feeder", water: "none" }).foodG - 1.05) < 1e-12);
  assert.equal(e({ days: 7, feeding: "none", water: "none" }).foodG, 0);
  assert.equal(e({ days: 30, feeding: "none", water: "changer" }).changes, 4);
  assert.equal(e({ days: 30, feeding: "none", water: "custom", everyDays: "10", percent: "20" }).changes, 3);
  assert.equal(e({ days: 30, feeding: "none", water: "due" }).changes, null);
  assert.equal(e({ days: 30, feeding: "none", water: "none" }).changes, 0);
  assert.equal(estimate({ advice: null, equipment: null, days: 7, feeding: "livestock", water: "none" }).foodG, null);
});

function panelOn() {
  const doc = new FakeDocument();
  const root = build(doc, ["section", { id: "fastforward" }, ["div", { "data-ff": "body" }], ["p", { "data-ff": "result" }]]);
  doc.body.append(root);
  const posts = [];
  const api = { post: async (path, body, key) => (posts.push([path, body, key]), { days: body.days }), get: async () => EQUIPMENT };
  const ff = new FastForward(root, api, () => "k".repeat(24), () => {}, { latest: ADVICE, refresh() {} });
  ff.show(ADVICE, EQUIPMENT);
  const q = (name) => root.querySelector(`[data-ff="${name}"]`);
  const radio = (name, value) => root.querySelector(`input[name="${name}"][value="${value}"]`);
  return { doc, root, ff, posts, q, radio };
}

test("choosing_every_opens_its_fields", () => {
  const p = panelOn();
  assert.equal(p.q("every").disabled, true);
  p.radio("water", "custom").checked = true;
  p.radio("water", "custom").dispatch({ type: "change" });
  assert.equal(p.q("every").disabled, false);
  assert.equal(p.q("pct").disabled, false);
  p.q("pct").value = "0";
  p.q("pct").dispatch({ type: "input" });
  assert.equal(p.q("changes").textContent, "0", "pct input recomputes estimate");
});

test("start_sends_the_choices", async () => {
  const p = panelOn();
  p.root.querySelector('[data-days="14"]').click();
  assert.equal(p.q("days").value, "14");
  assert.equal(p.q("start").textContent, "Start 14 days");
  p.radio("feed", "feeder").checked = true;
  p.radio("feed", "livestock").checked = false;
  p.radio("feed", "feeder").dispatch({ type: "change" });
  p.q("start").click();
  await settle();
  assert.deepEqual(p.posts, [["api/fast-forward", { days: 14, feeding: "feeder", water: "due" }, "k".repeat(24)]]);
  assert.equal(p.doc.asked.length, 1, "it asks first");
});

test("nothing_starts_when_not_confirmed", async () => {
  const p = panelOn();
  p.doc.answer = false;
  p.q("start").click();
  await settle();
  assert.deepEqual(p.posts, []);
});

test("a_running_fast_forward_shows_its_progress", () => {
  const p = panelOn();
  p.ff.frame({ mode: { FastForward: { done: 8640 * 3, total: 8640 * 7 } }, readings: { no3: 0.152 } });
  assert.equal(p.q("running").hidden, false);
  assert.equal(p.q("fields").disabled, true);
  assert.equal(p.q("progress").textContent, "Day 3 of 7");
  assert.equal(p.q("no3").textContent, "nitrate 152 µmol/L");
  p.ff.frame({ mode: "Live", readings: {} });
  assert.equal(p.q("running").hidden, true);
  assert.equal(p.q("fields").disabled, false);
});

test("a_changer_that_changes_no_water_counts_no_changes", () => {
  const equipment = { feeder: { times_s: [], grams: 0 }, changer: { every_days: 7, fraction: 0 } };
  assert.equal(estimate({ days: 30, feeding: "none", water: "changer", equipment }).changes, 0);
  assert.equal(estimate({ days: 30, feeding: "none", water: "custom", everyDays: "10", percent: "0" }).changes, 0);
});
