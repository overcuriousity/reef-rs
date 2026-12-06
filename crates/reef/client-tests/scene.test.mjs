// The lit picture of the tank: scene.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { Scene, rockFactor, rockPit, channelLight, lampColours, lampChannelsOf, lampRetryS } from "../client/js/scene.js";
import { makeConverter, srgbByte } from "../client/js/colour.js";
import { REFLECTANCE, GRAIN, ROCK_TEXTURE, ROCK_PIT } from "../client/js/palette.js";

const W = 4;
const H = 90;
const B = 16;
const BAND_NM = Array.from({ length: B }, (_, b) => 390 + 20 * b);
const FULL = new Array(B).fill(20);
const REACH = 3;
const SCATTER = 0.1;

// Water above a rock ledge (rows 50 to 54, columns 0 to 2; column 3 stays water), water
// below it, sand in the bottom five rows.
function kinds() {
  const k = new Array(W * H).fill(0);
  for (let y = 50; y < 55; y++) for (let x = 0; x < 3; x++) k[y * W + x] = 1;
  for (let y = 85; y < H; y++) for (let x = 0; x < W; x++) k[y * W + x] = 2;
  return k;
}
function hello(over = {}) {
  return {
    protocol: 6,
    cell_mm: 6,
    cfg: { length_cells: W, depth_m: 0.3, seed: 7 },
    width: W,
    height: H,
    band_centres_nm: BAND_NM,
    band_full_umol: FULL,
    scatter: SCATTER,
    scatter_reach: REACH,
    ...over,
  };
}
// A scene of `h` with the rock layer's kinds `k`, as the page gives it the kinds picture.
function sceneOf(h = hello(), options = {}, k = kinds()) {
  const s = new Scene(h, options);
  s.setKinds(Uint8Array.from(k));
  return s;
}
const SLOTS = kinds().filter((k) => k !== 0).length;
const clearFilms = () => new Uint8Array(SLOTS * B).fill(255);
const lightOf = (v) => new Uint8Array(W * H * B).fill(v);
function setCell(light, x, y, v) {
  light.fill(v, (y * W + x) * B, (y * W + x + 1) * B);
}
// The slot of cell (x, y): its index among the cells that are not water.
function slotOf(x, y) {
  const k = kinds();
  let n = 0;
  for (let i = 0; i < y * W + x; i++) if (k[i] !== 0) n++;
  return n;
}
// The 4 × 4 art pixels of cell (x, y), each [r, g, b].
const CP = 4;
function cellPixels(scene, x, y) {
  const out = [];
  for (let j = 0; j < CP; j++) {
    for (let i = 0; i < CP; i++) {
      const at = ((CP * y + j) * scene.width + CP * x + i) * 4;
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

test("a_cell_of_6_mm_is_four_art_pixels_each_way", () => {
  const s = new Scene(hello());
  assert.equal(s.cellPx, 4);
  assert.equal(s.width, 16);
  assert.equal(s.height, 360);
  assert.equal(s.pixels.length, 16 * 360 * 4);
  const small = new Scene(hello({ width: 5, height: 3 }));
  assert.equal(small.width, 20);
  assert.equal(small.height, 12);
  // the reference tank, 216 cells long, is as large on the screen as it was with 432 cells of 3 mm
  const ref = new Scene(hello({ width: 216 }));
  assert.equal(ref.width, 864);
  assert.equal(ref.height, 360);
});

test("a_cell_size_that_is_no_whole_number_of_art_pixels_is_refused", () => {
  assert.throws(() => new Scene(hello({ cell_mm: 4 })), /cell_mm/);
  assert.throws(() => new Scene(hello({ cell_mm: undefined })), /cell_mm/);
});

test("with_no_light_everything_is_black", () => {
  const s = sceneOf();
  s.update(lightOf(0), clearFilms());
  for (let i = 0; i < s.pixels.length; i += 4) {
    assert.deepEqual([s.pixels[i], s.pixels[i + 1], s.pixels[i + 2], s.pixels[i + 3]], [0, 0, 0, 255]);
  }
});

test("lit_rock_is_brighter_than_the_back_wall", () => {
  const s = sceneOf();
  s.update(lightOf(200), clearFilms());
  const rock = Math.min(...cellPixels(s, 0, 50).map(sum));
  const wall = Math.max(...cellPixels(s, 3, 50).map(sum));
  assert.ok(rock > wall, `rock ${rock}, back wall ${wall}`);
  assert.ok(wall > 0);
});

test("open_water_shows_the_back_pane_at_the_scatter_share", () => {
  // The back pane is a face lit from the side, like a rock's front face: it gets the scatter
  // share of the water's light. Same light on water and rock: the water is the back pane's
  // reflectance times scatter under it (no grain), the rock its own reflectance (with grain).
  const s = sceneOf(hello(), { rockTexture: 0 });
  s.update(lightOf(150), clearFilms());
  const conv = makeConverter(BAND_NM, FULL);
  const lin = new Float64Array(4);
  conv.shown(new Array(B).fill(150), REFLECTANCE.backWall.map((r) => r * SCATTER), lin, 0);
  const want = [srgbByte(lin[0]), srgbByte(lin[1]), srgbByte(lin[2])];
  for (const p of cellPixels(s, 3, 50)) {
    for (let c = 0; c < 3; c++) assert.ok(Math.abs(p[c] - want[c]) <= 1, `water ${p} against ${want}`);
  }
  assertGrainOf(s, 0, 50, 150, REFLECTANCE.rock);
});

test("a_rock_cell_is_drawn_with_the_light_the_picture_gives_it", () => {
  const s = sceneOf(hello(), { rockTexture: 0 });
  const light = lightOf(0);
  setCell(light, 0, 50, 200);
  setCell(light, 1, 50, 100);
  setCell(light, 0, 51, 150);
  setCell(light, 1, 51, 150);
  s.update(light, clearFilms());
  const bright = cellPixels(s, 0, 50).map(sum);
  const dim = cellPixels(s, 1, 50).map(sum);
  assert.ok(Math.min(...bright) > Math.max(...dim), `${bright} against ${dim}`);
  assertGrainOf(s, 0, 50, 200, REFLECTANCE.rock);
  assertGrainOf(s, 1, 50, 100, REFLECTANCE.rock);
  // equal light, equal pixels up to grain
  assertGrainOf(s, 0, 51, 150, REFLECTANCE.rock);
  assertGrainOf(s, 1, 51, 150, REFLECTANCE.rock);
  // a rock cell the picture leaves dark is dark, whatever lit rock is above it
  assert.deepEqual(cellPixels(s, 0, 52), new Array(CP * CP).fill([0, 0, 0]));
});

// A tank 12 cells wide and 12 tall: open water in rows 0 to 7 except a rock block in columns
// 2 to 6, rows 2 to 7, with a closed cave (water) at columns 3 to 5, rows 4 to 5; sand in rows
// 8 to 11. The light picture: open water 200 in rows 0 to 3 and 160 below, the rock's top row
// 180, the bed's surface 150 where water is above it; the cave, the rest of the rock and the
// rest of the sand dark. No grain, so pixels can be compared.
const CW = 12;
const CH = 12;
function caveTank(lit = true) {
  const k = new Array(CW * CH).fill(0);
  for (let y = 2; y < 8; y++) for (let x = 2; x < 7; x++) k[y * CW + x] = 1;
  for (let y = 4; y < 6; y++) for (let x = 3; x < 6; x++) k[y * CW + x] = 0;
  for (let y = 8; y < CH; y++) for (let x = 0; x < CW; x++) k[y * CW + x] = 2;
  const h = hello({ width: CW, height: CH, cfg: { length_cells: CW, depth_m: 0.3, seed: 7 } });
  const s = sceneOf(h, { grain: 0, rockTexture: 0 }, k);
  const light = new Uint8Array(CW * CH * B);
  const set = (x, y, v) => light.fill(v, (y * CW + x) * B, (y * CW + x + 1) * B);
  if (lit) {
    for (let y = 0; y < 8; y++) {
      for (let x = 0; x < CW; x++) if (k[y * CW + x] === 0 && (x < 2 || x > 6 || y < 2)) set(x, y, y < 4 ? 200 : 160);
    }
    for (let x = 2; x < 7; x++) set(x, 2, 180);
    for (let x = 0; x < CW; x++) if (x < 2 || x > 6) set(x, 8, 150);
  }
  s.update(light, new Uint8Array(k.filter((v) => v !== 0).length * B).fill(255));
  return s;
}
// What the converter gives `reflectance` under `level` in every band, as bytes.
function pixelOf(level, reflectance) {
  const lin = new Float64Array(4);
  makeConverter(BAND_NM, FULL).shown(new Array(B).fill(level), reflectance, lin, 0);
  return [srgbByte(lin[0]), srgbByte(lin[1]), srgbByte(lin[2])];
}

test("water_in_a_closed_cave_shows_the_back_pane_like_open_water_of_its_row", () => {
  const s = caveTank();
  const back = pixelOf(160, REFLECTANCE.backWall.map((r) => r * SCATTER));
  assert.ok(sum(back) > 0);
  for (const y of [4, 5]) {
    assert.deepEqual(cellPixels(s, 4, y), cellPixels(s, 10, y));
    assert.deepEqual(cellPixels(s, 4, y)[0], back);
  }
  // rock the picture leaves dark stays dark
  assert.deepEqual(cellPixels(s, 4, 6), new Array(CP * CP).fill([0, 0, 0]));
});

test("dark_sand_under_rock_is_lit_like_dark_sand_under_open_water", () => {
  const s = caveTank();
  // the front share of the last row with lit water (row 7: 160), with no fall-off downward
  const front = pixelOf(160 * SCATTER, REFLECTANCE.sand);
  assert.ok(sum(front) > 0);
  for (const y of [9, 10, 11]) {
    for (let x = 0; x < CW; x++) assert.deepEqual(cellPixels(s, x, y)[0], front, `cell (${x}, ${y})`);
  }
  // the bed's top row under the rock: dark in the picture, lit the same
  assert.deepEqual(cellPixels(s, 4, 8)[0], front);
});

test("lit_sand_at_the_beds_surface_keeps_its_own_light", () => {
  const s = caveTank();
  assert.deepEqual(cellPixels(s, 0, 8)[0], pixelOf(150, REFLECTANCE.sand));
  assert.ok(sum(cellPixels(s, 0, 8)[0]) > sum(cellPixels(s, 4, 8)[0]));
});

test("a_tank_with_a_cave_and_no_light_is_all_black", () => {
  const s = caveTank(false);
  for (let i = 0; i < s.pixels.length; i += 4) {
    assert.deepEqual([s.pixels[i], s.pixels[i + 1], s.pixels[i + 2], s.pixels[i + 3]], [0, 0, 0, 255]);
  }
});

test("a_brown_film_darkens_blue_more_than_red", () => {
  const clear = sceneOf();
  clear.update(lightOf(200), clearFilms());
  const filmed = sceneOf();
  const films = clearFilms();
  const slot = slotOf(0, 50);
  // low transmission in the bands up to 490 nm
  for (let b = 0; b < B; b++) if (BAND_NM[b] < 500) films[slot * B + b] = 100;
  filmed.update(lightOf(200), films);
  const before = cellPixels(clear, 0, 50);
  const after = cellPixels(filmed, 0, 50);
  for (let i = 0; i < 4; i++) {
    const redFall = (before[i][0] - after[i][0]) / before[i][0];
    const blueFall = (before[i][2] - after[i][2]) / before[i][2];
    assert.ok(blueFall > redFall, `blue falls ${blueFall}, red ${redFall}`);
    assert.ok(blueFall > 0.1);
  }
  assert.deepEqual(cellPixels(filmed, 1, 50), cellPixels(clear, 1, 50));
});

test("the_same_tank_gives_the_same_grain", () => {
  const a = sceneOf();
  const b = sceneOf();
  a.update(lightOf(200), clearFilms());
  b.update(lightOf(200), clearFilms());
  assert.deepEqual(a.pixels, b.pixels);
  // there is grain: the art pixels of one lit rock cell are not all alike
  const rock = cellPixels(a, 0, 50).map(sum);
  assert.ok(new Set(rock).size > 1, `${rock}`);
  // and another seed gives another grain
  const other = sceneOf(hello({ cfg: { length_cells: W, depth_m: 0.3, seed: 8 } }));
  other.update(lightOf(200), clearFilms());
  assert.notDeepEqual(other.pixels, a.pixels);
});

test("rock_has_a_texture_from_the_seed_and_none_at_night", () => {
  assert.equal(ROCK_TEXTURE, 0.25);
  assert.equal(ROCK_PIT, 0.35);
  // the same seed, the same texture; another seed, another
  const N = 600;
  let same = true;
  let differs = 0;
  let sum = 0;
  let pits = 0;
  let least = Infinity;
  let most = -Infinity;
  for (let y = 0; y < N; y++) {
    for (let x = 0; x < N; x++) {
      const f = rockFactor(7, x, y);
      if (f !== rockFactor(7, x, y)) same = false;
      if (Math.abs(f - rockFactor(8, x, y)) > 0.01) differs++;
      sum += f;
      if (rockPit(7, x, y)) pits++;
      if (f < least) least = f;
      if (f > most) most = f;
    }
  }
  assert.ok(same);
  assert.ok(differs > (N * N) / 2, `${differs}`);
  // within 1 ± ROCK_TEXTURE outside the pits, lower by ROCK_PIT in them
  assert.ok(most <= 1 + ROCK_TEXTURE && least >= (1 - ROCK_TEXTURE) * (1 - ROCK_PIT), `${least} to ${most}`);
  // about a quarter of the rock is pits (seed 7: 0.275), and the mean factor is what the
  // pits take away (seed 7: 0.910 against 1 - 0.35 × 0.275 = 0.904)
  const share = pits / (N * N);
  assert.ok(share > 0.15 && share < 0.35, `pits ${share}`);
  const mean = sum / (N * N);
  assert.ok(Math.abs(mean / (1 - ROCK_PIT * share) - 1) < 0.05, `mean ${mean}, pits ${share}`);
  // it is coherent: neighbouring art pixels differ little outside a pit's edge
  let steps = 0;
  for (let x = 0; x < N - 1; x++) if (Math.abs(rockFactor(7, x, 50) - rockFactor(7, x + 1, 50)) > 0.1) steps++;
  assert.ok(steps < N / 10, `${steps} jumps in a row of ${N}`);
  // in a scene: lit rock shows it, sand does not, and night stays black
  const lit = sceneOf(hello(), { grain: 0 });
  const flat = sceneOf(hello(), { grain: 0, rockTexture: 0 });
  lit.update(lightOf(150), clearFilms());
  flat.update(lightOf(150), clearFilms());
  let rockChanged = false;
  for (let y = 50; y < 55; y++) {
    for (let x = 0; x < 3; x++) {
      if (JSON.stringify(cellPixels(lit, x, y)) !== JSON.stringify(cellPixels(flat, x, y))) rockChanged = true;
    }
  }
  assert.ok(rockChanged);
  assert.deepEqual(cellPixels(lit, 1, 87), cellPixels(flat, 1, 87));
  assert.deepEqual(cellPixels(lit, 3, 25), cellPixels(flat, 3, 25));
  const night = sceneOf();
  night.update(lightOf(0), clearFilms());
  for (let i = 0; i < night.pixels.length; i += 4) {
    assert.equal(night.pixels[i] + night.pixels[i + 1] + night.pixels[i + 2], 0);
  }
});

test("updating_with_the_same_pictures_does_no_work", () => {
  const s = sceneOf();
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

test("updating_leaves_the_pictures_as_they_were", () => {
  const s = sceneOf();
  const light = lightOf(0);
  setCell(light, 0, 85, 200);
  setCell(light, 2, 50, 120);
  const films = clearFilms();
  films.fill(90, 0, B);
  const lightBefore = Uint8Array.from(light);
  const filmsBefore = Uint8Array.from(films);
  s.update(light, films);
  assert.deepEqual(light, lightBefore);
  assert.deepEqual(films, filmsBefore);
});

test("the_scene_redraws_after_new_kinds", () => {
  const s = sceneOf(hello(), { grain: 0, rockTexture: 0 });
  const light = lightOf(150);
  const films = clearFilms();
  s.update(light, films);
  // cell (3, 50) is water, the back pane
  const water = cellPixels(s, 3, 50);
  // it became rock (dead skeleton): one slot more, numbered after (2, 50)
  const k = kinds();
  k[50 * W + 3] = 1;
  s.setKinds(Uint8Array.from(k));
  assert.equal(s.slotOfCell[50 * W + 3], slotOf(2, 50) + 1);
  assert.equal(s.slotOfCell[51 * W], slotOf(0, 51) + 1);
  const more = new Uint8Array((SLOTS + 1) * B).fill(255);
  // the same light array as before: drawn again all the same, now as rock
  s.update(light, more);
  const rock = cellPixels(s, 3, 50);
  assert.notDeepEqual(rock, water);
  assert.deepEqual(rock, cellPixels(s, 2, 50));
  // even with the very same two pictures, new kinds redraw
  s.pixels.fill(0);
  s.setKinds(Uint8Array.from(k));
  s.update(light, more);
  assert.deepEqual(cellPixels(s, 3, 50), rock);
});

test("new_kinds_give_new_rock_its_texture", () => {
  const s = sceneOf(hello(), { grain: 0 });
  const flat = sceneOf(hello(), { grain: 0, rockTexture: 0 });
  const k = kinds();
  for (let y = 20; y < 25; y++) for (let x = 0; x < W; x++) k[y * W + x] = 1;
  s.setKinds(Uint8Array.from(k));
  flat.setKinds(Uint8Array.from(k));
  const films = new Uint8Array(k.filter((v) => v !== 0).length * B).fill(255);
  s.update(lightOf(150), films);
  flat.update(lightOf(150), films);
  let changed = false;
  for (let x = 0; x < W; x++) if (JSON.stringify(cellPixels(s, x, 22)) !== JSON.stringify(cellPixels(flat, x, 22))) changed = true;
  assert.ok(changed, "the new rock has no texture");
});

// two channels: one of only two bands (450 and 470 nm), one flat over all 16
const LAMP = [
  { name: "blue", spectrum: [0, 0, 0, 0.5, 0.5, ...new Array(11).fill(0)], max_umol: 40 },
  { name: "white", spectrum: new Array(16).fill(1 / 16), max_umol: 160 },
];
const LAMP_FULL = BAND_NM.map((_, b) => LAMP[0].spectrum[b] * 40 + LAMP[1].spectrum[b] * 160);

test("a_channels_light_is_its_share_of_the_full_lamp", () => {
  const out = new Float64Array(B);
  channelLight(LAMP[0], 1, LAMP_FULL, out);
  // 20 of the 30 µmol in each of its two bands
  assert.ok(Math.abs(out[3] - (255 * 20) / 30) < 1e-9);
  assert.ok(Math.abs(out[4] - (255 * 20) / 30) < 1e-9);
  assert.equal(out[2], 0);
  const white = new Float64Array(B);
  channelLight(LAMP[1], 1, LAMP_FULL, white);
  // at full level the channels together are the full lamp: 255 in every band
  for (let b = 0; b < B; b++) assert.ok(Math.abs(out[b] + white[b] - 255) < 1e-9, `band ${b}`);
  channelLight(LAMP[1], 0.25, LAMP_FULL, out);
  for (let b = 0; b < B; b++) assert.ok(Math.abs(out[b] - white[b] / 4) < 1e-9);
  // a band the full lamp has no light in
  channelLight({ spectrum: new Array(16).fill(0), max_umol: 5 }, 1, new Array(16).fill(0), out);
  assert.deepEqual([...out], new Array(16).fill(0));
});

test("the_lamps_segments_are_coloured_by_the_converter_and_darken_with_the_level", () => {
  const converter = makeConverter(BAND_NM, LAMP_FULL);
  const full = lampColours(converter, LAMP, [1, 1], LAMP_FULL);
  assert.equal(full.length, 6);
  // the same colour the converter gives a perfect white under that channel's light alone
  const spectrum = new Float64Array(B);
  const want = new Uint8ClampedArray(4);
  for (let c = 0; c < 2; c++) {
    channelLight(LAMP[c], 1, LAMP_FULL, spectrum);
    converter.toRgb(spectrum, new Float64Array(B).fill(1), want, 0);
    assert.deepEqual([...full.subarray(3 * c, 3 * c + 3)], [...want.subarray(0, 3)]);
  }
  // blue light: more blue than green
  assert.ok(full[2] > full[1], `${[...full]}`);
  const dim = lampColours(converter, LAMP, [0.1, 0.1], LAMP_FULL);
  for (let i = 0; i < 6; i++) assert.ok(dim[i] <= full[i]);
  assert.ok(dim[5] < full[5]);
  // night: black
  assert.deepEqual([...lampColours(converter, LAMP, [0, 0], LAMP_FULL)], [0, 0, 0, 0, 0, 0]);
  // levels that do not fit the lamp: no lamp is drawn
  assert.equal(lampColours(converter, LAMP, [1], LAMP_FULL), null);
});

test("the_lamp_is_asked_for_again_ever_later_up_to_a_minute", () => {
  assert.deepEqual([1, 2, 3, 4, 5, 6, 50].map(lampRetryS), [5, 10, 20, 40, 60, 60, 60]);
  // before any failure, or nonsense: the first delay
  assert.equal(lampRetryS(0), 5);
  assert.equal(lampRetryS(NaN), 5);
});

test("only_a_well_formed_answer_gives_the_lamps_channels", () => {
  const answer = () => ({ lamp: { channels: LAMP.map((c) => ({ ...c, spectrum: [...c.spectrum] })) }, lamp_caps: [1, 1] });
  assert.deepEqual(lampChannelsOf(answer(), 2), answer().lamp.channels);
  // another number of channels than hello named
  assert.equal(lampChannelsOf(answer(), 4), null);
  const broken = [
    (a) => delete a.lamp,
    (a) => (a.lamp.channels = "none"),
    (a) => (a.lamp.channels[1] = null),
    (a) => a.lamp.channels[0].spectrum.pop(),
    (a) => (a.lamp.channels[0].spectrum[3] = "0.5"),
    (a) => (a.lamp.channels[0].spectrum[3] = NaN),
    (a) => (a.lamp.channels[0].spectrum = undefined),
    (a) => delete a.lamp.channels[1].max_umol,
    (a) => (a.lamp.channels[1].max_umol = Infinity),
  ];
  for (const [i, breakIt] of broken.entries()) {
    const a = answer();
    breakIt(a);
    assert.equal(lampChannelsOf(a, 2), null, `case ${i}`);
  }
  for (const a of [null, undefined, 3, "x", []]) assert.equal(lampChannelsOf(a, 2), null);
});
