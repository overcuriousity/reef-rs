// The shop: a card for every coral species and colour form, with what it needs and whether
// the tank has places for it. A key holder places a frag by dragging its card into the tank
// (design 6.1): the shop slides away, the frag at its true size snaps to the nearest place
// where it can stand (the server's `api/species/NAME/fit`), a short label beside it gives the
// verdict, and letting go sets it there (`AddCoral`). Letting go outside the tank, or Escape,
// cancels. Desktop only.
//
// The first part is pure; `Shop` is the page's.

import { ART_OF_SPECIES } from "./coralscene.js";
import { ghostShape } from "./ghost.js";
import { DEPTH, unproject } from "./projection.js";

const round = (v) => String(Math.round(v));

// One card per species and colour form from the answers of `api/species/NAME`:
// `{ species, form, title, latin, origin, needs, fitLine, stock, portrait }`. `needs` are
// sentences; `fitLine` says how many places of the tank suit the species now, or why none
// does; `portrait` is the picture's file name in the shop's folder (null without art).
export function cardsOf(answers) {
  return answers.flatMap((a) => {
    const n = a.needs || {};
    const needs = [
      n.par_min == null ? "Light: none suffices" : `Light: ≥ ${round(n.par_min)} µmol` +
        (n.par_stress == null ? "" : `; stress > ${round(n.par_stress)}`),
      n.flow_min == null ? "Current: none suffices" : `Current: ≥ ${n.flow_min.toFixed(2)} m/s`,
      `Temperature: ≤ ${n.temp_max_c} °C`,
      `Food: ${(n.feeds_on || []).join(" and ") || "what the water holds"}`,
    ];
    const p = a.places || {};
    const fitLine = p.both > 0 ? `Places: ${p.both}` :
      `Places: 0 (${
        !(p.standable > 0) ? "no footing" :
          !(p.lit > 0) ? "light" :
            !(p.swept > 0) ? "current" : "light and current"})`;
    const art = ART_OF_SPECIES[a.name];
    return (a.forms || []).map((f) => ({
      species: a.name,
      form: f.name,
      title: `${a.latin}, ${f.name}`,
      latin: a.latin,
      origin: a.origin,
      needs,
      fitLine,
      stock: typeof a.stock === "number" ? a.stock : 0,
      // (a soft coral's frag is a short stalk: the grey frag shown before the first fit)
      soft: a.plan === "SoftStalked" || art === "xenia",
      portrait: art ? `${art}_${f.name}_portrait.png` : null,
    }));
  });
}

// The network a frag comes with: one of the species' `stock` starter networks, by `random`
// (numbers in [0, 1)); a species without a stock gets the network that has learnt nothing.
export function brainOf(stock, random = Math.random) {
  if (!(stock > 0)) return "Naive";
  return { Stock: Math.min(stock - 1, Math.floor(random() * stock)) };
}

// The verdict beside the frag being placed, in a few words, from the server's fit: the light
// and the current at the snapped place ("light good, current weak"), or "no room here" when
// nothing snapped.
const LEVEL_WORD = { "too little": "weak", ok: "good", "too much": "too strong" };
export function verdictWords(fit) {
  if (!fit || !fit.snapped || !fit.can_place) return "no room here";
  const word = (level) => LEVEL_WORD[level] || level;
  return `light ${word(fit.light)}, current ${word(fit.flow)}`;
}

// Art pixels per fine cell (1.5 mm art pixels, 3 mm fine cells).
const FINE_PX = 2;

// Which layer and fine cell the picture's art pixel (`px`, `py`) means for a frag (design
// 6.1, "the frag goes where it is seen"), in `scene` (scene.js: `faceAt`, `bedY`, `height`)
// of a tank `tankW` art pixels long: over the bed (its top or the cut), the front layer on
// the bed's top; over the rock's drawn face, the front layer in front of the rock, at the
// fine cell drawn there at the front layer's depth (a front frag may hold on to the rock
// behind it); over open water, the rock layer at the fine cell drawn there at the rock's
// depth. `{ layer: "rock" | "front", x, y }` inside the tank, or null outside the picture.
export function placeUnder(scene, tankW, px, py) {
  const face = scene.faceAt(px, py);
  if (face === null) return null;
  const fx = (x) => Math.min(Math.floor(tankW / FINE_PX) - 1, Math.max(0, Math.floor(x / FINE_PX)));
  const fy = (y) => Math.min(Math.floor(scene.height / FINE_PX) - 1, Math.max(0, Math.floor(y / FINE_PX)));
  if (face === "water") {
    const [x, y] = unproject(tankW, px, py, DEPTH.rock);
    return { layer: "rock", x: fx(x), y: fy(y) };
  }
  const [x, y] = unproject(tankW, px, py, DEPTH.front);
  // on the bed: the fine row just above its top
  if (face === "bed") return { layer: "front", x: fx(x), y: fy(Math.ceil(scene.bedY(x) / FINE_PX) * FINE_PX - 1) };
  return { layer: "front", x: fx(x), y: fy(y) };
}

