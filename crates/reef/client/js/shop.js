// The shop: a card for every coral species and colour form, with what it needs and whether
// the tank has places for it. A key holder places a frag by dragging its card into the tank
// (design 6.1): the shop slides away, the frag at its true size snaps to the nearest place
// where it can stand in the layer the shop's toggle chose (Front or Middle), a short label
// beside it gives the layer and the verdict, and letting go sets it there (`AddCoral`).
// Letting go outside the tank, or Escape, cancels. Desktop only.
//
// The places are asked once when the drag begins (`api/species/NAME/places`); the frag snaps
// and is judged from them in the browser, once per frame (placing.js). Only the frag's exact
// shape at the place snapped to is asked of the server (`api/species/NAME/fit`), and the frag
// is drawn coloured at its place before it comes.
//
// A forager sold in the shop (hello's `animal_species` with `sold`, the trochus) has a card
// after the corals'. Dragging it shows only a label with where it goes; letting go buys one
// simulated animal there (`AddAnimal`), which the server sets on the nearest surface within 4
// fine cells (or on the glass) or refuses. With the toggle at Front a snail let go over open
// water goes on the front glass.
//
// The first part is pure; `Shop` is the page's.

import { ART_OF_SPECIES } from "./coralscene.js";
import { ghostShape } from "./ghost.js";
import { levelWords, snapAt, spotsOf, verdictOf } from "./placing.js";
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
        !(p.standable > 0) ? (p.full ? "tank full" : "no footing") :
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

// One card per animal species the shop sells, from hello's `animal_species`: `{ species,
// animal: true, title, latin, origin, needs, fitLine, stock, portrait: null }`. `needs` says
// how many real animals one stands for; `fitLine` how many suit the tank (hello's
// `suggested`).
export function animalCardsOf(hello) {
  return ((hello && hello.animal_species) || []).filter((a) => a.sold).map((a) => ({
    species: a.name,
    animal: true,
    title: a.latin,
    latin: a.latin,
    origin: "",
    needs: [`${a.represents} snails`, "Grazes rock, sand, glass"],
    fitLine: `suggested for this tank: ${a.suggested == null ? "?" : a.suggested}`,
    stock: typeof a.stock === "number" ? a.stock : 0,
    portrait: null,
  }));
}

// The command that buys an animal of `card` at `place` (`{ layer: "rock" | "front" | "glass",
// x, y }`).
export function addAnimalOf(card, place, brain) {
  return {
    AddAnimal: {
      species: card.species,
      brain,
      layer: place.layer === "rock" ? "Rock" : "Front",
      glass: place.layer === "glass",
      x: place.x,
      y: place.y,
    },
  };
}

