// The Care panel, for the key holder: feeding (the advice, feed now, the automatic feeder),
// water (the watched readings against their limits with a trend, change now, the automatic
// change), targets (temperature, alkalinity, calcium), the skimmer and wiping the front glass.
//
// The advice comes from the server (advice.js: AdviceSource; `GET api/advice`); the settings
// from `api/equipment`, read when the panel opens and after every accepted command. A form the
// keeper has typed into keeps what was typed until it is saved or the panel closes; the others
// follow the tank. Disabled while a fast forward or a run-in runs.
//
// The first part is pure.

import { trendArrow } from "./advice.js";
import { acceptedText, commandFor, explain, hhmm, sendCommand, shown } from "./controls.js";

const DAY_S = 86400;

// The default times of `meals` meals a day, seconds of the tank's day.
export function defaultTimes(meals) {
  return {
    1: [12 * 3600],
    2: [9 * 3600, 18 * 3600],
    3: [9 * 3600, 13.5 * 3600, 18 * 3600],
    4: [9 * 3600, 12 * 3600, 15 * 3600, 18 * 3600],
  }[meals] || [];
}

// One meal's food of `dayG` grams a day in `meals` meals. Throws, in words, on what is no amount.
export function perMealG(dayG, meals) {
  const g = typeof dayG === "number" ? dayG : String(dayG).trim() === "" ? NaN : Number(dayG);
  if (!Number.isFinite(g) || g <= 0) throw new Error("amount a day is not a number above 0");
  return g / meals;
}

// The meal times the advice names (two for a fish), else one at noon.
const advisedTimes = (advice) => advice?.feeding?.times_s ?? defaultTimes(1);

// What Feed now is filled with: one meal's worth of the day's suggestion, by the feeder's meals or, while
// it gives none, by the advised ones; 0 without advice.
export function feedNowG(advice, feeder) {
  const day = advice && advice.feeding ? advice.feeding.suggested_g_day : 0;
  if (!(day > 0)) return 0;
  return day / (feeder?.times_s?.length || advisedTimes(advice).length || 1);
}

// A mass as people write it: whole mg under 1 g, else g with one decimal.
export function massText(g) {
  if (!Number.isFinite(g)) return "–";
  return g < 1 ? `${Math.round(g * 1000)} mg` : `${g.toFixed(1)} g`;
}

// A concentration of the wire (mol/m³) in µmol/L, three significant figures; "–" for none.
export function micromolar(molM3) {
  if (typeof molM3 !== "number" || !Number.isFinite(molM3)) return "–";
  return String(Number((molM3 * 1000).toPrecision(3)));
}

// The next meal after `nowS` (seconds of the tank's day), or the first one tomorrow; null
// without meals.
export function nextMeal(timesS, nowS) {
  if (!timesS.length) return null;
  const sorted = [...timesS].sort((a, b) => a - b);
  return sorted.find((t) => t > nowS) ?? sorted[0];
}

// "HH:MM" as seconds of the day, or NaN.
function seconds(text) {
  const m = /^(\d{1,2}):(\d{2})$/.exec(String(text || ""));
  return m ? Number(m[1]) * 3600 + Number(m[2]) * 60 : NaN;
}

const NAMES = { No3: "Nitrate", Po4: "Phosphate", Tan: "Ammonia", No2: "Nitrite" };

// The form each field belongs to, and the form each command saves.
const FORM_OF_FIELD = {
  "feed-mg": "feed", "day-mg": "feeder", "feeder-on": "feeder", "change-pct": "change",
  "changer-on": "changer", every: "changer", pct: "changer", "t-temp": "targets", "t-alk": "targets", "t-ca": "targets",
  "turbine-0": "turbines", "turbine-1": "turbines",
};
const FORM_OF_COMMAND = {
  Feed: "feed", SetFeeder: "feeder", WaterChange: "change", SetWaterChanger: "changer",
  SetTempTarget: "targets", SetAlkTarget: "targets", SetCaTarget: "targets", SetTurbine: "turbines",
};
// The turbines' rows, in the order the server counts them (`SetTurbine`): where each stands.
const TURBINE_NAMES = ["Right, low", "Left, high"];

