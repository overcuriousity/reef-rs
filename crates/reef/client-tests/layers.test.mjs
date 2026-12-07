// The layers over the tank: layers.js (the pure parts).
import { test } from "node:test";
import assert from "node:assert/strict";

import { LAYERS, NONE, rampColour, valueOf, shownNumber, legendOf, layerImage, isClick, cellUnder } from "../client/js/layers.js";

test("the_layers_are_the_servers_eight", () => {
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

test("a_layer_of_cells_veils_the_tank_and_colours_the_cells_where_the_rock_layer_is_drawn", () => {
  // a tank of 40 × 20 cells of 4 art pixels; the cells of the left half have the largest value
  const [w, h, cp] = [40, 20, 4];
  const cells = Array.from({ length: w * h }, (_, i) => (i % w < w / 2 ? 254 : NONE));
  const image = layerImage({ w, h, cells }, w * cp, h * cp, cp);
  assert.deepEqual([image.left, image.top, image.w, image.h], [0, 0, w * cp, h * cp]);
  const at = (x, y) => [...image.rgba.slice(4 * (y * w * cp + x), 4 * (y * w * cp + x) + 4)];
  // every pixel shows the cell the picture draws there (the rock layer lies back in the tank)
  let coloured = 0;
  for (let y = 0; y < h * cp; y++) {
    for (let x = 0; x < w * cp; x++) {
      const cell = cellUnder(w * cp, cp, x + 0.5, y + 0.5);
      const inside = cell.x >= 0 && cell.y >= 0 && cell.x < w && cell.y < h;
      const want = inside && cell.x < w / 2;
      assert.equal(at(x, y)[3] > 200, want, `${x}, ${y}`);
      if (want) {
        assert.deepEqual(at(x, y).slice(0, 3), rampColour(1));
        coloured += 1;
      }
    }
  }
  assert.ok(coloured > 0 && coloured < (w * cp * h * cp) / 2, `${coloured}: the layer is drawn smaller than the picture`);
  // the veil alone: dark, and not opaque
  const veil = at(w * cp - 1, 0);
  assert.ok(veil[0] < 30 && veil[3] > 0 && veil[3] < 255, `${veil}`);
});

test("a_layer_of_colonies_colours_each_colony_where_it_is_drawn", () => {
  // 3 × 1 art pixels: colony index 0 in the rock layer's map, index 1 in the front's, none
  const hits = [Int32Array.from([1, 1, 0]), Int32Array.from([0, 2, 0])];
  const image = layerImage({ colonies: [[40, 0], [41, 254]] }, 3, 1, 4, hits, [40, 41]);
  const at = (x) => [...image.rgba.slice(4 * x, 4 * x + 3)];
  assert.deepEqual(at(0), rampColour(0));
  // the front layer's colony is drawn over the rock layer's
  assert.deepEqual(at(1), rampColour(1));
  assert.ok(at(2)[0] < 30);
  // a colony the answer does not name (dead, or newer than the answer) is not coloured
  const other = layerImage({ colonies: [[41, 254]] }, 3, 1, 4, hits, [40, 41]);
  assert.ok(other.rgba[0] < 30);
});

test("a_click_is_not_a_drag", () => {
  assert.equal(isClick([10, 10], 12, 12), true);
  assert.equal(isClick([10, 10], 20, 10), false);
  assert.equal(isClick(null, 10, 10), false);
});
