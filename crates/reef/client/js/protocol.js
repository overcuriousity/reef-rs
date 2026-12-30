// Reading the stream (pure: no DOM, no network). The wire format is described in the module
// docs of crates/reef/src/serve/wire.rs; this page reads protocol 15 only.

import { parseShapes, parseState, parseCurrent } from "./corals.js";
import { parseAnimals } from "./animals.js";
import { parseFood } from "./food.js";

export const PROTOCOL = 15;

// Hello named a protocol this page does not read. `got` is the number the server sent.
export class ProtocolMismatch extends Error {
  constructor(got) {
    super(`the server speaks protocol ${got}; this page reads protocol ${PROTOCOL} only`);
    this.name = "ProtocolMismatch";
    this.got = got;
  }
}

// Picture tags (the first byte of a binary message).
export const FILMS = 1;
export const LIGHT = 2;
export const SHAPES = 3;
export const CORAL_STATE = 4;
export const CURRENT = 5;
export const KINDS = 6;
export const ANIMALS = 7;
export const GLASS = 8;
export const POLYPS = 9;
export const FOOD = 10;

// Bytes per polyp in the polyps picture.
export const POLYP_BYTES = 16;

// The polyps picture (tag 9, the server's serve/polyps.rs) as records, one per settled polyp:
// `{ id, x, y, layer, stage, normal, ext, sym, cells, creeping, stinging }`: `x`, `y` the
// foot's fine cell, `layer` 0 rock or 1 front, `stage` 0 piece, 1 young, 2 adult, `normal` the
// rock's outward normal at the foot (radians, 0 up, positive to the right), `ext` the crown's
// mean extension and `sym` the symbionts against the full density (0 to 1), `cells` the fine
// cells its body covers. Null when the length does not fit.
export function parsePolyps(bytes) {
  if (bytes.length < 4) return null;
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const n = dv.getUint32(0, true);
  if (bytes.length !== 4 + n * POLYP_BYTES) return null;
  const out = [];
  for (let i = 0; i < n; i++) {
    const at = 4 + i * POLYP_BYTES;
    const flags = bytes[at + 14];
    out.push({
      id: dv.getUint32(at, true),
      x: dv.getUint16(at + 4, true),
      y: dv.getUint16(at + 6, true),
      layer: bytes[at + 8],
      stage: bytes[at + 9],
      normal: (dv.getInt8(at + 10) * Math.PI) / 127,
      ext: bytes[at + 11] / 255,
      sym: bytes[at + 12] / 255,
      cells: bytes[at + 13],
      creeping: (flags & 1) !== 0,
      stinging: (flags & 2) !== 0,
    });
  }
  return out;
}

// A binary message: a tag byte, the step as a little-endian u64, then the picture in zlib
// format, left compressed in `body` (a view on `buf`, not a copy).
export function parsePictureHeader(buf) {
  if (buf.byteLength < 9) throw new Error(`a picture message of ${buf.byteLength} bytes has no header`);
  const dv = new DataView(buf);
  return { tag: dv.getUint8(0), step: dv.getBigUint64(1, true), body: new Uint8Array(buf, 9) };
}

// The latest state the stream has sent: hello, the newest frame, and the newest kinds, films
// and light pictures (inflated), and the parsed coral pictures. Pictures are kept whatever step their header holds: the wire
// says the newest picture is the one to show.
export class Tank {
  constructor() {
    this.hello = null;
    // the server said it has no tank (its hello's mode is "NoTank")
    this.none = false;
    this.frame = null;
    // the kinds picture's two halves: the rock layer's cells, then the front layer's (views
    // on the one picture)
    this.kinds = null;
    this.frontKinds = null;
    this.films = null;
    // the light picture as sent (`lightSent`, its bytes the light times `lightGain`, the
    // frame's `light_gain`), and `light`, the same on the scale without gain (byte = 255 for
    // the full lamp at the surface), for the drawing that does not use the gain yet; `light`
    // is `lightSent` itself where the gain is 1
    this.light = null;
    this.lightSent = null;
    this.lightGain = 1;
    // the coral pictures and the current, parsed (see corals.js): the shapes, the state that
    // fits them (null until one comes; a tank without patches needs none) and the current
    // (parseCurrent)
    this.shapes = null;
    this.coralState = null;
    this.current = null;
    // the animals picture, parsed (animals.js: parseAnimals), or null until one comes
    this.animals = null;
    this.glass = null;
    // the polyps picture, parsed (parsePolyps), or null until one comes
    this.polyps = null;
    // the falling food, parsed (food.js: parseFood), or null until it comes
    this.food = null;
    // true for the first frame after one of a larger step (a rollback)
    this.wentBack = false;
    // per cell of the rock layer, row-major: the cell's slot in the films picture, -1 for
    // water; worked out from each kinds picture
    this.slotOfCell = new Int32Array(0);
    this.slots = 0;
    // the last text message that was neither hello nor frame (e.g. `full`), parsed
    this.other = null;
  }

