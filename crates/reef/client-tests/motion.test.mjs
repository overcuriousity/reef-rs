// The corals' motion rules: motion.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { ease, leanOf, flutter, phaseOf, beatFrame, polypFrame, rowShift, restShare, beatClock, closeDepth } from "../client/js/motion.js";
import { LEAN_SLIGHT_M_S, LEAN_STRONG_M_S, XENIA_BEATS_PER_MIN, XENIA_REST_MOST } from "../client/js/palette.js";
import { crownLayout, polypOpenness } from "../client/js/xenia.js";

test("ease is linear and held at both ends", () => {
  assert.equal(ease(0, 10, 0, 100), 0);
  assert.equal(ease(0, 10, 50, 100), 5);
  assert.equal(ease(0, 10, 100, 100), 10);
  assert.equal(ease(0, 10, 500, 100), 10);
  assert.equal(ease(0, 10, -5, 100), 0);
});

test("no_current_no_lean", () => {
  assert.deepEqual(leanOf(0), { strip: "upright", mirrored: false });
  assert.equal(leanOf(LEAN_SLIGHT_M_S).strip, "slight");
  assert.equal(leanOf(LEAN_STRONG_M_S).strip, "strong");
  assert.equal(leanOf(LEAN_SLIGHT_M_S * 0.99).strip, "upright");
  for (const t of [0, 1, 777, 123456789]) assert.equal(flutter(0.3, t, 0), 0);
});

test("a_current_to_the_left_mirrors", () => {
  assert.deepEqual(leanOf(-0.1), { strip: "slight", mirrored: true });
  assert.deepEqual(leanOf(0.1), { strip: "slight", mirrored: false });
  assert.deepEqual(leanOf(-0.5), { strip: "strong", mirrored: true });
  assert.equal(leanOf(-0.01).mirrored, false);
});

test("flutter stays within -1 to 1 and is quicker in faster water", () => {
  const swing = (speed) => {
    let flips = 0;
    let last = 0;
    for (let t = 0; t < 4000; t += 10) {
      // flutter time of a steady current: speed x time
      const v = flutter(0.1, speed * t, speed);
      assert.ok(Math.abs(v) <= 1);
      const s = Math.sign(v);
      if (s !== 0 && last !== 0 && s !== last) flips++;
      if (s !== 0) last = s;
    }
    return flips;
  };
  assert.ok(swing(0.4) > swing(0.1));
});

test("phaseOf is fixed per cell and spread over 0 to 1", () => {
  assert.equal(phaseOf(5, 9), phaseOf(5, 9));
  const seen = new Set();
  for (let x = 0; x < 20; x++) {
    const p = phaseOf(x, 3);
    assert.ok(p >= 0 && p < 1);
    seen.add(p);
  }
  assert.equal(seen.size, 20);
});

test("still_xenia_does_not_beat", () => {
  // pulse 0 adds no beat time: the same beat time, the same frame
  const f = beatFrame(1234, 0.4, 6);
  assert.equal(beatFrame(1234, 0.4, 6), f);
  assert.equal(beatFrame(0, 0.4, 6), Math.floor(0.4 * 6));
});

test("full_pulsing_beats_36_times_a_minute", () => {
  assert.equal(XENIA_BEATS_PER_MIN, 36);
  // phase 0, 4 frames: frame 0 at the start of a beat, a beat takes 60000 / 36 ms of beat time
  const beat = 60000 / 36;
  assert.equal(beatFrame(0, 0, 4), 0);
  assert.equal(beatFrame(beat * 0.3, 0, 4), 1);
  assert.equal(beatFrame(beat * 0.6, 0, 4), 2);
  assert.equal(beatFrame(beat * 0.9, 0, 4), 3);
  assert.equal(beatFrame(beat * 1.1, 0, 4), 0);
  // 36 beats in a minute of beat time
  let wraps = 0;
  let prev = beatFrame(0, 0, 4);
  for (let t = 1; t <= 60000; t++) {
    const f = beatFrame(t, 0, 4);
    if (f < prev) wraps++;
    prev = f;
  }
  assert.equal(wraps, 36);
  // the phase shifts where in the beat a polyp is
  assert.equal(beatFrame(0, 0.5, 4), 2);
});

test("the_polyp_frame_follows_the_extension", () => {
  assert.equal(polypFrame(0, 5), 0);
  assert.equal(polypFrame(1, 5), 4);
  assert.equal(polypFrame(0.5, 5), 2);
  assert.equal(polypFrame(-1, 5), 0);
  assert.equal(polypFrame(2, 5), 4);
});

test("rows shift by whole pixels, none at the foot, most at the top", () => {
  assert.equal(rowShift(0, 8, 3), 0);
  assert.equal(rowShift(7, 8, 3), 3);
  assert.equal(rowShift(7, 8, -3), -3);
  assert.equal(rowShift(4, 8, 3), 2);
  assert.equal(rowShift(3, 8, 0), 0);
  assert.equal(rowShift(0, 1, 3), 0);
  assert.ok(Object.is(rowShift(0, 8, -3), 0));
});

test("a weaker pulse rests more and closes less, and the beats it keeps come at the pulse's rate", () => {
  assert.equal(restShare(1), 0);
  assert.equal(restShare(0), XENIA_REST_MOST);
  assert.equal(closeDepth(1), 1);
  assert.equal(closeDepth(0), 0);
  assert.ok(closeDepth(0.25) < closeDepth(0.5));
  assert.equal(beatClock(0), 0);
  assert.equal(beatClock(1), 1);
  for (const q of [0.1, 0.39, 0.7]) {
    // beats kept a unit of time: the clock's beats less those rested through
    assert.ok(Math.abs(beatClock(q) * (1 - restShare(q)) - q) < 1e-12, `pulse ${q}`);
  }
});

test("a xenia polyp beats on its own: it rests through some beats at a weak pulse and never repeats the crown", () => {
  const crown = crownLayout(10, 77, 0.06);
  assert.ok(new Set(crown.map((p) => p.rate)).size === 10, "every polyp has its own rate");
  const p = crown[0];
  // at full pulse it closes to a fist in every beat
  for (let n = 0; n < 50; n++) {
    let least = 1;
    for (let k = 0; k < 20; k++) least = Math.min(least, polypOpenness(p, (n + k / 20 - p.phase) / p.rate, 0, 1));
    assert.ok(least < 0.05, `beat ${n} closes to ${least}`);
  }
  // at a weak pulse: some beats rested through (held open), the others shallow
  const rest = restShare(0.2), depth = closeDepth(0.2);
  let rested = 0, deepest = 1;
  for (let n = 0; n < 200; n++) {
    let least = 1;
    for (let k = 0; k < 20; k++) least = Math.min(least, polypOpenness(p, (n + k / 20 - p.phase) / p.rate, rest, depth));
    if (least === 1) rested++;
    deepest = Math.min(deepest, least);
  }
  assert.ok(rested > 0.3 * 200 && rested < 0.7 * 200, `${rested} of 200 beats rested (share ${rest})`);
  assert.ok(Math.abs(deepest - (1 - depth)) < 0.05, `closes to ${deepest}, not to a fist`);
  // the crown one beat later is not the crown now
  const look = (beats) => crown.map((q) => Math.round(polypOpenness(q, beats, 0, 1) * 16)).join();
  assert.notEqual(look(3.3), look(4.3));
});

test("at pulse 0 a polyp is held open whatever its beat", () => {
  for (const p of crownLayout(6, 5, 0.06)) for (const b of [0, 0.2, 7.9]) assert.equal(polypOpenness(p, b, restShare(0), closeDepth(0)), 1);
});
