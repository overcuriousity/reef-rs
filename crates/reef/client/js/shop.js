// The shop: a searchable, retractable catalog of buyable species (corals and sold animals)
// with their portraits, origin, care statements, needs, and live checks against the tank now.
// Visitors browse read-only (with an explicit read-only banner); key holders drag a card onto
// the tank to place a frag or buy an animal in the selected layer (Front or Middle).
//
// The first part is pure; `Shop` is the page's.

import { ART_OF_SPECIES } from "./coralscene.js";
import { berghiaSprite } from "./berghia.js";
import { BERGHIA_GHOST_RGB, CRAB_GHOST_RGB, GRAMMA_GHOST_RGB, animalGhostImage, ghostShape } from "./ghost.js";
import { levelWords, snapAt, spotsOf, verdictOf } from "./placing.js";
import { DEPTH, unproject } from "./projection.js";
import { fitRows, sheetRows } from "./sheets.js";
import { crabSprite } from "./crab.js";
import { grammaSprite } from "./gramma.js";
import { trochusSprite } from "./trochus.js";

const MARK = { true: "met now", false: "not met now", null: "not known" };

// Builds catalog cards from `api/species/{name}` answers (both corals and sold animals).
export function cardsOf(answers) {
  return (answers || []).flatMap((a) => {
    const art = ART_OF_SPECIES[a.name];
    const sheet = a.sheet || {};
    const rows = sheetRows(a);
    if (a.kind === "animal") {
      const stockLine = a.suggested_heads != null
        ? `${a.current_heads ?? 0} / ${a.suggested_heads} heads`
        : `Suggested: ${a.suggested == null ? "?" : a.suggested}`;
      return [{
        key: `${a.name}:`,
        species: a.name,
        animal: true,
        kind: "animal",
        form: "",
        title: a.latin,
        latin: a.latin,
        origin: sheet.origin || a.origin || "",
        originImage: null,
        summary: sheet.summary || "",
        care: sheet.care || [],
        checks: rows,
        fitLine: stockLine,
        represents: a.represents ?? 1,
        walksGlass: Boolean(a.walks_glass),
        swims: Boolean(a.swims),
        stock: typeof a.stock === "number" ? a.stock : 0,
        soft: false,
        portrait: null,
        searchText: [a.name, a.latin, "animal", a.origin || "", sheet.summary || "",
          ...((a.needs && a.needs.feeds_on) || [])].join(" ").toLowerCase(),
      }];
    }
    const p = a.places || {};
    const fitLine = p.both > 0 ? `Places: ${p.both}` :
      `Places: 0 (${
        !(p.standable > 0) ? (p.full ? "tank full" : "no footing") :
          !(p.lit > 0) ? "light" :
            !(p.swept > 0) ? "current" : "light and current"})`;
    return (a.forms || []).map((f) => ({
      key: `${a.name}:${f.name}`,
      species: a.name,
      animal: false,
      kind: "coral",
      form: f.name,
      title: `${a.latin}, ${f.name}`,
      latin: a.latin,
      origin: sheet.origin || a.origin || "",
      originImage: art ? `${art}_origin.png` : null,
      summary: sheet.summary || "",
      care: sheet.care || [],
      checks: rows,
      fitLine,
      stock: typeof a.stock === "number" ? a.stock : 0,
      soft: a.plan === "SoftStalked" || art === "xenia",
      portrait: art ? `${art}_${f.name}_portrait.png` : null,
      searchText: [a.name, a.latin, f.name, "coral", a.origin || "", sheet.summary || "",
        ...((a.needs && a.needs.feeds_on) || [])].join(" ").toLowerCase(),
    }));
  });
}

// Filters catalog cards by free-text `query` (space-separated tokens, all must match).
export function filterCards(cards, query) {
  const tokens = String(query || "").trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (tokens.length === 0) return cards;
  return cards.filter((c) => {
    const hay = c.searchText || `${c.title} ${c.species} ${c.origin || ""}`.toLowerCase();
    return tokens.every((t) => hay.includes(t));
  });
}

// Fallback builder for sold animals from `hello.animal_species` (kept for compatibility).
export function animalCardsOf(hello) {
  return ((hello && hello.animal_species) || []).filter((a) => a.sold).map((a) => ({
    key: `${a.name}:`,
    species: a.name,
    animal: true,
    kind: "animal",
    form: "",
    title: a.latin,
    latin: a.latin,
    origin: "",
    originImage: null,
    summary: "",
    care: [],
    checks: [],
    fitLine: `Suggested: ${a.suggested == null ? "?" : a.suggested}`,
    stock: typeof a.stock === "number" ? a.stock : 0,
    portrait: null,
    searchText: `${a.name} ${a.latin} animal`.toLowerCase(),
  }));
}

