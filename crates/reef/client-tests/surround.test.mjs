// What surrounds the tank: surround.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { fit } from "../client/js/fit.js";
import {
  drawSurround, mixedLampColour, lampHeight, ROOM, LAMP_HOUSING, RIM, CABINET_TOP, CABINET_DOOR, CABINET_PLINTH,
  LAMP_HOUSING_ART_PX, LAMP_GAP_ART_PX, LAMP_GLOW_ART_PX, LAMP_ROOM_ART_PX,
} from "../client/js/surround.js";

// the reference tank: 864 × 360 art pixels
const TANK_W = 864;
const TANK_H = 360;

// A context that records each rectangle filled: `{ colour, x, y, w, h }`.
function recorder() {
  const rects = [];
  return {
    rects,
    fillStyle: "",
    fillRect(x, y, w, h) {
      rects.push({ colour: this.fillStyle, x, y, w, h });
    },
  };
}

// The place drawSurround is given for a screen of `w` × `h` CSS pixels at ratio 1.
function placeFor(w, h, zoom = 1) {
  const lay = fit(w, h, TANK_W, 1, TANK_H, zoom);
  return { ...lay, width: w, height: h, offset: Math.floor(lay.maxPan / 2), offsetY: 0, tankW: TANK_W, tankH: TANK_H };
}

// Two channels: a blue and a white, at full level.
const FULL = [10, 40, 200, 120, 130, 110];

test("the_glow_is_the_sum_of_the_channels", () => {
  assert.deepEqual(mixedLampColour(FULL, [1, 1]), [130, 170, 255]);
  assert.deepEqual(mixedLampColour(FULL, [0.5, 0]), [5, 20, 100]);
  assert.deepEqual(mixedLampColour(FULL, [1, 0.5]), [70, 105, 255]);
});

test("the_glow_is_black_with_the_lamp_off", () => {
  assert.deepEqual(mixedLampColour(FULL, [0, 0]), [0, 0, 0]);
  // no colours yet, or levels that do not fit them
  assert.deepEqual(mixedLampColour(null, [1, 1]), [0, 0, 0]);
  assert.deepEqual(mixedLampColour(FULL, [1]), [0, 0, 0]);
  // drawn: the strip under the housing is black
  const ctx = recorder();
  const place = placeFor(1600, 900);
  assert.equal(drawSurround(ctx, place, { colours: FULL, levels: [0, 0] }), true);
  const glow = ctx.rects.filter((r) => r.y === place.tankTop - LAMP_GAP_ART_PX * place.scale);
  assert.equal(glow.length, 1);
  assert.equal(glow[0].colour, "rgb(0, 0, 0)");
});

test("no_single_channel_segment_is_drawn", () => {
  const ctx = recorder();
  const place = placeFor(1600, 900);
  drawSurround(ctx, place, { colours: FULL, levels: [1, 0.5] });
  const s = place.scale;
  const underside = place.tankTop - LAMP_GAP_ART_PX * s;
  // the strip is one rectangle in one colour along the whole fixture as shown
  const glow = ctx.rects.filter((r) => r.y === underside);
  assert.equal(glow.length, 1);
  assert.equal(glow[0].colour, "rgb(70, 105, 255)");
  assert.equal(glow[0].h, LAMP_GLOW_ART_PX * s);
  const housing = ctx.rects.filter((r) => r.colour === LAMP_HOUSING);
  assert.equal(housing.length, 1);
  assert.equal(housing[0].y + housing[0].h, underside);
  assert.equal(housing[0].h, LAMP_HOUSING_ART_PX * s);
  assert.equal(glow[0].x, housing[0].x);
  assert.equal(glow[0].w, housing[0].w);
  // nothing else is drawn in a channel's colour
  for (const c of ["rgb(10, 40, 200)", "rgb(120, 130, 110)"]) assert.ok(!ctx.rects.some((r) => r.colour === c));
});

test("the_fixture_fits_the_room_above_or_is_left_out", () => {
  // 20 art pixels above the tank: drawn, 18 high
  assert.equal(lampHeight(LAMP_ROOM_ART_PX * 2, 2), 18 * 2);
  assert.equal(lampHeight(LAMP_ROOM_ART_PX * 2 - 1, 2), 0);
  assert.equal(fit(1600, 900, TANK_W, 1).lampH, 36);
  // 1366 × 768: 8 art pixels above: nothing is drawn there but the room (and the rim's edge)
  for (const [w, h, zoom] of [[1366, 768, 1], [1920, 1080, 1], [1600, 900, 3]]) {
    const ctx = recorder();
    const place = placeFor(w, h, zoom);
    assert.equal(drawSurround(ctx, place, { colours: FULL, levels: [1, 1] }), false, `${w}x${h} zoom ${zoom}`);
    const s = place.scale;
    const over = ctx.rects.filter((r) => r.colour !== ROOM && r.y < place.tankTop - 2 * s);
    assert.deepEqual(over, [], `${w}x${h} zoom ${zoom}`);
    assert.ok(!ctx.rects.some((r) => r.colour === LAMP_HOUSING));
  }
  // where it is drawn, it stays within the room above the tank
  const ctx = recorder();
  const place = placeFor(1600, 900);
  drawSurround(ctx, place, null);
  const housing = ctx.rects.find((r) => r.colour === LAMP_HOUSING);
  assert.ok(housing.y >= 0);
  assert.ok(housing.x >= place.tankLeft && housing.x + housing.w <= place.tankLeft + place.viewW * place.scale);
});

test("the_rim_and_the_cabinet_are_drawn_in_their_greys", () => {
  const ctx = recorder();
  const place = placeFor(1600, 900);
  drawSurround(ctx, place, null);
  // the room first, over the whole canvas
  assert.deepEqual(ctx.rects[0], { colour: ROOM, x: 0, y: 0, w: 1600, h: 900 });
  // the tank is cut off at both ends on this screen: the rim above and below only
  assert.equal(ctx.rects.filter((r) => r.colour === RIM).length, 2);
  for (const grey of [CABINET_TOP, CABINET_DOOR, CABINET_PLINTH]) assert.ok(ctx.rects.some((r) => r.colour === grey), grey);
  // the cabinet reaches the screen's bottom and stays within the tank's length
  const cabinet = ctx.rects.filter((r) => [CABINET_TOP, CABINET_DOOR, CABINET_PLINTH].includes(r.colour));
  assert.equal(Math.max(...cabinet.map((r) => r.y + r.h)), 900);
  for (const r of cabinet) assert.ok(r.x >= place.tankLeft && r.x + r.w <= place.tankLeft + place.viewW * place.scale);
  // a whole tank on a wide screen: four sides of rim
  const wide = recorder();
  drawSurround(wide, placeFor(3840, 1080), null);
  assert.equal(wide.rects.filter((r) => r.colour === RIM).length, 4);
});
