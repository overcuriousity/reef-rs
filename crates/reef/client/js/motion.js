// The corals' motion rules (pure: no DOM, no clock of their own).

import {
  LEAN_SLIGHT_M_S,
  LEAN_STRONG_M_S,
  FLUTTER_HZ_PER_M_S,
  XENIA_BEATS_PER_MIN,
  XENIA_REST_MOST,
} from "./palette.js";

const clamp01 = (v) => (v < 0 ? 0 : v > 1 ? 1 : v);

// `from` to `to` in a straight line over `overMs`, `sinceMs` after the start; held at either end.
export function ease(from, to, sinceMs, overMs) {
  if (!(overMs > 0)) return to;
  return from + (to - from) * clamp01(sinceMs / overMs);
}

// The lean strip a current along x (m/s, positive to the right) calls for; a current to the
// left uses the same strip mirrored. No current, no lean.
export function leanOf(vx) {
  const a = Math.abs(vx);
  const strip = a < LEAN_SLIGHT_M_S ? "upright" : a < LEAN_STRONG_M_S ? "slight" : "strong";
  return { strip, mirrored: strip !== "upright" && vx < 0 };
}

// A fixed pseudo-random phase (0 up to 1) per cell.
export function phaseOf(x, y) {
  let h = Math.imul(x | 0, 0x9e3779b1) ^ Math.imul(y | 0, 0x85ebca6b);
  h = Math.imul(h ^ (h >>> 15), 0x2c1b3c6d);
  h = Math.imul(h ^ (h >>> 12), 0x297a2d39);
  h ^= h >>> 15;
  return (h >>> 0) / 4294967296;
}

// Flutter, -1 to 1: a swing of `phase` (0 to 1). `flutterMs` is the colony's integrated
// flutter time (`Corals.at` gives it: time counted in proportion to the current's speed, so a
// current that changes never makes the swing jump); it runs FLUTTER_HZ_PER_M_S cycles a
// second per m/s. `vx` is the colony's current: where `leanOf` says upright (no current, or
// a slight one) there is no flutter, exactly 0. How much it moves anything is the caller's
// (FLUTTER_SHARE).
export function flutter(phase, flutterMs, vx) {
  if (Math.abs(vx) < LEAN_SLIGHT_M_S) return 0;
  return Math.sin(2 * Math.PI * (phase + (FLUTTER_HZ_PER_M_S * flutterMs) / 1000));
}

// The frame (0 to nFrames - 1) of a pulsing polyp's beat. `beatMs` is the polyp's integrated
// beat time (`Corals.at` gives it: time counted at `beatClock` of the pulse, so it stands
// still at pulse 0 and never goes back); XENIA_BEATS_PER_MIN beats a minute of it. `phase`
// (0 to 1) is where in the beat the polyp is at beat time 0.
export function beatFrame(beatMs, phase, nFrames) {
  const turn = (((phase + (beatMs * XENIA_BEATS_PER_MIN) / 60000) % 1) + 1) % 1;
  return Math.min(nFrames - 1, Math.floor(turn * nFrames));
}

// The share of its beats a xenia polyp rests through at `pulse` (0 to 1).
export function restShare(pulse) {
  return XENIA_REST_MOST * (1 - clamp01(pulse));
}

// How fast a xenia's beat clock runs at `pulse` (0 to 1), against full pulse: so much faster
// than the pulse that the beats not rested through come XENIA_BEATS_PER_MIN × pulse a minute.
// 0 at pulse 0, 1 at pulse 1, never negative.
export function beatClock(pulse) {
  const q = clamp01(pulse);
  return q / (1 - restShare(q));
}

// How far a xenia polyp closes in a beat at `pulse` (0 to 1): 1 a full fist, 0 not at all.
export function closeDepth(pulse) {
  return Math.sqrt(clamp01(pulse));
}

// The frame of a polyp that is `ext` (0 to 1) out: frame 0 at 0, the last at 1.
export function polypFrame(ext, nFrames) {
  return Math.round(clamp01(ext) * (nFrames - 1));
}

// How many whole pixels sideways pixel row `row` of `rows` moves, row 0 the foot: 0 at the foot,
// `lean` (pixels, signed, to the right positive) at the top row, in between in proportion.
export function rowShift(row, rows, lean) {
  if (rows <= 1) return 0;
  const s = Math.round((lean * Math.min(Math.max(row, 0), rows - 1)) / (rows - 1));
  return s === 0 ? 0 : s;
}
