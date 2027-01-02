// The nudibranch's pixel art and its egg spirals: berghia.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { BERGHIA_REFLECTANCE, BROWN, BROWN_STEPS, EYE, WHITE, berghiaSprite, spiralSprite } from "../client/js/berghia.js";

test("a slug is as long as it is, its tentacles further, for every length it can have", () => {
  for (const [lengthMm, body] of [[12, 8], [20, 13]]) assert.equal(berghiaSprite({ lengthMm }).w, body + 2);
  for (let lengthMm = 0; lengthMm < 40; lengthMm++) for (const view of ["side", "above"]) {
    const s = berghiaSprite({ lengthMm, view });
    assert.equal(s.px.length, s.w * s.h);
    assert.ok([...s.px].every((p) => p < BERGHIA_REFLECTANCE.length));
    assert.notEqual(s.px[s.ay * s.w + s.ax], 0, "the anchor is on its body");
  }
  assert.deepEqual(berghiaSprite({ lengthMm: Number.NaN, brown: Number.NaN, headingRad: Number.NaN }), berghiaSprite());
});

test("its brown fades while it has not eaten", () => {
  const tints = [0, 0.3, 0.6, 1].map((brown) => Math.max(...[...berghiaSprite({ brown }).px].filter((p) => p >= BROWN && p < BROWN + BROWN_STEPS)));
  assert.deepEqual(tints, [BROWN, BROWN + 1, BROWN + 2, BROWN + 3]);
  const red = (k) => BERGHIA_REFLECTANCE[k][15] / BERGHIA_REFLECTANCE[k][0];
  assert.ok(red(BROWN + 3) > 2 * red(BROWN));
});

test("it faces the way it goes and holds on with its foot", () => {
  const eye = (s) => [...s.px].indexOf(EYE);
  const r = berghiaSprite(), l = berghiaSprite({ headingRad: Math.PI });
  assert.ok(eye(r) % r.w > r.w / 2 && eye(l) % l.w < l.w / 2);
  assert.equal(r.ay, r.h - 1);
  const over = berghiaSprite({ foot: [0, -1] });
  assert.equal(over.ay, 0, "under a ledge it hangs");
  const up = berghiaSprite({ view: "above", headingRad: -Math.PI / 2 });
  assert.ok(up.h > up.w && up.ay >= up.h / 2, "on the face its head points up");
});

test("a spiral is white and larger with more eggs", () => {
  const w = [1, 4, 8].map((acrossMm) => spiralSprite({ acrossMm, view: "above" }).w);
  assert.deepEqual(w, [2, 3, 5]);
  const s = spiralSprite({});
  assert.ok(s.px.includes(WHITE) && s.h < s.w && s.ay === s.h - 1);
});
