// Motes: small things drifting in the water, drawn only where the simulated water holds
// particles (`pom_c`, flakes) and drifting cells (`drift_c`), and carried only by the flow
// picture's current (corals.js: parseFlow). Pure: no DOM; coralscene.js draws them.
//
// A mote has a place in art pixels, a kind and one of the four sprites of its kind. It moves
// with the vector of its cell and the real time that passed, with no motion of its own. A
// mote that leaves the water or the tank is put at a random open water cell (a generator with
// a fixed seed, so a tank looks the same each time). When the count falls the newest motes go;
// when it rises new ones appear at random open water cells. Without open water there are none.

import { MOTES_PER_MOL_C_M3, MOTES_MOST, MOTE_PX_PER_M } from "./palette.js";

const WATER = 0;
const FLOW_FULL = 127; // a flow byte of this is hello's `flow_full_m_s`
const SEED = 0x6d6f7465;
const SPRITES_PER_KIND = 4;
const MOST_STEPS = 64; // sub-steps of one mote in one step (a cell at most each)

// The number of motes for a reading of `conc` (mol C per m3): floor(conc x volumeScale x
// perMol), none for clear or missing water, at most MOTES_MOST.
export function moteCount(conc, volumeScale = 1, perMol = MOTES_PER_MOL_C_M3) {
  if (typeof conc !== "number" || !(conc > 0)) return 0;
  return Math.min(MOTES_MOST, Math.floor(conc * volumeScale * perMol));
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

export class Motes {
  constructor() {
    this.random = generator(SEED);
    // `{ x, y, sprite }` each, x to the right and y down in art pixels, `sprite` 0 to 3
    this.snow = [];
    this.cell = [];
    this.wantSnow = 0;
    this.wantCell = 0;
    this.openKinds = null;
    this.open = new Int32Array(0);
  }

  // The motes there are.
  get count() {
    return this.snow.length + this.cell.length;
  }

  // Drops every mote and starts the generator again (the step went back).
  clear() {
    this.random = generator(SEED);
    this.snow = [];
    this.cell = [];
    this.wantSnow = this.wantCell = 0;
  }

  // The readings of the frame (mol C per m3, missing or null: none); the motes follow with
  // the next `step`.
  setReadings(pomC, driftC) {
    this.wantSnow = moteCount(pomC);
    this.wantCell = moteCount(driftC);
  }

  // Moves every mote by the flow for `dtMs` of real time. `flow`: signed bytes vx, vy per
  // cell (null: still water), `kinds`: the rock layer's cell kinds, `width` x `height` cells
  // of `cellPx` art pixels, `fullMs`: the speed a flow byte of 127 stands for (hello's
  // `flow_full_m_s`), m/s.
  step(dtMs, flow, kinds, width, height, cellPx = 4, fullMs = 1) {
    if (this.openKinds !== kinds) this.findOpen(kinds);
    const state = { flow, kinds, width, height, cellPx, fullMs };
    const dt = Math.max(0, dtMs) / 1000;
    for (const list of [this.snow, this.cell]) {
      for (const m of list) this.move(m, dt, state);
    }
    this.fit(this.snow, this.wantSnow, state);
    this.fit(this.cell, this.wantCell, state);
  }

  findOpen(kinds) {
    const open = [];
    for (let i = 0; i < kinds.length; i++) if (kinds[i] === WATER) open.push(i);
    this.open = Int32Array.from(open);
    this.openKinds = kinds;
  }

  // A random spot in an open water cell, or null.
  spot(s) {
    if (this.open.length === 0) return null;
    const c = this.open[Math.floor(this.random() * this.open.length)];
    const row = Math.floor(c / s.width);
    return { x: (c - row * s.width + this.random()) * s.cellPx, y: (row + this.random()) * s.cellPx };
  }

  inWater(x, y, s) {
    const cx = Math.floor(x / s.cellPx);
    const cy = Math.floor(y / s.cellPx);
    return x >= 0 && y >= 0 && cx < s.width && cy < s.height && s.kinds[cy * s.width + cx] === WATER;
  }

  // Carries one mote, in sub-steps of at most a cell so that rock is not crossed; a mote that
  // ends up outside the water is put somewhere else.
  move(m, dt, s) {
    const flow = s.flow;
    if (flow && dt > 0) {
      const k = ((MOTE_PX_PER_M * s.fullMs) / FLOW_FULL) * dt;
      const cellOf = () => Math.floor(m.y / s.cellPx) * s.width + Math.floor(m.x / s.cellPx);
      let c = cellOf();
      const far = Math.max(Math.abs(flow[2 * c]), Math.abs(flow[2 * c + 1])) * k;
      const n = Math.max(1, Math.min(MOST_STEPS, Math.ceil(far / s.cellPx)));
      for (let i = 0; i < n; i++) {
        c = cellOf();
        m.x += (flow[2 * c] * k) / n;
        m.y += (flow[2 * c + 1] * k) / n;
        if (!this.inWater(m.x, m.y, s)) break;
      }
    }
    if (!this.inWater(m.x, m.y, s)) {
      const at = this.spot(s);
      if (at) {
        m.x = at.x;
        m.y = at.y;
      }
    }
  }

  // Brings `list` to `want` motes: the newest go, new ones appear at random open water.
  fit(list, want, s) {
    if (this.open.length === 0) want = 0;
    if (list.length > want) list.length = want;
    while (list.length < want) {
      const at = this.spot(s);
      list.push({ x: at.x, y: at.y, sprite: Math.floor(this.random() * SPRITES_PER_KIND) });
    }
  }
}
