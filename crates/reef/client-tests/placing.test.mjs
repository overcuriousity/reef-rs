// Snapping a frag to the places of the chosen layer in the browser (placing.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { SNAP_CELLS, cellsOverRock, levelsOf, snapAt, snapIn, spotsOf, verdictOf } from "../client/js/placing.js";
import { DEPTH, project } from "../client/js/projection.js";

// A tank of 1000 × 160 art pixels: 500 × 80 fine cells (long, so that near its end the two
// depths draw one cell far apart).
const TANK_W = 1000;
const TANK_H = 160;
const FINE_W = 500;
const FINE_H = 80;

// The places' answer from lists of [x, y, code].
const answerOf = (rock = [], front = []) => ({ rock: rock.flat(), front: front.flat() });

// The picture's art pixel where the centre of fine cell (x, y) is drawn at depth `d`.
const drawnAt = (x, y, d) => project(TANK_W, 2 * x + 1, 2 * y + 1, d);

test("codes_decode_to_levels", () => {
  assert.deepEqual(levelsOf(1 + 4 + 8), { light: "ok", flow: "ok", overRock: true });
  assert.deepEqual(levelsOf(2), { light: "too much", flow: "too little", overRock: false });
  assert.deepEqual(levelsOf(0), { light: "too little", flow: "too little", overRock: false });
  assert.equal(verdictOf(1), "light good, current weak");
  assert.equal(verdictOf(2 + 4), "light too strong, current good");
});

test("snap_picks_the_nearest_then_higher_then_left", () => {
  const spots = spotsOf(answerOf([[10, 12, 1], [12, 10, 1], [8, 10, 1], [20, 20, 1]]), FINE_W, FINE_H);
  assert.deepEqual(snapIn(spots.rock, FINE_W, FINE_H, 10, 10), { x: 8, y: 10, code: 1 });
  assert.deepEqual(snapIn(spots.rock, FINE_W, FINE_H, 19, 19), { x: 20, y: 20, code: 1 });
  // a place is its own nearest
  assert.deepEqual(snapIn(spots.rock, FINE_W, FINE_H, 12, 10), { x: 12, y: 10, code: 1 });
});

test("snap_reaches_ten_cells_not_eleven", () => {
  assert.equal(SNAP_CELLS, 10);
  const near = spotsOf(answerOf([[40, 30, 5]]), FINE_W, FINE_H);
  assert.deepEqual(snapIn(near.rock, FINE_W, FINE_H, 30, 30), { x: 40, y: 30, code: 5 });
  assert.deepEqual(snapIn(near.rock, FINE_W, FINE_H, 30, 20), { x: 40, y: 30, code: 5 }, "the corner of the square");
  assert.equal(snapIn(near.rock, FINE_W, FINE_H, 29, 30), null);
  assert.equal(snapIn(near.rock, FINE_W, FINE_H, 40, 41), null);
  // a filter leaves places out
  assert.equal(snapIn(near.rock, FINE_W, FINE_H, 40, 30, (code) => code & 8), null);
});

test("middle_snaps_only_to_rock_layer_spots", () => {
  const spots = spotsOf(answerOf([[53, 40, 1]], [[50, 40, 1]]), FINE_W, FINE_H);
  const [px, py] = drawnAt(50, 40, DEPTH.rock);
  const got = snapAt(spots, "rock", TANK_W, TANK_H, px, py);
  assert.deepEqual(got, { layer: "rock", x: 53, y: 40, code: 1, overRock: false });
});

test("front_snap_over_rock_is_searched_from_the_rock_depth", () => {
  // far from the middle, where the two depths draw a cell far apart
  const over = spotsOf(answerOf([], [[10, 20, 1 + 8]]), FINE_W, FINE_H);
  const [px, py] = drawnAt(10, 20, DEPTH.rock);
  assert.deepEqual(snapAt(over, "front", TANK_W, TANK_H, px, py), { layer: "front", x: 10, y: 20, code: 9, overRock: true });
  // the same place, not over rock, is searched from the front depth: the cell the pointer
  // means there lies more than ten cells away
  const open = spotsOf(answerOf([], [[10, 20, 1]]), FINE_W, FINE_H);
  const [fx] = [Math.floor(((px - TANK_W / 2) / (1 - 0.14 * DEPTH.front) + TANK_W / 2) / 2)];
  assert.ok(Math.abs(fx - 10) > SNAP_CELLS, `${fx}`);
  assert.equal(snapAt(open, "front", TANK_W, TANK_H, px, py), null);
  // both kinds near: the one drawn nearer the pointer wins
  const both = spotsOf(answerOf([], [[10, 20, 1 + 8], [fx, 20, 1]]), FINE_W, FINE_H);
  const [qx, qy] = drawnAt(fx, 20, DEPTH.front);
  assert.equal(snapAt(both, "front", TANK_W, TANK_H, qx, qy).x, fx);
  assert.equal(snapAt(both, "front", TANK_W, TANK_H, px, py).x, 10);
});

test("outside_the_picture_is_no_place", () => {
  const spots = spotsOf(answerOf([[0, 0, 1]], [[0, 0, 1]]), FINE_W, FINE_H);
  assert.equal(snapAt(spots, "rock", TANK_W, TANK_H, -1, 5), null);
  assert.equal(snapAt(spots, "front", TANK_W, TANK_H, 5, TANK_H), null);
  assert.equal(snapAt(null, "rock", TANK_W, TANK_H, 5, 5), null, "no map yet");
  // the picture's left edge lies beyond the rock layer's drawn left end, further than the
  // snapping reaches: a place at the layer's end does not catch it
  const [, py] = drawnAt(0, 40, DEPTH.rock);
  const edge = spotsOf(answerOf([[0, 40, 1]]), FINE_W, FINE_H);
  assert.equal(snapAt(edge, "rock", TANK_W, TANK_H, 0, py), null);
  // within the reach it does, by its true distance
  const [ex] = drawnAt(-5, 40, DEPTH.rock);
  assert.deepEqual(snapAt(edge, "rock", TANK_W, TANK_H, ex, py), { layer: "rock", x: 0, y: 40, code: 1, overRock: false });
});

test("cells_over_rock_follow_the_rock_mask", () => {
  // environment cells of 2 × 2 fine cells; a scene 4 cells wide with rock at cell (1, 1)
  const scene = { cellsWide: 4, rockMask: Uint8Array.from([0, 0, 0, 0, 0, 1, 0, 0]) };
  assert.equal(cellsOverRock([[0, 0], [1, 1]], scene), false);
  assert.equal(cellsOverRock([[0, 0], [2, 3]], scene), true);
  assert.equal(cellsOverRock([], scene), false);
});
