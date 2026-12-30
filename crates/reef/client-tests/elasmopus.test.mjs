// The amphipod's pixel art: elasmopus.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { ELASMOPUS_REFLECTANCE, EYE, elasmopusSprite } from "../client/js/elasmopus.js";

const at = (s, x, y) => s.px[y * s.w + x];

test("a small crustacean about eight millimetres long, seen from the side", () => {
  const s = elasmopusSprite(0);
  // 6 to 8 art pixels of 1.5 mm with its antennae: a body of about 8 mm
  assert.ok(s.w >= 6 && s.w <= 8, `${s.w}`);
  assert.ok(s.h >= 2 && s.h <= 3, `${s.h} high`);
  assert.equal(s.px.length, s.w * s.h);
  assert.ok(s.ax >= 0 && s.ax < s.w && s.ay >= 0 && s.ay < s.h);
  assert.notEqual(at(s, s.ax, s.ay), 0, "the anchor is on its body");
});

test("heading left is the same animal mirrored, not upside down", () => {
  const r = elasmopusSprite(0), l = elasmopusSprite(Math.PI);
  assert.deepEqual([l.w, l.h], [r.w, r.h]);
  for (let y = 0; y < r.h; y++) for (let x = 0; x < r.w; x++) assert.equal(at(l, r.w - 1 - x, y), at(r, x, y));
  assert.equal(l.ax, r.w - 1 - r.ax);
  // its eye is at the front: in the right half going right, the left half going left
  const eyeX = (s) => [...s.px].findIndex((p) => p === EYE) % s.w;
  assert.ok(eyeX(r) >= r.w / 2 && eyeX(l) < l.w / 2);
  // steeply up or down it stays the right way up, facing the side it leans to
  assert.deepEqual(elasmopusSprite(-Math.PI / 2 + 0.1), r);
  assert.deepEqual(elasmopusSprite(Math.PI / 2 + 0.1), l);
  assert.deepEqual(elasmopusSprite(Number.NaN), r);
});

test("on a wall it clings with its legs to it, its head the way it goes", () => {
  const eyeY = (s) => Math.floor([...s.px].findIndex((p) => p === EYE) / s.w);
  for (const foot of [[-1, 0], [1, 0]]) {
    const up = elasmopusSprite(-Math.PI / 2, foot), down = elasmopusSprite(Math.PI / 2, foot);
    assert.ok(up.h > up.w, "along the wall");
    assert.ok(eyeY(up) < up.h / 2 && eyeY(down) > down.h / 2);
  }
});

test("every pixel is clear or a colour of the palette", () => {
  for (const h of [0, Math.PI]) for (const p of elasmopusSprite(h).px) assert.ok(p === 0 || ELASMOPUS_REFLECTANCE[p], `${p}`);
  for (const r of ELASMOPUS_REFLECTANCE.slice(1)) {
    assert.equal(r.length, 16);
    assert.ok(r.every((v) => v >= 0 && v <= 1));
  }
  const eye = ELASMOPUS_REFLECTANCE[EYE];
  assert.ok(eye[15] > eye[0], "a red-brown eye");
});
