// Fitting the tank to a screen, panning and drifting: fit.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import {
  fit, Pan, MOVE_ART_PX_PER_S, REST_MIN_S, REST_MAX_S, MIN_DRIFT_ART_PX, ZOOM_MAX, wholeZoom, wheelSteps,
  WHEEL_STEP_PX,
} from "../client/js/fit.js";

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

// A Pan whose random numbers are `draws` in turn (the last one again and again).
function panOf(maxPan, draws) {
  let i = 0;
  return new Pan(maxPan, 0, () => draws[Math.min(i++, draws.length - 1)]);
}

test("the_view_stands_still_then_moves_to_a_random_place_and_rests_there", () => {
  assert.deepEqual([REST_MIN_S, REST_MAX_S, MOVE_ART_PX_PER_S], [120, 240, 12]);
  // draws: the first rest (0 → 120 s), the place (0.5), the next rest (1 → 240 s), the place (0)
  const pan = panOf(400, [0, 0.5, 1, 0]);
  assert.equal(pan.offset, 200);
  pan.tick(119);
  assert.equal(pan.offset, 200);
  // the rest is over: the places at least 100 away are 0..100 and 300..400; half way is 300
  pan.tick(2);
  assert.equal(pan.offset, 212);
  pan.tick(5);
  assert.equal(pan.offset, 272);
  // there after 100 / 12 s in all; it stays for its rest of 240 s
  pan.tick(3);
  assert.equal(pan.offset, 300);
  pan.tick(230);
  assert.equal(pan.offset, 300);
  // then on to the next place, 0
  pan.tick(20);
  assert.ok(pan.offset < 300 && pan.offset > 100, `${pan.offset}`);
  pan.tick(30);
  assert.equal(pan.offset, 0);
  // a long time away: still inside the tank
  pan.tick(100000.3);
  assert.ok(pan.offset >= 0 && pan.offset <= 400);
  // nothing to pan
  const still = new Pan(0);
  still.tick(5000);
  still.drag(3);
  assert.equal(still.offset, 0);
});

test("the_next_place_is_at_least_a_quarter_of_the_way_off", () => {
  for (const at of [0, 37, 200, 399, 400]) {
    for (const u of [0, 0.1, 0.49, 0.5, 0.9, 0.999]) {
      const pan = panOf(400, [u]);
      pan.drag(200 - at);
      const next = pan.nextPlace();
      assert.ok(next >= 0 && next <= 400 && Math.abs(next - at) >= 100, `from ${at} with ${u}: ${next}`);
    }
  }
});

test("the_view_waits_while_the_tank_is_held", () => {
  const pan = panOf(400, [0, 0, 0, 0.5]);
  pan.hold();
  // held for ten minutes: no move, however long
  pan.tick(600);
  assert.equal(pan.offset, 200);
  pan.drag(10);
  pan.tick(600);
  assert.equal(pan.offset, 190);
  // let go: a rest counts from now
  pan.release();
  pan.tick(REST_MIN_S - 1);
  assert.equal(pan.offset, 190);
  pan.tick(2);
  assert.notEqual(pan.offset, 190);
});

test("a_touch_without_a_drag_starts_the_rest_anew", () => {
  const pan = panOf(400, [0, 0, 0.5]);
  pan.tick(100);
  pan.hold();
  pan.tick(5);
  pan.release();
  pan.tick(REST_MIN_S - 1);
  assert.equal(pan.offset, 200);
  pan.tick(2);
  assert.notEqual(pan.offset, 200);
});

test("a_time_that_is_no_number_is_ignored", () => {
  const pan = panOf(400, [0, 0, 0.5]);
  for (const dt of [NaN, Infinity, -Infinity, -3, undefined]) {
    pan.tick(dt);
    assert.equal(pan.offset, 200, `${dt}`);
  }
  pan.drag(0);
  pan.tick(NaN);
  pan.tick(Infinity);
  // the rest did not run down either
  pan.tick(REST_MIN_S - 1);
  assert.equal(pan.offset, 200);
  pan.tick(2);
  assert.notEqual(pan.offset, 200);
});

test("a_drag_stops_a_move_and_the_view_stays_where_it_is_put", () => {
  const pan = panOf(400, [0, 0.5, 0]);
  pan.tick(REST_MIN_S + 2);
  assert.equal(pan.offset, 224);
  // the picture is pulled 30 art pixels to the right: the view moves 30 to the left, and rests
  pan.drag(30);
  assert.equal(pan.offset, 194);
  pan.tick(REST_MIN_S - 0.5);
  assert.equal(pan.offset, 194);
  // a drag stops at the ends
  pan.drag(1000);
  assert.equal(pan.offset, 0);
  pan.drag(-1000);
  assert.equal(pan.offset, 400);
  // every drag starts the rest again
  pan.tick(REST_MIN_S - 1);
  pan.drag(0);
  pan.tick(REST_MIN_S - 1);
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
  const under = panOf(MIN_DRIFT_ART_PX - 1, [0]);
  under.tick(REST_MAX_S + 1);
  assert.equal(under.offset, 7);
  const at = panOf(MIN_DRIFT_ART_PX, [0]);
  at.tick(REST_MIN_S + 0.25);
  assert.equal(at.offset, 8 - 0.25 * MOVE_ART_PX_PER_S);
});

