// The film on the front glass drawn over the picture: glass.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { tileTints, glassHaze } from "../client/js/glass.js";
import { makeConverter, srgbByte } from "../client/js/colour.js";

const bandNm = Array.from({ length: 16 }, (_, b) => 390 + 20 * b);
const converter = makeConverter(bandNm, new Array(16).fill(10));

test("clear_glass_tints_nothing", () => {
  const tints = tileTints(new Uint8Array(2 * 16).fill(255), converter);
  assert.deepEqual(Array.from(tints), [1, 1, 1, 1, 1, 1]);
});

test("an_even_film_tints_every_channel_by_its_transmission", () => {
  const tints = tileTints(new Uint8Array(16).fill(128), converter);
  for (const t of tints) assert.ok(Math.abs(t - 128 / 255) < 1e-6, String(t));
});

test("a_film_that_takes_blue_tints_the_glass_yellow_brown", () => {
  const glass = new Uint8Array(16).fill(255);
  for (let b = 0; b < 6; b++) glass[b] = 60; // 390 to 490 nm taken
  const [r, g, bl] = tileTints(glass, converter);
  assert.ok(bl < g && g <= r, `${r} ${g} ${bl}`);
});

test("the_haze_leaves_clear_glass_alone_and_darkens_under_a_film", () => {
  // a picture of 32 x 16 art pixels, two tiles of 16 art pixels side by side, all white
  const w = 32;
  const h = 16;
  const src = new Uint8ClampedArray(w * h * 4).fill(255);
  const dst = new Uint8ClampedArray(src.length);
  const clear = Float32Array.from([1, 1, 1, 1, 1, 1]);
  assert.equal(glassHaze(w, h, clear, 2, 1, 16), null, "nothing to draw");
  const half = Float32Array.from([0.5, 0.5, 0.5, 0.5, 0.5, 0.5]);
  glassHaze(w, h, half, 2, 1, 16).apply(src, dst);
  assert.equal(dst[0], srgbByte(0.5));
  assert.equal(dst[3], 255, "alpha stays");
  // one dark tile beside a clear one: each holds its own tint out to the tank's end, between
  // them a blend
  const mixed = Float32Array.from([0.5, 0.5, 0.5, 1, 1, 1]);
  glassHaze(w, h, mixed, 2, 1, 16).apply(src, dst);
  const at = (x) => dst[(8 * w + x) * 4];
  assert.equal(at(0), srgbByte(0.5));
  assert.equal(at(31), 255);
  assert.ok(at(16) > at(8) && at(16) < 255, "no edge between tiles");
  // a dark pixel under the film stays dark, a black one black
  src.fill(0);
  glassHaze(w, h, half, 2, 1, 16).apply(src, dst);
  assert.equal(dst[0], 0);
});

test("the_haze_over_the_default_tank_costs_little_a_frame", () => {
  // the default tank's art picture (144 cells of 6 px = 864 x 360) under 54 x 23 tiles of 16 px,
  // every tile filmed: the haze is drawn on every frame while a coral lives
  const [w, h, tw, th] = [864, 360, 54, 23];
  const tints = Float32Array.from({ length: tw * th * 3 }, (_, i) => 0.9 + 0.1 * ((i * 7919) % 97) / 97);
  const haze = glassHaze(w, h, tints, tw, th, 16);
  const src = Uint8ClampedArray.from({ length: w * h * 4 }, (_, i) => (i * 31) & 255);
  const dst = new Uint8ClampedArray(src.length);
  haze.apply(src, dst);
  const runs = 10;
  const t0 = performance.now();
  for (let i = 0; i < runs; i++) haze.apply(src, dst);
  const ms = (performance.now() - t0) / runs;
  assert.ok(ms < 20, `${ms.toFixed(1)} ms a frame`);
});
