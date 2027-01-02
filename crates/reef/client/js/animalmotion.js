// Where an animal is between two animals pictures (pure: no DOM, no clock of its own: the time
// comes in as an argument).
//
// The server sends the animals' places once a simulation step (10 s of tank time at normal
// speed). Drawn as they come, every animal would hop at the same moment every few seconds.
// Instead each animal takes the way from where it is drawn when a picture comes to its new
// place over the wall time of the steps between the two pictures, by its species' gait
// (palette.js ANIMAL_GAIT): a copepod in a few short darts with stills between, or in one
// flick when the way is long; a snail gliding evenly. Its heading turns the short way round
// to the new one within the way, each animal at a moment of its own, so that the sprites of
// all animals do not turn at once when a picture comes. Each animal's timing is drawn from its
// id and the step, so no two animals move together, and the same tank moves the same in every
// browser. An animal new to a picture appears at its place; one gone from it is dropped. A
// picture more than ANIMAL_SNAP_STEPS steps on, or not after the last (a rollback), puts
// everything at its new place at once.
//
// The wall time of a step is the median of the last STEP_SAMPLES intervals between pictures
// that came in order, a sample counted only when the picture before came in order too: the
// first interval after a page load (begun in the middle of a step) or after a snap is too
// short, and a burst of pictures (the end of a catch-up, a stalled connection) gives one or
// two samples far off. Too short a guess would end every way before the next picture comes,
// and all animals would stand still together, then start together.

import { ANIMAL_GAIT, ANIMAL_GAIT_DEFAULT, ANIMAL_SNAP_STEPS, ANIMAL_STEP_MS } from "./palette.js";
import { spread } from "./animalplace.js";

// How many recent intervals the guess of a step's wall time is the median of; it starts as
// that many of ANIMAL_STEP_MS.
const STEP_SAMPLES = 5;
// The share of an animal's way within which it turns, and the latest share at which it begins.
const TURN_SHARE = 0.5;
// How long the dart of a startled or fighting fish is, ms (a display choice).
const STARTLE_MS = 700;

// The heading turned from `a` to `b` the short way round by the share `u`.
function turn(a, b, u) {
  const d = Math.atan2(Math.sin(b - a), Math.cos(b - a));
  return u >= 1 ? b : a + d * u;
}

function median(list) {
  const s = [...list].sort((p, q) => p - q);
  const k = s.length >> 1;
  return s.length % 2 ? s[k] : (s[k - 1] + s[k]) / 2;
}

// A dart's ease: fast start, soft stop.
function easeOut(u) {
  return 1 - (1 - u) ** 3;
}

export class AnimalMotion {
  constructor() {
    this.msPerStep = ANIMAL_STEP_MS;
    this.samples = new Array(STEP_SAMPLES).fill(ANIMAL_STEP_MS);
    // whether the last picture came in order after another (its time begins a whole step)
    this.inStep = false;
    this.step = null;
    this.ms = 0;
    // per animal of the last picture: its way and the darts it takes along it
    this.ways = [];
    this.byId = new Map();
    // when the last way ends, ms
    this.until = 0;
  }

  // Whether any animal is still on its way at `nowMs` (the picture must be drawn again).
  busy(nowMs) {
    return nowMs < this.until;
  }

