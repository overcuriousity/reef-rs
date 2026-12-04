// The lit picture of the tank: scene.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { Scene } from "../client/js/scene.js";
import { makeConverter, srgbByte } from "../client/js/colour.js";
import { REFLECTANCE, GRAIN } from "../client/js/palette.js";

const W = 4;
const H = 180;
const B = 16;
const BAND_NM = Array.from({ length: B }, (_, b) => 390 + 20 * b);
const FULL = new Array(B).fill(20);
const REACH = 3;
const SCATTER = 0.1;

// Water above a rock ledge (rows 100 to 109, columns 0 to 2; column 3 stays water), water
// below it, sand in the bottom ten rows.
function kinds() {
  const k = new Array(W * H).fill(0);
  for (let y = 100; y < 110; y++) for (let x = 0; x < 3; x++) k[y * W + x] = 1;
  for (let y = 170; y < H; y++) for (let x = 0; x < W; x++) k[y * W + x] = 2;
  return k;
}
function hello(over = {}) {
  return {
    protocol: 2,
    cfg: { length_cells: W, depth_m: 0.3, seed: 7 },
    width: W,
    height: H,
    kinds: kinds(),
    band_centres_nm: BAND_NM,
    band_full_umol: FULL,
    scatter: SCATTER,
    scatter_reach: REACH,
    ...over,
  };
}
const SLOTS = hello().kinds.filter((k) => k !== 0).length;
const clearFilms = () => new Uint8Array(SLOTS * B).fill(255);
const lightOf = (v) => new Uint8Array(W * H * B).fill(v);
function setCell(light, x, y, v) {
  light.fill(v, (y * W + x) * B, (y * W + x + 1) * B);
}
// The slot of cell (x, y): its index among the cells that are not water.
function slotOf(x, y) {
  const k = hello().kinds;
  let n = 0;
  for (let i = 0; i < y * W + x; i++) if (k[i] !== 0) n++;
  return n;
}
// The four art pixels of cell (x, y), each [r, g, b].
function cellPixels(scene, x, y) {
  const out = [];
  for (let j = 0; j < 2; j++) {
    for (let i = 0; i < 2; i++) {
      const at = ((2 * y + j) * scene.width + 2 * x + i) * 4;
      out.push([scene.pixels[at], scene.pixels[at + 1], scene.pixels[at + 2]]);
    }
  }
  return out;
}
const sum = (p) => p[0] + p[1] + p[2];

// Each art pixel of cell (x, y) is the colour of `reflectance` under `level` in every band,
// up to grain (a factor between 1 - GRAIN and 1 + GRAIN on the linear values).
function assertGrainOf(scene, x, y, level, reflectance) {
  const conv = makeConverter(BAND_NM, FULL);
  const lin = new Float64Array(4);
  conv.shown(new Array(B).fill(level), reflectance, lin, 0);
  for (const p of cellPixels(scene, x, y)) {
    for (let c = 0; c < 3; c++) {
      const lo = srgbByte(lin[c] * (1 - GRAIN)) - 1;
      const hi = srgbByte(lin[c] * (1 + GRAIN)) + 1;
      assert.ok(p[c] >= lo && p[c] <= hi, `cell (${x}, ${y}) channel ${c}: ${p[c]} not in ${lo}..${hi}`);
    }
  }
}

test("the_picture_is_two_art_pixels_per_cell", () => {
  const s = new Scene(hello());
  assert.equal(s.width, 8);
  assert.equal(s.height, 360);
  assert.equal(s.pixels.length, 8 * 360 * 4);
  const small = new Scene(hello({ width: 5, height: 3, kinds: new Array(15).fill(0) }));
  assert.equal(small.width, 10);
  assert.equal(small.height, 6);
});

