// A body drawn from a mask of cells (pure: no DOM, no imports).
//
// The simulation keeps its cells (6 mm for rock and sand, 3 mm for stony coral); the view draws
// from them a rounded outline and a shaded surface at the art grain (1.5 mm). This module makes
// the shape only: it never sets a colour. The shade it gives averages 1 over a body, so a body
// drawn as "the simulated colour of its cell times the shade" keeps the simulation's brightness
// and colour.
//
// Coordinates. The mask is `cw` x `ch` cells, row by row (cell (i, j) at j * cw + i, j growing
// downward). The output is `w` x `h` pixels, w = round(cw × pxPerCell), h = round(ch × pxPerCell),
// row by row in the same way. Pixel (x, y) has its centre at cell coordinates
// u = (x + ½) × cw / w, v = (y + ½) × ch / h; cell (i, j) covers [i, i + 1] × [j, j + 1].
//
// Outside the grid the sides and the top count as empty and the bottom as `below` (1: solid,
// for rock sunk into the sand; 0: empty).
//
// The outline. A pixel is inside when the mask, box-blurred over `edge` cells around and
// sampled bilinearly, plus a seeded jitter of ±rough/2, is above ½. Two rules keep this within
// half a cell of the cells: a pixel more than half a cell from every solid cell is never
// inside, and a pixel at least a quarter of a cell inside the solid cells is always inside. The
// second (a quarter of a cell, or less at fewer than two pixels per cell) keeps one-cell bridges and branches, which a blur alone would remove, and keeps a hole
// of two cells or more open (its middle is more than half a cell from the solid cells).
//
// The height (0 at the outline side, about 1 in the middle of thick parts) comes from the mask
// blurred twice over `bulge` cells, plus seeded value noise of a size set by `rough`. The
// normal is from its slope, with a height of 1 standing for RELIEF cells toward the viewer.

// How far toward the viewer a height of 1 stands, in cells. Assumption: the relief of the
// mock-up the owner accepted (docs/art/ui/mockups-2026-12-06/corals-grown-v2.html, about 8 to
// 10 there for rock and for coral).
const RELIEF = 9;
// The light the shade is worked out for: from above and a little from the front (x right,
// y down, z toward the viewer).
const LIGHT = [0, -0.8, 0.6];
// The share of the shade that does not depend on the way a surface faces.
const AMBIENT = 0.2;
// A pixel at least this far (in cells) inside the solid cells is always inside; less when the
// pixels are so far apart that no pixel centre of a one-cell line would be that deep.
const CORE = 0.25;

