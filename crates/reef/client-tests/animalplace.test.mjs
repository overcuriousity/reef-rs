// Where an animal is drawn: animalplace.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { depthOf, drawPlace, spread, surfaceOf } from "../client/js/animalplace.js";
import { ANIMAL_BANDS, ANIMAL_RIM_IN_PX } from "../client/js/palette.js";
import { DEPTH, project } from "../client/js/projection.js";

// A tank of 10 x 6 environment cells: rock in cells (4..6, 3..5) of the rock layer, sand along
// the bottom row of both layers.
function world() {
  const w = 10, h = 6;
  const kinds = new Uint8Array(w * h);
  const frontKinds = new Uint8Array(w * h);
  for (let x = 0; x < w; x++) {
    kinds[(h - 1) * w + x] = 2;
    frontKinds[(h - 1) * w + x] = 2;
  }
  for (let y = 3; y < 5; y++) for (let x = 4; x < 7; x++) kinds[y * w + x] = 1;
  return { w, h, kinds, frontKinds };
}

// An animals picture of the given rows [id, x, y, layer, flags] (fine cells).
function animals(rows) {
  return {
    n: rows.length,
    id: Uint32Array.from(rows.map((r) => r[0])),
    x: Float32Array.from(rows.map((r) => r[1])),
    y: Float32Array.from(rows.map((r) => r[2])),
    layer: Uint8Array.from(rows.map((r) => r[3])),
    flags: Uint8Array.from(rows.map((r) => r[4] ?? 0)),
    species: new Uint8Array(rows.length),
    stage: new Uint8Array(rows.length),
    heading: new Float32Array(rows.length),
  };
}

const tankW = 40, cellPx = 4;
const view = { tankW, cellPx, bedY: (x, d) => 20 - 4 - 16 * d };

test("spread_is_stable_and_even", () => {
  assert.equal(spread(12345, 1), spread(12345, 1));
  assert.notEqual(spread(12345, 1), spread(12345, 2));
  const bins = new Array(10).fill(0);
  for (let id = 0; id < 10000; id++) {
    const s = spread(id, 1);
    assert.ok(s >= 0 && s < 1);
    bins[Math.floor(s * 10)]++;
  }
  for (const b of bins) assert.ok(b >= 800 && b <= 1200, `bins ${bins}`);
});

test("animals_in_open_water_fill_their_layers_depth", () => {
  for (const [layer, band] of [[1, ANIMAL_BANDS[1]], [0, ANIMAL_BANDS[0]], [2, ANIMAL_BANDS[2]]]) {
    let lo = Infinity, hi = -Infinity;
    for (let id = 0; id < 1000; id++) {
      const d = depthOf(layer, false, "none", id);
      assert.ok(d >= band[0] && d <= band[1], `layer ${layer} depth ${d}`);
      lo = Math.min(lo, d);
      hi = Math.max(hi, d);
    }
    if (layer === 1) assert.ok(hi - lo > 0.2);
  }
  assert.equal(depthOf(3, true, "glass", 7), 0);
});

test("an_animal_on_sand_or_glass_spreads_too", () => {
  const band = ANIMAL_BANDS[0];
  for (const surface of ["sand", "glass"]) {
    const a = depthOf(0, true, surface, 1), b = depthOf(0, true, surface, 2);
    assert.ok(a >= band[0] && a <= band[1] && b >= band[0] && b <= band[1]);
    assert.notEqual(a, b);
  }
});

test("an_animal_on_the_rocks_outline_is_drawn_on_the_rock", () => {
  assert.equal(depthOf(0, true, "rock", 5), DEPTH.rock);
  const w = world();
  // fine cell (9, 5) is water; the fine cell below, (9, 6), lies in rock cell (4, 3)
  const a = animals([[1, 9, 5, 0, 1], [2, 9, 5, 0, 1]]);
  const [x0, y0] = project(tankW, 9 * 2, 5 * 2, DEPTH.rock);
  const p = drawPlace(w, a, 0, view);
  const q = drawPlace(w, a, 1, view);
  assert.equal(p.depth, DEPTH.rock);
  // pulled down toward the rock, no farther than the rim, never sideways or up
  assert.ok(p.py >= y0 && p.py <= y0 + ANIMAL_RIM_IN_PX, `${p.py} against ${y0}`);
  assert.ok(Math.abs(p.px - x0) < 1e-9);
  assert.ok(p.px !== q.px || p.py !== q.py);
});

test("an_animal_on_sand_is_drawn_on_the_beds_top", () => {
  const w = world();
  // fine cell (3, 9) is water above the front layer's bottom sand row (fine rows 10 and 11)
  const a = animals([[3, 3, 9, 1, 1]]);
  const p = drawPlace(w, a, 0, view);
  const [, y] = project(tankW, 6, view.bedY(6, p.depth), p.depth);
  assert.ok(Math.abs(p.py - y) <= 1, `${p.py} against ${y}`);
});

test("surface_of_reads_the_cells_beside", () => {
  const w = world();
  assert.equal(surfaceOf(w, 0, 9, 5), "rock");
  assert.equal(surfaceOf(w, 0, 3, 9), "sand");
  assert.equal(surfaceOf(w, 0, 0, 4), "glass");
  assert.equal(surfaceOf(w, 0, 3, 3), "none");
  assert.equal(surfaceOf(w, 1, 3, 9), "sand");
  assert.equal(surfaceOf(w, 2, 9, 5), "none");
});

test("a_face_animal_is_drawn_on_the_rock_at_its_place", () => {
  const w = world();
  // fine cell (9, 7) lies in rock cell (4, 3), on its face
  const a = animals([[1, 9, 7, 4, 1], [2, 9, 7, 4, 1]]);
  const [x, y] = project(tankW, 18, 14, DEPTH.rock);
  for (const i of [0, 1]) {
    const p = drawPlace(w, a, i, view);
    assert.equal(p.depth, DEPTH.rock);
    assert.ok(Math.abs(p.px - x) < 1e-9 && Math.abs(p.py - y) < 1e-9, "not pulled like a rim animal");
  }
  assert.equal(surfaceOf(w, 4, 9, 7), "face");
});