// The command that sets a frag of `card` at `place` (`{ layer: "rock" | "front", x, y }`).
export function addCoralOf(card, place, brain) {
  return {
    AddCoral: {
      species: card.species,
      form: card.form,
      brain,
      layer: place.layer === "front" ? "Front" : "Rock",
      x: place.x,
      y: place.y,
    },
  };
}

const samePlace = (a, b) => a !== null && b !== null && a.species === b.species && a.layer === b.layer && a.x === b.x && a.y === b.y;

// Asks the fit of the place a frag is over, one question at a time and at most one every
// `gapMs`; the answer for a place the frag has left is dropped. `ask(place)` resolves with
// the server's fit; `onFit(place, fit)` is told (fit null when the question failed).
export class DragFit {
  constructor(ask, onFit, options = {}) {
    this.ask = ask;
    this.onFit = onFit;
    this.gapMs = options.gapMs ?? 250;
    this.now = options.now || (() => performance.now());
    this.later = options.setTimeout || ((fn, ms) => globalThis.setTimeout(fn, ms));
    this.want = null;
    this.asked = null;
    this.asking = false;
    this.waiting = false;
    this.lastSent = -Infinity;
  }

  // The frag is over `place` now (`{ species, layer, x, y }`), or over none (null).
  at(place) {
    this.want = place;
    if (place === null) this.asked = null;
    this.pump();
  }

  pump() {
    if (this.asking || this.waiting || this.want === null || samePlace(this.want, this.asked)) return;
    const wait = this.lastSent + this.gapMs - this.now();
    if (wait > 0) {
      this.waiting = true;
      this.later(() => {
        this.waiting = false;
        this.pump();
      }, wait);
      return;
    }
    const place = this.want;
    this.asked = place;
    this.asking = true;
    this.lastSent = this.now();
    const done = (fit) => {
      this.asking = false;
      if (samePlace(place, this.want)) this.onFit(place, fit);
      this.pump();
    };
    this.ask(place).then(done, () => done(null));
  }
}

// ---- the page's part ----

// How far the pointer moves on a card before the press becomes a drag, CSS pixels. Source:
// the plan's Task 20.
export const DRAG_START_PX = 4;

// How long the label stays after a drop that set nothing, milliseconds. Display choice.
const LABEL_STAYS_MS = 4000;

// `root`: the panel (index.html; parts by `data-shop`). `api`: the page's Api. `shop`: the
// URL of the shop's pictures. `keyNow()`: the key or null. `tankNow()`: what the page shows:
// `{ artAt(clientX, clientY), placeOf(art), hold(on), live, ghost(shape, form) }`, or null
// without a tank. `placeOf` turns the picture's art pixel into a place (placeUnder); `hold`
// keeps the view from drifting while a frag is being placed, so the place judged is the place
// it is set at; `ghost` draws the frag being placed (ghost.js: ghostShape; null: none).
// `options`: `gapMs` between the fit's questions, and `now`, `setTimeout` for tests.
export class Shop {
  constructor(root, api, shop, keyNow, tankNow, options = {}) {
    this.root = root;
    this.doc = root.ownerDocument;
    this.api = api;
    this.shop = shop;
    this.keyNow = keyNow;
    this.tankNow = tankNow;
    this.later = options.setTimeout || ((fn, ms) => globalThis.setTimeout(fn, ms));
    this.part = (name) => root.querySelector(`[data-shop="${name}"]`);
    this.cards = [];
    this.open = false;
    // told of an accepted placing, and of every refusal (main.js: the advice, the key)
    this.onAccepted = () => {};
    this.onRefused = () => {};
    this.busy = false;
    // the frag being placed: its card, the place under the pointer, the newest fit there,
    // and the last fit that snapped (the grey frag's shape); null when none is
    this.drag = null;
    // the label beside the frag, or null
    this.label = null;
    this.fit = new DragFit(
      (p) => this.api.fit(p.species, p.layer, p.x, p.y),
      (place, fit) => this.fitCame(fit, place),
      { gapMs: options.gapMs, now: options.now, setTimeout: options.setTimeout });
    // (before the menu's and the inspector's: Escape while placing ends the placing only)
    this.doc.addEventListener("keydown", (e) => {
      if (e.key !== "Escape" || !this.drag) return;
      if (e.stopImmediatePropagation) e.stopImmediatePropagation();
      this.cancel();
    }, true);
  }

