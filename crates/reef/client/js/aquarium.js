// The aquarium's life cycle for the key holder: the run-in's progress and its two buttons, a
// new aquarium (newtank.js), going back to a daily copy or an archived tank, and saving the
// tank to a file and loading one.
//
// The first part is pure; `Aquarium` is the page's. Everything is the server's: `api/restore`,
// `api/export`, `api/import`, `api/run-in/abandon`, `api/run-in/go-live`.

import { failureText } from "./api.js";
import { acceptedText, commandFor, sendCommand, shown } from "./controls.js";
import { NewTank } from "./newtank.js";
import { Pace, modeOf, progressLines, progressOf } from "./runin.js";
import { STEPS_PER_DAY } from "./readouts.js";

// The largest file an import takes (the server's limit).
export const MAX_IMPORT_BYTES = 64 * 1024 * 1024;

export function tooLarge(bytes) {
  return bytes > MAX_IMPORT_BYTES;
}

const WHY = {
  NewAquarium: "replaced by a new aquarium",
  Import: "replaced by an import",
  Restore: "replaced by a restore",
  AbandonedRunIn: "abandoned run-in",
};

// `YYYY-MM-DD HH:MM` (UTC) of seconds since 1970.
function utc(unixS) {
  return new Date(unixS * 1000).toISOString().slice(0, 16).replace("T", " ");
}

// The answer of `api/restore` as one list: the daily copies first, then the archive, each
// newest first, as `{ kind, label, day, body }`; `body` is what `POST api/restore` takes.
export function rowsOf(answer) {
  const copies = [...((answer && answer.copies) || [])].sort((a, b) => b.day - a.day).map((c) => ({
    kind: "copy",
    label: `Daily copy, tank day ${c.day}`,
    day: c.day,
    body: { copy: c.day },
  }));
  const archive = [...((answer && answer.archive) || [])].sort((a, b) => b.unix_s - a.unix_s).map((n) => ({
    kind: "archive",
    label: `${utc(n.unix_s)} UTC: ${WHY[n.why] || n.why}; ` +
      `day ${n.tank_day}; ${Math.round(n.litres)} L` + (n.run_in_unfinished ? " (run-in unfinished)" : ""),
    day: n.tank_day,
    body: { archive: n.id },
  }));
  return [...copies, ...archive];
}

// ---- the page's part ----

