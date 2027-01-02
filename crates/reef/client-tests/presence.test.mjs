// Where the key holder stands at the glass: presence.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { MOVED_MS, Presence, SAME_MS } from "../client/js/presence.js";

const made = () => {
  const t = { ms: 0, sent: [], timers: [] };
  t.p = new Presence((at) => t.sent.push([t.ms, at.x, at.y]), {
    now: () => t.ms,
    setTimeout: (fn, ms) => t.timers.push({ at: t.ms + ms, fn }),
  });
  t.go = (ms) => {
    t.ms = ms;
    for (const due of t.timers.filter((k) => k.at <= ms)) {
      t.timers.splice(t.timers.indexOf(due), 1);
      due.fn();
    }
  };
  return t;
};

test("the first place is told at once, the last of many moves once its time has come", () => {
  const t = made();
  t.p.at(5, 5);
  t.go(1000);
  t.p.at(50, 5);
  t.go(2000);
  t.p.at(90, 8);
  assert.deepEqual(t.sent, [[0, 5, 5]]);
  assert.equal(t.timers.length, 1);
  t.go(MOVED_MS);
  assert.deepEqual(t.sent, [[0, 5, 5], [MOVED_MS, 90, 8]]);
});

test("much the same place is told again only later, and a still pointer not at all", () => {
  const t = made();
  t.p.at(5, 5);
  t.go(SAME_MS - 1);
  t.p.at(8, 5);
  t.go(SAME_MS);
  assert.equal(t.sent.length, 1);
  t.p.at(8, 5);
  assert.deepEqual(t.sent[1], [SAME_MS, 8, 5]);
  t.go(10 * SAME_MS);
  assert.equal(t.sent.length, 2);
});

test("a move away and back leaves nothing to tell", () => {
  const t = made();
  t.p.at(5, 5);
  t.p.at(80, 5);
  t.p.at(6, 5);
  t.go(MOVED_MS);
  assert.equal(t.sent.length, 1);
});
