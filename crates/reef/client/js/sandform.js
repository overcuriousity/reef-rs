// The bed's surface (pure: no DOM). Spec: docs/superpowers/specs/2026-12-02-reef-rs-design.md, section 10 (the visual overhaul of 2026-12-07).
//
// The ripples: the bed's top is a gentle height in the tank's own coordinates (x along the tank,
// z the depth from the front glass, both in art pixels), crests running from the front back,
// wavy, SAND_RIPPLE_MM apart, with low mounds; lit by the same key as the rock, so the faces
// turned to the left are lighter. Laid out in the tank and projected, the ripples come closer
// together toward the back. Their shade averages 1.
//
// The face at the glass: sand pressed against the glass, grains FACE_GRAIN_PX across on a lattice
// whose rows are offset by half a grain (no grid, no layers), with faint vertical streaks, falling
// linearly by FACE_DARKEN from the lip to the bottom. It only darkens.
//
// The grains: per art pixel of the picture, a lightness factor from SAND_TINTS, with a share
// SAND_DARK_GRAIN of dark grains and SAND_FLECK of light shell flecks; their contrast falls with
// the square of the size things are drawn at their depth, so the sand looks finer toward the
// back. The factor averages 1 and changes lightness only, never the hue.
//
// The cast shadow: the rock stands in the rock layer, from FRONT_SHARE to FRONT_SHARE +
// ROCK_SHARE of the tank's depth, as thick as that layer. From each pixel of the bed's top a few
// rays go toward the key light (rockform.js), spread over a small cone so the shadow's edge
// widens with the distance from the rock; the share of them that pass through a rock cell of
// the rock layer within its depth is the share of the light the rock takes from that pixel,
// times CAST_SHADOW. The key comes from the front, so nothing in front of the rock lies in its
// shadow. A column whose sand already lies under rock in the simulation (a rock cell above its
// top sand cell) is shaded by the simulated light itself and gets no second darkening. The
// shadow only darkens: it never lifts the bed above the simulated light.

import {
  CAST_SHADOW, CAST_SPREAD, ROCK_KEY, SAND_RIPPLE_MM, SAND_RIPPLE, SAND_TINTS, SAND_DARK_GRAIN, SAND_FLECK, SAND_STEPS,
  FACE_GRAIN_PX, FACE_DARKEN, FACE_STREAK, CAST_SOFT_PX, SAND_MOUND_PX as MOUND_PX, SAND_MOUND as MOUND,
  SAND_DARK as DARK, SAND_FLECK_LIGHT as FLECK,
} from "./palette.js";
import { scaleAt } from "./projection.js";

// The rock layer's depth, as shares of the tank's depth from the front glass (reef-core
// config: FRONT_SHARE 0.30, ROCK_SHARE 0.50).
const ROCK_FROM = 0.3;
const ROCK_TO = 0.8;
const ROCK = 1;

// The rays' offsets from the key, in the key's x and y (3 × 3).
const OFFSETS = [-1, 0, 1].flatMap((a) => [-1, 0, 1].map((b) => [a, b]));

// The key light's direction, normalised, with `dx`, `dy` added before normalising.
function ray(dx, dy) {
  const x = ROCK_KEY[0] + dx, y = ROCK_KEY[1] + dy, z = ROCK_KEY[2];
  const n = Math.hypot(x, y, z);
  return [x / n, y / n, z / n];
}

