// The lens: who lives where, looked at closely. A round window of LENS_CELLS cells follows
// the pointer over the tank, drawn magnified beside it: each sand cell and rock surface in
// the colours of its densest strains. It reads the server's answer to `api/lens` (the
// simulation's own strains per cell), never the tank's picture.
//
// The first part is pure. `Lens` is the page's: it asks for its region when the pointer has
// rested REST_MS, and again every AGAIN_MS while it rests, through the page's Api.
// A click on the tank (not a drag) picks the cell under the pointer, the lens's centre.

import { retryDelayMs } from "./api.js";

// The lens is 72 mm across: 12 cells of 6 mm.
export const LENS_CELLS = 12;
// how many times larger than on the tank a cell is drawn in the lens
export const LENS_MAGNIFIED = 4;
const REST_MS = 150;
const AGAIN_MS = 1000;
// the tank's height in cells (the wire's fixed height)
const TANK_H_CELLS = 90;

// Device pixels per cell in the glass, for cells of `cellPx` art pixels and the view's
// `layout` (fit.js): LENS_MAGNIFIED times a cell at the fitted size (`base`), so the glass
// keeps its size when the tank is zoomed.
export function lensCellPx(cellPx, layout) {
  return cellPx * layout.base * LENS_MAGNIFIED;
}

// A sand cell or rock surface where nothing lives. A display choice.
export const EMPTY_GREY = [38, 38, 38];

// The carbon in a cell, mol C, drawn at the least and at full brightness; between them the
// brightness goes by the logarithm. A display choice (a film of the young reference tank
// holds about 1e-6 mol C per cell).
const DIM_MOL_C = 1e-9;
const FULL_MOL_C = 1e-4;
const LEAST_BRIGHTNESS = 0.35;

// A strain's colour, R, G, B: the hue from its id by the golden angle, so that a strain keeps
// its colour for life and across reloads and ids close together lie far apart; three
// lightnesses in turn tell apart the hues that come close.
export function strainColour(id) {
  const hue = ((id * 137.50776405) % 360) / 60;
  const light = [0.5, 0.66, 0.38][id % 3];
  const chroma = (1 - Math.abs(2 * light - 1)) * 0.75;
  const x = chroma * (1 - Math.abs((hue % 2) - 1));
  const [r, g, b] = [[chroma, x, 0], [x, chroma, 0], [0, chroma, x], [0, x, chroma], [x, 0, chroma], [chroma, 0, x]][
    Math.floor(hue) % 6];
  const m = light - chroma / 2;
  return [r, g, b].map((v) => Math.round((v + m) * 255));
}

// The region of the lens around a cell: LENS_CELLS × LENS_CELLS cells centred on it, clipped
// to the tank.
export function regionFor(cellX, cellY, tankW, tankH = TANK_H_CELLS) {
  const half = LENS_CELLS / 2;
  const x = Math.max(0, cellX - half);
  const y = Math.max(0, cellY - half);
  return { x, y, w: Math.min(tankW, cellX + half) - x, h: Math.min(tankH, cellY + half) - y };
}

// How many picture points a cell has along and down in the glass: its densest strains share
// them. A display choice.
export const LENS_SUB = 4;
// The order in which a cell's points are given out (an ordered scatter, so that two strains
// in one cell read as a mix and not as two halves).
const SCATTER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

// The answer of `api/lens` as a picture of LENS_SUB × LENS_SUB points a cell, R, G, B, A per
// point, row-major: water transparent, a cell where nothing lives EMPTY_GREY, any other
// shared by its densest strains (those the answer names, up to three) by their carbon there,
// each at least one point, each in its own colour, brighter with the logarithm of its carbon.
// (Until 2026-12-07 a cell had the colour of its densest strain alone, and a phototroph that
// came second on every cell of the rock's face was not to be seen there.)
export function paintRegion(answer, out) {
  const cells = answer.cells;
  const span = Math.log(FULL_MOL_C / DIM_MOL_C);
  const points = LENS_SUB * LENS_SUB;
  const wide = answer.w * LENS_SUB;
  const of = new Array(points);
  for (let i = 0; i < cells.length; i++) {
    const cell = cells[i];
    const alpha = cell === null ? 0 : 255;
    if (cell === null || cell.length === 0) of.fill(cell === null ? [0, 0, 0] : EMPTY_GREY);
    else {
      const total = cell.reduce((n, [, molC]) => n + molC, 0);
      // the later strains' points first, at least one each; the densest has the rest
      let given = 0;
      for (let k = cell.length - 1; k >= 0; k--) {
        const [id, molC] = cell[k];
        const n = k === 0 ? points - given : Math.min(points - given - k, Math.max(1, Math.round((points * molC) / total)));
        const t = Math.min(1, Math.max(0, Math.log(molC / DIM_MOL_C) / span));
        const brightness = LEAST_BRIGHTNESS + (1 - LEAST_BRIGHTNESS) * t;
        const rgb = strainColour(id).map((v) => Math.round(v * brightness));
        for (let r = given; r < given + n; r++) of[r] = rgb;
        given += n;
      }
    }
    const x0 = (i % answer.w) * LENS_SUB;
    const y0 = Math.floor(i / answer.w) * LENS_SUB;
    for (let q = 0; q < points; q++) {
      const rgb = of[SCATTER[q]];
      const at = 4 * ((y0 + Math.floor(q / LENS_SUB)) * wide + x0 + (q % LENS_SUB));
      out[at] = rgb[0];
      out[at + 1] = rgb[1];
      out[at + 2] = rgb[2];
      out[at + 3] = alpha;
    }
  }
}

