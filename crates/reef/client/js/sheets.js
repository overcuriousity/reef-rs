// The species sheets: the menu's "Species" lists the tank's coral species, and a species opens
// its sheet (the shop's portrait and origin picture, the summary, the care statements with
// their sources, and each need checked against the tank now). While a sheet is open, a click
// on the tank asks whether a frag of the species could stand at that place. Everything shown
// is the server's answer to `api/species`, `api/species/NAME` and `api/species/NAME/fit`.
//
// The first part is pure; `Sheets` is the page's.

import { ART_OF_SPECIES } from "./coralscene.js";
import { figure } from "./readouts.js";

// Light in whole µmol photons/m²/s, current in m/s to the hundredth.
const light = (v) => String(Math.round(v));
const speed = (v) => v.toFixed(2);
// three figures at most, without the trailing zeros; "?" for what is no number
const plain = (v) => (typeof v === "number" && Number.isFinite(v) ? String(Number(v.toPrecision(3))) : "?");

// The rows of a sheet from its answer: one per check, in the server's order (light, current,
// temperature, saturation for a stony coral only, food), each `{ label, value, met, note }`:
// `value` what the species needs, `met` the server's verdict for the tank now (true, false, or
// null where it gave none), `note` what the tank has.
export function sheetRows(answer) {
  const needs = answer.needs || {};
  const places = answer.places || {};
  const of = (n) => (typeof n === "number" ? n : "?");
  return (answer.checks || []).map((c) => {
    const row = { label: c.need, value: "", met: typeof c.met === "boolean" ? c.met : null, note: "" };
    const has = typeof c.value === "number";
    switch (c.need) {
      case "light":
        row.value = needs.par_min == null ? "no light is enough" :
          `at least ${light(needs.par_min)} µmol; ` +
          (needs.par_stress == null ? "no light is too much" : `stress above ${light(needs.par_stress)}`) +
          (answer.stress_light_conditions ? ` (${answer.stress_light_conditions})` : "");
        row.note = `met at ${of(c.places)} of ${of(places.standable)} places` +
          (has ? `; the brightest has ${light(c.value)} µmol at noon` : "");
        break;
      case "current":
        row.value = needs.flow_min == null ? "no current is enough" : `at least ${speed(needs.flow_min)} m/s`;
        row.note = `met at ${of(c.places)} of ${of(places.standable)} places` +
          (has ? `; the fastest has ${speed(c.value)} m/s` : "");
        break;
      case "temperature":
        row.value = `at most ${plain(needs.temp_max_c)} °C`;
        row.note = `the tank: ${plain(c.value)} °C`;
        break;
      case "saturation":
        row.value = `aragonite saturation at least ${plain(needs.omega_min)}`;
        row.note = `the tank: ${plain(c.value)}`;
        break;
      case "food":
        row.value = (needs.feeds_on || []).join(" and ") || "food in the water";
        row.note = `the water holds ${figure(c.value) ?? "no reading"} mol C/m³`;
        break;
      default:
        row.note = figure(c.value) ?? "";
    }
    return row;
  });
}

// The fit of a frag at a place, in one sentence: whether it can stand there with the place's
// light at noon and its current against the species' needs, or the server's reason why not.
export function fitText(fit) {
  if (!fit.can_place) return fit.reason ? `A frag cannot stand here: ${fit.reason}.` : "A frag cannot stand here.";
  const lit = typeof fit.par_noon === "number" ? `Light at noon ${light(fit.par_noon)}` : "Light at noon none";
  const current = typeof fit.flow_m_s === "number" ? `Current ${speed(fit.flow_m_s)} m/s` : "Current none";
  return `A frag can stand here. ${lit}: ${fit.light}. ${current}: ${fit.flow}.`;
}

// The place a click on art pixel (artX, artY) asks the fit of: the fine cell clicked, in the
// rock layer; on the front bed (the front layer's sand or rock, `frontKinds` per cell of
// `cellPx` art pixels, `width` × `height` cells) the front layer's lowest fine row of the water
// cell above the bed in that column, where a frag set on the bed would stand.
export function fitPlace(frontKinds, width, height, cellPx, artX, artY) {
  const x = Math.floor(artX / 2);
  const rock = { layer: "rock", x, y: Math.floor(artY / 2) };
  const cx = Math.floor(artX / cellPx);
  let cy = Math.floor(artY / cellPx);
  if (!frontKinds || cx < 0 || cx >= width || cy < 0 || cy >= height) return rock;
  if (frontKinds[cy * width + cx] === 0) return rock;
  while (cy >= 0 && frontKinds[cy * width + cx] !== 0) cy--;
  if (cy < 0) return rock;
  return { layer: "front", x, y: ((cy + 1) * cellPx) / 2 - 1 };
}

// ---- the page's part ----

const MARK = { true: "met now", false: "not met now", null: "not known" };

// `root`: the panel (index.html; parts by `data-s`), `api` the page's Api, `shop` the URL of the
// shop's pictures (ending in "/"). `setOpen` is told when the menu opens or closes the panel.
export class Sheets {
  constructor(root, api, shop) {
    this.root = root;
    this.doc = root.ownerDocument;
    this.api = api;
    this.shop = shop;
    this.part = (name) => root.querySelector(`[data-s="${name}"]`);
    // the species whose sheet is shown, or null
    this.name = null;
    // counts what was asked, so that a late answer for something else is dropped
    this.asked = 0;
    // counts the fits asked: only the last one's answer is shown
    this.fitAsked = 0;
    this.part("back").addEventListener("click", () => this.showList());
  }

