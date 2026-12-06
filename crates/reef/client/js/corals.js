// The page's model of the corals (pure: no DOM). Parses the coral pictures and the current
// (shapes, state, current; layouts in the module docs of crates/reef/src/serve/wire.rs) and
// eases their values from one state to the next.

import { EASE_MS } from "./palette.js";
import { ease } from "./motion.js";

const FLAG_PATCH = 1;
const BYTES_PER_PATCH = 20;
const LIGHT_AT = 4;
// The rock layer's slabs of the current, [first, end) (the wire's slabs 3 to 5).
const ROCK_SLABS = [3, 6];
// What the drawing of stalks until Task 16 is given as a stalk's polyps, the server's rule
// (`soft::polyps`): 2, and one more for every two steps, at most pulsing_xenia's `polyps_max`.
const POLYPS_MAX = 12;

// The shapes picture: `{ cells, nPatches, patchOfCell, patchCells, stalks, tips }`. A stalk is
// `{ colony, steps: [[x, y], ...], angle }`: the centres of its steps in fine cells from the
// foot outward, and the way its far end points in radians (0 up, positive to the right, π
// down). For the stalk drawing that has not moved to the paths yet (until Task 16) it also
// carries `x` (its left fine column at the foot), `baseY` (the foot's row), `height` (its
// steps) and `polyps` (as the server counts them for a stalk of that many steps). Throws when
// the length does not fit its own counts.
export function parseShapes(bytes) {
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const need = (n) => {
    if (n > bytes.length) throw new RangeError(`a shapes picture of ${bytes.length} bytes is cut short`);
  };
  need(4);
  const n = dv.getUint32(0, true);
  let at = 4;
  need(at + 8 * n + 2);
  const cells = {
    n,
    x: new Uint16Array(n),
    y: new Uint16Array(n),
    colony: new Uint16Array(n),
    layer: new Uint8Array(n),
    flags: new Uint8Array(n),
  };
  const patchOfCell = new Int32Array(n);
  const patchCells = [];
  for (let i = 0; i < n; i++, at += 8) {
    cells.x[i] = dv.getUint16(at, true);
    cells.y[i] = dv.getUint16(at + 2, true);
    cells.colony[i] = dv.getUint16(at + 4, true);
    cells.layer[i] = bytes[at + 6];
    cells.flags[i] = bytes[at + 7];
    patchOfCell[i] = cells.flags[i] & FLAG_PATCH ? patchCells.length : -1;
    if (cells.flags[i] & FLAG_PATCH) patchCells.push(i);
  }
  const nStalks = dv.getUint16(at, true);
  at += 2;
  const stalks = [];
  for (let i = 0; i < nStalks; i++) {
    need(at + 4);
    const colony = dv.getUint16(at, true);
    const n = dv.getUint16(at + 2, true);
    at += 4;
    need(at + 4 * n + 1);
    const steps = [];
    for (let k = 0; k < n; k++, at += 4) steps.push([dv.getUint16(at, true), dv.getUint16(at + 2, true)]);
    const angle = (dv.getInt8(at) * Math.PI) / 127;
    at += 1;
    const foot = steps.length > 0 ? steps[0] : [0, 0];
    stalks.push({
      colony,
      steps,
      angle,
      x: Math.max(0, foot[0] - 1),
      baseY: foot[1],
      height: n,
      polyps: Math.min(2 + (n >> 1), POLYPS_MAX),
    });
  }
  need(at + 2);
  const nTips = dv.getUint16(at, true);
  at += 2;
  need(at + 7 * nTips);
  const tips = [];
  for (let i = 0; i < nTips; i++, at += 7) {
    tips.push({
      colony: dv.getUint16(at, true),
      x: dv.getUint16(at + 2, true),
      y: dv.getUint16(at + 4, true),
      dir: bytes[at + 6],
    });
  }
  if (at !== bytes.length) throw new RangeError(`a shapes picture has ${bytes.length - at} bytes too many`);
  return {
    cells,
    nPatches: patchCells.length,
    patchOfCell,
    // per patch, the index of its cell
    patchCells: Int32Array.from(patchCells),
    stalks,
    tips,
  };
}

