// Fitting the tank to a screen, panning and drifting: fit.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { fit, Pan, DRIFT_ART_PX_PER_S, DRAG_PAUSE_S } from "../client/js/fit.js";

// the reference tank: 432 cells, 2 art pixels each
const TANK_W = 864;

test("the_common_heights_divide_evenly", () => {
  for (const [h, scale] of [[720, 2], [1080, 3], [1440, 4], [2160, 6]]) {
    const f = fit(Math.round((h * 16) / 9), h, TANK_W, 1);
    assert.equal(f.scale, scale, `${h}`);
    assert.equal(f.above, 0, `${h}`);
    assert.equal(f.below, 0, `${h}`);
    assert.equal(f.tankTop, 0, `${h}`);
  }
});

test("a_leftover_is_split_one_third_above", () => {
  const f = fit(1600, 900, TANK_W, 1);
  assert.equal(f.scale, 2);
  assert.equal(f.above, 60);
  assert.equal(f.below, 120);
  assert.equal(f.tankTop, 60);
  // a leftover that is no multiple of three: whole pixels, and nothing is lost
  const g = fit(1366, 768, TANK_W, 1);
  assert.equal(g.scale, 2);
  assert.equal(g.above, 16);
  assert.equal(g.below, 32);
  const odd = fit(1000, 730, TANK_W, 1);
  assert.equal(odd.above, 3);
  assert.equal(odd.below, 7);
  assert.equal(odd.above + 360 * odd.scale + odd.below, 730);
});

test("a_tiny_screen_still_gets_scale_one", () => {
  const f = fit(400, 300, TANK_W, 1);
  assert.equal(f.scale, 1);
  assert.equal(f.above, 0);
  assert.equal(f.below, 0);
  // the tank is taller than the screen: its middle is shown
  assert.equal(f.tankTop, -30);
  assert.equal(f.viewW, 400);
  assert.equal(f.maxPan, 464);
});

test("a_narrow_screen_can_pan", () => {
  const f = fit(390, 844, TANK_W, 3);
  assert.equal(f.scale, 7);
  // 2532 device pixels high: 12 left over
  assert.equal(f.above, 4);
  assert.equal(f.below, 8);
  // 1170 device pixels wide: 167 whole art pixels, one device pixel over
  assert.equal(f.viewW, 167);
  assert.equal(f.maxPan, TANK_W - 167);
  assert.ok(f.maxPan > 0);
  assert.equal(f.tankLeft, 0);
});

test("a_wide_screen_cannot", () => {
  const f = fit(3840, 1080, TANK_W, 1);
  assert.equal(f.scale, 3);
  assert.equal(f.viewW, TANK_W);
  assert.equal(f.maxPan, 0);
  // centred in the room
  assert.equal(f.tankLeft, (3840 - 3 * TANK_W) / 2);
});

test("a_ratio_that_is_not_whole_still_gives_whole_device_pixels", () => {
  // 1280 × 720 CSS pixels at 1.5: 1920 × 1080 device pixels
  const f = fit(1280, 720, TANK_W, 1.5);
  assert.equal(f.scale, 3);
  assert.equal(f.above + f.below, 0);
  assert.equal(f.viewW, 640);
  // 1366 × 768 at 1.25: 1708 × 960 device pixels (1707.5 rounded)
  const g = fit(1366, 768, TANK_W, 1.25);
  assert.equal(g.scale, 2);
  for (const v of Object.values(g)) assert.ok(Number.isInteger(v), JSON.stringify(g));
  assert.equal(g.above + 720 + g.below, 960);
});

test("the_drift_turns_round_at_the_ends", () => {
  const pan = new Pan(10);
  assert.equal(pan.offset, 5);
  pan.tick(1);
  assert.equal(pan.offset, 5 + DRIFT_ART_PX_PER_S);
  // 5 + 4 × 2 = 13: turned round at 10, back to 7
  pan.tick(1);
  assert.equal(pan.offset, 7);
  // 7 − 8 = −1: turned round at 0, forward to 1
  pan.tick(2);
  assert.equal(pan.offset, 1);
  // a long time away: still inside the tank
  pan.tick(1000.3);
  assert.ok(pan.offset >= 0 && pan.offset <= 10);
  // nothing to pan
  const still = new Pan(0);
  still.tick(5);
  still.drag(3);
  assert.equal(still.offset, 0);
});

test("a_drag_pauses_the_drift_for_twenty_seconds", () => {
  const pan = new Pan(400);
  assert.equal(pan.offset, 200);
  // the picture is pulled 30 art pixels to the right: the view moves 30 to the left
  pan.drag(30);
  assert.equal(pan.offset, 170);
  pan.tick(DRAG_PAUSE_S - 0.5);
  assert.equal(pan.offset, 170);
  // half a second of pause left, then one second of drift, in the direction it had
  pan.tick(1.5);
  assert.equal(pan.offset, 174);
  // a drag stops at the ends
  pan.drag(1000);
  assert.equal(pan.offset, 0);
  pan.drag(-1000);
  assert.equal(pan.offset, 400);
  // every drag starts the pause again
  pan.tick(19);
  pan.drag(0);
  pan.tick(19);
  assert.equal(pan.offset, 400);
});

test("the_offset_is_always_whole", () => {
  const pan = new Pan(301);
  assert.ok(Number.isInteger(pan.offset));
  for (let i = 0; i < 500; i++) {
    pan.tick(0.0167);
    assert.ok(Number.isInteger(pan.offset), `${pan.offset}`);
  }
  for (const dx of [0.3, -7.77, 1 / 3, 2.5]) {
    pan.drag(dx);
    assert.ok(Number.isInteger(pan.offset), `${pan.offset}`);
  }
  // many small drags add up
  const slow = new Pan(100);
  for (let i = 0; i < 10; i++) slow.drag(-0.3);
  assert.equal(slow.offset, 53);
});

test("a_new_width_keeps_the_place", () => {
  const pan = new Pan(400);
  pan.drag(-100);
  assert.equal(pan.offset, 300);
  pan.resize(250);
  assert.equal(pan.offset, 250);
  pan.resize(0);
  assert.equal(pan.offset, 0);
  pan.resize(80);
  assert.ok(pan.offset >= 0 && pan.offset <= 80);
});
