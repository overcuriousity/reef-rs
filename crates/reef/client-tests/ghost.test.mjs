// What is drawn over the tank's picture: the frag being placed and the selected colony's
// outline (ghost.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { FRAG_FINE_CELLS, GHOST_ALPHA, ghostImage, ghostShape, outlineImage } from "../client/js/ghost.js";
import { DEPTH, project } from "../client/js/projection.js";

// A frag of 3 x 12 fine cells with its foot at (100, 80).
const cells = [];
for (let y = 69; y <= 80; y++) for (let x = 99; x <= 101; x++) cells.push([x, y]);
const SHAPE = { layer: "rock", cells, stalks: [], tips: [{ x: 100, y: 69, dir: 0 }], grey: false };

const insideOf = (img) => {
  const out = [];
  for (let i = 0; i < img.w * img.h; i++) if (img.rgba[4 * i + 3] > 0) out.push(i);
  return out;
};

test("the_ghost_is_drawn_at_the_depth_of_its_layer_at_70_percent", () => {
  assert.equal(GHOST_ALPHA, 0.7);
  for (const layer of ["rock", "front"]) {
    const img = ghostImage({ ...SHAPE, layer }, "pink", 864);
    const inside = insideOf(img);
    assert.ok(inside.length > 20, layer);
    for (const i of inside) assert.equal(img.rgba[4 * i + 3], Math.round(255 * GHOST_ALPHA));
    // its body lies where the frag's cells are drawn at that depth (one fine cell is 2 art px)
    const d = layer === "front" ? DEPTH.front : DEPTH.rock;
    const [x0, y0] = project(864, 2 * 99, 2 * 69, d);
    const [x1, y1] = project(864, 2 * 102, 2 * 81, d);
    let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
    for (const i of inside) {
      const x = img.left + (i % img.w), y = img.top + Math.floor(i / img.w);
      minX = Math.min(minX, x); maxX = Math.max(maxX, x); minY = Math.min(minY, y); maxY = Math.max(maxY, y);
    }
    assert.ok(Math.abs(minX - x0) <= 2 && Math.abs(maxX + 1 - x1) <= 2, `${layer} x ${minX}..${maxX} against ${x0}..${x1}`);
    assert.ok(Math.abs(minY - y0) <= 2 && Math.abs(maxY + 1 - y1) <= 2, `${layer} y ${minY}..${maxY} against ${y0}..${y1}`);
  }
});

test("the_ghost_has_its_forms_colour_or_is_grey", () => {
  const mean = (img) => {
    const s = [0, 0, 0];
    const inside = insideOf(img);
    for (const i of inside) for (let k = 0; k < 3; k++) s[k] += img.rgba[4 * i + k];
    return s.map((v) => v / inside.length);
  };
  const [pr, pg] = mean(ghostImage(SHAPE, "pink", 864));
  assert.ok(pr > pg + 30, "pink is red over green");
  const [gr, gg] = mean(ghostImage(SHAPE, "green", 864));
  assert.ok(gg > gr + 30, "green is green over red");
  const grey = ghostImage({ ...SHAPE, grey: true }, "pink", 864);
  for (const i of insideOf(grey)) {
    const [r, g, b] = grey.rgba.subarray(4 * i, 4 * i + 3);
    assert.ok(r === g && g === b, "grey");
  }
  // no cells, no ghost
  assert.equal(ghostImage({ ...SHAPE, cells: [] }, "pink", 864), null);
});

test("the_ghosts_shape_is_the_fits_or_a_grey_frag_at_the_pointer", () => {
  const fit = { snapped: { layer: "front", x: 100, y: 80 }, cells, stalks: [{ steps: [[100, 80], [100, 70]], angle: 0 }],
    tips: [{ x: 100, y: 69, dir: 0 }] };
  assert.deepEqual(ghostShape(fit, { layer: "front", x: 104, y: 84 }, null),
    { layer: "front", cells, stalks: fit.stalks, tips: fit.tips, grey: false, overRock: false });
  // nothing snapped: the last frag seen, moved to the pointer's place, grey
  const none = { snapped: null, cells: [], stalks: [], tips: [] };
  const moved = ghostShape(none, { layer: "front", x: 110, y: 85 }, fit);
  assert.equal(moved.grey, true);
  assert.deepEqual(moved.cells, cells.map(([x, y]) => [x + 10, y + 5]));
  assert.deepEqual(moved.stalks[0].steps, [[110, 85], [110, 75]]);
  assert.deepEqual(moved.tips, [{ x: 110, y: 74, dir: 0 }]);
  // and before any: an upright frag of 5 cm (a stem that forks) with its foot at the place
  const plain = ghostShape(none, { layer: "rock", x: 50, y: 60 }, null);
  assert.equal(plain.grey, true);
  assert.equal(plain.layer, "rock");
  const ys = plain.cells.map(([, y]) => y);
  assert.equal(Math.max(...ys), 60);
  assert.equal(Math.max(...ys) - Math.min(...ys) + 1, FRAG_FINE_CELLS);
  assert.ok(plain.cells.some(([x, y]) => x === 50 && y === 60));
  // it forks about a centimetre (4 fine cells) above its foot, as the species does: two arms
  // of three cells there, apart
  const row = plain.cells.filter(([, y]) => y === 56).map(([x]) => x).sort((a, b) => a - b);
  assert.ok(row.length >= 6 && row[row.length - 1] - row[0] >= 5, `${row}`);
  assert.equal(plain.cells.filter(([, y]) => y === 58).length, 3, "one branch below the fork");
});

