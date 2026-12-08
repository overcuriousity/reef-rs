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
export const COVER = 225;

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

// The picture of a layer over the picture of `scene` (scene.js: its `width` × `height` art
// pixels): `{ left, top, w, h, rgba }`. Every pixel is veiled; a cell with a value has its colour
// where the picture draws that cell of the rock layer (the scene's `cellIndexAt`: per art pixel
// the cell's index, -1 for none), so the bed's sand lies on the drawn bed and the rock on the
// rock. Where the picture draws the front layer's sand (the scene's `frontIndexAt`: the bed in
// front of the rock and the cut) and the answer has the front layer's values (`front`, one byte
// per cell like `cells`), those are shown there instead. An answer for a grid of another size
// than the scene's (`cellsWide` × `cellsHigh`) colours nothing.
// For a layer of colonies, `hits` (the coral scene's hit maps, rock and front: colony index + 1
// per art pixel, 0 for none) and `ids` (the colonies' ids by index) say where each colony is drawn.
export function layerImage(answer, scene, hits = null, ids = []) {
  const { width, height, cellIndexAt, frontIndexAt } = scene;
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
  if (answer.cells && cellIndexAt && answer.w === scene.cellsWide && answer.h === scene.cellsHigh) {
    const front = answer.front && frontIndexAt && answer.front.length === answer.cells.length ? answer.front : null;
    for (let p = 0; p < width * height; p++) {
      const f = front ? frontIndexAt[p] : -1;
      const values = f >= 0 ? front : answer.cells;
      const i = f >= 0 ? f : cellIndexAt[p];
      if (i < 0 || i >= values.length) continue;
      const byte = values[i];
      if (byte !== NONE) put(p, byte);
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

  // The picture to lay over the tank, or null: for the picture of `scene` (its size and its cell
  // map), the coral scene's hit maps and the colonies' ids by index.
  image(scene, hits, ids) {
    const { width, height } = scene;
    if (this.name === null || this.answer === null) return null;
    // a layer of cells changes only with its answer: its picture is kept
    const kept = this.kept;
    // and a layer of colonies is drawn anew a few times a second, not with every frame the
    // corals move in
    const now = Date.now();
    // (a cell layer's picture is drawn anew when the scene's cell map is: the rock changed)
    const fresh = kept && kept.answer === this.answer && kept.width === width && kept.height === height &&
      (this.answer.cells ? kept.maps === scene.cellMaps : now - kept.at < COLONIES_EVERY_MS);
    if (fresh) return kept.image;
    const image = layerImage(this.answer, scene, hits, ids);
    this.kept = { answer: this.answer, width, height, maps: scene.cellMaps, image, at: now };
    return image;
  }
}

// The rock layer's environment cell drawn at the picture's art pixel (`px`, `py`) of `scene`:
// `{ x, y }`, or null where none is drawn (scene.js: cellAt).
export function cellUnder(scene, px, py) {
  return scene.cellAt(px, py);
}