// ---- the page's part ----

export class Care {
  // `root`: the panel (index.html; parts by `data-care`); `keyNow()`: the key or null;
  // `onRefused(err)`: told of every refusal; `advice`: the page's AdviceSource.
  constructor(root, api, keyNow, onRefused, advice) {
    this.root = root;
    this.doc = root.ownerDocument;
    this.api = api;
    this.keyNow = keyNow;
    this.onRefused = onRefused;
    this.advice = advice;
    this.part = (name) => root.querySelector(`[data-care="${name}"]`);
    this.open = false;
    this.busy = false;
    this.running = false;
    this.equipment = null;
    this.readings = null;
    this.clockS = null;
    this.meals = 1;
    // the forms typed into since they were last saved (FORM_OF_FIELD)
    this.typed = new Set();
    this.build();
  }

  el(tag, text, attrs = {}, ...kids) {
    const e = this.doc.createElement(tag);
    if (text) e.textContent = text;
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
    e.append(...kids);
    return e;
  }

  input(name, attrs = {}) {
    return this.el("input", "", { "data-care": name, type: "number", step: "any", ...attrs });
  }

  // A row: a title, then the given parts.
  row(title, ...parts) {
    return this.el("div", "", { class: "row" }, this.el("span", title, { class: "title" }), ...parts);
  }