test("a_leaning_earlier_frag_is_not_moved_to_another_place", () => {
  // the earlier frag leaned right off a wall: its cells lie beside its foot, not above it
  const leaning = { snapped: { layer: "rock", x: 40, y: 50 }, stalks: [], tips: [],
    cells: Array.from({ length: 15 }, (_, k) => [40 + k, 50 - Math.floor(k / 5)]) };
  const place = { layer: "rock", x: 100, y: 80, snapped: true };
  assert.deepEqual(ghostShape(null, place, leaning), ghostShape(null, place, null));
  // an upright one is
  const upright = { snapped: { layer: "rock", x: 40, y: 50 }, stalks: [], tips: [],
    cells: Array.from({ length: 15 }, (_, k) => [40 + (k % 3) - 1, 50 - Math.floor(k / 3)]) };
  assert.deepEqual(ghostShape(null, place, upright).cells[0], [99, 80]);
});

test("the_outline_rings_the_colony_one_pixel_out_and_the_front_layer_hides_what_is_behind", () => {
  const w = 20, h = 20;
  const hits = [new Int32Array(w * h), new Int32Array(w * h)];
  // colony 2 (stored as 3) in the rock layer: a 4 x 4 block at (5..8, 5..8)
  for (let y = 5; y <= 8; y++) for (let x = 5; x <= 8; x++) hits[0][y * w + x] = 3;
  // colony 0 in the front layer over its right column
  for (let y = 5; y <= 8; y++) hits[1][y * w + 8] = 1;
  const img = outlineImage(hits, w, h, 2);
  const on = new Set();
  for (let i = 0; i < img.w * img.h; i++) {
    if (img.rgba[4 * i + 3] === 255) on.add(`${img.left + (i % img.w)},${img.top + Math.floor(i / img.w)}`);
  }
  // the colony as seen is columns 5 to 7: the ring round it, the corners left out
  const want = new Set();
  for (let x = 5; x <= 7; x++) want.add(`${x},4`).add(`${x},9`);
  for (let y = 5; y <= 8; y++) want.add(`4,${y}`).add(`8,${y}`);
  assert.deepEqual([...on].sort(), [...want].sort());
  assert.equal(outlineImage(hits, w, h, 5), null, "a colony not drawn has no outline");
});

test("ghost_over_rock_is_drawn_at_rock_depth", () => {
  const front = { ...SHAPE, layer: "front" };
  const at = (d) => project(864, 2 * 98, 2 * 68, d).map(Math.round);
  const over = ghostImage({ ...front, overRock: true }, "pink", 864);
  const open = ghostImage({ ...front, overRock: false }, "pink", 864);
  assert.deepEqual([over.left, over.top], at(DEPTH.rock));
  assert.deepEqual([open.left, open.top], at(DEPTH.front));
  // the rock layer is drawn at the rock's depth whatever it says
  const rock = ghostImage({ ...SHAPE, overRock: false }, "pink", 864);
  assert.deepEqual([rock.left, rock.top], at(DEPTH.rock));
});

test("a_snapped_place_makes_the_ghost_coloured_and_the_scene_says_whether_it_lies_over_rock", () => {
  const fit = { snapped: { layer: "front", x: 100, y: 80 }, cells, stalks: [], tips: [] };
  // no exact shape yet, but the place is a judged one: coloured, over rock as the place says
  const generic = ghostShape(null, { layer: "front", x: 100, y: 80, snapped: true, overRock: true }, null);
  assert.deepEqual([generic.grey, generic.overRock], [false, true]);
  const moved = ghostShape(null, { layer: "front", x: 110, y: 80, snapped: true, overRock: false }, fit);
  assert.deepEqual([moved.grey, moved.overRock], [false, false]);
  // the exact shape: over rock by the scene's rock mask (cells of 2 fine cells)
  const scene = { cellsWide: 100, rockMask: new Uint8Array(100 * 50) };
  scene.rockMask[40 * 100 + 50] = 1;
  const exact = ghostShape(fit, { layer: "front", x: 100, y: 80, snapped: true, overRock: false }, null, false, scene);
  assert.equal(exact.overRock, true, "cell (100, 80) lies on rock cell (50, 40)");
});

test("before_any_fit_a_soft_corals_grey_frag_is_a_short_stalk", () => {
  const stony = ghostShape(null, { layer: "rock", x: 50, y: 60 }, null);
  const soft = ghostShape(null, { layer: "rock", x: 50, y: 60 }, null, true);
  const height = (shape) => 1 + Math.max(...shape.cells.map((c) => c[1])) - Math.min(...shape.cells.map((c) => c[1]));
  assert.deepEqual([height(stony), height(soft)], [17, 5]);
  assert.ok(soft.grey && soft.cells.length === 15);
});

test("every_colour_of_a_sold_animals_sprite_has_a_tint", async () => {
  const { CRAB_REFLECTANCE, crabSprite } = await import("../client/js/crab.js");
  const { trochusSprite } = await import("../client/js/trochus.js");
  const { CRAB_GHOST_RGB, animalGhostImage } = await import("../client/js/ghost.js");
  assert.equal(CRAB_GHOST_RGB.length, CRAB_REFLECTANCE.length);
  // a pixel without a tint is drawn in the plain grey of 200, 200, 200
  const plain = (img) => Array.from({ length: img.rgba.length / 4 }, (_, i) => img.rgba.subarray(4 * i, 4 * i + 4))
    .some((c) => c[3] > 0 && c[0] === 200 && c[1] === 200 && c[2] === 200);
  assert.ok(!plain(animalGhostImage(crabSprite({}), 20, 20, true, CRAB_GHOST_RGB)));
  for (const view of ["side", "foot"]) assert.ok(!plain(animalGhostImage(trochusSprite(view, 0), 20, 20)), view);
});
