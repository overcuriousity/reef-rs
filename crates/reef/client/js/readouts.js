// The readouts: what the tank's instruments say, in the units people use, the history of one
// of them as a chart, who lives in the tank, the tank's time and mode, and what happened.
//
// The first part is pure (no page, no network): what is shown and how it is worded. The
// second (`Readouts`, `showQuick`) writes it into elements it is given and asks the history
// through the page's Api: one question per choice of field or days and one when the panel is
// opened, never one per frame; after that the newest point comes from the frames.
//
// Units (the wire gives mol/m³, eq/m³, °C, pH on the total scale, PSU): nutrients and oxygen
// in µmol/L (mol/m³ × 1000), calcium and magnesium in mmol/L (= mol/m³), alkalinity in meq/L
// (= eq/m³). Every figure has three significant digits. Instruments show true values:
// nothing is smoothed, clamped or rounded beyond that.

export const STEPS_PER_DAY = 8640;
// tank seconds per step
const STEP_S = 10;
// the log has a chemistry row every sixth step (a tank minute); so has the chart
const STEPS_PER_POINT = 6;

// What a frame's readings are, in the order shown: the wire's key, the name for people, the
// unit, the factor from the wire's unit to it, and the field's name in the measurement log
// (`/api/history`; salinity, a fixed parameter of the tank, has no history).
const READINGS = [
  { key: "temp_c", name: "temperature", unit: "°C", factor: 1, field: "temp_c" },
  { key: "ph", name: "pH", unit: "", factor: 1, field: "ph" },
  { key: "tan", name: "ammonia", unit: "µmol/L", factor: 1000, field: "Tan" },
  { key: "no2", name: "nitrite", unit: "µmol/L", factor: 1000, field: "No2" },
  { key: "no3", name: "nitrate", unit: "µmol/L", factor: 1000, field: "No3" },
  { key: "po4", name: "phosphate", unit: "µmol/L", factor: 1000, field: "Po4" },
  { key: "si", name: "silicate", unit: "µmol/L", factor: 1000, field: "Si" },
  { key: "o2", name: "oxygen", unit: "µmol/L", factor: 1000, field: "O2" },
  { key: "alk", name: "alkalinity", unit: "meq/L", factor: 1, field: "Alk" },
  { key: "ca", name: "calcium", unit: "mmol/L", factor: 1, field: "Ca" },
  { key: "mg", name: "magnesium", unit: "mmol/L", factor: 1, field: "Mg" },
  { key: "omega_arag", name: "aragonite Ω", unit: "", factor: 1, field: "omega_arag" },
  { key: "salinity", name: "salinity", unit: "PSU", factor: 1, field: null },
  { key: "pom_c", name: "particles", unit: "µmol/L", factor: 1000, field: "PomC" },
  { key: "drift_c", name: "drifting microbes", unit: "µmol/L", factor: 1000, field: null },
  { key: "moon_lit", name: "moon", unit: "%", factor: 100, field: null },
  { key: "larvae_n", name: "larvae", unit: "/m³", factor: 1, field: null },
];

// The fields a chart can show: pH first (the panel's first choice), plus surface PAR from the log.
export const CHART_FIELDS = [
  READINGS[1],
  READINGS[0],
  ...READINGS.slice(2).filter((r) => r.field !== null),
  { key: "par_surface", name: "surface PAR", unit: "µmol/m²/s", factor: 1, field: "par_surface" },
];

// The readings shown on the tank itself (the hover text), in this order.
const QUICK = ["temp_c", "ph", "tan", "no2", "no3"];

// A number with three significant digits, without an exponent from 0.0001 up; null for what
// is no finite number.
export function figure(x) {
  if (typeof x !== "number" || !Number.isFinite(x)) return null;
  if (x === 0) return "0";
  const r = Number(x.toPrecision(3));
  const size = Math.abs(r);
  if (size < 1e-4 || size >= 1e21) return x.toPrecision(3);
  return r.toFixed(Math.max(0, 2 - Math.floor(Math.log10(size))));
}

