// The night lift: night.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import {
  NIGHT_BELOW,
  NIGHT_FLOOR,
  NIGHT_DESATURATE,
  NIGHT_TINT,
  nightWeight,
  lifted,
  greyOf,
  lampShare,
  channelLuminances,
  nightReflect,
  ungained,
} from "../client/js/night.js";
import { makeConverter, srgbByte } from "../client/js/colour.js";
import { REFLECTANCE, ROCK_SHADE_WINDOW, ROCK_STEPS } from "../client/js/palette.js";
import { withoutGain } from "../client/js/protocol.js";
import { bodyOf } from "../client/js/body.js";
import { formOf } from "../client/js/rockform.js";

const B = 16;
const BAND_NM = Array.from({ length: B }, (_, b) => 390 + 20 * b);
const FULL = new Array(B).fill(20);
// The exposure the expected values below were made for: the fixtures' light is the full
// reference lamp at the surface, where the palette's EXPOSURE is set for the default lamp at
// half of it (palette.js).
const FIXTURE_EXPOSURE = 2.2;
const conv = makeConverter(BAND_NM, FULL, undefined, FIXTURE_EXPOSURE);

// A lamp of four channels, each one's light at level 1 in light bytes per band (255 = the
// full lamp): three blues in the short bands and a white over all of them. Together they
// give 255 in every band, as the real lamp's channels do.
const LIGHTS = [0, 1, 2].map((k) => Float64Array.from({ length: B }, (_, b) => (b >= 2 * k && b < 2 * k + 2 ? 155 : 0)));
LIGHTS.push(Float64Array.from({ length: B }, (_, b) => (b < 6 ? 100 : 255)));
const LUMINANCES = channelLuminances(conv, LIGHTS);
// The default moonlight at full moon: the blues at 2 %, the white off.
const FULL_MOON = [0.02, 0.02, 0.02, 0];
const NEW_MOON = [0, 0, 0, 0];

// The light at the water surface for these levels, light bytes per band.
function lampLight(levels) {
  const out = new Float64Array(B);
  levels.forEach((l, c) => {
    for (let b = 0; b < B; b++) out[b] += l * LIGHTS[c][b];
  });
  return out;
}
// Linear R, G, B of a surface of `reflectance` under `spectrum`, through the converter.
function litOf(spectrum, reflectance) {
  const out = new Float64Array(4);
  conv.shown(spectrum, reflectance, out, 0);
  return out;
}
// The brightness on the screen, 0 to 1: the luminance through the transfer curve.
const brightness = (lin) => srgbByte(greyOf(lin)) / 255;
// One pixel of a surface at the lamp's `levels`, lifted, as linear R, G, B.
function pixelAt(levels, reflectance, shade = 1) {
  const lit = litOf(lampLight(levels), reflectance);
  const w = nightWeight(lampShare(levels, LUMINANCES));
  return lifted(lit, nightReflect(conv, reflectance), shade, w, new Float64Array(3));
}

test("the_constants_are_the_briefs_but_for_where_the_lift_begins", () => {
  assert.equal(NIGHT_BELOW, 0.3);
  assert.equal(NIGHT_FLOOR, 0.1);
  assert.equal(NIGHT_DESATURATE, 0.55);
  assert.deepEqual(NIGHT_TINT, [0.62, 0.78, 1.0]);
});

test("by_day_nothing_changes", () => {
  assert.equal(nightWeight(NIGHT_BELOW), 0);
  assert.equal(nightWeight(0.3), 0);
  assert.equal(nightWeight(1), 0);
  const lit = Float64Array.of(0.8123456789, 0.1234567891, 0.00042);
  const out = lifted(lit, Float64Array.of(1, 0.9, 0.7), 1.3, 0, new Float64Array(3));
  for (let c = 0; c < 3; c++) assert.ok(Object.is(out[c], lit[c]), `channel ${c}: ${out[c]} != ${lit[c]}`);
  // in place as well
  const same = Float64Array.from(lit);
  lifted(same, Float64Array.of(1, 1, 1), 1, 0, same);
  assert.deepEqual([...same], [...lit]);
  // the full lamp: the share is 1, the weight 0
  assert.equal(lampShare([1, 1, 1, 1], LUMINANCES), 1);
  assert.equal(nightWeight(lampShare([1, 1, 1, 1], LUMINANCES)), 0);
});

