// The look of a plating stony coral (Montipora capricornis) at the art grain (pure: no DOM).
//
// The measure is the real animal: thin plates growing out level from a short stem, one tier over
// another, each a shelf with a wavy margin, its top set with small bumps (papillae) in lines
// that follow the margin, the growing margin paler. One art pixel is 1.5 mm.
//
// The simulation keeps one slice of the colony, a line of cells one thick; the animal's plate
// reaches toward the viewer and away as well. The tank is seen from a little above (the picture
// shows the sand's top), so a plate shows its upper side: here each stretch of the line is
// drawn as a shelf reaching up the picture (away) and down it (toward the viewer), widest in the
// middle and closing to a point of the outline at its margins, as a disc seen from the side. An
// upper tier covers the far part of the one below and shades it. Like stony.js this gives a shape
// and a factor on the simulated colour, never a colour, and `source`: the body pixel whose cells
// give a pixel its light and tissue.

import { corallites, hash, lambert, levelled } from "./stony.js";

// Assumptions, by eye against photographs. How far a plate reaches to either side of its line
// (pixels, at most; it grows with the root of the distance to the margin), and the toward side's
// share of it.
const SHELF_PX = 5.5;
const SHELF_RISE = 1.55;
const TOWARD = 0.8;
// The waves of the margin (pixels, and their length).
const WAVE_PX = 0.9;
const WAVE_LENGTH = 6;
// A stem's half width (pixels).
const STEM_PX = 1.4;
// The factors: the lines of papillae, the plate's thin edge below the margin, the shade a tier
// casts on the one below over SHADOW_PX.
const RIDGE = 0.16;
const RIDGE_PX = 2.6;
const EDGE_DARK = 0.42;
const SHADOW = 0.55;
const SHADOW_PX = 4;