// A value with its unit; "no reading" for what is no finite number (the wire sends null).
function withUnit(value, unit) {
  const f = figure(value);
  if (f === null) return "no reading";
  return unit ? `${f} ${unit}` : f;
}

// A frame's readings for people: `{ key, name, value, unit, text }` each, `value` in `unit`
// (null without a reading), `text` the figure with its unit.
export function forPeople(readings) {
  const r = readings || {};
  return READINGS.map(({ key, name, unit, factor }) => {
    const raw = r[key];
    const value = typeof raw === "number" && Number.isFinite(raw) ? raw * factor : null;
    return { key, name, value, unit, text: withUnit(value, unit) };
  });
}

// The five readings of the hover text, as `forPeople` gives them.
export function quick(readings) {
  const all = forPeople(readings);
  return QUICK.map((key) => all.find((r) => r.key === key));
}

// The abilities, in the order of their bits (wire.rs).
const ABILITIES = [
  "aerobic heterotroph", "ammonia oxidiser", "nitrite oxidiser", "denitrifier", "phototroph", "nitrogen fixer",
  "grazer", "silica shell",
];

// The name of the group of strains with this set of abilities: all of them, in bit order.
export function groupName(abilities) {
  const names = ABILITIES.filter((_, bit) => (abilities >> bit) & 1);
  return names.length > 0 ? names.join(", ") : "no ability";
}

// The colour of a group in the composition bar. A display choice, not a value of the
// simulation: eight hues chosen to be told apart on a dark surface, also with impaired colour
// vision, one per ability, in bit order; grey for no ability and for the folded rest. A group
// with several abilities takes the colour of the first it has in LEADING (what it lives by
// before what it also can), so two groups can share a hue: the legend names every group and
// lists them in the bar's order.
const ABILITY_COLOURS = ["#e76624", "#338ced", "#9887ef", "#e24d8b", "#0aac23", "#00a888", "#eb6263", "#d28e05"];
const NO_ABILITY_COLOUR = "#9c9c9c";
const LEADING = [4, 6, 1, 2, 3, 5, 0, 7];

const CORAL_COLOUR = "#d9847c";
const ANIMAL_COLOUR = "#c9a66b";

export function groupColour(abilities) {
  if (abilities === "corals") return CORAL_COLOUR;
  if (abilities === "animals") return ANIMAL_COLOUR;
  if (typeof abilities !== "number") return NO_ABILITY_COLOUR;
  const lead = LEADING.find((bit) => (abilities >> bit) & 1);
  return lead === undefined ? NO_ABILITY_COLOUR : ABILITY_COLOURS[lead];
}

// Who lives in the tank: the living strains (carbon above 0) grouped by their abilities,
// `{ group, abilities, carbon, share }` each, carbon in mol C and as a share of all, largest
// first (ties by the abilities' number). Empty for a tank with nothing alive.
export function composition(strains) {
  const carbon = new Map();
  let total = 0;
  for (const s of strains || []) {
    if (typeof s.total_c !== "number" || !(s.total_c > 0) || !Number.isFinite(s.total_c)) continue;
    carbon.set(s.abilities, (carbon.get(s.abilities) || 0) + s.total_c);
    total += s.total_c;
  }
  return [...carbon]
    .sort((a, b) => b[1] - a[1] || a[0] - b[0])
    .map(([abilities, c]) => ({ group: groupName(abilities), abilities, carbon: c, share: c / total }));
}

// All living carbon in the tank: microbial strain groups plus corals and animals from `readings`.
export function compositionWithLife(strains, readings) {
  const groups = composition(strains).map((g) => ({ ...g }));
  const r = readings || {};
  if (typeof r.corals_c === "number" && Number.isFinite(r.corals_c) && r.corals_c > 0) {
    groups.push({ group: "corals", abilities: "corals", carbon: r.corals_c, share: 0 });
  }
  if (typeof r.animals_c === "number" && Number.isFinite(r.animals_c) && r.animals_c > 0) {
    groups.push({ group: "animals", abilities: "animals", carbon: r.animals_c, share: 0 });
  }
  const total = groups.reduce((n, g) => n + g.carbon, 0);
  if (!(total > 0)) return [];
  groups.sort((a, b) => b.carbon - a.carbon || String(a.abilities).localeCompare(String(b.abilities)));
  for (const g of groups) g.share = g.carbon / total;
  return groups;
}

