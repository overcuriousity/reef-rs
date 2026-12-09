// The tank's animals (pure: no DOM): the animals picture (tag 7, wire.rs), where each animal
// is drawn, which one lies under a click, and drawing them into the picture's pixels. A
// forager such as the trochus is drawn as its sprite (trochus.js).
//
// Every animal is an individual (owner, 2026-12-07) and is drawn at its own place. A copepod
// (Tisbe, about 0.7 to 1 mm) is smaller than an art pixel of 1.5 mm: it is one art pixel of
// its colour as the light there shows it, hazed by its depth as the motes are. Nothing finer
// is drawn when zoomed: the picture's grain is the art pixel at every zoom (view.js).

import { DEPTH, project, unproject } from "./projection.js";

export const ANIMAL_BYTES = 12;
// The layers as the picture numbers them.
export const ROCK = 0;
export const FRONT = 1;
export const BACK = 2;
// A forager standing on the inside of the front pane (protocol 10).
export const GLASS = 3;
// Fine cells (3 mm) per environment cell (6 mm).
const FINE = 2;
// The depth an animal of each layer is drawn at: the rock layer's and the front layer's own,
// the back layer's open water halfway between the rock layer and the back glass, the front
// pane's (0) for a forager on the glass. A display choice.
export const ANIMAL_DEPTH = [DEPTH.rock, DEPTH.front, (DEPTH.rock + DEPTH.back) / 2, 0];
// How near a click must come to an animal to pick it, art pixels. A display choice: an animal
// is one pixel, too small to hit on its own.
export const PICK_PX = 2;

// The animals picture as arrays: `n`, and per animal `id`, `x` and `y` (fine cells, not
// rounded), `species`, `layer`, `stage`, `flags` and `heading` (radians, from the flags' bits
// 1 to 4 in 16 steps). Null when the length does not fit.
export function parseAnimals(bytes) {
  if (bytes.length < 4) return null;
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const n = dv.getUint32(0, true);
  if (bytes.length !== 4 + n * ANIMAL_BYTES) return null;
  const out = {
    n,
    id: new Uint32Array(n),
    x: new Float32Array(n),
    y: new Float32Array(n),
    species: new Uint8Array(n),
    layer: new Uint8Array(n),
    stage: new Uint8Array(n),
    flags: new Uint8Array(n),
    heading: new Float32Array(n),
  };
  for (let i = 0; i < n; i++) {
    const at = 4 + i * ANIMAL_BYTES;
    out.id[i] = dv.getUint32(at, true);
    out.x[i] = dv.getUint16(at + 4, true) / 10;
    out.y[i] = dv.getUint16(at + 6, true) / 10;
    out.species[i] = bytes[at + 8];
    out.layer[i] = bytes[at + 9];
    out.stage[i] = bytes[at + 10];
    out.flags[i] = bytes[at + 11];
    out.heading[i] = ((out.flags[i] >> 1) & 15) * (2 * Math.PI / 16);
  }
  return out;
}

// Where animal `i` is drawn: `[px, py, depth]`, picture art pixels (not rounded) for a tank
// `tankW` art pixels long with environment cells of `cellPx` art pixels.
export function placeOf(animals, i, tankW, cellPx) {
  const fine = cellPx / FINE;
  const d = ANIMAL_DEPTH[animals.layer[i]] ?? DEPTH.rock;
  const [px, py] = project(tankW, animals.x[i] * fine, animals.y[i] * fine, d);
  return [px, py, d];
}