// `root`: the panel (index.html; parts by `data-a`). `api`: the page's Api. `keyNow()`: the
// key or null. `stateNow()`: the newest frame, `{ mode: "NoTank" }` without a tank, or null.
export class Aquarium {
  constructor(root, api, keyNow, stateNow) {
    this.root = root;
    this.doc = root.ownerDocument;
    this.api = api;
    this.keyNow = keyNow;
    this.stateNow = stateNow;
    this.part = (name) => root.querySelector(`[data-a="${name}"]`);
    this.open = false;
    this.busy = false;
    this.pace = new Pace();
    this.shownMode = null;
    // told of an accepted request, and of every refusal (main.js: the advice, the key)
    this.onAccepted = () => {};
    this.onRefused = () => {};
    this.newTank = new NewTank(this.part("new"), api, keyNow, () => this.liveDay(), () => this.changed(),
      (text, bad) => this.say(text, bad), (err) => this.onRefused(err));
    this.part("export").addEventListener("click", () => this.exportTank());
    this.part("import").addEventListener("change", (e) => {
      const file = e.target.files[0];
      e.target.value = "";
      if (file) this.importTank(file);
    });
    this.part("abandon").addEventListener("click", () => this.abandon());
    this.part("go-live").addEventListener("click", () => this.goLive());
    this.part("tz").addEventListener("submit", (e) => {
      e.preventDefault();
      this.setUtcOffset(this.part("tz-minutes").value);
    });
    const tzLocal = this.part("tz-local");
    if (tzLocal) {
      tzLocal.addEventListener("click", () => {
        const mins = -new Date().getTimezoneOffset();
        this.part("tz-minutes").value = String(mins);
        this.setUtcOffset(String(mins));
      });
    }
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

  // The living tank's day, or null without one.
  liveDay() {
    const s = this.stateNow();
    return s && typeof s.step === "number" ? Math.floor(s.step / STEPS_PER_DAY) : null;
  }

  setOpen(open) {
    this.open = open;
    if (open) {
      this.show();
      this.readList();
    }
  }

  // The key was accepted or forgotten.
  keyChanged() {
    this.newTank.render();
    if (this.open) {
      this.show();
      this.readList();
    }
  }

  // The tank was replaced or will be: the stream brings the new state; the list is read again.
  changed() {
    this.pace = new Pace();
    this.readList();
  }

  // Every frame, and when the stream says there is no tank.
  frame(state, nowS) {
    if (state && typeof state.step === "number") this.pace.addFrame(state, nowS);
    if (this.open) this.show();
  }

  show() {
    const keyed = this.keyNow() !== null;
    const state = this.stateNow();
    const mode = modeOf(state);
    this.part("with-key").hidden = !keyed;
    const lines = {
      none: ["Aquarium: none"],
      runin: state && state.mode.RunIn ? progressLines(progressOf(state, this.pace.value)) : [],
      failed: state && state.mode.RunIn ? [
        `Run-in: failed (day ${state.mode.RunIn.max_days}); tank stopped`,
        ...progressLines(progressOf(state, null)).slice(1, 4),
      ] : [],
      ff: ["Fast forward running."],
      live: [`Live, tank day ${this.liveDay() ?? "?"}.`],
    }[mode];
    this.part("state").replaceChildren(...lines.map((l) => this.el("p", l)));
    this.part("abandon").hidden = mode !== "runin";
    this.part("go-live").hidden = mode !== "failed";
    // a new aquarium, an import and an export wait for a run-in and a fast forward
    this.part("new").hidden = mode === "runin" || mode === "ff";
    this.part("files").hidden = mode !== "live" && mode !== "none";
    this.part("export").hidden = mode !== "live";
    this.part("tz").hidden = mode !== "live";
    if (mode !== this.shownMode) {
      this.shownMode = mode;
      this.newTank.render();
      if (keyed) this.readList();
      if (keyed && mode === "live") this.readZone();
    }
  }

  // The tank's time zone into its form, while live.
  async readZone() {
    try {
      const e = await this.api.get("api/equipment");
      if (!e.fast_forward) this.part("tz-minutes").value = shown(e.utc_offset_minutes);
    } catch {
      // the form keeps what it shows
    }
  }

  async setUtcOffset(minutes) {
    let body;
    try {
      body = commandFor("SetUtcOffset", { minutes });
    } catch (err) {
      return this.say(err.message, true);
    }
    const answer = await this.send("sending", (key) => sendCommand(this.api, key, body));
    if (!answer) return;
    this.say(acceptedText(answer), !answer.saved);
    this.readZone();
  }

  async readList() {
    const key = this.keyNow();
    if (key === null) return;
    try {
      const answer = await this.api.get("api/restore", key);
      if (key === this.keyNow()) this.showList(rowsOf(answer));
    } catch (err) {
      if (key === this.keyNow()) this.say(`the list could not be read: ${err.text || err.message}`, true);
      this.onRefused(err);
    }
  }

  showList(rows) {
    const list = this.part("list");
    if (rows.length === 0) {
      list.replaceChildren(this.el("li", "Nothing yet."));
      return;
    }
    list.replaceChildren(...rows.map((row) => {
      const li = this.el("li", `${row.label} `);
      const button = this.el("button", "Restore", { type: "button" });
      button.addEventListener("click", () => this.restore(row));
      li.append(button);
      return li;
    }));
  }

  // One request at a time; the answer or the refusal in words.
  async send(what, request) {
    if (this.keyNow() === null || this.busy) return null;
    this.busy = true;
    this.say(`${what}...`);
    try {
      const answer = await request(this.keyNow());
      this.onAccepted();
      return answer;
    } catch (err) {
      this.say(failureText(err), true);
      this.onRefused(err);
      // what the server holds now is read again: it may have been done in part
      this.changed();
      return null;
    } finally {
      this.busy = false;
    }
  }

  async restore(row) {
    const text = row.kind === "copy" ?
      `Go back to the daily copy of tank day ${row.day}?\n\nEverything that happened in the tank since that copy is lost.` :
      `Restore this archived aquarium?\n\n${row.label}\n\nThe aquarium you have now is archived first.`;
    if (!this.doc.defaultView.confirm(text)) return this.say("nothing was restored");
    const answer = await this.send("restoring", (key) => this.api.post("api/restore", row.body, key));
    if (!answer) return;
    this.say(row.kind === "copy" ? `the tank is back at its copy of day ${row.day}` : "the archived aquarium is back");
    this.changed();
  }

  async exportTank() {
    const saved = await this.send("exporting", (key) => this.api.getFile("api/export", key));
    if (!saved) return;
    const link = this.el("a", undefined, { href: URL.createObjectURL(saved.blob), download: saved.name || "aquarium.reef" });
    this.doc.body.append(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(link.href);
    this.say(`saved as ${saved.name || "aquarium.reef"}`);
  }

  async importTank(file) {
    if (tooLarge(file.size)) return this.say("the file is larger than 64 MB; nothing was sent", true);
    const day = this.liveDay();
    const text = `Load the aquarium in ${file.name}?` +
      (day !== null ? `\n\nYour aquarium of tank day ${day} is archived first.` : "");
    if (!this.doc.defaultView.confirm(text)) return this.say("nothing was loaded");
    const answer = await this.send("loading the file", (key) => this.api.postFile("api/import", file, key));
    if (!answer) return;
    this.say(typeof answer.carried_over_from === "number" ?
      `loaded (from format ${answer.carried_over_from}, not settled)` :
      "the aquarium was loaded");
    this.changed();
  }

  async abandon() {
    const sure = this.doc.defaultView.confirm(
      "Abandon the run-in?\n\nThe unfinished aquarium is archived and none is left. It can be restored from the " +
      "list, and then takes its run-in up again.");
    if (!sure) return this.say("the run-in goes on");
    const answer = await this.send("abandoning the run-in", (key) => this.api.post("api/run-in/abandon", {}, key));
    if (!answer) return;
    this.say("the run-in was abandoned; the aquarium is in the archive");
    this.changed();
  }

  async goLive() {
    const sure = this.doc.defaultView.confirm(
      "Go live with this aquarium as it is?\n\nIts run-in did not finish: ammonia or nitrite may harm what you put in.");
    if (!sure) return this.say("the tank stands still");
    const answer = await this.send("going live", (key) => this.api.post("api/run-in/go-live", {}, key));
    if (answer) this.say("the aquarium is live");
  }
}
