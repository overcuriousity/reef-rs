// The glass anemone's pixel art: aiptasia.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { aiptasiaSprite } from "../client/js/aiptasia.js";

const ADULT = 2, YOUNG = 1, PIECE = 0;
const open = { stage: ADULT, ext: 1, sym: 1, normal: 0, creeping: false, stinging: false };

// The rows and columns that hold a pixel: `{ rows, cols }`.
function extent(s) {
  let top = s.h, bottom = -1, left = s.w, right = -1;
  for (let y = 0; y < s.h; y++) {
    for (let x = 0; x < s.w; x++) {
      if (s.px[y * s.w + x] === 0) continue;
      top = Math.min(top, y);
      bottom = Math.max(bottom, y);
      left = Math.min(left, x);
      right = Math.max(right, x);
    }
  }
  return { rows: bottom - top + 1, cols: right - left + 1 };
}

// The mean lightness of a sprite's pixels: each one's reflectance averaged over the bands.
function lightness(s) {
  let sum = 0, n = 0;
  for (const p of s.px) {
    if (p === 0) continue;
    sum += s.refl[p].reduce((a, b) => a + b, 0) / s.refl[p].length;
    n++;
  }
  return sum / n;
}

test("an_adult_open_polyp_is_about_seventeen_art_pixels_tall", () => {
  const s = aiptasiaSprite("side", open);
  // about 2.5 cm at 1.5 mm an art pixel
  assert.equal(extent(s).rows, 17);
  assert.ok(extent(s).cols >= 13 && extent(s).cols <= 17, `${extent(s).cols}`);
  // the anchor is the foot's middle, on the lowest row
  assert.equal(s.ay, s.h - 1);
  assert.ok(s.px[s.ay * s.w + s.ax] !== 0, "the foot is drawn at the anchor");
  assert.equal(s.px.length, s.w * s.h);
  assert.ok(s.px.every((p) => p === 0 || (p < s.refl.length && s.refl[p].length === 16)));
});

test("a_closed_polyp_is_shorter_than_an_open_one", () => {
  const closed = aiptasiaSprite("side", { ...open, ext: 0 });
  const half = aiptasiaSprite("side", { ...open, ext: 0.45 });
  const full = aiptasiaSprite("side", open);
  assert.ok(extent(closed).rows < extent(half).rows, `${extent(closed).rows} ${extent(half).rows}`);
  assert.ok(extent(half).rows < extent(full).rows);
  assert.ok(extent(closed).rows <= 6, "shrunk onto its foot");
});

test("a_bleached_polyp_is_paler", () => {
  const values = [1, 0.6, 0.3, 0].map((sym) => lightness(aiptasiaSprite("side", { ...open, sym })));
  for (let k = 1; k < values.length; k++) assert.ok(values[k] > values[k - 1], `${values}`);
  // the same shape
  assert.deepEqual(aiptasiaSprite("side", { ...open, sym: 0 }).px, aiptasiaSprite("side", open).px);
});

test("a_piece_is_a_few_pixels_without_tentacles", () => {
  const piece = aiptasiaSprite("side", { ...open, stage: PIECE });
  const n = piece.px.filter((p) => p !== 0).length;
  assert.ok(n >= 1 && n <= 4, `${n}`);
  assert.equal(extent(piece).rows, 1, "flat on the rock");
  const adult = aiptasiaSprite("side", open);
  const tentacles = new Set(adult.px.filter((p, i) => p !== 0 && Math.floor(i / adult.w) < 6));
  assert.ok(piece.px.every((p) => !tentacles.has(p) || p === 0), "none of the crown's colours");
  // a young polyp lies between the piece and the adult
  const young = aiptasiaSprite("side", { ...open, stage: YOUNG });
  assert.ok(extent(young).rows > 1 && extent(young).rows < 17, `${extent(young).rows}`);
});

test("the_column_turns_with_the_normal", () => {
  const up = aiptasiaSprite("side", open);
  // a wall on its left: the column stands out to the right
  const right = aiptasiaSprite("side", { ...open, normal: Math.PI / 2 });
  assert.equal(extent(right).cols, extent(up).rows);
  assert.equal(right.ax, 0, "the foot at the left edge");
  // under an overhang: hanging down, the foot on top
  const down = aiptasiaSprite("side", { ...open, normal: Math.PI });
  assert.equal(down.ay, 0);
  assert.equal(extent(down).rows, 17);
  // a slope in between leans the column
  const lean = aiptasiaSprite("side", { ...open, normal: Math.PI / 4 });
  assert.ok(lean.w > up.w - 0 && lean.ax < lean.w / 2, "leaning to the right");
});

test("creeping_and_stinging_change_the_look", () => {
  const plain = aiptasiaSprite("side", open);
  const creeping = aiptasiaSprite("side", { ...open, creeping: true });
  const stinging = aiptasiaSprite("side", { ...open, stinging: true });
  const footOf = (s) => s.px.subarray(s.ay * s.w, (s.ay + 1) * s.w).filter((p) => p !== 0).length;
  assert.ok(footOf(creeping) > footOf(plain), "a longer foot");
  assert.notDeepEqual(stinging.px, plain.px, "a tentacle reaches out");
});