// The state picture for `shapes`: bytes per patch, 20 each. Null when the length does not fit.
export function parseState(bytes, shapes) {
  const n = shapes.nPatches;
  if (bytes.length !== BYTES_PER_PATCH * n) return null;
  const out = {
    n,
    ext: new Uint8Array(n),
    pulse: new Uint8Array(n),
    sym: new Uint8Array(n),
    host: new Uint8Array(n),
    light: new Uint8Array(16 * n),
  };
  for (let i = 0; i < n; i++) {
    const o = BYTES_PER_PATCH * i;
    out.ext[i] = bytes[o];
    out.pulse[i] = bytes[o + 1];
    out.sym[i] = bytes[o + 2];
    out.host[i] = bytes[o + 3];
    out.light.set(bytes.subarray(o + LIGHT_AT, o + BYTES_PER_PATCH), 16 * i);
  }
  return out;
}

// The current picture for the tank of `hello`: `{ slabs, w, h, v }`, `v` the signed bytes
// (127 = hello's `flow_full_m_s`) `vx, vy, vz` of cell (x, y) of slab s at
// `3 * ((s * h + y) * w + x)` (x to the right, y down, z toward the back glass; slab 0 at the
// front glass), a view on the bytes, not a copy. Null when the length is not 3 per cell and
// slab.
export function parseCurrent(bytes, hello) {
  const slabs = hello.slabs;
  const w = hello.width;
  const h = hello.height;
  if (!(slabs > 0) || bytes.length !== 3 * slabs * w * h) return null;
  return { slabs, w, h, v: new Int8Array(bytes.buffer, bytes.byteOffset, bytes.length) };
}

// The current of the rock layer as the motes take it until Task 17 moves them through the
// slabs: per cell, row-major, `vx, vy` as signed bytes, the mean over the rock layer's slabs
// (which are equally thick), rounded.
export function rockBandFlow(current) {
  const { w, h, v } = current;
  const [first, end] = ROCK_SLABS;
  const n = end - first;
  const out = new Int8Array(2 * w * h);
  for (let c = 0; c < w * h; c++) {
    let vx = 0;
    let vy = 0;
    for (let s = first; s < end; s++) {
      vx += v[3 * (s * w * h + c)];
      vy += v[3 * (s * w * h + c) + 1];
    }
    out[2 * c] = Math.round(vx / n);
    out[2 * c + 1] = Math.round(vy / n);
  }
  return out;
}

// The coral cell under art pixel (artX, artY) of the tank (a fine cell is 2 x 2 art pixels):
// `{ layer, x, y, colony }` (fine cell, `colony` the index into the frame's colony rows), the
// front layer's before the rock layer's, as the front one is drawn over it; null where no
// coral cell is. Polyps and tips that reach past their cell are not counted.
export function cellAt(shapes, artX, artY) {
  if (!shapes || artX < 0 || artY < 0) return null;
  const x = Math.floor(artX / 2);
  const y = Math.floor(artY / 2);
  const c = shapes.cells;
  let found = null;
  for (let i = 0; i < c.n; i++) {
    if (c.x[i] !== x || c.y[i] !== y) continue;
    found = { layer: c.layer[i], x, y, colony: c.colony[i] };
    if (c.layer[i] === 1) break;
  }
  return found;
}

const cellKey = (layer, x, y) => (layer * 65536 + y) * 65536 + x;

// The shapes, the state and the colonies' currents the stream has brought, with the values
// that move eased from the last state to the new one.
export class Corals {
  constructor() {
    this._clear();
    this._restart = false;
  }

  // Drops everything (the step went back, another tank). Until `settle()`, the pictures that
  // come keep nothing of a timeline the tank has left: new shapes keep no patch's values, and
  // a state starts every patch at its own values instead of easing to them.
  reset() {
    this._clear();
    this._restart = true;
  }

  // The pictures of the step reset for have been given: easing works again.
  settle() {
    this._restart = false;
  }

  _clear() {
    // counts the resets: what the scene keeps of the tank's past (its motes) goes with them
    this.epoch = (this.epoch || 0) + 1;
    this.shapes = null;
    this.state = null;
    this.flow = null;
    this.colonyIds = [];
    // whether the last colony rows hold a living colony (see `moving`)
    this._alive = false;
    this._flowFrom = new Float32Array(0);
    this._flowTo = new Float32Array(0);
    this._flowAt = 0;
    this._flowOut = new Float32Array(0);
    this._flutter = new Float64Array(0);
    this._flutterBefore = new Float32Array(0);
    this._alloc(0);
    this._lastAt = null;
  }