  build() {
    const button = (text, name, cls = "") => this.el("button", text, { type: "button", "data-care": name, ...(cls ? { class: cls } : {}) });
    const sw = (name, label) => this.el("label", "", { class: "switch" },
      this.el("input", "", { type: "checkbox", "data-care": name, "aria-label": label }), " on");

    // Feeding
    const feeding = this.el("section", "", { class: "care-part" },
      this.el("h3", "Feeding"),
      this.el("div", "", { class: "advice" },
        this.el("div", "", {}, this.el("span", "Suggested a day", { class: "label" }), this.el("b", "–", { "data-care": "suggested" })),
        this.el("div", "", {}, this.el("span", "Eaten yesterday", { class: "label" }), this.el("b", "–", { "data-care": "eaten" })),
        this.el("ul", "", { "data-care": "groups", class: "groups" })),
      this.el("form", "", { class: "row", "data-care": "feed-form" },
        this.el("span", "Feed now", { class: "title" }), this.input("feed-mg", { "aria-label": "Feed now, mg" }), " mg",
        this.el("button", "Feed", { type: "submit", class: "go" })));
    const meals = this.el("span", "", { class: "meals", role: "group", "aria-label": "Meals a day" },
      ...[1, 2, 3, 4].map((n) => this.el("button", String(n), { type: "button", "data-meals": String(n), "aria-pressed": "false" })));
    const feeder = this.el("div", "", { class: "box" },
      this.el("div", "", { class: "row" }, this.el("b", "Automatic feeder"), sw("feeder-on", "Automatic feeder on")),
      this.row("Meals a day", meals),
      this.row("At", this.el("span", "", { "data-care": "times", class: "times" })),
      this.row("A day", this.input("day-mg", { "aria-label": "Food a day, mg" }), " mg", button("Use suggested", "use-suggested")),
      this.el("div", "", { class: "row" }, this.el("span", "", { "data-care": "per-meal", class: "note" }), button("Save", "feeder-save", "go")));
    feeding.append(feeder);

    // Water
    const water = this.el("section", "", { class: "care-part" },
      this.el("h3", "Water ", {}, this.el("span", "Change due", { class: "tag warn", "data-care": "due", hidden: "" })),
      this.el("table", "", { class: "readings" },
        this.el("thead", "", {}, this.el("tr", "", {},
          this.el("th", "µmol/L"), this.el("th", "now"), this.el("th", "trend", { "data-care": "trend-head" }), this.el("th", "limit"))),
        this.el("tbody", "", { "data-care": "readings" })),
      this.el("form", "", { class: "row", "data-care": "change-form" },
        this.el("span", "Change now", { class: "title" }), this.input("change-pct", { "aria-label": "Water change now, percent" }), " %",
        this.el("span", "", { "data-care": "change-hint", class: "note warn" }),
        this.el("button", "Change", { type: "submit", class: "go" })),
      this.el("div", "", { class: "box" },
        this.el("div", "", { class: "row" }, this.el("b", "Automatic change"), sw("changer-on", "Automatic change on")),
        this.row("Every", this.input("every", { "aria-label": "Every, days" }), " d", this.input("pct", { "aria-label": "Share, percent" }), " %",
          button("Save", "changer-save", "go")),
        this.el("div", "", { "data-care": "next-change", class: "note" })));

    // Targets
    const target = (key, title, unit) => [
      this.el("span", title), this.el("span", "–", { "data-care": `n-${key}`, class: "now" }),
      this.input(`t-${key}`, { "aria-label": `${title} target` }), this.el("span", unit, { class: "unit" })];
    const targets = this.el("section", "", { class: "care-part" },
      this.el("h3", "Targets"),
      this.el("div", "", { class: "targets" },
        this.el("span", ""), this.el("span", "now", { class: "label now" }), this.el("span", "target", { class: "label" }), this.el("span", ""),
        ...target("temp", "Temperature", "°C"), ...target("alk", "Alkalinity", "meq/L"), ...target("ca", "Calcium", "mmol/L")),
      this.el("p", "", { class: "buttons" }, button("Save targets", "targets-save", "go")));

    // Turbines: tank volumes an hour
    const turbines = this.el("section", "", { class: "care-part", "data-care": "turbines" },
      this.el("h3", "Turbines"),
      ...TURBINE_NAMES.map((name, k) => this.el("div", "", { class: "row", "data-care": `turbine-row-${k}` },
        this.el("span", name, { class: "title" }),
        this.input(`turbine-${k}`, { "aria-label": `Turbine ${name}, tank volumes an hour`, min: "0" }), " ×/h")),
      this.el("p", "", { class: "buttons" }, button("Save", "turbines-save", "go")));

    // Skimmer
    const skimmer = this.el("section", "", { class: "care-part" },
      this.el("div", "", { class: "row" }, this.el("h3", "Skimmer"), sw("skimmer", "Skimmer on")));

    // Glass
    const glass = this.el("section", "", { class: "care-part" },
      this.el("div", "", { class: "row" }, this.el("h3", "Front glass"), button("Wipe the glass", "wipe-glass", "go")));

    this.part("body").replaceChildren(feeding, water, targets, turbines, skimmer, glass);

    // typing into a form keeps it from following the tank until it is saved
    for (const [name, form] of Object.entries(FORM_OF_FIELD)) {
      const mark = () => this.typed.add(form);
      this.part(name).addEventListener("input", mark);
      this.part(name).addEventListener("change", mark);
    }

    // what the controls do
    this.part("feed-form").addEventListener("submit", (e) => {
      e.preventDefault();
      this.command("Feed", { grams: Number(this.part("feed-mg").value) / 1000 });
    });
    for (const b of this.root.querySelectorAll("[data-meals]")) {
      b.addEventListener("click", () => {
        this.typed.add("feeder");
        this.setMeals(Number(b.getAttribute("data-meals")), this.timesFor(Number(b.getAttribute("data-meals"))));
      });
    }
    this.part("use-suggested").addEventListener("click", () => {
      const a = this.advice && this.advice.latest;
      if (a && a.feeding) this.part("day-mg").value = String(Math.round(a.feeding.suggested_g_day * 1000));
      this.typed.add("feeder");
      this.showPerMeal();
    });
    this.part("day-mg").addEventListener("input", () => this.showPerMeal());
    this.part("feeder-save").addEventListener("click", () => this.saveFeeder());
    this.part("change-form").addEventListener("submit", (e) => {
      e.preventDefault();
      this.command("WaterChange", { percent: this.part("change-pct").value });
    });
    this.part("changer-save").addEventListener("click", () => {
      // off keeps the share it had: no share needs typing to turn it off
      const on = this.part("changer-on").checked;
      const kept = this.equipment ? shown(this.equipment.changer.fraction * 100) : this.part("pct").value;
      this.command("SetWaterChanger", { every_days: on ? this.part("every").value : 0, percent: on ? this.part("pct").value : kept });
    });
    this.part("targets-save").addEventListener("click", () => this.saveTargets());
    this.part("turbines-save").addEventListener("click", () => this.saveTurbines());
    this.part("skimmer").addEventListener("change", () => this.command("SetSkimmer", { on: this.part("skimmer").checked }));
    this.part("wipe-glass").addEventListener("click", () => this.command("WipeGlass", {}));
  }

