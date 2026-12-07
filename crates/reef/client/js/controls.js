// The key holder's controls: feeding, the equipment's settings, water changes, fast forward
// and rollback.
//
// The key is typed into the panel and kept in this module's memory for the tab only: never in
// storage, never in a URL; it leaves the page only as `Authorization: Bearer`. A 401 forgets
// it and says so. Every result, accepted or refused, is said in words; nothing is assumed to
// have worked: the values shown are read again from `api/equipment` after every accepted
// command. While a fast forward runs its progress is shown and everything else is disabled
// (and the equipment is not read: it would show the fast forward's own rules).
//
// The lamp's daily schedule (`SetSchedule`) is not offered in stage 1.
//
// The first part is pure.

import { STEPS_PER_DAY, figure } from "./readouts.js";

function number(values, name) {
  const raw = values[name];
  const n = typeof raw === "number" ? raw : raw === undefined || String(raw).trim() === "" ? NaN : Number(raw);
  if (!Number.isFinite(n)) throw new Error(`${name.replace("_", " ")} is not a number`);
  return n;
}

// Shares are typed as percent; a share of 25 % is 0.25.
function share(values) {
  return number(values, "percent") / 100;
}

// "08:00, 18:30" as seconds of the tank's local day.
function times(text) {
  return String(text || "").split(/[,\s]+/).filter((t) => t !== "").map((t) => {
    const m = /^(\d{1,2}):(\d{2})$/.exec(t);
    if (!m || Number(m[1]) > 23 || Number(m[2]) > 59) throw new Error(`${t} is not a time of day (HH:MM)`);
    return Number(m[1]) * 3600 + Number(m[2]) * 60;
  });
}

// The levels the lamp is held at by hand (a share per channel), or null while it follows a
// day's programme: a schedule of one point holds its levels the whole day.
export function lampHeld(schedule) {
  const points = schedule && schedule.points ? schedule.points : [];
  return points.length === 1 ? points[0][1] : null;
}

// The command a form stands for, as the JSON `POST api/command` takes (externally tagged).
// `values` are the form's fields as typed. Throws, with words for people, on what is no
// number or no time; ranges are the server's to judge.
export function commandFor(form, values) {
  switch (form) {
    case "Feed":
      return { Feed: { grams: number(values, "grams") } };
    case "SetLampLevelCap":
      return { SetLampLevelCap: { channel: number(values, "channel"), cap: share(values) } };
    case "HoldLamp":
      // the lamp by hand: a schedule of one point holds these levels the whole day
      return { SetSchedule: { points: [[0, values.percents.map((p) => share({ percent: p }))]] } };
    case "ReleaseLamp":
      return { SetSchedule: values.schedule };
    case "SetAlkTarget":
      // meq/L = eq/m³
      return { SetAlkTarget: { eq_m3: number(values, "meq_l") } };
    case "SetCaTarget":
      // mmol/L = mol/m³
      return { SetCaTarget: { mol_m3: number(values, "mmol_l") } };
    case "SetTempTarget":
      return { SetTempTarget: { celsius: number(values, "celsius") } };
    case "SetFeeder":
      return { SetFeeder: { times_s: times(values.times), grams: number(values, "grams") } };
    case "SetSkimmer":
      return { SetSkimmer: { on: Boolean(values.on) } };
    case "SetWaterChanger":
      return { SetWaterChanger: { every_days: number(values, "every_days"), fraction: share(values) } };
    case "WaterChange":
      return { WaterChange: { fraction: share(values) } };
    case "SetUtcOffset":
      return { SetUtcOffset: { minutes: number(values, "minutes") } };
    default:
      throw new Error(`${form} is not offered here`);
  }
}

