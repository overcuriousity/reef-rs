// Motes: small things drifting in the water, drawn only where the simulated water holds
// particles (`pom_c`, flakes) and drifting cells (`drift_c`), and carried through the depth
// of the tank by its three-dimensional current (corals.js: parseCurrent). Pure: no DOM;
// coralscene.js steps them and gives them their colour.
//
// A mote has a place: `x` and `y` in environment cells (fractional, x to the right, y down)
// and `depth`, the share of the tank's depth from the front glass (0) to the back glass (1).
// It moves with the current of its cell in the slab that holds its depth, and with a wobble
// of its own: a direction drawn from a seeded generator and held for WOBBLE_HOLD_S, at
// WOBBLE times the local speed, so that no mote keeps to a closed loop and none stays in a
// hole the water only circles in. In still water it does not move. It never enters a solid
// cell: the slice's rock and sand and the cells rock-layer corals fill, in the rock layer's
// slabs; the front grid's solids and the cells front corals fill, in the front layer's slabs;
// the back layer holds water only. Where its way is blocked it slides along the solid; the
// glass, the floor and the surface hold it in. A mote that reaches the overflow, that cannot
// leave its cell for STUCK_S seconds while the water pushes it, or whose cell has become
// solid is set anew at an open place drawn from the generator (with a fixed seed, so a tank
// looks the same each time). When the count falls the newest motes go; when it rises new ones appear at open
// places. Without open water there are none.
//
// A third kind, larvae, follows the drifting eggs and larvae (`larvae_n`) and is always 1 art
// pixel. Drawn (`draw`) at its place projected to its depth (projection.js), in front of the rock
// layer a flake 2 art pixels across, a full pixel with fainter ones beside it (NEAR), 1 art pixel
// behind, mixed toward the water behind as the scene hazes. A mote
// behind the front of the rock layer is hidden where the rock layer's solids or the front
// layer's are drawn over it.

import { MOTES_PER_MOL_C_M3, MOTES_MOST, MOTES_PER_LARVA_M3, LARVA_MOTES_MOST } from "./palette.js";
import { project, unproject, DEPTH } from "./projection.js";

// The wobble's speed against the local speed of the water. Source: the plan's brief for the
// motes (Task 17); a display choice.
// (kept: the haze is asked for every mote of every frame)
const HAZED = [0, 0, 0];

export const WOBBLE = 0.15;
// How long a mote that cannot move waits before it is set anew, seconds. Source: the plan's
// brief for the motes (Task 17); a display choice.
export const STUCK_S = 30;
// How long one wobble direction is held, seconds. Source: assumption, a display choice: long
// enough to carry a mote across a cell in a slow current, short enough to look random.
export const WOBBLE_HOLD_S = 1;

const WATER = 0;
const FULL_BYTE = 127; // a current byte of this is hello's `flow_full_m_s`
const SEED = 0x6d6f7465;
const SPRITES_PER_KIND = 4;
// A near mote's four pixels (the upper two, then the lower two) by its sprite: how much of each it
// covers. Ragged and soft at its edge, as marine snow is, not a square. A display choice.
const NEAR = [
  [1, 0.55, 0.45, 0.2],
  [0.45, 1, 0.15, 0.5],
  [0.6, 0.3, 1, 0.55],
  [0, 0.6, 0.55, 1],
];
const ART_PX_MM = 1.5;
// The slabs' shares of the depth where hello gives none (the server's `current::slab_shares`).
const SLAB_SHARE = [0.1, 0.1, 0.1, 1 / 6, 1 / 6, 1 / 6, 0.1, 0.1];
// The front layer's slabs are [0, FRONT_SLABS), the rock layer's [FRONT_SLABS, ROCK_END).
const FRONT_SLABS = 3;
const ROCK_END = 6;
// fine coral cells (3 mm) across an environment cell (6 mm); an environment cell is filled
// when at least FILLED_FINE of its four fine cells are coral (the server's `Occupancy::filled`)
const FINE = 2;
const FILLED_FINE = 2;
// the furthest one sub-step carries a mote: half a cell, half the thinnest slab
const MOST_SUBSTEPS = 256;
// keeps a place inside the tank's box
const INSIDE = 1e-6;
// the slide's tries, in order: all three axes, two of them, one
const TRIES = [
  [1, 1, 1],
  [1, 1, 0],
  [1, 0, 1],
  [0, 1, 1],
  [1, 0, 0],
  [0, 1, 0],
  [0, 0, 1],
];

