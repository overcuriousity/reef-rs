// The trochus's pixel art: trochus.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { TROCHUS_REFLECTANCE, trochusSprite } from "../client/js/trochus.js";

// The sprite mirrored left to right.
function mirror(s) {
  const px = new Uint8Array(s.w * s.h);
  for (let y = 0; y < s.h; y++) for (let x = 0; x < s.w; x++) px[y * s.w + x] = s.px[y * s.w + (s.w - 1 - x)];
  return { ...s, px, ax: s.w - 1 - s.ax };
}

test("the side view faces where the snail crawls", () => {
  const r = trochusSprite("side", 0), l = trochusSprite("side", Math.PI);
  assert.deepEqual(mirror(r), l);
  assert.ok(r.w >= 15 && r.w <= 19, `${r.w}`);
  assert.ok(r.h < r.w, "a cone broader than high");
  assert.notDeepEqual(r.px, l.px, "not symmetric: the head shows which way it goes");
});

test("the foot view turns with the heading", () => {
  const a = trochusSprite("foot", 0), b = trochusSprite("foot", Math.PI / 2);
  assert.notDeepEqual(a.px, b.px);
  assert.equal(a.w, a.h);
  // 16 steps: a turn by a full circle is the same picture
  assert.deepEqual(trochusSprite("foot", 2 * Math.PI + 0.01).px, trochusSprite("foot", 0).px);
});

test("every pixel is clear or a colour of the palette", () => {
  for (const view of ["side", "foot"]) {
    for (let k = 0; k < 16; k++) {
      const s = trochusSprite(view, (k * Math.PI) / 8);
      assert.equal(s.px.length, s.w * s.h);
      assert.ok(s.px.every((p) => p < TROCHUS_REFLECTANCE.length), view);
      assert.ok(s.px.some((p) => p > 0));
      assert.ok(s.ax >= 0 && s.ax < s.w && s.ay >= 0 && s.ay < s.h);
    }
  }
  assert.equal(TROCHUS_REFLECTANCE[0], null, "0 is clear");
  assert.ok(TROCHUS_REFLECTANCE.slice(1).every((r) => r.length === 16 && r.every((v) => v > 0 && v < 1)));
});

test("a_snail_turns_its_foot_to_what_it_stands_on", () => {
  // the foot row: the side view's lowest row, with the foot pixels
  const down = trochusSprite("side", 0, [0, 1]);
  assert.deepEqual(down, trochusSprite("side", 0), "standing on what is below: as before");
  const left = trochusSprite("side", -Math.PI / 2, [-1, 0]);
  assert.equal(left.w, down.h, "turned a quarter");
  assert.equal(left.h, down.w);
  // the anchor (the foot's middle) lies on the side toward the wall
  assert.equal(left.ax, 0);
  const right = trochusSprite("side", -Math.PI / 2, [1, 0]);
  assert.equal(right.ax, right.w - 1);
  const up = trochusSprite("side", 0, [0, -1]);
  assert.equal(up.ay, 0, "hanging under an overhang, upside down");
  // climbing up the left wall or down it: the head goes first
  assert.notDeepEqual(trochusSprite("side", -Math.PI / 2, [-1, 0]).px, trochusSprite("side", Math.PI / 2, [-1, 0]).px);
});

test("on_the_rocks_face_the_shell_is_seen_and_turns_with_the_heading", () => {
  const a = trochusSprite("shell", 0), b = trochusSprite("shell", Math.PI / 2);
  assert.equal(a.w, a.h);
  assert.notDeepEqual(a.px, b.px);
  assert.ok(!a.px.includes(4), "no foot shows from the shell's side");
  assert.ok(a.px.every((p) => p < TROCHUS_REFLECTANCE.length));
});