// A pseudo-random number in [0, 1) for the integer point (i, j), from `seed` and `salt`.
function hash(i, j, seed, salt) {
  let h = (Math.imul(i, 374761393) + Math.imul(j, 668265263) + Math.imul(seed, 2246822519) + Math.imul(salt, 3266489917)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h = Math.imul(h ^ (h >>> 16), 2246822519);
  return ((h ^ (h >>> 13)) >>> 0) / 4294967296;
}

// Smooth value noise in [0, 1) at the point (x, y), with lattice spacing 1.
function noise(x, y, seed, salt) {
  const i = Math.floor(x), j = Math.floor(y), fx = x - i, fy = y - j;
  const sx = fx * fx * (3 - 2 * fx), sy = fy * fy * (3 - 2 * fy);
  const a = hash(i, j, seed, salt), b = hash(i + 1, j, seed, salt);
  const c = hash(i, j + 1, seed, salt), d = hash(i + 1, j + 1, seed, salt);
  return (a * (1 - sx) + b * sx) * (1 - sy) + (c * (1 - sx) + d * sx) * sy;
}

// The output size for `n` cells at `pxPerCell` pixels per cell.
const pixels = (n, pxPerCell) => Math.max(0, Math.round(n * pxPerCell));

// A box blur of radius `r` of the `pw` x `ph` field `src`, beyond whose border the border
// values continue.
function boxBlur(src, pw, ph, r) {
  if (r <= 0) return Float32Array.from(src);
  const tmp = new Float32Array(pw * ph), out = new Float32Array(pw * ph), n = 2 * r + 1;
  const cx = (i) => (i < 0 ? 0 : i >= pw ? pw - 1 : i), cy = (j) => (j < 0 ? 0 : j >= ph ? ph - 1 : j);
  for (let j = 0; j < ph; j++) for (let i = 0; i < pw; i++) {
    let s = 0;
    for (let a = -r; a <= r; a++) s += src[j * pw + cx(i + a)];
    tmp[j * pw + i] = s / n;
  }
  for (let j = 0; j < ph; j++) for (let i = 0; i < pw; i++) {
    let s = 0;
    for (let b = -r; b <= r; b++) s += tmp[cy(j + b) * pw + i];
    out[j * pw + i] = s / n;
  }
  return out;
}

// mask: Uint8Array cw × ch (1 = solid). pxPerCell: output pixels per cell (may be fractional).
// edge: the blur radius of the outline, in cells. bulge: the blur radius of the height, in cells.
// rough: the size of the seeded jitter of the outline and of the noise on the height (0: none).
// seed: an integer. below: what counts beneath the grid's bottom (1 solid, 0 empty).
// Returns { w, h, inside: Uint8Array (1 = in the body), height: Float32Array (0 outside),
// nx, ny, nz: Float32Array (the unit surface normal, x right, y down, z toward the viewer; 0, 0, 1
// outside), relief: Float32Array (the seeded noise's part of the height alone) }, each w × h,
// row by row, and zx, zy: the factors that turn a difference of height between a pixel's two
// neighbours into the slope.
export function bodyOf(mask, cw, ch, pxPerCell, { edge = 1, bulge = 3, rough = 0.1, seed = 0, below = 1 } = {}) {
  const w = pixels(cw, pxPerCell), h = pixels(ch, pxPerCell), size = w * h;
  const inside = new Uint8Array(size), height = new Float32Array(size);
  const nx = new Float32Array(size), ny = new Float32Array(size), nz = new Float32Array(size).fill(1);
  const relief = new Float32Array(size);
  const body = { w, h, inside, height, nx, ny, nz, relief, zx: 0, zy: 0 };
  if (size === 0) return body;
  const sx = cw / w, sy = ch / h;
  // The pixel centre nearest the middle of a one-cell line is at most half a pixel from it.
  const core = Math.max(0, Math.min(CORE, 0.5 - Math.max(sx, sy) / 2)) - 1e-9;
  const cellAt = (i, j) => (i < 0 || i >= cw || j < 0 ? 0 : j >= ch ? (below ? 1 : 0) : mask[j * cw + i] ? 1 : 0);

  // The mask with a margin wide enough for both blurs, then the two fields.
  const pad = Math.max(edge, 2 * bulge) + 2, pw = cw + 2 * pad, ph = ch + 2 * pad;
  const src = new Float32Array(pw * ph);
  for (let j = 0; j < ph; j++) for (let i = 0; i < pw; i++) src[j * pw + i] = cellAt(i - pad, j - pad);
  const outline = boxBlur(src, pw, ph, edge);
  const thick = boxBlur(boxBlur(src, pw, ph, bulge), pw, ph, bulge);
  // A field sampled bilinearly between cell centres at cell coordinates (u, v).
  const sample = (f, u, v) => {
    const a = u - 0.5 + pad, b = v - 0.5 + pad;
    let i = Math.floor(a), j = Math.floor(b);
    let fu = a - i, fv = b - j;
    if (i < 0) { i = 0; fu = 0; } else if (i > pw - 2) { i = pw - 2; fu = 1; }
    if (j < 0) { j = 0; fv = 0; } else if (j > ph - 2) { j = ph - 2; fv = 1; }
    const o = j * pw + i;
    return (f[o] * (1 - fu) + f[o + 1] * fu) * (1 - fv) + (f[o + pw] * (1 - fu) + f[o + pw + 1] * fu) * fv;
  };

  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const u = (x + 0.5) * sx, v = (y + 0.5) * sy, ci = Math.floor(u), cj = Math.floor(v);
    // the distances to the nearest solid and the nearest empty cell, up to one cell away
    let toSolid = Infinity, toEmpty = Infinity;
    for (let j = cj - 1; j <= cj + 1; j++) for (let i = ci - 1; i <= ci + 1; i++) {
      const dx = Math.max(i - u, 0, u - i - 1), dy = Math.max(j - v, 0, v - j - 1), d = Math.hypot(dx, dy);
      if (cellAt(i, j)) toSolid = Math.min(toSolid, d); else toEmpty = Math.min(toEmpty, d);
    }
    const isIn = (cellAt(ci, cj) && toEmpty >= core)
      || (toSolid <= 0.5 && sample(outline, u, v) + rough * (noise(x / 5, y / 5, seed, 1) - 0.5) > 0.5);
    if (!isIn) continue;
    const o = y * w + x;
    inside[o] = 1;
    const t = Math.min(1, Math.max(0, (sample(thick, u, v) - 0.2) / 0.65));
    relief[o] = rough * (1.2 * noise(x / 22, y / 22, seed, 2) + 0.4 * noise(x / 7, y / 7, seed, 3) + 0.1 * noise(x / 2, y / 2, seed, 4));
    height[o] = Math.pow(t, 0.75) + relief[o];
  }

  // The normal from the height's slope: a neighbour outside the body counts as height 0 (the
  // surface falls away at the outline), one beyond the picture's border as level.
  const zx = RELIEF / (2 * sx), zy = RELIEF / (2 * sy);
  body.zx = zx;
  body.zy = zy;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const o = y * w + x;
    if (!inside[o]) continue;
    const hc = height[o];
    const l = x > 0 ? height[o - 1] : hc, r = x + 1 < w ? height[o + 1] : hc;
    const t = y > 0 ? height[o - w] : hc, b = y + 1 < h ? height[o + w] : hc;
    const ax = -(r - l) * zx, ay = -(b - t) * zy, n = Math.hypot(ax, ay, 1);
    nx[o] = ax / n; ny[o] = ay / n; nz[o] = 1 / n;
  }
  return body;
}

