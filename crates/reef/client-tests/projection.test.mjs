// The tank's depth: projection.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { BACK_SCALE, EYE_Y, DEPTH, scaleAt, project, unproject, layerSize } from "../client/js/projection.js";

// the reference tank: 216 cells of 6 mm, 4 art pixels each; 360 art pixels high
const TANK_W = 864;
const TANK_H = 360;

const near = (a, b, tol, what) => assert.ok(Math.abs(a - b) <= tol, `${what}: ${a} is not ${b}`);

test("the_constants_are_the_specs", () => {
  assert.equal(BACK_SCALE, 0.86);
  assert.equal(EYE_Y, 120);
  assert.deepEqual({ ...DEPTH }, { front: 0.15, rock: 0.55, back: 1 });
  assert.ok(Object.isFrozen(DEPTH));
  assert.equal(scaleAt(0), 1);
  near(scaleAt(1), 0.86, 1e-12, "back");
  near(scaleAt(0.5), 0.93, 1e-12, "half way");
});

test("project_and_unproject_are_inverse", () => {
  for (const d of [0, 0.15, 0.55, 1]) {
    for (const [x, y] of [[0, 0], [TANK_W, TANK_H], [123.4, 56.7], [432, 120], [-10, 400], [863.99, 0.01]]) {
      const [px, py] = project(TANK_W, x, y, d);
      const [bx, by] = unproject(TANK_W, px, py, d);
      near(bx, x, 1e-9, `x at d ${d}`);
      near(by, y, 1e-9, `y at d ${d}`);
      // and the other way round
      const [ux, uy] = unproject(TANK_W, x, y, d);
      const [fx, fy] = project(TANK_W, ux, uy, d);
      near(fx, x, 1e-9, `px at d ${d}`);
      near(fy, y, 1e-9, `py at d ${d}`);
    }
  }
});

test("the_front_glass_is_the_frame", () => {
  for (const [x, y] of [[0, 0], [TANK_W, TANK_H], [17, 300], [500.5, 2.25]]) {
    assert.deepEqual(project(TANK_W, x, y, 0), [x, y]);
    assert.deepEqual(unproject(TANK_W, x, y, 0), [x, y]);
  }
});

test("the_back_wall_is_0_86_of_the_frame_about_the_eye", () => {
  const [l, t] = project(TANK_W, 0, 0, 1);
  const [r, b] = project(TANK_W, TANK_W, TANK_H, 1);
  // the top left corner: 432 − 432 × 0.86 across, 120 − 120 × 0.86 down
  near(l, 60.48, 1e-9, "left");
  near(t, 16.8, 1e-9, "top");
  // the bottom right corner: 432 + 432 × 0.86, 120 + 240 × 0.86
  near(r, 803.52, 1e-9, "right");
  near(b, 326.4, 1e-9, "bottom");
  near((r - l) / TANK_W, 0.86, 1e-12, "width");
  near((b - t) / TANK_H, 0.86, 1e-12, "height");
  // the eye's point stays where it is at every depth: the middle across, a third down
  for (const d of [0, 0.15, 0.55, 1]) assert.deepEqual(project(TANK_W, TANK_W / 2, EYE_Y, d), [TANK_W / 2, EYE_Y]);
  // the rock layer lies between the frame and the back wall
  const [rl, rt] = project(TANK_W, 0, 0, DEPTH.rock);
  assert.ok(rl > 0 && rl < l && rt > 0 && rt < t);
});

test("a_layer_is_whole_pixels_and_lies_where_its_corners_are_projected", () => {
  assert.deepEqual(layerSize(TANK_W, TANK_H, 0), { w: TANK_W, h: TANK_H, left: 0, top: 0 });
  // 864 × 0.86 = 743.04, 360 × 0.86 = 309.6; corners at 60.48 and 16.8
  assert.deepEqual(layerSize(TANK_W, TANK_H, 1), { w: 743, h: 310, left: 60, top: 17 });
  for (const d of [0.15, 0.55]) {
    const s = layerSize(TANK_W, TANK_H, d);
    for (const v of Object.values(s)) assert.ok(Number.isInteger(v), JSON.stringify(s));
    const [l, t] = project(TANK_W, 0, 0, d);
    const [r, b] = project(TANK_W, TANK_W, TANK_H, d);
    assert.ok(Math.abs(s.left - l) <= 0.5 && Math.abs(s.top - t) <= 0.5, JSON.stringify(s));
    assert.ok(Math.abs(s.left + s.w - r) <= 1 && Math.abs(s.top + s.h - b) <= 1, JSON.stringify(s));
  }
});
