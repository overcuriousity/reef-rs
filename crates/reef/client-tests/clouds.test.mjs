// Clouds passing the sun: clouds.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { CLOUD_DEPTH, CLOUD_SPEED_PX, cloudCover, cloudRow, cloudStrength } from "../client/js/clouds.js";

test("the_cover_lies_between_clear_and_full_and_has_both", () => {
  let clear = 0;
  let cloudy = 0;
  for (let t = 0; t < 1800; t += 7) {
    for (let x = 0; x < 2000; x += 13) {
      const c = cloudCover(x, t, 7);
      assert.ok(c >= 0 && c <= 1, `${c}`);
      if (c === 0) clear++;
      if (c > 0.9) cloudy++;
    }
  }
  assert.ok(clear > 0 && cloudy > 0, `clear ${clear}, cloudy ${cloudy}`);
});

test("the_cover_changes_slowly", () => {
  // from one tenth of a second to the next, and from one art pixel to the next, by little
  for (let t = 0; t < 600; t += 3.1) {
    for (let x = 0; x < 1000; x += 17) {
      assert.ok(Math.abs(cloudCover(x, t + 0.1, 3) - cloudCover(x, t, 3)) < 0.12, `t ${t}, x ${x}`);
      assert.ok(Math.abs(cloudCover(x + 1, t, 3) - cloudCover(x, t, 3)) < 0.08, `t ${t}, x ${x}`);
    }
  }
});

test("the_pattern_drifts_along_the_tank", () => {
  // over a few seconds the big clouds have moved on by about the drift, not stood still
  const seed = 11;
  let still = 0;
  let moved = 0;
  for (let x = 0; x < 3000; x += 5) {
    still += Math.abs(cloudCover(x, 10, seed) - cloudCover(x, 0, seed));
    moved += Math.abs(cloudCover(x + 10 * CLOUD_SPEED_PX, 10, seed) - cloudCover(x, 0, seed));
  }
  assert.ok(moved < still, `following the drift ${moved}, standing still ${still}`);
});

test("clouds_only_darken_and_not_at_night", () => {
  assert.equal(cloudStrength(0), 0);
  assert.equal(cloudStrength(0.02), 0, "moonlight");
  assert.equal(cloudStrength(1), 1);
  assert.ok(cloudStrength(0.15) > 0 && cloudStrength(0.15) < 1);
  const rgba = new Uint8ClampedArray(4 * 300);
  for (const t of [0, 100, 1000]) {
    cloudRow(rgba, 300, t, 5, 1);
    for (let i = 0; i < 300; i++) {
      const g = rgba[4 * i];
      assert.ok(g <= 255 && g >= Math.floor(255 * (1 - CLOUD_DEPTH)), `${g}`);
      assert.equal(rgba[4 * i + 1], g);
      assert.equal(rgba[4 * i + 3], 255);
    }
    cloudRow(rgba, 300, t, 5, 0);
    assert.ok(rgba.every((v) => v === 255), "no strength, no dimming");
  }
});