test("with_no_light_everything_is_black", () => {
  const s = new Scene(hello());
  s.update(lightOf(0), clearFilms());
  for (let i = 0; i < s.pixels.length; i += 4) {
    assert.deepEqual([s.pixels[i], s.pixels[i + 1], s.pixels[i + 2], s.pixels[i + 3]], [0, 0, 0, 255]);
  }
});

test("lit_rock_is_brighter_than_the_back_wall", () => {
  const s = new Scene(hello());
  s.update(lightOf(200), clearFilms());
  const rock = Math.min(...cellPixels(s, 0, 100).map(sum));
  const wall = Math.max(...cellPixels(s, 3, 100).map(sum));
  assert.ok(rock > wall, `rock ${rock}, back wall ${wall}`);
  assert.ok(wall > 0);
});

test("open_water_shows_the_back_pane_at_the_scatter_share", () => {
  // The back pane is a face lit from the side, like a rock's front face: it gets the scatter
  // share of the water's light. Same light on water and rock: the water is the back pane's
  // reflectance times scatter under it (no grain), the rock its own reflectance (with grain).
  const s = new Scene(hello());
  s.update(lightOf(150), clearFilms());
  const conv = makeConverter(BAND_NM, FULL);
  const lin = new Float64Array(4);
  conv.shown(new Array(B).fill(150), REFLECTANCE.backWall.map((r) => r * SCATTER), lin, 0);
  const want = [srgbByte(lin[0]), srgbByte(lin[1]), srgbByte(lin[2])];
  for (const p of cellPixels(s, 3, 100)) {
    for (let c = 0; c < 3; c++) assert.ok(Math.abs(p[c] - want[c]) <= 1, `water ${p} against ${want}`);
  }
  assertGrainOf(s, 0, 100, 150, REFLECTANCE.rock);
});

test("a_rock_cell_is_drawn_with_the_light_the_picture_gives_it", () => {
  const s = new Scene(hello());
  const light = lightOf(0);
  setCell(light, 0, 100, 200);
  setCell(light, 1, 100, 100);
  setCell(light, 0, 101, 150);
  setCell(light, 1, 101, 150);
  s.update(light, clearFilms());
  const bright = cellPixels(s, 0, 100).map(sum);
  const dim = cellPixels(s, 1, 100).map(sum);
  assert.ok(Math.min(...bright) > Math.max(...dim), `${bright} against ${dim}`);
  assertGrainOf(s, 0, 100, 200, REFLECTANCE.rock);
  assertGrainOf(s, 1, 100, 100, REFLECTANCE.rock);
  // equal light, equal pixels up to grain
  assertGrainOf(s, 0, 101, 150, REFLECTANCE.rock);
  assertGrainOf(s, 1, 101, 150, REFLECTANCE.rock);
  // a rock cell the picture leaves dark is dark, whatever lit rock is above it
  assert.deepEqual(cellPixels(s, 0, 102), [[0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]]);
});

test("sand_below_the_bed_fades_with_depth", () => {
  const s = new Scene(hello());
  const light = lightOf(0);
  // column 0: the bed's top cell lit, the sand below it dark in the picture
  setCell(light, 0, 170, 200);
  // column 1: nothing lit in the column at all
  // column 2: lit sand two cells down, dark sand above and below it, nothing lit above
  setCell(light, 2, 172, 120);
  s.update(light, clearFilms());
  assertGrainOf(s, 0, 170, 200, REFLECTANCE.sand);
  for (const d of [1, 2, 5, 9]) assertGrainOf(s, 0, 170 + d, 200 * Math.exp(-d / REACH), REFLECTANCE.sand);
  const mean = (x, y) => cellPixels(s, x, y).map(sum).reduce((a, v) => a + v) / 4;
  assert.ok(mean(0, 171) > mean(0, 173) && mean(0, 173) > mean(0, 176) && mean(0, 176) > 0);
  const black = [[0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]];
  for (let y = 170; y < H; y++) assert.deepEqual(cellPixels(s, 1, y), black, `column 1 row ${y}`);
  assert.deepEqual(cellPixels(s, 2, 170), black);
  assert.deepEqual(cellPixels(s, 2, 171), black);
  assertGrainOf(s, 2, 174, 120 * Math.exp(-2 / REACH), REFLECTANCE.sand);
});