// The composition for a bar of at most `most` segments: the largest groups, and the rest
// folded into one (`abilities` null).
export function forBar(groups, most = 8) {
  if (groups.length <= most) return groups;
  const rest = groups.slice(most - 1);
  return [...groups.slice(0, most - 1), {
    group: `${rest.length} other groups`,
    abilities: null,
    carbon: rest.reduce((n, g) => n + g.carbon, 0),
    share: rest.reduce((n, g) => n + g.share, 0),
  }];
}

// The points that have a value.
function valued(points) {
  return (points || []).filter((p) => typeof p[1] === "number" && Number.isFinite(p[1]));
}

// What a chart of `points` ([step, value] each) spans; null without a point.
export function chartRange(points) {
  const ps = valued(points);
  if (ps.length === 0) return null;
  let min = Infinity;
  let max = -Infinity;
  for (const [, v] of ps) {
    if (v < min) min = v;
    if (v > max) max = v;
  }
  return { fromStep: ps[0][0], toStep: ps[ps.length - 1][0], min, max };
}

// Where a point of the range lies in a box `w` × `h`: steps along x, the largest value at
// the top. A flat line lies at half the height, a single step at half the width.
function placer(range, w, h) {
  const steps = range.toStep - range.fromStep;
  const span = range.max - range.min;
  return ([step, v]) => [
    steps > 0 ? ((step - range.fromStep) / steps) * w : w / 2,
    span > 0 ? h - ((v - range.min) / span) * h : h / 2,
  ];
}

// The line of a chart as an SVG path in a box `w` × `h`. Empty without a point; a single
// point is a line of no length (a dot, drawn with round ends).
export function chartPath(points, w, h) {
  const ps = valued(points);
  const range = chartRange(ps);
  if (!range) return "";
  const at = placer(range, w, h);
  const n = (x) => String(Math.round(x * 100) / 100);
  const parts = ps.map((p) => at(p).map(n).join(" "));
  if (parts.length === 1) parts.push(parts[0]);
  return "M" + parts.join("L");
}

// The point nearest to `x` (0 to `w`) along the chart, and where it lies: `{ step, value, x, y }`.
export function nearestPoint(points, x, w, h) {
  const ps = valued(points);
  const range = chartRange(ps);
  if (!range) return null;
  const at = placer(range, w, h);
  let best = null;
  for (const p of ps) {
    const [px, py] = at(p);
    if (best === null || Math.abs(px - x) < Math.abs(best.x - x)) best = { step: p[0], value: p[1], x: px, y: py };
  }
  return best;
}

// The tank day a step lies in.
export function tankDay(step) {
  return Math.floor(step / STEPS_PER_DAY);
}

// The tank's local time of day, "HH:MM", at `unixS` with the frame's offset east of UTC.
export function localTime(unixS, offsetMinutes) {
  const s = (((unixS + (offsetMinutes || 0) * 60) % 86400) + 86400) % 86400;
  const two = (n) => String(n).padStart(2, "0");
  return `${two(Math.floor(s / 3600))}:${two(Math.floor((s % 3600) / 60))}`;
}

function span(seconds) {
  if (seconds < 60) return `${seconds} s`;
  if (seconds < 3600) return `${Math.floor(seconds / 60)} min`;
  if (seconds < 86400) return `${Math.floor(seconds / 3600)} h ${Math.floor((seconds % 3600) / 60)} min`;
  return `${Math.floor(seconds / 86400)} d ${Math.floor((seconds % 86400) / 3600)} h`;
}

