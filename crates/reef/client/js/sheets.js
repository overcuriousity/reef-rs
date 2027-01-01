// The Species panel: living-tank summary of corals, animals (including hidden pools), and
// microbe functional groups — numbers, metabolism, reproduction, wellbeing, and 30-day
// population growth and deaths from `GET api/living`.
//
// Also exports `sheetRows` and `fitRows` used by the Shop panel for species reference checks.
// The first part is pure; `Sheets` is the page's.

import { retryDelayMs } from "./api.js";
import { figure } from "./readouts.js";

const REFRESH_MS = 10000;

// Light in whole µmol photons/m²/s, current in m/s to the hundredth.
const light = (v) => String(Math.round(v));
const speed = (v) => v.toFixed(2);
// three figures at most, without the trailing zeros; "?" for what is no number
const plain = (v) => (typeof v === "number" && Number.isFinite(v) ? String(Number(v.toPrecision(3))) : "?");
const pct = (v) => (typeof v === "number" && Number.isFinite(v) ? `${Math.round(100 * v)} %` : "–");
const umol = (v) => (typeof v === "number" && Number.isFinite(v) ? plain(v * 1000) : "?");
const signed = (v) => {
  if (typeof v !== "number" || !Number.isFinite(v)) return "–";
  if (v === 0) return "0";
  return `${v > 0 ? "+" : ""}${figure(v)}`;
};
const signedInt = (v) => {
  if (typeof v !== "number" || !Number.isFinite(v)) return "–";
  const r = Math.round(v);
  return r > 0 ? `+${r}` : String(r);
};
const signedPct = (v) => {
  if (typeof v !== "number" || !Number.isFinite(v)) return "";
  const r = Math.round(v);
  return ` (${r > 0 ? "+" : ""}${r} %)`;
};
const whole = (v) => (typeof v === "number" && Number.isFinite(v) ? String(Math.round(v)) : "0");

// The rows of a species' live checks (corals and sold animals), used by the Shop panel:
// each `{ label, value, met, note }`.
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
        row.value = needs.flow_min == null ? "none is enough" : `≥ ${speed(needs.flow_min)} m/s` +
          (needs.flow_grow == null ? "" : `; grows from ${speed(needs.flow_grow)}`);
        row.note = `places ${of(c.places)}/${of(places.standable)}` + (has ? `; fastest ${speed(c.value)} m/s` : "");
        break;
      case "temperature":
        row.value = needs.temp_min_c != null
          ? `${plain(needs.temp_min_c)}–${plain(needs.temp_max_c)} °C`
          : `≤ ${plain(needs.temp_max_c)} °C`;
        row.note = `tank: ${plain(c.value)} °C`;
        break;
      case "saturation":
        row.value = `aragonite saturation ≥ ${plain(needs.omega_min)}`;
        row.note = `tank: ${plain(c.value)}`;
        break;
      case "oxygen":
        row.value = `≥ ${umol(c.limit ?? needs.o2_safe)} µmol/L`;
        row.note = `tank: ${umol(c.value)} µmol/L`;
        break;
      case "ammonia":
        row.value = `≤ ${umol(c.limit ?? needs.tan_limit)} µmol/L`;
        row.note = `tank: ${umol(c.value)} µmol/L`;
        break;
      case "nitrite":
        row.value = `≤ ${umol(c.limit ?? needs.no2_limit)} µmol/L`;
        row.note = `tank: ${umol(c.value)} µmol/L`;
        break;
      case "stocking":
        row.value = needs.stocking_l_per_head ? `${plain(needs.stocking_l_per_head)} L/head` : "tank capacity";
        row.note = `now ${of(c.value)} / ${of(c.limit)}`;
        break;
      case "anemones":
        row.label = "food";
        row.value = "glass anemones only";
        row.note = c.value > 0 ? `tank: ${whole(c.value)}` : "tank: none, it would starve";
        break;
      case "food":
        row.value = (needs.feeds_on || []).join(", ") || "food in water";
        row.note = c.limit != null ? `fed: ${plain(c.value * 1000)} mg a day, ≥ ${plain(c.limit * 1000)}`
          : answer.kind === "animal"
          ? `films: ${figure(c.value) ?? "0"} mol C`
          : `water: ${figure(c.value) ?? "no reading"} mol C/m³`;
        break;
      default:
        row.note = figure(c.value) ?? "";
    }
    return row;
  });
}

