// The current as arrows (arrows.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { arrowsOf, arrowLine, ARROW_FULL_M_S, LAYER_DEPTH } from "../client/js/arrows.js";

const HELLO = { slabs: 8, width: 12, height: 12, cell_mm: 6, flow_full_m_s: 1.0, cfg: { depth_m: 0.3 } };

// A parsed current (corals.js: parseCurrent) of HELLO's size, every byte from `byte(s, x, y)`.
function current(byte) {
  const { slabs, width: w, height: h } = HELLO;
  const v = new Int8Array(3 * slabs * w * h);
  for (let s = 0; s < slabs; s++) {
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const [a, b, c] = byte(s, x, y);
        const o = 3 * ((s * h + y) * w + x);
        v[o] = a;
        v[o + 1] = b;
        v[o + 2] = c;
      }
    }
  }
  return { slabs, w, h, v };
}

test("arrows_skip_solids_and_still_water", () => {
  // rock or sand (all zero) on the left half; the right half moves at 10 bytes = 0.079 m/s
  // to the right
  const c = current((s, x) => (x < 6 ? [0, 0, 0] : [10, 0, 0]));
  const arrows = arrowsOf(c, HELLO, { spacing: 3 });
  assert.ok(arrows.length > 0);
  assert.ok(arrows.every((a) => a.x >= 6), JSON.stringify(arrows[0]));
  // a speed below 0.002 m/s draws nothing: one byte is 1/127 m/s, so scale the full speed down
  const slow = arrowsOf(c, { ...HELLO, flow_full_m_s: 0.02 }, { spacing: 3 });
  assert.equal(slow.length, 0);
});

test("arrows_take_the_mean_of_their_layers_slabs", () => {
  // slab s carries vx = 10 s bytes
  const c = current((s) => [10 * s, 0, 0]);
  const rock = arrowsOf(c, HELLO, { spacing: 6, layers: ["rock"] });
  assert.ok(rock.length > 0);
  for (const a of rock) {
    assert.ok(Math.abs(a.vx - (10 * (3 + 4 + 5)) / 3 / 127) < 1e-9, String(a.vx));
    assert.equal(a.depth, LAYER_DEPTH.rock);
  }
  const back = arrowsOf(c, HELLO, { spacing: 6, layers: ["back"] });
  assert.ok(Math.abs(back[0].vx - (10 * (6 + 7)) / 2 / 127) < 1e-9);
  // slab 0 is still: the front layer's mean is that of 0, 10 and 20
  const front = arrowsOf(c, HELLO, { spacing: 6, layers: ["front"] });
  assert.ok(Math.abs(front[0].vx - 10 / 127) < 1e-9);
  // all three by default
  assert.equal(arrowsOf(c, HELLO, { spacing: 6 }).length, rock.length + back.length + front.length);
});

test("arrows_are_spaced", () => {
  const c = current(() => [20, 0, 0]);
  const arrows = arrowsOf(c, HELLO, { spacing: 4, layers: ["rock"] });
  // 12 cells by 4: three per row and column, at the middle of each block
  assert.equal(arrows.length, 9);
  assert.deepEqual([...new Set(arrows.map((a) => a.x))].sort((a, b) => a - b), [2.5, 6.5, 10.5]);
  // the default spacing is 6
  assert.equal(arrowsOf(c, HELLO, { layers: ["rock"] }).length, 4);
});

test("an_arrow_pointing_back_draws_shorter", () => {
  const scene = { width: 48, cellPx: 4, depthPx: 200 };
  const speed = ARROW_FULL_M_S / 2;
  const along = arrowLine({ x: 2, y: 6, depth: 0.15, vx: speed, vy: 0, vz: 0, speed }, scene, 6);
  const back = arrowLine({ x: 6, y: 6, depth: 0.15, vx: 0, vy: 0, vz: speed, speed }, scene, 6);
  const len = (l) => Math.hypot(l.to[0] - l.from[0], l.to[1] - l.from[1]);
  assert.ok(len(along) > 0);
  assert.ok(len(back) < len(along) / 4, `${len(back)} against ${len(along)}`);
  // and an arrow at full speed is twice as long as at half
  const full = arrowLine({ x: 2, y: 6, depth: 0.15, vx: 2 * speed, vy: 0, vz: 0, speed: 2 * speed }, scene, 6);
  assert.ok(Math.abs(len(full) - 2 * len(along)) < 1e-9);
  // the tail is the cell's place drawn at the arrow's depth
  assert.ok(Math.abs(along.from[0] - (24 + (2 * 4 - 24) * (1 - 0.14 * 0.15))) < 1e-9);
});