// The number of motes for a reading of `conc` (mol C per m3): floor(conc x volumeScale x
// perMol), none for clear or missing water, at most MOTES_MOST.
export function moteCount(conc, volumeScale = 1, perMol = MOTES_PER_MOL_C_M3) {
  if (typeof conc !== "number" || !(conc > 0)) return 0;
  return Math.min(MOTES_MOST, Math.floor(conc * volumeScale * perMol));
}

// The number of larva motes for a reading of `n` drifting eggs and larvae per m3:
// floor(n x volumeScale x MOTES_PER_LARVA_M3), none for none or a missing reading, at most
// LARVA_MOTES_MOST.
export function larvaMoteCount(n, volumeScale = 1) {
  if (typeof n !== "number" || !(n > 0)) return 0;
  return Math.min(LARVA_MOTES_MOST, Math.floor(n * volumeScale * MOTES_PER_LARVA_M3));
}

// A small seeded generator, values in [0, 1).
function generator(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// Which environment cells of a `w` x `h` layer its corals fill, from the shapes picture's
// fine cells of `layer` (0 the rock layer, 1 the front layer), marked into `solid`.
function markFilled(solid, shapes, layer, w, h) {
  const c = shapes && shapes.cells;
  if (!c) return;
  const taken = new Uint8Array(w * h);
  for (let i = 0; i < c.n; i++) {
    if (c.layer[i] !== layer) continue;
    const x = Math.floor(c.x[i] / FINE);
    const y = Math.floor(c.y[i] / FINE);
    if (x < w && y < h) taken[y * w + x]++;
  }
  for (let i = 0; i < w * h; i++) if (taken[i] >= FILLED_FINE) solid[i] = 1;
}

// The water the motes move in, from the tank's hello, current, kinds and shapes (see
// `Motes.setWater`).
function waterOf(tank) {
  const hello = tank.hello;
  const w = hello.width;
  const h = hello.height;
  const n = w * h;
  const current = tank.current && tank.current.w === w && tank.current.h === h ? tank.current : null;
  const slabs = current ? current.slabs : hello.slabs > 0 ? hello.slabs : SLAB_SHARE.length;
  let share = Array.isArray(hello.slab_share) && hello.slab_share.length === slabs ? hello.slab_share : null;
  if (!share) share = slabs === SLAB_SHARE.length ? SLAB_SHARE : new Array(slabs).fill(1 / slabs);
  const bounds = new Float64Array(slabs + 1);
  for (let s = 0; s < slabs; s++) bounds[s + 1] = bounds[s] + share[s];
  for (let s = 1; s <= slabs; s++) bounds[s] /= bounds[slabs];
  let thinnest = 1;
  for (let s = 0; s < slabs; s++) thinnest = Math.min(thinnest, bounds[s + 1] - bounds[s]);

  const rockSolid = new Uint8Array(n);
  const frontSolid = new Uint8Array(n);
  if (tank.kinds && tank.kinds.length === n) for (let i = 0; i < n; i++) rockSolid[i] = tank.kinds[i] !== WATER ? 1 : 0;
  if (tank.frontKinds && tank.frontKinds.length === n) {
    for (let i = 0; i < n; i++) frontSolid[i] = tank.frontKinds[i] !== WATER ? 1 : 0;
  }
  markFilled(rockSolid, tank.shapes, 0, w, h);
  markFilled(frontSolid, tank.shapes, 1, w, h);
  const solidOf = (s) => (s < FRONT_SLABS ? frontSolid : s < ROCK_END ? rockSolid : null);

  let maxByte = 0;
  if (current) for (let i = 0; i < current.v.length; i++) maxByte = Math.max(maxByte, Math.abs(current.v[i]));

  // every open (slab, cell), weighted by its slab's share of the depth
  const open = [];
  const weight = [];
  let total = 0;
  for (let s = 0; s < slabs; s++) {
    const solid = solidOf(s);
    for (let c = 0; c < n; c++) {
      if (solid && solid[c]) continue;
      total += bounds[s + 1] - bounds[s];
      open.push(s * n + c);
      weight.push(total);
    }
  }

  const cellMm = hello.cell_mm > 0 ? hello.cell_mm : 6;
  const depthM = hello.cfg && hello.cfg.depth_m > 0 ? hello.cfg.depth_m : 0.3;
  const fullMs = hello.flow_full_m_s > 0 ? hello.flow_full_m_s : 1;
  return {
    w,
    h,
    slabs,
    bounds,
    thinnest,
    frontEnd: bounds[Math.min(FRONT_SLABS, slabs)],
    rockSolid,
    frontSolid,
    solidOf,
    v: current ? current.v : null,
    maxByte,
    // cells per second, and depth shares per second, for a current byte of 1
    toCells: fullMs / FULL_BYTE / (cellMm / 1000),
    toDepth: fullMs / FULL_BYTE / depthM,
    cellPx: cellMm / ART_PX_MM,
    open: Int32Array.from(open),
    weight: Float64Array.from(weight),
    // the overflow: the server's default pumps put it at (w - 2, 1) in the last slab, and
    // the pumps are fixed
    overflow: w >= 3 && h >= 2 ? (slabs - 1) * n + w + (w - 2) : -1,
  };
}

export class Motes {
  constructor() {
    this.random = generator(SEED);
    // `{ x, y, depth, sprite, ... }` each (see the module docs), `sprite` 0 to 3
    this.snow = [];
    this.cell = [];
    this.larva = [];
    this.wantSnow = 0;
    this.wantCell = 0;
    this.wantLarva = 0;
    this.water = null;
    this.seen = [];
  }

  // The motes there are.
  get count() {
    return this.snow.length + this.cell.length + this.larva.length;
  }

  // Drops every mote and starts the generator again (the step went back).
  clear() {
    this.random = generator(SEED);
    this.snow = [];
    this.cell = [];
    this.larva = [];
    this.wantSnow = this.wantCell = this.wantLarva = 0;
  }

  // The readings of the frame (`pomC`, `driftC` in mol C per m3, `larvae` drifting eggs and
  // larvae per m3; missing or null: none); the motes follow with the next `step`.
  setReadings(pomC, driftC, larvae) {
    this.wantSnow = moteCount(pomC);
    this.wantCell = moteCount(driftC);
    this.wantLarva = larvaMoteCount(larvae);
  }

  // The water the motes move in, from `tank` (protocol.js: Tank, or anything with its
  // fields): `hello` (width, height, cell_mm, cfg.depth_m, flow_full_m_s, slab_share),
  // `current` (parseCurrent; null: still water), `kinds` and `frontKinds` (the two layers'
  // cell kinds; null: all water) and `shapes` (parseShapes; the cells corals fill; null:
  // none). Worked out again only when one of them is another object; without a hello there
  // is no water and no mote.
  setWater(tank) {
    const seen = [tank.hello, tank.current, tank.kinds, tank.frontKinds, tank.shapes];
    if (seen.every((x, i) => x === this.seen[i])) return;
    this.seen = seen;
    this.water = tank.hello && tank.hello.width > 0 && tank.hello.height > 0 ? waterOf(tank) : null;
  }

  // Moves every mote by the current for `dtMs` of real time, then brings the number of each
  // kind to its reading.
  step(dtMs) {
    const dt = Math.max(0, dtMs) / 1000;
    for (const list of [this.snow, this.cell, this.larva]) {
      for (const m of list) this.move(m, dt);
    }
    this.fit(this.snow, this.wantSnow);
    this.fit(this.cell, this.wantCell);
    this.fit(this.larva, this.wantLarva);
  }

  slabOf(depth) {
    const b = this.water.bounds;
    let s = 0;
    while (s < this.water.slabs - 1 && depth >= b[s + 1]) s++;
    return s;
  }

  // Whether (x, y, depth) is open water inside the tank.
  isOpen(x, y, depth) {
    const W = this.water;
    if (!(x >= 0 && y >= 0 && x < W.w && y < W.h && depth >= 0 && depth < 1)) return false;
    const solid = W.solidOf(this.slabOf(depth));
    return !solid || solid[Math.floor(y) * W.w + Math.floor(x)] === 0;
  }

  // A random open place, `{ x, y, depth }`, or null.
  spot() {
    const W = this.water;
    if (!W || W.open.length === 0) return null;
    const r = this.random() * W.weight[W.weight.length - 1];
    let lo = 0;
    let hi = W.open.length - 1;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (W.weight[mid] > r) hi = mid;
      else lo = mid + 1;
    }
    const n = W.w * W.h;
    const s = Math.floor(W.open[lo] / n);
    const c = W.open[lo] - s * n;
    const row = Math.floor(c / W.w);
    const x = c - row * W.w + this.random();
    const y = row + this.random();
    const depth = Math.min(W.bounds[s] + this.random() * (W.bounds[s + 1] - W.bounds[s]), W.bounds[s + 1] - INSIDE);
    return { x: Math.min(x, W.w - INSIDE), y: Math.min(y, W.h - INSIDE), depth };
  }

  respawn(m) {
    const at = this.spot();
    if (at) {
      m.x = at.x;
      m.y = at.y;
      m.depth = at.depth;
    }
    m.stuck = 0;
    m.at = -1;
  }

  // A new wobble direction for `m`, a unit vector.
  wobble(m) {
    const x = 2 * this.random() - 1;
    const y = 2 * this.random() - 1;
    const z = 2 * this.random() - 1;
    const l = Math.hypot(x, y, z);
    [m.wx, m.wy, m.wz] = l > 0 ? [x / l, y / l, z / l] : [1, 0, 0];
  }

  // Carries one mote for `dt` seconds, in sub-steps of at most half a cell across and half
  // the thinnest slab through the depth, each by the current where the mote is.
  move(m, dt) {
    const W = this.water;
    if (!W) return;
    if (!this.isOpen(m.x, m.y, m.depth)) {
      this.respawn(m);
      return;
    }
    if (!(dt > 0) || !W.v || W.maxByte === 0) return;
    m.hold -= dt;
    if (m.hold <= 0) {
      this.wobble(m);
      m.hold = WOBBLE_HOLD_S;
    }
    const reach = W.maxByte * (1 + WOBBLE) * dt;
    const far = Math.max((reach * W.toCells) / 0.5, (reach * W.toDepth) / (W.thinnest / 2));
    const n = Math.max(1, Math.min(MOST_SUBSTEPS, Math.ceil(far)));
    const h = dt / n;
    const cells = W.w * W.h;
    let pushed = false;
    for (let i = 0; i < n; i++) {
      const o = 3 * (this.slabOf(m.depth) * cells + Math.floor(m.y) * W.w + Math.floor(m.x));
      const vx = W.v[o];
      const vy = W.v[o + 1];
      const vz = W.v[o + 2];
      const wob = WOBBLE * Math.hypot(vx, vy, vz);
      const dx = (vx + wob * m.wx) * h * W.toCells;
      const dy = (vy + wob * m.wy) * h * W.toCells;
      const dz = (vz + wob * m.wz) * h * W.toDepth;
      if (vx !== 0 || vy !== 0 || vz !== 0) pushed = true;
      this.slide(m, dx, dy, dz);
    }
    // Any current of a byte or more carries a mote out of its cell well within STUCK_S; one
    // that stays in its cell while the water pushes it cannot move.
    const at = this.slabOf(m.depth) * cells + Math.floor(m.y) * W.w + Math.floor(m.x);
    m.stuck = pushed && at === m.at ? m.stuck + dt : 0;
    m.at = at;
    if (m.stuck >= STUCK_S || at === W.overflow) this.respawn(m);
  }

  // Moves `m` by (dx, dy, dz), or by as many of the three as keep it in open water (it
  // slides along a solid); the glass, floor and surface hold it in.
  slide(m, dx, dy, dz) {
    const W = this.water;
    for (const [a, b, c] of TRIES) {
      const x = Math.min(Math.max(m.x + a * dx, 0), W.w - INSIDE);
      const y = Math.min(Math.max(m.y + b * dy, 0), W.h - INSIDE);
      const depth = Math.min(Math.max(m.depth + c * dz, 0), 1 - INSIDE);
      if (!this.isOpen(x, y, depth)) continue;
      m.x = x;
      m.y = y;
      m.depth = depth;
      return;
    }
  }

  // What leaves an animal shows where it leaves (framework design, section 10): up to `n`
  // particle motes (flakes, the `pom_c` kind) are set within half a cell of (x, y) at `depth`
  // where the water there is open, each a different one of those there are, from a place drawn
  // at random. None is added: the number still follows the open water's particles. How many
  // were set.
  release(x, y, depth, n) {
    const list = this.snow;
    if (!this.water || list.length === 0) return 0;
    const from = Math.floor(this.random() * list.length);
    let set = 0;
    for (let k = 0; k < Math.min(n, list.length); k++) {
      const m = list[(from + k) % list.length];
      const nx = x + this.random() - 0.5, ny = y + this.random() - 0.5;
      if (!this.isOpen(nx, ny, depth)) continue;
      m.x = nx;
      m.y = ny;
      m.depth = depth;
      m.stuck = 0;
      m.at = -1;
      set++;
    }
    return set;
  }

  // Brings `list` to `want` motes: the newest go, new ones appear at random open places.
  fit(list, want) {
    if (!this.water || this.water.open.length === 0) want = 0;
    if (list.length > want) list.length = want;
    while (list.length < want) {
      const at = this.spot();
      const sprite = Math.floor(this.random() * SPRITES_PER_KIND);
      list.push({ x: at.x, y: at.y, depth: at.depth, sprite, wx: 0, wy: 0, wz: 0, hold: 0, stuck: 0, at: -1 });
    }
  }

  // Whether the picture's art pixel (px, py) shows a solid of the rock layer or the front
  // layer, each drawn at its depth (projection.js: DEPTH), in a picture `tankW` art pixels
  // long.
  hidden(px, py, tankW) {
    const W = this.water;
    const cp = W.cellPx;
    for (const [d, solid] of [
      [DEPTH.front, W.frontSolid],
      [DEPTH.rock, W.rockSolid],
    ]) {
      const [x, y] = unproject(tankW, px, py, d);
      const cx = Math.floor(x / cp);
      const cy = Math.floor(y / cp);
      if (cx >= 0 && cy >= 0 && cx < W.w && cy < W.h && solid[cy * W.w + cx]) return true;
    }
    return false;
  }

  // Draws the motes into `pixels` (RGBA, the picture of the tank: its width is the tank's in
  // art pixels), each at its place projected to its depth: a flake 2 art pixels across (NEAR) in front of the
  // rock layer (depth under 0.3), else 1, and there only where neither layer's solids are
  // drawn; a larva is always 1 art pixel. `colourOf(mote, kind)` gives the mote's `[r, g, b]`
  // (or null: not drawn), `kind` "snow", "cell" or "larva"; `scene.hazed(r, g, b, py, depth)`
  // mixes it toward the water behind.
  draw(pixels, scene, colourOf) {
    const W = this.water;
    if (!W || this.count === 0) return;
    const cp = W.cellPx;
    const tankW = W.w * cp;
    const tankH = Math.floor(pixels.length / 4 / tankW);
    for (const [kind, list] of [
      ["snow", this.snow],
      ["cell", this.cell],
      ["larva", this.larva],
    ]) {
      for (const m of list) {
        const rgb = colourOf(m, kind);
        if (!rgb) continue;
        const near = m.depth < W.frontEnd;
        const size = near && kind !== "larva" ? 2 : 1;
        const [px, py] = project(tankW, m.x * cp, m.y * cp, m.depth);
        const x0 = Math.floor(px);
        const y0 = Math.floor(py);
        const [r, g, b] = scene.hazed(rgb[0], rgb[1], rgb[2], y0, m.depth, HAZED);
        for (let j = 0; j < size; j++) {
          const y = y0 + j;
          if (y < 0 || y >= tankH) continue;
          for (let i = 0; i < size; i++) {
            const x = x0 + i;
            if (x < 0 || x >= tankW || (!near && this.hidden(x + 0.5, y + 0.5, tankW))) continue;
            const at = (y * tankW + x) * 4;
            const k = size === 2 ? NEAR[m.sprite][2 * j + i] : 1;
            pixels[at] = Math.round(pixels[at] + (r - pixels[at]) * k);
            pixels[at + 1] = Math.round(pixels[at + 1] + (g - pixels[at + 1]) * k);
            pixels[at + 2] = Math.round(pixels[at + 2] + (b - pixels[at + 2]) * k);
          }
        }
      }
    }
  }
}
