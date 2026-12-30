// The look of a branching stony coral (Pocillopora damicornis) at the art grain (pure: no DOM).
//
// The measure is the real animal, drawn as pixel art: a bush of short stubby branches crowded
// together, each a blunt finger with a paler end, dark gaps between them, the surface dotted
// with corallites and warts (verrucae), the outline knobbly. One art pixel is 1.5 mm.
//
// This module makes the shape and a factor on the colour per pixel; it never sets a colour (the
// colour is the simulated one of the cells, coralscene.js). It is worked out when the colony's
// cells change, never per frame. Steps:
// - The silhouette is the cells' rounded body (body.js), with a short blunt branch at each
//   growing tip (the shapes carry the tips with their way: 0 up, 1 up and left, 2 up and right),
//   so a fork shows as two ends, and any feet the caller asks for (capsules that bridge the gap
//   to the rock or the bed it stands on).
// - The simulation keeps one slice of the colony, a filled shape; the animal fills its depth
//   with branches, those in front hiding those behind. So the silhouette is covered with
//   branches pointing the way the colony grows (away from its root along its cells), one every
//   HEAD_PX or so. They are laid from the far ends back to the root: each one's end shows, and
//   its foot is hidden by the ends below it, the way the branches of the animal overlap. The growing tips lie
//   over them all.
// - Each branch is shaded as a cylinder with a round end, lit from above, darker where it
//   falls away beside or behind another; what shows between branches lies in their shade.
// - Verrucae are lighter points and corallites darker ones, on an irregular pattern. The
//   corallites are also the places of the polyps (`sites`), each with the way out of the surface.
// - The tissue at the branches' ends is paler, most at the growing tips.
// - The factor is scaled to average 1 over the body, so the colony keeps its simulated
//   brightness.

import { bodyOf } from "./body.js";

// Picture constants (assumptions drawn from photographs of P. damicornis at 1.5 mm a pixel).
// A tip's branch reaches this many cells beyond the tip cell's centre, this many cells thick
// (its radius).
const TIP_REACH = 2.1;
const TIP_RADIUS = 0.9;
// Tips closer than SPLAY_CELLS turn their ways apart by SPLAY (over the square of their
// distance in cells).
const SPLAY_CELLS = 3;
const SPLAY = 1.2;
// The branches (pixels): the spacing of their ends, how far a place may stray from the even
// pattern (a share of the spacing), their length, radius (from and to) and the least radius on a
// thin part, how far from its silhouette's edge an end lies at least, and how much their ways
// differ (radians).
const HEAD_PX = 5;
const HEAD_JITTER = 0.55;
const BRANCH_PX = 7;
const BRANCH_R_FROM = 1.9;
const BRANCH_R_TO = 2.7;
const BRANCH_R_THIN = 1.2;
const HEAD_IN_PX = 1;
const BRANCH_SPLAY = 0.9;
// No other end lies closer than this to a growing tip's, so the tips stand free.
const TIP_CLEAR_PX = 3.5;
// How much of a growing tip's branch (pixels) lies over the others: it is laid last.
const TIP_PX = 5;
// The shade between the branches, at a branch's edge over another one, and at the foot of a
// branch against its end.
const GAP_SHADE = 0.34;
const EDGE_SHADE = 0.55;
const FOOT_SHADE = 0.62;
// Corallites and verrucae: the spacing of their pattern (pixels), and the factors on them.
const DOT_PX = 3;
const CORALLITE_DARK = 0.66;
const VERRUCA_LIT = 1.16;
// Paler ends: `pale` (0 to 1; the caller takes the tissue's colour toward grey by it) fades out
// between PALE_FULL_PX and PALE_PX from a branch's end; HEAD_PALE of it at an ordinary branch,
// all of it at a growing tip. TIP_PALE is the share added to the brightness there.
const TIP_PALE = 0.7;
const HEAD_PALE = 0.3;
const PALE_FULL_PX = 2.5;
const PALE_PX = 5.5;
// The light (x right, y down, z toward the viewer), the share of shade not depending on it, and
// the fine grain.
const LIGHT = (() => {
  const l = [-0.35, -0.75, 0.55];
  const n = Math.hypot(...l);
  return l.map((v) => v / n);
})();
const AMBIENT = 0.3;
const GRAIN = 0.03;
// Distances are searched this far (pixels).
const REACH = 9;

