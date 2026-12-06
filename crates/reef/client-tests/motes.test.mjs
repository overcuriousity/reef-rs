// Motes: their number from the water's particles, and how they drift (motes.js, and as drawn
// by coralscene.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { Motes, moteCount } from "../client/js/motes.js";
import { CoralScene } from "../client/js/coralscene.js";
import { Corals } from "../client/js/corals.js";
import { Scene } from "../client/js/scene.js";
import { SPRITES } from "../client/js/sprites.js";
import { MOTES_MOST } from "../client/js/palette.js";

const B = 16;
const ROCK = 1;

// all water, `w` x `h` cells
const water = (w, h) => new Uint8Array(w * h);
// a flow picture of one vector everywhere
function flowOf(w, h, vx, vy) {
  const f = new Int8Array(2 * w * h);
  for (let i = 0; i < w * h; i++) {
    f[2 * i] = vx;
    f[2 * i + 1] = vy;
  }
  return f;
}
// motes of one kind, put at the given places
function motesAt(places, kind = "snow") {
  const m = new Motes();
  if (kind === "snow") m.setReadings(0.001 * places.length, 0);
  else m.setReadings(0, 0.001 * places.length);
  m.step(0, null, water(40, 4), 40, 4);
  const list = m[kind];
  places.forEach(([x, y], i) => {
    list[i].x = x;
    list[i].y = y;
  });
  return m;
}

test("clear_water_has_no_motes", () => {
  assert.equal(moteCount(0), 0);
  assert.equal(moteCount(0.0002), 0); // under one mote: none, no floor
  assert.equal(moteCount(null), 0);
  assert.equal(moteCount(undefined), 0);
  assert.equal(moteCount(NaN), 0);
  assert.equal(moteCount(-1), 0);
  const m = new Motes();
  m.setReadings(0, 0);
  m.step(100, null, water(10, 10), 10, 10);
  assert.equal(m.count, 0);
  m.setReadings(null, undefined);
  m.step(100, null, water(10, 10), 10, 10);
  assert.equal(m.count, 0);
});

test("more_particles_more_motes_up_to_the_cap", () => {
  assert.equal(moteCount(0.01), 40);
  assert.equal(moteCount(0.02), 80);
  assert.equal(moteCount(0.01, 2), 80);
  assert.equal(moteCount(1000), MOTES_MOST);
  const m = new Motes();
  const kinds = water(20, 20);
  m.setReadings(0.01, 0.005);
  m.step(0, null, kinds, 20, 20);
  assert.equal(m.snow.length, 40);
  assert.equal(m.cell.length, 20);
  m.setReadings(0.02, 0.005);
  m.step(0, null, kinds, 20, 20);
  assert.equal(m.snow.length, 80);
  const keep = m.snow.slice(0, 40);
  m.setReadings(0.01, 1);
  m.step(0, null, kinds, 20, 20);
  assert.deepEqual(m.snow, keep); // the newest went
  assert.equal(m.cell.length, MOTES_MOST);
  m.setReadings(0, 0);
  m.step(0, null, kinds, 20, 20);
  assert.equal(m.count, 0);
});

test("a_mote_in_still_water_does_not_move", () => {
  const kinds = water(40, 4);
  const m = motesAt([[50, 6]]);
  m.step(1000, flowOf(40, 4, 0, 0), kinds, 40, 4);
  assert.deepEqual([m.snow[0].x, m.snow[0].y], [50, 6]);
  m.step(1000, null, kinds, 40, 4);
  assert.deepEqual([m.snow[0].x, m.snow[0].y], [50, 6]);
});

test("a_mote_drifts_with_the_current", () => {
  const kinds = water(40, 4);
  const m = motesAt([[50, 6]]);
  m.step(1000, flowOf(40, 4, 13, 0), kinds, 40, 4);
  assert.ok(Math.abs(m.snow[0].x - 50 - 68.2) <= 2, `${m.snow[0].x}`);
  assert.ok(Math.abs(m.snow[0].y - 6) < 1e-9);
  // down, and left
  const d = motesAt([[100, 2]], "cell");
  d.step(500, flowOf(40, 4, -13, 0), kinds, 40, 4);
  assert.ok(Math.abs(d.cell[0].x - (100 - 34.1)) <= 2, `${d.cell[0].x}`);
  // full speed for a second in a wide tank: about 667 px
  const wide = water(400, 4);
  const f = motesAt([[50, 6]]);
  f.step(0, null, wide, 400, 4);
  f.snow[0].x = 50;
  f.snow[0].y = 6;
  f.step(1000, flowOf(400, 4, 127, 0), wide, 400, 4);
  assert.ok(Math.abs(f.snow[0].x - 717) <= 2, `${f.snow[0].x}`);
  // where a flow byte of 127 stands for 0.5 m/s, the same bytes carry it half as far
  const half = motesAt([[50, 6]]);
  half.step(1000, flowOf(40, 4, 13, 0), kinds, 40, 4, 4, 0.5);
  assert.ok(Math.abs(half.snow[0].x - 50 - 34.1) <= 2, `${half.snow[0].x}`);
  // in a tank too narrow for it, the mote is put at a new place in the water
  const narrow = water(40, 4);
  const g = motesAt([[50, 6]]);
  g.step(1000, flowOf(40, 4, 127, 0), narrow, 40, 4);
  assert.ok(g.snow[0].x >= 0 && g.snow[0].x < 160 && g.snow[0].y >= 0 && g.snow[0].y < 16);
});

