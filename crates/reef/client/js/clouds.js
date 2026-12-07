// Clouds passing the sun: a slow, soft dimming that drifts along the tank (picture only).
//
// The view lays a pattern of darker and lighter bands over the tank's picture, as the shadows
// of clouds sweep over a reef: each column of the tank is dimmed by up to CLOUD_DEPTH where a
// cloud stands over it, the pattern drifts along the tank at CLOUD_SPEED_PX art pixels a
// second, changes its shape slowly as it goes, and the whole sky thickens and thins over
// minutes. It runs on the browser's clock, not the tank's, so a fast forward does not make it
// flicker. It only darkens: a cloud takes light away, it never adds any. The simulated light
// is untouched, and nothing here is sent back. With the lamp at or below NIGHT_LEVEL of full
// there are no clouds, and between that and CLEAR_FROM they fade in, so the night lift and the
// moonlight are as they were.

// The most a cloud dims a column, as a share of its light.
export const CLOUD_DEPTH = 0.35;
// How fast the pattern drifts along the tank, art pixels of 1.5 mm per second.
export const CLOUD_SPEED_PX = 12;
// The lamp's level (its brightest channel, 0 to 1) at or below which there are no clouds, and
// from which they are at full strength.
export const NIGHT_LEVEL = 0.05;
export const CLEAR_FROM = 0.3;
// Art pixels per sample of the pattern along the tank; the view stretches it smoothly.
export const CLOUD_STEP_PX = 8;

// A smooth value in 0..1 at `x` of a line of random values one unit apart (value noise with a
// smoothstep between knots), fixed by `seed` and `salt`.
function noise1(x, seed, salt) {
  const i = Math.floor(x);
  const f = x - i;
  const u = f * f * (3 - 2 * f);
  return knot(i, seed, salt) * (1 - u) + knot(i + 1, seed, salt) * u;
}

function knot(i, seed, salt) {
  let h = (Math.imul(i | 0, 0x27d4eb2d) ^ Math.imul(seed | 0, 0x165667b1) ^ Math.imul(salt, 0x9e3779b1)) >>> 0;
  h = Math.imul(h ^ (h >>> 15), 0x85ebca77) >>> 0;
  h = Math.imul(h ^ (h >>> 13), 0xc2b2ae3d) >>> 0;
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

// The cloud cover over the column at art pixel `x` at `t` seconds, 0 (clear) to 1 (a full
// cloud): two scales of cloud drifting at slightly different speeds, edged softly, under a
// sky whose share of cloud rises and falls over minutes.
export function cloudCover(x, t, seed = 0) {
  const drift = x - CLOUD_SPEED_PX * t;
  const big = noise1(drift / 150 + t / 300, seed, 1);
  const small = noise1((x - 1.4 * CLOUD_SPEED_PX * t) / 70, seed, 2);
  const sky = 0.5 + 0.5 * Math.sin(t / 150 + 6.28 * knot(0, seed, 3));
  const v = 0.7 * big + 0.3 * small + 0.18 * (sky - 0.5);
  const lo = 0.45;
  const hi = 0.66;
  const c = Math.min(1, Math.max(0, (v - lo) / (hi - lo)));
  return c * c * (3 - 2 * c);
}

// How strongly clouds show at a lamp level (0 to 1): 0 at night, 1 by day.
export function cloudStrength(lampLevel) {
  const c = Math.min(1, Math.max(0, (lampLevel - NIGHT_LEVEL) / (CLEAR_FROM - NIGHT_LEVEL)));
  return c * c * (3 - 2 * c);
}

// Writes into `rgba` (4 bytes per sample) the factor on the light of every sample of a tank
// `samples` samples long (CLOUD_STEP_PX art pixels each) at `t` seconds, as grey for a
// multiplying layer: 255 where nothing dims, 255 · (1 − CLOUD_DEPTH · strength · cover)
// under a cloud.
export function cloudRow(rgba, samples, t, seed, strength) {
  for (let i = 0; i < samples; i++) {
    const f = 1 - CLOUD_DEPTH * strength * cloudCover((i + 0.5) * CLOUD_STEP_PX, t, seed);
    const g = Math.round(255 * f);
    rgba[4 * i] = g;
    rgba[4 * i + 1] = g;
    rgba[4 * i + 2] = g;
    rgba[4 * i + 3] = 255;
  }
}
