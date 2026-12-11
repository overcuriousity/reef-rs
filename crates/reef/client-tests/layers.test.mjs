// The layers over the tank: layers.js (the pure parts).
import { test } from "node:test";
import assert from "node:assert/strict";

import { LAYERS, NONE, COVER, rampColour, valueOf, shownNumber, legendOf, layerImage, isClick, cellUnder } from "../client/js/layers.js";
import { Scene, FACE } from "../client/js/scene.js";

// A scene of 40 × 90 cells: sand in the bottom 10 rows, a block of rock on it.
const SW = 40, SH = 90, SB = 16;
function sceneOf() {
  const k = new Uint8Array(SW * SH);
  for (let y = 0; y < SH; y++) for (let x = 0; x < SW; x++) {
    k[y * SW + x] = y >= SH - 10 ? 2 : x >= 10 && x < 30 && y >= 50 && y < 80 ? 1 : 0;
  }
  const hello = {
    protocol: 12, cell_mm: 6, cfg: { length_cells: SW, depth_m: 0.54, seed: 7 }, width: SW, height: SH,
    band_centres_nm: Array.from({ length: SB }, (_, b) => 390 + 20 * b), band_full_umol: new Array(SB).fill(20),
    scatter: 0.3, scatter_reach: 3,
  };
  return new Scene(hello, k, { grain: 0 });
}

test("the_layers_are_eight_without_animals", () => {
  assert.deepEqual(LAYERS.map((l) => l[0]),
    ["light", "current", "phototrophs", "nitrifiers", "denitrifiers", "heterotrophs", "reserve", "stress"]);
});

test("the_ramp_runs_from_dark_to_light_through_whole_colours", () => {
  assert.deepEqual(rampColour(0), [68, 1, 84]);
  assert.deepEqual(rampColour(1), [253, 231, 37]);
  assert.deepEqual(rampColour(-3), rampColour(0));
  assert.deepEqual(rampColour(7), rampColour(1));
  let last = -1;
  for (let i = 0; i <= 10; i++) {
    const c = rampColour(i / 10);
    assert.ok(c.every((v) => Number.isInteger(v) && v >= 0 && v <= 255));
    const lightness = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    assert.ok(lightness > last, `${i}: ${lightness} after ${last}`);
    last = lightness;
  }
});

test("a_byte_stands_for_a_value_evenly_or_along_the_logarithm", () => {
  assert.equal(valueOf({ lo: 0, hi: 300, log: false }, 127), 150);
  assert.equal(valueOf({ lo: 0, hi: 300, log: false }, 254), 300);
  const log = { lo: 1e-8, hi: 1e-4, log: true, unit: "mol C" };
  assert.ok(Math.abs(valueOf(log, 127) / 1e-6 - 1) < 1e-9);
  assert.deepEqual(legendOf(log), ["1.0e-8 mol C", "1.0e-4 mol C"]);
  assert.deepEqual(legendOf({ lo: 0, hi: 287.456, unit: "µmol/m²/s" }), ["0 µmol/m²/s", "287 µmol/m²/s"]);
  assert.equal(shownNumber(0.2051), "0.205");
});

test("a_layer_of_cells_veils_the_tank_and_colours_the_cell_drawn_at_each_pixel", () => {
  // the cells of the left half have the largest value
  const s = sceneOf();
  const cells = Array.from({ length: SW * SH }, (_, i) => (i % SW < SW / 2 ? 254 : NONE));
  const image = layerImage({ w: SW, h: SH, cells }, s);
  assert.deepEqual([image.left, image.top, image.w, image.h], [0, 0, s.width, s.height]);
  const at = (x, y) => [...image.rgba.slice(4 * (y * s.width + x), 4 * (y * s.width + x) + 4)];
  let coloured = 0;
  for (let y = 0; y < s.height; y++) {
    for (let x = 0; x < s.width; x++) {
      const cell = cellUnder(s, x, y);
      const want = cell !== null && cell.x < SW / 2;
      assert.equal(at(x, y)[3] === COVER, want, `${x}, ${y}`);
      if (want) {
        assert.deepEqual(at(x, y).slice(0, 3), rampColour(1));
        coloured += 1;
      }
    }
  }
  assert.ok(coloured > 0);
  // the veil alone: dark, and not opaque
  const veil = at(s.width - 1, 0);
  assert.ok(veil[0] < 30 && veil[3] > 0 && veil[3] < 255, `${veil}`);
});