// What the tank is doing: live, catching up, run-in, or fast forwarding (steps done of steps asked,
// said in days).
export function modeText(frame) {
  const ff = frame.mode && frame.mode.FastForward;
  if (ff) {
    const days = ff.total / STEPS_PER_DAY;
    return `fast forward: ${(ff.done / STEPS_PER_DAY).toFixed(2)} of ${figureOfDays(days)} ${days === 1 ? "day" : "days"}`;
  }
  const ri = frame.mode && frame.mode.RunIn;
  if (ri) {
    return ri.failed ? `run-in: failed (day ${ri.max_days})` : `run-in: day ${ri.day} of ${ri.max_days}`;
  }
  if (frame.behind_s > 0) return `catching up, ${span(frame.behind_s)} behind`;
  return "live";
}

function figureOfDays(days) {
  return Number.isInteger(days) ? String(days) : days.toFixed(2);
}

// A species' Latin name without what its definition remarks in brackets ("Trochus sp. (trade
// trochus: ...)").
export const latinName = (latin) => (latin ? String(latin).replace(/\s*\(.*\)\s*$/, "") : latin);

// A command of the log (`SetAlkTarget { eq_m3: 3.2 }`) as short words: its name, and its value
// where it has a single plain one ("set alk target: 3.2").
export function commandText(text) {
  const [, name, body = ""] = /^(\w+)\s*(?:\{(.*)\})?/s.exec(String(text)) || [null, String(text)];
  const words = name.replace(/([a-z])([A-Z])/g, "$1 $2").toLowerCase();
  const only = /^\s*\w+: ([\w.-]+)\s*$/.exec(body);
  return only ? `${words}: ${only[1]}` : words;
}

// An event of a frame in plain words. `polypOf` maps a colony id to the polyp whose tissue it
// is (the frames' `polyp_colonies`): such a colony is named as its Aiptasia, the number the
// page shows. Null for a polyp's colony that died: the polyp's own `PolypDied` tells it.
export function eventText(event, polypOf = new Map()) {
  const kind = Object.keys(event)[0];
  const e = event[kind] || {};
  const name = (id) => (polypOf.has(id) ? `aiptasia #${polypOf.get(id)}` : `coral #${id}`);
  const piece = (id) => (polypOf.has(id) ? `aiptasia #${polypOf.get(id)}` : `piece #${id}`);
  switch (kind) {
    case "Born": {
      const from = e.parent === null || e.parent === undefined ? ", new" : ` from ${e.parent}`;
      return `strain ${e.id}${from}: ${groupName(e.abilities)}`;
    }
    case "Extinct":
      return `strain ${e.id}: died out`;
    case "Culled":
      return `strain ${e.id}: removed (strain limit)`;
    case "Command":
      // (a key holder's command, or the server's own: a rollback, a fast forward's start)
      // (that somebody stands at the glass is told several times a minute, and is no news)
      return String(e.text).startsWith("Presence") ? null : commandText(e.text);
    case "FlowRefreshed":
      return e.converged ? `flow refreshed (${e.iterations} steps)` : `flow refreshed (unsettled)`;
    case "CoralDied":
      return polypOf.has(e.id) ? null : `coral #${e.id} died (${e.cause})`;
    case "CoralGrew":
      return `${name(e.id)} grew (+${e.cells})`;
    case "CoralShrank":
      return `${name(e.id)} shrank (-${e.cells})`;
    case "SkeletonBecameRock":
      return `skeleton became rock (${e.cells})`;
    case "CoralAdded":
      return `coral #${e.id} added: ${e.species}`;
    case "CoralRemoved":
      return `coral #${e.id} removed`;
    case "CoralSpawned":
      return `coral #${e.parent} spawned #${e.child}`;
    case "CoralSplit":
      return `coral #${e.parent} split into #${e.child}`;
    case "CoralAttacked":
      return `${name(e.attacker)} attacked ${name(e.victim)}`;
    case "PieceLetGo":
      // a polyp lets go whole: its colony is the piece
      return e.parent === e.piece ? `${name(e.parent)} let go` : `${name(e.parent)} shed piece #${e.piece}`;
    case "PieceAttached":
      return `${piece(e.id)} attached`;
    case "PieceLost":
      return `${piece(e.id)} lost (${e.how})`;
    case "PumpMoved":
      return `pump moved (${e.kind})`;
    case "AnimalAdded":
      return `animal #${e.id} added: ${e.species}`;
    case "AnimalRemoved":
      return `animal #${e.id} removed`;
    case "PolypTorn":
      return `aiptasia #${e.parent} tore off #${e.piece}`;
    case "PolypDied":
      return `aiptasia #${e.id} died`;
    case "CoralNipped":
      return `crab #${e.crab} nipped ${name(e.colony)}`;
    default:
      return `${kind}: ${JSON.stringify(e)}`;
  }
}

