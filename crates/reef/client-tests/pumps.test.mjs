// The stream turbines drawn as pixel art (pumps.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import {
  PUMP_W, PUMP_H, PHASES, PAD, CAGE, BLADE, PUMP_REFLECTANCE, turbineSprite, phaseAt, turbinePlace, TURNS_PER_S_AT_30,
} from "../client/js/pumps.js";

const at = (s, x, y) => s.px[y * s.w + x];

test("a_turbine_is_a_pad_a_housing_and_a_cage_round_a_propeller", () => {
  const s = turbineSprite(0, true);
  assert.equal(PUMP_W, 26);
  assert.equal(PUMP_H, 14);
  assert.equal(s.w, PUMP_W);
  assert.equal(s.h, PUMP_H);
  assert.equal(s.px.length, PUMP_W * PUMP_H);
  // the anchor is the pad's outer face, on the glass
  assert.equal(s.ax, 0);
  assert.equal(at(s, 0, s.ay), PAD);
  // the cage's outlet ring at the far end, and a propeller inside
  assert.equal(at(s, PUMP_W - 1, s.ay), CAGE);
  assert.ok(s.px.includes(BLADE));
  // every index has a colour
  for (const p of s.px) assert.ok(p === 0 || PUMP_REFLECTANCE[p], `index ${p}`);
});

test("a_turbine_blowing_left_is_the_mirror_hung_on_the_right_pane", () => {
  const r = turbineSprite(3, true), l = turbineSprite(3, false);
  assert.equal(l.ax, PUMP_W - 1);
  for (let y = 0; y < PUMP_H; y++) for (let x = 0; x < PUMP_W; x++) assert.equal(at(l, x, y), at(r, PUMP_W - 1 - x, y));
});

test("the_propeller_turns_with_the_flow_and_stands_when_off", () => {
  const frames = new Set(Array.from({ length: PHASES }, (_, p) => turbineSprite(p, true).px.join("")));
  assert.ok(frames.size >= PHASES / 3, `${frames.size} different frames`);
  assert.equal(phaseAt(1.234, 0), 0);
  assert.equal(phaseAt(1.234, -5), 0);
  // half a turn at 30 volumes an hour is a quarter at 15
  const half = 0.5 / TURNS_PER_S_AT_30;
  assert.equal(phaseAt(half, 30), PHASES / 2);
  assert.equal(phaseAt(half, 15), PHASES / 4);
  assert.ok(phaseAt(1e6 + 0.1, 30) >= 0 && phaseAt(1e6 + 0.1, 30) < PHASES);
});

test("a_turbine_hangs_on_the_pane_behind_its_outlet", () => {
  const left = turbinePlace({ x: 1, y: 20, depth: 0.55, dir: [1, 0, 0] }, 200, 4);
  assert.deepEqual(left, { x: 0, y: 82, d: 0.55, right: true });
  const right = turbinePlace({ x: 198, y: 70, depth: 0.15, dir: [-1, 0, 0] }, 200, 4);
  assert.deepEqual(right, { x: 799, y: 282, d: 0.15, right: false });
});