// Per art pixel of `scene` (scene.js), the factor the rock's cast shadow leaves on the light: 1
// everywhere but on the bed's top, where it is 1 − CAST_SHADOW × the share of rays blocked.
export function castShadow(scene) {
  const { width: w, height: h, face, depth, litX, litY, kinds, cellPx: cp, cellsWide: cw, cellsHigh: ch } = scene;
  const out = new Float32Array(w * h).fill(1);
  const D = scene.depthPx;
  const BED = 3;
  // a column whose top sand cell has rock above it
  const covered = new Uint8Array(cw);
  for (let x = 0; x < cw; x++) {
    for (let y = 0; y < ch; y++) {
      if (kinds[y * cw + x] === ROCK) { covered[x] = 1; break; }
      if (kinds[y * cw + x] !== 0) break;
    }
  }
  const rays = OFFSETS.map(([a, b]) => ray(a * CAST_SPREAD, b * CAST_SPREAD));
  const step = cp / 2;
  const rockAt = (X, Y) => {
    const i = Math.floor(X / cp), j = Math.floor(Y / cp);
    return i >= 0 && j >= 0 && i < cw && j < ch && kinds[j * cw + i] === ROCK;
  };
  for (let p = 0; p < w * h; p++) {
    if (face[p] !== BED) continue;
    const z0 = depth[p] * D;
    if (z0 <= ROCK_FROM * D) continue;
    const X0 = litX[p], Y0 = litY[p];
    const col = Math.floor(X0 / cp);
    if (col < 0 || col >= cw || covered[col]) continue;
    let blocked = 0;
    for (const [kx, ky, kz] of rays) {
      if (kz <= 0) continue;
      // along the ray, the depth falls by kz per unit: inside the rock layer from t0 to t1
      const t0 = Math.max(0, (z0 - ROCK_TO * D) / kz), t1 = (z0 - ROCK_FROM * D) / kz;
      for (let t = t0; t <= t1; t += step) {
        if (rockAt(X0 + t * kx, Y0 + t * ky)) { blocked++; break; }
      }
    }
    if (blocked > 0) out[p] = 1 - CAST_SHADOW * blocked / rays.length;
  }
  // softened on the picture over the bed's pixels alone, twice over CAST_SOFT_PX, so neither the
  // rock's cells nor a column left out show as steps
  const bed = new Float64Array(w * h), loss = new Float64Array(w * h);
  const behind = (p) => face[p] === BED && depth[p] * D > ROCK_FROM * D;
  for (let p = 0; p < w * h; p++) if (behind(p)) { bed[p] = 1; loss[p] = 1 - out[p]; }
  const r = CAST_SOFT_PX;
  const num = blur(blur(loss, w, h, r), w, h, r), den = blur(blur(bed, w, h, r), w, h, r);
  for (let p = 0; p < w * h; p++) {
    if (!behind(p)) continue;
    const col = Math.floor(litX[p] / cp);
    // (the softening spreads no shadow into a column the simulated light already shades)
    out[p] = col < 0 || col >= cw || covered[col] ? 1 : den[p] > 0 ? 1 - Math.min(CAST_SHADOW, num[p] / den[p]) : 1;
  }
  return out;
}

// A box blur of radius r (each way), separable, edges clamped.
function blur(src, w, h, r) {
  const tmp = new Float64Array(w * h), out = new Float64Array(w * h);
  for (let y = 0; y < h; y++) {
    let acc = 0;
    const row = y * w;
    for (let k = -r; k <= r; k++) acc += src[row + Math.min(w - 1, Math.max(0, k))];
    for (let x = 0; x < w; x++) {
      tmp[row + x] = acc / (2 * r + 1);
      acc += src[row + Math.min(w - 1, x + r + 1)] - src[row + Math.max(0, x - r)];
    }
  }
  for (let x = 0; x < w; x++) {
    let acc = 0;
    for (let k = -r; k <= r; k++) acc += tmp[Math.min(h - 1, Math.max(0, k)) * w + x];
    for (let y = 0; y < h; y++) {
      out[y * w + x] = acc / (2 * r + 1);
      acc += tmp[Math.min(h - 1, y + r + 1) * w + x] - tmp[Math.max(0, y - r) * w + x];
    }
  }
  return out;
}