test("a_mote_never_rests_in_rock", () => {
  const w = 20;
  const h = 6;
  const kinds = water(w, h);
  for (let y = 0; y < h; y++) kinds[y * w + 10] = ROCK; // a wall
  kinds[2 * w + 3] = ROCK;
  const m = new Motes();
  m.setReadings(0.05, 0.05);
  m.step(0, null, kinds, w, h);
  const flow = flowOf(w, h, 127, 20);
  for (let n = 0; n < 30; n++) {
    m.step(300, flow, kinds, w, h);
    for (const list of [m.snow, m.cell]) {
      for (const mote of list) {
        const c = Math.floor(mote.y / 4) * w + Math.floor(mote.x / 4);
        assert.ok(mote.x >= 0 && mote.y >= 0 && mote.x < 4 * w && mote.y < 4 * h);
        assert.equal(kinds[c], 0, `mote at ${mote.x}, ${mote.y}`);
      }
    }
  }
  // the same from the start: the generator is seeded
  const again = new Motes();
  again.setReadings(0.05, 0.05);
  again.step(0, null, kinds, w, h);
  const first = new Motes();
  first.setReadings(0.05, 0.05);
  first.step(0, null, kinds, w, h);
  assert.deepEqual(again.snow, first.snow);
  // a tank of rock holds none
  const solid = new Uint8Array(w * h).fill(ROCK);
  const none = new Motes();
  none.setReadings(0.05, 0.05);
  none.step(0, null, solid, w, h);
  assert.equal(none.count, 0);
});

// ---- as drawn

const BAND_NM = Array.from({ length: B }, (_, b) => 390 + 20 * b);
function hello() {
  return {
    protocol: 4,
    cell_mm: 6,
    cfg: { length_cells: 8, depth_m: 0.3, seed: 7 },
    width: 8,
    height: 8,
    band_centres_nm: BAND_NM,
    band_full_umol: new Array(B).fill(100),
    scatter: 0.3,
    scatter_reach: 3,
    species: [],
  };
}
// the mote sprites: one lit pixel each (2 x 1, the second transparent)
function moteMaterials() {
  const m = {};
  for (const name of [...SPRITES.motes.snow, ...SPRITES.motes.cell]) {
    m[name] = { width: 2, height: 1, refl: new Float32Array(2 * B).fill(0.9), alpha: Uint8Array.from([255, 0]) };
  }
  return m;
}
function drawn(light, readings, flow = null) {
  const h = hello();
  const scene = new Scene(h, { grain: 0, rockTexture: 0 });
  const lightPic = new Uint8Array(8 * 8 * B).fill(light);
  scene.update(lightPic, new Uint8Array(0));
  const tank = { hello: h, frame: { step: 1, colonies: [], readings }, light: lightPic, frontKinds: null, shapes: null, coralState: null };
  const corals = new Corals();
  corals.setFlow(flow);
  const cs = new CoralScene(scene, h, moteMaterials(), { grain: 0, rockTexture: 0 });
  cs.draw(tank, corals, 0);
  return { scene, tank, corals, cs };
}

test("motes_in_the_dark_are_black", () => {
  const dark = drawn(0, { pom_c: 0.01, drift_c: 0 });
  assert.equal(dark.cs.motes.snow.length, 40);
  assert.equal(dark.cs.moving, true);
  let black = 0;
  for (const m of dark.cs.motes.snow) {
    const at = (Math.floor(m.y) * 32 + Math.floor(m.x)) * 4;
    assert.deepEqual([...dark.cs.pixels.subarray(at, at + 3)], [0, 0, 0]);
    black++;
  }
  assert.equal(black, 40);
  // in the light a mote is brighter than the back pane
  const lit = drawn(200, { pom_c: 0.01, drift_c: 0 });
  const m = lit.cs.motes.snow[0];
  const at = (Math.floor(m.y) * 32 + Math.floor(m.x)) * 4;
  const mote = lit.cs.pixels[at] + lit.cs.pixels[at + 1] + lit.cs.pixels[at + 2];
  const pane = lit.scene.pixels[at] + lit.scene.pixels[at + 1] + lit.scene.pixels[at + 2];
  assert.ok(mote > pane, `${mote} against ${pane}`);
  // a frame without readings has no motes, and the scene stands still
  const clear = drawn(200, null);
  assert.equal(clear.cs.moving, false);
  assert.deepEqual(clear.cs.pixels, clear.scene.pixels);
});

test("the_scene_steps_motes_by_the_real_time_and_reset_drops_them", () => {
  // byte 2: 10.5 px/s
  const { tank, corals, cs } = drawn(200, { pom_c: 0.002, drift_c: 0 }, flowOf(8, 8, 2, 0));
  const m = cs.motes.snow[0];
  m.x = 2;
  m.y = 2;
  cs.draw(tank, corals, 500);
  assert.ok(Math.abs(m.x - 2 - 5.25) <= 0.1, `${m.x}`);
  cs.draw(tank, corals, 1_000_000); // a hidden tab: one second at most
  assert.ok(Math.abs(m.x - 2 - 5.25 - 10.5) <= 0.1, `${m.x}`);
  corals.reset();
  cs.draw(tank, corals, 1_000_100);
  assert.notEqual(cs.motes.snow[0], m);
  assert.equal(cs.motes.snow.length, 8);
});
