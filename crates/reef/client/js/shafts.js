// Light rays: thin streaks of light from the lamp down through the water, fanned both ways,
// fading downward, flickering and wandering with the ripples of the surface (picture only).
//
// What a reef tank under LED fixtures shows: the many diodes of the lamp above the whole
// water top each send light through a rippled surface, which bends it into thin streaks that
// lean either way within a few tens of degrees of the vertical and come and go within a second
// or two as the ripples pass (no broad beams leaning one way, as sunlight through a window
// gives, and no clouds: an LED lamp has none). The view draws them over the tank's picture
// (view.js: paintShafts) on a grid of SHAFT_STEP_PX art pixels, stretched smoothly, with the
// `screen` composite, which adds about what the light would add in linear colour on dark water
// and less on bright, as light does. Their strength is SHAFTS (palette.js) × the lamp's level,
// in the lamp's colour (scene.js: `lampLevel`, `lampLin`), and none when the lamp is off. They
// run on the browser's clock, so a fast forward does not make them race. Nothing here is sent
// back. Source: display choices, after how LED-lit tanks look.

import { srgbByte } from "./colour.js";

// Art pixels per sample of the rays' grid.
export const SHAFT_STEP_PX = 2;
// About one ray per this many art pixels along the tank (7.2 cm). (24 until 2026-12-08: the
// owner found the rays too frequent.)
export const RAY_SPACING_PX = 48;
// The most a ray leans from the vertical, as horizontal art pixels per art pixel down (about
// 20 degrees).
export const RAY_LEAN_MOST = 0.36;
// How far a ray's top wanders either side with the ripples, art pixels.
const WANDER_PX = 4;
// How much of a ray's light is left at the bottom of the tank against its top: a streak is
// seen mostly in the upper water, where the ripples' focus is sharp, and blurs away below.
const FADE_AT_BOTTOM = 0.03;

// A fixed hash of the seed, a salt and an index, 0 <= h < 1.
function hash01(seed, salt, i) {
  let h = (Math.imul(seed | 0, 0x9e3779b1) ^ Math.imul(salt, 0x85ebca77) ^ Math.imul(i, 0xc2b2ae3d)) >>> 0;
  h = Math.imul(h ^ (h >>> 16), 0x7feb352d) >>> 0;
  h = Math.imul(h ^ (h >>> 15), 0x846ca68b) >>> 0;
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

// The rays of a tank `w` art pixels wide, fixed by the seed: about one per RAY_SPACING_PX.
export function shaftBands(seed, w) {
  const n = Math.max(2, Math.round(w / RAY_SPACING_PX));
  const rays = [];
  for (let i = 0; i < n; i++) {
    rays.push({
      x: ((i + 0.15 + 0.7 * hash01(seed, 7001, i)) * w) / n,
      lean: RAY_LEAN_MOST * (2 * hash01(seed, 7002, i) - 1),
      width: 2 + 2 * hash01(seed, 7003, i),
      strength: 0.5 + 0.5 * hash01(seed, 7004, i),
      phase: 6.28 * hash01(seed, 7005, i),
      // the ripples' rhythm: a ray comes and goes every 1 to 3 seconds
      period: 1 + 2 * hash01(seed, 7006, i),
      wander: 5 + 4 * hash01(seed, 7007, i),
    });
  }
  return rays;
}

// The rays at `t` seconds, 0 to 1, into `out` (sw × sh samples, SHAFT_STEP_PX art pixels each)
// of a tank `h` art pixels high. (`seed` is not read: the rays carry what the seed made.)
export function shaftField(out, sw, sh, h, rays, t, _seed) {
  out.fill(0);
  const k = -Math.log(FADE_AT_BOTTOM);
  for (const r of rays) {
    // a ray's light comes and goes with the ripples: a slow and a quick swell, multiplied, so
    // that it is now bright, now gone
    const slow = 0.5 + 0.5 * Math.sin((6.28 * t) / r.period + r.phase);
    const quick = 0.5 + 0.5 * Math.sin((6.28 * t) / (0.37 * r.period) + 2.3 * r.phase);
    const strength = r.strength * slow * slow * (0.4 + 0.6 * quick);
    if (strength < 0.01) continue;
    const top = r.x + WANDER_PX * Math.sin((6.28 * t) / r.wander + r.phase);
    for (let sy = 0; sy < sh; sy++) {
      const py = (sy + 0.5) * SHAFT_STEP_PX;
      const fade = Math.exp((-k * py) / h);
      const half = r.width * (1 + (1.5 * py) / h);
      const centre = top + r.lean * py;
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
