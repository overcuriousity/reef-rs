// The keeper's advice as the page reads it (advice.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { AdviceSource, POLL_MS, anyDue, trendArrow } from "../client/js/advice.js";
import { settle } from "./fakedom.mjs";

test("the_arrow_says_how_fast_a_reading_moves_against_its_limit", () => {
  assert.equal(trendArrow(null, 0.16), "");
  assert.equal(trendArrow(0.001, 0.16), "→");
  assert.equal(trendArrow(0.004, 0.16), "↗");
  assert.equal(trendArrow(-0.004, 0.16), "↘");
  assert.equal(trendArrow(0.02, 0.16), "↑");
  assert.equal(trendArrow(-0.02, 0.16), "↓");
});

test("advice_is_due_when_the_water_says_so", () => {
  assert.equal(anyDue(null), false);
  assert.equal(anyDue({ water: { due: false } }), false);
  assert.equal(anyDue({ water: { due: true } }), true);
});

function source() {
  let key = null;
  const calls = [];
  const timers = new Map();
  let next = 1;
  const api = { get: async (path) => (calls.push(path), { water: { due: calls.length % 2 === 1 } }) };
  const s = new AdviceSource(api, () => key, {
    setInterval: (fn, ms) => (timers.set(next, { fn, ms }), next++),
    clearInterval: (id) => timers.delete(id),
  });
  const seen = [];
  s.onChange = (a) => seen.push(a);
  return { s, calls, timers, seen, setKey: (k) => (key = k) };
}

test("nothing_is_asked_without_the_key", async () => {
  const h = source();
  h.s.keyChanged();
  await h.s.refresh();
  assert.deepEqual(h.calls, []);
  assert.equal(h.timers.size, 0);
});

test("nothing_is_asked_without_a_live_tank", async () => {
  const h = source();
  h.setKey("k");
  h.s.keyChanged();
  await h.s.refresh();
  assert.deepEqual(h.calls, [], "no frame yet: no tank known");
  h.s.frame({ mode: "Live" });
  await settle();
  assert.deepEqual(h.calls, ["api/advice"]);
  // the tank is gone (the stream says there is none)
  h.s.frame(null);
  assert.equal(h.timers.size, 0);
  await h.s.refresh();
  assert.equal(h.calls.length, 1);
});

test("the_key_starts_the_reading_every_five_minutes", async () => {
  const h = source();
  assert.equal(POLL_MS, 300000);
  h.s.frame({ mode: "Live" });
  h.setKey("k");
  h.s.keyChanged();
  await settle();
  assert.deepEqual(h.calls, ["api/advice"]);
  assert.deepEqual([...h.timers.values()].map((t) => t.ms), [POLL_MS]);
  assert.deepEqual(h.s.latest, { water: { due: true } });
  // forgetting the key stops it and clears what was read
  h.setKey(null);
  h.s.keyChanged();
  assert.equal(h.timers.size, 0);
  assert.equal(h.s.latest, null);
  assert.equal(h.seen[h.seen.length - 1], null);
});

test("a_fast_forward_pauses_the_reading_and_its_end_reads_once", async () => {
  const h = source();
  h.s.frame({ mode: "Live" });
  h.setKey("k");
  h.s.keyChanged();
  await settle();
  h.s.frame({ mode: { FastForward: { done: 1, total: 8640 } } });
  assert.equal(h.timers.size, 0);
  await h.s.refresh();
  assert.equal(h.calls.length, 1, "not while it runs");
  h.s.frame({ mode: { FastForward: { done: 2, total: 8640 } } });
  h.s.frame({ mode: "Live" });
  await settle();
  assert.equal(h.calls.length, 2);
  assert.equal(h.timers.size, 1);
});
