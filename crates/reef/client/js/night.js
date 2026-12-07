// The night lift: the view's own faint light at night (design section 5.6).
//
// By day and at dusk the picture is as simulated. As the lamp's light falls below NIGHT_BELOW
// of the full lamp, the view adds an even, faint, blue-grey light of its own and takes most of
// the strength out of the colours; at no light this floor alone shows the tank, with lit sand
// at NIGHT_FLOOR of full brightness on the screen. Moonlight adds to the floor. The lift is
// picture only: the simulation's light is untouched, and nothing here is sent back.
//
// Every function is pure and allocates nothing unless it says so; the scene calls `lifted`
// once per art pixel, after the converter and before the transfer curve.
//
// The constants are display choices (owner: "i would expect to see something even at
// midnight, although dark"; the look of docs/art/ui/mockups-2026-12-06/night-light.html,
// which the owner accepted). Source: display choice.

import { REFLECTANCE } from "./palette.js";

// The lamp's light, as a share of the full lamp's luminance, below which the lift begins.
// 0.3 and not the brief's 0.05: in the tank as drawn, lit sand under the full lamp is about 70
// of 255, so at a twentieth of the lamp it is darker (about 10) than the floor of a dark night
// (about 26), and the tank would darken at dusk and lighten again at night. The floor fades in
// over a range wide enough that more lamp light is never a darker picture: the weight's steepest
// fall (1.5 / NIGHT_BELOW per unit of share) times the floor stays below the light gained.
export const NIGHT_BELOW = 0.3;
// Lit sand's brightness on the screen at no light, as a share of full scale (0.10 is about
// 26 of 255). Brightness is the luminance through the screen's transfer curve.
export const NIGHT_FLOOR = 0.1;
// The share of a colour's strength taken out at no light: the colour is mixed this far
// toward its grey.
export const NIGHT_DESATURATE = 0.55;
// The floor's colour, linear R, G, B.
export const NIGHT_TINT = [0.62, 0.78, 1.0];

// The luminance of linear sRGB R, G, B (Rec. 709 weights).
export function greyOf(rgb) {
  return 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
}

// The floor in linear terms: NIGHT_FLOOR is a brightness on the screen, so it is taken back
// through the sRGB transfer curve (0.10 is a linear 0.0100).
const FLOOR_LINEAR = Math.pow((NIGHT_FLOOR + 0.055) / 1.055, 2.4);
// The tint scaled to luminance 1, so a grey surface as bright as lit sand (its `reflect`
// of luminance 1) lands at exactly NIGHT_FLOOR.
const TINT_LUMINANCE = greyOf(NIGHT_TINT);
const FLOOR_R = (FLOOR_LINEAR * NIGHT_TINT[0]) / TINT_LUMINANCE;
const FLOOR_G = (FLOOR_LINEAR * NIGHT_TINT[1]) / TINT_LUMINANCE;
const FLOOR_B = (FLOOR_LINEAR * NIGHT_TINT[2]) / TINT_LUMINANCE;

// How much of the lift applies at the lamp's share `lampShare` of its full luminance: 0 from
// NIGHT_BELOW up (by day), 1 at no light, smooth between (a smoothstep, flat at both ends, so
// that moonlight, which adds its own light, never makes the picture darker). A share that is
// not a number counts as day.
export function nightWeight(lampShare) {
  if (!(lampShare < NIGHT_BELOW)) return 0;
  if (lampShare <= 0) return 1;
  const t = 1 - lampShare / NIGHT_BELOW;
  return t * t * (3 - 2 * t);
}