test("the_lamps_fixture_takes_its_height_or_none", () => {
  // 900 high: 60 above at scale 2 (30 art pixels): the housing and its gap, 18 art pixels
  assert.equal(fit(1600, 900, TANK_W, 1).lampH, 36);
  // 1366 × 768: 16 above (8 art pixels), less than 20 art pixels: no fixture
  assert.equal(fit(1366, 768, TANK_W, 1).lampH, 0);
  // the phone: only 4 device pixels above
  assert.equal(fit(390, 844, TANK_W, 3).lampH, 0);
  // nothing above: none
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

// The art pixel under a point `sx`, `sy` (device pixels) of the screen, for a layout and a pan.
function artUnder(f, pan, sx, sy) {
  return [(sx - f.tankLeft) / f.scale + pan.offset, (sy - f.tankTop) / f.scale + pan.offsetY];
}

// Zooms `pan` to `zoom` about the device pixel `sx`, `sy` on a screen of `w` × `h`, as the view
// does; returns the new layout.
function zoomAbout(pan, f, w, h, zoom, sx, sy) {
  const [ax, ay] = artUnder(f, pan, sx, sy);
  const g = fit(w, h, TANK_W, 1, 360, zoom);
  pan.zoomAt(g.zoom, ax, ay, (sx - g.tankLeft) / g.scale, (sy - g.tankTop) / g.scale, g.maxPan, g.maxPanY);
  return g;
}

test("zoom_keeps_the_pixel_under_the_pointer", () => {
  // a tank wider than the screen, and one that stands in the middle of a wide screen
  for (const [w, h] of [[1600, 900], [3840, 1080]]) {
    let f = fit(w, h, TANK_W, 1);
    const pan = new Pan(f.maxPan);
    // about points near the screen's middle, where the tank's ends are not in the way
    const [mx, my] = [w / 2, h / 2];
    const points = [[2, mx, my], [3, mx + 1, my + 3], [6, mx + 300, my + 50], [4, mx + 200, my + 150], [1, mx, my]];
    for (const [zoom, sx, sy] of points) {
      const [ax, ay] = artUnder(f, pan, sx, sy);
      f = zoomAbout(pan, f, w, h, zoom, sx, sy);
      assert.equal(pan.zoom, zoom);
      const [bx, by] = artUnder(f, pan, sx, sy);
      // the offset is whole: at most half an art pixel off; at zoom 1 the view stands at the
      // tank's top, or in the middle of a wide screen, whatever was under the pointer
      if (zoom > 1) {
        assert.ok(Math.abs(bx - ax) <= 0.5, `${w}: x ${ax} -> ${bx} at ${zoom}`);
        assert.ok(Math.abs(by - ay) <= 0.5, `${w}: y ${ay} -> ${by} at ${zoom}`);
      }
      assert.ok(pan.offset >= 0 && pan.offset <= f.maxPan && pan.offsetY >= 0 && pan.offsetY <= f.maxPanY);
      assert.ok(Number.isInteger(pan.offset) && Number.isInteger(pan.offsetY));
    }
    // back at zoom 1 there is nothing to pan up and down
    assert.equal(f.maxPanY, 0);
    assert.equal(pan.offsetY, 0);
  }
  // at the tank's ends the view cannot keep it: it stops at the end
  const f = fit(1600, 900, TANK_W, 1);
  const pan = new Pan(f.maxPan);
  pan.drag(1000);
  zoomAbout(pan, f, 1600, 900, 2, 0, 0);
  assert.equal(pan.offset, 0);
  assert.equal(pan.offsetY, 0);
});

test("zoom_is_whole_and_between_1_and_6", () => {
  assert.equal(ZOOM_MAX, 6);
  for (const [z, whole] of [[1, 1], [2, 2], [6, 6], [7, 6], [100, 6], [0, 1], [-3, 1], [2.4, 2], [2.6, 3], [NaN, 1],
    [Infinity, 1], [undefined, 1]]) {
    assert.equal(wholeZoom(z), whole, `${z}`);
  }
  // 1920 × 1080: fitted at 3 device pixels per art pixel
  for (const [z, scale] of [[1, 3], [2, 6], [6, 18], [9, 18], [0, 3], [3.2, 9]]) {
    const f = fit(1920, 1080, TANK_W, 1, 360, z);
    assert.equal(f.scale, scale, `${z}`);
    assert.equal(f.base, 3);
    assert.equal(f.zoom, scale / 3);
    for (const v of Object.values(f)) assert.ok(Number.isInteger(v), JSON.stringify(f));
  }
  // zoomed: what is shown fills the screen, up and down as well as along
  const f = fit(1920, 1080, TANK_W, 1, 360, 2);
  assert.equal(f.viewW, 320);
  assert.equal(f.viewH, 180);
  assert.equal(f.maxPan, TANK_W - 320);
  assert.equal(f.maxPanY, 180);
  assert.equal(f.tankTop, 0);
  assert.equal(f.tankLeft, 0);
  // no lamp or cabinet in the way of a zoomed picture
  assert.equal(f.above + f.below + f.lampH, 0);
  // a pan zooms in whole steps too
  const pan = new Pan(100);
  pan.zoomAt(8.7, 0, 0, 0, 0, 500, 300);
  assert.equal(pan.zoom, 6);
  // the wheel: one step a notch, either way, and small turns add up
  assert.equal(WHEEL_STEP_PX, 60);
  assert.deepEqual(wheelSteps(0, -100, 0), [1, 0]);
  assert.deepEqual(wheelSteps(0, 100, 0), [-1, 0]);
  assert.deepEqual(wheelSteps(0, 3, 1), [-1, 0]);
  assert.deepEqual(wheelSteps(0, -1, 2), [1, 0]);
  let rest = 0;
  let steps = 0;
  for (let i = 0; i < 10; i++) {
    let s;
    [s, rest] = wheelSteps(rest, -10, 0);
    steps += s;
  }
  assert.equal(steps, 1);
  assert.equal(rest, -40);
  assert.deepEqual(wheelSteps(0, 0, 0), [0, 0]);
  assert.deepEqual(wheelSteps(0, NaN, 0), [0, 0]);
});

test("the_drift_stops_while_zoomed", () => {
  const pan = panOf(400, [0]);
  assert.equal(pan.zoom, 1);
  pan.zoomAt(2, 300, 100, 150, 100, 700, 180);
  const [x, y] = [pan.offset, pan.offsetY];
  // no move, however long, also after the rest a zoom starts has run out
  pan.tick(REST_MAX_S + 60);
  assert.deepEqual([pan.offset, pan.offsetY], [x, y]);
  // a drag still moves the view, along and up and down
  pan.drag(10, -20);
  assert.deepEqual([pan.offset, pan.offsetY], [x - 10, y + 20]);
  pan.tick(60);
  assert.deepEqual([pan.offset, pan.offsetY], [x - 10, y + 20]);
  // back at the fitted size the view moves again after its rest
  pan.zoomAt(1, 300, 100, 300, 100, 400, 0);
  const back = pan.offset;
  assert.equal(pan.offsetY, 0);
  pan.tick(REST_MIN_S);
  assert.equal(pan.offset, back);
  pan.tick(1);
  assert.equal(Math.abs(pan.offset - back), MOVE_ART_PX_PER_S);
  // at the fitted size a drag does not move the view up and down
  pan.drag(0, 50);
  assert.equal(pan.offsetY, 0);
});

test("a_small_screen_still_fits_the_tank_at_zoom_1", () => {
  // a laptop's window of 1280 × 640: the whole height of the tank, at scale 1
  const f = fit(1280, 640, TANK_W, 1);
  assert.equal(f.zoom, 1);
  assert.equal(f.scale, 1);
  assert.equal(f.viewH, 360);
  assert.equal(f.maxPanY, 0);
  assert.ok(f.tankTop >= 0 && f.tankTop + 360 + f.below === 640);
  // the same with an explicit zoom of 1, and on a screen lower than the tank: scale 1, the
  // whole picture drawn about the middle, as before zooming existed
  assert.deepEqual(fit(1280, 640, TANK_W, 1, 360, 1), f);
  const tiny = fit(400, 300, TANK_W, 1, 360, 1);
  assert.equal(tiny.scale, 1);
  assert.equal(tiny.viewH, 360);
  assert.equal(tiny.maxPanY, 0);
  assert.equal(tiny.tankTop, -30);
  // zoomed in on the small screen: twice the size, and up and down to pan
  const z = fit(1280, 640, TANK_W, 1, 360, 2);
  assert.equal(z.scale, 2);
  assert.equal(z.viewH, 320);
  assert.equal(z.maxPanY, 40);
});

test("a_view_on_its_way_arrives_also_when_the_tank_then_reaches_less_far", () => {
  const pan = panOf(1000, [0, 0.99]);
  pan.tick(121);
  assert.ok(pan.target > 600, String(pan.target));
  pan.resize(600);
  for (let i = 0; i < 600; i++) pan.tick(0.1);
  assert.equal(pan.at, 600);
  assert.equal(pan.target, null, "arrived and resting");
});
