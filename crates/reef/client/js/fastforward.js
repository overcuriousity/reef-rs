// The Fast forward panel, for the key holder: how many days, how the tank is fed meanwhile (by
// its livestock, by the keeper's feeder, or not at all) and how its water is changed (by the
// keeper's automatic change, when due, on a schedule of its own, or not at all), what that will
// use, and the run's progress. `POST api/fast-forward` with the choices (the server's
// `FastForwardPlan`); the keeper's feeder and changer come back when it ends.
//
// The first part is pure.

import { figure, STEPS_PER_DAY } from "./readouts.js";
import { explain } from "./controls.js";
import { massText, micromolar } from "./care.js";

// The request's body for the panel's choices. Throws, in words, on days that are no whole
// number of 1 or more, and on a schedule of its own that is no number.
export function fastForwardBody({ days, feeding, water, everyDays, percent }) {
  if (!Number.isInteger(days) || days < 1) throw new Error("days must be a whole number, 1 or more");
  if (water !== "custom") return { days, feeding, water };
  const every = String(everyDays ?? "").trim() === "" ? NaN : Number(everyDays);
  const share = String(percent ?? "").trim() === "" ? NaN : Number(percent) / 100;
  if (!Number.isFinite(every)) throw new Error("every is not a number");
  if (!Number.isFinite(share)) throw new Error("percent is not a number");
  return { days, feeding, water: { every_days: every, fraction: share } };
}

// What a run with these choices will use: food in grams (null without what to reckon it by)
// and the water changes (null when they come when due; 0 for a change of no water).
export function estimate({ days, feeding, water, everyDays, percent, advice, equipment }) {
  let foodG = 0;
  if (feeding === "livestock") foodG = advice && advice.feeding ? advice.feeding.suggested_g_day * days : null;
  else if (feeding === "feeder") foodG = equipment ? equipment.feeder.times_s.length * equipment.feeder.grams * days : null;
  let changes = 0;
  const every = water === "changer" ? (equipment ? equipment.changer.every_days : NaN) : water === "custom" ? Number(everyDays) : NaN;
  if (water === "due") changes = null;
  else if (water === "changer" || water === "custom") {
    // a change of no water is no change
    const share = water === "changer" ? (equipment ? equipment.changer.fraction : NaN) : Number(percent);
    if (share === 0) changes = 0;
    else changes = every > 0 ? Math.floor(days / every) : water === "changer" && equipment ? 0 : null;
  }
  return { foodG, changes };
}

const QUICK_DAYS = [1, 3, 7, 14, 30];

// ---- the page's part ----

export class FastForward {
  // `root`: the panel (index.html; parts by `data-ff`); `keyNow()`: the key or null;
  // `onRefused(err)`: told of every refusal; `advice`: the page's AdviceSource.
  constructor(root, api, keyNow, onRefused, advice) {
    this.root = root;
    this.doc = root.ownerDocument;
    this.api = api;
    this.keyNow = keyNow;
    this.onRefused = onRefused;
    this.advice = advice;
    this.part = (name) => root.querySelector(`[data-ff="${name}"]`);
    this.open = false;
    this.busy = false;
    this.running = false;
    this.equipment = null;
    this.build();
  }

  el(tag, text, attrs = {}, ...kids) {
    const e = this.doc.createElement(tag);
    if (text) e.textContent = text;
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
    e.append(...kids);
    return e;
  }

  // A radio row: its choice, a title and a line of figures (`data-ff` = sub).
  option(name, value, title, sub, checked = false, ...extra) {
    const input = this.el("input", "", { type: "radio", name, value });
    input.checked = checked;
    // a browser unchecks the group's others itself; doing it here too keeps the reading single
    input.addEventListener("change", () => {
      for (const r of this.root.querySelectorAll(`input[name="${name}"]`)) if (r !== input) r.checked = false;
      this.update();
    });
    const text = this.el("span", "", { class: "text" }, this.el("span", title, { class: "name" }));
    if (sub) text.append(this.el("span", "", { class: "sub", "data-ff": sub }));
    return this.el("label", "", { class: "option" }, input, text, ...extra);
  }

  build() {
    const days = this.el("div", "", { class: "row" },
      ...QUICK_DAYS.map((n) => this.el("button", String(n), { type: "button", "data-days": String(n), "aria-pressed": String(n === 7) })),
      this.el("input", "", { type: "number", min: "1", step: "1", "data-ff": "days", "aria-label": "Days" }));
    const every = this.el("input", "", { type: "number", step: "any", "data-ff": "every", "aria-label": "Every, days" });
    const pct = this.el("input", "", { type: "number", step: "any", "data-ff": "pct", "aria-label": "Share, percent" });
    every.value = "7";
    pct.value = "15";
    const custom = this.el("span", "", { class: "inline" }, every, " d ", pct, " %");
    const fields = this.el("fieldset", "", { "data-ff": "fields" },
      this.el("h3", "Days"), days,
      this.el("h3", "Feeding"),
      this.option("feed", "livestock", "By livestock", "feed-livestock", true),
      this.option("feed", "feeder", "My feeder", "feed-feeder"),
      this.option("feed", "none", "None", null),
      this.el("h3", "Water change"),
      this.option("water", "changer", "My automatic change", "water-changer"),
      this.option("water", "due", "When due", "water-due", true),
      this.option("water", "custom", "Every", null, false, custom),
      this.option("water", "none", "None", null),
      this.el("div", "", { class: "advice summary" },
        this.el("div", "", {}, this.el("span", "Food", { class: "label" }), this.el("b", "–", { "data-ff": "food" })),
        this.el("div", "", {}, this.el("span", "Changes", { class: "label" }), this.el("b", "–", { "data-ff": "changes" })),
        this.el("div", "", {}, this.el("span", "Dosers", { class: "label" }), this.el("b", "as set"))),
      this.el("p", "", { class: "buttons" }, this.el("button", "Start 7 days", { type: "button", class: "go", "data-ff": "start" })));
    const running = this.el("div", "", { "data-ff": "running", class: "running", hidden: "" },
      this.el("div", "", { class: "row" }, this.el("span", "", { "data-ff": "progress" }), this.el("span", "", { "data-ff": "no3", class: "note" })),
      this.el("div", "", { class: "meter" }, this.el("div", "", { "data-ff": "bar" })));
    this.part("body").replaceChildren(fields, running);
    this.part("days").value = "7";
    for (const b of this.root.querySelectorAll("[data-days]")) {
      b.addEventListener("click", () => {
        this.part("days").value = b.getAttribute("data-days");
        this.update();
      });
    }
    this.part("days").addEventListener("input", () => this.update());
    every.addEventListener("input", () => this.update());
    pct.addEventListener("input", () => this.update());
    this.part("start").addEventListener("click", () => this.start());
    this.update();
  }