// The last EVENTS_KEPT events the frames brought, newest first: `{ step, day, text }` each.
// Events are best-effort on the wire; an event that comes again (the newest frame, sent again
// after a reconnect) is told once. The polyps' colonies (`polyp_colonies` of every frame seen)
// are remembered: a polyp that died or let go is no longer listed in the frame that tells it.
export const EVENTS_KEPT = 20;

export class EventLog {
  constructor() {
    this.list = [];
    this.seen = [];
    this.polypOf = new Map();
  }

  add(events, polypColonies) {
    for (const [polyp, colony] of polypColonies || []) this.polypOf.set(colony, polyp);
    for (const event of events || []) {
      const mark = JSON.stringify(event);
      if (this.seen.includes(mark)) continue;
      const kind = Object.keys(event)[0];
      const step = (event[kind] && event[kind].step) || 0;
      this.seen.unshift(mark);
      const text = eventText(event, this.polypOf);
      if (text !== null) this.list.unshift({ step, day: tankDay(step), text });
    }
    this.seen.length = Math.min(this.seen.length, EVENTS_KEPT);
    this.list.length = Math.min(this.list.length, EVENTS_KEPT);
  }
}

// The question for the last `days` tank days of `field` when the tank is at `step`: whole
// day files, from the day the span begins in.
export function historyPath(field, days, step) {
  const to = tankDay(step);
  const from = tankDay(Math.max(0, step - days * STEPS_PER_DAY));
  return `api/history?field=${encodeURIComponent(field)}&from_day=${from}&to_day=${to}`;
}

// The points of a chart over the last `days` tank days: the history's, then one a tank minute
// from the frames.
export class Series {
  constructor(days) {
    this.days = days;
    this.points = [];
  }

  // The history's answer, cut to the days shown before `step` (the tank's step now).
  load(points, step) {
    this.points = valued(points);
    this.trim(step);
  }

  // A frame's value. Kept when it is a tank minute after the last point. A step at or before
  // the last point (a rollback) takes the place of every point from that step on.
  add(step, value) {
    if (typeof value !== "number" || !Number.isFinite(value)) return;
    const ps = this.points;
    const last = ps.length > 0 ? ps[ps.length - 1][0] : -Infinity;
    if (step > last && step - last < STEPS_PER_POINT) return;
    while (ps.length > 0 && ps[ps.length - 1][0] >= step) ps.pop();
    ps.push([step, value]);
    this.trim(step);
  }

  trim(step) {
    const from = step - this.days * STEPS_PER_DAY;
    let drop = 0;
    while (drop < this.points.length && this.points[drop][0] < from) drop++;
    if (drop > 0) this.points.splice(0, drop);
  }
}

// ---- the page's part ----

// The chart's box in its own units (the SVG's viewBox; it is stretched to the panel's width).
const CHART_W = 300;
const CHART_H = 100;
export const DAY_CHOICES = [1, 7, 30];

function element(doc, tag, className, text) {
  const e = doc.createElement(tag);
  if (className) e.className = className;
  if (text !== undefined) e.textContent = text;
  return e;
}

