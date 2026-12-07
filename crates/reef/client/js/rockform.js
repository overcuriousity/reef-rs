// The rock's form and shade (pure: no DOM). Spec: docs/superpowers/specs/2026-12-07-visual-overhaul-design.md, 6.1.
//
// body.js gives the rock's outline at the art grain; this module gives it a form and a shade,
// worked out once when the rock changes (Scene.setKinds), never per frame:
// - the height: the distance to the outline, eased so it rises steeply at the edge and flattens
//   inside, plus domain-warped value noise for lumps and ridges a few cells wide and fine
//   relief under a cell, and seeded pores; a big rock has several lumps, not one dome;
// - the normal from the height, a height of 1 standing RELIEF_CELLS cells toward the viewer;
// - the shade: a key light from above and a little from the front and the left, with a soft
//   wrap, times the ambient occlusion of the height around (crevices, pores and the root of
//   every lump are darker), times the self-shadow toward the key (a lump shades the face below
//   it), times a rim at the outline (more on the side away from the key);
// - the shade divided by its own mean over a window of `window` cells around each pixel, so it
//   averages 1 there: the simulated brightness and colour of the rock's cells survive at the
//   scale of cells, and the form only spreads that light within a cell or two (the spec's light
//   rule, 5);
// - with `steps` above 0, the shade drawn in that many even levels with ordered (Bayer 4 × 4)
//   dithering between neighbouring levels, which keeps its mean: the pixel-art finish.
// The shade is 0 outside the body. Pixels outside the body count as height 0, so nothing
// occludes or shadows through a hole or past the outline.

import { ROCK_KEY, ROCK_WRAP, ROCK_AO_RADIUS_CELLS, ROCK_PORES } from "./palette.js";

// How far toward the viewer a height of 1 stands, in cells: with the height reaching 1 at
// EASE_CELLS from the outline, the outline's faces turn about 60° from the viewer. Display choice.
const RELIEF_CELLS = 2.5;
// The distance from the outline at which the eased height reaches 1, cells. Display choice.
const EASE_CELLS = 2.5;
// The noise: lumps of about LUMP_CELLS cells (amplitude LUMP), fine relief of about FINE_CELLS
// (amplitude FINE), the lumps' coordinates warped by up to WARP_CELLS. Display choices.
const LUMP_CELLS = 3;
const LUMP = 0.35;
const FINE_CELLS = 0.6;
const FINE = 0.035;
const WARP_CELLS = 1.2;
// The thickness term: the mask blurred twice over THICK_CELLS; a thin part's height is
// 1 − THICK of a thick part's. Display choices.
const THICK_CELLS = 2;
const THICK = 0.6;
// No pixel's shade is below SHADE_FLOOR, before the finish: an underside stays readable.
const SHADE_FLOOR = 0.35;
// Pores: on a lattice of PORE_PX art pixels, a share ROCK_PORES of the places hold a pit up to
// PORE_MAX_PX across, PORE_DEPTH deep, none within PORE_EDGE_PX of the outline. Display choices.
const PORE_PX = 4;
const PORE_MAX_PX = 2;
const PORE_DEPTH = 0.12;
const PORE_EDGE_PX = 1.5;
// How strongly the surroundings' horizon darkens a pixel (0 to 1). Display choice.
const AO_STRENGTH = 1;
// The self-shadow: looked for up to SHADOW_CELLS toward the key; a pixel fully in it keeps
// 1 − SHADOW of its light; the shadow's edge is SHADOW_SOFT height units soft. Display choices.
const SHADOW_CELLS = 2;
const SHADOW = 0.45;
const SHADOW_SOFT = 0.12;
// The rim: the last RIM_PX art pixels at the outline lose up to RIM of their light, and up to
// RIM_AWAY more on the side facing away from the key. Display choices.
const RIM_PX = 1.5;
const RIM = 0.3;
const RIM_AWAY = 0.25;

const BAYER4 = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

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

