// Motes: their number from the water's particles, how they drift through the depth of the
// tank with its current, and how they are drawn (motes.js, and as drawn by coralscene.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { Motes, moteCount, larvaMoteCount, STUCK_S } from "../client/js/motes.js";
import { CoralScene } from "../client/js/coralscene.js";
import { Corals } from "../client/js/corals.js";
import { Scene } from "../client/js/scene.js";
import { project } from "../client/js/projection.js";
import { SPRITES } from "../client/js/sprites.js";
import { MOTES_MOST, LARVA_MOTES_MOST, REFLECTANCE } from "../client/js/palette.js";

const B = 16;
const ROCK = 1;
const SHARE = [0.1, 0.1, 0.1, 1 / 6, 1 / 6, 1 / 6, 0.1, 0.1];
// the depth at which each slab ends
const ENDS = SHARE.map((_, s) => SHARE.slice(0, s + 1).reduce((a, b) => a + b, 0));
const slabOf = (depth) => ENDS.findIndex((e) => depth < e);
const inRockBand = (depth) => depth >= ENDS[2] && depth < ENDS[5];

// a tank of `w` x `h` cells of 6 mm, 0.3 m deep, where a current byte of 127 is 1 m/s
function tankOf(w, h, { current = null, kinds = null, frontKinds = null, shapes = null } = {}) {
  const hello = { width: w, height: h, cell_mm: 6, cfg: { depth_m: 0.3 }, flow_full_m_s: 1, slabs: 8, slab_share: SHARE };
  return { hello, current, kinds, frontKinds, shapes };
}
// a current picture whose cell (x, y) of slab s holds `fn(x, y, s)` = [vx, vy, vz] (bytes)
function currentOf(w, h, fn) {
  const v = new Int8Array(3 * 8 * w * h);
  for (let s = 0; s < 8; s++) {
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) v.set(fn(x, y, s), 3 * ((s * h + y) * w + x));
    }
  }
  return { slabs: 8, w, h, v };
}
// motes of one kind in `tank`, put at the given places [x, y, depth]
function motesAt(tank, places, kind = "snow") {
  const m = new Motes();
  const conc = (places.length + 0.5) / 4000;
  m.setReadings(kind === "snow" ? conc : 0, kind === "cell" ? conc : 0);
  m.setWater(tank);
  m.step(0);
  const list = m[kind];
  assert.equal(list.length, places.length);
  places.forEach(([x, y, depth], i) => Object.assign(list[i], { x, y, depth }));
  return m;
}
// whether `m` stands in a solid cell of `tank` (the rule the module docs give)
function inSolid(tank, m) {
  const { width: w } = tank.hello;
  const s = slabOf(m.depth);
  const c = Math.floor(m.y) * w + Math.floor(m.x);
  if (s >= 3 && s < 6) return tank.kinds[c] !== 0 || (tank.filled && tank.filled[c]);
  if (s < 3) return tank.frontKinds !== null && tank.frontKinds[c] !== 0;
  return false;
}

test("larva_motes_follow_the_reading_and_stop_at_200", () => {
  // one female's fertilised spawning, about 75,000 larvae in 0.2 m3, shows 75
  assert.equal(larvaMoteCount(75000 / 0.2), 75);
  assert.equal(larvaMoteCount(1e12), LARVA_MOTES_MOST);
  assert.equal(LARVA_MOTES_MOST, 200);
  for (const none of [0, null, undefined, NaN, -5]) assert.equal(larvaMoteCount(none), 0);
  // pale cream, flat
  assert.equal(REFLECTANCE.larva.length, 16);
  assert.ok(REFLECTANCE.larva.every((r) => r === 0.75));
  const m = new Motes();
  m.setWater(tankOf(10, 10));
  m.setReadings(0, 0, 75000 / 0.2);
  m.step(100);
  assert.equal(m.larva.length, 75);
  assert.equal(m.count, 75);
  m.setReadings(0, 0);
  m.step(100);
  assert.equal(m.count, 0, "none without the reading");
});

test("clear_water_has_no_motes", () => {
  assert.equal(moteCount(0), 0);
  assert.equal(moteCount(0.0002), 0); // under one mote: none, no floor
  assert.equal(moteCount(null), 0);
  assert.equal(moteCount(undefined), 0);
  assert.equal(moteCount(NaN), 0);
  assert.equal(moteCount(-1), 0);
  const m = new Motes();
  m.setWater(tankOf(10, 10));
  m.setReadings(0, 0);
  m.step(100);
  assert.equal(m.count, 0);
  m.setReadings(null, undefined);
  m.step(100);
  assert.equal(m.count, 0);
  // without a tank there is no water
  const none = new Motes();
  none.setReadings(0.05, 0.05);
  none.step(100);
  assert.equal(none.count, 0);
});