// The hover text on the tank: the five quick readings as lines of `el`.
export function showQuick(el, readings) {
  const doc = el.ownerDocument;
  el.replaceChildren(...quick(readings).map((r) => {
    const line = element(doc, "div");
    line.dataset.key = r.key;
    line.append(element(doc, "span", "name", r.name), " ", element(doc, "span", "figure", r.text));
    return line;
  }));
}

// The readouts panel. `root` is the panel's element (index.html: the parts are found by
// their `data-r`); `api` the page's Api.
export class Readouts {
  constructor(root, api) {
    this.root = root;
    this.doc = root.ownerDocument;
    this.api = api;
    this.part = (name) => root.querySelector(`[data-r="${name}"]`);
    this.open = false;
    this.frameNow = null;
    this.events = new EventLog();
    this.field = CHART_FIELDS[0];
    this.days = DAY_CHOICES[0];
    this.series = new Series(this.days);
    // counts the history questions, so that a late answer to an earlier choice is dropped
    this.asked = 0;
    // the chart's note when the history could not be read
    this.trouble = "";
    // the history is wanted (the panel was opened, a choice made) but no frame has come yet
    this.wanted = false;

    const select = this.part("field");
    for (const f of CHART_FIELDS) {
      const option = element(this.doc, "option", "", f.unit ? `${f.name} (${f.unit})` : f.name);
      option.value = f.key;
      select.append(option);
    }
    select.addEventListener("change", () => {
      this.field = CHART_FIELDS.find((f) => f.key === select.value) || CHART_FIELDS[0];
      this.loadHistory();
    });
    const days = this.part("days");
    for (const d of DAY_CHOICES) {
      const button = element(this.doc, "button", "", d === 1 ? "1 day" : `${d} days`);
      button.type = "button";
      button.dataset.days = String(d);
      button.setAttribute("aria-pressed", String(d === this.days));
      button.addEventListener("click", () => {
        this.days = d;
        for (const b of days.children) b.setAttribute("aria-pressed", String(b === button));
        this.loadHistory();
      });
      days.append(button);
    }
    const chart = this.part("chart");
    chart.addEventListener("pointermove", (e) => this.pointAt(e));
    chart.addEventListener("pointerleave", () => this.pointAt(null));
  }

  // Another tank: nothing of the old one stays.
  reset() {
    this.frameNow = null;
    this.events = new EventLog();
    this.series = new Series(this.days);
    this.asked++;
    this.trouble = "";
    this.wanted = this.open;
    if (this.open) this.render();
  }

  // The panel was opened or closed. Opening asks for the history of the choice as it stands.
  setOpen(open) {
    this.open = open;
    if (!open) return;
    this.loadHistory();
    this.render();
  }

  // Every frame of the stream.
  frame(frame) {
    this.frameNow = frame;
    this.events.add(frame.events, frame.polyp_colonies);
    this.series.add(frame.step, (frame.readings || {})[this.field.key]);
    if (this.wanted) this.loadHistory();
    if (this.open) this.render();
  }

  // One question for the history of the chosen field and days; until it is answered, and if
  // it is not, the chart has the frames' points only.
  loadHistory() {
    const frame = this.frameNow;
    this.wanted = frame === null;
    if (!frame) return;
    const asked = ++this.asked;
    const field = this.field;
    const series = new Series(this.days);
    series.add(frame.step, (frame.readings || {})[field.key]);
    this.series = series;
    this.trouble = "";
    this.drawChart();
    this.api.get(historyPath(field.field, this.days, frame.step)).then(
      (answer) => {
        if (asked !== this.asked) return;
        // the frames' points since the question stay: they are newer than the answer's
        const since = series.points;
        const now = this.frameNow || frame;
        series.load(Array.isArray(answer.points) ? answer.points : [], now.step);
        for (const [step, value] of since) series.add(step, value);
        this.drawChart();
      },
      (err) => {
        if (asked !== this.asked) return;
        this.trouble = `History: not read (${err.message})`;
        this.drawChart();
      },
    );
  }

