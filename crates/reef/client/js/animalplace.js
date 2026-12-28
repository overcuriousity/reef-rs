// Where an animal is drawn (pure: no DOM, no clock): the depth inside its layer it is drawn
// at, what it stands on, and its place in the picture.
//
// The simulation keeps an animal in one of three layers (rock, front, back) or on the front
// glass; it has no depth inside its layer. The picture spreads the animals of a layer over the
// layer's depth (palette.js ANIMAL_BANDS), each at a depth of its own drawn from its id, so a
// swarm reads as a crowd in the water and not as a line along one plane (the owner,
// 2026-12-09). An animal standing on the rock layer's rock is drawn at the rock's own depth,
// where the rock face is drawn, pulled onto the rock's rounded shoulder by up to
// ANIMAL_RIM_IN_PX art pixels; one on the sand on the bed's drawn top at its depth. The spread
// is seeded by the id alone, so the same tank looks the same in every browser.

import { ANIMAL_BANDS, ANIMAL_RIM_IN_PX } from "./palette.js";
import { DEPTH, project } from "./projection.js";

// Fine cells (3 mm) per environment cell (6 mm).
const FINE = 2;
const WATER = 0;
const ROCK = 1;
// The layers as the animals picture numbers them (animals.js).
const L_ROCK = 0;
const L_FRONT = 1;
const L_GLASS = 3;
const L_FACE = 4;

// A share in [0, 1) drawn from `id` and `salt`: the same for the same two, spread evenly over
// ids (a 32-bit integer hash).
export function spread(id, salt) {
  let h = (id ^ Math.imul(salt + 1, 0x9e3779b9)) >>> 0;
  h = Math.imul(h ^ (h >>> 16), 0x85ebca6b) >>> 0;
  h = Math.imul(h ^ (h >>> 13), 0xc2b2ae35) >>> 0;
  h = (h ^ (h >>> 16)) >>> 0;
  return h / 4294967296;
}

// The depth share animal `id` of `layer` is drawn at: on the glass the pane's (0); on rock the
// rock's drawn depth (the front layer's own for its rock); else spread over its layer's band.
export function depthOf(layer, onSurface, surface, id) {
  if (layer === L_GLASS) return 0;
  if (layer === L_FACE) return DEPTH.rock;
  if (onSurface && surface === "rock") return layer === L_FRONT ? DEPTH.front : DEPTH.rock;
  const band = ANIMAL_BANDS[layer];
  if (!band) return DEPTH.rock;
  return band[0] + spread(id, 1) * (band[1] - band[0]);
}

// The cells of `layer` (`world.kinds` the rock layer's, `world.frontKinds` the front layer's),
// or null for a layer without cells of its own.
function cellsOf(world, layer) {
  if (layer === L_ROCK) return world.kinds;
  if (layer === L_FRONT) return world.frontKinds;
  return null;
}

// The first solid beside fine cell (fx, fy) of `layer`, below first, then left, right, above
// (as `where_is` in reef-core's animal/senses.rs): `{ surface, dx, dy }`, or a glass or none.
function besideOf(world, layer, fx, fy) {
  const kinds = cellsOf(world, layer);
  if (!kinds) return { surface: "none", dx: 0, dy: 0 };
  const fw = world.w * FINE, fh = world.h * FINE;
  let glass = false;
  for (const [dx, dy] of [[0, 1], [-1, 0], [1, 0], [0, -1]]) {
    const nx = fx + dx, ny = fy + dy;
    if (ny < 0) continue; // the water's surface
    if (nx < 0 || nx >= fw || ny >= fh) {
      glass = true;
      continue;
    }
    const k = kinds[Math.floor(ny / FINE) * world.w + Math.floor(nx / FINE)];
    if (k !== WATER) return { surface: k === ROCK ? "rock" : "sand", dx, dy };
  }
  return { surface: glass ? "glass" : "none", dx: 0, dy: 0 };
}

