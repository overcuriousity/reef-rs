// Fitting the tank to a screen, panning and drifting: fit.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { fit, Pan, DRIFT_ART_PX_PER_S, DRAG_PAUSE_S, MIN_DRIFT_ART_PX, LAMP_BAR_ART_PX } from "../client/js/fit.js";

// the reference tank: 216 cells of 6 mm, 4 art pixels each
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
  const pan = new Pan(20);
  assert.equal(pan.offset, 10);
  pan.tick(2);
  assert.equal(pan.offset, 10 + 2 * DRIFT_ART_PX_PER_S);
  // 18 + 4 × 1 = 22: turned round at 20, back to 18
  pan.tick(1);
  assert.equal(pan.offset, 18);
  // 18 − 4 × 5 = −2: turned round at 0, forward to 2
  pan.tick(5);
  assert.equal(pan.offset, 2);
  // a long time away: still inside the tank
  pan.tick(1000.3);
  assert.ok(pan.offset >= 0 && pan.offset <= 20);
  // nothing to pan
  const still = new Pan(0);
  still.tick(5);
  still.drag(3);
  assert.equal(still.offset, 0);
});

test("after_a_turn_the_drift_goes_the_other_way", () => {
  const pan = new Pan(20);
  pan.tick(2);
  assert.equal(pan.offset, 18);
  // turned round at 20
  pan.tick(1);
  assert.equal(pan.offset, 18);
  // and on toward the left end
  pan.tick(1);
  assert.equal(pan.offset, 14);
  pan.tick(3);
  assert.equal(pan.offset, 2);
  // turned round at 0, toward the right end again
  pan.tick(1);
  assert.equal(pan.offset, 2);
  pan.tick(1);
  assert.equal(pan.offset, 6);
});

test("the_drift_waits_while_the_tank_is_held", () => {
  const pan = new Pan(400);
  pan.hold();
  // held for a minute: no drift, however long
  pan.tick(60);
  assert.equal(pan.offset, 200);
  pan.drag(10);
  pan.tick(60);
  assert.equal(pan.offset, 190);
  // let go: the twenty seconds count from now
  pan.release();
  pan.tick(DRAG_PAUSE_S - 1);
  assert.equal(pan.offset, 190);
  pan.tick(2);
  assert.equal(pan.offset, 194);
  // a release without a hold changes nothing
  pan.release();
  pan.tick(1);
  assert.equal(pan.offset, 198);
});

test("a_touch_without_a_drag_pauses_the_drift_too", () => {
  const pan = new Pan(400);
  pan.hold();
  pan.tick(5);
  pan.release();
  // no drag at all: the drift still waits DRAG_PAUSE_S from the release
  pan.tick(DRAG_PAUSE_S);
  assert.equal(pan.offset, 200);
  pan.tick(1);
  assert.equal(pan.offset, 200 + DRIFT_ART_PX_PER_S);
});

test("a_time_that_is_no_number_is_ignored", () => {
  const pan = new Pan(400);
  for (const dt of [NaN, Infinity, -Infinity, -3, undefined]) {
    pan.tick(dt);
    assert.equal(pan.offset, 200, `${dt}`);
  }
  pan.drag(0);
  pan.tick(NaN);
  pan.tick(Infinity);
  // the pause did not run down either
  pan.tick(DRAG_PAUSE_S - 1);
  assert.equal(pan.offset, 200);
  pan.tick(2);
  assert.equal(pan.offset, 204);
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

test("a_few_pixels_are_not_worth_a_drift", () => {
  // 3440 × 1440: the tank at scale 4 is 3456 device pixels long, 4 art pixels do not fit
  const f = fit(3440, 1440, TANK_W, 1);
  assert.equal(f.scale, 4);
  assert.equal(f.maxPan, 4);
  const pan = new Pan(f.maxPan);
  assert.equal(pan.offset, 2);
  for (const dt of [0.5, 1, 30, 1000]) {
    pan.tick(dt);
    assert.equal(pan.offset, 2);
  }
  // it can still be dragged, within its range, and stays where it is put
  pan.drag(-1);
  assert.equal(pan.offset, 3);
  pan.drag(-10);
  assert.equal(pan.offset, 4);
  pan.tick(100);
  assert.equal(pan.offset, 4);
  // the limit itself
  assert.equal(MIN_DRIFT_ART_PX, 16);
  const under = new Pan(MIN_DRIFT_ART_PX - 1);
  under.tick(1);
  assert.equal(under.offset, 7);
  const at = new Pan(MIN_DRIFT_ART_PX);
  at.tick(1);
  assert.equal(at.offset, 8 + DRIFT_ART_PX_PER_S);
});

test("the_lamps_bar_is_slim_and_lies_on_the_tank", () => {
  assert.equal(LAMP_BAR_ART_PX, 6);
  // 900 high: 60 above at scale 2, the bar takes 12 of them
  assert.equal(fit(1600, 900, TANK_W, 1).lampH, 12);
  // 1366 × 768: 16 above, 12 for the bar
  assert.equal(fit(1366, 768, TANK_W, 1).lampH, 12);
  // the phone: only 4 device pixels above, all the bar's
  assert.equal(fit(390, 844, TANK_W, 3).lampH, 4);
  // nothing above: no bar
  assert.equal(fit(1920, 1080, TANK_W, 1).lampH, 0);
  assert.equal(fit(400, 300, TANK_W, 1).lampH, 0);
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
  // a range too small to drift over: the view stands in the middle
  const wide = new Pan(400);
  wide.drag(-50);
  assert.equal(wide.offset, 250);
  wide.resize(4);
  assert.equal(wide.offset, 2);
  wide.tick(100);
  assert.equal(wide.offset, 2);
});
