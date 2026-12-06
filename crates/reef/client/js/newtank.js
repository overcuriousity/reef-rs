// A new aquarium: its size, four rockscapes to choose from, and the start of its run-in.
//
// The first part is pure; `NewTank` is the page's. The server draws the rockscapes
// (`api/layout`) and makes the tank (`api/tank/new`); both need the key.

import { failureText } from "./api.js";

// A cell is 0.6 cm; the tank is 54 cm high; what `WorldConfig::validate` takes.
const CELL_CM = 0.6;
const HEIGHT_M = 0.54;
export const LENGTH_CM = [45, 250];
export const DEPTH_CM = [30, 70];

const clamp = (v, [lo, hi]) => Math.min(hi, Math.max(lo, v));

// The tank of `lengthCm` × `depthCm`, both brought into what a tank can have: the cells of
// its length, its depth in metres (whole centimetres) and its litres.
export function sizeOf(lengthCm, depthCm) {
  const length_cells = Math.round(clamp(lengthCm, LENGTH_CM) / CELL_CM);
  const depth_m = Math.round(clamp(depthCm, DEPTH_CM)) / 100;
  const litres = length_cells * (CELL_CM / 100) * HEIGHT_M * depth_m * 1000;
  return { length_cells, depth_m, litres };
}

// Four different seeds, whole numbers below 2^32; `random` gives numbers in [0, 1).
export function fourSeeds(random = Math.random) {
  const seeds = [];
  while (seeds.length < 4) {
    const seed = Math.floor(random() * 2 ** 32);
    if (!seeds.includes(seed)) seeds.push(seed);
  }
  return seeds;
}

// The lines before the start: the tank, and, with a tank living (its tank day `liveDay`,
// else null), that it is archived first.
export function summaryOf(size, liveDay) {
  const lines = [
    `${(size.length_cells * CELL_CM).toFixed(0)} cm long, ${(size.depth_m * 100).toFixed(0)} cm deep, 54 cm high: ` +
      `${size.litres.toFixed(0)} litres.`,
  ];
  if (liveDay !== null && liveDay !== undefined) {
    lines.push(`Your aquarium of tank day ${liveDay} will be archived first.`);
  }
  return lines;
}

// Width to height as "1.78 : 1".
export function ratioText(width, height) {
  return height > 0 ? `${(width / height).toFixed(2)} : 1` : "?";
}

// The front of the tank as it is seen (its length to its 54 cm of height) beside the window's
// own shape (`windowW` × `windowH`), to choose a length that fills the screen.
export function shapeLine(size, windowW, windowH) {
  return `Front ${ratioText(size.length_cells * CELL_CM, HEIGHT_M * 100)}, this window ${ratioText(windowW, windowH)}`;
}

// ---- the page's part ----

// `root`: an element this fills. `api`: the page's Api. `keyNow()`: the key or null.
// `liveDayNow()`: the living tank's day or null. `onStarted(answer)`: the run-in has begun.
export class NewTank {
  constructor(root, api, keyNow, liveDayNow, onStarted, say) {
    this.root = root;
    this.doc = root.ownerDocument;
    this.api = api;
    this.keyNow = keyNow;
    this.liveDayNow = liveDayNow;
    this.onStarted = onStarted;
    this.say = say;
    this.length = 120;
    this.depth = 50;
    this.seeds = [];
    this.chosen = null;
    this.urls = [];
    this.step = 0;
    this.busy = false;
    this.render();
  }

  el(tag, text, attrs = {}) {
    const e = this.doc.createElement(tag);
    if (text !== undefined) e.textContent = text;
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
    return e;
  }

  button(text, onClick, disabled = false) {
    const b = this.el("button", text, { type: "button" });
    b.disabled = disabled;
    b.addEventListener("click", onClick);
    return b;
  }

  get size() {
    return sizeOf(this.length, this.depth);
  }

  go(step) {
    this.step = step;
    if (step === 2 && this.seeds.length === 0) this.draw();
    this.render();
  }