// The verdict beside the frag being placed, in a few words, from the server's fit: the light
// and the current at the snapped place ("light good, current weak"), or "no room here" when
// nothing snapped.
export function verdictWords(fit) {
  if (!fit || !fit.snapped || !fit.can_place) return "no room here";
  return levelWords(fit.light, fit.flow);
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
// For a snail (`options.snail`): over open water the front glass (`layer: "glass"`, at the
// front layer's depth) when `options.glass`, else the rock layer; over the rock's face the rock
// layer at the rock's depth (the snail goes on the rock seen there); over the bed as a frag.
export function placeUnder(scene, tankW, px, py, options = {}) {
  const face = scene.faceAt(px, py);
  if (face === null) return null;
  const fx = (x) => Math.min(Math.floor(tankW / FINE_PX) - 1, Math.max(0, Math.floor(x / FINE_PX)));
  const fy = (y) => Math.min(Math.floor(scene.height / FINE_PX) - 1, Math.max(0, Math.floor(y / FINE_PX)));
  if (options.snail && face !== "bed") {
    const glass = options.glass && face === "water";
    const [x, y] = unproject(tankW, px, py, glass ? DEPTH.front : DEPTH.rock);
    return { layer: glass ? "glass" : "rock", x: fx(x), y: fy(y) };
  }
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

// How many exact shapes a drag keeps, for places the frag comes back to. Display choice.
const SHAPES_KEPT = 32;

// The layers' names on the toggle and in the label (the rock layer is the middle of the
// tank's depth; the back holds no coral).
export const LAYER_NAME = Object.freeze({ rock: "Middle", front: "Front", glass: "Front glass" });

const placeKey = (p) => `${p.layer}:${p.x}:${p.y}`;

// `root`: the panel (index.html; parts by `data-shop`). `api`: the page's Api. `shop`: the
// URL of the shop's pictures. `keyNow()`: the key or null. `tankNow()`: what the page shows:
// `{ artAt(clientX, clientY), scene, hold(on), live, ghost(shape, form) }`, or null without a
// tank. `scene` (scene.js: `width`, `height`, `cellsWide`, `rockMask`) says the picture's size
// and where the rock lies; `hold` keeps the view from drifting while a frag is being placed,
// so the place shown is the place it is set at; `ghost` draws the frag being placed (ghost.js:
// ghostShape; null: none). `options`: `frame` (runs a function at the next frame), and
// `setTimeout`, `now` for tests.
export class Shop {
  constructor(root, api, shop, keyNow, tankNow, options = {}) {
    this.root = root;
    this.doc = root.ownerDocument;
    this.api = api;
    this.shop = shop;
    this.keyNow = keyNow;
    this.tankNow = tankNow;
    this.later = options.setTimeout || ((fn, ms) => globalThis.setTimeout(fn, ms));
    this.frame = options.frame || ((fn) => (globalThis.requestAnimationFrame || ((f) => globalThis.setTimeout(f, 16)))(fn));
    this.part = (name) => root.querySelector(`[data-shop="${name}"]`);
    this.cards = [];
    this.open = false;
    // the layer a frag goes into: "rock" (Middle) or "front", kept while the page lives
    this.layer = "rock";
    // told of an accepted placing, and of every refusal (main.js: the advice, the key)
    this.onAccepted = () => {};
    this.onRefused = () => {};
    this.busy = false;
    // the frag being placed (begin), or null
    this.drag = null;
    // the label beside the frag, or null
    this.label = null;
    // the exact shape of the place snapped to: one question at a time, the newest place wins;
    // every answer is kept in the drag's shapes, for a place the frag comes back to
    this.fit = new DragFit(
      (p) => this.askShape(p),
      () => this.update(true),
      { gapMs: 0, now: options.now, setTimeout: options.setTimeout });
    const toggle = this.part("layer");
    if (toggle) {
      for (const button of toggle.querySelectorAll("[data-layer]")) {
        button.addEventListener("click", () => this.setLayer(button.getAttribute("data-layer")));
      }
    }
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

  // The toggle: the layer the next frags go into ("rock" or "front").
  setLayer(layer) {
    this.layer = layer === "front" ? "front" : "rock";
    const toggle = this.part("layer");
    if (!toggle) return;
    for (const button of toggle.querySelectorAll("[data-layer]")) {
      button.setAttribute("aria-pressed", String(button.getAttribute("data-layer") === this.layer));
    }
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
      const tank = this.tankNow();
      this.cards = [...cardsOf(answers), ...animalCardsOf(tank && tank.hello)];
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
        "data-form": card.animal ? "" : card.form });
      if (card.portrait) {
        const img = this.el("img", undefined, { src: `${this.shop}${card.portrait}`, alt: card.title, draggable: "false" });
        article.append(img);
      }
      article.append(this.el("h3", card.title));
      if (card.origin) article.append(this.el("p", card.origin, { class: "note" }));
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

  // Placing begins: the shop slides away, the tank stands still, and the species' places are
  // asked. `spots`: the places on the fine grid (placing.js spotsOf), null until they come;
  // `failed`: they could not be had; `at`: the pointer; `snapped`: the place snapped to (or
  // null); `shapes`: exact shapes by place; `last`: the newest exact shape (the frag drawn
  // before a place's own comes); `drawn`: what is drawn, to draw only what changed.
  begin(card) {
    const drag = { card, spots: null, failed: false, at: null, snapped: null, shapes: new Map(), last: null, drawn: null,
      due: false };
    this.drag = drag;
    this.root.classList.add("away");
    this.hold(true);
    this.dropLabel();
    this.label = this.el("p", "", { class: "ghost-label", role: "status" });
    this.label.hidden = true;
    this.doc.body.append(this.label);
    // (an animal is set where the server finds a surface: no places to snap to)
    if (card.animal) return;
    this.api.places(card.species).then((answer) => {
      if (this.drag !== drag) return;
      const scene = this.sceneNow();
      if (!scene) return;
      drag.spots = spotsOf(answer, Math.floor(scene.width / FINE_PX), Math.floor(scene.height / FINE_PX));
      this.update(true);
    }, () => {
      if (this.drag !== drag) return;
      drag.failed = true;
      this.update(true);
    });
  }

  sceneNow() {
    const tank = this.tankNow();
    return tank ? tank.scene : null;
  }

  // The exact shape of a place snapped to, from the server; kept in the drag's shapes when it
  // is the frag at that place (an answer that snapped elsewhere, the tank having changed, is
  // not its shape).
  askShape(p) {
    const drag = this.drag;
    return this.api.fit(p.species, p.layer, p.x, p.y).then((fit) => {
      const s = fit && fit.snapped;
      if (drag && s && s.layer === p.layer && s.x === p.x && s.y === p.y && (fit.cells || []).length > 0) {
        drag.shapes.set(placeKey(p), fit);
        if (drag.shapes.size > SHAPES_KEPT) drag.shapes.delete(drag.shapes.keys().next().value);
        drag.last = fit;
      }
      return fit;
    });
  }

  // The pointer is at (x, y) of the window while placing: the label follows at once, the frag
  // at the next frame (moves between two frames are one).
  moveTo(x, y) {
    const d = this.drag;
    d.at = { x, y };
    this.label.style.left = `${Math.round(x + 18)}px`;
    this.label.style.top = `${Math.round(y + 18)}px`;
    if (d.due) return;
    d.due = true;
    this.frame(() => {
      if (this.drag !== d) return;
      d.due = false;
      this.update();
    });
  }

  // Where the pointer at (x, y) of the window puts the frag: `{ place, art }`, where `place` is
  // the place snapped to (`snapped: true`, from placing.js snapAt) or, with none near, the
  // pointer's own fine cell at the chosen layer's depth (`snapped: false`); `art` null off the
  // tank.
  placeAt(x, y) {
    const tank = this.tankNow();
    const art = tank && tank.artAt(x, y);
    if (!art) return { place: null, art: null };
    const scene = tank.scene;
    const hit = snapAt(this.drag.spots, this.layer, scene.width, scene.height, art.x, art.y);
    if (hit) return { place: { ...hit, snapped: true }, art };
    const depth = this.layer === "front" ? DEPTH.front : DEPTH.rock;
    const [ux, uy] = unproject(scene.width, art.x, art.y, depth);
    const clamp = (v, n) => Math.min(Math.floor(n / FINE_PX) - 1, Math.max(0, Math.floor(v / FINE_PX)));
    return { place: { layer: this.layer, x: clamp(ux, scene.width), y: clamp(uy, scene.height), snapped: false,
      overRock: false }, art };
  }

  // Where the pointer at (x, y) of the window puts an animal (placeUnder for a snail, the
  // glass with the toggle at Front), or null off the tank.
  animalPlaceAt(x, y) {
    const tank = this.tankNow();
    const art = tank && tank.artAt(x, y);
    if (!art) return null;
    return placeUnder(tank.scene, tank.scene.width, art.x, art.y, { snail: true, glass: this.layer === "front" });
  }

  // Draws the frag where the pointer puts it, if that changed (or `again`: a shape or the
  // places came).
  update(again = false) {
    const d = this.drag;
    if (!d || !d.at) return;
    if (d.card.animal) {
      const place = this.animalPlaceAt(d.at.x, d.at.y);
      this.label.textContent = place ? LAYER_NAME[place.layer] : "";
      this.label.hidden = !place;
      return;
    }
    const tank = this.tankNow();
    const { place } = this.placeAt(d.at.x, d.at.y);
    d.snapped = place && place.snapped ? place : null;
    if (!place) {
      // off the tank: no frag, no verdict
      this.fit.at(null);
      if (d.drawn !== null) tank && tank.ghost(null, null);
      d.drawn = null;
      this.label.hidden = true;
      return;
    }
    const exact = place.snapped ? d.shapes.get(placeKey(place)) || null : null;
    if (place.snapped && !exact) this.fit.at({ species: d.card.species, layer: place.layer, x: place.x, y: place.y });
    else this.fit.at(null);
    const key = `${placeKey(place)}:${place.snapped}:${exact ? 1 : 0}`;
    if (key !== d.drawn || again) {
      d.drawn = key;
      if (tank) tank.ghost(ghostShape(exact, place, d.last, d.card.soft, tank.scene), d.card.form);
    }
    if (place.snapped) this.label.textContent = `${LAYER_NAME[place.layer]} · ${verdictOf(place.code)}`;
    else if (d.spots) this.label.textContent = d.spots.full ? "tank full" : "no room here";
    else if (d.failed) this.label.textContent = "not judged";
    this.label.hidden = !d.spots && !d.failed;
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

  // Letting go at (x, y) of the window: outside the tank nothing happens; before the places
  // came, or where nothing snaps, nothing is set; else the frag is set at the place it snaps
  // to there, whether or not its exact shape has come.
  async drop(x, y) {
    const d = this.drag;
    if (d.card.animal) return this.dropAnimal(x, y);
    const { card, spots } = d;
    // the frag is drawn where it is let go before it is set there (a frame may not have come)
    d.at = { x, y };
    this.update();
    const { place } = this.placeAt(x, y);
    const tank = this.tankNow();
    // (a panel lying over the tank there takes the drop: nothing is set under it)
    const top = this.doc.elementFromPoint ? this.doc.elementFromPoint(x, y) : null;
    const over = place && !(top && top.closest && top.closest(".panel"));
    this.finish();
    if (!over) {
      this.dropLabel();
      return;
    }
    if (!spots) {
      this.keepLabel("not judged");
      return;
    }
    if (!place.snapped) {
      this.keepLabel(spots.full ? "tank full" : "no room here");
      return;
    }
    const key = this.keyNow();
    if (key === null || !tank.live) {
      this.keepLabel(key === null ? "needs the key" : "not live");
      return;
    }
    this.busy = true;
    this.label.textContent = "placing";
    this.label.hidden = false;
    try {
      await this.api.post("api/command", addCoralOf(card, place, brainOf(card.stock)), key);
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

  // Letting an animal go at (x, y) of the window: outside the tank (or over a panel) nothing
  // happens; else one is bought there, the server finding where it stands.
  async dropAnimal(x, y) {
    const { card } = this.drag;
    const place = this.animalPlaceAt(x, y);
    const tank = this.tankNow();
    const top = this.doc.elementFromPoint ? this.doc.elementFromPoint(x, y) : null;
    const over = place && !(top && top.closest && top.closest(".panel"));
    this.finish();
    if (!over) {
      this.dropLabel();
      return;
    }
    const key = this.keyNow();
    if (key === null || !tank.live) {
      this.keepLabel(key === null ? "needs the key" : "not live");
      return;
    }
    this.busy = true;
    this.label.textContent = "placing";
    this.label.hidden = false;
    try {
      await this.api.post("api/command", addAnimalOf(card, place, brainOf(card.stock)), key);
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