// The network a frag or animal comes with: one of the species' `stock` starter networks.
export function brainOf(stock, random = Math.random) {
  if (!(stock > 0)) return "Naive";
  return { Stock: Math.min(stock - 1, Math.floor(random() * stock)) };
}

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

export function verdictWords(fit) {
  if (!fit || !fit.snapped || !fit.can_place) return "no room here";
  return levelWords(fit.light, fit.flow);
}

const FINE_PX = 2;

export function placeUnder(scene, tankW, px, py, options = {}) {
  const face = scene.faceAt(px, py);
  if (face === null) return null;
  const fx = (x) => Math.min(Math.floor(tankW / FINE_PX) - 1, Math.max(0, Math.floor(x / FINE_PX)));
  const fy = (y) => Math.min(Math.floor(scene.height / FINE_PX) - 1, Math.max(0, Math.floor(y / FINE_PX)));
  if (options.snail && face !== "bed") {
    const glass = Boolean(options.glass);
    const [x, y] = unproject(tankW, px, py, glass ? DEPTH.front : DEPTH.rock);
    return { layer: glass ? "glass" : "rock", x: fx(x), y: fy(y) };
  }
  if (face === "water") {
    const [x, y] = unproject(tankW, px, py, DEPTH.rock);
    return { layer: "rock", x: fx(x), y: fy(y) };
  }
  const [x, y] = unproject(tankW, px, py, DEPTH.front);
  if (face === "bed") return { layer: "front", x: fx(x), y: fy(Math.ceil(scene.bedY(x) / FINE_PX) * FINE_PX - 1) };
  return { layer: "front", x: fx(x), y: fy(y) };
}

// Where a fish dropped at the picture's art pixel (px, py) comes into the water of `layer`, and
// whether there is water.
export function waterUnder(scene, tankW, px, py, layer) {
  const front = layer === "front";
  const [x, y] = unproject(tankW, px, py, front ? DEPTH.front : DEPTH.rock).map((v) => Math.floor(v / FINE_PX));
  const kinds = front ? scene.frontKinds ?? scene.kinds : scene.kinds;
  const w = scene.cellsWide, h = scene.cellsHigh;
  const inside = x >= 0 && y >= 0 && x < 2 * w && y < 2 * h;
  const open = inside && (!kinds || kinds[(y >> 1) * w + (x >> 1)] === 0);
  return { layer: front ? "front" : "rock", x: Math.min(2 * w - 1, Math.max(0, x)), y: Math.min(2 * h - 1, Math.max(0, y)), open };
}

// Whether an animal dropped at fine cell `(fx, fy)` of `layer` has a surface within 4 fine cells.
export function animalSurfaceNearby(scene, layer, fx, fy) {
  if (!scene) return false;
  if (layer === "glass") return true;
  const w = scene.cellsWide;
  const h = scene.cellsHigh;
  const fw = w * 2;
  const fh = h * 2;
  const kinds = layer === "front" && scene.frontKinds ? scene.frontKinds : scene.kinds;
  if (!kinds) return true;
  const solid = (x, y) => {
    if (y < 0) return false;
    if (x < 0 || x >= fw || y >= fh) return true;
    const i = Math.floor(y / 2) * w + Math.floor(x / 2);
    return kinds[i] !== 0 || (layer === "front" && scene.kinds && scene.kinds[i] === 1);
  };
  for (let dy = -4; dy <= 4; dy++) {
    for (let dx = -4; dx <= 4; dx++) {
      if (dx * dx + dy * dy > 16) continue;
      const x = fx + dx, y = fy + dy;
      if (x < 0 || x >= fw || y < 0 || y >= fh) continue;
      if (solid(x, y)) continue;
      if (solid(x, y + 1) || solid(x - 1, y) || solid(x + 1, y) || solid(x, y - 1)) return true;
    }
  }
  return false;
}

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

export const DRAG_START_PX = 4;
const LABEL_STAYS_MS = 4000;
const SHAPES_KEPT = 32;

export const LAYER_NAME = Object.freeze({ rock: "Middle", front: "Front", glass: "Front glass" });
export const LAYER_CUE = Object.freeze({ rock: "Middle (rock)", front: "Front (foreground / glass)" });