test("at_no_light_lit_sand_is_a_tenth", () => {
  assert.equal(nightWeight(0), 1);
  const sand = pixelAt(NEW_MOON, REFLECTANCE.sand);
  const b = brightness(sand);
  assert.ok(Math.abs(b - 0.1) <= 0.02, `lit sand at no light shows at ${b}`);
  // blue-grey: blue above green above red
  assert.ok(sand[2] > sand[1] && sand[1] > sand[0], `not blue-grey: ${[...sand]}`);
});

test("a_full_moon_is_lighter_than_a_new_moon", () => {
  const share = lampShare(FULL_MOON, LUMINANCES);
  assert.ok(share > 0 && share < NIGHT_BELOW, `the full moon's share ${share} is not night`);
  for (const refl of [REFLECTANCE.sand, REFLECTANCE.rock]) {
    const full = greyOf(pixelAt(FULL_MOON, refl));
    const none = greyOf(pixelAt(NEW_MOON, refl));
    assert.ok(full > none * 1.05, `full moon ${full} is not lighter than new moon ${none}`);
  }
  // and brighter lamp light is never darker on screen anywhere below the threshold
  let last = -1;
  for (let k = 0; k <= 100; k++) {
    const levels = [0, 1, 2, 3].map(() => (k / 100) * NIGHT_BELOW * 1.2);
    const g = greyOf(pixelAt(levels, REFLECTANCE.sand));
    assert.ok(g >= last - 1e-12, `darker at step ${k}: ${g} < ${last}`);
    last = g;
  }
});

test("the_change_is_gradual", () => {
  assert.equal(nightWeight(NIGHT_BELOW), 0);
  assert.equal(nightWeight(0), 1);
  assert.equal(nightWeight(-0.01), 1);
  const steps = 5000;
  let last = nightWeight(0);
  for (let k = 1; k <= steps; k++) {
    const w = nightWeight((k / steps) * NIGHT_BELOW);
    assert.ok(w <= last, `not monotone at ${k}: ${w} > ${last}`);
    assert.ok(last - w < 0.001, `a jump at ${k}: ${last} to ${w}`);
    last = w;
  }
  // continuous at both ends
  assert.ok(1 - nightWeight(1e-6) < 1e-6);
  assert.ok(nightWeight(NIGHT_BELOW - 1e-6) < 1e-6);
});

// A rock body of a 12 × 10 cell blob, its shade as the scene shades it.
function rockShade() {
  const cw = 12;
  const ch = 10;
  const mask = new Uint8Array(cw * ch);
  for (let y = 0; y < ch; y++) {
    for (let x = 0; x < cw; x++) mask[y * cw + x] = (x - 5.5) ** 2 / 30 + (y - 6) ** 2 / 20 < 1 ? 1 : 0;
  }
  const body = bodyOf(mask, cw, ch, 4, { seed: 7, below: 1 });
  const shade = formOf(body, { seed: 7, pxPerCell: 4, window: ROCK_SHADE_WINDOW, steps: ROCK_STEPS }).shade;
  return [...shade].filter((_, o) => body.inside[o]);
}

test("shapes_stay_readable_at_new_moon", () => {
  const shades = rockShade();
  assert.ok(shades.length > 100);
  const bytes = shades.map((s) => {
    const lin = pixelAt(NEW_MOON, REFLECTANCE.rock, s);
    return srgbByte(greyOf(lin));
  });
  const hi = Math.max(...bytes);
  const lo = Math.min(...bytes);
  assert.ok(hi - lo >= 3, `the rock shows from ${lo} to ${hi} only`);
});

