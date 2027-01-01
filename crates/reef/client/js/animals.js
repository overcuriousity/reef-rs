// The tank's animals (pure: no DOM): the animals picture (tag 7, wire.rs), where each animal
// is drawn, which one lies under a click, and drawing them into the picture's pixels. A
// forager such as the trochus is drawn as its sprite (trochus.js).
//
// Every animal is an individual (owner, 2026-12-07) and is drawn at its own place. A copepod
// (Tisbe, about 0.7 to 1 mm) is smaller than an art pixel of 1.5 mm: it is one art pixel of
// its colour as the light there shows it, hazed by its depth as the motes are. Nothing finer
// is drawn when zoomed: the picture's grain is the art pixel at every zoom (view.js).

import { DEPTH, FRONT_TO, unproject } from "./projection.js";
import { drawPlace } from "./animalplace.js";

export const ANIMAL_BYTES = 12;
// Bytes per crab in its tail, and what a crab may be doing, by the tail's number.
export const CRAB_BYTES = 5;
export const DOING = ["shelter", "graze", "hunt", "nip", "explore", "mate"];
// The same for a fish.
export const FISH_BYTES = 6;
export const FISH_DOING = ["hide", "hover", "forage", "wait", "explore"];
// The same for a slug, and bytes per egg spiral.
export const SLUG_BYTES = 7;
export const SLUG_DOING = ["rest", "search", "follow", "attack", "mate", "lay"];
export const SPIRAL_BYTES = 6;
// The layers as the picture numbers them.
export const ROCK = 0;
export const FRONT = 1;
export const BACK = 2;
// A forager standing on the inside of the front pane (protocol 10).
export const GLASS = 3;
// An animal standing on the rock's front face, of the rock layer (protocol 11).
export const FACE = 4;
// How near a click must come to an animal to pick it, art pixels. A display choice: an animal
// is one pixel, too small to hit on its own.
export const PICK_PX = 2;

// The animals picture as arrays: `n`, and per animal `id`, `x` and `y` (fine cells, not
// rounded), `species`, `layer`, `stage`, `flags` and `heading` (radians, from the flags' bits
// 1 to 4 in 16 steps), `crab`, a map from a crab's id to `{ doing, hidden, soft, brood }`, and `fish`,
// one from a fish's id to `{ doing, hidden, startled, lengthMm }`, `slug`, one from a slug's id to
// `{ doing, hidden, lengthMm, brown }` (0 to 1), and `spirals`, the egg spirals in the same arrays as the
// animals (`n`, `id`, `x`, `y`, `layer`, `flags`, `heading`) with `across`, mm.
// Null when the length does not fit.
export function parseAnimals(bytes) {
  if (bytes.length < 4) return null;
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const n = dv.getUint32(0, true);
  const end = 4 + n * ANIMAL_BYTES;
  if (bytes.length < end + 4) return null;
  const crabs = dv.getUint32(end, true);
  const fishAt = end + 4 + crabs * CRAB_BYTES;
  if (bytes.length < fishAt + 4) return null;
  const fish = dv.getUint32(fishAt, true);
  const slugAt = fishAt + 4 + fish * FISH_BYTES;
  if (bytes.length < slugAt + 4) return null;
  const slugs = dv.getUint32(slugAt, true);
  const spiralAt = slugAt + 4 + slugs * SLUG_BYTES;
  if (bytes.length < spiralAt + 4) return null;
  const spirals = dv.getUint32(spiralAt, true);
  if (bytes.length !== spiralAt + 4 + spirals * SPIRAL_BYTES) return null;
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
    crab: new Map(),
    fish: new Map(),
    slug: new Map(),
    spirals: {
      n: spirals,
      id: new Uint32Array(spirals),
      x: new Float32Array(spirals),
      y: new Float32Array(spirals),
      layer: new Uint8Array(spirals),
      flags: new Uint8Array(spirals).fill(1),
      heading: new Float32Array(spirals),
      across: new Uint8Array(spirals),
    },
  };
  for (let i = 0; i < slugs; i++) {
    const at = slugAt + 4 + i * SLUG_BYTES;
    const s = bytes[at + 4];
    out.slug.set(dv.getUint32(at, true),
      { doing: SLUG_DOING[s & 7] ?? "rest", hidden: (s & 8) !== 0, lengthMm: bytes[at + 5], brown: bytes[at + 6] / 255 });
  }
  for (let i = 0; i < spirals; i++) {
    const at = spiralAt + 4 + i * SPIRAL_BYTES;
    const s = out.spirals;
    const x = dv.getUint16(at, true), y = dv.getUint16(at + 2, true);
    // (its id spreads it in its layer's depth: the same place, the same depth)
    s.id[i] = x * 65536 + y;
    s.x[i] = x / 10;
    s.y[i] = y / 10;
    s.layer[i] = bytes[at + 4];
    s.across[i] = bytes[at + 5];
  }
  for (let i = 0; i < fish; i++) {
    const at = fishAt + 4 + i * FISH_BYTES;
    const s = bytes[at + 4];
    out.fish.set(dv.getUint32(at, true),
      { doing: FISH_DOING[s & 7] ?? "hide", hidden: (s & 8) !== 0, startled: (s & 16) !== 0, lengthMm: bytes[at + 5] });
  }
  for (let i = 0; i < crabs; i++) {
    const at = end + 4 + i * CRAB_BYTES;
    const s = bytes[at + 4];
    out.crab.set(dv.getUint32(at, true),
      { doing: DOING[s & 7] ?? "shelter", hidden: (s & 8) !== 0, soft: (s & 16) !== 0, brood: (s & 32) !== 0 });
  }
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
// `tankW` art pixels long with environment cells of `cellPx` art pixels; `world`
// (`{ w, h, kinds, frontKinds }`) and the scene's `bedY` say what it stands on
// (animalplace.js drawPlace: spread in its layer's depth, on the rock's shoulder, on the bed).
export function placeOf(animals, i, tankW, cellPx, world = null, bedY = null) {
  const p = drawPlace(world, animals, i, { tankW, cellPx, bedY });
  return [p.px, p.py, p.depth];
}