// The exact Euclidean distance transform of one line (Felzenszwalb and Huttenlocher): `f` the
// squared distances so far, written over with the result.
function edt1(f, n, v, z, d) {
  let k = 0;
  v[0] = 0;
  z[0] = -Infinity;
  z[1] = Infinity;
  for (let q = 1; q < n; q++) {
    if (f[q] === Infinity) continue;
    let s;
    for (;;) {
      const p = v[k];
      if (f[p] === Infinity) { s = -Infinity; } else s = (f[q] + q * q - (f[p] + p * p)) / (2 * q - 2 * p);
      if (s <= z[k] && k > 0) { k--; continue; }
      break;
    }
    if (f[v[k]] === Infinity) { v[k] = q; z[k] = -Infinity; z[k + 1] = Infinity; continue; }
    k++;
    v[k] = q;
    z[k] = s;
    z[k + 1] = Infinity;
  }
  if (f[v[0]] === Infinity) { for (let q = 0; q < n; q++) d[q] = Infinity; } else {
    k = 0;
    for (let q = 0; q < n; q++) {
      while (z[k + 1] < q) k++;
      const p = v[k];
      d[q] = (q - p) * (q - p) + f[p];
    }
  }
  for (let q = 0; q < n; q++) f[q] = d[q];
}

// Per pixel, the distance in pixels to the nearest pixel outside the body (beyond the picture
// counts as inside: a rock sunk into the sand goes on below).
export function distanceToOutside(inside, w, h) {
  const big = Infinity;
  const g = new Float64Array(w * h);
  for (let o = 0; o < w * h; o++) g[o] = inside[o] ? big : 0;
  const n = Math.max(w, h);
  const f = new Float64Array(n), d = new Float64Array(n), z = new Float64Array(n + 1);
  const v = new Int32Array(n);
  for (let x = 0; x < w; x++) {
    for (let y = 0; y < h; y++) f[y] = g[y * w + x];
    edt1(f, h, v, z, d);
    for (let y = 0; y < h; y++) g[y * w + x] = f[y];
  }
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) f[x] = g[y * w + x];
    edt1(f, w, v, z, d);
    for (let x = 0; x < w; x++) g[y * w + x] = f[x];
  }
  const out = new Float32Array(w * h);
  for (let o = 0; o < w * h; o++) out[o] = Math.sqrt(g[o]);
  return out;
}

// A box blur of radius r (each way), separable, edges clamped.
function boxBlur(src, w, h, r) {
  if (r <= 0) return Float64Array.from(src);
  const tmp = new Float64Array(w * h), out = new Float64Array(w * h);
  for (let y = 0; y < h; y++) {
    let acc = 0;
    const row = y * w;
    for (let k = -r; k <= r; k++) acc += src[row + Math.min(w - 1, Math.max(0, k))];
    for (let x = 0; x < w; x++) {
      tmp[row + x] = acc;
      acc += src[row + Math.min(w - 1, x + r + 1)] - src[row + Math.max(0, x - r)];
    }
  }
  for (let x = 0; x < w; x++) {
    let acc = 0;
    for (let k = -r; k <= r; k++) acc += tmp[Math.min(h - 1, Math.max(0, k)) * w + x];
    for (let y = 0; y < h; y++) {
      out[y * w + x] = acc;
      acc += tmp[Math.min(h - 1, y + r + 1) * w + x] - tmp[Math.max(0, y - r) * w + x];
    }
  }
  return out;
}

// The key light's direction, normalised: x right, y down, z toward the viewer.
function keyOf() {
  const [x, y, z] = ROCK_KEY;
  const n = Math.hypot(x, y, z);
  return [x / n, y / n, z / n];
}