// As stonyBody (stony.js): `mask` cw × ch cells, `feet` in output pixels.
export function plateBody(mask, cw, ch, pxPerCell, { feet = [], seed = 0, living = true, strength = 1 } = {}) {
  const w = Math.round(cw * pxPerCell), h = Math.round(ch * pxPerCell);
  const inside = new Uint8Array(w * h), factor = new Float32Array(w * h), pale = new Float32Array(w * h);
  const source = new Int32Array(w * h), height = new Float32Array(w * h).fill(Infinity), rim = new Uint8Array(w * h);
  const cells = [], at = new Map();
  for (let y = 0; y < ch; y++) for (let x = 0; x < cw; x++) if (mask[y * cw + x]) { at.set(y * cw + x, cells.length); cells.push({ x, y, near: [] }); }
  cells.forEach((c, k) => {
    for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) {
      if (!i && !j) continue;
      const n = at.get((c.y + j) * cw + c.x + i);
      // (a corner only where no cell beside joins the two)
      if (n === undefined || (i && j && (at.has(c.y * cw + c.x + i) || at.has((c.y + j) * cw + c.x)))) continue;
      c.near.push(n);
    }
    c.k = k;
  });
  // how far each cell lies from a margin (the plate's ends), along the cells
  let edge = [];
  for (const c of cells) {
    c.margin = Infinity;
    if (c.near.length <= 1) { c.margin = 0; edge.push(c.k); }
  }
  while (edge.length) {
    const next = [];
    for (const k of edge) for (const n of cells[k].near) if (cells[n].margin === Infinity) { cells[n].margin = cells[k].margin + 1; next.push(n); }
    edge = next;
  }
  for (const c of cells) {
    c.sx = c.x + 0.5; c.sy = c.y + 0.5;
    // a stem goes up and down with nothing to either side
    c.stem = !at.has(c.y * cw + c.x - 1) && !at.has(c.y * cw + c.x + 1) && (at.has((c.y - 1) * cw + c.x) || at.has((c.y + 1) * cw + c.x));
  }
  // the line's steps from cell to cell rounded off
  for (let pass = 0; pass < 3; pass++) {
    const to = cells.map((c) => {
      if (c.near.length < 2) return [c.sx, c.sy];
      let x = 0, y = 0;
      for (const n of c.near) { x += cells[n].sx; y += cells[n].sy; }
      return [(c.sx + x / c.near.length) / 2, (c.sy + y / c.near.length) / 2];
    });
    cells.forEach((c, k) => { [c.sx, c.sy] = to[k]; });
  }
  const reachOf = (c) => (c.stem ? 0 : Math.min(SHELF_PX, 0.6 + SHELF_RISE * Math.sqrt(c.margin * pxPerCell)));
  for (const c of cells) c.reach = reachOf(c);
  for (let pass = 0; pass < 2; pass++) {
    const to = cells.map((c) => (c.near.length ? (2 * c.reach + c.near.reduce((s, n) => s + cells[n].reach, 0)) / (2 + c.near.length) : c.reach));
    cells.forEach((c, k) => { c.reach = to[k]; });
  }
  const put = (x, y, level, f, p, from, isRim) => {
    if (x < 0 || y < 0 || x >= w || y >= h) return;
    const o = y * w + x;
    if (inside[o] && level >= height[o]) return;
    inside[o] = 1; height[o] = level; factor[o] = f; pale[o] = p; source[o] = from; rim[o] = isRim ? 1 : 0;
  };
  const sourceAt = (x, y) => Math.min(h - 1, Math.max(0, Math.floor(y))) * w + Math.min(w - 1, Math.max(0, Math.floor(x)));
  for (const f of feet) {
    const n = Math.ceil(Math.hypot(f.x1 - f.x0, f.y1 - f.y0) * 2) + 1;
    for (let k = 0; k <= n; k++) stem(f.x0 + ((f.x1 - f.x0) * k) / n, f.y0 + ((f.y1 - f.y0) * k) / n, Math.min(f.r, 2));
  }
  function stem(x, y, r) {
    for (let j = Math.floor(y - r); j <= y + r; j++) for (let i = Math.floor(x - r); i <= x + r; i++) {
      const u = (i + 0.5 - x) / r, v = (j + 0.5 - y) / r;
      if (u * u + v * v <= 1) put(i, j, 1e6 + j, 0.75 * lambert(u, 0, Math.sqrt(1 - u * u)), 0, sourceAt(x, y), false);
    }
  }
  for (const c of cells) for (const n of c.near.length ? c.near : [c.k]) {
    if (n < c.k) continue;
    const d = cells[n];
    const x0 = c.sx * pxPerCell, y0 = c.sy * pxPerCell, x1 = d.sx * pxPerCell, y1 = d.sy * pxPerCell;
    const steps = Math.max(1, Math.ceil(Math.hypot(x1 - x0, y1 - y0) * 3));
    const upright = Math.abs(y1 - y0) > 1.6 * Math.abs(x1 - x0);
    // the way the plate's top faces: it leans with its line
    const l = Math.hypot(x1 - x0, y1 - y0) || 1, lean = ((y1 - y0) / l) * Math.sign(x1 - x0 || 1);
    for (let k = 0; k <= steps; k++) {
      const t = k / steps, x = x0 + (x1 - x0) * t, y = y0 + (y1 - y0) * t;
      if (upright || (c.stem && d.stem)) { stem(x, y, STEM_PX); }
      const reach = c.reach + (d.reach - c.reach) * t;
      if (reach < 0.5) continue;
      const px = Math.floor(x), wob = (salt) => {
        const g = px / WAVE_LENGTH, i = Math.floor(g), q = g - i, s = q * q * (3 - 2 * q);
        return WAVE_PX * 2 * (hash(i, c.y >> 2, seed, salt) * (1 - s) + hash(i + 1, c.y >> 2, seed, salt) * s - 0.5) * Math.min(1, reach / 3);
      };
      const back = Math.max(0.5, reach + wob(1)), front = Math.max(0.5, TOWARD * reach + wob(2));
      const y00 = Math.round(y - back), y11 = Math.round(y + front);
      for (let j = y00; j <= y11; j++) {
        const v = (j + 0.5 - y) / (j + 0.5 < y ? back : front);
        // from the margin inward, in the plate's own plane: the lines of papillae follow it
        const inward = (1 - Math.min(1, Math.abs(v))) * reach * 1.6;
        const near = Math.min(inward, c.margin * pxPerCell);
        // the plate dishes a little: its far part faces the viewer, the near part the lamp
        let f = lambert(-0.55 * lean, -0.8, 0.45 - 0.3 * v);
        f *= 1 + RIDGE * Math.sin((2 * Math.PI * near) / RIDGE_PX);
        f *= 0.86 + 0.14 * v;
        const p = living ? Math.max(0, 1 - near / 1.6) * (v > 0 ? 1 : 0.7) : 0;
        put(px, j, y, f, p, sourceAt(x, y), j === y11);
      }
      // the plate's own thickness, turned away from the light
      put(px, y11 + 1, y, EDGE_DARK, 0, sourceAt(x, y), false);
    }
  }
  // each tier's shade on the one below it
  const shade = new Float32Array(w * h).fill(1);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const o = y * w + x;
    if (!inside[o]) continue;
    for (let j = 1; j <= SHADOW_PX && y - j >= 0; j++) {
      const q = o - j * w;
      if (inside[q] && height[q] < height[o] - 3) { shade[o] = SHADOW + ((1 - SHADOW) * (j - 1)) / SHADOW_PX; break; }
    }
  }
  for (let o = 0; o < w * h; o++) factor[o] *= shade[o];
  const look = { w, h, inside, factor, pale, tipEnds: [], sites: [], source };
  const dist = new Float32Array(w * h);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const o = y * w + x;
    if (!inside[o]) continue;
    dist[o] = x > 0 && y > 0 && x < w - 1 && y < h - 1 && inside[o - 1] && inside[o + 1] && inside[o - w] && inside[o + w] ? 2 : 1;
  }
  look.sites = corallites(look, dist, seed, (o) => !rim[o] && factor[o] > EDGE_DARK * 1.05);
  levelled(look, strength);
  return look;
}