export const TIP_WAY = [[0, -1], [-Math.SQRT1_2, -Math.SQRT1_2], [Math.SQRT1_2, -Math.SQRT1_2]];

export function hash(i, j, seed, salt) {
  let h = (Math.imul(i, 374761393) + Math.imul(j, 668265263) + Math.imul(seed, 2246822519) + Math.imul(salt, 3266489917)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h = Math.imul(h ^ (h >>> 16), 2246822519);
  return ((h ^ (h >>> 13)) >>> 0) / 4294967296;
}

export const lambert = (nx, ny, nz) => AMBIENT + (1 - AMBIENT) * Math.max(0, nx * LIGHT[0] + ny * LIGHT[1] + nz * LIGHT[2]);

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

// The way the colony grows at each cell: along its cells, away from the root (the solid cell
// nearest `root`, in cells). Returns { far: the way's length from the root per cell, wayAt(x, y):
// a unit vector at a place in cells }.
function growthOf(mask, cw, ch, root) {
  const far = new Float32Array(cw * ch).fill(Infinity);
  let start = -1, bestD = Infinity;
  for (let o = 0; o < cw * ch; o++) {
    if (!mask[o]) continue;
    const d = (o % cw - root[0]) ** 2 + (Math.floor(o / cw) - root[1]) ** 2;
    if (d < bestD) { bestD = d; start = o; }
  }
  if (start >= 0) {
    far[start] = 0;
    let edge = [start];
    while (edge.length) {
      const next = [];
      for (const o of edge) for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) {
        const x = o % cw + i, y = Math.floor(o / cw) + j, q = y * cw + x;
        if (x < 0 || y < 0 || x >= cw || y >= ch || !mask[q]) continue;
        const d = far[o] + Math.hypot(i, j);
        if (d < far[q] - 1e-6) { far[q] = d; next.push(q); }
      }
      edge = next;
    }
  }
  const wayAt = (u, v) => {
    let gx = 0, gy = 0;
    const ci = Math.floor(u), cj = Math.floor(v);
    const here = ci >= 0 && cj >= 0 && ci < cw && cj < ch && mask[cj * cw + ci] ? far[cj * cw + ci] : null;
    for (let j = cj - 3; j <= cj + 3; j++) for (let i = ci - 3; i <= ci + 3; i++) {
      if (i < 0 || j < 0 || i >= cw || j >= ch || !Number.isFinite(far[j * cw + i])) continue;
      const w = far[j * cw + i] - (here ?? 0), l = Math.hypot(i - ci, j - cj) || 1;
      gx += (w * (i - ci)) / l;
      gy += (w * (j - cj)) / l;
    }
    const l = Math.hypot(gx, gy);
    return l > 1e-3 && here !== null ? [gx / l, gy / l] : [0, -1];
  };
  return { far, wayAt };
}

// Corallites on a finished surface: dark points on an irregular pattern, a lighter verruca up
// and to the left of each. Writes into `factor`; returns the polyps' places. `dist` is each
// pixel's distance to the outside; `free(o)` says whether a pixel may carry one.
export function corallites(look, dist, seed, free = () => true, spacing = DOT_PX) {
  const { w, h, inside, factor } = look;
  const sites = [];
  const dAt = (x, y) => (x < 0 || y < 0 || x >= w || y >= h ? 0 : dist[y * w + x]);
  for (let gy = 0; gy * spacing < h; gy++) for (let gx = 0; gx * spacing < w; gx++) {
    const x = Math.floor((gx + (gy & 1 ? 0.5 : 0) + 0.7 * hash(gx, gy, seed, 1)) * spacing);
    const y = Math.floor((gy + 0.7 * hash(gx, gy, seed, 2)) * spacing);
    if (x < 0 || y < 0 || x >= w || y >= h) continue;
    const o = y * w + x;
    if (!inside[o] || !free(o)) continue;
    factor[o] *= CORALLITE_DARK;
    if (x > 0 && y > 0 && inside[o - w - 1]) factor[o - w - 1] *= VERRUCA_LIT;
    // the way out of the surface: down the distance to the outline
    let nx = dAt(x - 1, y) - dAt(x + 1, y), ny = dAt(x, y - 1) - dAt(x, y + 1);
    const nl = Math.hypot(nx, ny);
    if (nl > 0) { nx /= nl; ny /= nl; } else { nx = 0; ny = -1; }
    sites.push({ x, y, nx, ny, edge: dist[o] <= 1.6 });
  }
  return sites;
}

