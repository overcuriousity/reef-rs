// The tank's animals: animals.js.
import { test } from "node:test";
import { COPEPOD_ALPHA } from "../client/js/palette.js";
import assert from "node:assert/strict";

import {
  ANIMAL_BYTES, BACK, CRAB_BYTES, FISH_BYTES, FRONT, GLASS, PICK_PX, ROCK, SLUG_BYTES, SPIRAL_BYTES, animalAt, drawAnimals, parseAnimals, placeOf, rockInFront,
} from "../client/js/animals.js";
import { DEPTH, project } from "../client/js/projection.js";
import { depthOf } from "../client/js/animalplace.js";
import { ANIMAL_BANDS } from "../client/js/palette.js";

// A picture of animals given as [id, x tenths, y tenths, species, layer, stage, flags], and of
// crabs as [id, state], fish as [id, state, length], slugs as [id, state, length, brown] and egg spirals
// as [x tenths, y tenths, layer, across].
function picture(rows, crabs = [], fish = [], slugs = [], spirals = []) {
  const end = 4 + rows.length * ANIMAL_BYTES;
  const fishAt = end + 4 + crabs.length * CRAB_BYTES;
  const bytes = new Uint8Array(fishAt + 12 + fish.length * FISH_BYTES + slugs.length * SLUG_BYTES + spirals.length * SPIRAL_BYTES);
  const dv = new DataView(bytes.buffer);
  dv.setUint32(0, rows.length, true);
  rows.forEach(([id, x, y, species, layer, stage, flags], i) => {
    const at = 4 + i * ANIMAL_BYTES;
    dv.setUint32(at, id, true);
    dv.setUint16(at + 4, x, true);
    dv.setUint16(at + 6, y, true);
    bytes.set([species, layer, stage, flags], at + 8);
  });
  dv.setUint32(end, crabs.length, true);
  crabs.forEach(([id, state], i) => {
    dv.setUint32(end + 4 + i * CRAB_BYTES, id, true);
    bytes[end + 8 + i * CRAB_BYTES] = state;
  });
  dv.setUint32(fishAt, fish.length, true);
  fish.forEach(([id, state, length], i) => {
    dv.setUint32(fishAt + 4 + i * FISH_BYTES, id, true);
    bytes.set([state, length], fishAt + 8 + i * FISH_BYTES);
  });
  const slugAt = fishAt + 4 + fish.length * FISH_BYTES, spiralAt = slugAt + 4 + slugs.length * SLUG_BYTES;
  dv.setUint32(slugAt, slugs.length, true);
  slugs.forEach(([id, ...rest], i) => {
    dv.setUint32(slugAt + 4 + i * SLUG_BYTES, id, true);
    bytes.set(rest, slugAt + 8 + i * SLUG_BYTES);
  });
  dv.setUint32(spiralAt, spirals.length, true);
  spirals.forEach(([x, y, layer, across], i) => {
    dv.setUint16(spiralAt + 4 + i * SPIRAL_BYTES, x, true);
    dv.setUint16(spiralAt + 6 + i * SPIRAL_BYTES, y, true);
    bytes.set([layer, across], spiralAt + 8 + i * SPIRAL_BYTES);
  });
  return bytes;
}

test("the_picture_is_read_animal_by_animal", () => {
  const a = parseAnimals(picture([[7, 105, 32, 0, ROCK, 1, 1], [4_000_000_000, 0, 65535, 0, BACK, 0, 0]]));
  assert.equal(a.n, 2);
  assert.deepEqual([...a.id], [7, 4_000_000_000]);
  assert.deepEqual([a.x[0], a.y[1]], [Math.fround(10.5), Math.fround(6553.5)]);
  assert.deepEqual([a.layer[0], a.stage[0], a.flags[0], a.layer[1]], [ROCK, 1, 1, BACK]);
  assert.equal(parseAnimals(picture([])).n, 0);
  // a length that does not fit its count is refused
  assert.equal(parseAnimals(picture([[1, 0, 0, 0, 0, 0, 0]]).subarray(0, 10)), null);
  assert.equal(parseAnimals(new Uint8Array(2)), null);
});