// A refusal in words: the status and the server's own text. `reading`: it was a question of
// the public kind (the settings), where 429 means too many questions, not too many wrong keys.
export function explain(status, text, reading = false) {
  switch (status) {
    case 0:
      return `the server did not answer (${text})`;
    case 401:
      return "that key was not accepted";
    case 409:
      return "a fast forward is already running";
    case 413:
      return "the request was too large";
    case 400:
    case 422:
      return text;
    case 429:
      return reading ? "too many questions; trying again shortly" : "too many wrong keys; controls are paused for a minute";
    case 503:
      return "the tank is busy; try again";
    default:
      return `the server answered ${status}: ${text}`;
  }
}

const hhmm = (s) => `${String(Math.floor(s / 3600)).padStart(2, "0")}:${String(Math.floor((s % 3600) / 60)).padStart(2, "0")}`;
const shown = (x) => (typeof x === "number" && Number.isFinite(x) ? String(Number(x.toPrecision(6))) : "");

// What the forms show for the equipment as `api/equipment` gives it: per form, its fields.
export function valuesOf(equipment) {
  const e = equipment;
  return {
    SetTempTarget: { celsius: shown(e.heater.target_c) },
    SetAlkTarget: { meq_l: shown(e.doser.alk_target) },
    SetCaTarget: { mmol_l: shown(e.doser.ca_target) },
    SetSkimmer: { on: Boolean(e.skimmer.on) },
    SetFeeder: { times: e.feeder.times_s.map(hhmm).join(", "), grams: shown(e.feeder.grams) },
    SetWaterChanger: { every_days: shown(e.changer.every_days), percent: shown(e.changer.fraction * 100) },
    SetUtcOffset: { minutes: shown(e.utc_offset_minutes) },
  };
}

// The swatch colour of each of `count` lamp channel rows: CSS `rgb(r, g, b)` from `colours`
// (R, G, B per channel at its full level, as scene.js's lampColours gives them), or "" for
// every row while the colours are not known or are not one per row.
export function channelSwatches(colours, count) {
  if (!colours || colours.length !== 3 * count) return new Array(count).fill("");
  return Array.from({ length: count }, (_, c) => `rgb(${colours[3 * c]}, ${colours[3 * c + 1]}, ${colours[3 * c + 2]})`);
}

// ---- the page's part ----

// The forms: the command, what it is called, its fields (name, label, unit) and its button.
const FORMS = [
  { form: "Feed", title: "Feed now", fields: [["grams", "", "g of dry food"]], button: "Feed" },
  { form: "SetTempTarget", title: "Temperature", fields: [["celsius", "", "°C"]], button: "Set" },
  { form: "SetAlkTarget", title: "Alkalinity target", fields: [["meq_l", "", "meq/L"]], button: "Set" },
  { form: "SetCaTarget", title: "Calcium target", fields: [["mmol_l", "", "mmol/L"]], button: "Set" },
  { form: "SetSkimmer", title: "Skimmer", fields: [["on", "on", "", "checkbox"]], button: "Set" },
  { form: "SetFeeder", title: "Feeder", fields: [["times", "at", "", "text"], ["grams", "", "g a meal"]], button: "Set" },
  { form: "SetWaterChanger", title: "Automatic water change", fields: [["every_days", "every", "days (0: off)"], ["percent", "", "% of the water"]], button: "Set" },
  { form: "WaterChange", title: "Water change now", fields: [["percent", "", "% of the water"]], button: "Change" },
  { form: "SetUtcOffset", title: "Time zone", fields: [["minutes", "", "minutes east of UTC"]], button: "Set" },
];