  // Four new rockscapes for the size chosen.
  async draw() {
    const key = this.keyNow();
    if (key === null) return;
    for (const url of this.urls) URL.revokeObjectURL(url);
    this.urls = [];
    this.chosen = null;
    this.seeds = fourSeeds();
    const mine = this.seeds;
    this.render();
    const { length_cells, depth_m } = this.size;
    try {
      const blobs = await Promise.all(this.seeds.map((seed) =>
        this.api.getBlob(`api/layout?length_cells=${length_cells}&depth_m=${depth_m}&seed=${seed}`, key)));
      // others were asked for meanwhile
      if (mine !== this.seeds) return;
      this.urls = blobs.map((b) => URL.createObjectURL(b));
    } catch (err) {
      if (mine === this.seeds) this.say(`the rockscapes could not be drawn: ${err.text || err.message}`, true);
    }
    this.render();
  }

  async start() {
    const key = this.keyNow();
    if (key === null || this.busy || this.chosen === null) return;
    const liveDay = this.liveDayNow();
    if (liveDay !== null) {
      const sure = this.doc.defaultView.confirm(
        `Start a new aquarium?\n\nYour aquarium of tank day ${liveDay} is archived first and can be restored ` +
        "from the list below. The new one then runs in.");
      if (!sure) return this.say("no new aquarium was started");
    }
    this.busy = true;
    this.say("starting...");
    const { length_cells, depth_m } = this.size;
    try {
      const answer = await this.api.post("api/tank/new", { length_cells, depth_m, seed: this.seeds[this.chosen] }, key);
      this.say("the new aquarium has been made; its run-in is under way");
      this.step = 0;
      this.seeds = [];
      this.onStarted(answer);
    } catch (err) {
      this.say(failureText(err), true);
      this.onStarted(null);
    } finally {
      this.busy = false;
      this.render();
    }
  }

  render() {
    const parts = [];
    if (this.step === 0) {
      parts.push(this.button("New aquarium...", () => this.go(1), this.keyNow() === null));
    } else if (this.step === 1) {
      parts.push(this.el("p", "Size (1 of 3)", { class: "note" }));
      const win = this.doc.defaultView;
      const shapeNow = () => shapeLine(this.size, win.innerWidth, win.innerHeight);
      const slider = (label, range, value, set) => {
        const row = this.el("label", `${label} `, { class: "row" });
        const input = this.el("input", undefined, { type: "range", min: range[0], max: range[1], step: 1, value, "aria-label": label });
        input.addEventListener("input", () => {
          set(Number(input.value));
          // the size changed: rockscapes drawn before are of another tank
          this.seeds = [];
          text.textContent = summaryOf(this.size, null)[0];
          shape.textContent = shapeNow();
          outline.style.width = `${this.length * 0.6}px`;
          outline.style.height = `${54 * 0.6}px`;
        });
        row.append(input);
        return row;
      };
      const text = this.el("p", summaryOf(this.size, null)[0]);
      const shape = this.el("p", shapeNow(), { "data-new": "shape" });
      const outline = this.el("div", undefined, { class: "tank-outline", "aria-hidden": "true" });
      outline.style.width = `${this.length * 0.6}px`;
      outline.style.height = `${54 * 0.6}px`;
      parts.push(
        slider("Length in cm", LENGTH_CM, this.length, (v) => (this.length = v)),
        slider("Depth in cm", DEPTH_CM, this.depth, (v) => (this.depth = v)),
        text, shape, outline,
        this.button("Cancel", () => this.go(0)), this.button("Next", () => this.go(2)));
    } else if (this.step === 2) {
      parts.push(this.el("p", "Rockscape (2 of 3)", { class: "note" }));
      const row = this.el("div", undefined, { class: "rockscapes", role: "radiogroup", "aria-label": "Rockscape" });
      this.seeds.forEach((seed, i) => {
        const pick = this.el("button", undefined, { type: "button", role: "radio", "aria-checked": String(this.chosen === i), "data-seed": seed });
        if (this.urls[i]) pick.append(this.el("img", undefined, { src: this.urls[i], alt: `Rockscape ${i + 1}` }));
        else pick.textContent = "drawing...";
        pick.addEventListener("click", () => {
          this.chosen = i;
          this.render();
        });
        row.append(pick);
      });
      parts.push(row, this.button("Four others", () => this.draw()), this.button("Back", () => this.go(1)),
        this.button("Next", () => this.go(3), this.chosen === null));
    } else {
      parts.push(this.el("p", "Start (3 of 3)", { class: "note" }));
      for (const line of summaryOf(this.size, this.liveDayNow())) parts.push(this.el("p", line));
      parts.push(this.button("Back", () => this.go(2)), this.button("Start the run-in", () => this.start(), this.busy));
    }
    this.root.replaceChildren(...parts);
  }
}