test("crabs_say_what_they_do", () => {
  const rows = [[7, 0, 0, 5, ROCK, 1, 1], [8, 0, 0, 5, ROCK, 1, 1]];
  const a = parseAnimals(picture(rows, [[7, 0b1000], [8, 0b110010]]));
  assert.equal(a.n, 2);
  assert.deepEqual(a.crab.get(7), { doing: "shelter", hidden: true, soft: false, brood: false });
  assert.deepEqual(a.crab.get(8), { doing: "hunt", hidden: false, soft: true, brood: true });
  assert.equal(parseAnimals(picture(rows)).crab.size, 0, "a tank without crabs");
  assert.equal(parseAnimals(picture(rows, [[7, 0]]).subarray(0, -1)), null, "a cut tail");
  assert.equal(parseAnimals(picture(rows).subarray(0, -4)), null, "protocol 13's picture");
});

test("an_animal_is_drawn_at_its_own_place_at_a_depth_of_its_own_in_its_layer", () => {
  const a = parseAnimals(picture([[1, 100, 40, 0, ROCK, 1, 0], [2, 100, 40, 0, FRONT, 1, 0]]));
  const tankW = 300, cellPx = 4;
  // fine cell (10, 4) is art pixel (20, 8) at the front glass, drawn at its own depth (animalplace.js)
  const dr = depthOf(ROCK, false, "none", 1), df = depthOf(FRONT, false, "none", 2);
  assert.deepEqual(placeOf(a, 0, tankW, cellPx), [...project(tankW, 20, 8, dr), dr]);
  assert.deepEqual(placeOf(a, 1, tankW, cellPx).slice(0, 2), project(tankW, 20, 8, df));
  assert.ok(ANIMAL_BANDS[1][1] < ANIMAL_BANDS[0][0] && ANIMAL_BANDS[0][1] < ANIMAL_BANDS[2][0]);
});

test("a_click_picks_the_nearest_animal_front_first", () => {
  const tankW = 300, cellPx = 4;
  const a = parseAnimals(picture([[1, 100, 40, 0, ROCK, 1, 0], [2, 100, 40, 0, FRONT, 1, 0], [3, 2000, 400, 0, ROCK, 1, 0]]));
  const [rx, ry] = placeOf(a, 0, tankW, cellPx);
  const [fx, fy] = placeOf(a, 1, tankW, cellPx);
  const placeAt = (b) => (i) => {
    const [px, py, depth] = placeOf(b, i, tankW, cellPx);
    return { px, py, depth };
  };
  assert.equal(animalAt(a, placeAt(a), fx, fy), 1);
  // only the rock layer's in reach
  const far = parseAnimals(picture([[1, 100, 40, 0, ROCK, 1, 0]]));
  assert.equal(animalAt(far, placeAt(far), rx + 1, ry), 0);
  assert.equal(animalAt(far, placeAt(far), rx + PICK_PX + 1, ry), -1);
  assert.equal(animalAt(null, placeAt(far), rx, ry), -1);
});

test("a_copepod_is_drawn_at_its_opacity", () => {
  assert.equal(COPEPOD_ALPHA, 0.35);
  const tankW = 40, tankH = 20, cellPx = 4;
  const pixels = new Uint8ClampedArray(tankW * tankH * 4);
  const a = parseAnimals(picture([[1, 100, 40, 0, ROCK, 1, 0]]));
  drawAnimals(pixels, tankW, cellPx, a, "rock", () => [200, 100, 50], null, null, null, null, () => COPEPOD_ALPHA);
  const [px, py] = placeOf(a, 0, tankW, cellPx);
  const o = (Math.floor(py) * tankW + Math.floor(px)) * 4;
  // over a black pixel, 0.35 of its colour
  assert.deepEqual([pixels[o], pixels[o + 1], pixels[o + 2]], [70, 35, 18]);
  // over a grey one, mixed
  pixels[o] = pixels[o + 1] = pixels[o + 2] = 100;
  drawAnimals(pixels, tankW, cellPx, a, "rock", () => [200, 100, 50], null, null, null, null, () => COPEPOD_ALPHA);
  assert.deepEqual([pixels[o], pixels[o + 1], pixels[o + 2]], [135, 100, 83]);
});