  say(text, bad = false) {
    const result = this.part("result");
    result.textContent = text;
    result.classList.toggle("bad", bad);
  }

  chosen(name) {
    for (const r of this.root.querySelectorAll(`input[name="${name}"]`)) if (r.checked) return r.getAttribute("value");
    return null;
  }

  choices() {
    return {
      days: Number(this.part("days").value),
      feeding: this.chosen("feed"),
      water: this.chosen("water"),
      everyDays: this.part("every").value,
      percent: this.part("pct").value,
    };
  }

  setOpen(open) {
    this.open = open;
    if (!open) return;
    this.readEquipment();
    if (this.advice) this.advice.refresh();
  }

  async readEquipment() {
    if (this.running) return;
    try {
      const e = await this.api.get("api/equipment");
      if (!e.fast_forward) this.show(this.advice ? this.advice.latest : null, e);
    } catch {
      // the figures stay as they were
    }
  }

  // The figures of the choices: today's suggestion, the keeper's feeder and changer.
  show(advice, equipment) {
    if (equipment) this.equipment = equipment;
    const e = this.equipment;
    const feeding = advice && advice.feeding;
    this.part("feed-livestock").textContent = feeding ? `${massText(feeding.suggested_g_day)}/d now · follows growth` : "";
    this.part("feed-feeder").textContent = e ?
      (e.feeder.times_s.length ? `${e.feeder.times_s.length} × ${massText(e.feeder.grams)}` : "no meals") : "";
    this.part("water-changer").textContent = e ?
      (e.changer.every_days > 0 ? `every ${figure(e.changer.every_days)} d · ${figure(e.changer.fraction * 100)} %` : "off") : "";
    this.part("water-due").textContent = "over a limit";
    this.update();
  }

  // The custom fields, the button's days and the estimate, after any choice.
  update() {
    const c = this.choices();
    for (const b of this.root.querySelectorAll("[data-days]")) b.setAttribute("aria-pressed", String(b.getAttribute("data-days") === this.part("days").value));
    const custom = c.water === "custom";
    this.part("every").disabled = !custom;
    this.part("pct").disabled = !custom;
    const n = Number.isInteger(c.days) && c.days >= 1 ? c.days : null;
    this.part("start").textContent = n ? `Start ${n} ${n === 1 ? "day" : "days"}` : "Start";
    this.part("start").disabled = n === null;
    const est = n ? estimate({ ...c, advice: this.advice ? this.advice.latest : null, equipment: this.equipment }) : { foodG: null, changes: null };
    this.part("food").textContent = est.foodG === null ? "–" : `≈ ${massText(est.foodG)}`;
    this.part("changes").textContent = c.water === "due" ? "when due" : est.changes === null ? "–" : `${est.changes}`;
  }

  async start() {
    const key = this.keyNow();
    if (key === null || this.busy) return;
    let body;
    try {
      body = fastForwardBody(this.choices());
    } catch (err) {
      return this.say(err.message, true);
    }
    const water = typeof body.water === "object" ? `every ${body.water.every_days} d, ${body.water.fraction * 100} %` : body.water;
    const sure = this.doc.defaultView.confirm(
      `Fast forward ${body.days} tank ${body.days === 1 ? "day" : "days"}?\n\nFeeding: ${body.feeding}. Water change: ${water}. ` +
      "Nothing can be changed until it ends, and it cannot be undone except by going back to a daily copy (Aquarium).");
    if (!sure) return this.say("not started");
    this.busy = true;
    this.say("sending...");
    try {
      const answer = await this.api.post("api/fast-forward", body, key);
      this.say(`started: ${answer.days} d`);
    } catch (err) {
      this.say(explain(err.status, err.text), true);
      this.onRefused(err);
    } finally {
      this.busy = false;
    }
  }

  // Every frame: a running fast forward's progress; the form is disabled meanwhile.
  frame(frame) {
    const ff = frame.mode && frame.mode.FastForward;
    const runIn = frame.mode && frame.mode.RunIn;
    this.part("running").hidden = !ff;
    this.part("fields").disabled = Boolean(ff || runIn);
    if (ff) {
      this.part("progress").textContent = `Day ${Math.floor(ff.done / STEPS_PER_DAY)} of ${Math.round(ff.total / STEPS_PER_DAY)}`;
      this.part("bar").style.width = `${Math.round((100 * ff.done) / Math.max(1, ff.total))}%`;
      const no3 = frame.readings ? frame.readings.no3 : null;
      this.part("no3").textContent = typeof no3 === "number" ? `nitrate ${micromolar(no3)} µmol/L` : "";
    }
    const was = this.running;
    this.running = Boolean(ff);
    if (was && !this.running && this.open) this.readEquipment();
  }
}
