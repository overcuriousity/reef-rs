// The lamp's panel, for the key holder: the lamp's strength (µmol photons/m²/s at the surface
// at full power, a slider within the server's limits, sent by Set), a cap per channel, and the lamp held by hand at a level
// per channel until it is given back its day's programme. A time of day sets the levels by hand
// to what the programme gives then, dawn, noon or dusk, to be held as they are or changed. Read from `api/equipment` when opened
// and after every accepted command; disabled while a fast forward or a run-in runs.

import {
  acceptedText,
  channelSwatches,
  clockText,
  commandFor,
  explain,
  hhmm,
  lampHeld,
  scheduleLevels,
  sendCommand,
  shown,
} from "./controls.js";

export class Lamp {
  // `root`: the panel (index.html; parts by `data-lamp`); `keyNow()`: the key or null;
  // `onRefused(err)`: told of every refusal (a 401 forgets the key).
  constructor(root, api, keyNow, onRefused = () => {}) {
    this.root = root;
    this.doc = root.ownerDocument;
    this.api = api;
    this.keyNow = keyNow;
    this.onRefused = onRefused;
    this.part = (name) => root.querySelector(`[data-lamp="${name}"]`);
    this.open = false;
    this.busy = false;
    this.running = false;
    this.channelColours = null;
    // latest live lamp levels and tank local minutes from the stream (for "By hand" defaults)
    this.liveLamp = null;
    this.liveMinutes = null;
    // the day's programme the lamp is given back: the one it had when this page last saw it
    // follow one, else a new tank's
    this.scheduleBefore = null;
  }

  el(tag, text, attrs = {}) {
    const e = this.doc.createElement(tag);
    if (text) e.textContent = text;
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
    return e;
  }

  say(text, bad = false) {
    const result = this.part("result");
    result.textContent = text;
    result.classList.toggle("bad", bad);
  }

  reset() {
    this.scheduleBefore = null;
    this.timeMinutes = undefined;
    this.liveLamp = null;
    this.liveMinutes = null;
  }

  setOpen(open) {
    this.open = open;
    if (open) this.read();
  }

  async read() {
    if (this.running) return;
    let e;
    try {
      e = await this.api.get("api/equipment");
    } catch (err) {
      this.say(explain(err.status, err.text, true), true);
      return;
    }
    if (e.fast_forward || this.running) return;
    this.fill(e);
  }