// The fit of a frag at a place as rows of label and value.
export function fitRows(fit) {
  if (!fit.can_place) return [["Fits", fit.reason ? `no (${fit.reason})` : "no"]];
  // a current it lives in can still be too slow to grow in
  const slow = fit.flow === "ok" && typeof fit.flow_grow === "number" && fit.flow_m_s < fit.flow_grow;
  return [
    ["Fits", "yes"],
    ["Noon light", typeof fit.par_noon === "number" ? `${light(fit.par_noon)} µmol (${fit.light})` : `none (${fit.light})`],
    ["Current", typeof fit.flow_m_s === "number" ? `${speed(fit.flow_m_s)} m/s (${fit.flow}${slow ? ", slow growth" : ""})` : `none (${fit.flow})`],
  ];
}

// Formats `GET api/living` into structured summary cards for Corals, Animals, and Microbes.
export function livingSections(answer) {
  const a = answer || {};
  const win = a.window_days || 30;
  const corals = (a.corals || []).map((c) => {
    const m = c.metabolism || {};
    const r = c.reproduction || {};
    const w = c.wellbeing || {};
    const d = c.delta_30d || {};
    const countParts = [`${c.colonies ?? 0} live`];
    if (c.dead_colonies > 0) countParts.push(`${c.dead_colonies} dead`);
    if (c.adrift > 0) countParts.push(`${c.adrift} adrift`);
    const growthText = d.days > 0
      ? `${signed(d.carbon_c)} mol C${signedPct(d.carbon_pct)} · died ${d.died ?? 0}`
      : "no history yet";
    return {
      title: c.latin || c.name,
      rows: [
        ["Numbers", `${countParts.join(", ")} · ${figure(c.carbon_c) ?? "0"} mol C`],
        ["Metabolism", `fix ${figure(m.fixed_c) ?? "0"} · eat ${figure(m.eaten_c) ?? "0"} · burn ${figure(m.burnt_c) ?? "0"}`],
        ["Reproduction", `spawn ${r.spawned_30d ?? r.spawned ?? 0} · split ${r.split_30d ?? r.split ?? 0}`],
        ["Wellbeing", `res ${pct(w.reserve_share)} · stress ${figure(w.stress) ?? "0"} · polyps ${pct(w.ext_mean)}`],
        [`${win} d`, growthText],
      ],
    };
  });

  const animals = (a.animals || []).map((x) => {
    const m = x.metabolism || {};
    const r = x.reproduction || {};
    const w = x.wellbeing || {};
    const d = x.delta_30d || {};
    const headDetail = x.hidden_heads > 0
      ? `${whole(x.heads)} (${whole(x.visible_heads)} out, ${whole(x.hidden_heads)} hid)`
      : whole(x.heads);
    const reproParts = x.plan === "Forager"
      ? [`eggs ${whole(r.eggs)}`, `set ${whole(r.settled)}`, `larvae ${whole(x.larvae)}`,
        ...(x.spirals > 0 ? [`egg spirals ${whole(x.spirals)}`] : []),
        ...(x.young > 0 ? [`young under 3 mm ${whole(x.young)}`] : []),
        ...(x.shed_shells > 0 ? [`shed shells ${whole(x.shed_shells)}`] : [])]
      : [`born ${r.born ?? 0}/d`, `brood ${r.brooding ?? 0}`];
    const growthText = d.days > 0
      ? `${signedInt(d.heads)}${signedPct(d.heads_pct)} · +${d.born ?? 0} / −${d.died ?? 0}`
      : "no history yet";
    return {
      title: x.latin || x.name,
      rows: [
        ["Numbers", `${headDetail} · ${figure(x.carbon_c) ?? "0"} mol C`],
        ["Metabolism", `eat ${figure(m.eaten_c) ?? "0"} · burn ${figure(m.burnt_c) ?? "0"} mol C/d`],
        ["Reproduction", reproParts.join(" · ")],
        ["Wellbeing", `res ${pct(w.reserve_share)} · harm ${figure(w.harm) ?? "0"}`],
        [`${win} d`, growthText],
      ],
    };
  });

  const microbes = (a.microbes || []).map((m) => {
    const d = m.delta_30d || {};
    const growthText = d.days > 0
      ? `${signed(d.carbon_c)} mol C${signedPct(d.carbon_pct)}`
      : "no history yet";
    return {
      title: m.label || m.group,
      rows: [
        ["Numbers", `${m.strains ?? 0} strains · ${figure(m.carbon_c) ?? "0"} mol C`],
        ["Open water", pct(m.open_water_share)],
        [`${win} d`, growthText],
      ],
    };
  });

  return { corals, animals, microbes, windowDays: win, microbeEvents: a.microbe_events_30d || null };
}