test("each_animal_is_one_pixel_of_its_colour_and_the_rock_hides_the_back_layer", () => {
  const tankW = 40, tankH = 20, cellPx = 4;
  const pixels = new Uint8ClampedArray(tankW * tankH * 4);
  const a = parseAnimals(picture([[1, 100, 40, 0, ROCK, 1, 0], [2, 120, 40, 0, BACK, 1, 0], [3, 140, 40, 0, FRONT, 1, 0]]));
  const hidden = (px) => px > 23 && px < 26; // the back layer's animal lies there
  drawAnimals(pixels, tankW, cellPx, a, "rock", () => [200, 100, 50], null, hidden);
  const lit = [];
  for (let p = 0; p < tankW * tankH; p++) if (pixels[4 * p] === 200) lit.push(p);
  const at = (i) => {
    const [px, py] = placeOf(a, i, tankW, cellPx);
    return Math.floor(py) * tankW + Math.floor(px);
  };
  // the rock layer's animal, one pixel; the back layer's hidden; the front layer's not asked for
  assert.deepEqual(lit, [at(0)]);
  assert.ok(hidden(placeOf(a, 1, tankW, cellPx)[0]));
  // the haze is given the pixel's row and the depth
  const seen = [];
  drawAnimals(pixels, tankW, cellPx, a, "front", () => [10, 10, 10], (r, g, b, py, d) => (seen.push([py, d]), [r, g, b]));
  assert.deepEqual(seen, [[Math.floor(placeOf(a, 2, tankW, cellPx)[1]), placeOf(a, 2, tankW, cellPx)[2]]]);
});

test("rock_in_front_reads_the_rock_layers_cells", () => {
  const w = 10, h = 5, cellPx = 4, tankW = w * cellPx;
  const kinds = new Uint8Array(w * h);
  kinds[2 * w + 5] = 1;
  const [px, py] = project(tankW, 5 * cellPx + 2, 2 * cellPx + 2, 0.55);
  assert.equal(rockInFront(kinds, w, h, tankW, cellPx, px, py), true);
  assert.equal(rockInFront(kinds, w, h, tankW, cellPx, 1, 1), false);
  assert.equal(rockInFront(null, w, h, tankW, cellPx, px, py), false);
});

test("parseAnimals reads the glass layer and the heading", () => {
  const a = parseAnimals(picture([[1, 20, 30, 1, 3, 1, 1 | (4 << 1)], [2, 0, 0, 0, ROCK, 1, 1]]));
  assert.equal(a.layer[0], GLASS);
  assert.ok(Math.abs(a.heading[0] - Math.PI / 2) < 1e-6);
  assert.equal(a.heading[1], 0);
  assert.equal(a.flags[0] & 1, 1, "bit 0 is still on a surface");
  // the glass is drawn at the pane, before the front layer
  assert.equal(placeOf(a, 0, 300, 4)[2], 0);
  assert.ok(ANIMAL_BANDS[1][0] > 0);
});

test("an animal with a sprite is drawn as its sprite around its place", () => {
  const a = parseAnimals(picture([[1, 100, 40, 1, GLASS, 1, 0], [2, 100, 40, 0, ROCK, 1, 0]]));
  const tankW = 300, cellPx = 4, H = 60;
  const pixels = new Uint8ClampedArray(tankW * H * 4);
  // a 3 x 2 sprite: a clear corner, the rest two colours; anchored at its bottom middle
  const sprite = { w: 3, h: 2, px: Uint8Array.of(0, 1, 1, 2, 2, 2), ax: 1, ay: 1 };
  const colours = [null, [200, 0, 0], [0, 200, 0]];
  const spriteOf = (i) => (a.species[i] === 1 ? { sprite, colours } : null);
  drawAnimals(pixels, tankW, cellPx, a, "front", () => [9, 9, 9], null, null, spriteOf);
  const [px, py] = placeOf(a, 0, tankW, cellPx);
  const at = (x, y) => [...pixels.slice((y * tankW + x) * 4, (y * tankW + x) * 4 + 3)];
  const x0 = Math.floor(px) - 1, y0 = Math.floor(py) - 1;
  assert.deepEqual(at(x0, y0), [0, 0, 0], "clear stays clear");
  assert.deepEqual(at(x0 + 1, y0), [200, 0, 0]);
  assert.deepEqual(at(x0 + 2, y0 + 1), [0, 200, 0]);
});

test("a_click_picks_an_animal_where_it_is_drawn_now", () => {
  const a = parseAnimals(picture([[1, 100, 40, 0, ROCK, 1, 0], [2, 300, 40, 0, ROCK, 1, 0]]));
  const at = [{ px: 50, py: 30, depth: 0.5 }, { px: 80, py: 30, depth: 0.5 }];
  const placeAt = (i) => at[i];
  assert.equal(animalAt(a, placeAt, 50, 30), 0);
  at[0] = { px: 60, py: 30, depth: 0.5 };
  assert.equal(animalAt(a, placeAt, 60, 30), 0);
  assert.equal(animalAt(a, placeAt, 50, 30), -1);
});

