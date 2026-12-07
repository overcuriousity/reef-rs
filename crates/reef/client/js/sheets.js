// The species sheets: the menu's "Species" lists the tank's coral species, and a species opens
// its sheet (the shop's portrait and origin picture, the summary, the care statements with
// their sources, and each need checked against the tank now). While a sheet is open, a click
// on the tank asks whether a frag of the species could stand at that place (the place as for
// placing: shop.js, placeUnder). Everything shown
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
        row.value = needs.par_min == null ? "none is enough" :
          `≥ ${light(needs.par_min)} µmol; ` +
          (needs.par_stress == null ? "no stress" : `stress > ${light(needs.par_stress)}`) +
          (answer.stress_light_conditions ? ` (${answer.stress_light_conditions})` : "");
        row.note = `places ${of(c.places)}/${of(places.standable)}` + (has ? `; brightest ${light(c.value)} µmol` : "");
        break;
      case "current":
        row.value = needs.flow_min == null ? "none is enough" : `≥ ${speed(needs.flow_min)} m/s`;
        row.note = `places ${of(c.places)}/${of(places.standable)}` + (has ? `; fastest ${speed(c.value)} m/s` : "");
        break;
      case "temperature":
        row.value = `≤ ${plain(needs.temp_max_c)} °C`;
        row.note = `tank: ${plain(c.value)} °C`;
        break;
      case "saturation":
        row.value = `aragonite saturation ≥ ${plain(needs.omega_min)}`;
        row.note = `tank: ${plain(c.value)}`;
        break;
      case "food":
        row.value = (needs.feeds_on || []).join(" and ") || "food in the water";
        row.note = `water: ${figure(c.value) ?? "no reading"} mol C/m³`;
        break;
      default:
        row.note = figure(c.value) ?? "";
    }
    return row;
  });
}

// The fit of a frag at a place as rows of label and value: whether it can stand there (with the
// server's reason why not), and the place's light at noon and its current, each with the
// server's word on it against the species' needs.
export function fitRows(fit) {
  if (!fit.can_place) return [["Fits", fit.reason ? `no (${fit.reason})` : "no"]];
  return [
    ["Fits", "yes"],
    ["Noon light", typeof fit.par_noon === "number" ? `${light(fit.par_noon)} µmol (${fit.light})` : `none (${fit.light})`],
    ["Current", typeof fit.flow_m_s === "number" ? `${speed(fit.flow_m_s)} m/s (${fit.flow})` : `none (${fit.flow})`],
  ];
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
      if (asked === this.asked) this.part("note").textContent = `Species: not read (${err.message})`;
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
    this.part("note").textContent = "asking...";
    this.part("body").replaceChildren();
    let a;
    try {
      a = await this.api.get(`api/species/${encodeURIComponent(name)}`);
    } catch (err) {
      if (asked === this.asked) this.part("note").textContent = `Sheet: not read (${err.message})`;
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
    const fit = this.el("ul", "", "needs");
    fit.dataset.s = "fit";
    fit.append(this.row("Place", "click the tank"));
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
    const where = this.row("Place", `${layer === "front" ? "front" : "rock"} ${x}, ${y}`);
    line.replaceChildren(where, this.row("Fits", "asking..."));
    let rows;
    try {
      rows = fitRows(await this.api.get(`api/species/${encodeURIComponent(name)}/fit?layer=${layer}&x=${x}&y=${y}`));
    } catch (err) {
      rows = [["Fits", `not read (${err.message})`]];
    }
    if (asked !== this.asked || fitAsked !== this.fitAsked) return;
    line.replaceChildren(where, ...rows.map(([label, value]) => this.row(label, value)));
  }

  // A row of a label and its value.
  row(label, value) {
    const li = this.el("li");
    li.append(this.el("span", label, "label"), this.el("span", value, "value"));
    return li;
  }
}