// Whether animal `i`, drawn at `p`, is a fish on its way into its hole: it is seen until it is there.
const entering = (animals, i, p) => p.moving === true && animals.fish?.has(animals.id[i]) === true;

// Whether animal `i` is a crab or a slug out of sight in its shelter or a fish in its hole.
const concealed = (animals, i) => {
  const id = animals.id[i];
  return (animals.crab?.get(id) ?? animals.fish?.get(id) ?? animals.slug?.get(id))?.hidden === true;
};

// The animal drawn nearest to the picture's art pixel (px, py), within PICK_PX, front layer
// first: its index, or -1. `placeAt(i)` gives animal `i`'s place as drawn now
// (`{ px, py, depth }`), so a click picks an animal where it is seen, not where the last
// picture put it. When `spriteOf(i)` returns a sprite (`{ w, h, px, ax, ay }`), clicks hit any
// non-transparent pixel of that sprite (with PICK_PX margin), rather than only its anchor. A crab
// hidden in its shelter is passed over unless `showHidden`.
export function animalAt(animals, placeAt, px, py, spriteOf = null, showHidden = false) {
  if (!animals) return -1;
  let best = -1;
  let bestKey = Infinity;
  const maxD2 = PICK_PX * PICK_PX;
  for (let i = 0; i < animals.n; i++) {
    const p = placeAt(i);
    if (!showHidden && concealed(animals, i) && !entering(animals, i, p)) continue;
    const sp = spriteOf ? spriteOf(i) : null;
    const sprite = sp && sp.sprite ? sp.sprite : sp;
    let d2;
    if (sprite && sprite.w > 0 && sprite.h > 0 && sprite.px) {
      const x0 = Math.floor(p.px) - sprite.ax;
      const y0 = Math.floor(p.py) - sprite.ay;
      if (px < x0 - PICK_PX || px >= x0 + sprite.w + PICK_PX || py < y0 - PICK_PX || py >= y0 + sprite.h + PICK_PX) {
        continue;
      }
      const sx0 = Math.max(0, Math.floor(px - PICK_PX) - x0);
      const sx1 = Math.min(sprite.w - 1, Math.ceil(px + PICK_PX) - x0);
      const sy0 = Math.max(0, Math.floor(py - PICK_PX) - y0);
      const sy1 = Math.min(sprite.h - 1, Math.ceil(py + PICK_PX) - y0);
      d2 = Infinity;
      for (let sy = sy0; sy <= sy1; sy++) {
        const wy = y0 + sy + 0.5;
        for (let sx = sx0; sx <= sx1; sx++) {
          if (sprite.px[sy * sprite.w + sx] === 0) continue;
          const wx = x0 + sx + 0.5;
          const dist2 = (wx - px) ** 2 + (wy - py) ** 2;
          if (dist2 < d2) d2 = dist2;
        }
      }
      if (d2 > maxD2) continue;
    } else {
      d2 = (p.px - px) ** 2 + (p.py - py) ** 2;
      if (d2 > maxD2) continue;
    }
    // the glass before the front layer before the rock layer before the back layer, then the
    // nearest
    const layer = animals.layer[i];
    const order = layer === GLASS ? -1 : layer === FRONT ? 0 : layer === ROCK || layer === FACE ? 1 : 2;
    const key = order * 1e6 + d2;
    if (key < bestKey) {
      bestKey = key;
      best = i;
    }
  }
  return best;
}