  say(text, bad = false) {
    const result = this.part("result");
    result.textContent = text;
    result.classList.toggle("bad", bad);
  }

  setOpen(open) {
    this.open = open;
    if (!open) {
      this.typed.clear();
      return;
    }
    this.readEquipment();
    if (this.advice) this.advice.refresh();
  }

  // The times of `n` meals a day: the advised ones when they are as many.
  timesFor(n) {
    const advised = advisedTimes(this.advice?.latest);
    return advised.length === n ? advised : defaultTimes(n);
  }

  // The meals a day and their times, into the feeder's form (more than four, as the server may
  // hold, are shown as they are, with no button pressed).
  setMeals(n, times) {
    this.meals = n;
    for (const b of this.root.querySelectorAll("[data-meals]")) b.setAttribute("aria-pressed", String(Number(b.getAttribute("data-meals")) === n));
    this.part("times").replaceChildren(...times.map((t, i) => {
      const input = this.el("input", "", { type: "time", "aria-label": `Meal ${i + 1}` });
      input.value = hhmm(t);
      input.addEventListener("input", () => {
        this.typed.add("feeder");
        this.showPerMeal();
      });
      return input;
    }));
    this.showPerMeal();
  }

  times() {
    return Array.from(this.part("times").querySelectorAll("input"), (i) => seconds(i.value));
  }

  showPerMeal() {
    let text = "";
    try {
      const g = perMealG(Number(this.part("day-mg").value) / 1000, this.meals);
      const next = this.clockS === null ? null : nextMeal(this.times().filter(Number.isFinite), this.clockS);
      text = `${massText(g)} a meal` + (next === null ? "" : ` · next ${hhmm(next)}`);
    } catch {
      text = "";
    }
    this.part("per-meal").textContent = text;
  }

  async readEquipment() {
    if (this.running) return;
    let e;
    try {
      e = await this.api.get("api/equipment");
    } catch (err) {
      return this.say(explain(err.status, err.text, true), true);
    }
    if (e.fast_forward || this.running) return;
    this.equipment = e;
    if (this.onEquipment) this.onEquipment(e);
    this.fillEquipment(e);
    this.showAdvice(this.advice ? this.advice.latest : null);
  }

