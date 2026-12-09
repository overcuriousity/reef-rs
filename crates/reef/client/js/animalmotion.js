// Where an animal is between two animals pictures (pure: no DOM, no clock of its own: the time
// comes in as an argument).
//
// The server sends the animals' places once a simulation step (10 s of tank time at normal
// speed). Drawn as they come, every animal would hop at the same moment every few seconds.
// Instead each animal takes the way from where it is drawn when a picture comes to its new
// place over the wall time of the steps between the two pictures, by its species' gait
// (palette.js ANIMAL_GAIT): a copepod in a few short darts with stills between, or in one
// flick when the way is long; a snail gliding evenly. Each animal's timing is drawn from its
// id and the step, so no two animals move together, and the same tank moves the same in every
// browser. An animal new to a picture appears at its place; one gone from it is dropped. A
// picture more than ANIMAL_SNAP_STEPS steps on, or not after the last (a rollback), puts
// everything at its new place at once.

import { ANIMAL_GAIT, ANIMAL_GAIT_DEFAULT, ANIMAL_SNAP_STEPS, ANIMAL_STEP_MS } from "./palette.js";
import { spread } from "./animalplace.js";

// How strongly a new step's wall time moves the running mean.
const MEAN_WEIGHT = 0.2;

// A dart's ease: fast start, soft stop.
function easeOut(u) {
  return 1 - (1 - u) ** 3;
}

export class AnimalMotion {
  constructor() {
    this.msPerStep = ANIMAL_STEP_MS;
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
    if (moving) {
      const sample = (nowMs - this.ms) / steps;
      if (sample > 0) this.msPerStep += MEAN_WEIGHT * (sample - this.msPerStep);
    }
    const dur = this.msPerStep * steps;
    const seed = Number(BigInt.asUintN(16, BigInt(step)));
    const ways = new Array(animals.n);
    const byId = new Map();
    for (let i = 0; i < animals.n; i++) {
      const id = animals.id[i];
      const x1 = animals.x[i], y1 = animals.y[i];
      const d1 = depthOf ? depthOf(i) : 0;
      byId.set(id, i);
      const old = this.byId.get(id);
      if (!moving || old === undefined) {
        ways[i] = { x0: x1, y0: y1, x1, y1, d0: d1, d1, darts: null, len: 0, t0: nowMs, dur: 0 };
        continue;
      }
      const now = this.at(old, nowMs);
      const d0 = now.depthFrom + (now.depthTo - now.depthFrom) * now.t;
      const gait = ANIMAL_GAIT[names[animals.species[i]]] ?? ANIMAL_GAIT_DEFAULT;
      const way = { x0: now.x, y0: now.y, x1, y1, d0, d1, darts: null, len: gait.dart_ms ?? 0, t0: nowMs, dur };
      if (gait.kind === "dart") way.darts = this.darts(gait, id ^ seed, Math.hypot(x1 - now.x, y1 - now.y), dur);
      ways[i] = way;
    }
    this.ways = ways;
    this.byId = byId;
    this.until = 0;
    for (const w of ways) if (w.dur > 0 && (w.x0 !== w.x1 || w.y0 !== w.y1 || w.d0 !== w.d1)) this.until = Math.max(this.until, w.t0 + w.dur);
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

  // Where animal `i` of the last picture is at `nowMs`: `{ x, y, depthFrom, depthTo, t }`,
  // fine cells along its way and how far through its depth change it is (0 to 1).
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
    return { x: at.x, y: at.y, depthFrom: w.d0, depthTo: w.d1, t };
  }
}