  _alloc(n) {
    this.n = n;
    this._extFrom = new Float32Array(n);
    this._extTo = new Float32Array(n);
    this._pulseFrom = new Float32Array(n);
    this._pulseTo = new Float32Array(n);
    this._since = new Float64Array(n);
    this._has = new Uint8Array(n);
    this._beat = new Float64Array(n);
    this._out = {
      n,
      ext: new Float32Array(n),
      pulse: new Float32Array(n),
      beatMs: new Float64Array(n),
      has: this._has,
      sym: new Uint8Array(n),
      host: new Uint8Array(n),
      light: new Uint8Array(16 * n),
      colonyFlow: this._flowOut,
      flutterMs: this._flutter,
    };
  }

  // New shapes. A patch the new shapes still hold (same layer, x, y) keeps its eased values
  // and beat; the others have none until a state comes, and then start at its values. The
  // state held is of the old shapes and goes, so every patch, kept or not, has zero sym, host
  // and light until the state arrives (the server sends it with every new shapes); a tank
  // without patches needs none. After a `reset()` no patch is kept.
  setShapes(shapes, nowMs) {
    const keep = new Map();
    if (this.shapes && !this._restart) {
      const now = this.at(nowMs);
      const c = this.shapes.cells;
      for (let p = 0; p < this.n; p++) {
        if (!this._has[p]) continue;
        const i = this.shapes.patchCells[p];
        keep.set(cellKey(c.layer[i], c.x[i], c.y[i]), [now.ext[p], now.pulse[p], this._beat[p]]);
      }
    }
    this._alloc(shapes.nPatches);
    this.shapes = shapes;
    this.state = null;
    const c = shapes.cells;
    for (let p = 0; p < this.n; p++) {
      const i = shapes.patchCells[p];
      const old = keep.get(cellKey(c.layer[i], c.x[i], c.y[i]));
      if (!old) continue;
      this._extFrom[p] = this._extTo[p] = old[0];
      this._pulseFrom[p] = this._pulseTo[p] = old[1];
      this._beat[p] = old[2];
      this._since[p] = nowMs;
      this._has[p] = 1;
    }
  }

  // A state for the shapes held (from parseState); one that does not fit them is ignored.
  // Each patch eases from its value now to the state's; one without a value yet, and every
  // patch after a `reset()`, starts at the state's values.
  setState(state, nowMs) {
    if (!this.shapes || !state || state.n !== this.n) return;
    const now = this.at(nowMs);
    for (let p = 0; p < this.n; p++) {
      const e = state.ext[p] / 255;
      const q = state.pulse[p] / 255;
      if (this._has[p] && !this._restart) {
        this._extFrom[p] = now.ext[p];
        this._pulseFrom[p] = now.pulse[p];
      } else {
        this._extFrom[p] = e;
        this._pulseFrom[p] = q;
      }
      this._extTo[p] = e;
      this._pulseTo[p] = q;
      this._since[p] = nowMs;
      this._has[p] = 1;
    }
    this.state = state;
    this._out.sym = state.sym;
    this._out.host = state.host;
    this._out.light = state.light;
  }

  // The rock layer's flow (from rockBandFlow, or null): held as given, not eased.
  setFlow(flow) {
    this.flow = flow;
  }

  // The frame's colony rows. A colony's current is eased from what it was (by id) to the
  // row's `flow` along and down ([0, 0] when a row has none; its part toward the back is not
  // kept here); one not seen before starts at its row's value.
  // A colony keeps its flutter time by id.
  setColonies(rows, nowMs = 0) {
    rows = rows || [];
    const old = new Map();
    if (this.colonyIds.length > 0) this._flowAtNow(nowMs);
    this.colonyIds.forEach((id, i) => {
      old.set(id, [this._flowOut[2 * i], this._flowOut[2 * i + 1], this._flutter[i]]);
    });
    const n = rows.length;
    this.colonyIds = rows.map((r) => r.id);
    this._alive = rows.some((r) => r.alive);
    this._flowFrom = new Float32Array(2 * n);
    this._flowTo = new Float32Array(2 * n);
    this._flowOut = new Float32Array(2 * n);
    this._flutter = new Float64Array(n);
    this._flutterBefore = new Float32Array(n);
    rows.forEach((r, i) => {
      const f = r.flow || [0, 0];
      this._flowTo[2 * i] = f[0];
      this._flowTo[2 * i + 1] = f[1];
      const o = old.get(r.id) || f;
      this._flowFrom[2 * i] = this._flowOut[2 * i] = o[0];
      this._flowFrom[2 * i + 1] = this._flowOut[2 * i + 1] = o[1];
      if (old.has(r.id)) this._flutter[i] = o[2];
    });
    this._flowAt = nowMs;
    this._out.colonyFlow = this._flowOut;
    this._out.flutterMs = this._flutter;
  }