test("more_particles_more_motes_up_to_the_cap", () => {
  assert.equal(moteCount(0.01), 40);
  assert.equal(moteCount(0.02), 80);
  assert.equal(moteCount(0.01, 2), 80);
  assert.equal(moteCount(1000), MOTES_MOST);
  const m = new Motes();
  m.setWater(tankOf(20, 20));
  m.setReadings(0.01, 0.005);
  m.step(0);
  assert.equal(m.snow.length, 40);
  assert.equal(m.cell.length, 20);
  m.setReadings(0.02, 0.005);
  m.step(0);
  assert.equal(m.snow.length, 80);
  const keep = m.snow.slice(0, 40);
  m.setReadings(0.01, 1);
  m.step(0);
  assert.deepEqual(m.snow, keep); // the newest went
  assert.equal(m.cell.length, MOTES_MOST);
  m.setReadings(0, 0);
  m.step(0);
  assert.equal(m.count, 0);
});

test("still_water_still_motes", () => {
  const places = [
    [5.5, 3.25, 0.1],
    [12.2, 7.9, 0.55],
    [1.5, 1.5, 0.95],
  ];
  for (const current of [null, currentOf(20, 10, () => [0, 0, 0])]) {
    const m = motesAt(tankOf(20, 10, { current }), places);
    // longer than a mote waits when it cannot move: still water is no reason to set it anew
    for (let i = 0; i < STUCK_S + 5; i++) m.step(1000);
    assert.deepEqual(
      m.snow.map((s) => [s.x, s.y, s.depth]),
      places,
    );
  }
});

test("a_mote_drifts_with_the_current_in_all_three_directions", () => {
  // 13 bytes along and 13 toward the back: 0.1024 m/s, 17.06 cells/s, 0.341 of the depth/s
  const current = currentOf(80, 10, () => [13, 0, 13]);
  const m = motesAt(tankOf(80, 10, { current }), [[10, 5, 0.05]]);
  m.step(500);
  const s = m.snow[0];
  // the wobble adds at most 0.15 of the speed
  const speed = Math.hypot(13, 13) * 0.15;
  assert.ok(Math.abs(s.x - 10 - 8.53) <= speed * (1 / 127 / 0.006) * 0.5 + 1e-9, `${s.x}`);
  assert.ok(Math.abs(s.depth - 0.05 - 0.1706) <= speed * (1 / 127 / 0.3) * 0.5 + 1e-9, `${s.depth}`);
  assert.ok(Math.abs(s.y - 5) <= speed * (1 / 127 / 0.006) * 0.5 + 1e-9, `${s.y}`);
});

test("a_mote_in_a_rock_hole_leaves_it", () => {
  // the rock fills the slice but for a hole of 8 x 8 cells; in the rock layer's slabs the
  // water circles in the hole with a small flow toward the back through it; in front of and
  // behind the rock it is still
  const w = 20;
  const h = 20;
  const kinds = new Uint8Array(w * h).fill(ROCK);
  for (let y = 6; y < 14; y++) for (let x = 6; x < 14; x++) kinds[y * w + x] = 0;
  const current = currentOf(w, h, (x, y, s) => {
    if (s < 3 || s >= 6 || kinds[y * w + x] !== 0) return [0, 0, 0];
    const dx = x + 0.5 - 10;
    const dy = y + 0.5 - 10;
    const r = Math.hypot(dx, dy);
    return [Math.round((-dy / r) * 40), Math.round((dx / r) * 40), 3];
  });
  const tank = tankOf(w, h, { current, kinds });
  const m = motesAt(tank, [[12.5, 10.5, 0.55]]);
  for (let i = 0; i < 2000; i++) {
    m.step(50);
    assert.ok(!inSolid(tank, m.snow[0]), `in rock at ${JSON.stringify(m.snow[0])}`);
  }
  assert.ok(!inRockBand(m.snow[0].depth), `depth ${m.snow[0].depth}`);
});