// The strains an answer names, `{ id, molC }` with their carbon in the cells of the region
// (of each cell's three densest), most first.
export function strainsInView(answer) {
  const sum = new Map();
  for (const cell of answer.cells || []) {
    for (const [id, molC] of cell || []) sum.set(id, (sum.get(id) || 0) + molC);
  }
  return [...sum].map(([id, molC]) => ({ id, molC })).sort((a, b) => b.molC - a.molC || a.id - b.id);
}

// Whether a pointer let go at (x, y), client pixels, after going down at `down` ([x, y] or
// null) is a click, not a drag: a drag pans the tank, only a click picks.
export const CLICK_SLOP_PX = 4;
export function isClick(down, x, y) {
  return Boolean(down) && Math.hypot(x - down[0], y - down[1]) <= CLICK_SLOP_PX;
}

// ---- the page's part ----

function sameCell(a, b) {
  return Boolean(a) && Boolean(b) && a.x === b.x && a.y === b.y;
}

// `options`: `canvas` (the tank's), `view` (view.js: `cellAt`, `layout`, `dpr`, `driftHeld`),
// `api`, `glass` (the lens's own canvas), `legend` (a list element), `groupOf(id)` (the name of
// a strain's group from the newest frame, or ""), `isLive()` (the stream is live),
// `onPick({ x, y, strain })` (a click: the cell and its densest strain's id, null when the
// lens knows of none there).
//
// While the lens is on the tank does not drift (view.driftHeld), so what the glass shows stays
// under the pointer; a drag still pans, so the pointer's cell is worked out anew from its
// place whenever it is used, and an answer is drawn only while the pointer is on the cell it
// was asked for. Nothing is asked while the tab is hidden or the stream is not live (`wake`
// takes it up again); after a failure the wait doubles up to 30 s (api.js: retryDelayMs).
export class Lens {
  constructor(options) {
    Object.assign(this, options);
    this.on = false;
    this.doc = this.canvas.ownerDocument;
    this.ctx = this.glass.getContext("2d");
    this.small = this.doc.createElement("canvas");
    // the pointer's place (client pixels), the cell last seen under it, the last answer
    this.pointer = null;
    this.cell = null;
    this.answer = null;
    this.timer = null;
    this.asking = false;
    this.failures = 0;
    // asking stopped because the tab is hidden or the stream is not live
    this.sleeping = false;
    this.down = null;
    this.canvas.addEventListener("pointermove", (e) => this.moved(e));
    this.canvas.addEventListener("pointerleave", () => this.away());
    this.canvas.addEventListener("pointerdown", (e) => (this.down = [e.clientX, e.clientY]));
    this.canvas.addEventListener("click", (e) => this.clicked(e));
    this.legend.addEventListener("click", (e) => {
      const item = e.target.closest("[data-strain]");
      if (item) this.onPick({ strain: Number(item.dataset.strain) });
    });
  }

  setOn(on) {
    this.on = on;
    this.view.driftHeld = on;
    if (!on) this.away();
  }

  away() {
    clearTimeout(this.timer);
    this.timer = null;
    this.pointer = null;
    this.cell = null;
    this.glass.hidden = true;
  }

  // The cell under the pointer now (the tank may have been dragged since it moved).
  current() {
    return this.pointer ? this.view.cellAt(this.pointer[0], this.pointer[1]) : null;
  }

