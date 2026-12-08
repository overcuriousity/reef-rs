// The light rays (shafts.js): thin streaks from the lamp, fanned both ways, flickering with the
// ripples of the surface.
import { test } from "node:test";
import assert from "node:assert/strict";

import { RAY_SPACING_PX, RAY_LEAN_MOST, SHAFT_STEP_PX, shaftBands, shaftField } from "../client/js/shafts.js";

// a tank 800 art pixels long (120 cm) and 360 high
const W = 800, H = 360;
const sw = Math.ceil(W / SHAFT_STEP_PX), sh = Math.ceil(H / SHAFT_STEP_PX);
const field = (t, seed = 3) => {
  const out = new Float32Array(sw * sh);
  shaftField(out, sw, sh, H, shaftBands(seed, W), t, seed);
  return out;
};

test("there_are_many_thin_rays_leaning_both_ways", () => {
  const rays = shaftBands(3, W);
  assert.ok(Math.abs(rays.length - W / RAY_SPACING_PX) <= 2, `${rays.length} rays`);
  assert.ok(rays.every((r) => r.width <= 4), "a ray wider than 4 art pixels");
  assert.ok(rays.every((r) => Math.abs(r.lean) <= RAY_LEAN_MOST), "a ray leaning beyond the most");
  assert.ok(rays.some((r) => r.lean < -0.05) && rays.some((r) => r.lean > 0.05), "the rays all lean one way");
});

test("the_rays_fade_with_depth_and_stay_within_full", () => {
  const f = field(10);
  assert.ok(f.every((v) => v >= 0 && v <= 1));
  const rowMean = (sy) => f.slice(sy * sw, (sy + 1) * sw).reduce((s, v) => s + v, 0) / sw;
  const top = rowMean(2), deep = rowMean(sh - 3);
  assert.ok(top > 0 && deep < 0.5 * top, `top ${top}, deep ${deep}`);
});

test("the_rays_flicker_within_seconds", () => {
  // with the ripples of the surface, a ray's light comes and goes in a second or two: the
  // light near the top changes much within 1.5 s (the old bands changed little)
  const a = field(20), b = field(21.5);
  const row = 3;
  let changed = 0, total = 0;
  for (let sx = 0; sx < sw; sx++) {
    const i = row * sw + sx;
    changed += Math.abs(a[i] - b[i]);
    total += Math.max(a[i], b[i]);
  }
  assert.ok(total > 0 && changed / total > 0.3, `${(changed / total).toFixed(2)} of the light changed`);
});