test("the_overlays_sand_lies_on_the_drawn_bed", () => {
  const s = sceneOf();
  const cells = Uint8Array.from(s.kinds, (k) => (k === 2 ? 254 : NONE));
  const image = layerImage({ w: SW, h: SH, cells }, s);
  let bed = 0;
  for (let p = 0; p < s.face.length; p++) {
    const isBed = s.face[p] === FACE.bed || s.face[p] === FACE.cut;
    const coloured = image.rgba[4 * p + 3] === COVER;
    assert.equal(coloured, isBed, `pixel ${p % s.width}, ${Math.floor(p / s.width)}: bed ${isBed}, coloured ${coloured}`);
    if (isBed) bed++;
  }
  assert.ok(bed > 0);
});

test("the_bed_in_front_of_the_rock_shows_the_front_layers_values", () => {
  // the front layer: the same bed of 10 rows, open water above
  const s = sceneOf();
  const front = new Uint8Array(SW * SH);
  for (let y = SH - 10; y < SH; y++) for (let x = 0; x < SW; x++) front[y * SW + x] = 2;
  s.setKinds(s.kinds, front);
  // the rock layer's sand at the bottom of the scale, the front layer's at the top
  const cells = Uint8Array.from(s.kinds, (k) => (k === 2 ? 0 : NONE));
  const fronts = Uint8Array.from(front, (k) => (k === 2 ? 254 : NONE));
  const image = layerImage({ w: SW, h: SH, cells, front: fronts }, s);
  let inFront = 0;
  let behind = 0;
  for (let p = 0; p < s.face.length; p++) {
    if (image.rgba[4 * p + 3] !== COVER) continue;
    const colour = [...image.rgba.slice(4 * p, 4 * p + 3)];
    if (s.frontIndexAt[p] >= 0) {
      assert.deepEqual(colour, rampColour(1), `front pixel ${p}`);
      inFront++;
    } else {
      assert.deepEqual(colour, rampColour(0), `rock layer pixel ${p}`);
      behind++;
    }
  }
  assert.ok(inFront > 0 && behind > 0, `${inFront} in front, ${behind} behind`);
  // an answer without the front layer's values shows the rock layer's there
  const old = layerImage({ w: SW, h: SH, cells }, s);
  for (let p = 0; p < s.face.length; p++) {
    if (old.rgba[4 * p + 3] === COVER) assert.deepEqual([...old.rgba.slice(4 * p, 4 * p + 3)], rampColour(0));
  }
});

test("a_layer_of_colonies_colours_each_colony_where_it_is_drawn", () => {
  // 3 × 1 art pixels: colony index 0 in the rock layer's map, index 1 in the front's, none
  const hits = [Int32Array.from([1, 1, 0]), Int32Array.from([0, 2, 0])];
  const image = layerImage({ colonies: [[40, 0], [41, 254]] }, { width: 3, height: 1, cellIndexAt: null }, hits, [40, 41]);
  const at = (x) => [...image.rgba.slice(4 * x, 4 * x + 3)];
  assert.deepEqual(at(0), rampColour(0));
  // the front layer's colony is drawn over the rock layer's
  assert.deepEqual(at(1), rampColour(1));
  assert.ok(at(2)[0] < 30);
  // a colony the answer does not name (dead, or newer than the answer) is not coloured
  const other = layerImage({ colonies: [[41, 254]] }, { width: 3, height: 1, cellIndexAt: null }, hits, [40, 41]);
  assert.ok(other.rgba[0] < 30);
});