test("nothing_is_bright_at_new_moon", () => {
  const shades = rockShade();
  const top = Math.max(...shades);
  const white = new Array(B).fill(1);
  for (const refl of [REFLECTANCE.sand, REFLECTANCE.rock, REFLECTANCE.backWall, white]) {
    for (const levels of [NEW_MOON, FULL_MOON]) {
      const lin = pixelAt(levels, refl, top);
      for (let c = 0; c < 3; c++) {
        const byte = srgbByte(lin[c]);
        assert.ok(byte <= 80, `channel ${c} at ${byte} (levels ${levels})`);
      }
    }
  }
});

test("colours_lose_most_of_their_strength_at_night", () => {
  const lit = Float64Array.of(0.002, 0.0002, 0.0001); // a dim red surface
  const reflect = Float64Array.of(0, 0, 0);
  const out = lifted(lit, reflect, 1, 1, new Float64Array(3));
  const g = greyOf(lit);
  assert.ok(Math.abs(greyOf(out) - g) < 1e-12, "the lit part keeps its luminance");
  for (let c = 0; c < 3; c++) {
    const want = lit[c] + (g - lit[c]) * NIGHT_DESATURATE;
    assert.ok(Math.abs(out[c] - want) < 1e-15, `channel ${c}: ${out[c]} != ${want}`);
  }
});

// A column of 60 water cells under the full moon whose light falls with depth, sent as the
// server sends it: the light times the gain 50, rounded to bytes.
function moonColumn(gain) {
  const n = 60;
  // the moon's light at the surface, its largest band at 5 on the old scale
  const moon = lampLight(FULL_MOON);
  const top = Math.max(...moon);
  const surface = moon.map((v) => (5 * v) / top);
  const sent = new Uint8Array(n * B);
  for (let y = 0; y < n; y++) {
    for (let b = 0; b < B; b++) sent[y * B + b] = Math.min(255, Math.round(surface[b] * Math.exp(-y / 25) * gain));
  }
  return { n, sent };
}
function distinctLevels(light, n) {
  const seen = new Set();
  for (let y = 0; y < n; y++) seen.add(greyOf(litOf(light.subarray(y * B, y * B + B), REFLECTANCE.sand)));
  return seen.size;
}

test("a_dim_light_picture_shows_no_bands", () => {
  const { n, sent } = moonColumn(50);
  assert.ok(Math.max(...sent) > 200, "the gain uses the byte range");
  const fine = ungained(sent, 50, new Float32Array(sent.length));
  for (let i = 0; i < sent.length; i++) assert.ok(Math.abs(fine[i] - sent[i] / 50) < 1e-6);
  const levels = distinctLevels(fine, n);
  assert.ok(levels >= 20, `only ${levels} distinct levels down the column`);
  // the old way, rounding to the old scale, shows bands
  const banded = distinctLevels(withoutGain(sent, 50), n);
  assert.ok(banded < 20, `the rounded light has ${banded} levels`);
});

test("all_zero_and_all_one_pictures_do_not_divide_by_zero", () => {
  const finite = (a) => [...a].every(Number.isFinite);
  for (const v of [0, 1]) {
    const bytes = new Uint8Array(4 * B).fill(v);
    for (const gain of [1, 64, 0, -3, NaN, Infinity]) {
      const out = ungained(bytes, gain, new Float32Array(bytes.length));
      assert.ok(finite(out), `ungained(${v}, ${gain})`);
      assert.ok(out.every((x) => x >= 0 && x <= v));
    }
    const levels = new Array(4).fill(v);
    const zeros = new Array(4).fill(0);
    for (const lums of [LUMINANCES, zeros, null]) {
      const s = lampShare(levels, lums);
      assert.ok(Number.isFinite(s) && s >= 0 && s <= 1, `lampShare(${v}, ${lums}) = ${s}`);
    }
    assert.ok(finite(channelLuminances(conv, [new Float64Array(B).fill(v)])));
    const flat = new Array(B).fill(v);
    assert.ok(finite(nightReflect(conv, flat)));
    const rgb = Float64Array.of(v, v, v);
    for (const w of [0, 0.5, 1]) assert.ok(finite(lifted(rgb, rgb, v, w, new Float64Array(3))));
  }
  assert.equal(lampShare([], []), 0);
  assert.equal(nightWeight(NaN), 0);
});
