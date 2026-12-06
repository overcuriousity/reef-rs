// The shop: a card for every coral species and colour form, with what it needs and whether
// the tank has places for it. A key holder drags a card's frag onto the tank (or taps the
// card and then the place); while it is dragged, the place under it is judged by the server
// (`api/species/NAME/fit`), and dropping it sends `AddCoral`.
//
// The first part is pure; `Shop` is the page's.

import { ART_OF_SPECIES } from "./coralscene.js";
import { fitText } from "./sheets.js";

const round = (v) => String(Math.round(v));

// One card per species and colour form from the answers of `api/species/NAME`:
// `{ species, form, title, latin, origin, needs, fitLine, stock, portrait }`. `needs` are
// sentences; `fitLine` says how many places of the tank suit the species now, or why none
// does; `portrait` is the picture's file name in the shop's folder (null without art).
export function cardsOf(answers) {
  return answers.flatMap((a) => {
    const n = a.needs || {};
    const needs = [
      n.par_min == null ? "Light: none is enough" : `Light: at least ${round(n.par_min)} µmol photons at noon` +
        (n.par_stress == null ? "" : `, stress above ${round(n.par_stress)}`),
      n.flow_min == null ? "Current: none is enough" : `Current: at least ${n.flow_min.toFixed(2)} m/s`,
      `Temperature: at most ${n.temp_max_c} °C`,
      `Food: ${(n.feeds_on || []).join(" and ") || "what the water holds"}`,
    ];
    const p = a.places || {};
    const fitLine = p.both > 0 ? `${p.both} ${p.both === 1 ? "place suits" : "places suit"} it` :
      `No place suits it: ${
        !(p.standable > 0) ? "there is nowhere for a frag to stand" :
          !(p.lit > 0) ? "no place has the light it needs" :
            !(p.swept > 0) ? "no place has the current it needs" : "no place has both the light and the current it needs"}`;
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

// What is said about a place while a frag is dragged over it, from the server's fit.
export function fitWords(fit) {
  if (!fit.can_place) return fitText(fit);
  const word = (level) => (level === "ok" ? "right" : level);
  return `A frag can stand here. Light: ${word(fit.light)}. Current: ${word(fit.flow)}.`;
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

// `root`: the panel (index.html; parts by `data-shop`). `api`: the page's Api. `shop`: the
// URL of the shop's pictures. `keyNow()`: the key or null. `tankNow()`: what the page shows:
// `{ artAt(clientX, clientY), placeOf(art), hold(on), live }`, or null without a tank;
// `hold` keeps the view from drifting while a frag is being placed.
export class Shop {
  constructor(root, api, shop, keyNow, tankNow) {
    this.root = root;
    this.doc = root.ownerDocument;
    this.api = api;
    this.shop = shop;
    this.keyNow = keyNow;
    this.tankNow = tankNow;
    this.part = (name) => root.querySelector(`[data-shop="${name}"]`);
    this.cards = [];
    this.open = false;
    this.busy = false;
    // the card tapped, whose frag the next tap on the tank sets
    this.armed = null;
    // the frag being dragged: its card and the element that follows the pointer
    this.drag = null;
    // a drag has just ended: the click that follows it is not a tap
    this.dragged = false;
    this.fit = new DragFit(
      (p) => this.api.get(`api/species/${encodeURIComponent(p.species)}/fit?layer=${p.layer}&x=${p.x}&y=${p.y}`),
      (place, fit) => {
        if (this.drag) this.drag.words.textContent = fit ? fitWords(fit) : "this place could not be judged";
      });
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
    if (!open) this.arm(null);
    if (open) this.read();
  }

  // The view stands still while a frag is dragged or a tapped card waits for its place.
  hold(on) {
    const tank = this.tankNow();
    if (tank) tank.hold(on);
  }

  // `card` waits for a tap on the tank (null: none does).
  arm(card) {
    this.armed = card;
    this.hold(card !== null);
  }

  // The key was accepted or forgotten: the frags can or cannot be taken.
  keyChanged() {
    if (this.open) this.render();
  }

  async read() {
    if (!this.tankNow()) {
      this.cards = [];
      this.part("note").textContent = "There is no aquarium yet.";
      this.part("cards").replaceChildren();
      return;
    }
    try {
      const list = await this.api.get("api/species");
      const answers = [];
      for (const s of list) answers.push(await this.api.get(`api/species/${encodeURIComponent(s.name)}`));
      this.cards = cardsOf(answers);
    } catch (err) {
      this.part("note").textContent = `the shop could not be read: ${err.text || err.message}`;
      return;
    }
    this.render();
  }

  render() {
    const keyed = this.keyNow() !== null;
    this.part("note").textContent = keyed ? "Drag a frag onto the tank." : "Placing needs the key (Controls).";
    this.part("cards").replaceChildren(...this.cards.map((card) => {
      const article = this.el("article", undefined, { class: "card", "data-species": card.species, "data-form": card.form });
      if (card.portrait) {
        const img = this.el("img", undefined, { src: `${this.shop}${card.portrait}`, alt: card.title, draggable: "false" });
        article.append(img);
      }
      article.append(this.el("h3", card.title), this.el("p", card.origin, { class: "note" }));
      const needs = this.el("ul");
      for (const n of card.needs) needs.append(this.el("li", n));
      article.append(needs, this.el("p", card.fitLine, { class: "fit" }));
      if (keyed) {
        const frag = this.el("button", "Take a frag", { type: "button", class: "frag" });
        frag.addEventListener("pointerdown", (e) => this.startDrag(card, frag, e));
        frag.addEventListener("click", () => {
          // the click that ends a drag is not a tap
          if (this.dragged) {
            this.dragged = false;
            return;
          }
          // a tap, not a drag: the next tap on the tank sets it
          this.arm(card);
          this.say(`${card.title}: now tap the place in the tank`);
        });
        article.append(frag);
      }
      return article;
    }));
  }

  placeUnder(clientX, clientY) {
    const tank = this.tankNow();
    const art = tank && tank.artAt(clientX, clientY);
    return art ? tank.placeOf(art) : null;
  }

  startDrag(card, frag, down) {
    if (this.busy || this.drag) return;
    const ghost = this.el("div", undefined, { class: "frag-ghost" });
    const words = this.el("p", "over the tank, the place is judged");
    ghost.append(this.el("strong", card.title), words);
    this.doc.body.append(ghost);
    this.drag = { card, ghost, words, moved: false };
    this.hold(true);
    frag.setPointerCapture(down.pointerId);
    const move = (e) => {
      this.drag.moved = true;
      ghost.style.left = `${e.clientX + 12}px`;
      ghost.style.top = `${e.clientY + 12}px`;
      const place = this.placeUnder(e.clientX, e.clientY);
      if (!place) words.textContent = "not over the tank";
      this.fit.at(place ? { species: card.species, ...place } : null);
    };
    const end = (e) => {
      frag.removeEventListener("pointermove", move);
      frag.removeEventListener("pointerup", end);
      frag.removeEventListener("pointercancel", end);
      const moved = this.drag.moved;
      // (the browser sends a click to the frag after the pointer is let go)
      this.dragged = moved;
      this.drag = null;
      this.hold(this.armed !== null);
      this.fit.at(null);
      ghost.remove();
      // a press without a movement is a tap: the click arms the card instead
      if (moved && e.type === "pointerup") this.placeAt(card, e.clientX, e.clientY);
    };
    frag.addEventListener("pointermove", move);
    frag.addEventListener("pointerup", end);
    frag.addEventListener("pointercancel", end);
  }

  // A tap on the tank while a card is armed. True if the tap was the shop's.
  tap(clientX, clientY) {
    if (!this.armed) return false;
    const card = this.armed;
    this.arm(null);
    this.placeAt(card, clientX, clientY);
    return true;
  }

  // Sets a frag of `card` at the place under the point; says what came of it. Nothing is sent
  // for a point outside the tank, without the key, or while the stream is not live.
  async placeAt(card, clientX, clientY) {
    const key = this.keyNow();
    const tank = this.tankNow();
    const place = this.placeUnder(clientX, clientY);
    if (key === null || !tank || !tank.live || !place) {
      this.say(!place ? "not placed: that is outside the tank" :
        key === null ? "not placed: the key is needed" : "not placed: the tank is not live", true);
      return;
    }
    if (this.busy) return;
    this.busy = true;
    this.say("placing...");
    try {
      await this.api.post("api/command", addCoralOf(card, place, brainOf(card.stock)), key);
      this.say(`a frag of ${card.title} was set`);
    } catch (err) {
      this.say(`not placed: ${err.text || err.message}`, true);
    } finally {
      this.busy = false;
    }
  }
}