// The animal drawn nearest to the picture's art pixel (px, py), within PICK_PX, front layer
// first: its index, or -1.
export function animalAt(animals, tankW, cellPx, px, py) {
  if (!animals) return -1;
  let best = -1;
  let bestKey = Infinity;
  for (let i = 0; i < animals.n; i++) {
    const [x, y] = placeOf(animals, i, tankW, cellPx);
    const d2 = (x - px) ** 2 + (y - py) ** 2;
    if (d2 > PICK_PX * PICK_PX) continue;
    // the glass before the front layer before the rock layer before the back layer, then the
    // nearest
    const layer = animals.layer[i];
    const order = layer === GLASS ? -1 : layer === FRONT ? 0 : layer === ROCK ? 1 : 2;
    const key = order * 1e6 + d2;
    if (key < bestKey) {
      bestKey = key;
      best = i;
    }
  }
  return best;
}

// Draws the animals of the layers `layers` into `pixels` (RGBA, `tankW` art pixels a row):
// each one pixel of `colourOf(i)` ([r, g, b] or null to skip), hazed by its depth through
// `haze(r, g, b, py, depth)` if given, and left out where `hidden(px, py)` says the rock
// layer's solids are drawn in front of it (for the back layer). An animal for which
// `spriteOf(i)` gives `{ sprite, colours }` is drawn as that sprite (`{ w, h, px, ax, ay }`,
// palette indices, 0 clear) with its anchor at its place, each index in `colours[index]`.
export function drawAnimals(pixels, tankW, cellPx, animals, layers, colourOf, haze = null, hidden = null, spriteOf = null) {
  if (!animals) return;
  const tankH = Math.floor(pixels.length / 4 / tankW);
  for (let i = 0; i < animals.n; i++) {
    if (!layers.includes(animals.layer[i])) continue;
    const [px, py, d] = placeOf(animals, i, tankW, cellPx);
    const x = Math.floor(px), y = Math.floor(py);
    const drawn = spriteOf ? spriteOf(i) : null;
    if (drawn) {
      drawSprite(pixels, tankW, tankH, drawn.sprite, drawn.colours, x, y, d, haze);
      continue;
    }
    if (x < 0 || y < 0 || x >= tankW || y >= tankH) continue;
    if (hidden && animals.layer[i] === BACK && hidden(x + 0.5, y + 0.5)) continue;
    let rgb = colourOf(i);
    if (!rgb) continue;
    if (haze) rgb = haze(rgb[0], rgb[1], rgb[2], y, d);
    const at = (y * tankW + x) * 4;
    pixels[at] = Math.round(rgb[0]);
    pixels[at + 1] = Math.round(rgb[1]);
    pixels[at + 2] = Math.round(rgb[2]);
  }
}

// Draws `sprite` with its anchor at art pixel (x, y), each palette index in `colours`, hazed
// at depth `d` if `haze` is given; what falls outside the picture is left out.
export function drawSprite(pixels, tankW, tankH, sprite, colours, x, y, d, haze) {
  for (let sy = 0; sy < sprite.h; sy++) {
    const py = y + sy - sprite.ay;
    if (py < 0 || py >= tankH) continue;
    for (let sx = 0; sx < sprite.w; sx++) {
      const p = sprite.px[sy * sprite.w + sx];
      const px = x + sx - sprite.ax;
      if (p === 0 || px < 0 || px >= tankW || !colours[p]) continue;
      let rgb = colours[p];
      if (haze) rgb = haze(rgb[0], rgb[1], rgb[2], py, d);
      const at = (py * tankW + px) * 4;
      pixels[at] = Math.round(rgb[0]);
      pixels[at + 1] = Math.round(rgb[1]);
      pixels[at + 2] = Math.round(rgb[2]);
    }
  }
}

// Whether the rock layer's solids are drawn at the picture's art pixel (px, py): the rock
// layer's cell there (at its depth) is not water. `kinds` the rock layer's cells, `w` × `h`.
export function rockInFront(kinds, w, h, tankW, cellPx, px, py) {
  if (!kinds) return false;
  const [x, y] = unproject(tankW, px, py, DEPTH.rock);
  const cx = Math.floor(x / cellPx), cy = Math.floor(y / cellPx);
  if (cx < 0 || cy < 0 || cx >= w || cy >= h) return false;
  return kinds[cy * w + cx] !== 0;
}