  render() {
    const frame = this.frameNow;
    if (!frame) return;
    const doc = this.doc;
    this.part("time").textContent =
      `day ${tankDay(frame.step)}, ${localTime(frame.unix_s, frame.utc_offset_minutes)} tank time`;
    this.part("mode").textContent = modeText(frame);
    this.part("values").replaceChildren(...forPeople(frame.readings).flatMap((r) => {
      const value = element(doc, "dd", "", r.text);
      value.dataset.key = r.key;
      return [element(doc, "dt", "", r.name), value];
    }));
    this.drawChart();

    const groups = forBar(compositionWithLife(frame.strains, frame.readings));
    const percent = (share) => (share >= 0.0995 ? `${Math.round(share * 100)} %` : `${figure(share * 100)} %`);
    this.part("bar").replaceChildren(...groups.map((g) => {
      const segment = element(doc, "span");
      segment.style.flexGrow = String(g.share);
      segment.style.background = groupColour(g.abilities);
      segment.title = `${g.group}: ${percent(g.share)}, ${figure(g.carbon)} mol C`;
      return segment;
    }));
    const legend = groups.map((g) => {
      const item = element(doc, "li");
      const swatch = element(doc, "span", "swatch");
      swatch.style.background = groupColour(g.abilities);
      item.append(swatch, element(doc, "span", "group", g.group),
        element(doc, "span", "figure", `${percent(g.share)}, ${figure(g.carbon)} mol C`));
      return item;
    });
    if (legend.length === 0) legend.push(element(doc, "li", "none", "nothing alive"));
    this.part("legend").replaceChildren(...legend);

    const events = this.events.list.map((e) => element(doc, "li", "", `day ${e.day}: ${e.text}`));
    if (events.length === 0) events.push(element(doc, "li", "none", "none yet"));
    this.part("events").replaceChildren(...events);
  }

  // The series in the unit shown.
  shownPoints() {
    const factor = this.field.factor;
    return this.series.points.map(([step, v]) => [step, v * factor]);
  }

  drawChart() {
    if (!this.open) return;
    const points = this.shownPoints();
    const range = chartRange(points);
    this.part("line").setAttribute("d", chartPath(points, CHART_W, CHART_H));
    this.part("chart").dataset.points = String(points.length);
    const flat = range !== null && range.max === range.min;
    this.part("max").textContent = range && !flat ? withUnit(range.max, this.field.unit) : "";
    this.part("min").textContent = range && !flat ? withUnit(range.min, this.field.unit) : "";
    this.part("mid").textContent = flat ? withUnit(range.max, this.field.unit) : "";
    this.part("cursor").setAttribute("visibility", "hidden");
    this.part("note").textContent = this.note(range, points.length);
  }

  note(range, count) {
    if (this.trouble) return this.trouble;
    if (!range) return "no measurements yet";
    if (count === 1) return this.when(range.toStep);
    return `${this.when(range.fromStep)} to ${this.when(range.toStep)}`;
  }

  // The tank day and local time of a step, reckoned back from the newest frame.
  when(step) {
    const frame = this.frameNow;
    if (!frame) return `day ${tankDay(step)}`;
    const unixS = frame.unix_s - (frame.step - step) * STEP_S;
    return `day ${tankDay(step)}, ${localTime(unixS, frame.utc_offset_minutes)}`;
  }

  // The pointer over the chart: the point nearest to it is named; `null` when it left.
  pointAt(e) {
    const cursor = this.part("cursor");
    const points = this.shownPoints();
    const box = e ? this.part("chart").getBoundingClientRect() : null;
    const p = box && box.width > 0 ? nearestPoint(points, ((e.clientX - box.left) / box.width) * CHART_W, CHART_W, CHART_H) : null;
    if (!p) {
      cursor.setAttribute("visibility", "hidden");
      this.part("note").textContent = this.note(chartRange(points), points.length);
      return;
    }
    cursor.setAttribute("x1", String(p.x));
    cursor.setAttribute("x2", String(p.x));
    cursor.setAttribute("visibility", "visible");
    this.part("note").textContent = `${this.when(p.step)}: ${withUnit(p.value, this.field.unit)}`;
  }
}
