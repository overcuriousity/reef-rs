// The holes in the rock and the animals in them: holes.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { carve, holeAtCell, placeInHole } from "../client/js/holes.js";
import { project, DEPTH } from "../client/js/projection.js";

const PPC = 4 * (1 - 0.14 * DEPTH.rock);
const HOLES = [[10, 8, 30, 24], [4, 4, 6, 6]];
const body = () => ({ w: 74, h: 60, inside: new Uint8Array(74 * 60).fill(1) });

test("a_hole_is_dark_and_as_large_as_the_simulation_says", () => {
  const b = body();
  const shade = new Float32Array(b.w * b.h).fill(1);
  const at = carve(shade, b, HOLES, PPC);
  const size = (k) => at.filter((v) => v === k).length;
  const oval = (w, h) => (Math.PI / 4) * (w / 1.5) * (h / 1.5) * (PPC / 4) ** 2;
  assert.ok(Math.abs(size(1) / oval(30, 24) - 1) < 0.1, `${size(1)}`);
  assert.ok(Math.abs(size(2) / oval(6, 6) - 1) < 0.35, `${size(2)}`);
  at.forEach((k, o) => k > 0 && assert.ok(shade[o] < (k === 1 ? 0.66 : 0.96)));
  assert.equal(shade[0], 1, "the rock far from it is as it was");
});

test("a_narrow_hole_is_a_pit_darker_above_than_below", () => {
  const b = body();
  const shade = new Float32Array(b.w * b.h).fill(1);
  const at = carve(shade, b, [[10, 8, 7, 6]], PPC);
  const rows = [...at.keys()].filter((o) => at[o] === 1);
  assert.ok(shade[rows[0]] < 0.5 && shade[rows.at(-1)] > shade[rows[0]] + 0.25, `${shade[rows[0]]} ${shade[rows.at(-1)]}`);
});

test("a_crack_leans_as_the_simulation_says_and_is_open_in_its_middle", () => {
  const b = body();
  for (const lean of [0.4, -0.4]) {
    const at = carve(new Float32Array(b.w * b.h).fill(1), b, [[10, 8, 54, 18, lean]], PPC);
    const c = [10.5 * PPC, 8.5 * PPC];
    const mean = (side) => {
      const ys = [...at.keys()].filter((o) => at[o] === 1 && Math.sign((o % b.w) + 0.5 - c[0]) === side).map((o) => Math.floor(o / b.w) + 0.5 - c[1]);
      return ys.reduce((s, y) => s + y, 0) / ys.length;
    };
    assert.ok((mean(1) - mean(-1)) * Math.sign(lean) > 2, `${lean}: ${mean(-1)} ${mean(1)}`);
    const column = [...at.keys()].filter((o) => at[o] === 1 && o % b.w === Math.floor(c[0])).length;
    assert.ok(column * 1.5 * (4 / PPC) >= 0.8 * 18, `${column} pixels high`);
  }
});

test("rock_without_holes_is_as_it_was", () => {
  const b = body();
  const shade = new Float32Array(b.w * b.h).fill(1);
  assert.ok(carve(shade, b, [], PPC).every((v) => v === 0) && shade.every((v) => v === 1));
});

test("an_animal_is_in_the_hole_at_its_cell", () => {
  assert.equal(holeAtCell(HOLES, 21, 17), 1);
  assert.equal(holeAtCell(HOLES, 8.5, 8.5), 2);
  assert.equal(holeAtCell(HOLES, 30, 17), 0);
});

test("a_long_fish_shows_its_head_and_a_crab_sits_on_the_floor", () => {
  const view = { tankW: 300, cellPx: 4 };
  const [cx, cy] = project(300, 42, 34, DEPTH.rock);
  const right = placeInHole(HOLES[0], 33, { ...view, swims: true, left: false });
  const nose = right.px + 33 / 2;
  assert.ok(nose > cx && nose < cx + 10 && right.py === cy, `${nose - cx}`);
  const left = placeInHole(HOLES[0], 33, { ...view, swims: true, left: true });
  assert.ok(Math.abs(left.px - cx + (right.px - cx)) < 1e-9);
  const crab = placeInHole(HOLES[0], 0, { ...view, swims: false, left: false });
  assert.ok(crab.px === cx && crab.py > cy && crab.py < cy + 8);
});