  // Whether a frag is being placed.
  get placing() {
    return this.drag !== null;
  }

  el(tag, text, attrs = {}) {
    const e = this.doc.createElement(tag);
    if (text !== undefined) e.textContent = text;
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
    return e;
  }

  say(text, bad = false) {
    const result = this.part("result");
    result.textContent = text;
    result.classList.toggle("bad", Boolean(bad));
  }

  setOpen(open) {
    this.open = open;
    if (!open && this.drag) this.cancel();
    if (open) this.read();
  }

  // The view stands still while a frag is being placed.
  hold(on) {
    const tank = this.tankNow();
    if (tank) tank.hold(on);
  }

  // The key was accepted or forgotten: the cards can or cannot be dragged.
  keyChanged() {
    if (this.drag && this.keyNow() === null) this.cancel();
    if (this.open) this.render();
  }

  async read() {
    if (!this.tankNow()) {
      this.cards = [];
      this.part("note").textContent = "No aquarium.";
      this.part("cards").replaceChildren();
      return;
    }
    try {
      const list = await this.api.get("api/species");
      const answers = [];
      for (const s of list) answers.push(await this.api.get(`api/species/${encodeURIComponent(s.name)}`));
      this.cards = cardsOf(answers);
    } catch (err) {
      this.part("note").textContent = `not read: ${err.text || err.message}`;
      return;
    }
    this.render();
  }

  render() {
    // (a card being dragged holds the pointer: the cards are rebuilt when it is let go)
    if (this.drag) {
      this.renderDue = true;
      return;
    }
    this.renderDue = false;
    const keyed = this.keyNow() !== null;
    this.part("note").textContent = "";
    this.part("cards").replaceChildren(...this.cards.map((card) => {
      const article = this.el("article", undefined, { class: keyed ? "card draggable" : "card", "data-species": card.species,
        "data-form": card.form });
      if (card.portrait) {
        const img = this.el("img", undefined, { src: `${this.shop}${card.portrait}`, alt: card.title, draggable: "false" });
        article.append(img);
      }
      article.append(this.el("h3", card.title), this.el("p", card.origin, { class: "note" }));
      const needs = this.el("ul");
      for (const n of card.needs) needs.append(this.el("li", n));
      article.append(needs, this.el("p", card.fitLine, { class: "fit" }));
      if (keyed) article.addEventListener("pointerdown", (e) => this.press(card, article, e));
      return article;
    }));
  }

