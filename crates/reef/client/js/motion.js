// The corals' motion rules (pure: no DOM, no clock of their own).

import {
  LEAN_SLIGHT_M_S,
  LEAN_STRONG_M_S,
  FLUTTER_HZ_PER_M_S,
  XENIA_BEATS_PER_MIN,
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

// Flutter, -1 to 1: a swing of `phase` (0 to 1) that goes quicker in faster water
// (FLUTTER_HZ_PER_M_S cycles a second per m/s) and is 0 in still water. The swing grows
// to its full size by the current of a slight lean, so that it does not start with a jump.
// How much it moves anything is the caller's (FLUTTER_SHARE).
export function flutter(phase, speedMs, nowMs) {
  const speed = Math.abs(speedMs);
  if (!(speed > 0)) return 0;
  const gate = Math.min(1, speed / LEAN_SLIGHT_M_S);
  return gate * Math.sin(2 * Math.PI * (phase + FLUTTER_HZ_PER_M_S * speed * (nowMs / 1000)));
}

// The frame (0 to nFrames - 1) of a pulsing polyp's beat. Full pulsing (`pulse` 1) is
// XENIA_BEATS_PER_MIN beats a minute, fewer in proportion to `pulse`; at 0 the frame stands
// still (the one of `phase`). The beat's phase is pulse × time, so with a pulse that changes,
// `nowMs` must be the beat time `Corals.at` gives (`beatMs`: time counted as the pulse runs,
// so the phase never goes back) and `pulse` 1; with a real clock and a changing pulse the
// frame would jump.
export function beatFrame(pulse, phase, nowMs, nFrames) {
  const beats = (clamp01(pulse) * XENIA_BEATS_PER_MIN * nowMs) / 60000;
  const turn = (((phase + beats) % 1) + 1) % 1;
  return Math.min(nFrames - 1, Math.floor(turn * nFrames));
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
