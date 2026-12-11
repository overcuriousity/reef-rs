// The bristle worm's pixel art: capitella.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { CAPITELLA_REFLECTANCE, capitellaSprite } from "../client/js/capitella.js";

const lit = (s) => [...s.px].filter((p) => p !== 0).length;

test("a thin worm about two centimetres long, along its heading", () => {
  const along = capitellaSprite(0);
  // 12 to 14 art pixels of 1.5 mm: an adult of 18 to 21 mm (15 to 40 mm, the sources file)
  assert.ok(along.w >= 12 && along.w <= 14, `${along.w}`);
  assert.ok(along.h <= 3, `a gentle curve, ${along.h} high`);
  assert.ok(lit(along) <= along.w + 2, "one pixel thick");
  const down = capitellaSprite(Math.PI / 2);
  assert.ok(down.h >= 12 && down.w <= 3, `${down.w} × ${down.h}`);
});

test("its head shows which way it crawls", () => {
  const r = capitellaSprite(0), l = capitellaSprite(Math.PI);
  assert.notDeepEqual(r.px, l.px);
  // the head is at the front: the right end going right
  const row = (s, x) => [...Array(s.h).keys()].map((y) => s.px[y * s.w + x]).find((p) => p !== 0);
  assert.equal(row(r, r.w - 1), 3);
  assert.equal(row(l, 0), 3);
});

test("16 steps: a turn by a full circle is the same picture", () => {
  assert.deepEqual(capitellaSprite(2 * Math.PI + 0.01), capitellaSprite(0));
  assert.deepEqual(capitellaSprite(Number.NaN), capitellaSprite(0));
});

test("every pixel is clear or a colour of the palette, and the anchor is on the worm", () => {
  for (let k = 0; k < 16; k++) {
    const s = capitellaSprite((k * Math.PI) / 8);
    for (const p of s.px) assert.ok(p === 0 || CAPITELLA_REFLECTANCE[p], `${p}`);
    assert.ok(s.ax >= 0 && s.ax < s.w && s.ay >= 0 && s.ay < s.h);
    assert.notEqual(s.px[s.ay * s.w + s.ax], 0, `step ${k}`);
  }
  for (const r of CAPITELLA_REFLECTANCE.slice(1)) {
    assert.equal(r.length, 16);
    assert.ok(r[15] > r[0], "redder than blue");
  }
});