// The shading factor of each pixel of `body` (from bodyOf) for light from above and a little
// from the front: brighter where the surface faces the light and where it stands out, darker on
// undersides and at the outline. Its mean over the body's pixels is 1; `strength` (0 to 1) takes
// it from flat (0, every pixel 1) to full. Returns a Float32Array w × h, 0 outside the body.
//
// With `detail` (a width in pixels, above 0) the shade holds the fine relief alone, for a body
// whose light already follows the way its faces turn (the rock: its cells' light is that of
// their faces): the surface's normal is taken from the seeded noise's part of the height only
// (`relief`), so bumps and pits show but no part of the body faces the light more than another,
// and the outline falls off evenly all round over `detail` pixels (the share of the body's pixels
// within `detail` around, from ½ at the outline to 1), as a darkening, not a slope.
export function shadeOf(body, { strength = 1, detail = 0 } = {}) {
  const { w, h, inside, height, nx, ny, nz } = body, out = new Float32Array(inside.length);
  const r = Math.round(detail);
  if (r > 0 && out.length > 0) {
    const { relief, zx, zy } = body;
    const near = boxBlur(Float32Array.from(inside), w, h, r);
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      const o = y * w + x;
      if (!inside[o]) continue;
      // beyond the outline the relief continues as at the pixel: no slope from the outline
      const rc = relief[o];
      const at = (q, ok) => (ok && inside[q] ? relief[q] : rc);
      const ax = -(at(o + 1, x + 1 < w) - at(o - 1, x > 0)) * zx, ay = -(at(o + w, y + 1 < h) - at(o - w, y > 0)) * zy;
      const n = Math.hypot(ax, ay, 1);
      const facing = Math.max(0, (ax * LIGHT[0] + ay * LIGHT[1] + LIGHT[2]) / n);
      // the plain surface (normal toward the viewer) has facing LIGHT[2]; the bumps vary around it
      const bump = (AMBIENT + (1 - AMBIENT) * facing) / (AMBIENT + (1 - AMBIENT) * LIGHT[2]);
      const rim = Math.min(1, Math.max(0, 2 * near[o] - 1));
      out[o] = bump * (0.6 + 0.4 * rim);
    }
  } else {
    for (let o = 0; o < inside.length; o++) {
      if (!inside[o]) continue;
      const facing = Math.max(0, nx[o] * LIGHT[0] + ny[o] * LIGHT[1] + nz[o] * LIGHT[2]);
      out[o] = (AMBIENT + (1 - AMBIENT) * facing) * (0.6 + 0.4 * Math.min(1, Math.max(0, height[o])));
    }
  }
  let sum = 0, count = 0;
  for (let o = 0; o < inside.length; o++) if (inside[o]) { sum += out[o]; count++; }
  if (count === 0) return out;
  const mean = sum / count;
  for (let o = 0; o < inside.length; o++) if (inside[o]) out[o] = 1 + strength * (out[o] / mean - 1);
  return out;
}

