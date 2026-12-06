// Sprites as material: strips, material, and a colour's reflectance (colour.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { makeConverter, makeReflectance, srgbByte } from "../client/js/colour.js";
import { SPRITES, Sprite, frames, materialOf, loadSprites } from "../client/js/sprites.js";

const BAND_NM = Array.from({ length: 16 }, (_, b) => 390 + 20 * b);
const reflectanceOf = makeReflectance(BAND_NM);

// What the converter's own pipeline shows of `refl` under equal-energy white light, adaptation
// 0, white balanced so that a reflectance of 1 in every band is (255, 255, 255).
const converter = makeConverter(BAND_NM, BAND_NM, 0, 1);
const ones = new Array(16).fill(1);
const whiteLinear = (() => {
  const o = new Float64Array(4);
  converter.linear(BAND_NM, ones, o, 0);
  return o;
})();
function seen(refl) {
  const o = new Float64Array(4);
  converter.linear(BAND_NM, refl, o, 0);
  return [0, 1, 2].map((c) => srgbByte(o[c] / whiteLinear[c]));
}

test("white_reflects_everything_and_black_nothing", () => {
  const out = new Array(16);
  reflectanceOf(255, 255, 255, out);
  for (const v of out) assert.ok(Math.abs(v - 1) < 1e-9, `white band ${v}`);
  reflectanceOf(0, 0, 0, out);
  for (const v of out) assert.equal(v, 0);
});

const CORNERS = [0, 255].flatMap((r) => [0, 255].flatMap((g) => [0, 255].map((b) => [r, g, b])));
function pseudoRandomTriples() {
  let s = 12345;
  const next = () => {
    s = (Math.imul(s, 1103515245) + 12345) >>> 0;
    return (s >>> 16) & 255;
  };
  return Array.from({ length: 200 }, () => [next(), next(), next()]);
}

test("a_sprite_colour_comes_back_under_white_light", () => {
  const out = new Array(16);
  for (const t of [...CORNERS, ...pseudoRandomTriples()]) {
    reflectanceOf(...t, out);
    const got = seen(out);
    for (let c = 0; c < 3; c++) {
      assert.ok(Math.abs(got[c] - t[c]) <= 2, `${t} came back as ${got}`);
    }
  }
});

test("reflectance_stays_within_0_and_1", () => {
  const out = new Array(16);
  for (const t of [...CORNERS, ...pseudoRandomTriples()]) {
    reflectanceOf(...t, out);
    for (const v of out) assert.ok(v >= 0 && v <= 1, `${t}: ${v}`);
  }
});

test("a_strip_is_cut_into_equal_frames", () => {
  // 6 x 2 strip, 3 frames of 2 x 2; pixel i has red i.
  const rgba = new Uint8Array(6 * 2 * 4);
  for (let i = 0; i < 12; i++) rgba.set([i, 0, 0, 255], i * 4);
  const parts = frames(new Sprite(6, 2, rgba), 3);
  assert.equal(parts.length, 3);
  for (const p of parts) assert.deepEqual([p.width, p.height], [2, 2]);
  assert.deepEqual(Array.from(parts[1].rgba).filter((_, i) => i % 4 === 0), [2, 3, 8, 9]);
  assert.throws(() => frames(new Sprite(6, 2, rgba), 4));
});

test("material_keeps_transparency", () => {
  const rgba = new Uint8Array([255, 255, 255, 255, 10, 20, 30, 0, 0, 0, 0, 128]);
  const m = materialOf(new Sprite(3, 1, rgba), reflectanceOf);
  assert.deepEqual([m.width, m.height], [3, 1]);
  assert.deepEqual(Array.from(m.alpha), [255, 0, 128]);
  assert.equal(m.refl.length, 3 * 16);
  for (let b = 0; b < 16; b++) {
    assert.ok(Math.abs(m.refl[b] - 1) < 1e-6);
    assert.equal(m.refl[32 + b], 0);
  }
});

test("every_listed_file_is_asked_for_once_under_the_folder", async () => {
  const asked = [];
  const loaded = await loadSprites("sprites", async (url) => {
    asked.push(url);
    return new Sprite(1, 1, new Uint8Array(4));
  });
  assert.equal(new Set(asked).size, asked.length);
  assert.ok(asked.every((u) => u.startsWith("sprites/")));
  assert.ok(asked.includes("sprites/" + SPRITES.pocillopora.green.polyp.strong));
  assert.ok(!asked.some((u) => u.includes("null")));
  assert.equal(Object.keys(loaded).length, asked.length);
});

test("every_listed_file_is_delivered", async () => {
  const { readdirSync } = await import("node:fs");
  const delivered = new Set(readdirSync(new URL("../client/sprites/", import.meta.url)));
  const asked = [];
  await loadSprites("sprites", async (url) => {
    asked.push(url.slice("sprites/".length));
    return new Sprite(1, 1, new Uint8Array(4));
  });
  assert.deepEqual(asked.filter((f) => !delivered.has(f)), []);
});
