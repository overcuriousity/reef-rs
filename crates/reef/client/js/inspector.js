// The inspector: one strain looked at closely (who it is, where it comes from, what its
// network senses and says now), a coral patch (its light, polyps, symbionts, stress and what
// its network senses and answers) or a coral colony (species, form, age, parent, stores,
// symbionts, current) or an animal (species, stage, where, age, reserve, last meal), each asked
// again every second while the panel is open; or, for a water cell, the light in it. Everything
// shown is the server's answer to `api/strain/ID`, `api/patch`, `api/colony/ID`,
// `api/animal/ID` or `api/cell`; nothing is read from the tank's picture.
//
// The strain's answer does not name the network's inputs and outputs, so they are numbered
// here in the order the simulation holds them. A patch's are named by its colony's answer,
// asked once when the patch is opened.
//
// `Selection` is the coral clicked in the tank, with the bar that names it and lets the key
// holder remove it or cut a xenia stalk off; its name opens the colony view.

import { retryDelayMs } from "./api.js";
import { DEPTH, project } from "./projection.js";
import { figure, groupName, tankDay, latinName, STEPS_PER_DAY } from "./readouts.js";

const REFRESH_MS = 1000;
// The coral network's inputs and outputs (brain.rs, INPUT_NAMES and OUTPUT_NAMES) in words;
// null for one not shown. The inputs are the network's scaled values, not measurements.
const NET_LABELS = {
  light: "light now",
  light_mean: "average light",
  flow: "current",
  food: "food",
  touch: "touch",
  foreign: "colony in reach",
  ext: "polyps out",
  symbionts: "symbionts",
  stress: "stress",
  reserve: "reserve",
  temp: "warmth over 25 °C",
  one: null,
  extend: "extend polyps",
  feed: "feed",
  attack: "attack neighbours",
  mucus: "make mucus",
  expel: "expel symbionts",
  spawn: "spawn",
  pulse: "pulse",
  unused: null,
};

// the abilities' names in `api/strain`, in bit order (wire.rs)
const ABILITY_NAMES = ["AerobicHet", "AmmOx", "NitOx", "Denit", "Photo", "NFix", "Graze", "Shell"];
const SVG = "http://www.w3.org/2000/svg";
// the network's drawing, in its own units
const NET_W = 300;
const NET_H = 200;

// The abilities' bit set from their names.
export function abilitiesOf(names) {
  return (names || []).reduce((mask, n) => {
    const bit = ABILITY_NAMES.indexOf(n);
    return bit < 0 ? mask : mask | (1 << bit);
  }, 0);
}

// `root`: the panel (index.html; parts by `data-i`), `api` the page's Api, `frameNow()` the
// newest frame or null, `isLive()` whether the stream is live. Nothing is asked again
// while the tab is hidden or the stream is not live (`wake` takes it up again); after a
// failure the wait doubles up to 30 s (api.js: retryDelayMs). A strain, patch or colony
// that is gone (404) says so and is not asked for again.
// What a crab is doing, and what it may choose, in words (animals.js DOING).
const CRAB_DOING = {
  shelter: "going to its shelter", graze: "grazing", hunt: "hunting", nip: "nipping at a coral", explore: "exploring",
  mate: "seeking a mate",
};
const CRAB_CHOICE = { shelter: "shelter", graze: "graze", hunt: "hunt", nip: "nip at a coral", explore: "explore", mate: "seek a mate" };

// The same for a fish (animals.js FISH_DOING).
const FISH_DOING = {
  hide: "going to its hole", hover: "near its hole", forage: "after food", wait: "waiting for food",
  explore: "exploring",
};

const FISH_RIVAL = { threaten: "threatening", attack: "attacking", giveway: "fleeing from" };

// The same for a slug (animals.js SLUG_DOING).
const SLUG_DOING = {
  rest: "going to its shelter", search: "crawling about", follow: "following the smell of an anemone", attack: "eating an anemone",
  mate: "going to a partner", lay: "going to lay eggs",
};