// The value at output pixel (x, y) of a per-cell quantity of `n` channels (`values`: cw × ch × n,
// cell by cell, row by row, the channels of a cell together), taken bilinearly between cell
// centres from the solid cells of `mask` only, so that light and tint pass smoothly from cell to
// cell without the empty cells' values. The pixels are those of bodyOf with the same cw, ch and
// pxPerCell. Where none of the four nearest cells is solid, the nearest solid cell within two
// cells gives the value; where there is none, zeros. Writes the n channels into `out` and
// returns it.
export function sampleCells(values, n, mask, cw, ch, pxPerCell, x, y, out) {
  const w = pixels(cw, pxPerCell), h = pixels(ch, pxPerCell);
  for (let c = 0; c < n; c++) out[c] = 0;
  if (w === 0 || h === 0) return out;
  const u = (x + 0.5) * (cw / w), v = (y + 0.5) * (ch / h);
  const a = u - 0.5, b = v - 0.5, i0 = Math.floor(a), j0 = Math.floor(b), fu = a - i0, fv = b - j0;
  let total = 0;
  for (let k = 0; k < 4; k++) {
    const i = i0 + (k & 1), j = j0 + (k >> 1);
    if (i < 0 || i >= cw || j < 0 || j >= ch || !mask[j * cw + i]) continue;
    const wt = (k & 1 ? fu : 1 - fu) * (k >> 1 ? fv : 1 - fv);
    if (wt <= 0) continue;
    const o = (j * cw + i) * n;
    for (let c = 0; c < n; c++) out[c] += wt * values[o + c];
    total += wt;
  }
  if (total > 0) {
    for (let c = 0; c < n; c++) out[c] /= total;
    return out;
  }
  let best = -1, bestD = Infinity;
  const ci = Math.floor(u), cj = Math.floor(v);
  for (let j = cj - 2; j <= cj + 2; j++) for (let i = ci - 2; i <= ci + 2; i++) {
    if (i < 0 || i >= cw || j < 0 || j >= ch || !mask[j * cw + i]) continue;
    const d = (i + 0.5 - u) ** 2 + (j + 0.5 - v) ** 2;
    if (d < bestD) { bestD = d; best = j * cw + i; }
  }
  if (best >= 0) for (let c = 0; c < n; c++) out[c] = values[best * n + c];
  return out;
}
