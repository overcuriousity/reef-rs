// The look of a branching stony coral (Pocillopora damicornis) at the art grain (pure: no DOM).
//
// The measure is the real animal, drawn as detailed pixel art: a bush of short stubby branches
// forking again and again, the whole surface covered with wart-like bumps (verrucae, 2 to 4 mm)
// that make the outline knobbly, small round corallites dotting it as darker points, blunt
// branch tips paler than the rest. One art pixel is 1.5 mm.
//
// This module makes the shape and a factor on the colour per pixel; it never sets a colour (the
// colour is the simulated one of the cells, coralscene.js). It is worked out when the colony's
// cells change, never per frame. Steps:
// - The outline is the cells' rounded body (body.js), with a short blunt branchlet at each
//   growing tip (the shapes carry the tips with their way: 0 up, 1 up and left, 2 up and right),
//   so a fork shows as two ends, and any feet the caller asks for (capsules that bridge the gap
//   to the rock or the bed it stands on).
// - Each branch is shaded as a cylinder: the height is worked out from the distance to the
//   outline and the branch's own half width there, so a thin branch is as round as a thick one.
// - Verrucae sit on a seeded, even but irregular pattern (a jittered grid, VERRUCA_PX apart),
//   each a bump of 2 to 3 pixels across, lit from above (a lighter top and lit side, a darker
//   side and shadow away from the light) and, at the outline, pushing the outline out.
// - Corallites are darker points in the gaps below and beside the verrucae, about three pixels
//   apart.
//   They are also the places of the polyps (`sites`), each with the way out of the surface.
// - The tissue within about TIP_PALE_PX of a growing tip's end is paler.
// - The factor (shade × bumps × corallites × a fine grain, then the paler tips) is scaled to
//   average 1 over the body, so the colony keeps its simulated brightness.

import { bodyOf } from "./body.js";

// Picture constants (assumptions drawn from photographs of P. damicornis at 1.5 mm a pixel).
// A tip's branchlet reaches this many cells beyond the tip cell's centre, this many cells thick
// (its radius).
const TIP_REACH = 2.1;
const TIP_RADIUS = 0.9;
// Tips closer than SPLAY_CELLS turn their ways apart by SPLAY (over the square of their
// distance in cells).
const SPLAY_CELLS = 3;
const SPLAY = 1.2;
// Verrucae: spacing of their grid, their radius from and to (pixels; on the outline they push
// it out by up to that), and how far outside the outline a centre may lie.
const VERRUCA_PX = 3;
const VERRUCA_R_FROM = 0.95;
const VERRUCA_R_TO = 1.3;
const VERRUCA_OUT_PX = 0.6;
// A verruca's pixels: its top, its side toward the light, its sides away and its shadow.
const VERRUCA_TOP = 1.18;
const VERRUCA_LIT = 1.32;
const VERRUCA_SHADOW = 0.68;
// Corallites: the share of the gaps beside the verrucae left without one, the factor on a
// corallite's pixel.
const CORALLITE_SKIP = 0.1;
const CORALLITE_DARK = 0.58;
// Paler tips: `pale` is 1 at a tip's end, fading out between TIP_FULL_PX and TIP_PALE_PX from
// it (the caller takes the tissue's colour toward grey by it); TIP_PALE is the share added to
// the brightness there.
const TIP_PALE = 0.7;
const TIP_FULL_PX = 2.5;
const TIP_PALE_PX = 5;
// The light (x right, y down, z toward the viewer), the share of shade not depending on it, and
// the fine grain.
const LIGHT = (() => {
  const l = [-0.25, -0.75, 0.6];
  const n = Math.hypot(...l);
  return l.map((v) => v / n);
})();
const AMBIENT = 0.22;
const GRAIN = 0.03;
// Distances are searched this far (pixels).
const REACH = 9;