  // A new animals picture `animals` (animals.js parseAnimals) of simulation step `step`,
  // come at `nowMs`; `names` the species' names by index; `depthOf(i)` the depth share
  // animal `i` of this picture is drawn at (0 without it).
  take(animals, step, nowMs, names, depthOf = null) {
    const steps = this.step === null ? 0 : Number(step - this.step);
    const moving = steps >= 1 && steps <= ANIMAL_SNAP_STEPS;
    if (moving && this.inStep) {
      const sample = (nowMs - this.ms) / steps;
      if (sample > 0) {
        this.samples.push(sample);
        this.samples.shift();
        this.msPerStep = median(this.samples);
      }
    }
    this.inStep = moving;
    const dur = this.msPerStep * steps;
    const seed = Number(BigInt.asUintN(16, BigInt(step)));
    const ways = new Array(animals.n);
    const byId = new Map();
    for (let i = 0; i < animals.n; i++) {
      const id = animals.id[i];
      const x1 = animals.x[i], y1 = animals.y[i];
      const h1 = animals.heading ? animals.heading[i] : 0;
      const d1 = depthOf ? depthOf(i) : 0;
      byId.set(id, i);
      const old = this.byId.get(id);
      if (!moving || old === undefined) {
        ways[i] = { x0: x1, y0: y1, x1, y1, d0: d1, d1, h0: h1, h1, turnAt: 0, darts: null, len: 0, t0: nowMs, dur: 0 };
        continue;
      }
      const now = this.at(old, nowMs);
      const d0 = now.depthFrom + (now.depthTo - now.depthFrom) * now.t;
      const gait = ANIMAL_GAIT[names[animals.species[i]]] ?? ANIMAL_GAIT_DEFAULT;
      const turnAt = spread(id ^ seed, 6) * TURN_SHARE;
      const way = { x0: now.x, y0: now.y, x1, y1, d0, d1, h0: now.heading, h1, turnAt, darts: null, len: gait.dart_ms ?? 0, t0: nowMs, dur };
      // a startled fish shoots home at once, and so does one at a rival or away from it
      const fish = animals.fish?.get(id);
      if (fish?.startled || fish?.stance === "attack" || fish?.stance === "flee") [way.darts, way.len] = [[0], STARTLE_MS];
      else if (gait.kind === "dart") way.darts = this.darts(gait, id ^ seed, Math.hypot(x1 - now.x, y1 - now.y), dur);
      ways[i] = way;
    }
    this.ways = ways;
    this.byId = byId;
    this.until = 0;
    for (const w of ways) if (w.dur > 0 && (w.x0 !== w.x1 || w.y0 !== w.y1 || w.d0 !== w.d1 || w.h0 !== w.h1)) this.until = Math.max(this.until, w.t0 + w.dur);
    this.step = step;
    this.ms = nowMs;
  }

  // The start times of the darts (ms after the way's start) an animal of `gait` with `key`
  // takes along a way `length` fine cells long over `dur` ms.
  darts(gait, key, length, dur) {
    const len = gait.dart_ms;
    if (length > gait.flick_fine) return [spread(key, 3) * Math.max(0, dur / 2 - len)];
    const [lo, hi] = gait.darts;
    const n = lo + Math.min(hi - lo, Math.floor(spread(key, 4) * (hi - lo + 1)));
    const slot = dur / n;
    const out = [];
    for (let k = 0; k < n; k++) out.push(k * slot + spread(key, 5 + k) * Math.max(0, slot - len));
    return out;
  }

  // Where animal `i` of the last picture is at `nowMs`: `{ x, y, depthFrom, depthTo, t,
  // heading }`, fine cells along its way, how far through its depth change it is (0 to 1) and
  // where it faces (radians). It turns within TURN_SHARE of its way, from its own moment on
  // (`turnAt`); a darter turns as it darts.
  at(i, nowMs) {
    const w = this.ways[i];
    let t;
    if (w.dur <= 0) t = 1;
    else if (!w.darts) t = Math.min(1, Math.max(0, (nowMs - w.t0) / w.dur));
    else {
      const len = w.len;
      const n = w.darts.length;
      const since = nowMs - w.t0;
      let done = 0;
      for (const start of w.darts) {
        if (since >= start + len) done += 1;
        else if (since > start) done += easeOut((since - start) / len);
      }
      t = since >= w.dur ? 1 : done / n;
    }
    const at = t >= 1 ? { x: w.x1, y: w.y1 } : { x: w.x0 + (w.x1 - w.x0) * t, y: w.y0 + (w.y1 - w.y0) * t };
    const u = w.darts ? t : Math.min(1, Math.max(0, (t - w.turnAt) / TURN_SHARE));
    const heading = turn(w.h0, w.h1, u);
    return { x: at.x, y: at.y, depthFrom: w.d0, depthTo: w.d1, t, heading };
  }
}