export class Inspector {
  // `helloNow()` gives the tank's hello or null (the coral forms' names and the light's bands).
  constructor(root, api, frameNow, isLive = () => true, helloNow = () => null) {
    this.helloNow = helloNow;
    this.isLive = isLive;
    this.failures = 0;
    this.sleeping = false;
    this.root = root;
    this.doc = root.ownerDocument;
    this.api = api;
    this.frameNow = frameNow;
    this.part = (name) => root.querySelector(`[data-i="${name}"]`);
    // the key holder's key or null (main.js sets it): with it a colony can be taken out
    this.keyNow = () => null;
    // the colony shown, if one is
    this.colonyId = null;
    // what is asked again every second: `{ path, render(answer), gone }` (`gone` the note
    // when the answer is 404: it is shown and asking stops), or null
    this.asking = null;
    this.timer = null;
    // counts what was opened, so that a late answer for something else is dropped
    this.opened = 0;
    // told when the keeper closes the sheet (Close or Escape): whether it showed a colony
    this.onClose = () => {};
    // told when an inspector action (taking an animal out) is accepted or refused
    this.onAccepted = () => {};
    this.onRefused = () => {};
    this.part("close").addEventListener("click", () => this.closeByHand());
    this.doc.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && !root.hidden) this.closeByHand();
    });
  }

  closeByHand() {
    const colony = this.showsColony();
    this.close();
    this.onClose(colony);
  }

  // Whether a colony's sheet is open.
  showsColony() {
    return !this.root.hidden && this.colonyId !== null;
  }

  close() {
    this.opened++;
    this.asking = null;
    clearTimeout(this.timer);
    this.root.hidden = true;
  }

  el(tag, text, className) {
    const e = this.doc.createElement(tag);
    if (text !== undefined) e.textContent = text;
    if (className) e.className = className;
    return e;
  }

  // The tab is shown again, or the stream is live again.
  wake() {
    if (!this.sleeping) return;
    this.sleeping = false;
    if (this.asking !== null) this.refresh();
  }

  begin(title) {
    clearTimeout(this.timer);
    this.failures = 0;
    this.sleeping = false;
    this.asking = null;
    this.colonyId = null;
    this.root.hidden = false;
    this.part("title").textContent = title;
    this.part("note").textContent = "";
    this.part("body").replaceChildren();
    return ++this.opened;
  }

  // A strain, asked again every second while it is shown.
  showStrain(id) {
    this.begin(`Strain ${id}`);
    this.asking = {
      path: `api/strain/${id}`,
      what: "strain",
      render: (a) => this.renderStrain(a),
      gone: `strain ${id}: extinct`,
    };
    this.refresh();
  }

  // A coral patch: fine cell (x, y) of `layer` ("rock" or "front"), asked again every second.
  showPatch(layer, x, y) {
    const opened = this.begin(`Coral at ${x}, ${y} (${layer === "front" ? "front layer" : "rock layer"})`);
    // its colony's answer, asked once: the species and the names of the network's values
    let colony = null;
    let asked = false;
    const askColony = async (id) => {
      asked = true;
      try {
        const c = await this.api.get(`api/colony/${id}`);
        if (opened === this.opened) colony = c;
      } catch {
        // the patch is shown without it: numbered values and the colony's id
      }
    };
    this.asking = {
      path: `api/patch?layer=${layer}&x=${x}&y=${y}`,
      what: "patch",
      render: (a) => {
        if (!asked && typeof a.colony === "number") askColony(a.colony).then(() => opened === this.opened && this.renderPatch(a, colony));
        this.renderPatch(a, colony);
      },
      gone: "Coral: none here now",
    };
    this.refresh();
  }

  // A coral colony, asked again every second.
  showColony(id) {
    this.begin(`Colony ${id}`);
    this.colonyId = id;
    this.asking = {
      path: `api/colony/${id}`,
      what: "colony",
      render: (a) => this.renderColony(a),
      gone: `colony ${id}: removed`,
    };
    this.refresh();
  }

  // An animal by the id the animals picture gives it, asked again every second.
  showAnimal(id) {
    this.begin(`Animal ${id}`);
    this.asking = {
      path: `api/animal/${id}`,
      what: "animal",
      render: (a) => this.renderAnimal(a),
      gone: `animal ${id}: gone`,
    };
    this.refresh();
  }

  renderAnimal(a) {
    if (a.kind === "polyp") {
      this.renderPolyp(a);
      return;
    }
    const layer = { rock: "rock layer", front: "front layer", back: "behind the rock", glass: "front glass" }[a.layer] ??
      a.layer;
    const brain = a.brain ? [
      ["network", a.brain.from_stock == null ? "untrained" : `stock ${a.brain.from_stock}`],
      ["learned", `${figure(a.brain.learned_change) ?? "?"} since purchase`],
      ["last signal", figure(a.brain.last_signal) ?? "?"],
    ] : [];
    const pct = (v) => `${figure(100 * v) ?? "?"} %`;
    const parts = [
      this.el("h3", `${latinName(a.latin)}, ${a.stage ?? "?"}`),
      this.facts([
        ["where", a.layer === "face" ? "on the rock" : `${layer}, ${a.on_surface ? "on a surface" : "in the water"}`],
        ["age", `${figure(a.age_days) ?? "?"} days`],
        ["reserve", pct(a.reserve_share)],
        ["last meal", a.slug && a.since_meal_h >= 48 ? `${(a.since_meal_h / 24).toFixed(1)} days ago` : `${figure(a.since_meal_h) ?? "?"} h ago`],
        // a forager has a sex and spawns into the water; a swarm animal carries its eggs
        ...(a.slug ? this.slugFacts(a) : a.fish ? this.fishFacts(a.fish) : a.crab ? [["sex", a.sex], ...this.crabFacts(a)]
          : a.sex ? [["sex", a.sex], ["resting after spawning", (a.resting ?? a.brooding) ? "yes" : "no"]]
          : [["carrying eggs", a.brooding ? "yes" : "no"]]),
        ["harm", figure(a.harm) ?? "?"],
        ["carbon", `${figure(a.c + a.reserve_c) ?? "?"} mol C`],
        ["stands for", `${a.represents ?? 1} animals`],
        ...(a.rule && !a.crab && !a.fish && !a.slug ? [["rule", String(a.rule)]] : []),
        ...(typeof a.blocked_steps === "number" && !a.fish && !a.slug ? [["blocked steps", String(a.blocked_steps)]] : []),
        ...(a.crab ? [] : a.dials ?? []).map((d) => [d.name, figure(d.value) ?? "?"]),
        ...brain,
      ]),
    ];
    if (a.brain && Array.isArray(a.brain.inputs) && Array.isArray(a.brain.outputs)) {
      const inNames = a.brain.input_names || [];
      const outNames = a.brain.output_names || [];
      const keyInputs = ["light", "food_here", "on_surface", "on_glass", "reserve", "harm", "o2_stress", "tan_stress", "gain", "blocked"];
      const senses = keyInputs
        .map((n) => [n, inNames.indexOf(n)])
        .filter(([, idx]) => idx >= 0 && idx < a.brain.inputs.length)
        .map(([n, idx]) => [n.replace(/_/g, " "), figure(a.brain.inputs[idx]) ?? "?"]);
      const outs = a.brain.outputs.map((v, i) => [(outNames[i] || `out ${i + 1}`).replace(/_/g, " "), figure(v) ?? "?"]);
      if (senses.length > 0) parts.push(this.el("h3", "Key senses"), this.facts(senses));
      if (outs.length > 0) parts.push(this.el("h3", "Brain outputs (0–1)"), this.facts(outs));
    }
    if (a.crab) {
      const share = (v) => `${Math.round(100 * v)} %`;
      parts.push(this.el("h3", "Tendencies"),
        this.facts(a.crab.choices.map((c) => [CRAB_CHOICE[c.name] ?? c.name, `${share(c.now)} (first ${share(c.at_first)})`])));
    }
    if (a.fish) parts.push(this.el("h3", "Expected food by hour and place"), ...this.memoryMap(a.fish.expects));
    if (a.fish?.rivals?.length > 0) {
      const words = (odds) => odds > 0.2 ? "weaker" : odds < -0.2 ? "stronger" : "its equal";
      parts.push(this.el("h3", "Rivals, as it sees them"),
        this.facts(a.fish.rivals.map((r) => [`gramma ${r.id}, ${(r.length_mm / 10).toFixed(1)} cm`, words(r.odds)])));
    }
    if (a.slug) {
      const words = (e) => e.known < 0.1 ? "unknown" : e.hurt < 0.1 ? "harmless" : e.hurt < 0.5 ? "sting a little" : "sting a lot";
      parts.push(this.el("h3", "Anemones it remembers"), this.facts(a.slug.expects.map((e) => [e.size, words(e)])));
    }
    parts.push(this.stamp());
    // a forager (it has a brain or sex) can be taken out singly; a swarm animal cannot
    if ((a.brain || a.sex) && this.keyNow() !== null) {
      const out = this.el("button", "Take out");
      out.type = "button";
      out.dataset.i = "take-out";
      const id = a.id;
      out.addEventListener("click", () => this.takeOutAnimal(id));
      parts.push(out);
    }
    this.part("body").replaceChildren(...parts);
  }

  // What a fish does and how it is, in plain words.
  fishFacts(f) {
    return [
      ["doing", f.hidden ? (f.startled ? "hidden, startled" : "hidden in its hole") : f.startled ? "darting to its hole" : f.rival ? `${FISH_RIVAL[f.rival.does]} gramma ${f.rival.id}` : FISH_DOING[f.doing] ?? f.doing],
      ["length", `${(f.length_mm / 10).toFixed(1)} cm`],
      ["full", `${Math.round(100 * f.gut)} %`],
      ["shy of you", `${Math.round(100 * f.shy)} %`],
      ["expects food from you", `${Math.round(100 * f.trust)} %`],
    ];
  }

  // What a slug does and how it is, in plain words (every slug is both sexes).
  slugFacts(a) {
    const s = a.slug;
    return [
      ["doing", s.hidden ? "hidden in its shelter" : SLUG_DOING[s.doing] ?? s.doing],
      ["length", `${Math.round(s.length_mm)} mm`],
      ["full", `${Math.round(100 * s.gut)} %`],
      ["stings", String(s.stings.reduce((n, v) => n + v, 0))],
      ["mated", s.can_lay ? "yes" : "no"],
      ["egg spirals", s.unhatched > 0 ? `${s.spirals} (${s.unhatched} unhatched)` : String(s.spirals)],
    ];
  }

  // A fish's memory as a small map: a row for each stretch of the tank, the left end first, a
  // column for each hour of the day; the brighter, the more food it expects there, against the most it
  // expects anywhere.
  memoryMap(expects) {
    const most = Math.max(0, ...expects.flat());
    if (!(most > 0.01)) return [this.facts([["so far", "nothing"]])];
    const map = this.el("div");
    map.className = "memory-map";
    map.setAttribute("role", "img");
    let best = [0, 0];
    expects.forEach((row, k) => row.forEach((v, h) => {
      if (v > expects[best[0]][best[1]]) best = [k, h];
      const cell = this.el("span");
      cell.title = `${h}:00, ${k + 1} of ${expects.length}: ${Math.round(100 * v)} %`;
      cell.style.opacity = String(0.08 + (0.92 * v) / most);
      map.append(cell);
    }));
    map.setAttribute("aria-label", "food expected");
    return [map, this.facts([["most at", `${best[1]}:00`], ["place from left", `${best[0] + 1} of ${expects.length}`]])];
  }

  // What a crab does and how it is, in plain words.
  crabFacts(a) {
    const c = a.crab;
    const days = (v) => `${v < 10 ? figure(v) : Math.round(v)} days`;
    const upkeep = (v) => `${figure(v) ?? "0"} days' upkeep`;
    return [
      ["doing", c.hidden ? "hidden in its shelter" : CRAB_DOING[c.doing] ?? c.doing],
      ["shell", c.soft_h > 0 ? `soft, ${Math.ceil(c.soft_h)} h left` : "hard"],
      ["next moult", c.next_moult_days > 0 ? `in ${days(c.next_moult_days)}` : "due"],
      ...(a.sex === "female" ? [["carrying eggs", c.eggs > 0 ? `${Math.round(c.eggs)}, hatching in ${days(c.hatch_days)}` : "no"]] : []),
      ["gained today", upkeep(c.reward_today)],
      ["gained yesterday", upkeep(c.reward_yesterday)],
    ];
  }

  async refresh() {
    const opened = this.opened;
    const asking = this.asking;
    if (this.doc.hidden || !this.isLive()) {
      this.sleeping = true;
      return;
    }
    let answer = null;
    let err = null;
    try {
      answer = await this.api.get(asking.path);
    } catch (e) {
      err = e;
    }
    if (opened !== this.opened) return;
    let wait = REFRESH_MS;
    if (answer) {
      this.failures = 0;
      this.part("note").textContent = "";
      try {
        asking.render(answer);
      } catch (e) {
        this.part("note").textContent = `${asking.what}: not shown (${e.message})`;
      }
    } else if (err.status === 404) {
      // it stays as it was last seen
      this.part("note").textContent = asking.gone;
      return;
    } else {
      this.failures++;
      wait = retryDelayMs(REFRESH_MS, this.failures, err.retryAfterS);
      this.part("note").textContent = `${asking.what}: not read (${err.message})`;
    }
    this.timer = setTimeout(() => this.refresh(), wait);
  }

  // The species and form of a colony's answer: "Pocillopora damicornis, pink".
  speciesOf(c) {
    const hello = this.helloNow();
    const sp = hello && (hello.species || []).find((s) => s.name === c.species);
    const form = sp && sp.forms && sp.forms[c.form];
    return form ? `${latinName(c.latin)}, ${form.name}` : latinName(c.latin);
  }

  // A facts list from [name, value] pairs.
  facts(pairs) {
    const dl = this.el("dl");
    for (const [name, value] of pairs) dl.append(this.el("dt", name), this.el("dd", value));
    return dl;
  }

  // Named values (`names[i]`: `values[i]`), or numbered where no names are known. The
  // network's own names (brain.rs) are shown in words; its constant input and its unused
  // outputs, which say nothing about the coral, are left out.
  named(names, values) {
    if (!names || names.length !== (values || []).length) return this.numbers(values);
    const shown = values.map((v, i) => [names[i], v]).filter(([n]) => !(n in NET_LABELS) || NET_LABELS[n] !== null);
    return this.facts(shown.map(([n, v]) => [NET_LABELS[n] ?? n, figure(v) ?? "none"]));
  }

  numbers(values) {
    const ol = this.el("ol", undefined, "numbers");
    for (const v of values || []) ol.append(this.el("li", figure(v) ?? "none"));
    return ol;
  }

  // "step N", with the time it was shown (the browser test reads it)
  stamp() {
    const frame = this.frameNow();
    const stamp = this.el("p", `step ${frame ? frame.step : "?"}`, "note");
    stamp.dataset.i = "stamp";
    stamp.dataset.at = String(Date.now());
    return stamp;
  }

  renderPatch(a, colony) {
    const hello = this.helloNow();
    const bands = hello && hello.band_centres_nm;
    const pct = (v) => `${figure(100 * v) ?? "?"} %`;
    const line = this.el("p", undefined, "colony-line");
    line.dataset.i = "colony";
    const button = this.el("button", colony ? `colony ${a.colony}: ${this.speciesOf(colony)}` : `colony ${a.colony}`);
    button.type = "button";
    button.addEventListener("click", () => this.showColony(a.colony));
    line.append(button);
    const tissue = (a.inputs || []).length > 0;
    const parts = [
      line,
      this.el("h3", `Light: PAR ${figure(a.par) ?? "no reading"} µmol/m²/s`),
      this.spectrum(a.light || [], bands),
      this.facts([
        ["polyps out", pct(a.ext)],
        ["pulsing", pct(a.pulse)],
        ["symbionts", `${figure(a.sym_c_m2) ?? "?"} mol C/m²`],
        ["host tissue", `${figure(a.host_c_m2) ?? "?"} mol C/m²`],
        ["stress", figure(a.stress) ?? "?"],
      ]),
    ];
    if (!a.alive) parts.push(this.el("p", "Colony: dead (skeleton)", "note"));
    else if (!tissue) parts.push(this.el("p", "Tissue: none (inside a branch)", "note"));
    if (tissue) {
      parts.push(
        this.el("h3", "Network inputs"), this.named(colony && colony.input_names, a.inputs),
        this.el("h3", "Network outputs (0–1)"), this.named(colony && colony.output_names, a.outputs),
      );
    }
    parts.push(this.stamp());
    this.part("body").replaceChildren(...parts);
  }

  renderColony(c) {
    const [vx, vy] = Array.isArray(c.flow) ? c.flow : [0, 0];
    const sp = this.el("p", this.speciesOf(c), "species");
    sp.dataset.i = "species";
    const parts = [
      sp,
      this.facts([
        ["layer", c.layer],
        ["state", c.alive ? "alive" : "dead"],
        ["age", `${figure(c.age_days) ?? "?"} tank days`],
        ["parent", c.parent === null || c.parent === undefined ? "none (frag)" : `colony ${c.parent}`],
        ["cells", `${c.cells}, ${c.patches} with tissue`],
        ["tissue", `${figure(c.tissue_c) ?? "?"} mol C`],
        ["reserve", `${figure(c.reserve_c) ?? "?"} mol C`],
        ["skeleton", `${figure(c.skeleton_mol) ?? "?"} mol CaCO₃`],
        ["symbionts per host", figure(c.sym_per_host) ?? "?"],
        ["current", `${figure(Math.hypot(vx, vy)) ?? "?"} m/s${vx > 0 ? ", to the right" : vx < 0 ? ", to the left" : ""}`],
      ]),
    ];
    if ((c.mean_inputs || []).length > 0) {
      parts.push(
        this.el("h3", "Network inputs, patch mean"), this.named(c.input_names, c.mean_inputs),
        this.el("h3", "Network outputs, patch mean (0–1)"), this.named(c.output_names, c.mean_outputs),
      );
    }
    parts.push(this.stamp());
    this.part("body").replaceChildren(...parts);
  }

  // A polyp (Aiptasia; the server's `kind` "polyp"): labels and values only, and Remove with
  // the key.
  renderPolyp(a) {
    const pct = (v) => `${figure(100 * v) ?? "?"} %`;
    const molC = (v) => `${figure(v) ?? "?"} mol C`;
    const where = a.adrift ? "adrift" : `${a.layer === "front" ? "front layer" : "rock layer"}, cell ${a.x}, ${a.y}`;
    const parts = [
      this.el("h3", `${latinName(a.latin)}, ${a.stage ?? "?"}`),
      this.facts([
        ["stage", a.stage ?? "?"],
        ["where", where],
        ["age", `${figure(a.age) ?? "?"} days`],
        ["tissue", molC(a.tissue)],
        ["symbionts", molC(a.symbionts)],
        ["reserve", molC(a.reserve)],
        ["extension", pct(a.extension)],
        ["stress", figure(a.stress) ?? "?"],
      ]),
      this.stamp(),
    ];
    if (this.keyNow() !== null) {
      const out = this.el("button", "Remove");
      out.type = "button";
      out.dataset.i = "take-out";
      const id = a.id;
      out.addEventListener("click", () => this.takeOutAnimal(id, "polyp"));
      parts.push(out);
    }
    this.part("body").replaceChildren(...parts);
  }

  // Takes forager or polyp `id` out of the tank, after a confirmation; the refusal in the
  // server's words.
  async takeOutAnimal(id, what = "animal") {
    const key = this.keyNow();
    if (key === null) return;
    // (a polyp's foot may leave a piece on the rock that grows again: the server's remove_polyp)
    const sure = this.doc.defaultView.confirm(
      `Remove ${what} ${id}?\n\n` + (what === "polyp" ? "A piece of its foot may regrow. " : "") + "To undo it, restore a daily copy.");
    if (!sure) return;
    try {
      await this.api.post("api/command", { RemoveAnimal: { id } }, key);
      this.onAccepted();
    } catch (err) {
      this.part("note").textContent = `not removed: ${err.text || err.message}`;
      this.onRefused(err);
    }
  }

  // Light per band as bars, the tallest full height; each bar's title gives its band and value.
  spectrum(light, bandNm) {
    const svg = this.doc.createElementNS(SVG, "svg");
    const n = light.length;
    svg.setAttribute("viewBox", `0 0 ${n * 10} 60`);
    svg.setAttribute("class", "spectrum");
    const most = Math.max(...light, 0);
    light.forEach((v, b) => {
      const bar = this.doc.createElementNS(SVG, "rect");
      const h = most > 0 ? (v / most) * 58 : 0;
      bar.setAttribute("x", String(b * 10 + 1));
      bar.setAttribute("y", String(60 - h));
      bar.setAttribute("width", "8");
      bar.setAttribute("height", String(h));
      const title = this.doc.createElementNS(SVG, "title");
      title.textContent = `${bandNm ? `${bandNm[b]} nm` : `band ${b + 1}`}: ${figure(v)} µmol photons/m²/s`;
      bar.append(title);
      svg.append(bar);
    });
    return svg;
  }

  renderStrain(a) {
    const frame = this.frameNow();
    const facts = this.el("dl");
    const fact = (name, value) => facts.append(this.el("dt", name), this.el("dd", value));
    fact("group", groupName(abilitiesOf(a.abilities)));
    fact("pigment", String(a.pigment).toLowerCase());
    if (frame) fact("age", `${figure(Math.max(0, frame.step - a.born_step) / STEPS_PER_DAY)} tank days`);
    fact("carbon", `${figure(a.total_c) ?? "no reading"} mol C`);
    fact("in open water", typeof a.open_water_share === "number" ? `${figure(a.open_water_share * 100)} %` : "–");

    const descent = this.el("ol", undefined, "descent");
    descent.dataset.i = "descent";
    for (const d of a.descent || []) {
      descent.append(this.el("li", `strain ${d.id}, born day ${tankDay(d.born_step)} (${groupName(d.abilities)})`));
    }
    descent.append(this.el("li", "seed strain"));

    const list = (values) => this.numbers(values);
    const weights = a.weights || {};
    const flat = [...(weights.w1 || []), ...(weights.w2 || [])].every((row) => row.every((v) => v === 0));
    const stamp = this.stamp();
    this.part("body").replaceChildren(
      facts,
      this.el("h3", "Line of descent"), descent,
      this.el("h3", "Network in open water"), this.network(a),
      ...(flat ? [this.el("p", "Weights: all zero", "note")] : []), stamp,
      this.el("h3", "Inputs"), list(a.inputs),
      this.el("h3", "Outputs"), list(a.outputs),
    );
  }

  // The network: inputs left, the hidden layer, outputs right; a line per weight, blue for a
  // positive and orange for a negative one, stronger with its size; inputs and outputs filled
  // by their value now.
  network(a) {
    const svg = this.doc.createElementNS(SVG, "svg");
    svg.setAttribute("viewBox", `0 0 ${NET_W} ${NET_H}`);
    svg.setAttribute("class", "network");
    svg.dataset.i = "network";
    const w = a.weights || {};
    const [nIn, nHid, nOut] = [(a.inputs || []).length, (w.b1 || []).length, (a.outputs || []).length];
    const at = (n, i) => ((i + 0.5) * NET_H) / Math.max(1, n);
    const xs = [12, NET_W / 2, NET_W - 12];
    let largest = 0;
    for (const row of [...(w.w1 || []), ...(w.w2 || [])]) for (const v of row) largest = Math.max(largest, Math.abs(v));
    const line = (x1, y1, x2, y2, weight) => {
      if (!(Math.abs(weight) > 0)) return;
      const l = this.doc.createElementNS(SVG, "line");
      for (const [k, v] of [["x1", x1], ["y1", y1], ["x2", x2], ["y2", y2]]) l.setAttribute(k, String(v));
      l.setAttribute("stroke", weight > 0 ? "#338ced" : "#e76624");
      l.setAttribute("stroke-opacity", String(Math.round((Math.abs(weight) / largest) * 90) / 100));
      svg.append(l);
    };
    (w.w1 || []).forEach((row, j) => row.forEach((v, i) => line(xs[0], at(nIn, i), xs[1], at(nHid, j), v)));
    (w.w2 || []).forEach((row, k) => row.forEach((v, j) => line(xs[1], at(nHid, j), xs[2], at(nOut, k), v)));
    const node = (layer, x, y, value) => {
      const c = this.doc.createElementNS(SVG, "circle");
      c.setAttribute("cx", String(x));
      c.setAttribute("cy", String(y));
      c.setAttribute("r", "5");
      c.dataset.layer = layer;
      if (value !== undefined) c.setAttribute("fill-opacity", String(Math.min(1, Math.max(0, Math.abs(value)))));
      svg.append(c);
    };
    (a.inputs || []).forEach((v, i) => node("in", xs[0], at(nIn, i), v));
    for (let j = 0; j < nHid; j++) node("hidden", xs[1], at(nHid, j));
    (a.outputs || []).forEach((v, k) => node("out", xs[2], at(nOut, k), v));
    return svg;
  }

  // The strains of a cell as the server lists them (`[{ id, mol_c }]`, densest first), each
  // a button that opens the strain.
  strainList(strains) {
    const ul = this.el("ul", undefined, "legend");
    for (const s of strains) {
      const li = this.el("li");
      const button = this.el("button", `strain ${s.id}: ${figure(s.mol_c) ?? "?"} mol C here`);
      button.type = "button";
      button.addEventListener("click", () => this.showStrain(s.id));
      li.append(button);
      ul.append(li);
    }
    return ul;
  }

  // Key pore-water chemistry for a cell slot.
  porePart(pore) {
    if (!pore || typeof pore !== "object") return [];
    const fields = [
      ["O2", "oxygen", "µmol/L", 1000],
      ["Tan", "ammonia", "µmol/L", 1000],
      ["No2", "nitrite", "µmol/L", 1000],
      ["No3", "nitrate", "µmol/L", 1000],
      ["Po4", "phosphate", "µmol/L", 1000],
      ["Si", "silicate", "µmol/L", 1000],
      ["Alk", "alkalinity", "meq/L", 1],
    ];
    const pairs = fields
      .filter(([k]) => typeof pore[k] === "number" && Number.isFinite(pore[k]))
      .map(([k, label, unit, factor]) => [label, `${figure(pore[k] * factor) ?? "?"} ${unit}`]);
    return pairs.length > 0 ? [this.facts(pairs)] : [];
  }

  copepodsPart(c) {
    if (!c) return [];
    const y = figure(c.young ?? 0) ?? "0";
    const a = figure(c.adult ?? 0) ?? "0";
    const carbon = figure(c.c ?? 0) ?? "0";
    return [this.facts([["copepods", `${y} young, ${a} adult`], ["copepod carbon", `${carbon} mol C`]])];
  }

  glassPart(glass) {
    if (!glass) return [];
    const strains = Array.isArray(glass.strains) ? glass.strains : [];
    const out = [this.el("h3", "Front glass")];
    if (strains.length > 0) out.push(this.strainList(strains));
    else out.push(this.el("p", "Front glass: clean", "note"));
    return out;
  }

  // A cell's sheet: for water the light in it, per band and as PAR; for sand and rock who
  // lives on it, its pore chemistry, hidden copepods, rock back/inside, and front glass film.
  async showCell(x, y) {
    const opened = this.begin(`Cell ${x}, ${y}`);
    let a;
    try {
      a = await this.api.get(`api/cell?x=${x}&y=${y}`);
    } catch (err) {
      if (opened === this.opened) this.part("note").textContent = `Cell: not read (${err.message})`;
      return;
    }
    if (opened !== this.opened) return;
    if (a.kind !== "water") {
      const surface = Array.isArray(a.strains) ? a.strains : [];
      const back = a.back && Array.isArray(a.back.strains) ? a.back.strains : [];
      const inside = a.inside && Array.isArray(a.inside.strains) ? a.inside.strains : [];
      const parts = [];
      if (surface.length > 0 || a.copepods || a.pore) {
        parts.push(this.el("h3", a.kind === "rock" ? "Rock surface" : "Sand"));
        if (surface.length > 0) parts.push(this.strainList(surface));
        else parts.push(this.el("p", "Surface: nothing alive", "note"));
        parts.push(...this.copepodsPart(a.copepods), ...this.porePart(a.pore));
      }
      if (a.back && (back.length > 0 || a.back.copepods || a.back.pore)) {
        parts.push(this.el("h3", "Rock back"));
        if (back.length > 0) parts.push(this.strainList(back));
        parts.push(...this.copepodsPart(a.back.copepods), ...this.porePart(a.back.pore));
      }
      if (a.inside && (inside.length > 0 || a.inside.pore)) {
        parts.push(this.el("h3", "Rock inside"));
        if (inside.length > 0) parts.push(this.strainList(inside));
        parts.push(...this.porePart(a.inside.pore));
      }
      if (parts.length === 0) parts.push(this.el("p", `${a.kind}: nothing alive`));
      parts.push(...this.glassPart(a.glass), ...this.currentPart(a.current));
      this.part("body").replaceChildren(...parts);
      return;
    }
    const n = a.light.length;
    const most = Math.max(...a.light, 0);
    const svg = this.spectrum(a.light, a.band_nm);
    this.part("body").replaceChildren(
      this.el("p", "open water"),
      this.el("h3", `Light per band (${a.band_nm[0]}–${a.band_nm[n - 1]} nm)`), svg,
      this.el("p", most > 0 ? `tallest bar: ${figure(most)} µmol photons/m²/s` : "no light", "note"),
      this.el("p", `PAR ${figure(a.par) ?? "no reading"} µmol photons/m²/s`),
      ...this.glassPart(a.glass),
      ...this.currentPart(a.current),
    );
  }

  // The current of the cell's three depth layers: a heading and a line each; nothing without.
  currentPart(current) {
    const lines = currentLines(current);
    if (lines.length === 0) return [];
    const ul = this.el("ul", undefined, "legend");
    for (const line of lines) ul.append(this.el("li", line));
    return [this.el("h3", "Current"), ul];
  }
}