// Draws the animals of one pass into `pixels` (RGBA, `tankW` art pixels a row): `pass` "rock"
// the animals drawn behind the front layer (at a depth from FRONT_TO back), drawn before it;
// "front" those before it and on the glass, drawn after the front layer's corals. Each is
// one pixel of `colourOf(i)` ([r, g, b] or null to skip) at `placeAt(i)` (`{ px, py, depth }`,
// its place of the moment; animalplace.js by default), hazed by its depth through
// `haze(r, g, b, py, depth)` if given, and left out where `hidden(px, py, depth)` says a solid
// drawn before it covers it. An animal for which `spriteOf(i)` gives `{ sprite, colours }`
// is drawn as that sprite (`{ w, h, px, ax, ay }`, palette indices, 0 clear) with its anchor
// at its place, each index in `colours[index]`.
// A one-pixel animal is mixed into what lies beneath at `alphaOf(i)` (0 to 1; 1 when not
// given): a copepod is drawn at COPEPOD_ALPHA. A crab hidden in its shelter is left out unless
// `showHidden`.
export function drawAnimals(pixels, tankW, cellPx, animals, pass, colourOf, haze = null, hidden = null, spriteOf = null, placeAt = null, alphaOf = null, showHidden = false) {
  if (!animals) return;
  const tankH = Math.floor(pixels.length / 4 / tankW);
  const at = placeAt ?? ((i) => {
    const [px, py, depth] = placeOf(animals, i, tankW, cellPx);
    return { px, py, depth };
  });
  for (let i = 0; i < animals.n; i++) {
    const p = at(i);
    if (!showHidden && concealed(animals, i) && !entering(animals, i, p)) continue;
    const d = p.depth;
    const nearer = animals.layer[i] === GLASS || d < FRONT_TO;
    if (nearer !== (pass === "front")) continue;
    const x = Math.floor(p.px), y = Math.floor(p.py);
    const drawn = spriteOf ? spriteOf(i) : null;
    if (drawn) {
      drawSprite(pixels, tankW, tankH, drawn.sprite, drawn.colours, x, y, d, haze, hidden, p.hideDepth ?? d);
      continue;
    }
    if (x < 0 || y < 0 || x >= tankW || y >= tankH) continue;
    if (hidden && hidden(x + 0.5, y + 0.5, p.hideDepth ?? d)) continue;
    let rgb = colourOf(i);
    if (!rgb) continue;
    if (haze) rgb = haze(rgb[0], rgb[1], rgb[2], y, d);
    const o = (y * tankW + x) * 4;
    const k = alphaOf ? alphaOf(i) : 1;
    pixels[o] = Math.round(k * rgb[0] + (1 - k) * pixels[o]);
    pixels[o + 1] = Math.round(k * rgb[1] + (1 - k) * pixels[o + 1]);
    pixels[o + 2] = Math.round(k * rgb[2] + (1 - k) * pixels[o + 2]);
  }
}

// Draws `sprite` with its anchor at art pixel (x, y), each palette index in `colours`, hazed
// at depth `d` if `haze` is given; skips pixels occluded by `hidden(px + 0.5, py + 0.5, hideDepth)`
// or falling outside the picture.
export function drawSprite(pixels, tankW, tankH, sprite, colours, x, y, d, haze, hidden = null, hideDepth = d) {
  for (let sy = 0; sy < sprite.h; sy++) {
    const py = y + sy - sprite.ay;
    if (py < 0 || py >= tankH) continue;
    for (let sx = 0; sx < sprite.w; sx++) {
      const p = sprite.px[sy * sprite.w + sx];
      const px = x + sx - sprite.ax;
      if (p === 0 || px < 0 || px >= tankW || !colours[p]) continue;
      if (hidden && hidden(px + 0.5, py + 0.5, hideDepth)) continue;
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
  return solidAt(kinds, w, h, tankW, cellPx, px, py, DEPTH.rock);
}

// Whether a layer's solids drawn at depth `d` cover the picture's art pixel (px, py): its cell
// there is not water. `kinds` the layer's cells, `w` × `h` (null: none).
export function solidAt(kinds, w, h, tankW, cellPx, px, py, d) {
  if (!kinds) return false;
  const [x, y] = unproject(tankW, px, py, d);
  const cx = Math.floor(x / cellPx), cy = Math.floor(y / cellPx);
  if (cx < 0 || cy < 0 || cx >= w || cy >= h) return false;
  return kinds[cy * w + cx] !== 0;
}