// `root`: the panel (index.html; parts by `data-c`), `api` the page's Api.
export class Controls {
  constructor(root, api) {
    this.root = root;
    this.doc = root.ownerDocument;
    this.api = api;
    this.part = (name) => root.querySelector(`[data-c="${name}"]`);
    // the key, in memory only; it is set once the server has accepted it
    this.key = null;
    // counts the keys tried, so that the answer for an earlier one is dropped
    this.attempt = 0;
    // a command is on its way: nothing else is sent until it is answered
    this.busy = false;
    this.open = false;
    this.fastForward = false;
    // the server has no tank: the key is taken, the tank's own controls are not shown
    this.noTank = false;
    // told when the key is accepted or forgotten
    this.onKey = () => {};
    // the lamp channels' screen colours at full level (channelSwatches), or null
    this.channelColours = null;
    this.build();
    this.part("key-form").addEventListener("submit", (e) => {
      e.preventDefault();
      const input = this.part("key");
      const key = input.value;
      input.value = "";
      if (key) this.useKey(key);
    });
    this.part("forget").addEventListener("click", () => this.forget("the key was forgotten"));
  }

  el(tag, text, attrs = {}) {
    const e = this.doc.createElement(tag);
    if (text) e.textContent = text;
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
    return e;
  }

  build() {
    const forms = this.part("forms");
    for (const spec of FORMS) {
      const form = this.el("form", "", { "data-form": spec.form });
      form.append(this.el("span", spec.title, { class: "title" }));
      for (const [name, before, unit, type = "number"] of spec.fields) {
        const label = this.el("label", before ? `${before} ` : "");
        const input = this.el("input", "", { name, type, "aria-label": `${spec.title} ${name}`.replace("_", " ") });
        if (type === "number") input.setAttribute("step", "any");
        label.append(input, unit ? ` ${unit}` : "");
        form.append(label);
      }
      form.append(this.el("button", spec.button, { type: "submit" }));
      form.addEventListener("submit", (e) => {
        e.preventDefault();
        const values = {};
        for (const input of form.querySelectorAll("input")) values[input.name] = input.type === "checkbox" ? input.checked : input.value;
        this.command(spec.form, values);
      });
      forms.append(form);
    }
    this.part("ff-form").addEventListener("submit", (e) => {
      e.preventDefault();
      this.startFastForward(Number(this.part("ff-days").value));
    });
  }

  say(text, bad = false) {
    const result = this.part("result");
    result.textContent = text;
    result.classList.toggle("bad", bad);
  }

  setOpen(open) {
    this.open = open;
    if (open) this.show();
  }

  show() {
    const keyed = this.key !== null;
    this.part("key-form").hidden = keyed;
    this.part("with-key").hidden = !keyed || this.noTank;
    this.part("with-key").disabled = this.fastForward;
    this.part("forget-row").hidden = !keyed;
  }

  forget(why) {
    this.attempt++;
    this.key = null;
    this.say(why, true);
    this.show();
    this.onKey();
  }

  // A refusal: said in words; a key that was not accepted is forgotten.
  refused(err) {
    const text = explain(err.status, err.text);
    if (err.status === 401) this.forget(`${text}; it was forgotten, nothing was changed`);
    else this.say(text, true);
  }

  // The key as typed: tried on the list of copies, which needs it. It is the page's key only
  // once that has been answered; any failure forgets it, and the answer for a key that has
  // been replaced or forgotten meanwhile is dropped.
  async useKey(candidate) {
    const attempt = ++this.attempt;
    this.key = null;
    this.show();
    this.say("trying the key...");
    let copies;
    try {
      // (a question that needs the key and is answered with or without a tank)
      copies = (await this.api.get("api/restore", candidate)).copies || [];
    } catch (err) {
      if (attempt !== this.attempt) return;
      const text = explain(err.status, err.text);
      this.say(err.status === 401 ? `${text}; nothing was changed` : `${text}; the key was not kept, enter it again`, true);
      return;
    }
    if (attempt !== this.attempt) return;
    this.key = candidate;
    this.showCopies(copies);
    this.say(this.noTank ? "the key was accepted; start an aquarium under Aquarium" : "the key was accepted");
    this.show();
    this.onKey();
    if (!this.noTank) this.readEquipment();
  }

