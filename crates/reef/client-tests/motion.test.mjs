// The corals' motion rules: motion.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { ease, leanOf, flutter, phaseOf, beatFrame, polypFrame, rowShift } from "../client/js/motion.js";
import { LEAN_SLIGHT_M_S, LEAN_STRONG_M_S, XENIA_BEATS_PER_MIN } from "../client/js/palette.js";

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
  for (const t of [0, 1, 777, 123456789]) assert.equal(flutter(0.3, 0, t), 0);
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
    let last = Math.sign(flutter(0.1, speed, 0));
    for (let t = 10; t < 4000; t += 10) {
      const s = Math.sign(flutter(0.1, speed, t));
      if (s !== 0 && last !== 0 && s !== last) flips++;
      if (s !== 0) last = s;
      assert.ok(Math.abs(flutter(0.1, speed, t)) <= 1);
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
  const f = beatFrame(0, 0.4, 0, 6);
  for (const t of [1, 1000, 59999, 123456]) assert.equal(beatFrame(0, 0.4, t, 6), f);
});

test("full_pulsing_beats_36_times_a_minute", () => {
  assert.equal(XENIA_BEATS_PER_MIN, 36);
  // phase 0, 4 frames: frame 0 at the start of a beat, a beat takes 60000 / 36 ms
  const beat = 60000 / 36;
  assert.equal(beatFrame(1, 0, 0, 4), 0);
  assert.equal(beatFrame(1, 0, beat * 0.3, 4), 1);
  assert.equal(beatFrame(1, 0, beat * 0.6, 4), 2);
  assert.equal(beatFrame(1, 0, beat * 0.9, 4), 3);
  assert.equal(beatFrame(1, 0, beat * 1.1, 4), 0);
  // half the pulse, half the beats: one beat takes twice as long
  assert.equal(beatFrame(0.5, 0, beat * 1.9, 4), 3);
  assert.equal(beatFrame(0.5, 0, beat * 2.1, 4), 0);
  // the phase shifts where in the beat a polyp is
  assert.equal(beatFrame(1, 0.5, 0, 4), 2);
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
