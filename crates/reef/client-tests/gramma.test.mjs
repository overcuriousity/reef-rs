// The royal gramma's pixel art and the falling food: gramma.js, food.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { DARK, DEEP, GOLD, GRAMMA_REFLECTANCE, VIOLET, YELLOW, grammaSprite } from "../client/js/gramma.js";
import { AnimalMotion } from "../client/js/animalmotion.js";
import { rockAbove } from "../client/js/animalplace.js";
import { FoodMotion, parseFood } from "../client/js/food.js";

// the mean column of the pixels of the given colours
const middle = (s, ps) => {
  const xs = [...s.px].flatMap((p, i) => (ps.includes(p) ? [i % s.w] : []));
  return xs.reduce((a, b) => a + b, 0) / xs.length;
};

test("it is as long as it is and violet in front, yellow behind", () => {
  for (const [lengthMm, w] of [[50, 33], [80, 53]]) {
    const s = grammaSprite({ lengthMm });
    assert.equal(s.w, w);
    assert.equal(s.px.length, s.w * s.h);
    assert.ok([...s.px].every((p) => p < GRAMMA_REFLECTANCE.length));
    assert.ok(middle(s, [VIOLET, DEEP]) > w / 2 && middle(s, [YELLOW, GOLD]) < w / 2, "it faces right");
    assert.ok(middle(s, [DARK]) > 0.65 * w, "its eye and spot are in front");
  }
  assert.equal(grammaSprite({ lengthMm: Number.NaN }).w, 33);
});

test("it turns to the left and upside down", () => {
  const r = grammaSprite({}), l = grammaSprite({ headingRad: Math.PI }), o = grammaSprite({ over: true });
  for (let y = 0; y < r.h; y++) for (let x = 0; x < r.w; x++) {
    assert.equal(l.px[y * r.w + r.w - 1 - x], r.px[y * r.w + x]);
    assert.equal(o.px[(r.h - 1 - y) * r.w + x], r.px[y * r.w + x]);
  }
  assert.deepEqual([l.ax, o.ay], [r.w - 1 - r.ax, r.h - 1 - r.ay]);
});

test("the food picture is read, and one that does not fit is not", () => {
  const f = parseFood(Uint8Array.from([144, 1, 1, 0, 0, 0, 15, 0, 44, 1]));
  assert.deepEqual([f.ring, f.n, f.x[0], f.y[0]], [40, 1, 1.5, 30]);
  assert.equal(parseFood(Uint8Array.from([144, 1, 1, 0, 0, 0, 15, 0])), null);
  assert.equal(parseFood(new Uint8Array(0)), null);
});

test("morsels fall from the nearest place before", () => {
  const m = new FoodMotion();
  assert.deepEqual(m.places(0), []);
  m.take({ ring: 0, n: 2, x: [0, 10], y: [0, 0] }, 0, 1000);
  assert.deepEqual(m.places(0), [[0, 0], [10, 0]], "new ones appear where they are");
  // the first is eaten, the second has fallen
  m.take({ ring: 0, n: 1, x: [10], y: [8] }, 1000, 1000);
  assert.deepEqual(m.places(1500), [[10, 4]]);
  assert.deepEqual(m.depth, [0.618], "it keeps its depth");
  assert.ok(m.busy(1500) && !m.busy(2000));
  m.take(null, 2000, 1000);
  assert.deepEqual(m.places(2000), []);
});

test("it hangs under a ledge, a whole cell over it", () => {
  const world = { w: 2, h: 2, kinds: [1, 0, 0, 0], frontKinds: [0, 0, 0, 0] };
  assert.ok(rockAbove(world, 0, 1, 3));
  assert.ok(!rockAbove(world, 0, 3, 3) && !rockAbove(world, 1, 1, 3) && !rockAbove(world, 0, 1, 1));
});

test("it gapes at a rival, its fins up", () => {
  for (const lengthMm of [30, 50, 80]) {
    const r = grammaSprite({ lengthMm }), g = grammaSprite({ lengthMm, gape: true });
    assert.ok(g.w === r.w && g.h > r.h);
    const mouth = g.ay * g.w + g.w - 1;
    assert.deepEqual([g.px[mouth], r.px[r.ay * r.w + r.w - 1] > 0], [0, true], "open in front");
    assert.ok(g.px.subarray(mouth - 12, mouth).includes(DARK));
  }
});

test("at a rival and away from it, it darts", () => {
  for (const [stance, darts] of [["attack", true], ["flee", true], ["threaten", false], ["none", false]]) {
    const fish = (x) => ({ n: 1, id: [8], species: [0], x: [x], y: [2], layer: [1], fish: new Map([[8, { hidden: false, startled: false, stance }]]) });
    const m = new AnimalMotion();
    m.take(fish(0), 1n, 0, ["gramma"]);
    m.take(fish(20), 2n, 1000, ["gramma"]);
    assert.equal(m.at(0, 1701).x === 20, darts, stance);
  }
});

test("startled it darts home", () => {
  const fish = (x, hidden, startled) => ({ n: 1, id: [8], species: [0], x: [x], y: [2], layer: [1], fish: new Map([[8, { hidden, startled }]]) });
  const m = new AnimalMotion();
  m.take(fish(0, false, false), 1n, 0, ["gramma"]);
  const home = fish(20, true, true);
  m.take(home, 2n, 1000, ["gramma"]);
  assert.ok(m.at(0, 1350).x > 10 && m.at(0, 1350).x < 20);
  assert.equal(m.at(0, 1701).x, 20);
});