  schedule(ms) {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.timer = null;
      this.ask();
    }, ms);
  }

  // The tab is shown again, or the stream is live again.
  wake() {
    if (!this.sleeping) return;
    this.sleeping = false;
    if (this.on && this.pointer) this.schedule(REST_MS);
  }

  moved(e) {
    if (!this.on) return;
    this.pointer = [e.clientX, e.clientY];
    const cell = this.current();
    if (!cell) return this.away();
    const same = sameCell(cell, this.cell);
    this.cell = cell;
    this.place();
    if (same) return;
    // the glass is cleared until the new cell's answer has come
    this.draw();
    this.schedule(REST_MS);
  }

  async ask() {
    const cell = this.current();
    if (!this.on || !cell || this.asking) return;
    if (this.doc.hidden || !this.isLive()) {
      this.sleeping = true;
      return;
    }
    this.cell = cell;
    this.asking = true;
    const r = regionFor(cell.x, cell.y, cell.tankW);
    let answer = null;
    let wait = AGAIN_MS;
    try {
      answer = await this.api.get(`api/lens?x=${r.x}&y=${r.y}&w=${r.w}&h=${r.h}`);
      this.failures = 0;
    } catch (err) {
      this.failures++;
      wait = retryDelayMs(AGAIN_MS, this.failures, err.retryAfterS);
      this.legend.replaceChildren(Object.assign(this.doc.createElement("li"), {
        textContent: `Lens: not filled (${err.message})`,
      }));
    }
    this.asking = false;
    const now = this.current();
    if (!this.on || !now) return;
    const stayed = sameCell(now, cell);
    if (answer && stayed) this.answer = { ...answer, centre: cell };
    this.draw();
    // once a second while the pointer rests; after the rest when it has moved on; later
    // after a failure
    this.schedule(answer && !stayed ? REST_MS : wait);
  }

  // The glass beside the pointer, each cell LENS_MAGNIFIED times as large as on the tank at
  // the fitted size, in whole device pixels.
  place() {
    const perCell = lensCellPx(this.view.scene.cellPx, this.view.layout);
    const size = LENS_CELLS * perCell;
    const css = size / this.view.dpr;
    if (this.glass.width !== size) {
      this.glass.width = size;
      this.glass.height = size;
      this.glass.style.width = `${css}px`;
      this.glass.style.height = `${css}px`;
    }
    const [px, py] = this.pointer;
    const gap = 16;
    const left = px + gap + css <= window.innerWidth ? px + gap : px - gap - css;
    const top = Math.min(Math.max(0, py - css / 2), Math.max(0, window.innerHeight - css));
    this.glass.style.left = `${Math.max(0, left)}px`;
    this.glass.style.top = `${top}px`;
    this.glass.hidden = false;
  }

  // The last answer in the glass, if the pointer is on the cell it was asked for; an empty
  // glass otherwise.
  draw() {
    const a = this.answer;
    if (this.glass.hidden) return;
    const ctx = this.ctx;
    ctx.clearRect(0, 0, this.glass.width, this.glass.height);
    if (!a || !sameCell(a.centre, this.current())) {
      this.glass.dataset.filled = "0";
      return;
    }
    const perCell = this.glass.width / LENS_CELLS;
    this.small.width = a.w * LENS_SUB;
    this.small.height = a.h * LENS_SUB;
    const image = new ImageData(a.w * LENS_SUB, a.h * LENS_SUB);
    paintRegion(a, image.data);
    this.small.getContext("2d").putImageData(image, 0, 0);
    ctx.imageSmoothingEnabled = false;
    // the region as clipped lies where its cells are around the centre
    const half = LENS_CELLS / 2;
    const ox = (a.x - (a.centre.x - half)) * perCell;
    const oy = (a.y - (a.centre.y - half)) * perCell;
    ctx.drawImage(this.small, 0, 0, a.w * LENS_SUB, a.h * LENS_SUB, ox, oy, a.w * perCell, a.h * perCell);
    // the cell a click picks
    ctx.strokeStyle = "#fff";
    ctx.lineWidth = Math.max(1, Math.round(perCell / 8));
    ctx.strokeRect(half * perCell, half * perCell, perCell, perCell);
    this.glass.dataset.filled = String(a.cells.filter((c) => c !== null && c.length > 0).length);

    const items = strainsInView(a).map((s) => {
      const li = this.doc.createElement("li");
      const button = this.doc.createElement("button");
      button.type = "button";
      button.dataset.strain = String(s.id);
      const swatch = this.doc.createElement("span");
      swatch.className = "swatch";
      swatch.style.background = `rgb(${strainColour(s.id).join(",")})`;
      const group = this.groupOf(s.id);
      button.append(swatch, ` strain ${s.id}${group ? `: ${group}` : ""}`);
      li.append(button);
      return li;
    });
    if (items.length === 0) {
      items.push(Object.assign(this.doc.createElement("li"), { textContent: "nothing lives in view", className: "none" }));
    }
    this.legend.replaceChildren(...items);
  }

  clicked(e) {
    if (!this.on || !isClick(this.down, e.clientX, e.clientY)) return;
    const cell = this.view.cellAt(e.clientX, e.clientY);
    if (!cell) return;
    let strain = null;
    const a = this.answer;
    if (a && cell.x >= a.x && cell.x < a.x + a.w && cell.y >= a.y && cell.y < a.y + a.h) {
      const here = a.cells[(cell.y - a.y) * a.w + (cell.x - a.x)];
      if (here && here.length > 0) strain = here[0][0];
    }
    this.onPick({ x: cell.x, y: cell.y, strain });
  }
}
