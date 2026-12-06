// A new aquarium's size, seeds and summary (newtank.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { fourSeeds, ratioText, shapeLine, sizeOf, summaryOf } from "../client/js/newtank.js";

test("the_size_is_cells_metres_and_litres", () => {
  const reference = sizeOf(129.6, 65);
  assert.equal(reference.length_cells, 216);
  assert.equal(reference.depth_m, 0.65);
  assert.equal(reference.litres.toFixed(1), "454.9");
  // brought into what a tank can have
  assert.deepEqual([sizeOf(10, 10).length_cells, sizeOf(10, 10).depth_m], [75, 0.3]);
  assert.deepEqual([sizeOf(900, 900).length_cells, sizeOf(900, 900).depth_m], [417, 0.7]);
});

test("four_seeds_differ", () => {
  const given = [0.5, 0.5, 0.25, 0.5, 0.75, 0.999];
  let i = 0;
  const seeds = fourSeeds(() => given[i++]);
  assert.equal(seeds.length, 4);
  assert.equal(new Set(seeds).size, 4);
  assert.ok(seeds.every((s) => Number.isInteger(s) && s >= 0 && s < 2 ** 32));
  assert.equal(seeds[0], 2 ** 31);
});

test("the_summary_names_the_tank_and_the_archive", () => {
  const size = sizeOf(120, 55);
  const fresh = summaryOf(size, null);
  assert.equal(fresh[0], "120 cm long, 55 cm deep, 54 cm high: 356 litres.");
  assert.equal(fresh.length, 1, "no prose: the tank and nothing else");
  assert.ok(!fresh.join(" ").includes("archived"));
  const replacing = summaryOf(size, 124);
  assert.equal(replacing[1], "Your aquarium of tank day 124 will be archived first.");
  // day 0 is a tank too
  assert.equal(summaryOf(size, 0).length, 2);
});

test("the_tanks_front_is_shown_beside_the_windows_shape", () => {
  assert.equal(ratioText(1920, 1080), "1.78 : 1");
  assert.equal(ratioText(1, 0), "?");
  // 96 cm long and 54 cm high is 16 to 9
  assert.equal(shapeLine(sizeOf(96, 50), 1920, 1080), "Front 1.78 : 1, this window 1.78 : 1");
  assert.equal(shapeLine(sizeOf(129.6, 65), 1280, 800), "Front 2.40 : 1, this window 1.60 : 1");
});