// Scales `factor` to average 1 over the body, takes it toward 1 by the strength, adds the paler
// ends (the tissue's own: they stay at any strength), and scales it to average 1 again.
export function levelled(look, strength) {
  const { inside, factor, pale } = look;
  const scale = () => {
    let sum = 0, n = 0;
    for (let o = 0; o < inside.length; o++) if (inside[o]) { sum += factor[o]; n++; }
    return n > 0 && sum > 0 ? n / sum : 1;
  };
  const k = scale();
  for (let o = 0; o < inside.length; o++) if (inside[o]) factor[o] = (1 + strength * (factor[o] * k - 1)) * (1 + TIP_PALE * pale[o]);
  const k2 = scale();
  for (let o = 0; o < inside.length; o++) if (inside[o]) factor[o] *= k2;
}

// The stony body. `mask` is cw × ch cells; `tips` [{x, y, dir}] in the mask's cells; `feet`
// [{x0, y0, x1, y1, r}] in output pixels. Options: `seed`, `root` ([x, y] in cells: where the
// colony started; else the middle of its lowest cells), `living` (false: bare skeleton, no
// paler ends), `strength` (0: a flat factor of 1, 1: the full structure).
// Returns { w, h, inside, factor, pale, tipEnds: [[x, y]], sites: [{x, y, nx, ny, edge}] }.
export function stonyBody(mask, cw, ch, pxPerCell, { tips = [], feet = [], seed = 0, root = null, living = true, strength = 1 } = {}) {
  const base = bodyOf(mask, cw, ch, pxPerCell, { below: 0, seed, rough: 0.06 });
  const { w, h } = base;
  const inside = Uint8Array.from(base.inside);
  const tipEnds = [], branches = [];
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
    const ex = cx + dx * TIP_REACH * pxPerCell, ey = cy + dy * TIP_REACH * pxPerCell, r = TIP_RADIUS * pxPerCell;
    capsule(inside, w, h, cx, cy, ex, ey, r);
    tipEnds.push([ex, ey]);
    branches.push({ x: ex, y: ey, dx, dy, r: r + 0.3, length: TIP_PX, far: -1, pale: 1 });
  }
  for (const f of feet) capsule(inside, w, h, f.x0, f.y0, f.x1, f.y1, f.r);
  const silhouette = distanceTo(inside, w, h, 0);
  // the branches over the silhouette
  let rootAt = root;
  if (!rootAt) {
    let low = -1, sum = 0, n = 0;
    for (let y = ch - 1; y >= 0 && low < 0; y--) for (let x = 0; x < cw; x++) if (mask[y * cw + x]) { low = y; sum += x; n++; }
    rootAt = [n ? sum / n : 0, low];
  }
  const { far, wayAt } = growthOf(mask, cw, ch, rootAt);
  const farAt = (x, y) => {
    const i = Math.min(cw - 1, Math.floor(x / pxPerCell)), j = Math.min(ch - 1, Math.floor(y / pxPerCell));
    return Number.isFinite(far[j * cw + i]) ? far[j * cw + i] : 0;
  };
  for (let gy = 0; gy * HEAD_PX * 0.87 < h; gy++) for (let gx = -1; gx * HEAD_PX < w; gx++) {
    const x = (gx + (gy & 1 ? 0.5 : 0) + 0.5 + HEAD_JITTER * (hash(gx, gy, seed, 4) - 0.5)) * HEAD_PX;
    const y = (gy + 0.5 + HEAD_JITTER * (hash(gx, gy, seed, 5) - 0.5)) * HEAD_PX * 0.87;
    const xi = Math.floor(x), yi = Math.floor(y);
    if (xi < 0 || yi < 0 || xi >= w || yi >= h || silhouette[yi * w + xi] <= HEAD_IN_PX) continue;
    if (tipEnds.some(([ex, ey]) => Math.hypot(ex - x, ey - y) < TIP_CLEAR_PX)) continue;
    // how thick the colony is here: no branch is thicker than the part it stands on
    let thick = 0;
    for (let j = -3; j <= 3; j++) for (let i = -3; i <= 3; i++) {
      const xx = xi + i, yy = yi + j;
      if (xx >= 0 && yy >= 0 && xx < w && yy < h) thick = Math.max(thick, silhouette[yy * w + xx]);
    }
    const [ax, ay] = wayAt(x / pxPerCell, y / pxPerCell);
    const a = Math.atan2(ay, ax) + BRANCH_SPLAY * (hash(gx, gy, seed, 6) - 0.5);
    const r = Math.max(BRANCH_R_THIN, Math.min(thick + 0.2, BRANCH_R_FROM + (BRANCH_R_TO - BRANCH_R_FROM) * hash(gx, gy, seed, 7)));
    branches.push({ x, y, dx: Math.cos(a), dy: Math.sin(a), r, length: BRANCH_PX, far: farAt(x, y), pale: HEAD_PALE });
  }
  // from the far ends back to the root, so every end shows; the growing tips last
  branches.sort((a, b) => b.far - a.far || a.y - b.y || a.x - b.x);
  const factor = new Float32Array(w * h), pale = new Float32Array(w * h), owner = new Int32Array(w * h).fill(-1);
  for (let o = 0; o < w * h; o++) if (inside[o]) factor[o] = GAP_SHADE;
  // (a branch reaches past the silhouette by at most its knob, and never where only its foot would)
  branches.forEach((b, k) => {
    const lo = Math.ceil(b.length + b.r + 1);
    for (let y = Math.max(0, Math.floor(b.y) - lo); y <= Math.min(h - 1, Math.floor(b.y) + lo); y++) {
      for (let x = Math.max(0, Math.floor(b.x) - lo); x <= Math.min(w - 1, Math.floor(b.x) + lo); x++) {
        const px = x + 0.5 - b.x, py = y + 0.5 - b.y;
        // along the branch from its end (negative: beyond it) and across it
        const back = -(px * b.dx + py * b.dy), over = px * -b.dy + py * b.dx;
        if (back > b.length) continue;
        const r = b.r * (1 - 0.2 * Math.max(0, back) / b.length);
        const cap = Math.min(0, back);
        const q2 = (over * over + cap * cap) / (r * r);
        if (q2 > 1) continue;
        const o = y * w + x;
        if (!inside[o] && back > 0.8 * b.r) continue;
        const sx = (-b.dy * over - b.dx * cap) / r, sy = (b.dx * over - b.dy * cap) / r;
        let f = lambert(sx, sy, Math.sqrt(1 - q2));
        f *= 1 - (1 - FOOT_SHADE) * smooth(1.5, b.length, back);
        factor[o] = f;
        inside[o] = 1;
        owner[o] = k;
        pale[o] = living ? b.pale * (1 - smooth(PALE_FULL_PX, PALE_PX, Math.hypot(px, py))) : 0;
      }
    }
  });
  // where one branch falls away beside another's: the hinder one's pixel at the seam is dark
  const seam = [];
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const o = y * w + x;
    if (!inside[o] || owner[o] < 0) continue;
    for (let d = 0; d < 4; d++) {
      const xx = x + (d === 0 ? 1 : d === 1 ? -1 : 0), yy = y + (d === 2 ? 1 : d === 3 ? -1 : 0);
      if (xx < 0 || yy < 0 || xx >= w || yy >= h || !(owner[yy * w + xx] > owner[o])) continue;
      seam.push(o);
      break;
    }
  }
  const dark = new Uint8Array(w * h);
  for (const o of seam) { factor[o] *= EDGE_SHADE; pale[o] *= 0.5; dark[o] = 1; }
  for (let o = 0; o < w * h; o++) if (inside[o]) factor[o] *= 1 + GRAIN * 2 * (hash(o % w, Math.floor(o / w), seed, 8) - 0.5);
  const look = { w, h, inside, factor, pale, tipEnds, sites: [] };
  const dist = distanceTo(inside, w, h, 0);
  look.sites = corallites(look, dist, seed, (o) => !dark[o] && owner[o] >= 0);
  levelled(look, strength);
  return look;
}