test("a_click_is_not_a_drag", () => {
  assert.equal(isClick([10, 10], 12, 12), true);
  assert.equal(isClick([10, 10], 20, 10), false);
  assert.equal(isClick(null, 10, 10), false);
});

test("an_answer_for_another_grid_colours_nothing", () => {
  const s = sceneOf();
  const cells = new Array((SW + 1) * SH).fill(254);
  const image = layerImage({ w: SW + 1, h: SH, cells }, s);
  for (let p = 0; p < s.width * s.height; p++) assert.notEqual(image.rgba[4 * p + 3], COVER);
});

test("every_pixel_of_the_drawn_bed_is_a_sand_cell_for_the_inspector", () => {
  const s = sceneOf();
  let n = 0;
  for (let py = 0; py < s.height; py++) for (let px = 0; px < s.width; px++) {
    const f = s.face[py * s.width + px];
    if (f !== FACE.bed && f !== FACE.cut) continue;
    const cell = cellUnder(s, px + 0.5, py + 0.5);
    assert.ok(cell && s.kinds[cell.y * SW + cell.x] === 2, `pixel ${px}, ${py}`);
    n++;
  }
  assert.ok(n > 1000);
});

test("the_cell_map_says_when_it_is_drawn_anew", () => {
  const s = sceneOf();
  const before = s.cellMaps;
  s.setKinds(s.kinds);
  assert.equal(s.cellMaps, before + 1);
});

test("the_current_layer_draws_arrows_of_the_chosen_depth_layers", async () => {
  const { currentImage } = await import("../client/js/layers.js");
  const hello = { slabs: 8, width: 12, height: 12, cell_mm: 6, flow_full_m_s: 1.0 };
  const scene = { width: 48, height: 48, cellPx: 4, depthPx: 200 };
  // the rock layer's slabs move to the right at 0.08 m/s, the others are still
  const v = new Int8Array(3 * 8 * 12 * 12);
  for (let s = 3; s < 6; s++) for (let i = 0; i < 144; i++) v[3 * (s * 144 + i)] = 10;
  const current = { slabs: 8, w: 12, h: 12, v };
  const answer = { lo: 0, hi: 0.1, log: false, unit: "m/s" };
  const opaque = (image) => {
    let n = 0;
    for (let p = 0; p < image.w * image.h; p++) if (image.rgba[4 * p + 3] === 255) n++;
    return n;
  };
  const front = currentImage(answer, scene, current, hello, ["front"]);
  assert.deepEqual([front.left, front.top, front.w, front.h], [0, 0, 48, 48]);
  assert.equal(opaque(front), 0, "the still front layer has no arrows, only the veil");
  const rock = currentImage(answer, scene, current, hello, ["rock"]);
  assert.ok(opaque(rock) > 4, String(opaque(rock)));
  assert.equal(opaque(currentImage(answer, scene, current, hello, ["front", "rock", "back"])), opaque(rock));
});

test("front_glass_surface_renders_glass_tiles_on_the_layer_scale", () => {
  const s = sceneOf();
  // glass_tile = 4 cells -> 16 art px; tilesW = ceil(40 / 4) = 10
  const glass = new Array(10 * Math.ceil(SH / 4)).fill(NONE);
  glass[0] = 254;
  const img = layerImage({ w: SW, h: SH, cells: new Array(SW * SH).fill(NONE), glass, glass_tile: 4 }, s, null, [], "glass");
  const at = (x, y) => [...img.rgba.slice(4 * (y * s.width + x), 4 * (y * s.width + x) + 4)];
  assert.equal(at(0, 0)[3], COVER);
  assert.deepEqual(at(0, 0).slice(0, 3), rampColour(1));
  assert.notEqual(at(20, 0)[3], COVER);
});