test("an_animal_deep_in_the_rock_layer_is_hidden_behind_the_rock", () => {
  const tankW = 40, tankH = 20, cellPx = 4;
  const pixels = new Uint8ClampedArray(tankW * tankH * 4);
  const a = parseAnimals(picture([[1, 40, 40, 0, ROCK, 0, 0], [2, 60, 40, 0, ROCK, 0, 0]]));
  // both over drawn rock; one behind the rock's depth, one before it
  const at = [{ px: 10, py: 5, depth: DEPTH.rock + 0.1 }, { px: 20, py: 5, depth: DEPTH.rock - 0.1 }];
  const hidden = (px, py, d) => d > DEPTH.rock;
  drawAnimals(pixels, tankW, cellPx, a, "rock", () => [200, 100, 50], null, hidden, null, (i) => at[i]);
  assert.equal(pixels[4 * (5 * tankW + 10)], 0);
  assert.equal(pixels[4 * (5 * tankW + 20)], 200);
});

test("sprite_hit_testing_picks_clicks_anywhere_on_the_sprite_and_drawSprite_occludes_pixels", () => {
  const tankW = 60, tankH = 40, cellPx = 4;
  const a = parseAnimals(picture([[1, 150, 100, 1, ROCK, 1, 0]]));
  // 10 x 8 solid sprite anchored at bottom-middle (5, 7)
  const sprite = { w: 10, h: 8, px: new Uint8Array(80).fill(1), ax: 5, ay: 7 };
  const placeAt = () => ({ px: 30, py: 20, depth: DEPTH.rock + 0.1 });
  // Click at top-left of sprite (25, 13): 7+ px away from anchor (30, 20), hits with spriteOf
  assert.equal(animalAt(a, placeAt, 25, 13), -1);
  assert.equal(animalAt(a, placeAt, 25, 13, () => sprite), 0);
  assert.equal(animalAt(a, placeAt, 10, 10, () => sprite), -1);

  // Occlusion: hide right half (px >= 30)
  const pixels = new Uint8ClampedArray(tankW * tankH * 4);
  const colours = [null, [180, 120, 80]];
  const hidden = (px) => px >= 30;
  drawAnimals(pixels, tankW, cellPx, a, "rock", () => [0, 0, 0], null, hidden, () => ({ sprite, colours }), placeAt);
  // Left pixel (26, 15) drawn; right pixel (32, 15) occluded
  assert.equal(pixels[(15 * tankW + 26) * 4], 180);
  assert.equal(pixels[(15 * tankW + 32) * 4], 0);
});

test("fish_say_what_they_do_and_one_in_its_hole_is_not_drawn_or_picked", () => {
  const bytes = picture([[7, 100, 100, 6, ROCK, 0, 0], [8, 100, 100, 6, ROCK, 0, 0]], [], [[7, 8, 50], [8, 3 | 16, 80]]);
  const a = parseAnimals(bytes);
  assert.deepEqual(a.fish.get(7), { doing: "hide", hidden: true, startled: false, lengthMm: 50 });
  assert.deepEqual(a.fish.get(8), { doing: "wait", hidden: false, startled: true, lengthMm: 80 });
  assert.equal(animalAt(a, () => ({ px: 10, py: 10, depth: DEPTH.rock }), 10, 10), 1);
  assert.equal(parseAnimals(bytes.subarray(0, bytes.length - 1)), null, "cut short");
});

test("slugs_say_what_they_do_and_how_brown_they_are_and_their_spirals_are_read", () => {
  const rows = [[7, 100, 100, 7, ROCK, 0, 0], [8, 100, 100, 7, ROCK, 0, 0]];
  const bytes = picture(rows, [], [], [[7, 8, 12, 255], [8, 3, 20, 51]], [[105, 205, FRONT, 8]]);
  const a = parseAnimals(bytes);
  assert.deepEqual(a.slug.get(7), { doing: "rest", hidden: true, lengthMm: 12, brown: 1 });
  assert.deepEqual(a.slug.get(8), { doing: "attack", hidden: false, lengthMm: 20, brown: 0.2 });
  assert.equal(animalAt(a, () => ({ px: 10, py: 10, depth: DEPTH.rock }), 10, 10), 1);
  const s = a.spirals;
  assert.deepEqual([s.n, s.x[0], s.y[0], s.layer[0], s.across[0]], [1, 10.5, 20.5, FRONT, 8]);
  for (const cut of [1, 6, 12]) assert.equal(parseAnimals(bytes.subarray(0, bytes.length - cut)), null, "cut short");
});
