// The layers: the tank seen by one of the simulation's own quantities. With a layer chosen the
// tank's picture is dimmed and the layer's values lie over it in colour: the light, the
// current and the microbes of one kind per environment cell, the corals' reserve and stress
// per colony, where the colony is drawn. The values are the server's (`api/layer/NAME`),
// asked for when a layer is chosen and again every REFRESH_MS while it is shown.
//
// (Until 2026-12-07 a lens followed the pointer and showed the strains of twelve cells. The
// owner: of limited use, and it did not show the corals; a general overlay in its place.)
//
// The first part is pure. `Layers` is the page's.

import { DEPTH, unproject } from "./projection.js";

// The layers, as the server names them, and what the panel calls them.
export const LAYERS = [
  ["light", "Light"],
  ["current", "Current"],
  ["phototrophs", "Phototrophs"],
  ["nitrifiers", "Nitrifiers"],
  ["denitrifiers", "Denitrifiers"],
  ["heterotrophs", "Heterotrophs"],
  ["reserve", "Coral reserve"],
  ["stress", "Coral stress"],
];

// A layer's byte for "nothing to show here" (the server's LAYER_NONE).
export const NONE = 255;
const REFRESH_MS = 5000;
const COLONIES_EVERY_MS = 250;

// The colours from a layer's least value to its largest: dark blue through green to yellow
// (the stops of the viridis map), told apart also by their lightness. A display choice.
const RAMP = [[68, 1, 84], [59, 82, 139], [33, 145, 140], [94, 201, 98], [253, 231, 37]];
// How strongly the tank's picture is darkened under a layer, and how strongly a value's
// colour covers it, of 255. Display choices.
const VEIL = [10, 12, 16, 150];
const COVER = 225;

// The colour of a value `t` of the way from a layer's least to its largest, R, G, B.
export function rampColour(t) {
  const at = Math.min(1, Math.max(0, t)) * (RAMP.length - 1);
  const i = Math.min(RAMP.length - 2, Math.floor(at));
  const f = at - i;
  return RAMP[i].map((v, k) => Math.round(v + (RAMP[i + 1][k] - v) * f));
}

// What a byte of `answer` (0 to 254) stands for, in the answer's unit.
export function valueOf(answer, byte) {
  const t = byte / 254;
  return answer.log ? answer.lo * (answer.hi / answer.lo) ** t : answer.lo + (answer.hi - answer.lo) * t;
}

// A number for the legend: three significant digits, powers of ten where it is very small or
// very large.
export function shownNumber(v) {
  if (v === 0) return "0";
  const a = Math.abs(v);
  return a < 0.001 || a >= 100000 ? v.toExponential(1) : String(Number(v.toPrecision(3)));
}

// The legend's ends: the least and the largest value with the unit.
export function legendOf(answer) {
  return [`${shownNumber(answer.lo)} ${answer.unit}`, `${shownNumber(answer.hi)} ${answer.unit}`];
}

// The picture of a layer over a tank picture of `width` × `height` art pixels, cells of
// `cellPx` art pixels: `{ left, top, w, h, rgba }`. Every pixel is veiled; a cell with a value
// has its colour where the picture draws the rock layer's cell (projection.js). For a layer of colonies, `hits` (the coral scene's hit maps, rock and front:
// colony index + 1 per art pixel, 0 for none) and `ids` (the colonies' ids by index) say
// where each colony is drawn.
export function layerImage(answer, width, height, cellPx, hits = null, ids = []) {
  const rgba = new Uint8ClampedArray(width * height * 4);
  // (the veil on every pixel in one go: four bytes as one number, in the bytes' own order)
  const one = new Uint8ClampedArray(VEIL);
  new Uint32Array(rgba.buffer).fill(new Uint32Array(one.buffer)[0]);
  const put = (p, byte) => {
    const [r, g, b] = rampColour(byte / 254);
    rgba[4 * p] = r;
    rgba[4 * p + 1] = g;
    rgba[4 * p + 2] = b;
    rgba[4 * p + 3] = COVER;
  };
  if (answer.cells) {
    // the cells are the rock layer's: every picture pixel shows the cell drawn there at the
    // rock's depth
    for (let py = 0; py < height; py++) {
      for (let px = 0; px < width; px++) {
        const [x, y] = unproject(width, px + 0.5, py + 0.5, DEPTH.rock);
        const cx = Math.floor(x / cellPx), cy = Math.floor(y / cellPx);
        if (cx < 0 || cy < 0 || cx >= answer.w || cy >= answer.h) continue;
        const byte = answer.cells[cy * answer.w + cx];
        if (byte !== NONE) put(py * width + px, byte);
      }
    }
  } else if (answer.colonies && hits) {
    const byId = new Map(answer.colonies);
    const bytes = ids.map((id) => (byId.has(id) ? byId.get(id) : NONE));
    const [rock, front] = hits;
    for (let p = 0; p < width * height; p++) {
      const col = (front[p] || rock[p]) - 1;
      if (col >= 0 && col < bytes.length && bytes[col] !== NONE) put(p, bytes[col]);
    }
  }
  return { left: 0, top: 0, w: width, h: height, rgba };
}