  // Whether a sheet is open, so that a click on the tank asks its fit.
  get sheetOpen() {
    return !this.root.hidden && this.name !== null;
  }

  setOpen(open) {
    if (open) this.showList();
    else {
      this.asked++;
      this.name = null;
    }
  }

  el(tag, text, className) {
    const e = this.doc.createElement(tag);
    if (text !== undefined) e.textContent = text;
    if (className) e.className = className;
    return e;
  }

  async showList() {
    const asked = ++this.asked;
    this.name = null;
    this.part("back").hidden = true;
    this.part("title").textContent = "Species";
    this.part("note").textContent = "";
    this.part("body").replaceChildren();
    let list;
    try {
      list = await this.api.get("api/species");
    } catch (err) {
      if (asked === this.asked) this.part("note").textContent = `the species could not be read: ${err.message}`;
      return;
    }
    if (asked !== this.asked) return;
    const ul = this.el("ul", undefined, "species-list");
    for (const s of list) {
      const button = this.el("button");
      button.type = "button";
      button.dataset.species = s.name;
      button.append(this.el("span", s.latin, "latin"), this.el("span", (s.forms || []).join(", "), "forms"));
      button.addEventListener("click", () => this.showSheet(s.name));
      const li = this.el("li");
      li.append(button);
      ul.append(li);
    }
    if (list.length === 0) ul.append(this.el("li", "the tank has no coral species", "none"));
    this.part("body").replaceChildren(ul);
  }

  async showSheet(name) {
    const asked = ++this.asked;
    this.name = name;
    this.part("back").hidden = false;
    this.part("title").textContent = name;
    this.part("note").textContent = "asking the tank...";
    this.part("body").replaceChildren();
    let a;
    try {
      a = await this.api.get(`api/species/${encodeURIComponent(name)}`);
    } catch (err) {
      if (asked === this.asked) this.part("note").textContent = `the sheet could not be read: ${err.message}`;
      return;
    }
    if (asked !== this.asked) return;
    this.part("note").textContent = "";
    this.part("title").textContent = a.latin;
    this.part("body").replaceChildren(...this.sheet(a));
  }

  sheet(a) {
    const parts = [];
    const art = ART_OF_SPECIES[a.name];
    const picture = (file, alt) => {
      const img = this.el("img");
      img.src = `${this.shop}${file}`;
      img.alt = alt;
      return img;
    };
    if (art) {
      const portraits = this.el("p", undefined, "portraits");
      for (const f of a.forms || []) {
        const fig = this.el("figure");
        fig.append(picture(`${art}_${f.name}_portrait.png`, `${a.latin}, ${f.name}`), this.el("figcaption", f.name));
        portraits.append(fig);
      }
      parts.push(portraits);
    }
    const sheet = a.sheet || {};
    parts.push(this.el("p", sheet.summary || ""));
    parts.push(this.el("h3", "Origin"));
    const origin = this.el("div", undefined, "origin");
    if (art) origin.append(picture(`${art}_origin.png`, `where ${a.latin} comes from`));
    origin.append(this.el("p", sheet.origin || a.origin || ""));
    parts.push(origin);
    parts.push(this.el("h3", "Care"));
    const care = this.el("ul", undefined, "care");
    for (const s of sheet.care || []) {
      const li = this.el("li", s.text);
      li.append(this.el("span", s.source === "recalled" ? "recalled, not checked against a source" : s.source, "source"));
      care.append(li);
    }
    parts.push(care);
    parts.push(this.el("h3", "Its needs, and this tank now"));
    const rows = this.el("ul", undefined, "needs");
    rows.dataset.s = "rows";
    for (const r of sheetRows(a)) {
      const li = this.el("li");
      li.dataset.need = r.label;
      li.append(this.el("span", r.label, "label"), this.el("span", MARK[r.met], `mark met-${r.met}`),
        this.el("span", r.value, "value"), this.el("span", r.note, "note"));
      rows.append(li);
    }
    parts.push(rows);
    parts.push(this.el("h3", "A place in the tank"));
    const fit = this.el("p", "Click a place in the tank: the sheet says whether a frag could stand there.", "note");
    fit.dataset.s = "fit";
    parts.push(fit);
    return parts;
  }

  // The fit of a frag of the open sheet's species at fine cell (x, y) of `layer` ("rock" or
  // "front").
  async fitAt(layer, x, y) {
    if (!this.sheetOpen) return;
    const name = this.name;
    const line = this.part("body").querySelector('[data-s="fit"]');
    // (the sheet's answer has not come yet)
    if (!line) return;
    const asked = this.asked;
    const fitAsked = ++this.fitAsked;
    const where = `${layer === "front" ? "front layer" : "rock layer"}, fine cell ${x}, ${y}`;
    line.textContent = `${where}: asking the tank...`;
    let text;
    try {
      text = fitText(await this.api.get(`api/species/${encodeURIComponent(name)}/fit?layer=${layer}&x=${x}&y=${y}`));
      line.classList.remove("note");
    } catch (err) {
      text = `the place could not be judged: ${err.message}`;
    }
    if (asked !== this.asked || fitAsked !== this.fitAsked) return;
    line.textContent = `${where}: ${text}`;
  }
}