// The lifted colour of one pixel, linear R, G, B into `out[0..2]` (which may be `lit`);
// returns `out`.
// - `lit`: the converter's linear colour of the surface under the simulated light.
// - `reflect`: the surface's colour under the full lamp relative to lit sand (nightReflect).
// - `shade`: the body's shade factor at the pixel; 1 where the caller applies it afterwards.
// - `weight`: nightWeight of the lamp's share.
// `lit` is mixed toward its grey by weight × NIGHT_DESATURATE, and the floor is added: weight ×
// the floor × the tint × `reflect` mixed NIGHT_DESATURATE toward its grey × `shade`. At weight
// 0 the result is `lit` exactly.
export function lifted(lit, reflect, shade, weight, out) {
  const r = lit[0];
  const g = lit[1];
  const b = lit[2];
  if (!(weight > 0)) {
    out[0] = r;
    out[1] = g;
    out[2] = b;
    return out;
  }
  const w = weight > 1 ? 1 : weight;
  const pull = w * NIGHT_DESATURATE;
  const litGrey = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  const rr = reflect[0];
  const rg = reflect[1];
  const rb = reflect[2];
  const reflGrey = 0.2126 * rr + 0.7152 * rg + 0.0722 * rb;
  const f = w * shade;
  out[0] = r + (litGrey - r) * pull + f * FLOOR_R * (rr + (reflGrey - rr) * NIGHT_DESATURATE);
  out[1] = g + (litGrey - g) * pull + f * FLOOR_G * (rg + (reflGrey - rg) * NIGHT_DESATURATE);
  out[2] = b + (litGrey - b) * pull + f * FLOOR_B * (rb + (reflGrey - rb) * NIGHT_DESATURATE);
  return out;
}

// Each lamp channel's luminance at level 1, from `lights` (per channel, its light at level 1
// in light bytes per band, as scene.js's channelLight gives it) on a perfect white through
// `converter`. Allocates the result, a Float64Array of one value per channel; call it once per
// lamp, not per frame.
export function channelLuminances(converter, lights) {
  const out = new Float64Array(lights.length);
  const white = new Float64Array(16).fill(1);
  const sum = new Float64Array(4);
  for (let c = 0; c < lights.length; c++) {
    converter.linear(lights[c], white, sum, 0);
    out[c] = sum[3] > 0 ? sum[3] : 0;
  }
  return out;
}

// The lamp's light as a share of the full lamp's luminance, 0 to 1, from a frame's channel
// `levels` (0 to 1 each) and the channels' `luminances` (channelLuminances). Without
// luminances, or when they are all zero, the mean level.
export function lampShare(levels, luminances = null) {
  const n = levels.length;
  if (n === 0) return 0;
  let sum = 0;
  let full = 0;
  if (luminances && luminances.length === n) {
    for (let c = 0; c < n; c++) {
      sum += clamp01(levels[c]) * luminances[c];
      full += luminances[c];
    }
  }
  if (!(full > 0)) {
    sum = 0;
    for (let c = 0; c < n; c++) sum += clamp01(levels[c]);
    full = n;
  }
  return clamp01(sum / full);
}

// A surface's `reflect` for `lifted`: its linear colour under the full lamp (every band at
// 255) through `converter`, divided by the luminance of lit sand (REFLECTANCE.sand) under the
// full lamp, so lit sand's is 1. Into `out` (allocated when not given); returns it. With an
// `out` given it allocates nothing after the first call for a converter, so a coral's pixel
// may call it (one more pass of the converter); a fixed surface calls it once per lamp.
export function nightReflect(converter, reflectance, out = new Float64Array(3)) {
  let k = SAND_SCALE.get(converter);
  if (k === undefined) {
    converter.shown(FULL_LAMP, REFLECTANCE.sand, SCRATCH, 0);
    const sandGrey = greyOf(SCRATCH);
    k = sandGrey > 0 ? 1 / sandGrey : 0;
    SAND_SCALE.set(converter, k);
  }
  const lin = SCRATCH;
  converter.shown(FULL_LAMP, reflectance, lin, 0);
  out[0] = lin[0] * k;
  out[1] = lin[1] * k;
  out[2] = lin[2] * k;
  return out;
}

// The light picture as sent (`bytes`, the light times `gain`) on the scale without gain, as
// floats and not rounded, into `out` (a Float32Array as long); returns it. Rounding to the
// old scale would leave moonlight a handful of levels, which shows as bands. A gain that is
// not a positive finite number counts as 1.
export function ungained(bytes, gain, out) {
  const k = gain > 0 && gain < Infinity ? 1 / gain : 1;
  for (let i = 0; i < bytes.length; i++) out[i] = bytes[i] * k;
  return out;
}

// The full lamp in light bytes, every band at 255; one scratch for the converter's output;
// per converter, 1 over lit sand's luminance under the full lamp.
const FULL_LAMP = new Float64Array(16).fill(255);
const SCRATCH = new Float64Array(4);
const SAND_SCALE = new WeakMap();

function clamp01(v) {
  return v > 0 ? (v < 1 ? v : 1) : 0;
}