  async readCopies() {
    const key = this.key;
    try {
      const copies = await this.api.get("api/copies", key);
      if (key !== this.key) return false;
      this.showCopies(copies);
      return true;
    } catch (err) {
      if (key === this.key) this.refused(err);
      return false;
    }
  }

  showCopies(copies) {
    const list = this.part("copies");
    list.replaceChildren(...copies.map((c) => {
      const li = this.el("li", `day ${c.day} `);
      const button = this.el("button", `Roll back to day ${c.day}`, { type: "button" });
      button.addEventListener("click", () => this.rollback(c.day));
      li.append(button);
      return li;
    }));
    if (copies.length === 0) list.append(this.el("li", "no daily copies yet", { class: "none" }));
  }

  // The settings as the tank holds them, into the forms. Not during a fast forward.
  async readEquipment() {
    if (this.fastForward) return;
    let e;
    try {
      e = await this.api.get("api/equipment");
    } catch (err) {
      this.say(`the settings could not be read: ${explain(err.status, err.text, true)}`, true);
      return;
    }
    if (e.fast_forward || this.fastForward) return;
    try {
      this.fill(e);
    } catch (err) {
      this.say(`the settings could not be shown: ${err.message}`, true);
    }
  }

  fill(e) {
    for (const [form, values] of Object.entries(valuesOf(e))) {
      for (const [name, value] of Object.entries(values)) {
        const input = this.root.querySelector(`form[data-form="${form}"] input[name="${name}"]`);
        if (typeof value === "boolean") input.checked = value;
        else input.value = value;
      }
    }
    // the lamp's caps, a form per channel, each with a swatch of the channel's colour
    this.part("caps").replaceChildren(...e.lamp.channels.map((channel, i) => {
      const form = this.el("form", "", { "data-form": "SetLampLevelCap" });
      const input = this.el("input", "", { name: "percent", type: "number", step: "any", "aria-label": `${channel.name} cap` });
      input.value = shown(e.lamp_caps[i] * 100);
      const label = this.el("label");
      label.append(input, " %");
      const title = this.el("span", "", { class: "title" });
      title.append(this.el("span", "", { class: "swatch channel", "aria-hidden": "true" }), channel.name);
      form.append(title, label, this.el("button", "Set", { type: "submit" }));
      form.addEventListener("submit", (ev) => {
        ev.preventDefault();
        this.command("SetLampLevelCap", { channel: i, percent: input.value });
      });
      return form;
    }));
    // the lamp by hand: a level per channel, held until the day's programme is given back
    const held = lampHeld(e.schedule);
    const levels = e.lamp.channels.map((channel, i) => {
      const input = this.el("input", "", { type: "range", min: "0", max: "100", step: "1", "aria-label": `${channel.name} by hand` });
      input.value = String(Math.round((held ? held[i] : 1) * 100));
      const value = this.el("output", `${input.value} %`);
      input.addEventListener("input", () => {
        value.textContent = `${input.value} %`;
      });
      const row = this.el("label");
      row.append(this.el("span", channel.name, { class: "title" }), input, value);
      return { input, row };
    });
    const hold = this.el("button", "Hold", { type: "button" });
    hold.addEventListener("click", () => this.command("HoldLamp", { percents: levels.map((l) => l.input.value) }));
    const back = this.el("button", "Back to schedule", { type: "button" });
    // the day's programme the lamp is given back: the one it had when this page last saw it
    // follow one, else a new tank's
    if (!held && e.schedule && (e.schedule.points || []).length > 1) this.scheduleBefore = e.schedule;
    const programme = this.scheduleBefore || e.schedule_default || null;
    back.disabled = !held || programme === null;
    back.addEventListener("click", () => this.command("ReleaseLamp", { schedule: programme }));
    const buttons = this.el("p");
    buttons.append(hold, back);
    this.part("hand").replaceChildren(...levels.map((l) => l.row), buttons);
    this.part("lamp-mode").textContent = held ? "Lamp: by hand" : "Lamp: schedule";
    this.paintSwatches();
  }