  // Hello, a frame, the kinds, films and light all present: there is something to draw.
  get ready() {
    return this.hello !== null && this.frame !== null && this.kinds !== null && this.films !== null &&
      this.light !== null;
  }

  // One text message. Throws ProtocolMismatch when hello names another protocol (and keeps
  // nothing of it).
  onText(json) {
    const m = JSON.parse(json);
    if (m.t === "hello") {
      if (m.protocol !== PROTOCOL) throw new ProtocolMismatch(m.protocol);
      // a server without a tank: nothing is held, and nothing more comes on this connection
      this.none = m.mode === "NoTank";
      if (this.none) {
        this.hello = null;
        this.frame = null;
        this.kinds = null;
        this.frontKinds = null;
        this.films = null;
        this.dropLight();
        this.shapes = null;
        this.coralState = null;
        this.current = null;
        this.animals = null;
        this.glass = null;
        this.polyps = null;
        this.food = null;
        return "none";
      }
      // checked before anything is kept, so that a malformed hello changes nothing
      if (!(m.width > 0 && m.height > 0 && Array.isArray(m.band_centres_nm))) {
        throw new TypeError("a hello without the tank's size or bands");
      }
      const old = this.hello;
      this.hello = m;
      // A reconnect to the same tank keeps the last pictures on screen until new ones come;
      // a different tank (a restarted server with another size, seed, lamp or light
      // parameters) drops them, as PerTank drops the scene they were drawn in.
      if (!old || !sameTank(old, m)) {
        this.frame = null;
        this.kinds = null;
        this.frontKinds = null;
        this.slotOfCell = new Int32Array(0);
        this.slots = 0;
        this.films = null;
        this.dropLight();
        this.shapes = null;
        this.coralState = null;
        this.current = null;
        this.animals = null;
        this.glass = null;
        this.polyps = null;
        this.food = null;
        this.wentBack = false;
      }
      return "hello";
    }
    if (m.t === "frame") {
      this.wentBack = this.frame !== null && m.step < this.frame.step;
      this.frame = m;
      return "frame";
    }
    this.other = m;
    return "other";
  }

  dropLight() {
    this.light = null;
    this.lightSent = null;
    this.lightGain = 1;
  }