// ---- the page's part ----

// `root`: `#species` panel (parts by `data-s`), `api`: Api, `isLive()`: stream live check.
export class Sheets {
  constructor(root, api, isLive = () => true) {
    this.root = root;
    this.doc = root.ownerDocument;
    this.api = api;
    this.isLive = typeof isLive === "function" ? isLive : () => true;
    this.part = (name) => root.querySelector(`[data-s="${name}"]`);
    this.open = false;
    this.sleeping = false;
    this.failures = 0;
    this.timer = null;
    this.asked = 0;
  }

  setOpen(open) {
    this.open = open;
    clearTimeout(this.timer);
    this.timer = null;
    this.asked++;
    if (!open) {
      this.sleeping = false;
      return;
    }
    this.failures = 0;
    this.sleeping = false;
    this.refresh();
  }

  wake() {
    if (!this.open || !this.sleeping) return;
    this.sleeping = false;
    this.refresh();
  }

  el(tag, text, className) {
    const e = this.doc.createElement(tag);
    if (text !== undefined) e.textContent = text;
    if (className) e.className = className;
    return e;
  }

  async refresh() {
    if (!this.open) return;
    if (this.doc.hidden || !this.isLive()) {
      this.sleeping = true;
      return;
    }
    const asked = ++this.asked;
    let answer = null;
    let err = null;
    try {
      answer = await this.api.get("api/living");
    } catch (e) {
      err = e;
    }
    if (asked !== this.asked || !this.open) return;
    let wait = REFRESH_MS;
    if (answer) {
      this.failures = 0;
      this.part("note").textContent = "";
      this.render(answer);
    } else {
      this.failures++;
      wait = retryDelayMs(REFRESH_MS, this.failures, err && err.retryAfterS);
      this.part("note").textContent = `not read: ${(err && (err.text || err.message)) || "error"}`;
    }
    this.timer = setTimeout(() => this.refresh(), wait);
  }

  render(answer) {
    const s = livingSections(answer);
    const parts = [];
    const addSection = (heading, items, emptyText) => {
      parts.push(this.el("h3", heading));
      if (items.length === 0) {
        parts.push(this.el("p", emptyText, "none"));
        return;
      }
      for (const item of items) {
        const card = this.el("div", undefined, "living-card");
        card.append(this.el("h4", item.title));
        const dl = this.el("dl");
        for (const [k, v] of item.rows) dl.append(this.el("dt", k), this.el("dd", v));
        card.append(dl);
        parts.push(card);
      }
    };
    addSection("Corals", s.corals, "none living");
    addSection("Animals", s.animals, "none living");
    addSection("Microbes", s.microbes, "none living");
    if (s.microbeEvents && (s.microbeEvents.born > 0 || s.microbeEvents.died > 0)) {
      parts.push(this.el("p", `Strains ${s.windowDays} d: +${s.microbeEvents.born} / −${s.microbeEvents.died}`, "note"));
    }
    this.part("body").replaceChildren(...parts);
  }
}