test("no_mote_stays_on_a_closed_loop", () => {
  // the water circles about the tank's middle in every slab, with nothing toward the back
  const w = 40;
  const h = 40;
  const current = currentOf(w, h, (x, y) => {
    const dx = x + 0.5 - 20;
    const dy = y + 0.5 - 20;
    const r = Math.hypot(dx, dy) || 1;
    return [Math.round((-dy / r) * 60), Math.round((dx / r) * 60), 0];
  });
  const m = motesAt(tankOf(w, h, { current }), [[28, 20, 0.55]]);
  for (let i = 0; i < 500; i++) m.step(50);
  const s = m.snow[0];
  assert.ok(Math.abs(Math.hypot(s.x - 20, s.y - 20) - 8) > 0.25, `${s.x}, ${s.y}`);
  // the current has no part toward the back: only the wobble moved it through the depth
  assert.ok(Math.abs(s.depth - 0.55) > 0.01, `${s.depth}`);
});

test("a_mote_never_enters_rock", () => {
  const w = 20;
  const h = 10;
  const kinds = new Uint8Array(w * h);
  const frontKinds = new Uint8Array(w * h);
  for (let y = 0; y < h; y++) kinds[y * w + 10] = ROCK; // a wall in the rock layer
  for (let x = 0; x < w; x++) frontKinds[(h - 1) * w + x] = 2; // the front layer's sand
  for (let y = 0; y < h; y++) frontKinds[y * w + 5] = ROCK;
  // a coral in the rock layer fills cell (3, 4): three of its four fine cells, and one fine
  // cell of (14, 2), which does not fill it
  const fine = [
    [6, 8],
    [7, 8],
    [6, 9],
    [28, 4],
  ];
  const shapes = { cells: { n: fine.length, x: fine.map((f) => f[0]), y: fine.map((f) => f[1]), layer: [0, 0, 0, 0] } };
  const current = currentOf(w, h, (x, y, s) => [127, 20, s % 2 === 0 ? 60 : -60]);
  const tank = tankOf(w, h, { current, kinds, frontKinds, shapes });
  tank.filled = new Uint8Array(w * h);
  tank.filled[4 * w + 3] = 1;
  const m = new Motes();
  m.setReadings(0.05, 0.05);
  m.setWater(tank);
  m.step(0);
  assert.equal(m.count, 400);
  let crossed = 0;
  for (let n = 0; n < 30; n++) {
    m.step(300);
    for (const list of [m.snow, m.cell]) {
      for (const mote of list) {
        assert.ok(mote.x >= 0 && mote.y >= 0 && mote.x < w && mote.y < h && mote.depth >= 0 && mote.depth < 1);
        assert.ok(!inSolid(tank, mote), `mote at ${mote.x}, ${mote.y}, ${mote.depth}`);
        if (inRockBand(mote.depth) && mote.x > 10) crossed++;
      }
    }
  }
  assert.ok(crossed > 0, "motes pass the wall in front of or behind it");
  // a tank of rock and sand through the front and rock layers still has water at the back
  const solid = new Uint8Array(w * h).fill(ROCK);
  const back = new Motes();
  back.setReadings(0.05, 0);
  back.setWater(tankOf(w, h, { kinds: solid, frontKinds: solid }));
  back.step(0);
  assert.equal(back.count, 200);
  assert.ok(back.snow.every((s) => s.depth >= ENDS[5]));
});

test("a_mote_at_the_overflow_or_stuck_is_set_anew", () => {
  const w = 10;
  const h = 6;
  // the overflow: (w - 2, 1) in the last slab
  const slow = currentOf(w, h, () => [1, 0, 0]);
  const at = motesAt(tankOf(w, h, { current: slow }), [[8.1, 1.5, 0.95]]);
  at.step(10);
  const s = at.snow[0];
  assert.ok(!(Math.floor(s.x) === 8 && Math.floor(s.y) === 1 && slabOf(s.depth) === 7), JSON.stringify(s));
  // a pocket of one open cell, with sand in front of it: the water pushes the mote into the
  // front sand, which it cannot leave toward
  const kinds = new Uint8Array(w * h).fill(ROCK);
  kinds[3 * w + 4] = 0;
  const frontKinds = new Uint8Array(w * h).fill(2);
  const push = currentOf(w, h, () => [0, 0, -100]);
  const tank = tankOf(w, h, { current: push, kinds, frontKinds });
  const stuck = motesAt(tank, [[4.5, 3.5, 0.31]]);
  for (let i = 0; i < STUCK_S - 1; i++) stuck.step(1000);
  assert.deepEqual([Math.floor(stuck.snow[0].x), Math.floor(stuck.snow[0].y)], [4, 3]);
  stuck.step(1000);
  stuck.step(1000);
  // set anew: in the back layer, the only open water but the pocket, or out of the pocket
  const t = stuck.snow[0];
  assert.ok(t.depth >= ENDS[5] || Math.floor(t.x) !== 4 || Math.floor(t.y) !== 3, JSON.stringify(t));
});