test("sand_under_rock_takes_the_rocks_light", () => {
  // Column 0: rock in rows 160 to 169, straight on the sand. Column 1: lit water at row 150,
  // dark water below it, a dark rock cell at row 169, then the sand. Column 2: lit rock at row
  // 165 above dark water.
  const k = kinds();
  for (let y = 160; y < 170; y++) k[y * W] = 1;
  k[169 * W + 1] = 1;
  k[165 * W + 2] = 1;
  const h = hello({ kinds: k });
  const slots = k.filter((v) => v !== 0).length;
  const s = new Scene(h);
  const light = lightOf(0);
  setCell(light, 0, 169, 150);
  setCell(light, 1, 150, 200);
  setCell(light, 2, 165, 90);
  s.update(light, new Uint8Array(slots * B).fill(255));
  for (const d of [1, 2, 4]) assertGrainOf(s, 0, 169 + d, 150 * Math.exp(-d / REACH), REFLECTANCE.sand);
  // cells between need not be lit, nor sand
  assertGrainOf(s, 1, 170, 200 * Math.exp(-20 / REACH), REFLECTANCE.sand);
  assertGrainOf(s, 2, 171, 90 * Math.exp(-6 / REACH), REFLECTANCE.sand);
  // rock is never filled in, and dark water stays dark
  const black = [[0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]];
  assert.deepEqual(cellPixels(s, 1, 169), black);
  assert.deepEqual(cellPixels(s, 1, 160), black);
  assert.deepEqual(cellPixels(s, 0, 160), black);
});

test("a_brown_film_darkens_blue_more_than_red", () => {
  const clear = new Scene(hello());
  clear.update(lightOf(200), clearFilms());
  const filmed = new Scene(hello());
  const films = clearFilms();
  const slot = slotOf(0, 100);
  // low transmission in the bands up to 490 nm
  for (let b = 0; b < B; b++) if (BAND_NM[b] < 500) films[slot * B + b] = 100;
  filmed.update(lightOf(200), films);
  const before = cellPixels(clear, 0, 100);
  const after = cellPixels(filmed, 0, 100);
  for (let i = 0; i < 4; i++) {
    const redFall = (before[i][0] - after[i][0]) / before[i][0];
    const blueFall = (before[i][2] - after[i][2]) / before[i][2];
    assert.ok(blueFall > redFall, `blue falls ${blueFall}, red ${redFall}`);
    assert.ok(blueFall > 0.1);
  }
  assert.deepEqual(cellPixels(filmed, 1, 100), cellPixels(clear, 1, 100));
});

test("the_same_tank_gives_the_same_grain", () => {
  const a = new Scene(hello());
  const b = new Scene(hello());
  a.update(lightOf(200), clearFilms());
  b.update(lightOf(200), clearFilms());
  assert.deepEqual(a.pixels, b.pixels);
  // there is grain: the art pixels of one lit rock cell are not all alike
  const rock = cellPixels(a, 0, 100).map(sum);
  assert.ok(new Set(rock).size > 1, `${rock}`);
  // and another seed gives another grain
  const other = new Scene(hello({ cfg: { length_cells: W, depth_m: 0.3, seed: 8 } }));
  other.update(lightOf(200), clearFilms());
  assert.notDeepEqual(other.pixels, a.pixels);
});

test("updating_with_the_same_pictures_does_no_work", () => {
  const s = new Scene(hello());
  const light = lightOf(200);
  const films = clearFilms();
  s.update(light, films);
  s.pixels[0] = 7;
  s.update(light, films);
  assert.equal(s.pixels[0], 7);
  // a new picture is drawn
  s.update(lightOf(200), films);
  assert.notEqual(s.pixels[0], 7);
});