// Whether a pointer let go at (x, y), client pixels, after going down at `down` ([x, y] or
// null) is a click, not a drag: a drag pans the tank, only a click picks.
export const CLICK_SLOP_PX = 4;
export function isClick(down, x, y) {
  return Boolean(down) && Math.hypot(x - down[0], y - down[1]) <= CLICK_SLOP_PX;
}

// ---- the page's part ----

// `root`: the panel (index.html; parts by `data-l`). `api`: the page's Api. `options`:
// `isLive()` whether the stream is live, `onChange()` called when what is to be drawn changed.
export class Layers {
  constructor(root, api, options = {}) {
    this.root = root;
    this.api = api;
    this.isLive = options.isLive || (() => true);
    this.onChange = options.onChange || (() => {});
    this.doc = root.ownerDocument;
    // the layer chosen, or null; its newest answer, or null
    this.name = null;
    this.answer = null;
    this.timer = null;
    this.kept = null;
    this.reading = false;
    this.open = false;
    const list = this.part("list");
    for (const [name, label] of LAYERS) {
      const b = this.doc.createElement("button");
      b.type = "button";
      b.textContent = label;
      b.dataset.layer = name;
      b.setAttribute("aria-pressed", "false");
      b.addEventListener("click", () => this.choose(this.name === name ? null : name));
      list.append(b);
    }
    const ramp = this.part("ramp");
    ramp.style.background = `linear-gradient(to right, ${[0, 0.25, 0.5, 0.75, 1].map((t) => `rgb(${rampColour(t).join()})`).join()})`;
    this.show();
  }

  part(name) {
    return this.root.querySelector(`[data-l="${name}"]`);
  }

  // The panel was opened or closed: closed, no layer is shown.
  setOpen(open) {
    this.open = open;
    if (!open) this.choose(null);
  }

  // Layer `name` is shown from now on, or none (null).
  choose(name) {
    this.name = name;
    this.answer = null;
    clearTimeout(this.timer);
    this.timer = null;
    this.show();
    this.onChange();
    if (name !== null) this.read();
  }

  // The stream is live again: a layer shown is read anew.
  wake() {
    if (this.name !== null && this.timer === null && !this.reading) this.read();
  }

  async read() {
    const name = this.name;
    clearTimeout(this.timer);
    this.timer = null;
    let answer = null;
    let failed = "";
    // (nothing is asked for a page nobody sees, or while a question is still out)
    if (this.reading) return;
    if (this.isLive() && !this.doc.hidden) {
      this.reading = true;
      try {
        answer = await this.api.get(`api/layer/${name}`);
      } catch (err) {
        failed = err.text || err.message || "no answer";
      }
      this.reading = false;
    }
    // (another layer, or none, was chosen meanwhile: that one is read now)
    if (this.name !== name) {
      if (this.name !== null && this.timer === null) this.read();
      return;
    }
    if (answer) {
      this.answer = answer;
      this.onChange();
    }
    this.show(failed);
    this.timer = setTimeout(() => this.read(), REFRESH_MS);
  }

  show(failed = "") {
    for (const b of this.part("list").children) b.setAttribute("aria-pressed", String(b.dataset.layer === this.name));
    const legend = this.part("legend");
    legend.hidden = this.answer === null;
    if (this.answer) {
      const [lo, hi] = legendOf(this.answer);
      this.part("lo").textContent = lo;
      this.part("hi").textContent = hi;
    }
    this.part("note").textContent = failed ? `not read: ${failed}` : "";
  }

  // The picture to lay over the tank, or null: for a tank picture of `width` × `height` art
  // pixels with cells of `cellPx`, the coral scene's hit maps and the colonies' ids by index.
  image(width, height, cellPx, hits, ids) {
    if (this.name === null || this.answer === null) return null;
    // a layer of cells changes only with its answer: its picture is kept
    const kept = this.kept;
    // and a layer of colonies is drawn anew a few times a second, not with every frame the
    // corals move in
    const now = Date.now();
    const fresh = kept && kept.answer === this.answer && kept.width === width && kept.height === height &&
      (this.answer.cells || now - kept.at < COLONIES_EVERY_MS);
    if (fresh) return kept.image;
    const image = layerImage(this.answer, width, height, cellPx, hits, ids);
    this.kept = { answer: this.answer, width, height, image, at: now };
    return image;
  }
}

// The rock layer's environment cell drawn at the picture's art pixel (`px`, `py`), for a
// picture `width` art pixels wide and cells of `cellPx`: `{ x, y }`, whole, not checked
// against the tank's size.
export function cellUnder(width, cellPx, px, py) {
  const [x, y] = unproject(width, px, py, DEPTH.rock);
  return { x: Math.floor(x / cellPx), y: Math.floor(y / cellPx) };
}
