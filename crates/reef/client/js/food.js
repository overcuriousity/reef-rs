// The falling food (pure: no DOM): the food picture (tag 10, wire.rs) and where each morsel is
// between two pictures. The picture names no morsel, so each is taken to come from the nearest one of
// the picture before, and glides from there over the wall time of a step, as the animals do
// (animalmotion.js).

// `{ ring, n, x, y }`: the middle of the feeding ring and the morsels' places, fine cells; null when the
// length does not fit.
export function parseFood(bytes) {
  if (bytes.length < 6) return null;
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const n = dv.getUint32(2, true);
  if (bytes.length !== 6 + 4 * n) return null;
  const out = { ring: dv.getUint16(0, true) / 10, n, x: new Float32Array(n), y: new Float32Array(n) };
  for (let i = 0; i < n; i++) {
    out.x[i] = dv.getUint16(6 + 4 * i, true) / 10;
    out.y[i] = dv.getUint16(8 + 4 * i, true) / 10;
  }
  return out;
}

export class FoodMotion {
  constructor() {
    this.food = null;
    this.from = [];
    this.depth = [];
    this.next = 0;
    this.ms = 0;
    this.dur = 0;
  }

  // Takes the picture `food` at `nowMs`; `msPerStep` the wall time of a step (0: at once).
  take(food, nowMs, msPerStep) {
    if (food === this.food) return;
    const old = this.places(nowMs);
    const free = old.map(() => true);
    const oldDepth = this.depth;
    this.depth = [];
    this.from = !food ? [] : Array.from({ length: food.n }, (_, i) => {
      let best = -1, least = Infinity;
      old.forEach(([x, y], k) => {
        const d = (x - food.x[i]) ** 2 + (y - food.y[i]) ** 2;
        if (free[k] && d < least) [best, least] = [k, d];
      });
      // a morsel keeps the depth it is drawn at, a share of the front layer's
      this.depth.push(best < 0 ? (this.next++ * 0.618) % 1 : oldDepth[best]);
      if (best < 0) return [food.x[i], food.y[i]];
      free[best] = false;
      return old[best];
    });
    this.food = food;
    this.ms = nowMs;
    this.dur = msPerStep;
  }

  // The morsels' places at `nowMs`, `[x, y]` each, fine cells.
  places(nowMs) {
    const f = this.food;
    if (!f) return [];
    const u = this.dur > 0 ? Math.min(1, Math.max(0, (nowMs - this.ms) / this.dur)) : 1;
    return this.from.map(([x, y], i) => [x + (f.x[i] - x) * u, y + (f.y[i] - y) * u]);
  }

  // Whether a morsel is still on its way at `nowMs`.
  busy(nowMs) {
    return this.from.length > 0 && nowMs < this.ms + this.dur;
  }
}
