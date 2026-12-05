// Reading the stream (pure: no DOM, no network). The wire format is described in the module
// docs of crates/reef/src/serve/wire.rs; this page reads protocol 3 only.

export const PROTOCOL = 3;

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

// A binary message: a tag byte, the step as a little-endian u64, then the picture in zlib
// format, left compressed in `body` (a view on `buf`, not a copy).
export function parsePictureHeader(buf) {
  if (buf.byteLength < 9) throw new Error(`a picture message of ${buf.byteLength} bytes has no header`);
  const dv = new DataView(buf);
  return { tag: dv.getUint8(0), step: dv.getBigUint64(1, true), body: new Uint8Array(buf, 9) };
}

// The latest state the stream has sent: hello, the newest frame, and the newest films and
// light pictures (inflated). Pictures are kept whatever step their header holds: the wire
// says the newest picture is the one to show.
export class Tank {
  constructor() {
    this.hello = null;
    this.frame = null;
    this.films = null;
    this.light = null;
    // per cell, row-major: the cell's slot in the films picture, -1 for water
    this.slotOfCell = new Int32Array(0);
    this.slots = 0;
    // the last text message that was neither hello nor frame (e.g. `full`), parsed
    this.other = null;
  }

  // Hello, a frame, films and light all present: there is something to draw.
  get ready() {
    return this.hello !== null && this.frame !== null && this.films !== null && this.light !== null;
  }

  // One text message. Throws ProtocolMismatch when hello names another protocol (and keeps
  // nothing of it).
  onText(json) {
    const m = JSON.parse(json);
    if (m.t === "hello") {
      if (m.protocol !== PROTOCOL) throw new ProtocolMismatch(m.protocol);
      // worked out before anything is kept, so that a malformed hello changes nothing
      const slotOfCell = slotsOf(m.kinds);
      const slots = m.kinds.reduce((n, k) => (k !== 0 ? n + 1 : n), 0);
      const old = this.hello;
      this.hello = m;
      this.slotOfCell = slotOfCell;
      this.slots = slots;
      // A reconnect to the same tank keeps the last pictures on screen until new ones come;
      // a different tank (a restarted server with another layout, seed, lamp or light
      // parameters) drops them, as PerTank drops the scene they were drawn in.
      if (!old || !sameTank(old, m)) {
        this.frame = null;
        this.films = null;
        this.light = null;
      }
      return "hello";
    }
    if (m.t === "frame") {
      this.frame = m;
      return "frame";
    }
    this.other = m;
    return "other";
  }

  // An inflated picture. False, and ignored, without hello, for an unknown tag, or when the
  // length does not fit the tank (16 bands per slot for films, per cell for light).
  onPicture(tag, step, bytes) {
    if (!this.hello) return false;
    const bands = this.hello.band_centres_nm.length;
    if (tag === FILMS) {
      if (bytes.length !== this.slots * bands) return false;
      this.films = bytes;
      return true;
    }
    if (tag === LIGHT) {
      if (bytes.length !== this.hello.width * this.hello.height * bands) return false;
      this.light = bytes;
      return true;
    }
    return false;
  }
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

// The same layout, the same values the picture's colours are worked out from, the same seed
// (the scene's grain) and the same lamp channel names.
function sameTank(a, b) {
  if (a.width !== b.width || a.height !== b.height) return false;
  if ((a.cfg && a.cfg.seed) !== (b.cfg && b.cfg.seed)) return false;
  if (!sameList(a.lamp_channels || [], b.lamp_channels || [])) return false;
  if (a.scatter !== b.scatter || a.scatter_reach !== b.scatter_reach) return false;
  return sameList(a.kinds, b.kinds) && sameList(a.band_full_umol, b.band_full_umol) &&
    sameList(a.band_centres_nm, b.band_centres_nm);
}

function sameList(a, b) {
  if (!a || !b || a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}
