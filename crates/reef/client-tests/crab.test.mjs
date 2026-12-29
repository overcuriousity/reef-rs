// The rubble crab's pixel art: crab.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { CLAW, CRAB_REFLECTANCE, EGGS, LEG, PALE, SHELL, crabSprite } from "../client/js/crab.js";
import { ROCK, animalAt, drawAnimals } from "../client/js/animals.js";

const count = (s, p) => [...s.px].filter((v) => v === p).length;
const highest = (s, p) => Math.floor([...s.px].findIndex((v) => v === p) / s.w);
// how wide the widest row of the body (shell, pale shell) is
const bodyWidth = (s) => Math.max(...Array.from({ length: s.h }, (_, y) => {
  const row = [...s.px.slice(y * s.w, (y + 1) * s.w)];
  const own = row.flatMap((p, x) => (p === SHELL || p === PALE ? [x] : []));
  return own.length ? own[own.length - 1] - own[0] + 1 : 0;
}));
const both = [{ view: "side" }, { view: "above" }];

test("a grown crab is twelve millimetres wide without its legs, a young one half that", () => {
  for (const v of both) {
    const grown = crabSprite({ ...v, headingRad: 0 }), young = crabSprite({ ...v, headingRad: 0, young: true });
    assert.deepEqual([bodyWidth(grown), bodyWidth(young)], [8, 4], v.view);
    for (const s of [grown, young]) {
      assert.equal(s.px.length, s.w * s.h);
      assert.ok(s.ax >= 0 && s.ax < s.w && s.ay >= 0 && s.ay < s.h);
      assert.ok(count(s, LEG) >= 4, "it has legs");
    }
  }
});

test("walking the other way is its mirror image, and its body stays level", () => {
  const r = crabSprite({ view: "side", headingRad: 0 }), l = crabSprite({ view: "side", headingRad: Math.PI });
  assert.deepEqual([l.w, l.h, l.ay], [r.w, r.h, r.ay]);
  for (let y = 0; y < r.h; y++) for (let x = 0; x < r.w; x++) assert.equal(l.px[y * r.w + r.w - 1 - x], r.px[y * r.w + x]);
  assert.notDeepEqual([...l.px], [...r.px], "the legs tell the way");
  assert.deepEqual(crabSprite({ view: "side", headingRad: Number.NaN }), r);
});

test("on a pane or under a ledge it holds on with its legs", () => {
  const down = crabSprite({ headingRad: 0 });
  assert.deepEqual(crabSprite({ headingRad: 0, foot: [0, 1] }), down);
  const left = crabSprite({ headingRad: Math.PI / 2, foot: [-1, 0] }), right = crabSprite({ headingRad: Math.PI / 2, foot: [1, 0] });
  assert.deepEqual([left.w, left.h, left.ax], [down.h, down.w, 0], "its feet to the wall on its left");
  assert.equal(right.ax, right.w - 1);
  assert.equal(crabSprite({ headingRad: 0, foot: [0, -1] }).ay, 0, "hanging under a ledge");
  assert.notDeepEqual(crabSprite({ headingRad: -Math.PI / 2, foot: [-1, 0] }).px, left.px, "up or down the wall");
});

test("on the rock's face its side leads the way", () => {
  const along = crabSprite({ view: "above", headingRad: 0 }), up = crabSprite({ view: "above", headingRad: -Math.PI / 2 });
  assert.ok(along.w > along.h && up.h > up.w, "wide across the way it walks sideways");
});

test("claws, a soft shell and eggs are seen", () => {
  for (const v of both) {
    const at = (o) => crabSprite({ ...v, headingRad: 0, doing: "graze", ...o });
    const calm = at({});
    for (const doing of ["hunt", "nip"]) {
      const raised = at({ doing });
      assert.notDeepEqual([...raised.px], [...calm.px]);
      if (v.view === "side") assert.ok(highest(raised, CLAW) < highest(calm, CLAW), "claws up");
    }
    assert.deepEqual([count(calm, PALE), count(calm, EGGS)], [0, 0]);
    assert.ok(count(at({ soft: true }), PALE) > 0 && count(at({ soft: true }), SHELL) === 0);
    assert.ok(count(at({ brood: true }), EGGS) >= 4);
  }
});

test("every pixel is clear or a colour of the palette", () => {
  for (const v of both) for (const young of [false, true]) for (const doing of ["graze", "hunt"]) for (const soft of [false, true]) {
    for (const h of [0, 1, 2, 3, 4, 5]) {
      for (const p of crabSprite({ ...v, young, doing, soft, brood: true, headingRad: h }).px) {
        assert.ok(p === 0 || CRAB_REFLECTANCE[p], `${p}`);
      }
    }
  }
  for (const r of CRAB_REFLECTANCE.slice(1)) assert.ok(r.length === 16 && r.every((v) => v >= 0 && v <= 1));
});

test("a_hidden_crab_is_neither_drawn_nor_picked", () => {
  const animals = { n: 1, id: [7], x: [5], y: [5], layer: [ROCK], species: [5], stage: [1], flags: [1],
    crab: new Map([[7, { doing: "shelter", hidden: true, soft: false, brood: false }]]) };
  const place = () => ({ px: 10, py: 10, depth: 0.5 });
  const sprite = crabSprite({ view: "side", headingRad: 0 });
  const drawn = (shown) => {
    const pixels = new Uint8ClampedArray(20 * 20 * 4);
    drawAnimals(pixels, 20, 4, animals, "rock", () => [9, 9, 9], null, null,
      () => ({ sprite, colours: CRAB_REFLECTANCE.map(() => [200, 100, 50]) }), place, null, shown);
    return pixels.some((v) => v > 0);
  };
  assert.deepEqual([drawn(false), drawn(true)], [false, true]);
  assert.deepEqual([animalAt(animals, place, 10, 10, () => sprite, false), animalAt(animals, place, 10, 10, () => sprite, true)], [-1, 0]);
  animals.crab.get(7).hidden = false;
  assert.ok(drawn(false) && animalAt(animals, place, 10, 10, () => sprite, false) === 0);
});
