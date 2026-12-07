// The lens: lens.js (the pure parts).
import { test } from "node:test";
import assert from "node:assert/strict";

import { strainColour, regionFor, paintRegion, strainsInView, lensCellPx, LENS_CELLS, LENS_MAGNIFIED, LENS_SUB, EMPTY_GREY } from "../client/js/lens.js";

test("a_strain_keeps_its_colour", () => {
  assert.deepEqual(strainColour(7), strainColour(7));
  for (const id of [0, 1, 7, 1000, 4294967295]) {
    const c = strainColour(id);
    assert.equal(c.length, 3);
    assert.ok(c.every((v) => Number.isInteger(v) && v >= 0 && v <= 255), `${id}: ${c}`);
  }
});

test("neighbouring_ids_get_clearly_different_colours", () => {
  for (let a = 1; a <= 20; a++) {
    for (let b = a + 1; b <= 20; b++) {
      const [ca, cb] = [strainColour(a), strainColour(b)];
      assert.ok(ca.some((v, i) => Math.abs(v - cb[i]) > 30), `${a} ${ca} and ${b} ${cb}`);
    }
  }
});

test("the_region_is_clipped_at_the_edges", () => {
  // 72 mm across, as before: 12 cells of 6 mm
  assert.equal(LENS_CELLS, 12);
  assert.deepEqual(regionFor(50, 45, 216), { x: 44, y: 39, w: 12, h: 12 });
  assert.deepEqual(regionFor(0, 0, 216), { x: 0, y: 0, w: 6, h: 6 });
  assert.deepEqual(regionFor(215, 89, 216), { x: 209, y: 83, w: 7, h: 7 });
  assert.deepEqual(regionFor(2, 87, 216), { x: 0, y: 81, w: 8, h: 9 });
});

// The points of cell `i` of a row of `w` cells painted into `out`, as "r,g,b,a" strings.
function pointsOf(out, w, i) {
  const got = [];
  for (let y = 0; y < LENS_SUB; y++) {
    for (let x = 0; x < LENS_SUB; x++) {
      const at = 4 * (y * w * LENS_SUB + i * LENS_SUB + x);
      got.push([...out.slice(at, at + 4)].join());
    }
  }
  return got;
}
const count = (list, what) => list.filter((v) => v === what.join()).length;

test("water_is_transparent_and_empty_rock_is_grey", () => {
  assert.equal(LENS_SUB, 4);
  const out = new Uint8ClampedArray(2 * 16 * 4).fill(9);
  paintRegion({ x: 0, y: 0, w: 2, h: 1, cells: [null, []] }, out);
  assert.equal(count(pointsOf(out, 2, 0), [0, 0, 0, 0]), 16);
  assert.equal(count(pointsOf(out, 2, 1), [...EMPTY_GREY, 255]), 16);
});

test("a_cells_densest_strains_share_it_by_their_carbon", () => {
  const out = new Uint8ClampedArray(3 * 16 * 4);
  paintRegion({ x: 0, y: 0, w: 3, h: 1, cells: [[[7, 1e-4], [3, 1e-6]], [[7, 1e-8]], [[5, 1e-4], [8, 1e-4], [9, 1e-4 / 3]]] }, out);
  // the densest strain's colour at full strength where it is dense; the second, a hundredth
  // of it, still has its one point
  const first = pointsOf(out, 3, 0);
  assert.equal(count(first, [...strainColour(7), 255]), 15);
  assert.equal(new Set(first).size, 2);
  // alone: the whole cell, the same hue, darker, where there is little of it
  const alone = pointsOf(out, 3, 1);
  assert.equal(new Set(alone).size, 1);
  const dim = alone[0].split(",").slice(0, 3).map(Number);
  assert.ok(dim.every((v, i) => v <= strainColour(7)[i]) && dim.some((v, i) => v < strainColour(7)[i]), `${dim}`);
  assert.ok(dim.some((v) => v > EMPTY_GREY[0]), "still told from empty rock");
  // three strains at 3 : 3 : 1 have 7, 7 and 2 of the sixteen points
  const three = pointsOf(out, 3, 2);
  assert.deepEqual([5, 8, 9].map((id) => count(three, [...strainColour(id), 255])).slice(0, 2), [7, 7]);
  assert.equal(new Set(three).size, 3);
  // the strains in view, by their carbon there
  assert.deepEqual(strainsInView({ cells: [[[7, 1e-4], [3, 1e-6]], null, [[3, 1e-3]]] }).map((s) => s.id), [3, 7]);
});

test("the_glass_keeps_its_size_when_zoomed", () => {
  // 4 art pixels a cell, 2 device pixels an art pixel at the fitted size
  assert.equal(lensCellPx(4, { base: 2, zoom: 1, scale: 2 }), 4 * 2 * LENS_MAGNIFIED);
  assert.equal(lensCellPx(4, { base: 2, zoom: 6, scale: 12 }), 4 * 2 * LENS_MAGNIFIED);
});
