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
// the diatoms' brown film on the rock faces in mg C/m² against the share of its peak it must
// fall to (null when the rule sets none; `passed` also for a film that never grew), and the
// seconds to the earliest and the latest end at `pace` tank days per second (null while the
// pace is not known; 0 for the earliest once its day has come).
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
    film: typeof r.bloom_fall === "number" && Number.isFinite(r.bloom_fall) ? {
      value: r.brown,
      peak: r.brown_peak,
      target: r.bloom_fall * r.brown_peak,
      passed: !(r.brown_peak > 0) || r.brown <= r.bloom_fall * r.brown_peak,
    } : null,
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

// The progress as short lines (the owner wants no prose in the panels): the day and the days
// it can end between, the clear days of those needed, the last ended day's mean of ammonia
// and of nitrite against its limit, the diatom film against the most it may still hold, and
// when it ends.
export function progressLines(p) {
  const reading = (name, r) =>
    r.value === null ? `${name}: none yet (limit ${r.limit})` :
      `${name}: ${r.value.toFixed(2)} µmol/L (${r.ok ? "below" : "not below"} ${r.limit})`;
  return [
    `Run-in: day ${p.day} (ends day ${p.earliest}–${p.latest})`,
    `Clear days: ${p.clearDays} of ${p.needClearDays}`,
    reading("Ammonia", p.ammonia),
    reading("Nitrite", p.nitrite),
    ...(p.film ? [
      `Diatom film: ${Math.round(p.film.value)} mg C/m²`,
      p.film.passed ? `Bloom: passed, peak ${Math.round(p.film.peak)}` :
        `Bloom: peak ${Math.round(p.film.peak)}, ends ≤ ${Math.round(p.film.target)}`,
    ] : []),
    p.etaEarliestS === 0 ? `Ends within ${durationText(p.etaLatestS)}` :
      `Ends in ${durationText(p.etaEarliestS)} to ${durationText(p.etaLatestS)}`,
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
