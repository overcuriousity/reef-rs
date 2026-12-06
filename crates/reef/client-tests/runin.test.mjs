// The page's reading of the tank's mode and of a run-in's progress (runin.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { Pace, captionOf, durationText, modeOf, progressLines, progressOf } from "../client/js/runin.js";

const runIn = (over = {}) => ({
  step: 8 * 8640 + 100,
  mode: { RunIn: { day: 9, min_days: 14, max_days: 56, tan: 0.0021, no2: 0.0004, clear_days: 2, need_clear_days: 5, failed: false, ...over } },
});

test("the_mode_is_read_from_a_state", () => {
  assert.equal(modeOf({ mode: "NoTank" }), "none");
  assert.equal(modeOf({ mode: "Live" }), "live");
  assert.equal(modeOf({ mode: { FastForward: { done: 1, total: 2 } } }), "ff");
  assert.equal(modeOf(runIn()), "runin");
  assert.equal(modeOf(runIn({ failed: true })), "failed");
  assert.equal(modeOf(null), "live");
});

test("everyone_is_told_what_the_tank_does", () => {
  assert.equal(captionOf({ mode: "NoTank" }), "No aquarium yet.");
  assert.equal(captionOf(runIn()), "Running in: day 9");
  assert.equal(captionOf(runIn({ failed: true })), "The run-in did not finish.");
  assert.equal(captionOf({ mode: "Live" }), "");
  assert.equal(captionOf({ mode: { FastForward: { done: 1, total: 2 } } }), "");
});

test("a_run_ins_progress_is_its_readings_and_its_ends", () => {
  const p = progressOf(runIn(), 0.01);
  assert.equal(p.day, 9);
  assert.deepEqual([p.earliest, p.latest, p.clearDays, p.needClearDays], [14, 56, 2, 5]);
  assert.ok(Math.abs(p.ammonia.value - 2.1) < 1e-9 && p.ammonia.ok && p.ammonia.limit === 3);
  assert.ok(Math.abs(p.nitrite.value - 0.4) < 1e-9 && p.nitrite.ok && p.nitrite.limit === 1);
  assert.ok(Math.abs(p.etaEarliestS - 500) < 1e-6);
  assert.ok(Math.abs(p.etaLatestS - 4700) < 1e-6);
  // no reading yet: not clear
  const first = progressOf(runIn({ tan: null, no2: null, day: 1 }), null);
  assert.deepEqual([first.ammonia.value, first.ammonia.ok, first.etaEarliestS, first.etaLatestS], [null, false, null, null]);
  // at the limit is not below it
  assert.equal(progressOf(runIn({ tan: 0.003 }), 1).ammonia.ok, false);
  // past the earliest day
  assert.equal(progressOf(runIn({ day: 20 }), 0.01).etaEarliestS, 0);
});

test("the_progress_reads_as_sentences", () => {
  const lines = progressLines(progressOf(runIn(), 0.01));
  assert.equal(lines[0], "Day 9. It can end on day 14 at the earliest and ends on day 56 at the latest.");
  assert.ok(lines[1].includes("5 days running: 2 so far"));
  assert.equal(lines[2], "Ammonia, the last day's mean: 2.10 µmol/L, below 3");
  assert.equal(lines[4], "The earliest end is in about 8 minutes, the latest in about 78 minutes.");
  assert.ok(progressLines(progressOf(runIn({ tan: null }), null))[2].includes("no reading yet"));
  assert.equal(durationText(null), "not known yet");
  assert.equal(durationText(30), "about a minute");
  assert.equal(durationText(7200), "about 2.0 hours");
});

test("the_pace_is_tank_days_per_second", () => {
  const pace = new Pace();
  assert.equal(pace.value, null);
  pace.add(1, 0);
  assert.equal(pace.value, null);
  pace.add(2, 10);
  assert.equal(pace.value, 0.1);
  // only the last half minute counts
  pace.add(3, 100);
  pace.add(13, 110);
  assert.equal(pace.value, 1);
  // a tank that went back starts the count again
  pace.add(5, 120);
  assert.equal(pace.value, null);
});
