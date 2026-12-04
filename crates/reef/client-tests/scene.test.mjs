// The lit picture of the tank: scene.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { Scene, rockFactor, rockPit, channelLight, lampColours, lampChannelsOf, lampRetryS } from "../client/js/scene.js";
import { makeConverter, srgbByte } from "../client/js/colour.js";
import { REFLECTANCE, GRAIN, ROCK_TEXTURE, ROCK_PIT } from "../client/js/palette.js";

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
  const s = new Scene(hello(), { rockTexture: 0 });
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
  const s = new Scene(hello(), { rockTexture: 0 });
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
  // the bed's top row lit alike in every column, the sand below it dark in the picture
  const s = new Scene(hello());
  const light = lightOf(0);
  for (let x = 0; x < W; x++) setCell(light, x, 170, 200);
  s.update(light, clearFilms());
  assertGrainOf(s, 0, 170, 200, REFLECTANCE.sand);
  for (const d of [1, 2, 5, 9]) {
    for (let x = 0; x < W; x++) assertGrainOf(s, x, 170 + d, 200 * Math.exp(-d / REACH), REFLECTANCE.sand);
  }
  const mean = (x, y) => cellPixels(s, x, y).map(sum).reduce((a, v) => a + v) / 4;
  assert.ok(mean(0, 171) > mean(0, 173) && mean(0, 173) > mean(0, 176) && mean(0, 176) > 0);
});

test("sand_under_rock_takes_the_rocks_light", () => {
  // rock in rows 160 to 169 straight on the sand, its bottom row lit alike in every column
  const k = kinds();
  for (let y = 160; y < 170; y++) for (let x = 0; x < W; x++) k[y * W + x] = 1;
  const slots = k.filter((v) => v !== 0).length;
  const s = new Scene(hello({ kinds: k }));
  const light = lightOf(0);
  for (let x = 0; x < W; x++) setCell(light, x, 169, 150);
  s.update(light, new Uint8Array(slots * B).fill(255));
  for (const d of [1, 2, 4]) {
    for (let x = 0; x < W; x++) assertGrainOf(s, x, 169 + d, 150 * Math.exp(-d / REACH), REFLECTANCE.sand);
  }
  // rock is never filled in
  assert.deepEqual(cellPixels(s, 0, 160), [[0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]]);
});

// A tank 40 cells wide and 12 tall for the bed's fill: rock in rows 0 to 5 (row 5 is what
// lights the bed; `water` lists columns where row 5 is water instead), dark sand in rows 6
// to 11. `row5` gives row 5's light per column. No grain, so light levels can be compared.
const WIDE = 40;
function wideBed(row5, water = []) {
  const k = new Array(WIDE * 12).fill(1);
  for (let x = 0; x < WIDE; x++) for (let y = 6; y < 12; y++) k[y * WIDE + x] = 2;
  for (const x of water) k[5 * WIDE + x] = 0;
  const h = hello({ width: WIDE, height: 12, kinds: k, cfg: { length_cells: WIDE, depth_m: 0.3, seed: 7 } });
  const s = new Scene(h, { grain: 0 });
  const light = new Uint8Array(WIDE * 12 * B);
  for (let x = 0; x < WIDE; x++) light.fill(row5(x), (5 * WIDE + x) * B, (5 * WIDE + x + 1) * B);
  s.update(light, new Uint8Array(k.filter((v) => v !== 0).length * B).fill(255));
  return s;
}
// The linear blue of cell (x, y) of a scene without grain (decoded from its byte).
function blueAt(s, x, y) {
  const v = s.pixels[((2 * y) * s.width + 2 * x) * 4 + 2] / 255;
  return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
}
function sandBlue(level) {
  const lin = new Float64Array(4);
  makeConverter(BAND_NM, FULL).shown(new Array(B).fill(level), REFLECTANCE.sand, lin, 0);
  return lin[2];
}

test("the_bed_under_a_step_in_the_light_has_no_jump_above_an_eighth_of_the_step", () => {
  const s = wideBed((x) => (x < WIDE / 2 ? 120 : 60));
  const y = 8; // three cells below the lit rock
  const f = Math.exp(-3 / REACH);
  const step = sandBlue(120 * f) - sandBlue(60 * f);
  // one byte of the transfer curve, at these levels, in linear terms
  const byte = 0.004;
  for (let x = 1; x < WIDE; x++) {
    const jump = Math.abs(blueAt(s, x, y) - blueAt(s, x - 1, y));
    assert.ok(jump <= step / 8 + byte, `columns ${x - 1} and ${x}: ${jump} against a step of ${step}`);
  }
  // far from the step, the bed has the light of the rock above it
  assert.ok(Math.abs(blueAt(s, 0, y) - sandBlue(120 * f)) <= byte);
  assert.ok(Math.abs(blueAt(s, WIDE - 1, y) - sandBlue(60 * f)) <= byte);
});

test("a_bed_under_a_dark_cave_is_dimmer_than_its_lit_neighbours_but_not_black", () => {
  const cave = [16, 17, 18, 19, 20, 21, 22, 23];
  const s = wideBed((x) => (cave.includes(x) ? 0 : 150), cave);
  const y = 7;
  assert.ok(blueAt(s, 20, y) > 0);
  assert.ok(blueAt(s, 20, y) < blueAt(s, 14, y), `${blueAt(s, 20, y)} against ${blueAt(s, 14, y)}`);
  assert.ok(blueAt(s, 14, y) < blueAt(s, 4, y));
});

test("an_all_dark_neighbourhood_stays_black", () => {
  const s = wideBed((x) => (x === 0 ? 150 : 0));
  for (let y = 6; y < 12; y++) {
    assert.ok(blueAt(s, 3, y) > 0, `row ${y}`);
    for (let x = 9; x < WIDE; x++) assert.equal(blueAt(s, x, y), 0, `column ${x} row ${y}`);
  }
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
  const lit = new Scene(hello(), { grain: 0 });
  const flat = new Scene(hello(), { grain: 0, rockTexture: 0 });
  lit.update(lightOf(150), clearFilms());
  flat.update(lightOf(150), clearFilms());
  let rockChanged = false;
  for (let y = 100; y < 110; y++) {
    for (let x = 0; x < 3; x++) {
      if (JSON.stringify(cellPixels(lit, x, y)) !== JSON.stringify(cellPixels(flat, x, y))) rockChanged = true;
    }
  }
  assert.ok(rockChanged);
  assert.deepEqual(cellPixels(lit, 1, 175), cellPixels(flat, 1, 175));
  assert.deepEqual(cellPixels(lit, 3, 50), cellPixels(flat, 3, 50));
  const night = new Scene(hello());
  night.update(lightOf(0), clearFilms());
  for (let i = 0; i < night.pixels.length; i += 4) {
    assert.equal(night.pixels[i] + night.pixels[i + 1] + night.pixels[i + 2], 0);
  }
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

test("updating_leaves_the_pictures_as_they_were", () => {
  const s = new Scene(hello());
  const light = lightOf(0);
  setCell(light, 0, 170, 200);
  setCell(light, 2, 100, 120);
  const films = clearFilms();
  films.fill(90, 0, B);
  const lightBefore = Uint8Array.from(light);
  const filmsBefore = Uint8Array.from(films);
  s.update(light, films);
  assert.deepEqual(light, lightBefore);
  assert.deepEqual(films, filmsBefore);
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
