// Light shafts: a few slanting bands of light from the surface, widening and fading downward,
// that sway slowly, shimmer, and fade while a cloud stands over them (picture only).
//
// The view draws them over the tank's picture (view.js: paintShafts) on a coarse grid of
// SHAFT_STEP_PX art pixels, stretched smoothly, with the `screen` composite, which adds about
// what the light would add in linear colour on dark water and less on bright, as light does.
// Their strength is SHAFTS (palette.js) × the lamp's level, in the lamp's colour (scene.js:
// `lampLevel`, `lampLin`), and none when the lamp is off. They run on the browser's clock, as
// the clouds do (clouds.js), and where a cloud covers a band's top it shows only SHAFT_SHADED
// of its strength. Nothing here is sent back.

import { cloudCover } from "./clouds.js";
import { srgbByte } from "./colour.js";

// Art pixels per sample of the shafts' grid.
export const SHAFT_STEP_PX = 4;
// The share of a band's strength left while a full cloud covers it.
export const SHAFT_SHADED = 0.15;
// How far a band's top sways either side, art pixels, and how much its lean sways.
const SWAY_PX = 26;
const LEAN_SWAY = 0.08;

// A fixed hash of the seed, a salt and an index, 0 <= h < 1.
function hash01(seed, salt, i) {
  let h = (Math.imul(seed | 0, 0x9e3779b1) ^ Math.imul(salt, 0x85ebca77) ^ Math.imul(i, 0xc2b2ae3d)) >>> 0;
  h = Math.imul(h ^ (h >>> 16), 0x7feb352d) >>> 0;
  h = Math.imul(h ^ (h >>> 15), 0x846ca68b) >>> 0;
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

// The bands of a tank `w` art pixels wide, fixed by the seed: about one per 160 art pixels.
export function shaftBands(seed, w) {
  const n = Math.max(2, Math.round(w / 160));
  const bands = [];
  for (let i = 0; i < n; i++) {
    bands.push({
      x: ((i + 0.3 + 0.4 * hash01(seed, 7001, i)) * w) / n,
      lean: 0.15 + 0.15 * hash01(seed, 7002, i),
      width: 6 + 8 * hash01(seed, 7003, i),
      strength: 0.6 + 0.4 * hash01(seed, 7004, i),
      phase: 6.28 * hash01(seed, 7005, i),
      period: 40 + 40 * hash01(seed, 7006, i),
    });
  }
  return bands;
}

// The shafts at `t` seconds, 0 to 1, into `out` (sw × sh samples, SHAFT_STEP_PX art pixels
// each) of a tank `w` × `h` art pixels.
export function shaftField(out, sw, sh, h, bands, t, seed) {
  out.fill(0);
  for (const b of bands) {
    const top = b.x + SWAY_PX * Math.sin((6.28 * t) / b.period + b.phase) + 0.4 * SWAY_PX * Math.sin(t / 9 + 2 * b.phase);
    const lean = b.lean + LEAN_SWAY * Math.sin((6.28 * t) / (1.7 * b.period) + b.phase);
    const clear = 1 - cloudCover(top, t, seed);
    const shimmer = 0.85 + 0.15 * Math.sin(t / 2.3 + 3 * b.phase);
    const strength = b.strength * shimmer * (SHAFT_SHADED + (1 - SHAFT_SHADED) * clear);
    for (let sy = 0; sy < sh; sy++) {
      const py = (sy + 0.5) * SHAFT_STEP_PX;
      const fade = Math.max(0, 1 - py / h);
      const half = b.width * (1 + (1.4 * py) / h);
      const centre = top + lean * py;
      const from = Math.max(0, Math.floor((centre - half) / SHAFT_STEP_PX));
      const to = Math.min(sw - 1, Math.ceil((centre + half) / SHAFT_STEP_PX));
      for (let sx = from; sx <= to; sx++) {
        const d = 1 - Math.abs((sx + 0.5) * SHAFT_STEP_PX - centre) / half;
        if (d > 0) out[sy * sw + sx] += strength * fade * d * d * (3 - 2 * d);
      }
    }
  }
  for (let i = 0; i < out.length; i++) if (out[i] > 1) out[i] = 1;
}

// Writes the field as colour for a `screen` layer: the light `amount` × field × the lamp's
// colour `lamp` (linear R, G, B, its largest 1), as sRGB bytes.
export function shaftPixels(rgba, field, amount, lamp) {
  for (let i = 0; i < field.length; i++) {
    const s = amount * field[i];
    rgba[4 * i + 3] = 255;
    if (s <= 0) {
      rgba[4 * i] = rgba[4 * i + 1] = rgba[4 * i + 2] = 0;
      continue;
    }
    rgba[4 * i] = srgbByte(s * lamp[0]);
    rgba[4 * i + 1] = srgbByte(s * lamp[1]);
    rgba[4 * i + 2] = srgbByte(s * lamp[2]);
  }
}
