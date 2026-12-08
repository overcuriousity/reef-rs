// The page's reading of the tank's mode and of a run-in's progress (runin.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { Pace, captionOf, durationText, modeOf, progressLines, progressOf } from "../client/js/runin.js";

const runIn = (over = {}) => ({
  step: 8 * 8640 + 100,
  mode: { RunIn: { day: 9, min_days: 14, max_days: 56, tan: 0.0021, no2: 0.0004, clear_days: 2, need_clear_days: 5, failed: false, brown: 300, brown_peak: 420, bloom_fall: 0.5, ...over } },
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

test("the_progress_reads_as_labels_and_values", () => {
  const lines = progressLines(progressOf(runIn(), 0.01));
  assert.deepEqual(lines, [
    "Run-in: day 9 (ends day 14–56)",
    "Clear days: 2 of 5",
    "Ammonia: 2.10 µmol/L (below 3)",
    "Nitrite: 0.40 µmol/L (below 1)",
    "Diatom film: 300 mg C/m²",
    "Bloom: peak 420, ends ≤ 210",
    "Ends in about 8 minutes to about 78 minutes",
  ]);
  assert.equal(progressLines(progressOf(runIn({ brown: 200 }), 0.01))[5], "Bloom: passed, peak 420");
  assert.equal(progressLines(progressOf(runIn({ brown: 0, brown_peak: 0 }), 0.01))[5], "Bloom: passed, peak 0");
  // a rule without a condition on the film (infinite share: null on the wire) shows no lines for it
  assert.equal(progressLines(progressOf(runIn({ bloom_fall: null }), 0.01)).length, 5);
  assert.equal(progressLines(progressOf(runIn({ day: 20, no2: 0.002 }), 0.01))[6], "Ends within about 60 minutes");
  assert.equal(progressLines(progressOf(runIn({ no2: 0.002 }), 0.01))[3], "Nitrite: 2.00 µmol/L (not below 1)");
  assert.ok(progressLines(progressOf(runIn({ tan: null }), null))[2].includes("none yet"));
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