  // A press on a card: it becomes a drag once the pointer has moved DRAG_START_PX; a press
  // without that is nothing.
  press(card, el, down) {
    if (down.button !== 0 || down.isPrimary === false || this.busy || this.drag || this.keyNow() === null) return;
    // (no text selection and no picture dragged by the browser)
    down.preventDefault();
    const id = down.pointerId;
    el.setPointerCapture(id);
    let started = false;
    const move = (e) => {
      if (e.pointerId !== id) return;
      if (!started) {
        if (Math.hypot(e.clientX - down.clientX, e.clientY - down.clientY) < DRAG_START_PX) return;
        started = true;
        this.begin(card);
      }
      if (this.drag && this.drag.card === card) this.moveTo(e.clientX, e.clientY);
    };
    const end = (e) => {
      if (e.pointerId !== id) return;
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", end);
      el.removeEventListener("pointercancel", end);
      el.removeEventListener("lostpointercapture", end);
      // (Escape may have ended it already)
      if (!started || !this.drag || this.drag.card !== card) return;
      if (e.type === "pointerup") this.drop(e.clientX, e.clientY);
      else this.cancel();
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", end);
    el.addEventListener("pointercancel", end);
    // the capture can end without either (the browser takes the pointer away)
    el.addEventListener("lostpointercapture", end);
  }

  // Placing begins: the shop slides away, the tank stands still.
  begin(card) {
    this.drag = { card, place: null, fit: null, judged: null, last: null };
    this.root.classList.add("away");
    this.hold(true);
    this.dropLabel();
    this.label = this.el("p", "", { class: "ghost-label", role: "status" });
    this.label.hidden = true;
    this.doc.body.append(this.label);
  }

  showGhost(shape) {
    const tank = this.tankNow();
    if (tank) tank.ghost(shape, this.drag ? this.drag.card.form : null);
  }

  // The pointer is at (x, y) of the window while placing.
  moveTo(x, y) {
    const d = this.drag;
    const tank = this.tankNow();
    const art = tank && tank.artAt(x, y);
    const place = art ? tank.placeOf(art) : null;
    d.place = place;
    this.label.style.left = `${Math.round(x + 18)}px`;
    this.label.style.top = `${Math.round(y + 18)}px`;
    if (!place) {
      // off the tank: no frag, no verdict
      d.fit = null;
      this.fit.at(null);
      this.showGhost(null);
      this.label.hidden = true;
      return;
    }
    const asked = { species: d.card.species, ...place };
    this.fit.at(asked);
    // the frag goes with the pointer at once, grey, and does not wait for the server: its
    // answer for this place then snaps and colours it
    if (!d.fit || !d.fit.snapped || !samePlace(d.judged, asked)) this.showGhost(ghostShape(null, place, d.last, d.card.soft));
  }

  // The server's fit of the place under the pointer (null: the question failed).
  fitCame(fit, place = null) {
    const d = this.drag;
    if (!d || !d.place) return;
    d.fit = fit;
    d.judged = place;
    if (fit === null) {
      this.showGhost(null);
      this.label.textContent = "not judged";
      this.label.hidden = false;
      return;
    }
    if (fit.snapped) d.last = fit;
    this.showGhost(ghostShape(fit, d.place, d.last, d.card.soft));
    this.label.textContent = verdictWords(fit);
    this.label.hidden = false;
  }

  // Placing ends: no frag on the tank, the shop back, the tank free to drift.
  finish() {
    this.drag = null;
    this.fit.at(null);
    const tank = this.tankNow();
    if (tank) tank.ghost(null, null);
    this.root.classList.remove("away");
    this.hold(false);
    if (this.renderDue) this.render();
  }

  cancel() {
    this.finish();
    this.dropLabel();
  }

  dropLabel() {
    if (this.label) this.label.remove();
    this.label = null;
  }

  // The label says `text` for a while after the drop.
  keepLabel(text) {
    const label = this.label;
    if (!label) return;
    label.textContent = text;
    label.hidden = false;
    this.later(() => {
      if (this.label === label) this.dropLabel();
    }, LABEL_STAYS_MS);
  }

  // Letting go at (x, y) of the window: outside the tank nothing happens; where nothing
  // snapped nothing is set; else the frag is set at the snapped place.
  async drop(x, y) {
    const { card, judged, place } = this.drag;
    let { fit } = this.drag;
    const tank = this.tankNow();
    // (a panel lying over the tank there takes the drop: nothing is set under it)
    const top = this.doc.elementFromPoint ? this.doc.elementFromPoint(x, y) : null;
    const over = tank && tank.artAt(x, y) && !(top && top.closest && top.closest(".panel"));
    this.finish();
    if (!over) {
      this.dropLabel();
      return;
    }
    // the server's word on another place than the one let go over counts for nothing: the
    // frag had moved on and its place was not yet judged
    if (!place || !samePlace(judged, { species: card.species, ...place })) {
      this.keepLabel("not judged");
      return;
    }
    if (!fit || !fit.snapped) {
      this.keepLabel(verdictWords(fit));
      return;
    }
    const key = this.keyNow();
    if (key === null || !tank.live) {
      this.keepLabel(key === null ? "needs the key" : "not live");
      return;
    }
    this.busy = true;
    this.label.textContent = "placing";
    try {
      await this.api.post("api/command", addCoralOf(card, fit.snapped, brainOf(card.stock)), key);
      this.dropLabel();
      this.say(`set: ${card.title}`);
      this.onAccepted();
    } catch (err) {
      const why = err.text || err.message;
      this.keepLabel(why);
      this.say(why, true);
      this.onRefused(err);
    } finally {
      this.busy = false;
    }
  }
}