// What an animal of `layer` at fine cell (fx, fy) stands on: "rock", "sand", "glass" (a side
// pane or the bottom), "face" (the rock's front face, layer 4) or "none" (open water, or the
// back layer). `world` is `{ w, h, kinds, frontKinds }`, environment cells.
export function surfaceOf(world, layer, fx, fy) {
  if (layer === L_FACE) return "face";
  return besideOf(world, layer, Math.floor(fx), Math.floor(fy)).surface;
}

// Which way the surface an animal of `layer` at fine cell (fx, fy) stands on lies: `[dx, dy]`,
// one of the four neighbours (below first), `[0, 1]` where it stands on none or on a pane.
export function footOf(world, layer, fx, fy) {
  if (!world || layer === L_GLASS || layer === L_FACE) return [0, 1];
  const fw = world.w * FINE, fh = world.h * FINE;
  const x = Math.floor(fx), y = Math.floor(fy);
  const b = besideOf(world, layer, x, y);
  if (b.surface === "rock" || b.surface === "sand") return [b.dx, b.dy];
  if (b.surface === "glass") {
    if (y + 1 >= fh) return [0, 1];
    if (x - 1 < 0) return [-1, 0];
    if (x + 1 >= fw) return [1, 0];
  }
  return [0, 1];
}

// Whether rock is over the environment cell of (fx, fy) in `layer`: what swims there is under a ledge.
export function rockAbove(world, layer, fx, fy) {
  const kinds = world && cellsOf(world, layer);
  const cy = Math.floor(fy / FINE) - 1;
  return !!kinds && cy >= 0 && kinds[cy * world.w + Math.floor(fx / FINE)] === ROCK;
}

// Where animal `i` of `animals` (animals.js parseAnimals) is drawn: `{ px, py, depth }`, the
// picture's art pixels (not rounded) and the depth share. `view` is `{ tankW, cellPx, bedY }`:
// the tank's length in art pixels, art pixels per environment cell, and the scene's bed top
// `bedY(x, d)` (tank art pixels). `at` (`{ x, y, depth }`, fine cells and a depth share), if
// given, is where the animal is at the moment (animalmotion.js) in place of the picture's;
// with `at.off` (`[ox, oy]`, art pixels) it is drawn that far from its plain place, in place
// of the snap and pull its picture's flags would give (offsetOf).
export function drawPlace(world, animals, i, view, at = null) {
  const layer = animals.layer[i];
  const fine = view.cellPx / FINE;
  const fx = at ? at.x : animals.x[i], fy = at ? at.y : animals.y[i];
  const x = fx * fine;
  const onSurface = (animals.flags[i] & 1) === 1;
  const id = animals.id[i];
  const beside = onSurface && world && layer !== L_GLASS && layer !== L_FACE
    ? besideOf(world, layer, Math.floor(fx), Math.floor(fy))
    : { surface: layer === L_GLASS ? "glass" : layer === L_FACE ? "face" : "none", dx: 0, dy: 0 };
  const depth = at ? at.depth : depthOf(layer, onSurface, beside.surface, id);
  if (at && at.off) {
    const [qx, qy] = project(view.tankW, x, fy * fine, depth);
    return { px: qx + at.off[0], py: qy + at.off[1], depth };
  }
  let y = fy * fine;
  if (beside.surface === "sand" && beside.dy === 1 && view.bedY) y = view.bedY(x, depth);
  let [px, py] = project(view.tankW, x, y, depth);
  if (beside.surface === "rock") {
    const pull = spread(id, 2) * ANIMAL_RIM_IN_PX;
    px += beside.dx * pull;
    py += beside.dy * pull;
  }
  return { px, py, depth };
}

// How far animal `i` is drawn from its plain place (its fine cell projected at its depth):
// `[ox, oy]` art pixels, the bed's snap and the rim's pull. Between two pictures the scene
// blends the old picture's offset into the new one's, so an animal settling on the sand or
// stepping off the rock's rim glides there and never hops.
export function offsetOf(world, animals, i, view) {
  const p = drawPlace(world, animals, i, view);
  const fine = view.cellPx / FINE;
  const [qx, qy] = project(view.tankW, animals.x[i] * fine, animals.y[i] * fine, p.depth);
  return [p.px - qx, p.py - qy];
}
