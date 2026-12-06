// What the tank is doing, for the page's captions and the run-in's progress (pure).
//
// `state` is a hello, a frame or `api/state`: anything with the server's `mode`
// (wire.rs: "NoTank", "Live", {FastForward}, {RunIn}).

import { STEPS_PER_DAY } from "./readouts.js";

// "none" (no tank), "runin", "failed" (a run-in that did not finish), "ff", or "live".
export function modeOf(state) {
  const m = state && state.mode;
  if (m === "NoTank") return "none";
  if (m && m.RunIn) return m.RunIn.failed ? "failed" : "runin";
  if (m && m.FastForward) return "ff";
  return "live";
}

// What everyone is told on the tank: nothing while it is live or fast forwarding.
export function captionOf(state) {
  switch (modeOf(state)) {
    case "none":
      return "No aquarium yet.";
    case "runin":
      return `Running in: day ${state.mode.RunIn.day}`;
    case "failed":
      return "The run-in did not finish.";
    default:
      return "";
  }
}

// mol/m³ as µmol/L, or null for what is no number.
const umol = (v) => (typeof v === "number" && Number.isFinite(v) ? v * 1000 : null);

// The run-in's progress from a state in mode RunIn: the day, the earliest and the latest day
// it can end on, the last ended day's ammonia and nitrite in µmol/L against their limits
// (3 and 1; `ok` false while there is no reading), the clear days so far and those needed,
// and the seconds to the earliest and the latest end at `pace` tank days per second (null
// while the pace is not known; 0 for the earliest once its day has come).
export function progressOf(state, pace) {
  const r = state.mode.RunIn;
  const reading = (v, limit) => {
    const value = umol(v);
    return { value, limit, ok: value !== null && value < limit };
  };
  const eta = (day) => {
    if (r.day >= day) return 0;
    return typeof pace === "number" && pace > 0 ? (day - r.day) / pace : null;
  };
  return {
    day: r.day,
    earliest: r.min_days,
    latest: r.max_days,
    ammonia: reading(r.tan, 3),
    nitrite: reading(r.no2, 1),
    clearDays: r.clear_days,
    needClearDays: r.need_clear_days,
    etaEarliestS: eta(r.min_days),
    etaLatestS: eta(r.max_days),
  };
}

// Seconds as "about N minutes" or "about N hours"; "not known yet" for null.
export function durationText(seconds) {
  if (seconds === null) return "not known yet";
  if (seconds < 90) return "about a minute";
  if (seconds < 5400) return `about ${Math.round(seconds / 60)} minutes`;
  return `about ${(seconds / 3600).toFixed(1)} hours`;
}

// The progress in sentences, one per line.
export function progressLines(p) {
  const reading = (name, r) =>
    r.value === null ? `${name}: no reading yet (must stay below ${r.limit} µmol/L)` :
      `${name}: ${r.value.toFixed(2)} µmol/L, ${r.ok ? "below" : "not below"} ${r.limit}`;
  return [
    `Day ${p.day}. It can end on day ${p.earliest} at the earliest and ends on day ${p.latest} at the latest.`,
    `It is run in once ammonia and nitrite have stayed below what a test kit detects for ${p.needClearDays} days ` +
      `running: ${p.clearDays} so far.`,
    reading("Ammonia, the last day's mean", p.ammonia),
    reading("Nitrite, the last day's mean", p.nitrite),
    p.etaEarliestS === 0 ? `The latest end is in ${durationText(p.etaLatestS)}.` :
      `The earliest end is in ${durationText(p.etaEarliestS)}, the latest in ${durationText(p.etaLatestS)}.`,
  ];
}

// How fast the tank runs, tank days per second, over the last WINDOW_S seconds of frames.
const WINDOW_S = 30;
export class Pace {
  constructor() {
    this.seen = [];
  }

  // A frame at tank day `day` (a fraction: step / STEPS_PER_DAY), seen at `nowS` seconds.
  add(day, nowS) {
    // the tank went back (a restart from the last whole day): start again
    if (this.seen.length > 0 && day < this.seen[this.seen.length - 1][0]) this.seen = [];
    this.seen.push([day, nowS]);
    while (this.seen.length > 2 && nowS - this.seen[0][1] > WINDOW_S) this.seen.shift();
  }

  addFrame(frame, nowS) {
    this.add(frame.step / STEPS_PER_DAY, nowS);
  }

  get value() {
    if (this.seen.length < 2) return null;
    const [d0, t0] = this.seen[0];
    const [d1, t1] = this.seen[this.seen.length - 1];
    return t1 > t0 && d1 > d0 ? (d1 - d0) / (t1 - t0) : null;
  }
}
