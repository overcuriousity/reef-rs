// Where a frag from the shop goes while it is dragged (pure: no DOM). At the start of a drag
// the server gives every place of both layers where a frag of the species can stand
// (`api/species/NAME/places`: per layer `[x, y, code, ...]`, fine cells of 3 mm, the code
// holding the light, the current and whether a front place lies over rock). From those places
// the frag is snapped to the nearest place of the layer the shop's toggle chose, on every
// frame, without asking the server.
//
// The layer is chosen, not guessed: Middle is the rock layer (`"rock"`), Front the front layer
// (`"front"`). A frag is drawn where the coral scene will draw it once set (coralscene.js
// `depthOf`): a rock layer frag at the rock's depth; a front frag at the rock's depth when it
// lies over rock (against the rock's face), else at the front layer's depth. So the pointer is
// read at the depth of the places it may snap to.

import { DEPTH, scaleAt, unproject } from "./projection.js";

// How far from the pointer's fine cell a place is looked for, in fine cells along and down
// (10 × 3 mm = 3 cm): the server's `SNAP_CELLS` (inspect.rs).
export const SNAP_CELLS = 10;

// Art pixels per fine cell at the front glass (1.5 mm art pixels, 3 mm fine cells).
const FINE_PX = 2;
// Fine cells per environment cell side (6 mm cells).
const FINE = 2;

const LIGHT = ["too little", "ok", "too much"];
const LEVEL_WORD = { "too little": "weak", ok: "good", "too much": "too strong" };

// The light, the current and whether a front place lies over rock, from a place's code.
export function levelsOf(code) {
  return { light: LIGHT[code & 3] || "too little", flow: code & 4 ? "ok" : "too little", overRock: Boolean(code & 8) };
}

// The verdict in a few words for light and current levels ("light good, current weak").
export function levelWords(light, flow) {
  const word = (level) => LEVEL_WORD[level] || level;
  return `light ${word(light)}, current ${word(flow)}`;
}

// The verdict in a few words for a place's code.
export function verdictOf(code) {
  const { light, flow } = levelsOf(code);
  return levelWords(light, flow);
}

// The places of the server's answer laid on the fine grid (`fineW` × `fineH`): per layer an
// Int32Array holding the place's code plus one in its cell, 0 where there is none; `full`
// when the tank holds as many coral patches as it may (no place anywhere).
export function spotsOf(answer, fineW, fineH) {
  const layer = (list) => {
    const grid = new Int32Array(fineW * fineH);
    const a = Array.isArray(list) ? list : [];
    for (let i = 0; i + 2 < a.length; i += 3) {
      const [x, y, code] = [a[i], a[i + 1], a[i + 2]];
      if (x >= 0 && y >= 0 && x < fineW && y < fineH) grid[y * fineW + x] = code + 1;
    }
    return grid;
  };
  return { rock: layer(answer && answer.rock), front: layer(answer && answer.front), fineW, fineH,
    full: Boolean(answer && answer.full) };
}

// The nearest place of `grid` (from spotsOf) to fine cell (x, y), within SNAP_CELLS along and
// down, whose code `accept` takes: nearest by the straight distance, then the higher one, then
// the one further left (the server's `frag::nearest_place`). `{ x, y, code }` or null.
export function snapIn(grid, fineW, fineH, x, y, accept = () => true) {
  let best = null, bestD = Infinity;
  for (let cy = Math.max(0, y - SNAP_CELLS); cy <= Math.min(fineH - 1, y + SNAP_CELLS); cy++) {
    for (let cx = Math.max(0, x - SNAP_CELLS); cx <= Math.min(fineW - 1, x + SNAP_CELLS); cx++) {
      const held = grid[cy * fineW + cx];
      if (held === 0 || !accept(held - 1)) continue;
      const d = (cx - x) ** 2 + (cy - y) ** 2;
      // rows from the top and cells from the left: the first of equals is kept
      if (d < bestD) {
        bestD = d;
        best = { x: cx, y: cy, code: held - 1 };
      }
    }
  }
  return best;
}

// The fine cell the picture's art pixel (`px`, `py`) means at depth `d`, in a tank `tankW` art
// pixels long. Not held to the grid: beyond a layer's drawn edge it lies outside, and a place
// is snapped to there only within its reach (snapIn clips its window to the grid).
function cellAt(tankW, px, py, d) {
  const [x, y] = unproject(tankW, px, py, d);
  return [Math.floor(x / FINE_PX), Math.floor(y / FINE_PX)];
}

// How far from the picture's art pixel (`px`, `py`) the centre of fine cell (x, y) is drawn
// at depth `d`, in picture art pixels (squared).
function drawnD2(tankW, px, py, x, y, d) {
  const k = scaleAt(d);
  const [qx, qy] = unproject(tankW, px, py, d);
  // the distance in the tank at that depth, drawn smaller by k
  return ((FINE_PX * (x + 0.5) - qx) ** 2 + (FINE_PX * (y + 0.5) - qy) ** 2) * k * k;
}

// The place a frag over the picture's art pixel (`px`, `py`) snaps to, in `layer` ("rock":
// Middle, "front": Front), from `spots` (spotsOf; null before the places came), in a picture
// `tankW` × `tankH` art pixels: `{ layer, x, y, code, overRock }`, or null outside the picture
// or with no place near. Middle reads the pointer at the rock's depth. Front reads it at both
// depths: the places over rock from the rock's depth, the others from the front layer's, and
// the one drawn nearer the pointer wins.
export function snapAt(spots, layer, tankW, tankH, px, py) {
  if (!spots || px < 0 || py < 0 || px >= tankW || py >= tankH) return null;
  const { fineW, fineH } = spots;
  const found = (hit, depth) => hit && { hit, d2: drawnD2(tankW, px, py, hit.x, hit.y, depth) };
  let best;
  if (layer === "front") {
    const [rx, ry] = cellAt(tankW, px, py, DEPTH.rock);
    const [fx, fy] = cellAt(tankW, px, py, DEPTH.front);
    const over = found(snapIn(spots.front, fineW, fineH, rx, ry, (code) => (code & 8) !== 0), DEPTH.rock);
    const open = found(snapIn(spots.front, fineW, fineH, fx, fy, (code) => (code & 8) === 0), DEPTH.front);
    best = over && open ? (over.d2 <= open.d2 ? over : open) : over || open;
  } else {
    const [x, y] = cellAt(tankW, px, py, DEPTH.rock);
    best = found(snapIn(spots.rock, fineW, fineH, x, y), DEPTH.rock);
  }
  if (!best) return null;
  const { x, y, code } = best.hit;
  return { layer: layer === "front" ? "front" : "rock", x, y, code, overRock: layer === "front" && (code & 8) !== 0 };
}

// Whether any of `cells` (fine cells `[x, y]`) lies over rock of the rock layer, by the
// scene's `rockMask` (1 per rock environment cell, `cellsWide` to a row): the rule of
// coralscene.js `depthOf`.
export function cellsOverRock(cells, scene) {
  const w = scene.cellsWide;
  const mask = scene.rockMask;
  if (!mask) return false;
  return (cells || []).some(([x, y]) => mask[Math.floor(y / FINE) * w + Math.floor(x / FINE)] === 1);
}
