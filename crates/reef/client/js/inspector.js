// The inspector: one strain looked at closely (who it is, where it comes from, what its
// network senses and says now, asked again every second while the panel is open), or, for a
// water cell, the light in it. Everything shown is the server's answer to `api/strain/ID` or
// `api/cell`; nothing is read from the tank's picture.
//
// The server's answer does not name the network's inputs and outputs, so they are numbered
// here in the order the simulation holds them.

import { retryDelayMs } from "./api.js";
import { figure, groupName, tankDay, STEPS_PER_DAY } from "./readouts.js";

const REFRESH_MS = 1000;
// the abilities' names in `api/strain`, in bit order (wire.rs)
const ABILITY_NAMES = ["AerobicHet", "AmmOx", "NitOx", "Denit", "Photo", "NFix", "Graze", "Shell"];
const SVG = "http://www.w3.org/2000/svg";
// the network's drawing, in its own units
const NET_W = 300;
const NET_H = 200;

// The abilities' bit set from their names.
export function abilitiesOf(names) {
  return (names || []).reduce((mask, n) => {
    const bit = ABILITY_NAMES.indexOf(n);
    return bit < 0 ? mask : mask | (1 << bit);
  }, 0);
}

// `root`: the panel (index.html; parts by `data-i`), `api` the page's Api, `frameNow()` the
// newest frame or null, `isLive()` whether the stream is live. A strain is not asked for
// while the tab is hidden or the stream is not live (`wake` takes it up again); after a
// failure the wait doubles up to 30 s (api.js: retryDelayMs).
export class Inspector {
  constructor(root, api, frameNow, isLive = () => true) {
    this.isLive = isLive;
    this.failures = 0;
    this.sleeping = false;
    this.root = root;
    this.doc = root.ownerDocument;
    this.api = api;
    this.frameNow = frameNow;
    this.part = (name) => root.querySelector(`[data-i="${name}"]`);
    // what is shown: a strain's id, or null
    this.strain = null;
    this.timer = null;
    // counts what was opened, so that a late answer for something else is dropped
    this.opened = 0;
    this.part("close").addEventListener("click", () => this.close());
    this.doc.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && !root.hidden) this.close();
    });
  }

  close() {
    this.opened++;
    this.strain = null;
    clearTimeout(this.timer);
    this.root.hidden = true;
  }

  el(tag, text, className) {
    const e = this.doc.createElement(tag);
    if (text !== undefined) e.textContent = text;
    if (className) e.className = className;
    return e;
  }

  // The tab is shown again, or the stream is live again.
  wake() {
    if (!this.sleeping) return;
    this.sleeping = false;
    if (this.strain !== null) this.refresh();
  }

  begin(title) {
    clearTimeout(this.timer);
    this.failures = 0;
    this.sleeping = false;
    this.strain = null;
    this.root.hidden = false;
    this.part("title").textContent = title;
    this.part("note").textContent = "";
    this.part("body").replaceChildren();
    return ++this.opened;
  }

  // A strain, asked again every second while it is shown.
  showStrain(id) {
    this.begin(`Strain ${id}`);
    this.strain = id;
    this.refresh();
  }

  async refresh() {
    const opened = this.opened;
    const id = this.strain;
    if (this.doc.hidden || !this.isLive()) {
      this.sleeping = true;
      return;
    }
    let answer = null;
    let err = null;
    try {
      answer = await this.api.get(`api/strain/${id}`);
    } catch (e) {
      err = e;
    }
    if (opened !== this.opened) return;
    let wait = REFRESH_MS;
    if (answer) {
      this.failures = 0;
      this.part("note").textContent = "";
      try {
        this.renderStrain(answer);
      } catch (e) {
        this.part("note").textContent = `the strain's answer could not be shown: ${e.message}`;
      }
    } else if (err.status === 404) {
      // it stays as it was last seen
      this.part("note").textContent = `strain ${id} is extinct: it died out or was removed`;
      return;
    } else {
      this.failures++;
      wait = retryDelayMs(REFRESH_MS, this.failures, err.retryAfterS);
      this.part("note").textContent = `the strain could not be read: ${err.message}`;
    }
    this.timer = setTimeout(() => this.refresh(), wait);
  }

  renderStrain(a) {
    const frame = this.frameNow();
    const facts = this.el("dl");
    const fact = (name, value) => facts.append(this.el("dt", name), this.el("dd", value));
    fact("group", groupName(abilitiesOf(a.abilities)));
    fact("pigment", String(a.pigment).toLowerCase());
    if (frame) fact("age", `${figure(Math.max(0, frame.step - a.born_step) / STEPS_PER_DAY)} tank days`);
    fact("carbon", `${figure(a.total_c) ?? "no reading"} mol C`);
    fact("in open water", typeof a.open_water_share === "number" ? `${figure(a.open_water_share * 100)} %` : "–");

    const descent = this.el("ol", undefined, "descent");
    descent.dataset.i = "descent";
    for (const d of a.descent || []) {
      descent.append(this.el("li", `strain ${d.id}, born day ${tankDay(d.born_step)} (${groupName(d.abilities)})`));
    }
    descent.append(this.el("li", (a.descent || []).length > 0 ? "a seed strain, there from the start" :
      "this is a seed strain, there from the start"));

    const list = (values) => {
      const ol = this.el("ol", undefined, "numbers");
      for (const v of values || []) ol.append(this.el("li", figure(v) ?? "none"));
      return ol;
    };
    const weights = a.weights || {};
    const flat = [...(weights.w1 || []), ...(weights.w2 || [])].every((row) => row.every((v) => v === 0));
    const stamp = this.el("p", `as of the tank's step ${frame ? frame.step : "?"}`, "note");
    stamp.dataset.i = "stamp";
    stamp.dataset.at = String(Date.now());
    this.part("body").replaceChildren(
      facts,
      this.el("h3", "Line of descent"), descent,
      this.el("h3", "Its network, in the open water now"), this.network(a),
      ...(flat ? [this.el("p", "every weight is zero: it says the same whatever it senses", "note")] : []), stamp,
      this.el("h3", "What it senses (inputs 1 to " + (a.inputs || []).length + ")"), list(a.inputs),
      this.el("h3", "What it says (outputs 1 to " + (a.outputs || []).length + ")"), list(a.outputs),
    );
  }

  // The network: inputs left, the hidden layer, outputs right; a line per weight, blue for a
  // positive and orange for a negative one, stronger with its size; inputs and outputs filled
  // by their value now.
  network(a) {
    const svg = this.doc.createElementNS(SVG, "svg");
    svg.setAttribute("viewBox", `0 0 ${NET_W} ${NET_H}`);
    svg.setAttribute("class", "network");
    svg.dataset.i = "network";
    const w = a.weights || {};
    const [nIn, nHid, nOut] = [(a.inputs || []).length, (w.b1 || []).length, (a.outputs || []).length];
    const at = (n, i) => ((i + 0.5) * NET_H) / Math.max(1, n);
    const xs = [12, NET_W / 2, NET_W - 12];
    let largest = 0;
    for (const row of [...(w.w1 || []), ...(w.w2 || [])]) for (const v of row) largest = Math.max(largest, Math.abs(v));
    const line = (x1, y1, x2, y2, weight) => {
      if (!(Math.abs(weight) > 0)) return;
      const l = this.doc.createElementNS(SVG, "line");
      for (const [k, v] of [["x1", x1], ["y1", y1], ["x2", x2], ["y2", y2]]) l.setAttribute(k, String(v));
      l.setAttribute("stroke", weight > 0 ? "#338ced" : "#e76624");
      l.setAttribute("stroke-opacity", String(Math.round((Math.abs(weight) / largest) * 90) / 100));
      svg.append(l);
    };
    (w.w1 || []).forEach((row, j) => row.forEach((v, i) => line(xs[0], at(nIn, i), xs[1], at(nHid, j), v)));
    (w.w2 || []).forEach((row, k) => row.forEach((v, j) => line(xs[1], at(nHid, j), xs[2], at(nOut, k), v)));
    const node = (layer, x, y, value) => {
      const c = this.doc.createElementNS(SVG, "circle");
      c.setAttribute("cx", String(x));
      c.setAttribute("cy", String(y));
      c.setAttribute("r", "5");
      c.dataset.layer = layer;
      if (value !== undefined) c.setAttribute("fill-opacity", String(Math.min(1, Math.max(0, Math.abs(value)))));
      svg.append(c);
    };
    (a.inputs || []).forEach((v, i) => node("in", xs[0], at(nIn, i), v));
    for (let j = 0; j < nHid; j++) node("hidden", xs[1], at(nHid, j));
    (a.outputs || []).forEach((v, k) => node("out", xs[2], at(nOut, k), v));
    return svg;
  }

  // The strains of a cell as the server lists them (`[{ id, mol_c }]`, densest first), each
  // a button that opens the strain.
  strainList(strains) {
    const ul = this.el("ul", undefined, "legend");
    for (const s of strains) {
      const li = this.el("li");
      const button = this.el("button", `strain ${s.id}: ${figure(s.mol_c) ?? "?"} mol C here`);
      button.type = "button";
      button.addEventListener("click", () => this.showStrain(s.id));
      li.append(button);
      ul.append(li);
    }
    return ul;
  }

  // A cell's sheet: for water the light in it, per band and as PAR; for sand and rock who
  // lives on it and, for rock, in its inside.
  async showCell(x, y) {
    const opened = this.begin(`Cell ${x}, ${y}`);
    let a;
    try {
      a = await this.api.get(`api/cell?x=${x}&y=${y}`);
    } catch (err) {
      if (opened === this.opened) this.part("note").textContent = `the cell could not be read: ${err.message}`;
      return;
    }
    if (opened !== this.opened) return;
    if (a.kind !== "water") {
      const surface = Array.isArray(a.strains) ? a.strains : [];
      const inside = a.inside && Array.isArray(a.inside.strains) ? a.inside.strains : [];
      const parts = [];
      if (surface.length > 0) {
        parts.push(this.el("h3", a.kind === "rock" ? "On the rock's surface" : "In the sand"), this.strainList(surface));
      }
      if (inside.length > 0) parts.push(this.el("h3", "In the rock's inside"), this.strainList(inside));
      if (parts.length === 0) parts.push(this.el("p", `${a.kind}: nothing lives here`));
      else if (a.kind === "rock" && surface.length === 0) parts.unshift(this.el("p", "nothing lives on the rock's surface here"));
      this.part("body").replaceChildren(...parts);
      return;
    }
    const svg = this.doc.createElementNS(SVG, "svg");
    const n = a.light.length;
    svg.setAttribute("viewBox", `0 0 ${n * 10} 60`);
    svg.setAttribute("class", "spectrum");
    const most = Math.max(...a.light, 0);
    a.light.forEach((v, b) => {
      const bar = this.doc.createElementNS(SVG, "rect");
      const h = most > 0 ? (v / most) * 58 : 0;
      bar.setAttribute("x", String(b * 10 + 1));
      bar.setAttribute("y", String(60 - h));
      bar.setAttribute("width", "8");
      bar.setAttribute("height", String(h));
      const title = this.doc.createElementNS(SVG, "title");
      title.textContent = `${a.band_nm[b]} nm: ${figure(v)} µmol photons/m²/s`;
      bar.append(title);
      svg.append(bar);
    });
    this.part("body").replaceChildren(
      this.el("p", "open water"),
      this.el("h3", `Light per band, ${a.band_nm[0]} to ${a.band_nm[n - 1]} nm`), svg,
      this.el("p", most > 0 ? `tallest bar: ${figure(most)} µmol photons/m²/s` : "no light", "note"),
      this.el("p", `PAR ${figure(a.par) ?? "no reading"} µmol photons/m²/s`),
    );
  }
}
