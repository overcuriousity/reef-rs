// The bed's surface (pure: no DOM). Spec: docs/superpowers/specs/2026-12-07-visual-overhaul-design.md, 6.2 and 6.3.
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

import { CAST_SHADOW, CAST_SPREAD, ROCK_KEY } from "./palette.js";

// The rock layer's depth, as shares of the tank's depth from the front glass (reef-core
// config: FRONT_SHARE 0.30, ROCK_SHARE 0.50).
const ROCK_FROM = 0.3;
const ROCK_TO = 0.8;
const ROCK = 1;
// The softening's radius, art pixels (twice). Display choice.
const CAST_SOFT_PX = 3;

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
    out[p] = den[p] > 0 ? 1 - Math.min(CAST_SHADOW, num[p] / den[p]) : 1;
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