test("the_same_seed_gives_the_same_motes", () => {
  const current = currentOf(30, 12, (x, y, s) => [40 - 3 * s, x % 3 === 0 ? 10 : -10, y < 6 ? 20 : -20]);
  const kinds = new Uint8Array(30 * 12);
  for (let x = 10; x < 20; x++) kinds[8 * 30 + x] = ROCK;
  const run = () => {
    const m = new Motes();
    m.setReadings(0.01, 0.005);
    m.setWater(tankOf(30, 12, { current, kinds }));
    for (let i = 0; i < 40; i++) m.step(100);
    return [m.snow, m.cell];
  };
  const first = run();
  assert.deepEqual(run(), first);
  assert.equal(first[0].length, 40);
});

// ---- drawn by the module

const RED = [255, 0, 0];
// a scene whose haze puts the depth into the blue byte
const hazeScene = { hazed: (r, g, b, py, d) => [r, g, Math.round(255 * d)] };
function drawnAt(tank, places, least = 255) {
  const m = motesAt(tank, places);
  const tankW = tank.hello.width * 4;
  const pixels = new Uint8ClampedArray(tankW * tank.hello.height * 4 * 4);
  m.draw(pixels, hazeScene, () => RED);
  const red = [];
  for (let i = 0; i < pixels.length; i += 4) {
    if (pixels[i] < least) continue;
    const at = [(i / 4) % tankW, Math.floor(i / 4 / tankW), pixels[i + 2]];
    red.push(least === 255 ? at : [...at, pixels[i]]);
  }
  return red;
}

test("motes_behind_the_rock_are_hidden_by_it", () => {
  const w = 40;
  const h = 20;
  const kinds = new Uint8Array(w * h);
  for (let y = 5; y < 15; y++) for (let x = 15; x < 25; x++) kinds[y * w + x] = ROCK;
  const frontKinds = new Uint8Array(w * h);
  for (let x = 0; x < w; x++) for (let y = 18; y < h; y++) frontKinds[y * w + x] = 2;
  const tank = tankOf(w, h, { kinds, frontKinds });
  // behind the rock: hidden; behind the front layer's sand: hidden
  assert.deepEqual(drawnAt(tank, [[20, 10, 0.9]]), []);
  assert.deepEqual(drawnAt(tank, [[5, 18.5, 0.55]]), []);
  // in front of the rock: a flake 2 pixels across where it is projected, hazed by its depth, one
  // of its pixels in full and the others fainter
  const [px, py] = project(160, 80, 40, 0.1).map(Math.floor);
  const flake = drawnAt(tank, [[20, 10, 0.1]], 1);
  assert.ok(flake.length >= 3 && flake.length <= 4, `${flake.length} pixels`);
  assert.ok(flake.every(([x, y]) => x >= px && x <= px + 1 && y >= py && y <= py + 1));
  assert.deepEqual(flake.filter((f) => f[3] === 255).map((f) => f[2]), [Math.round(255 * 0.1)]);
  // behind the rock and between, beside it: one pixel
  const [bx, by] = project(160, 20, 40, 0.9).map(Math.floor);
  assert.deepEqual(drawnAt(tank, [[5, 10, 0.9]]), [[bx, by, Math.round(255 * 0.9)]]);
  assert.equal(drawnAt(tank, [[5, 10, 0.55]]).length, 1);
});

// ---- as drawn by the coral scene