  // The settings into the forms not typed into.
  fillEquipment(e) {
    if (!this.typed.has("feeder")) {
      const f = e.feeder;
      const on = f.times_s.length > 0;
      this.part("feeder-on").checked = on;
      if (on) {
        this.setMeals(f.times_s.length, f.times_s);
        this.part("day-mg").value = String(Math.round(f.grams * f.times_s.length * 1000));
      } else {
        // turned on again it starts from the advised meals of the grams it kept, else the suggestion
        const a = this.advice && this.advice.latest;
        this.setMeals(advisedTimes(a).length, advisedTimes(a));
        this.part("day-mg").value = f.grams > 0 ? String(Math.round(f.grams * 1000)) :
          a && a.feeding ? String(Math.round(a.feeding.suggested_g_day * 1000)) : "";
      }
    }
    if (!this.typed.has("changer")) {
      this.part("changer-on").checked = e.changer.every_days > 0;
      this.part("every").value = shown(e.changer.every_days > 0 ? e.changer.every_days : 7);
      this.part("pct").value = shown(e.changer.fraction * 100);
    }
    if (!this.typed.has("targets")) {
      this.part("t-temp").value = shown(e.heater.target_c);
      this.part("t-alk").value = shown(e.doser.alk_target);
      this.part("t-ca").value = shown(e.doser.ca_target);
    }
    this.part("skimmer").checked = Boolean(e.skimmer.on);
    const turbines = e.turbines || [];
    this.part("turbines").hidden = turbines.length === 0;
    TURBINE_NAMES.forEach((_, k) => {
      this.part(`turbine-row-${k}`).hidden = k >= turbines.length;
      const field = this.part(`turbine-${k}`);
      if (e.turbine_max !== undefined) field.setAttribute("max", String(e.turbine_max));
      if (!this.typed.has("turbines") && k < turbines.length) field.value = shown(Number(turbines[k].turnover_per_h.toPrecision(4)));
    });
    this.showPerMeal();
  }

  // The advice (or null) into the panel.
  showAdvice(a) {
    const feeding = a && a.feeding;
    this.part("suggested").textContent = feeding ? massText(feeding.suggested_g_day) : "–";
    const eaten = feeding ? feeding.groups.reduce((sum, g) => sum + (g.eaten_yesterday_g || 0), 0) : NaN;
    this.part("eaten").textContent = feeding ? massText(eaten) : "–";
    this.part("groups").replaceChildren(...(feeding ? feeding.groups : []).map((g) =>
      this.el("li", `${g.group} ${g.count} · ${massText(g.suggested_g_day)}`)));
    if (feeding) this.part("groups").append(this.el("li", `cap ${massText(feeding.cap_g_day)}`, { class: "note" }));
    if (this.equipment && !this.typed.has("feed")) this.part("feed-mg").value = String(Math.round(feedNowG(a, this.equipment.feeder) * 1000));
    // a feeder that is off and kept nothing starts from the suggestion once it comes
    if (feeding && !this.typed.has("feeder") && !this.part("feeder-on").checked && this.part("day-mg").value === "") {
      this.part("day-mg").value = String(Math.round(feeding.suggested_g_day * 1000));
      this.showPerMeal();
    }
    const water = a && a.water;
    this.part("due").hidden = !(water && water.due);
    this.part("trend-head").textContent = water && water.trend_days ? `${water.trend_days} d` : "trend";
    this.part("readings").replaceChildren(...(water ? water.readings : []).map((r) => {
      const arrow = trendArrow(r.trend_per_day, r.limit);
      const per = typeof r.trend_per_day === "number" ? `${arrow} ${r.trend_per_day >= 0 ? "+" : ""}${micromolar(r.trend_per_day)}/d` : "–";
      return this.el("tr", "", { class: r.over ? "over" : "" },
        this.el("td", NAMES[r.field] || r.field), this.el("td", micromolar(r.now)), this.el("td", per), this.el("td", micromolar(r.limit)));
    }));
    const pct = water && typeof water.suggested_fraction === "number" ? String(Math.round(water.suggested_fraction * 100)) : "";
    if (!this.typed.has("change")) {
      this.part("change-pct").value = pct;
      this.part("change-hint").textContent = pct ? "suggested" : "";
    }
    const next = water ? water.next_change_step : null;
    this.part("next-change").textContent = typeof next === "number" && a.step <= next ?
      `next in ${Math.max(0, Math.round((next - a.step) / 8640))} d` : "";
  }