  // An inflated picture. False, and ignored, without hello, for an unknown tag, or when the
  // length does not fit the tank (two bytes per cell for the kinds, 16 bands per slot of the
  // kinds now held for films, per cell for light, three per cell and slab for the current,
  // per glass tile for the glass).
  // Kinds that differ from those held number the slots anew, and the films held from before
  // them are dropped. A light picture's gain is the `light_gain` of the frame held (the frame
  // that announced it comes before it; 1 where the frame has none).
  onPicture(tag, step, bytes) {
    if (!this.hello) return false;
    const bands = this.hello.band_centres_nm.length;
    const cells = this.hello.width * this.hello.height;
    if (tag === KINDS) {
      if (bytes.length !== 2 * cells) return false;
      const kinds = bytes.subarray(0, cells);
      const front = bytes.subarray(cells);
      // the rock layer's kinds as before keep their array, so that what was worked out from
      // them (here and in the scene) stands
      const rockNew = this.kinds === null || !sameList(this.kinds, kinds);
      if (rockNew) {
        this.kinds = kinds;
        this.slotOfCell = slotsOf(kinds);
      }
      if (rockNew || !sameList(this.frontKinds, front)) {
        // the films picture holds the rock layer's slots, then the front layer's
        const count = (list) => list.reduce((n, k) => (k !== 0 ? n + 1 : n), 0);
        this.slots = count(kinds) + count(front);
        this.films = null;
      }
      this.frontKinds = front;
      return true;
    }
    if (tag === FILMS) {
      if (this.kinds === null || bytes.length !== this.slots * bands) return false;
      this.films = bytes;
      return true;
    }
    if (tag === LIGHT) {
      if (bytes.length !== cells * bands) return false;
      const gain = this.frame && this.frame.light_gain > 0 ? this.frame.light_gain : 1;
      this.lightSent = bytes;
      this.lightGain = gain;
      this.light = gain === 1 ? bytes : withoutGain(bytes, gain);
      return true;
    }
    if (tag === SHAPES) {
      let shapes;
      try {
        shapes = parseShapes(bytes);
      } catch (err) {
        if (err instanceof RangeError) return false;
        throw err;
      }
      this.shapes = shapes;
      // the state of the shapes before is not of these; the server sends theirs after them
      this.coralState = null;
      return true;
    }
    if (tag === CORAL_STATE) {
      if (this.shapes === null) return false;
      const state = parseState(bytes, this.shapes);
      if (state === null) return false;
      this.coralState = state;
      return true;
    }
    if (tag === CURRENT) {
      const current = parseCurrent(bytes, this.hello);
      if (current === null) return false;
      this.current = current;
      return true;
    }
    if (tag === ANIMALS) {
      const animals = parseAnimals(bytes);
      if (animals === null) return false;
      this.animals = animals;
      return true;
    }
    if (tag === POLYPS) {
      const polyps = parsePolyps(bytes);
      if (polyps === null) return false;
      this.polyps = polyps;
      return true;
    }
    if (tag === FOOD) {
      const food = parseFood(bytes);
      if (food === null) return false;
      this.food = food;
      return true;
    }
    if (tag === GLASS) {
      // 16 bands per tile of hello's `glass_tile` cells, the edge tiles cut by the tank
      const edge = this.hello.glass_tile;
      if (!(edge > 0)) return false;
      const wide = Math.ceil(this.hello.width / edge);
      const high = Math.ceil(this.hello.height / edge);
      if (bytes.length !== wide * high * bands) return false;
      this.glass = bytes;
      this.glassTilesWide = wide;
      this.glassTilesHigh = high;
      return true;
    }
    return false;
  }
}

// A light picture's bytes divided by its gain, rounded: the light on the scale where 255 is
// the full lamp at the surface.
export function withoutGain(bytes, gain) {
  const out = new Uint8Array(bytes.length);
  for (let i = 0; i < bytes.length; i++) out[i] = Math.round(bytes[i] / gain);
  return out;
}

// What the page holds for the tank it shows (its scene, where the view is, the lamp's
// channels): kept while hello names the same tank, as after a reconnect, when every hello is
// a new object, and made anew by `make(hello)` for another tank (`sameTank`, as for the
// pictures the Tank keeps).
export class PerTank {
  constructor(make) {
    this.make = make;
    this.hello = null;
    this.value = null;
  }

  // What is held for the tank of `hello`.
  of(hello) {
    if (this.hello === null || !sameTank(this.hello, hello)) this.value = this.make(hello);
    this.hello = hello;
    return this.value;
  }
}

// Per cell, the index of the cell among the cells that are not water (kind 0), counted in
// row-major order; -1 for water.
function slotsOf(kinds) {
  const out = new Int32Array(kinds.length);
  let next = 0;
  for (let i = 0; i < kinds.length; i++) out[i] = kinds[i] !== 0 ? next++ : -1;
  return out;
}

// The same size, the same values the picture's colours are worked out from, the same seed
// (the scene's grain) and the same lamp channel names. The kinds are not compared: they come
// as a picture, and can change.
function sameTank(a, b) {
  if (a.width !== b.width || a.height !== b.height) return false;
  if ((a.cfg && a.cfg.seed) !== (b.cfg && b.cfg.seed)) return false;
  if (!sameList(a.lamp_channels || [], b.lamp_channels || [])) return false;
  if (a.scatter !== b.scatter || a.scatter_reach !== b.scatter_reach) return false;
  return sameList(a.band_full_umol, b.band_full_umol) && sameList(a.band_centres_nm, b.band_centres_nm);
}

function sameList(a, b) {
  if (!a || !b || a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}