  // True while the tank holds a living colony (by the last colony rows): its picture is to be
  // drawn on every animation frame, since its polyps and stalks move.
  get moving() {
    return this._alive;
  }

  _flowAtNow(nowMs) {
    const out = this._flowOut;
    for (let i = 0; i < out.length; i++) out[i] = ease(this._flowFrom[i], this._flowTo[i], nowMs - this._flowAt, EASE_MS);
    return out;
  }

  // The values at `nowMs` (ms on any steady clock, the one given to the setters): per patch,
  // in the shapes' order, `ext` and `pulse` (Float32Array, 0 to 1, eased), `beatMs` (the
  // beat time for `beatFrame`: the integral of the eased pulse over time),
  // `has` (1 once the patch has a state; before that its values are 0 and nothing of it
  // is to be drawn as known), the last state's `sym`, `host` (bytes) and `light` (16 per
  // patch); per colony, in the order of the rows, `colonyFlow` = [vx, vy, ...] in m/s,
  // eased, and `flutterMs` (Float64Array, for `flutter`: the integral of |vx| over the
  // calls, in m/s × ms). The arrays are reused by the next call.
  at(nowMs) {
    const o = this._out;
    const dt = this._lastAt === null ? 0 : Math.max(0, nowMs - this._lastAt);
    this._lastAt = nowMs;
    for (let p = 0; p < this.n; p++) {
      if (!this._has[p]) continue;
      const t = nowMs - this._since[p];
      const before = o.pulse[p];
      o.ext[p] = ease(this._extFrom[p], this._extTo[p], t, EASE_MS);
      o.pulse[p] = ease(this._pulseFrom[p], this._pulseTo[p], t, EASE_MS);
      this._beat[p] += (dt * (before + o.pulse[p])) / 2;
      o.beatMs[p] = this._beat[p];
    }
    const before = this._flutterBefore;
    for (let i = 0; i < before.length; i++) before[i] = Math.abs(this._flowOut[2 * i]);
    this._flowAtNow(nowMs);
    for (let i = 0; i < this._flutter.length; i++) {
      this._flutter[i] += (dt * (before[i] + Math.abs(this._flowOut[2 * i]))) / 2;
    }
    return o;
  }
}

// Gives a Corals the Tank's coral pictures (protocol.js: Tank) that it has not been given yet,
// so that it never holds shapes without the state that fits them: new shapes of a tank with
// patches wait, and the corals go on drawing the last shapes and state that fitted, until
// their own state has come (the server sends it right after them, but it is inflated first,
// and an animation frame can fall between the two).
export class CoralFeed {
  constructor(corals) {
    this.corals = corals;
    // the pictures last given to the corals
    this.fed = { shapes: null, state: null, flow: null };
  }

  // After each message: the Tank's pictures not given yet.
  pictures(tank, nowMs) {
    const c = this.corals;
    const fed = this.fed;
    if (tank.shapes !== fed.shapes) {
      if (tank.shapes === null) {
        c.reset();
        this.fed = { shapes: null, state: null, flow: null };
        if (tank.frame) c.setColonies(tank.frame.colonies, nowMs);
      } else if (tank.shapes.nPatches === 0 || tank.coralState !== null) {
        fed.shapes = tank.shapes;
        fed.state = null;
        c.setShapes(tank.shapes, nowMs);
      }
    }
    // (the Tank's state is of its shapes: given only once they are)
    if (tank.shapes === this.fed.shapes && tank.coralState !== this.fed.state) {
      this.fed.state = tank.coralState;
      if (tank.coralState) c.setState(tank.coralState, nowMs);
    }
    if (tank.flow !== this.fed.flow) {
      this.fed.flow = tank.flow;
      c.setFlow(tank.flow);
    }
  }

  // After a frame. On a rollback the eased values and beats go (Corals: reset), the pictures
  // held are given again (the ones of the new step may not all come: those equal to what this
  // page holds are not sent again), and those given after it start at their own values until
  // a later frame finds every picture held given (a hidden page gives them only once shown).
  // Then the frame's colony rows.
  frame(tank, nowMs) {
    if (tank.wentBack) {
      this.corals.reset();
      this.fed = { shapes: null, state: null, flow: null };
      this.pictures(tank, nowMs);
    } else if (tank.shapes === this.fed.shapes && tank.coralState === this.fed.state) {
      this.corals.settle();
    }
    this.corals.setColonies(tank.frame.colonies, nowMs);
  }
}