  // The lamp channels' screen colours at full level (R, G, B per channel), or null.
  setChannelColours(colours) {
    const was = this.channelColours;
    const same = colours === was || (colours && was && colours.length === was.length && was.every((v, i) => v === colours[i]));
    if (same) return;
    this.channelColours = colours ? Array.from(colours) : null;
    this.paintSwatches();
  }

  paintSwatches() {
    const swatches = this.part("caps").querySelectorAll(".swatch.channel");
    const css = channelSwatches(this.channelColours, swatches.length);
    swatches.forEach((s, i) => {
      s.style.background = css[i];
    });
  }

  // One request of the key holder's at a time: from "sending..." until the answer, further
  // submits are ignored (no meal or water change twice by a double click).
  async send(path, body) {
    const key = this.key;
    this.busy = true;
    this.say("sending...");
    try {
      return await this.api.post(path, body, key);
    } finally {
      this.busy = false;
    }
  }

  async command(form, values) {
    if (this.key === null || this.busy) return;
    let body;
    try {
      body = commandFor(form, values);
    } catch (err) {
      this.say(err.message, true);
      return;
    }
    try {
      const answer = await this.send("api/command", body);
      this.say(`accepted at step ${answer.step}` + (answer.saved ? "" : "; not yet on disk"), !answer.saved);
      this.readEquipment();
    } catch (err) {
      this.refused(err);
    }
  }

  async startFastForward(days) {
    if (this.key === null || this.busy) return;
    if (!Number.isInteger(days) || days < 1) return this.say("days must be a whole number, 1 or more", true);
    const sure = this.doc.defaultView.confirm(
      `Fast forward ${days} tank ${days === 1 ? "day" : "days"}?\n\nThe tank runs as fast as it can, with automatic ` +
      "water changes of its own and no meals. Nothing can be changed until it ends, and it cannot be undone except " +
      "by rolling back to a daily copy.");
    if (!sure) return this.say("no fast forward was started");
    try {
      const answer = await this.send("api/fast-forward", { days });
      this.say(`a fast forward of ${answer.days} ${answer.days === 1 ? "day" : "days"} has started`);
    } catch (err) {
      this.refused(err);
    }
  }

  async rollback(day) {
    if (this.key === null || this.busy) return;
    const sure = this.doc.defaultView.confirm(
      `Roll the tank back to its copy of day ${day}?\n\nEverything that happened in the tank since that copy is lost.`);
    if (!sure) return this.say("the tank was not rolled back");
    try {
      const answer = await this.send("api/rollback", { day });
      this.say(`rolled back to day ${day}; the tank is at step ${answer.step}`);
      this.readCopies();
      this.readEquipment();
    } catch (err) {
      this.refused(err);
    }
  }

  // The server has a tank or has none.
  setNoTank(none) {
    if (this.noTank === none) return;
    this.noTank = none;
    if (none) this.part("progress").textContent = "Aquarium: none";
    this.show();
  }

  // Every frame: a fast forward's or a run-in's progress, and its end. The tank's controls
  // wait for both.
  frame(frame) {
    this.setNoTank(false);
    const ff = frame.mode && frame.mode.FastForward;
    const runIn = frame.mode && frame.mode.RunIn;
    const was = this.fastForward;
    this.fastForward = Boolean(ff || runIn);
    this.part("progress").textContent = ff ?
      `Fast forward: day ${figure(ff.done / STEPS_PER_DAY) ?? "0"} of ${figure(ff.total / STEPS_PER_DAY)}` :
      runIn ? (runIn.failed ? "Run-in: not finished" :
        `Run-in: day ${runIn.day}`) : "";
    if (was === this.fastForward) return;
    this.part("with-key").disabled = this.fastForward;
    // it ended: the key holder's own settings are back, and there are new copies
    if (was && this.key !== null && this.open) {
      this.readEquipment();
      this.readCopies();
    }
  }
}