// A pseudo-random number in [0, 1) for the integer point (i, j), from `seed` and `salt`.
function hash(i, j, seed, salt) {
  let h = (Math.imul(i, 374761393) + Math.imul(j, 668265263) + Math.imul(seed, 2246822519) + Math.imul(salt, 3266489917)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h = Math.imul(h ^ (h >>> 16), 2246822519);
  return ((h ^ (h >>> 13)) >>> 0) / 4294967296;
}

// Smooth value noise in [0, 1) at (x, y), lattice spacing 1.
function noise(x, y, seed, salt) {
  const i = Math.floor(x), j = Math.floor(y), fx = x - i, fy = y - j;
  const sx = fx * fx * (3 - 2 * fx), sy = fy * fy * (3 - 2 * fy);
  const a = hash(i, j, seed, salt), b = hash(i + 1, j, seed, salt);
  const c = hash(i, j + 1, seed, salt), d = hash(i + 1, j + 1, seed, salt);
  return (a * (1 - sx) + b * sx) * (1 - sy) + (c * (1 - sx) + d * sx) * sy;
}

// The ripples' wavelength in art pixels of 1.5 mm, and how far the crests wander (art pixels).
const RIPPLE_PX = SAND_RIPPLE_MM / 1.5;
const RIPPLE_WANDER = RIPPLE_PX * 0.6;

// The ripples' shade at the tank's (x, z), art pixels: 1 + SAND_RIPPLE × the slope toward the
// key, of mean 1.
export function rippleShade(seed, x, z) {
  const s = Math.abs(Math.floor(seed)) % 2147483647;
  // the crest line wanders with the depth and a little along the tank
  const u = x + RIPPLE_WANDER * 2 * (noise(z / 45, x / 120, s, 31) - 0.5);
  const a = (2 * Math.PI * u) / RIPPLE_PX;
  // a ripple's profile, steeper on one side: its slope, at most about 1
  const slope = (Math.cos(a) + 0.3 * Math.cos(2 * a + 1)) / 1.3;
  // the mounds' slope along the tank, by a difference of noise
  const m = (noise((x + 4) / MOUND_PX, z / MOUND_PX, s, 32) - noise((x - 4) / MOUND_PX, z / MOUND_PX, s, 32)) * MOUND_PX / 8;
  // the key comes from the left: a face rising to the right faces it
  const toward = -Math.sign(ROCK_KEY[0]) || 1;
  return 1 + SAND_RIPPLE * toward * (slope + MOUND * m);
}

const TINTS_MEAN = SAND_TINTS.reduce((a, b) => a + b, 0) / SAND_TINTS.length;
const GRAIN_MEAN = SAND_FLECK * FLECK + SAND_DARK_GRAIN * DARK + (1 - SAND_FLECK - SAND_DARK_GRAIN) * TINTS_MEAN;

// The grain's lightness factor at the picture's art pixel (px, py) on sand at depth `d`.
export function sandGrain(seed, px, py, d) {
  const s = Math.abs(Math.floor(seed)) % 2147483647;
  const u = hash(px, py, s, 41);
  const g = u < SAND_FLECK ? FLECK : u < SAND_FLECK + SAND_DARK_GRAIN ? DARK
    : SAND_TINTS[Math.min(SAND_TINTS.length - 1, Math.floor(hash(px, py, s, 42) * SAND_TINTS.length))];
  const k = scaleAt(d);
  return 1 + (g / GRAIN_MEAN - 1) * k * k;
}

const BAYER4 = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

// The ripples' shade drawn in SAND_STEPS even levels over its range, dithered by the picture's
// art pixel (px, py): the pixel-art finish, keeping the mean.
export function steppedRipple(v, px, py) {
  if (SAND_STEPS < 2) return v;
  const lo = 1 - SAND_RIPPLE * 1.4, hi = 1 + SAND_RIPPLE * 1.4;
  const step = (hi - lo) / (SAND_STEPS - 1);
  const t = (v - lo) / step;
  const k = Math.floor(t);
  const threshold = (BAYER4[(py & 3) * 4 + (px & 3)] + 0.5) / 16;
  const level = Math.min(SAND_STEPS - 1, Math.max(0, k + (t - k > threshold ? 1 : 0)));
  return lo + level * step;
}

// The face's lightness factor at the picture's art pixel (px, py), `below` rows under the lip of a
// face `bedPx` rows high; `amount` scales the grains and the streaks (0: none, 1: as drawn), not
// the darkening. Its mean over the face's rows is about 1 − FACE_DARKEN / 2.
export function faceGrain(seed, px, py, below, bedPx, amount = 1) {
  const s = Math.abs(Math.floor(seed)) % 2147483647;
  const g = FACE_GRAIN_PX;
  const j = Math.floor(py / g);
  const i = Math.floor((px + (j & 1) * (g >> 1)) / g);
  const u = hash(i, j, s, 51);
  const t = u < SAND_FLECK * 2 ? FLECK : u < SAND_FLECK * 2 + SAND_DARK_GRAIN * 2 ? DARK
    : SAND_TINTS[Math.min(SAND_TINTS.length - 1, Math.floor(hash(i, j, s, 52) * SAND_TINTS.length))];
  const grain = 1 + amount * (t / GRAIN_MEAN_FACE - 1);
  const streak = 1 + amount * FACE_STREAK * 2 * (noise(px / 5, 0.5, s, 53) - 0.5);
  const fall = 1 - FACE_DARKEN * Math.min(1, Math.max(0, (below + 0.5) / Math.max(1, bedPx)));
  return grain * streak * fall;
}
const GRAIN_MEAN_FACE = SAND_FLECK * 2 * FLECK + SAND_DARK_GRAIN * 2 * DARK
  + (1 - SAND_FLECK * 2 - SAND_DARK_GRAIN * 2) * TINTS_MEAN;