const BAND_NM = Array.from({ length: B }, (_, b) => 390 + 20 * b);
function hello() {
  return {
    protocol: 16,
    cell_mm: 6,
    cfg: { length_cells: 8, depth_m: 0.3, seed: 7 },
    width: 8,
    height: 8,
    slabs: 8,
    slab_share: SHARE,
    flow_full_m_s: 1,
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
function drawn(light, readings, current = null) {
  const h = hello();
  const scene = new Scene(h, { grain: 0, rockTexture: 0 });
  // the scene that hazes (Task 15) is not in every tree this test runs in: without it, no haze
  if (!scene.hazed) scene.hazed = (r, g, b) => [r, g, b];
  const lightPic = new Uint8Array(8 * 8 * B).fill(light);
  scene.update(lightPic, new Uint8Array(0));
  const tank = { hello: h, frame: { step: 1, colonies: [], readings }, light: lightPic, kinds: null, frontKinds: null, shapes: null, coralState: null, current };
  const corals = new Corals();
  const cs = new CoralScene(scene, h, moteMaterials(), { grain: 0, rockTexture: 0 });
  cs.draw(tank, corals, 0);
  return { scene, tank, corals, cs };
}
// where a mote is drawn: the top left of its projected place, or null outside the picture (a
// tank of 32 art pixels lies far above the eye's height, so the deep motes fall below it)
function drawnPixel(m) {
  const [px, py] = project(32, 4 * m.x, 4 * m.y, m.depth).map(Math.floor);
  return px >= 0 && px < 32 && py >= 0 && py < 32 ? (py * 32 + px) * 4 : null;
}

test("motes_in_the_dark_are_black", () => {
  const dark = drawn(0, { pom_c: 0.01, drift_c: 0 });
  assert.equal(dark.cs.motes.snow.length, 40);
  assert.equal(dark.cs.moving, true);
  let seen = 0;
  for (const m of dark.cs.motes.snow) {
    const at = drawnPixel(m);
    if (at === null) continue;
    assert.deepEqual([...dark.cs.pixels.subarray(at, at + 3)], [0, 0, 0]);
    seen++;
  }
  assert.ok(seen > 0);
  // in the light a mote is brighter than the back pane
  const lit = drawn(200, { pom_c: 0.01, drift_c: 0 });
  const at = lit.cs.motes.snow.map(drawnPixel).find((a) => a !== null);
  const mote = lit.cs.pixels[at] + lit.cs.pixels[at + 1] + lit.cs.pixels[at + 2];
  const pane = lit.scene.pixels[at] + lit.scene.pixels[at + 1] + lit.scene.pixels[at + 2];
  assert.ok(mote > pane, `${mote} against ${pane}`);
  // a frame without readings has no motes, and the scene stands still
  const clear = drawn(200, null);
  assert.equal(clear.cs.moving, false);
  assert.deepEqual(clear.cs.pixels, clear.scene.pixels);
});

test("the_scene_steps_motes_by_the_real_time_and_reset_drops_them", () => {
  // byte 2 along: 2.62 cells/s, give or take the wobble (0.15 of it)
  const { tank, corals, cs } = drawn(200, { pom_c: 0.002, drift_c: 0 }, currentOf(8, 8, () => [2, 0, 0]));
  const m = cs.motes.snow[0];
  Object.assign(m, { x: 1, y: 4, depth: 0.9 });
  cs.draw(tank, corals, 500);
  const near = (got, want) => Math.abs(got - want) <= 0.15 * 2.62 * 1.5 + 1e-9;
  assert.ok(near(m.x, 1 + 1.31), `${m.x}`);
  cs.draw(tank, corals, 1_000_000); // a hidden tab: one second at most
  assert.ok(near(m.x, 1 + 1.31 + 2.62), `${m.x}`);
  corals.reset();
  cs.draw(tank, corals, 1_000_100);
  assert.notEqual(cs.motes.snow[0], m);
  assert.equal(cs.motes.snow.length, 8);
});

test("released_motes_start_where_they_leave_and_none_is_added", () => {
  const kinds = new Uint8Array(10 * 10);
  kinds[5 * 10 + 5] = ROCK; // a rock cell beside the place
  const tank = tankOf(10, 10, { kinds });
  const m = motesAt(tank, Array.from({ length: 20 }, (_, i) => [0.5 + (i % 3) * 0.1, 0.5, 0.5]));
  const set = m.release(4.6, 5.5, 0.5, 6);
  assert.ok(set > 0 && set <= 6, `${set}`);
  assert.equal(m.snow.length, 20, "none added");
  const near = m.snow.filter((s) => Math.abs(s.x - 4.6) <= 0.5 && Math.abs(s.y - 5.5) <= 0.5);
  assert.equal(near.length, set);
  assert.ok(near.every((s) => !inSolid(tank, s)), "never into the rock");
  // without particles in the water there is nothing to set
  const clear = new Motes();
  clear.setWater(tank);
  assert.equal(clear.release(4.6, 5.5, 0.5, 6), 0);
});