const placeKey = (p) => `${p.layer}:${p.x}:${p.y}`;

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
    this.layer = "rock";
    this.query = "";
    // Accordion: key of the one expanded card, or null (retracted by default)
    this.expandedKey = null;
    // Explicit place-fit check toggle for the expanded coral card
    this.fitChecking = false;
    this.fitAsked = 0;
    this.onAccepted = () => {};
    this.onRefused = () => {};
    this.busy = false;
    this.drag = null;
    this.label = null;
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
    const search = this.part("search");
    if (search) {
      search.addEventListener("input", () => {
        this.query = search.value;
        this.render();
      });
    }
    this.doc.addEventListener("keydown", (e) => {
      if (e.key !== "Escape" || !this.drag) return;
      if (e.stopImmediatePropagation) e.stopImmediatePropagation();
      this.cancel();
    }, true);
    this.syncAuthChrome();
  }

  get placing() {
    return this.drag !== null;
  }

  // Whether a coral card's explicit "Check place" mode is active so canvas clicks query fit.
  get checkingFit() {
    return this.open && this.fitChecking && this.expandedCoral() !== null;
  }

  expandedCoral() {
    if (!this.expandedKey) return null;
    const c = this.cards.find((card) => card.key === this.expandedKey);
    return c && !c.animal ? c : null;
  }

  el(tag, text, attrs = {}) {
    const e = this.doc.createElement(tag);
    if (text !== undefined) e.textContent = text;
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
    return e;
  }

  say(text, bad = false) {
    const result = this.part("result");
    if (!result) return;
    result.textContent = text;
    result.classList.toggle("bad", Boolean(bad));
  }

  syncAuthChrome() {
    const keyed = this.keyNow() !== null;
    const ro = this.part("readonly");
    if (ro) ro.hidden = keyed;
    const toggle = this.part("layer");
    if (toggle) toggle.hidden = !keyed;
    const cue = this.part("layer-cue");
    if (cue) cue.textContent = LAYER_CUE[this.layer] || LAYER_NAME[this.layer];
  }

  setOpen(open) {
    this.open = open;
    if (!open) {
      this.fitChecking = false;
      if (this.drag) this.cancel();
      return;
    }
    this.syncAuthChrome();
    this.read();
  }

  setLayer(layer) {
    this.layer = layer === "front" ? "front" : "rock";
    const toggle = this.part("layer");
    if (toggle) {
      for (const button of toggle.querySelectorAll("[data-layer]")) {
        button.setAttribute("aria-pressed", String(button.getAttribute("data-layer") === this.layer));
      }
    }
    const cue = this.part("layer-cue");
    if (cue) cue.textContent = LAYER_CUE[this.layer] || LAYER_NAME[this.layer];
  }

  hold(on) {
    const tank = this.tankNow();
    if (tank) tank.hold(on);
  }

  keyChanged() {
    if (this.drag && this.keyNow() === null) this.cancel();
    this.syncAuthChrome();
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
      const built = cardsOf(answers);
      // Fallback if server didn't include animal species in /api/species (legacy tests)
      const hasAnimal = built.some((c) => c.animal);
      const tank = this.tankNow();
      this.cards = hasAnimal ? built : [...built, ...animalCardsOf(tank && tank.hello)];
    } catch (err) {
      this.part("note").textContent = `not read: ${err.text || err.message}`;
      return;
    }
    this.render();
  }

  toggleExpand(key) {
    this.expandedKey = this.expandedKey === key ? null : key;
    this.fitChecking = false;
    this.render();
  }

  render() {
    if (this.drag) {
      this.renderDue = true;
      return;
    }
    this.renderDue = false;
    this.syncAuthChrome();
    const keyed = this.keyNow() !== null;
    const shownCards = filterCards(this.cards, this.query);
    this.part("note").textContent = shownCards.length === 0 && this.cards.length > 0 ? "No match." : "";
    this.part("cards").replaceChildren(...shownCards.map((card) => {
      const expanded = this.expandedKey === card.key;
      const article = this.el("article", undefined, {
        class: keyed ? "card draggable" : "card",
        "data-species": card.species,
        "data-form": card.animal ? "" : card.form,
      });
      const head = this.el("button", undefined, {
        type: "button",
        class: "card-head",
        "aria-expanded": String(expanded),
        "data-card-toggle": card.key,
      });
      head.append(this.el("span", expanded ? "▾" : "▸", { class: "chevron", "aria-hidden": "true" }));
      if (card.portrait) {
        head.append(this.el("img", undefined, {
          src: `${this.shop}${card.portrait}`, alt: "", class: "thumb", draggable: "false",
        }));
      }
      const titleBox = this.el("span", undefined, { class: "card-title" });
      titleBox.append(this.el("span", card.title, { class: "name" }), this.el("span", card.fitLine, { class: "fit-pill" }));
      head.append(titleBox);
      head.addEventListener("click", () => {
        if (this.justDragged) return;
        this.toggleExpand(card.key);
      });
      article.append(head);

      if (expanded) {
        const body = this.el("div", undefined, { class: "card-body" });
        if (card.portrait) {
          body.append(this.el("img", undefined, {
            src: `${this.shop}${card.portrait}`, alt: card.title, class: "portrait", draggable: "false",
          }));
        }
        if (card.summary) body.append(this.el("p", card.summary));
        if (card.origin) {
          const origin = this.el("div", undefined, { class: "origin" });
          if (card.originImage) {
            origin.append(this.el("img", undefined, {
              src: `${this.shop}${card.originImage}`, alt: card.latin, draggable: "false",
            }));
          }
          origin.append(this.el("p", card.origin, { class: "note" }));
          body.append(this.el("h4", "Origin"), origin);
        }
        if (card.care && card.care.length > 0) {
          const care = this.el("ul", undefined, { class: "care" });
          for (const s of card.care) {
            const li = this.el("li", s.text);
            if (s.source) li.append(this.el("span", s.source, { class: "source" }));
            care.append(li);
          }
          body.append(this.el("h4", "Care"), care);
        }
        if (card.checks && card.checks.length > 0) {
          const rows = this.el("ul", undefined, { class: "needs" });
          for (const r of card.checks) {
            const li = this.el("li");
            li.append(
              this.el("span", r.label, { class: "label" }),
              this.el("span", MARK[r.met], { class: `mark met-${r.met}` }),
              this.el("span", r.value, { class: "value" }),
              this.el("span", r.note, { class: "note" }),
            );
            rows.append(li);
          }
          body.append(this.el("h4", "Needs now"), rows);
        }
        if (card.animal && card.walksGlass && keyed) {
          body.append(this.el("p", "Front layer: front glass", { class: "note" }));
        }
        if (!card.animal) {
          const checkRow = this.el("div", undefined, { class: "row" });
          const checkBtn = this.el("button", "Check place", {
            type: "button",
            "aria-pressed": String(this.fitChecking),
            "data-shop": "check-place",
          });
          checkBtn.addEventListener("click", () => {
            this.fitChecking = !this.fitChecking;
            checkBtn.setAttribute("aria-pressed", String(this.fitChecking));
          });
          checkRow.append(checkBtn);
          const fitList = this.el("ul", undefined, { class: "needs", "data-shop": "fit" });
          if (this.fitChecking) fitList.append(this.fitRow("Place", "click the tank"));
          body.append(checkRow, fitList);
        }
        article.append(body);
      }

      if (keyed) article.addEventListener("pointerdown", (e) => this.press(card, article, e));
      return article;
    }));
  }

  fitRow(label, value) {
    const li = this.el("li");
    li.append(this.el("span", label, { class: "label" }), this.el("span", value, { class: "value" }));
    return li;
  }

  async fitAt(layer, x, y) {
    const card = this.expandedCoral();
    if (!this.checkingFit || !card) return;
    const line = this.root.querySelector('[data-shop="fit"]');
    if (!line) return;
    const fitAsked = ++this.fitAsked;
    const where = this.fitRow("Place", `${layer === "front" ? "front" : "rock"} ${x}, ${y}`);
    line.replaceChildren(where, this.fitRow("Fits", "asking..."));
    let rows;
    try {
      rows = fitRows(await this.api.get(`api/species/${encodeURIComponent(card.species)}/fit?layer=${layer}&x=${x}&y=${y}`));
    } catch (err) {
      rows = [["Fits", `not read (${err.message})`]];
    }
    if (fitAsked !== this.fitAsked || !this.checkingFit) return;
    line.replaceChildren(where, ...rows.map(([label, value]) => this.fitRow(label, value)));
  }

  press(card, el, down) {
    if (down.button !== 0 || down.isPrimary === false || this.busy || this.drag || this.keyNow() === null) return;
    // Let interactions inside an expanded card body (reading, scrolling, Check place) work normally
    if (down.target && down.target.closest && down.target.closest(".card-body")) return;
    const id = down.pointerId;
    let started = false;
    const move = (e) => {
      if (e.pointerId !== id) return;
      if (!started) {
        if (Math.hypot(e.clientX - down.clientX, e.clientY - down.clientY) < DRAG_START_PX) return;
        started = true;
        this.justDragged = true;
        if (el.setPointerCapture) el.setPointerCapture(id);
        this.begin(card);
      }
      if (this.drag && this.drag.card === card) this.moveTo(e.clientX, e.clientY);
    };
    const end = (e) => {
      if (e.pointerId !== id) return;
      this.doc.removeEventListener("pointermove", move);
      this.doc.removeEventListener("pointerup", end);
      this.doc.removeEventListener("pointercancel", end);
      el.removeEventListener("lostpointercapture", end);
      if (started) this.later(() => { this.justDragged = false; }, 0);
      if (!started || !this.drag || this.drag.card !== card) return;
      if (e.type === "pointerup") this.drop(e.clientX, e.clientY);
      else this.cancel();
    };
    this.doc.addEventListener("pointermove", move);
    this.doc.addEventListener("pointerup", end);
    this.doc.addEventListener("pointercancel", end);
    el.addEventListener("lostpointercapture", end);
  }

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

  animalPlaceAt(x, y) {
    const tank = this.tankNow();
    const art = tank && tank.artAt(x, y);
    if (!art) return null;
    const card = this.drag && this.drag.card;
    if (card && card.swims) return { ...waterUnder(tank.scene, tank.scene.width, art.x, art.y, this.layer), art };
    const glass = this.layer === "front" && (!card || card.walksGlass !== false);
    const place = placeUnder(tank.scene, tank.scene.width, art.x, art.y, { snail: true, glass });
    return place ? { ...place, art } : null;
  }

  update(again = false) {
    const d = this.drag;
    if (!d || !d.at) return;
    const tank = this.tankNow();
    if (d.card.animal) {
      const place = this.animalPlaceAt(d.at.x, d.at.y);
      if (!place) {
        if (d.drawn !== null && tank) tank.ghost(null, null);
        d.drawn = null;
        this.label.hidden = true;
        return;
      }
      const valid = d.card.swims ? place.open : animalSurfaceNearby(tank.scene, place.layer, place.x, place.y);
      const viewKind = place.layer === "glass" ? "foot" : "side";
      const crab = d.card.species === "crab";
      const slug = d.card.species === "berghia";
      const sprite = d.card.swims ? grammaSprite({}) : slug ? berghiaSprite({}) : crab ? crabSprite({}) : trochusSprite(viewKind, 0);
      const tints = d.card.swims ? GRAMMA_GHOST_RGB : slug ? BERGHIA_GHOST_RGB : crab ? CRAB_GHOST_RGB : undefined;
      const img = animalGhostImage(sprite, place.art.x, place.art.y, valid, tints);
      d.drawn = `${place.layer}:${Math.round(place.art.x)}:${Math.round(place.art.y)}:${valid}`;
      if (tank) tank.ghost(img, "__raw__");
      this.label.textContent = valid ? LAYER_NAME[place.layer] : d.card.swims ? "no open water" : "no surface nearby";
      this.label.hidden = false;
      return;
    }
    const { place } = this.placeAt(d.at.x, d.at.y);
    d.snapped = place && place.snapped ? place : null;
    if (!place) {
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

  keepLabel(text) {
    const label = this.label;
    if (!label) return;
    label.textContent = text;
    label.hidden = false;
    this.later(() => {
      if (this.label === label) this.dropLabel();
    }, LABEL_STAYS_MS);
  }

  async drop(x, y) {
    const d = this.drag;
    if (d.card.animal) return this.dropAnimal(x, y);
    const { card, spots } = d;
    d.at = { x, y };
    this.update();
    const { place } = this.placeAt(x, y);
    const tank = this.tankNow();
    const top = this.doc.elementFromPoint ? this.doc.elementFromPoint(x, y) : null;
    const over = place && !(top && top.closest && top.closest(".panel"));
    this.finish();
    if (!over) {
      this.dropLabel();
      return;
    }
    // where a frag can stand is the server's judgement (`spots`, the snap below); the snails'
    // surface check is not asked here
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

  async dropAnimal(x, y) {
    const { card } = this.drag;
    const place = this.animalPlaceAt(x, y);
    const tank = this.tankNow();
    const top = this.doc.elementFromPoint ? this.doc.elementFromPoint(x, y) : null;
    const over = place && !(top && top.closest && top.closest(".panel"));
    const valid = over && (card.swims ? place.open : animalSurfaceNearby(tank.scene, place.layer, place.x, place.y));
    this.finish();
    if (!over) {
      this.dropLabel();
      return;
    }
    if (!valid) {
      this.keepLabel(card.swims ? "no open water" : "no surface nearby");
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