export const TIP_WAY = [[0, -1], [-Math.SQRT1_2, -Math.SQRT1_2], [Math.SQRT1_2, -Math.SQRT1_2]];

function hash(i, j, seed, salt) {
  let h = (Math.imul(i, 374761393) + Math.imul(j, 668265263) + Math.imul(seed, 2246822519) + Math.imul(salt, 3266489917)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h = Math.imul(h ^ (h >>> 16), 2246822519);
  return ((h ^ (h >>> 13)) >>> 0) / 4294967296;
}

const smooth = (a, b, v) => {
  const t = Math.min(1, Math.max(0, (v - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

// Pixels of a capsule from (x0, y0) to (x1, y1) of radius r into `inside` (w × h).
function capsule(inside, w, h, x0, y0, x1, y1, r) {
  const dx = x1 - x0, dy = y1 - y0, len2 = dx * dx + dy * dy;
  const lo = (v) => Math.max(0, Math.floor(v - r - 1));
  for (let y = lo(Math.min(y0, y1)); y < Math.min(h, Math.ceil(Math.max(y0, y1) + r + 1)); y++) {
    for (let x = lo(Math.min(x0, x1)); x < Math.min(w, Math.ceil(Math.max(x0, x1) + r + 1)); x++) {
      const px = x + 0.5 - x0, py = y + 0.5 - y0;
      const t = len2 > 0 ? Math.min(1, Math.max(0, (px * dx + py * dy) / len2)) : 0;
      if ((px - t * dx) ** 2 + (py - t * dy) ** 2 <= r * r) inside[y * w + x] = 1;
    }
  }
}

// For each pixel, the distance (pixels, capped at REACH) to the nearest pixel where `mask` is
// `other` (0: to the outside, for pixels inside; 1: to the inside, for pixels outside).
function distanceTo(mask, w, h, other) {
  const out = new Float32Array(w * h).fill(REACH);
  const offsets = [];
  for (let j = -REACH; j <= REACH; j++) for (let i = -REACH; i <= REACH; i++) {
    const d = Math.hypot(i, j);
    if (d <= REACH && d > 0) offsets.push([i, j, d]);
  }
  offsets.sort((a, b) => a[2] - b[2]);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const o = y * w + x;
    if (mask[o] === other) { out[o] = 0; continue; }
    for (const [i, j, d] of offsets) {
      const xx = x + i, yy = y + j;
      const m = xx < 0 || yy < 0 || xx >= w || yy >= h ? 0 : mask[yy * w + xx];
      if (m === other) { out[o] = d; break; }
    }
  }
  return out;
}

// The stony body. `mask` is cw × ch cells; `tips` [{x, y, dir}] in the mask's cells; `feet`
// [{x0, y0, x1, y1, r}] in output pixels. Options: `seed`, `living` (false: bare skeleton, no
// paler tips), `strength` (0: a flat factor of 1, 1: the full structure).
// Returns { w, h, inside, height, factor, pale, tipEnds: [[x, y]], sites: [{x, y, nx, ny, edge}] }.
export function stonyBody(mask, cw, ch, pxPerCell, { tips = [], feet = [], seed = 0, living = true, strength = 1 } = {}) {
  const base = bodyOf(mask, cw, ch, pxPerCell, { below: 0, seed, rough: 0.06 });
  const { w, h } = base;
  const inside = Uint8Array.from(base.inside);
  const tipEnds = [];
  for (const t of tips) {
    // its way, turned away from growing tips close by, so a fork shows as two ends
    let [dx, dy] = TIP_WAY[t.dir] || TIP_WAY[0];
    for (const o of tips) {
      const ox = t.x - o.x, oy = t.y - o.y, d2 = ox * ox + oy * oy;
      if (o === t || d2 === 0 || d2 > SPLAY_CELLS * SPLAY_CELLS) continue;
      dx += (SPLAY * ox) / d2;
      dy += (SPLAY * oy) / d2;
    }
    const dl = Math.hypot(dx, dy) || 1;
    dx /= dl;
    dy /= dl;
    const cx = (t.x + 0.5) * pxPerCell, cy = (t.y + 0.5) * pxPerCell;
    const ex = cx + dx * TIP_REACH * pxPerCell, ey = cy + dy * TIP_REACH * pxPerCell;
    capsule(inside, w, h, cx, cy, ex, ey, TIP_RADIUS * pxPerCell);
    tipEnds.push([ex, ey]);
  }
  for (const f of feet) capsule(inside, w, h, f.x0, f.y0, f.x1, f.y1, f.r);
  // verrucae on the outline push it out
  const out0 = distanceTo(inside, w, h, 1);
  const bumps = [];
  const gw = Math.ceil(w / VERRUCA_PX) + 1, gh = Math.ceil(h / VERRUCA_PX) + 1;
  for (let gy = -1; gy < gh; gy++) for (let gx = -1; gx < gw; gx++) {
    const odd = gy & 1 ? 0.5 : 0;
    const x = (gx + 0.5 + odd + 0.8 * (hash(gx, gy, seed, 1) - 0.5)) * VERRUCA_PX;
    const y = (gy + 0.5 + 0.8 * (hash(gx, gy, seed, 2) - 0.5)) * VERRUCA_PX;
    const xi = Math.floor(x), yi = Math.floor(y);
    if (xi < 0 || yi < 0 || xi >= w || yi >= h) continue;
    if (!inside[yi * w + xi] && out0[yi * w + xi] > VERRUCA_OUT_PX + 0.5) continue;
    bumps.push([x, y, VERRUCA_R_FROM + (VERRUCA_R_TO - VERRUCA_R_FROM) * hash(gx, gy, seed, 3)]);
  }
  for (const [bx, by, r] of bumps) {
    if (out0[Math.floor(by) * w + Math.floor(bx)] > 1.5) continue;
    for (let y = Math.max(0, Math.floor(by - r)); y <= Math.min(h - 1, Math.ceil(by + r)); y++) {
      for (let x = Math.max(0, Math.floor(bx - r)); x <= Math.min(w - 1, Math.ceil(bx + r)); x++) {
        const o = y * w + x;
        if (!inside[o] && out0[o] <= 1.5 && (x + 0.5 - bx) ** 2 + (y + 0.5 - by) ** 2 <= r * r) inside[o] = 1;
      }
    }
  }
  // the height: a cylinder across each branch, then the bumps on it
  const dist = distanceTo(inside, w, h, 0);
  const half = new Float32Array(w * h);
  const R = 4;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const o = y * w + x;
    if (!inside[o]) continue;
    let m = 0;
    for (let j = -R; j <= R; j++) for (let i = -R; i <= R; i++) {
      const xx = x + i, yy = y + j;
      if (xx < 0 || yy < 0 || xx >= w || yy >= h || i * i + j * j > R * R) continue;
      if (dist[yy * w + xx] > m) m = dist[yy * w + xx];
    }
    half[o] = Math.max(1, m);
  }
  const height = new Float32Array(w * h);
  for (let o = 0; o < w * h; o++) {
    if (!inside[o]) continue;
    const r = half[o], d = Math.min(dist[o] - 0.3, r);
    height[o] = Math.sqrt(Math.max(0, d * (2 * r - d)));
  }
  // smoothed, so the light runs evenly round each branch
  const raw = Float32Array.from(height);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const o = y * w + x;
    if (!inside[o]) continue;
    let sum = 0, n = 0;
    for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) {
      const xx = x + i, yy = y + j;
      if (xx < 0 || yy < 0 || xx >= w || yy >= h) continue;
      sum += raw[yy * w + xx];
      n++;
    }
    height[o] = sum / n;
  }
  // the shade from the slope of the height
  const at = (x, y) => (x < 0 || y < 0 || x >= w || y >= h ? 0 : height[y * w + x]);
  const factor = new Float32Array(w * h);
  const pale = new Float32Array(w * h);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const o = y * w + x;
    if (!inside[o]) continue;
    const gx = (at(x + 1, y) - at(x - 1, y)) / 2, gy = (at(x, y + 1) - at(x, y - 1)) / 2;
    const n = Math.hypot(gx, gy, 1);
    const lit = (-gx * LIGHT[0] - gy * LIGHT[1] + LIGHT[2]) / n;
    let f = AMBIENT + (1 - AMBIENT) * Math.max(0, lit);
    f *= 1 + GRAIN * 2 * (hash(x, y, seed, 7) - 0.5);
    if (living) {
      let p = 0;
      for (const [ex, ey] of tipEnds) p = Math.max(p, 1 - smooth(TIP_FULL_PX, TIP_PALE_PX, Math.hypot(x + 0.5 - ex, y + 0.5 - ey)));
      pale[o] = p;
    }
    factor[o] = f;
  }
  // each verruca lit from above: its top and the side toward the light lighter, the side away
  // darker; a corallite in the gap below and beside it
  const marked = new Float32Array(w * h).fill(1);
  const mark = (x, y, k) => {
    if (x < 0 || y < 0 || x >= w || y >= h || !inside[y * w + x]) return;
    factor[y * w + x] *= k;
    marked[y * w + x] *= k;
  };
  const sites = [];
  for (const [bx, by] of bumps) {
    const x = Math.floor(bx), y = Math.floor(by);
    mark(x - 1, y - 1, VERRUCA_LIT);
    mark(x, y - 1, VERRUCA_TOP);
    mark(x - 1, y, VERRUCA_TOP);
    mark(x, y, VERRUCA_SHADOW);
  }
  // corallites, the polyps' places: in the gap below and beside each verruca, where no verruca
  // lies and none darkens a pixel beside it
  const unmarked = (x, y) => x >= 0 && y >= 0 && x < w && y < h && marked[y * w + x] >= 1;
  for (const [bx, by] of bumps) {
    const x = Math.floor(bx) + 1, y = Math.floor(by) + 1;
    if (x < 0 || y < 0 || x >= w || y >= h) continue;
    const o = y * w + x;
    if (!inside[o] || !unmarked(x, y) || hash(x, y, seed, 13) < CORALLITE_SKIP) continue;
    if (!unmarked(x + 1, y) || !unmarked(x, y + 1)) continue;
    factor[o] *= CORALLITE_DARK;
    // the way out of the surface: down the distance to the outline
    const dAt = (xx, yy) => (xx < 0 || yy < 0 || xx >= w || yy >= h ? 0 : dist[yy * w + xx]);
    let nx = dAt(x - 1, y) - dAt(x + 1, y), ny = dAt(x, y - 1) - dAt(x, y + 1);
    const nl = Math.hypot(nx, ny);
    if (nl > 0) { nx /= nl; ny /= nl; } else { nx = 0; ny = -1; }
    sites.push({ x, y, nx, ny, edge: dist[o] <= 1.6 });
  }
  // scaled to average 1, then toward 1 by the strength; the paler tips are the tissue's own and
  // stay at any strength, and the whole is scaled to average 1 again
  const mean1 = (f) => {
    let sum = 0, n = 0;
    for (let o = 0; o < w * h; o++) if (inside[o]) { sum += f[o]; n++; }
    return n > 0 && sum > 0 ? n / sum : 1;
  };
  const k = mean1(factor);
  for (let o = 0; o < w * h; o++) if (inside[o]) factor[o] = (1 + strength * (factor[o] * k - 1)) * (1 + TIP_PALE * pale[o]);
  const k2 = mean1(factor);
  for (let o = 0; o < w * h; o++) if (inside[o]) factor[o] *= k2;
  return { w, h, inside, height, factor, pale, tipEnds, sites };
}