  fill(e) {
    // the lamp's strength: a slider within the limits the server gives, sent by Set
    if (e.lamp_strength !== undefined) {
      const lo = e.lamp_strength_min, hi = e.lamp_strength_max;
      const input = this.el("input", "", { type: "range", min: String(lo), max: String(hi), step: "50", "aria-label": "lamp strength" });
      input.value = String(Math.round(e.lamp_strength));
      const value = this.el("output", `${input.value} µmol/m²/s`, { class: "strength-value" });
      input.addEventListener("input", () => {
        value.textContent = `${input.value} µmol/m²/s`;
      });
      const set = this.el("button", "Set", { type: "button" });
      set.addEventListener("click", () => this.command("SetLampStrength", { surface_par: input.value }));
      const row = this.el("label", "", { class: "row" });
      row.append(this.el("span", "at the surface", { class: "title" }), input, value, set);
      this.part("strength").replaceChildren(row);
    }
    // a cap per channel, each with a swatch of the channel's colour
    this.part("caps").replaceChildren(...e.lamp.channels.map((channel, i) => {
      const form = this.el("form", "", { class: "row" });
      const input = this.el("input", "", { name: "percent", type: "number", step: "any", "aria-label": `${channel.name} cap` });
      input.value = shown(e.lamp_caps[i] * 100);
      const title = this.el("span", "", { class: "title" });
      title.append(this.el("span", "", { class: "swatch channel", "aria-hidden": "true" }), channel.name);
      const label = this.el("label");
      label.append(input, " %");
      form.append(title, label, this.el("button", "Set", { type: "submit" }));
      form.addEventListener("submit", (ev) => {
        ev.preventDefault();
        this.command("SetLampLevelCap", { channel: i, percent: input.value });
      });
      return form;
    }));
    const held = lampHeld(e.schedule);
    const initial = held || this.liveLamp;
    const levels = e.lamp.channels.map((channel, i) => {
      const input = this.el("input", "", { type: "range", min: "0", max: "100", step: "1", "aria-label": `${channel.name} by hand` });
      const level = initial && typeof initial[i] === "number" ? initial[i] : 1;
      input.value = String(Math.round(level * 100));
      const value = this.el("output", `${input.value} %`);
      input.addEventListener("input", () => {
        value.textContent = `${input.value} %`;
      });
      const row = this.el("label", "", { class: "row" });
      row.append(this.el("span", channel.name, { class: "title" }), input, value);
      return { input, value, row };
    });
    if (!held && e.schedule && (e.schedule.points || []).length > 1) this.scheduleBefore = e.schedule;
    const programme = this.scheduleBefore || e.schedule_default || null;
    // a time of day: the levels by hand become the programme's at that time
    const time = this.el("input", "", { type: "range", min: "0", max: "1435", step: "5", "aria-label": "time of day" });
    const defaultMinutes = this.timeMinutes ?? (this.liveMinutes !== null ? Math.round(this.liveMinutes / 5) * 5 % 1440 : 720);
    time.value = String(defaultMinutes);
    const clock = this.el("output", clockText(Number(time.value) * 60));
    time.disabled = programme === null;
    time.addEventListener("input", () => {
      this.timeMinutes = Number(time.value);
      clock.textContent = clockText(this.timeMinutes * 60);
      const at = scheduleLevels(programme, this.timeMinutes * 60);
      levels.forEach((l, i) => {
        l.input.value = String(Math.round((at[i] ?? 0) * 100));
        l.value.textContent = `${l.input.value} %`;
      });
    });
    const timeRow = this.el("label", "", { class: "row" });
    timeRow.append(this.el("span", "time", { class: "title" }), time, clock);
    const hold = this.el("button", "Hold", { type: "button", class: "go" });
    hold.addEventListener("click", () => this.command("HoldLamp", { percents: levels.map((l) => l.input.value) }));
    const back = this.el("button", "Back to schedule", { type: "button" });
    back.disabled = !held || programme === null;
    back.addEventListener("click", () => this.command("ReleaseLamp", { schedule: programme }));
    const buttons = this.el("p", "", { class: "buttons" });
    buttons.append(hold, back);
    this.part("hand").replaceChildren(timeRow, ...levels.map((l) => l.row), buttons);

    // moonlight: lunar cycle toggle, start/end HH:MM, and per-channel night levels (0-20 %)
    const moonEl = this.part("moonlight");
    if (moonEl && e.moon) {
      const lunar = this.el("input", "", { type: "checkbox", "aria-label": "Follow lunar cycle" });
      lunar.checked = Boolean(e.moon.lunar);
      const lunarRow = this.el("label", "", { class: "row" });
      lunarRow.append(lunar, this.el("span", "Follow lunar cycle"));

      const start = this.el("input", "", { type: "text", size: "5", "aria-label": "Moonlight start" });
      start.value = hhmm(e.moon.start_s ?? 19 * 3600);
      const end = this.el("input", "", { type: "text", size: "5", "aria-label": "Moonlight end" });
      end.value = hhmm(e.moon.end_s ?? 6 * 3600);
      const windowRow = this.el("div", "", { class: "row moon-window" });
      windowRow.append(this.el("span", "Hours", { class: "title" }), start, this.el("span", "–"), end);

      const moonLevels = e.lamp.channels.map((channel, i) => {
        const input = this.el("input", "", {
          type: "range",
          min: "0",
          max: "20",
          step: "0.5",
          "aria-label": `${channel.name} moonlight`,
        });
        const pct = Math.round(((e.moon.levels && e.moon.levels[i]) || 0) * 1000) / 10;
        input.value = String(pct);
        const value = this.el("output", `${input.value} %`);
        input.addEventListener("input", () => {
          value.textContent = `${input.value} %`;
        });
        const row = this.el("label", "", { class: "row" });
        row.append(this.el("span", channel.name, { class: "title" }), input, value);
        return { input, row };
      });

      const saveMoon = this.el("button", "Save moonlight", { type: "button", class: "go" });
      saveMoon.addEventListener("click", () => this.command("SetMoonlight", {
        lunar: lunar.checked,
        start: start.value,
        end: end.value,
        percents: moonLevels.map((l) => l.input.value),
      }));
      const moonButtons = this.el("p", "", { class: "buttons" });
      moonButtons.append(saveMoon);
      moonEl.replaceChildren(lunarRow, windowRow, ...moonLevels.map((l) => l.row), moonButtons);
    }

    this.part("mode").textContent = held ? "by hand" : "schedule";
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

  async command(form, values) {
    const key = this.keyNow();
    if (key === null || this.busy) return;
    let body;
    try {
      body = commandFor(form, values);
    } catch (err) {
      return this.say(err.message, true);
    }
    this.busy = true;
    this.say("sending...");
    try {
      const answer = await sendCommand(this.api, key, body);
      this.say(acceptedText(answer), !answer.saved);
      this.read();
    } catch (err) {
      this.say(explain(err.status, err.text), true);
      this.onRefused(err);
    } finally {
      this.busy = false;
    }
  }

  // Every frame: a fast forward or a run-in disables the panel; at its end it is read again.
  frame(frame) {
    if (Array.isArray(frame.lamp)) this.liveLamp = frame.lamp;
    if (typeof frame.unix_s === "number") {
      const s = (((frame.unix_s + (frame.utc_offset_minutes || 0) * 60) % 86400) + 86400) % 86400;
      this.liveMinutes = Math.floor(s / 60);
    }
    const running = Boolean(frame.mode && (frame.mode.FastForward || frame.mode.RunIn));
    if (running === this.running) return;
    this.running = running;
    this.part("fields").disabled = running;
    if (!running && this.open) this.read();
  }
}
