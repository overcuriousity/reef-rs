// Reading the stream (pure: no DOM, no network). The wire format is described in the module
// docs of crates/reef/src/serve/wire.rs; this page reads protocol 2 only.

export const PROTOCOL = 2;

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
      const old = this.hello;
      this.hello = m;
      this.slotOfCell = slotsOf(m.kinds);
      this.slots = m.kinds.reduce((n, k) => (k !== 0 ? n + 1 : n), 0);
      // A reconnect to the same tank keeps the last pictures on screen until new ones come;
      // a different tank (a restarted server with another layout) drops them.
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

// Per cell, the index of the cell among the cells that are not water (kind 0), counted in
// row-major order; -1 for water.
function slotsOf(kinds) {
  const out = new Int32Array(kinds.length);
  let next = 0;
  for (let i = 0; i < kinds.length; i++) out[i] = kinds[i] !== 0 ? next++ : -1;
  return out;
}

function sameTank(a, b) {
  if (a.width !== b.width || a.height !== b.height || a.kinds.length !== b.kinds.length) return false;
  for (let i = 0; i < a.kinds.length; i++) if (a.kinds[i] !== b.kinds[i]) return false;
  return true;
}