// The current of a cell's three depth layers as the server reads it (`current`: `front`,
// `rock`, `back`, each `[vx, vy, vz]` m/s or null where the layer is rock or sand), one line
// each: the speed and the ways the water goes (each direction that takes a fifth of the speed
// or more).
export function currentLines(current) {
  if (!current) return [];
  return ["front", "rock", "back"].map((layer) => {
    const v = current[layer];
    if (!Array.isArray(v)) return `${layer}: rock or sand`;
    const [vx, vy, vz] = v;
    const speed = Math.hypot(vx, vy, vz);
    if (speed === 0) return `${layer}: still`;
    const ways = [];
    const big = (c) => Math.abs(c) >= 0.2 * speed;
    if (big(vx)) ways.push(vx > 0 ? "to the right" : "to the left");
    if (big(vy)) ways.push(vy > 0 ? "down" : "up");
    if (big(vz)) ways.push(vz > 0 ? "toward the back" : "toward the front");
    return [`${layer}: ${figure(speed)} m/s`, ...ways].join(", ");
  });
}

// Nearest fine cell of `colonyIndex` in `shapes` (corals.js parseShapes, TypedArray struct)
// to art pixel `(px, py)` for coral patch inspection. Uses `colonyDepth[colonyIndex]` when
// given (front corals anchored on rock are drawn at rock depth).
export function patchCellUnder(shapes, colonyIndex, tankW, px, py, colonyDepth = null) {
  const c = shapes && shapes.cells;
  if (!c || !(c.n > 0)) return null;
  const knownDepth = colonyDepth && typeof colonyDepth[colonyIndex] === "number" ? colonyDepth[colonyIndex] : null;
  let best = null;
  let bestD2 = Infinity;
  for (let i = 0; i < c.n; i++) {
    if (c.colony[i] !== colonyIndex) continue;
    const d = knownDepth !== null ? knownDepth : c.layer[i] === 1 ? DEPTH.front : DEPTH.rock;
    const [cx, cy] = project(tankW, 2 * c.x[i] + 1, 2 * c.y[i] + 1, d);
    const d2 = (cx - px) ** 2 + (cy - py) ** 2;
    if (d2 < bestD2) {
      bestD2 = d2;
      best = { layer: c.layer[i] === 1 ? "front" : "rock", x: c.x[i], y: c.y[i] };
    }
  }
  return best;
}