// The rock's form for `body` (body.js: bodyOf). `pxPerCell`: the body's pixels per cell;
// `window`: the cells over which the shade averages 1; `steps`: the levels of the pixel-art
// finish (0: none); `strength`: 0 (flat, every pixel 1) to 1 (all). Returns
// `{ height, shade, key }`: per pixel (w × h, 0 outside the body) the height and the shade, and
// the key light's direction.
export function formOf(body, { seed = 0, pxPerCell = 4, window = 3, steps = 0, strength = 1 } = {}) {
  const { w, h, inside } = body;
  const n = w * h;
  const height = new Float32Array(n), shade = new Float32Array(n);
  const key = keyOf();
  if (n === 0) return { height, shade, key };
  const ppc = pxPerCell;
  const dist = distanceToOutside(inside, w, h);
  // how much of the surroundings is rock (blurred twice over THICK_CELLS): a narrow waist or the
  // crease between two lumps stands lower than a thick body, so it reads as a crevice
  const tr = Math.max(1, Math.round(THICK_CELLS * ppc));
  const fill = new Float64Array(n);
  for (let o = 0; o < n; o++) fill[o] = inside[o];
  const thick = boxBlur(boxBlur(fill, w, h, tr), w, h, tr);

  // the height
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const o = y * w + x;
    if (!inside[o]) continue;
    const t = Math.min(1, dist[o] / (EASE_CELLS * ppc));
    // the lower of the eased distance and the thickness: both fall toward a convex outline, so
    // no ridge forms inside it, and at a waist the thickness is the lower
    const th = Math.min(1, Math.max(0, (thick[o] - 0.3) / 0.6));
    let v = Math.min(1 - (1 - t) * (1 - t), 1 - THICK + THICK * th * th * (3 - 2 * th));
    // lumps on warped coordinates, fading in from the outline so the edge stays whole
    const u = x / ppc, q = y / ppc;
    const wu = u + WARP_CELLS * 2 * (noise(u / 2.5, q / 2.5, seed, 11) - 0.5);
    const wq = q + WARP_CELLS * 2 * (noise(u / 2.5, q / 2.5, seed, 12) - 0.5);
    const fade = Math.min(1, dist[o] / ppc);
    v += fade * (LUMP * 2 * (noise(wu / LUMP_CELLS, wq / LUMP_CELLS, seed, 13) - 0.5) + FINE * 2 * (noise(u / FINE_CELLS, q / FINE_CELLS, seed, 14) - 0.5));
    // pores
    if (dist[o] > PORE_EDGE_PX) {
      const ci = Math.floor(x / PORE_PX), cj = Math.floor(y / PORE_PX);
      for (let j = cj - 1; j <= cj + 1; j++) for (let i = ci - 1; i <= ci + 1; i++) {
        if (hash(i, j, seed, 21) >= ROCK_PORES * PORE_PX * PORE_PX / 4) continue;
        const px = (i + hash(i, j, seed, 22)) * PORE_PX, py = (j + hash(i, j, seed, 23)) * PORE_PX;
        const r = 0.5 + (PORE_MAX_PX - 0.5) * hash(i, j, seed, 24);
        const d2 = ((x + 0.5 - px) ** 2 + (y + 0.5 - py) ** 2) / (r * r);
        if (d2 < 1) v -= PORE_DEPTH * (1 - d2);
      }
    }
    height[o] = Math.max(0, v);
  }

  // the height around a pixel: outside the body 0
  const hAt = (x, y, hc) => (x < 0 || x >= w ? hc : y < 0 ? 0 : y >= h ? hc : inside[y * w + x] ? height[y * w + x] : 0);
  // one height unit in pixels' worth: a slope of dh per pixel is dh × zs in units of distance
  const zs = RELIEF_CELLS * ppc;
  const aoR = Math.max(1, Math.round(ROCK_AO_RADIUS_CELLS * ppc));
  const dirs = [[1, 0], [-1, 0], [0, 1], [0, -1], [0.7071, 0.7071], [-0.7071, 0.7071], [0.7071, -0.7071], [-0.7071, -0.7071]];
  const kxy = Math.hypot(key[0], key[1]);
  const sx = kxy > 0 ? key[0] / kxy : 0, sy = kxy > 0 ? key[1] / kxy : 0;
  // the ray toward the key rises this many height units per pixel
  const rise = kxy > 0 ? key[2] / kxy / zs : Infinity;
  const shadowSteps = Math.round(SHADOW_CELLS * ppc);

  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const o = y * w + x;
    if (!inside[o]) continue;
    const hc = height[o];
    // the normal
    const ax = -(hAt(x + 1, y, hc) - hAt(x - 1, y, hc)) * zs / 2;
    const ay = -(hAt(x, y + 1, hc) - hAt(x, y - 1, hc)) * zs / 2;
    const nn = Math.hypot(ax, ay, 1);
    const nx = ax / nn, ny = ay / nn, nz = 1 / nn;
    const facing = nx * key[0] + ny * key[1] + nz * key[2];
    const lit = ROCK_WRAP + (1 - ROCK_WRAP) * Math.max(0, facing);
    // ambient occlusion: over the directions, the mean of how far the horizon rises above the
    // surface's own tangent there (as sines), so a convex face is not occluded by its own slope
    let occ = 0;
    for (const [dx, dy] of dirs) {
      const tangent = -(ax * dx + ay * dy);
      let best = tangent;
      for (let k = 1; k <= aoR; k++) {
        const qx = Math.round(x + dx * k), qy = Math.round(y + dy * k);
        const rise2 = (hAt(qx, qy, hc) - hc) * zs / k;
        if (rise2 > best) best = rise2;
      }
      occ += Math.max(0, best / Math.hypot(1, best) - tangent / Math.hypot(1, tangent));
    }
    const ao = 1 - AO_STRENGTH * occ / dirs.length;
    // the self-shadow toward the key
    let sh = 0;
    for (let k = 1; k <= shadowSteps; k++) {
      const qx = Math.round(x + sx * k), qy = Math.round(y + sy * k);
      if (qx < 0 || qy < 0 || qx >= w || qy >= h) break;
      const over = hAt(qx, qy, hc) - (hc + rise * k);
      if (over > 0) sh = Math.max(sh, Math.min(1, over / SHADOW_SOFT));
    }
    const shadow = 1 - SHADOW * sh;
    // the rim
    let rim = 1;
    if (dist[o] < RIM_PX) {
      const e = 1 - dist[o] / RIM_PX;
      const away = nx * sx + ny * sy < 0 ? 1 : 0;
      rim = 1 - e * (RIM + RIM_AWAY * away);
    }
    shade[o] = lit * ao * shadow * rim;
  }

  // the local mean over the window, inside pixels only
  const r = Math.max(1, Math.round((window * ppc) / 2));
  const ins = new Float64Array(n);
  for (let o = 0; o < n; o++) ins[o] = inside[o];
  const den = boxBlur(ins, w, h, r);
  // (twice: once leaves the windows' own means off by the mean's own variation)
  for (let pass = 0; pass < 3; pass++) {
    const num = boxBlur(shade, w, h, r);
    for (let o = 0; o < n; o++) {
      if (!inside[o]) continue;
      shade[o] = den[o] > 0 && num[o] > 0 ? shade[o] * den[o] / num[o] : 1;
      if (pass === 2 && shade[o] < SHADE_FLOOR) shade[o] = SHADE_FLOOR;
    }
  }

  // the pixel-art finish: even levels between the shade's 2nd and 98th percentiles, dithered
  if (steps > 1) {
    const vals = [];
    for (let o = 0; o < n; o++) if (inside[o]) vals.push(shade[o]);
    vals.sort((a, b) => a - b);
    const lo = Math.max(0.05, vals[Math.floor(0.02 * (vals.length - 1))]);
    const hi = Math.max(lo + 1e-6, vals[Math.floor(0.98 * (vals.length - 1))]);
    const step = (hi - lo) / (steps - 1);
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      const o = y * w + x;
      if (!inside[o]) continue;
      const t = (shade[o] - lo) / step;
      const k = Math.floor(t);
      const threshold = (BAYER4[(y & 3) * 4 + (x & 3)] + 0.5) / 16;
      const level = Math.min(steps - 1, Math.max(0, k + (t - k > threshold ? 1 : 0)));
      shade[o] = lo + level * step;
    }
  }

  if (strength !== 1) for (let o = 0; o < n; o++) if (inside[o]) shade[o] = 1 + strength * (shade[o] - 1);
  return { height, shade, key };
}