  // Every frame: the targets' readings now, the tank's time of day, and whether a fast forward
  // or a run-in runs (the panel is disabled meanwhile, and read again when it ends).
  frame(frame) {
    const r = frame.readings || {};
    this.part("n-temp").textContent = Number.isFinite(r.temp_c) ? r.temp_c.toFixed(1) : "–";
    this.part("n-alk").textContent = Number.isFinite(r.alk) ? r.alk.toFixed(2) : "–";
    this.part("n-ca").textContent = Number.isFinite(r.ca) ? r.ca.toFixed(1) : "–";
    if (typeof frame.unix_s === "number") {
      this.clockS = (((frame.unix_s + (frame.utc_offset_minutes || 0) * 60) % DAY_S) + DAY_S) % DAY_S;
    }
    const running = Boolean(frame.mode && (frame.mode.FastForward || frame.mode.RunIn));
    if (running === this.running) return;
    this.running = running;
    this.part("fields").disabled = running;
    if (!running && this.open) this.readEquipment();
  }

  async saveFeeder() {
    if (!this.part("feeder-on").checked) {
      const grams = this.equipment ? this.equipment.feeder.grams : 0;
      return this.send({ SetFeeder: { times_s: [], grams } });
    }
    let grams;
    try {
      grams = perMealG(Number(this.part("day-mg").value === "" ? NaN : this.part("day-mg").value) / 1000, this.meals);
    } catch (err) {
      return this.say(err.message, true);
    }
    const times = this.times();
    if (times.some((t) => !Number.isFinite(t))) return this.say("a meal has no time", true);
    this.send({ SetFeeder: { times_s: times, grams: Number(grams.toPrecision(12)) } });
  }

  // The targets that differ from the settings, one command after another.
  async saveTargets() {
    const e = this.equipment;
    const wanted = [
      ["SetTempTarget", { celsius: this.part("t-temp").value }, e && e.heater.target_c],
      ["SetAlkTarget", { meq_l: this.part("t-alk").value }, e && e.doser.alk_target],
      ["SetCaTarget", { mmol_l: this.part("t-ca").value }, e && e.doser.ca_target],
    ].filter(([, values, now]) => {
      // a value shown rounded (`shown`) and not changed is not sent again
      const typed = String(Object.values(values)[0]).trim();
      return typed !== shown(now) && Number(typed) !== now;
    });
    if (!wanted.length) return this.say("no change");
    for (const [form, values] of wanted) {
      const ok = await this.command(form, values);
      if (!ok) return;
    }
  }

  // Each turbine whose field was changed, in order.
  async saveTurbines() {
    const now = (this.equipment && this.equipment.turbines) || [];
    const wanted = now.map((t, k) => [k, String(this.part(`turbine-${k}`).value).trim(), t.turnover_per_h])
      .filter(([k, typed, was]) => k < TURBINE_NAMES.length && typed !== shown(Number(was.toPrecision(4))) && Number(typed) !== was);
    if (!wanted.length) return this.say("no change");
    for (const [turbine, typed] of wanted) {
      const ok = await this.command("SetTurbine", { turbine, turnover_per_h: typed });
      if (!ok) return;
    }
  }

  async command(form, values) {
    let body;
    try {
      body = commandFor(form, values);
    } catch (err) {
      this.say(err.message, true);
      return false;
    }
    return this.send(body);
  }

  // One request at a time; the result in words; the settings and the advice read again.
  async send(body) {
    const key = this.keyNow();
    if (key === null || this.busy) return false;
    this.busy = true;
    this.say("sending...");
    try {
      const answer = await sendCommand(this.api, key, body);
      this.say(acceptedText(answer), !answer.saved);
      // the form saved follows the tank again
      this.typed.delete(FORM_OF_COMMAND[Object.keys(body)[0]]);
      this.readEquipment();
      if (this.advice) this.advice.refresh();
      return true;
    } catch (err) {
      this.say(explain(err.status, err.text), true);
      this.onRefused(err);
      return false;
    } finally {
      this.busy = false;
    }
  }
}