// ---- selecting a coral in the tank ----

// What a click on a coral picks (design 6.2): `hit` is the coral scene's `colonyAt` answer
// (`{ colony, stalk }`: the colony's index in the frame's rows and the shapes' stalk index, or
// null), `rows` the frame's colony rows, `hello` the tank's hello (its species), `stalks` the
// shapes' stalks (each with its `colony`). The pick is `{ id, stalk, name }`: the colony's id,
// the stalk's index among the colony's own stalks (what `CutStalk` takes; null for none),
// "Latin name, form", and `stalks`, how many stalks the colony had then. Null for no hit or a hit without its row.
export function pickOf(hit, rows, hello, stalks) {
  if (!hit) return null;
  const row = (rows || [])[hit.colony];
  if (!row) return null;
  let stalk = null;
  if (hit.stalk !== null && hit.stalk !== undefined && stalks && stalks[hit.stalk]) {
    stalk = 0;
    for (let k = 0; k < hit.stalk; k++) if (stalks[k].colony === stalks[hit.stalk].colony) stalk++;
  }
  const sp = hello && (hello.species || [])[row.species];
  const form = sp && sp.forms && sp.forms[row.form];
  const name = sp ? (form ? `${latinName(sp.latin)}, ${form.name}` : latinName(sp.latin)) : `colony ${row.id}`;
  return { id: row.id, stalk, name, stalks: stalksOf(stalks, hit.colony) };
}

// How many of the shapes' `stalks` are colony `index`'s.
function stalksOf(stalks, index) {
  return (stalks || []).filter((st) => st.colony === index).length;
}

// The coral selected in the tank, whose sheet opens when it is picked, and the key holder's small
// bar for it (index.html: `#selection`, parts by `data-sel`): `Remove` and, on a xenia stalk,
// `Cut stalk`, each asked once. A refusal is shown in the bar in the server's words. `api`: the
// page's Api; `keyNow()` the key or null. `context`: `rowsNow()` the newest frame's colony rows,
// `helloNow()` the hello, `stalksNow()` the shapes' stalks, `onSelect(pick)` told of each new
// pick, or of null when nothing is selected any more.
export class Selection {
  constructor(bar, api, keyNow, context) {
    this.bar = bar;
    this.doc = bar.ownerDocument;
    this.api = api;
    this.keyNow = keyNow;
    this.context = context;
    this.part = (name) => bar.querySelector(`[data-sel="${name}"]`);
    // the pick (pickOf) selected, or null
    this.pick = null;
    this.busy = false;
    // told of an accepted Remove or Cut, and of every refusal (main.js: the advice, the key)
    this.onAccepted = () => {};
    this.onRefused = () => {};
    // Escape with a coral selected deselects it (and so closes its sheet)
    this.doc.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && this.pick !== null) this.select(null);
    });
    this.part("remove").addEventListener("click", () => this.remove());
    this.part("cut").addEventListener("click", () => this.cut());
  }

  // The selected colony's id, or null.
  get id() {
    return this.pick ? this.pick.id : null;
  }

  // A click on the tank: `hit` from the coral scene's `colonyAt` (null: water, rock or sand).
  click(hit) {
    this.select(pickOf(hit, this.context.rowsNow(), this.context.helloNow(), this.context.stalksNow()));
  }

  // A new pick or null: its sheet opens or closes (`context.onSelect`).
  select(pick) {
    const was = this.pick;
    this.pick = pick;
    this.part("note").textContent = "";
    this.render();
    if (this.context.onSelect && (pick !== null || was !== null)) this.context.onSelect(pick);
    if (this.onChange) this.onChange();
  }

  // The selected colony's index in the newest rows (for its outline), or -1.
  colonyIndex() {
    if (!this.pick) return -1;
    return (this.context.rowsNow() || []).findIndex((r) => r.id === this.pick.id);
  }

  // The selected stalk's index in the shapes' stalks list (for `cs.hitStalk`), or -1.
  stalkShapeIndex() {
    if (!this.pick || this.pick.stalk === null) return -1;
    const ci = this.colonyIndex();
    if (ci < 0) return -1;
    const stalks = this.context.stalksNow() || [];
    let seen = 0;
    for (let k = 0; k < stalks.length; k++) {
      if (stalks[k].colony !== ci) continue;
      if (seen === this.pick.stalk) return k;
      seen++;
    }
    return -1;
  }

  // A new frame: a colony no longer in the tank is no longer selected.
  frame() {
    if (this.pick && this.colonyIndex() < 0) this.select(null);
    // the colony gained or lost a stalk: the index picked may now be another stalk's, so no
    // stalk is picked any more (the colony stays selected)
    if (this.pick && this.pick.stalk !== null &&
      stalksOf(this.context.stalksNow(), this.colonyIndex()) !== this.pick.stalks) {
      this.pick = { ...this.pick, stalk: null };
      this.render();
    }
  }

  // The key was accepted or forgotten.
  keyChanged() {
    this.render();
  }

  render() {
    const keyed = this.keyNow() !== null;
    // the bar holds only what the key holder can do with the coral
    this.bar.hidden = this.pick === null || !keyed;
    this.part("remove").hidden = !keyed || this.pick === null;
    this.part("cut").hidden = !keyed || this.pick === null || this.pick.stalk === null;
  }

  // Asks once, then sends `send(key)`; the colony is no longer selected after it was done.
  async act(question, send) {
    const key = this.keyNow();
    if (key === null || this.pick === null || this.busy) return;
    if (!this.doc.defaultView.confirm(question)) return;
    const pick = this.pick;
    this.busy = true;
    try {
      await send(key, pick);
      this.onAccepted();
      if (this.pick === pick) this.select(null);
    } catch (err) {
      if (this.pick === pick) {
        this.part("note").textContent = err.text || err.message;
        if (this.onChange) this.onChange();
      }
      this.onRefused(err);
    } finally {
      this.busy = false;
    }
  }

  remove() {
    return this.act("Remove this coral?",
      (key, pick) => this.api.post("api/command", { RemoveCoral: { id: pick.id } }, key));
  }

  cut() {
    if (!this.pick || this.pick.stalk === null) return;
    return this.act("Cut this stalk?", (key, pick) => this.api.cutStalk(pick.id, pick.stalk, key));
  }
}
