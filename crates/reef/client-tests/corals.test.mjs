// The page's coral model: corals.js, and the coral pictures in Tank.
import { test } from "node:test";
import assert from "node:assert/strict";

import { beatFrame, flutter } from "../client/js/motion.js";
import { parseShapes, parseState, parseCurrent, Corals, CoralFeed } from "../client/js/corals.js";
import { Tank, SHAPES, CORAL_STATE, CURRENT } from "../client/js/protocol.js";
import { EASE_MS } from "../client/js/palette.js";

// The bytes of one hand-made xenia frag (the server's test `the_shapes_bytes_of_a_hand_made_colony`).
function xeniaBytes() {
  const b = [12, 0, 0, 0];
  for (const y of [45, 44, 43, 42]) for (const x of [52, 53, 54]) b.push(x, 0, y, 0, 0, 0, 0, 3);
  // one stalk of colony 0, 4 steps up from (53, 45), angle 0; no tips
  b.push(1, 0, 0, 0, 4, 0, 53, 0, 45, 0, 53, 0, 44, 0, 53, 0, 43, 0, 53, 0, 42, 0, 0, 0, 0);
  return Uint8Array.from(b);
}
const EMPTY = Uint8Array.from([0, 0, 0, 0, 0, 0, 0, 0]);

// A current picture of the 2 x 2 tank: 8 slabs, cell c of slab s holds (s, c - 2, -s) along,
// down and back.
function currentBytes() {
  const b = new Int8Array(3 * 8 * 4);
  for (let s = 0; s < 8; s++) for (let c = 0; c < 4; c++) b.set([s, c - 2, -s], 3 * (s * 4 + c));
  return new Uint8Array(b.buffer);
}

// the state of `n` patches, each with the given ext and pulse
function stateBytes(n, ext, pulse = 0) {
  const b = new Uint8Array(21 * n + (n ? 1 : 0));
  for (let i = 0; i < n; i++) {
    b[21 * i] = ext;
    b[21 * i + 1] = pulse;
    b[21 * i + 4] = 255;
    b[21 * i + 5 + 3] = 7;
  }
  return b;
}

test("the_bytes_of_one_xenia_frag_parse", () => {
  const bytes = xeniaBytes();
  assert.equal(bytes.length, 125);
  const s = parseShapes(bytes);
  assert.equal(s.cells.n, 12);
  assert.equal(s.nPatches, 12);
  assert.deepEqual([...s.cells.x.subarray(0, 4)], [52, 53, 54, 52]);
  assert.deepEqual([...s.cells.y.subarray(0, 4)], [45, 45, 45, 44]);
  assert.equal(s.cells.y[11], 42);
  assert.ok(s.cells.colony.every((c) => c === 0) && s.cells.layer.every((l) => l === 0));
  assert.ok(s.cells.flags.every((f) => f === 3));
  assert.deepEqual([...s.patchOfCell], [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
  assert.deepEqual(s.stalks, [
    { colony: 0, steps: [[53, 45], [53, 44], [53, 43], [53, 42]], angle: 0 },
  ]);
  assert.deepEqual(s.tips, []);
  // a view into a larger buffer reads the same
  const big = new Uint8Array(200);
  big.set(bytes, 17);
  assert.deepEqual(parseShapes(big.subarray(17, 17 + 125)).stalks, s.stalks);
});

test("shapes_that_do_not_fit_their_counts_throw", () => {
  const bytes = xeniaBytes();
  assert.throws(() => parseShapes(bytes.subarray(0, 124)), RangeError);
  assert.throws(() => parseShapes(Uint8Array.from([...bytes, 0])), RangeError);
  assert.throws(() => parseShapes(new Uint8Array(0)), RangeError);
  assert.throws(() => parseShapes(Uint8Array.from([5, 0, 0, 0, 1, 2, 3])), RangeError);
});

test("an_empty_tank_parses_to_nothing", () => {
  const s = parseShapes(EMPTY);
  assert.equal(s.nPatches, 0);
  assert.equal(s.cells.n, 0);
  assert.deepEqual([s.stalks, s.tips], [[], []]);
  const st = parseState(new Uint8Array(0), s);
  assert.equal(st.n, 0);
  const c = new Corals();
  c.setShapes(s, 0);
  // no state needed
  assert.equal(c.at(5).ext.length, 0);
  assert.equal(parseCurrent(new Uint8Array(0), { slabs: 8, width: 0, height: 0 }).v.length, 0);
});

test("the state parses per patch, and one of another length is null", () => {
  const s = parseShapes(xeniaBytes());
  const b = stateBytes(12, 255, 128);
  b.set([9, 8, 7, 6, 5, 1, 2, 3], 21 * 5);
  const st = parseState(b, s);
  assert.equal(st.ext[0], 255);
  assert.equal(st.pulse[0], 128);
  assert.deepEqual([st.ext[5], st.pulse[5], st.sym[5], st.host[5], st.pigment[5]], [9, 8, 7, 6, 5]);
  assert.deepEqual([...st.light.subarray(16 * 5, 16 * 5 + 3)], [1, 2, 3]);
  assert.equal(st.light.length, 192);
  assert.equal(parseState(new Uint8Array(21 * 11 + 1), s), null);
  assert.equal(parseState(new Uint8Array(21 * 12), s), null);
  assert.equal(parseState(new Uint8Array(20 * 12 + 1), s), null, "old state is not guessed at");
  // sent with a gain of 2 to the power of 3, the light is the bytes over 8
  b[21 * 12] = 3;
  assert.deepEqual([...parseState(b, s).light.subarray(16 * 5, 16 * 5 + 3)], [0.125, 0.25, 0.375]);
});

test("a_stalk_parses_as_its_path", () => {
  // two stalks of colony 1 and 0: one bent to the right and down (angle 95, three quarters of
  // π), one of a single step pointing up-left (-32); one tip after them
  const b = [0, 0, 0, 0, 2, 0];
  b.push(1, 0, 4, 0, 53, 0, 45, 0, 54, 0, 44, 0, 56, 0, 44, 0, 57, 0, 45, 0, 95);
  b.push(0, 0, 1, 0, 40, 1, 30, 0, 256 - 32);
  b.push(1, 0, 3, 0, 9, 0, 8, 0, 2);
  const s = parseShapes(Uint8Array.from(b));
  assert.equal(s.stalks.length, 2);
  const [bent, short] = s.stalks;
  assert.equal(bent.colony, 1);
  assert.deepEqual(bent.steps, [[53, 45], [54, 44], [56, 44], [57, 45]]);
  assert.ok(Math.abs(bent.angle - (95 * Math.PI) / 127) < 1e-12);
  assert.deepEqual([short.colony, short.steps], [0, [[296, 30]]]);
  assert.ok(Math.abs(short.angle + (32 * Math.PI) / 127) < 1e-12);
  // The drawing derives its crown from the path and species, not parser fields with a fixed cap.
  assert.equal(bent.polyps, undefined);
  assert.equal(bent.x, undefined);
  assert.deepEqual(s.tips, [{ colony: 3, x: 9, y: 8, dir: 2 }]);
  // straight down is π; a stalk cut short in its steps or its angle throws
  b[6 + 4 + 16] = 127;
  assert.equal(parseShapes(Uint8Array.from(b)).stalks[0].angle, Math.PI);
  assert.throws(() => parseShapes(Uint8Array.from(b.slice(0, 6 + 4 + 16))), RangeError);
  assert.throws(() => parseShapes(Uint8Array.from(b.slice(0, 6 + 21 + 3))), RangeError);
});

test("the current parses as signed bytes per cell and slab, and one of another length is null", () => {
  const hello = { slabs: 8, width: 2, height: 2 };
  const c = parseCurrent(currentBytes(), hello);
  assert.deepEqual([c.slabs, c.w, c.h, c.v.length], [8, 2, 2, 96]);
  assert.ok(c.v instanceof Int8Array);
  // slab 7, cell (1, 1): along 7, down 1, back -7
  const at = 3 * ((7 * 2 + 1) * 2 + 1);
  assert.deepEqual([...c.v.subarray(at, at + 3)], [7, 1, -7]);
  assert.equal(parseCurrent(new Uint8Array(95), hello), null);
  assert.equal(parseCurrent(currentBytes(), { width: 2, height: 2 }), null, "a hello without slabs");
});

test("a_state_that_does_not_fit_the_shapes_is_ignored", () => {
  const tank = new Tank();
  tank.onText(JSON.stringify({ t: "hello", protocol: 12, slabs: 8, width: 2, height: 2, species: [], band_centres_nm: [1] }));
  // before any shapes
  assert.equal(tank.onPicture(CORAL_STATE, 0n, stateBytes(12, 1)), false);
  assert.equal(tank.onPicture(SHAPES, 0n, xeniaBytes()), true);
  assert.equal(tank.onPicture(CORAL_STATE, 0n, stateBytes(11, 1)), false);
  assert.equal(tank.coralState, null);
  assert.equal(tank.onPicture(CORAL_STATE, 0n, stateBytes(12, 1)), true);
  assert.equal(tank.coralState.n, 12);
  // shapes that do not fit their counts are ignored, and the ones held stay
  assert.equal(tank.onPicture(SHAPES, 0n, xeniaBytes().subarray(0, 50)), false);
  assert.equal(tank.shapes.nPatches, 12);
  // new shapes drop the state of the old
  assert.equal(tank.onPicture(SHAPES, 0n, EMPTY), true);
  assert.equal(tank.coralState, null);
  // the current
  assert.equal(tank.onPicture(CURRENT, 0n, new Uint8Array(8)), false);
  assert.equal(tank.current, null);
  assert.equal(tank.onPicture(CURRENT, 0n, currentBytes()), true);
  assert.equal(tank.current.v.length, 96);
});

test("the tank tells when the step went back", () => {
  const tank = new Tank();
  const f = (step) => JSON.stringify({ t: "frame", step });
  tank.onText(f(10));
  assert.equal(tank.wentBack, false);
  tank.onText(f(11));
  assert.equal(tank.wentBack, false);
  tank.onText(f(5));
  assert.equal(tank.wentBack, true);
  tank.onText(f(6));
  assert.equal(tank.wentBack, false);
});

test("density_host_and_pigment_come_from_the_latest_state", () => {
  const c = new Corals();
  const s = parseShapes(xeniaBytes());
  c.setShapes(s, 0);
  const bytes = stateBytes(12, 0);
  bytes.set([201, 151, 101], 21 * 5 + 2);
  c.setState(parseState(bytes, s), 1000);
  const at = c.at(2000);
  assert.deepEqual([at.sym[5], at.host[5], at.pigment[5]], [201, 151, 101]);
});

test("values_ease_from_the_last_state", () => {
  const c = new Corals();
  const s = parseShapes(xeniaBytes());
  c.setShapes(s, 0);
  c.setState(parseState(stateBytes(12, 0), s), 1000);
  assert.equal(c.at(1000).ext[0], 0);
  c.setState(parseState(stateBytes(12, 255), s), 2000);
  assert.equal(c.at(2000).ext[0], 0);
  assert.ok(Math.abs(c.at(2000 + EASE_MS / 2).ext[3] - 0.5) < 1e-6);
  assert.equal(c.at(2000 + EASE_MS).ext[0], 1);
  assert.equal(c.at(2000 + 3 * EASE_MS).ext[0], 1);
  // a new state starts from where the value is, not from the last target
  c.setState(parseState(stateBytes(12, 0), s), 2000 + 3 * EASE_MS);
  assert.ok(Math.abs(c.at(2000 + 3.5 * EASE_MS).ext[0] - 0.5) < 1e-6);
  // a state that does not fit is ignored
  c.setState({ n: 3 }, 0);
  assert.equal(c.at(2000 + 4 * EASE_MS).ext[0], 0);
});

test("the beat time counts only while the pulse runs", () => {
  const c = new Corals();
  const s = parseShapes(xeniaBytes());
  c.setShapes(s, 0);
  c.setState(parseState(stateBytes(12, 0, 255), s), 0);
  c.at(0);
  assert.equal(c.at(1000).beatMs[0], 1000);
  c.setState(parseState(stateBytes(12, 0, 0), s), 1000);
  const a = c.at(1000 + EASE_MS).beatMs[0];
  const b = c.at(1000 + EASE_MS + 5000).beatMs[0];
  assert.equal(a, b);
  assert.ok(a > 1000 && a < 1000 + EASE_MS);
});

test("a_new_shape_keeps_the_patches_it_still_holds", () => {
  const c = new Corals();
  const s = parseShapes(xeniaBytes());
  c.setShapes(s, 0);
  c.setState(parseState(stateBytes(12, 0), s), 0);
  c.setState(parseState(stateBytes(12, 255), s), 0);
  // 5 s later the shapes change: the patches at (52..54, 42..44) stay, the row 45 goes, a new cell (60, 40) comes
  const b = [12, 0, 0, 0];
  for (const [x, y] of [[52, 44], [53, 44], [54, 44], [52, 43], [53, 43], [54, 43], [52, 42], [53, 42], [54, 42], [60, 40], [61, 40], [62, 40]]) {
    b.push(x, 0, y, 0, 0, 0, 0, 3);
  }
  b.push(0, 0, 0, 0);
  const s2 = parseShapes(Uint8Array.from(b));
  c.setShapes(s2, 5000);
  assert.ok(Math.abs(c.at(5000).ext[0] - 0.5) < 1e-6);
  assert.equal(c.at(5000).has[0], 1);
  assert.equal(c.at(5000).has[9], 0);
  // the next state: kept patches go on from 0.5, new ones start at the state's value
  c.setState(parseState(stateBytes(12, 0), s2), 5000);
  const at = c.at(5000);
  assert.ok(Math.abs(at.ext[0] - 0.5) < 1e-6);
  assert.equal(at.has[9], 1);
  assert.equal(at.ext[9], 0);
  assert.ok(Math.abs(c.at(5000 + EASE_MS).ext[0]) < 1e-6);
});

test("a patch of another layer at the same x, y is another patch", () => {
  const c = new Corals();
  const s = parseShapes(Uint8Array.from([1, 0, 0, 0, 5, 0, 5, 0, 0, 0, 0, 1, 0, 0, 0, 0]));
  c.setShapes(s, 0);
  c.setState(parseState(stateBytes(1, 255), s), 0);
  const front = parseShapes(Uint8Array.from([1, 0, 0, 0, 5, 0, 5, 0, 0, 0, 1, 1, 0, 0, 0, 0]));
  c.setShapes(front, 0);
  assert.equal(c.at(0).has[0], 0);
});

test("a_step_back_drops_the_eased_state", () => {
  const c = new Corals();
  const s = parseShapes(xeniaBytes());
  c.setShapes(s, 0);
  c.setState(parseState(stateBytes(12, 255), s), 0);
  c.setColonies([{ id: 1, flow: [0.1, 0] }], 0);
  c.reset();
  assert.equal(c.at(0).n, 0);
  assert.equal(c.at(0).colonyFlow.length, 0);
  // the same shapes again: nothing is held of the patches
  c.setShapes(s, 100);
  assert.equal(c.at(100).has[0], 0);
});

test("the current of a colony eases from the last rows, by id", () => {
  const c = new Corals();
  c.setColonies([{ id: 4, flow: [0, 0] }, { id: 9, flow: [0.2, -0.1] }], 0);
  assert.deepEqual([...c.at(0).colonyFlow].map((v) => Math.round(v * 100)), [0, 0, 20, -10]);
  c.setColonies([{ id: 9, flow: [0.4, 0.1] }, { id: 11, flow: [0.3, 0] }], 1000);
  const f = c.at(1000 + EASE_MS / 2).colonyFlow;
  assert.ok(Math.abs(f[0] - 0.3) < 1e-6 && Math.abs(f[1] - 0) < 1e-6);
  assert.ok(Math.abs(f[2] - 0.3) < 1e-6);
  const g = c.at(1000 + EASE_MS).colonyFlow;
  assert.ok(Math.abs(g[0] - 0.4) < 1e-6);
});

test("the beat frame never steps back while the pulse goes 1, 0, 1, and stands still at 0", () => {
  const c = new Corals();
  const s = parseShapes(xeniaBytes());
  c.setShapes(s, 0);
  const N = 6;
  let prev = null;
  const frames = [];
  for (let t = 0; t <= 100000; t += 100) {
    if (t === 0) c.setState(parseState(stateBytes(12, 0, 255), s), t);
    if (t === 20000) c.setState(parseState(stateBytes(12, 0, 0), s), t);
    if (t === 60000) c.setState(parseState(stateBytes(12, 0, 255), s), t);
    const f = beatFrame(c.at(t).beatMs[0], 0.3, N);
    if (prev !== null) {
      const d = (f - prev + N) % N;
      assert.ok(d <= 1, `frame ${prev} -> ${f} at ${t}`);
    }
    prev = f;
    frames.push(f);
  }
  // the pulse is 0 from 30 s to 60 s
  const still = frames.slice(300, 600);
  assert.ok(still.every((f) => f === still[0]));
  assert.ok(new Set(frames.slice(0, 200)).size === N);
});

const flips = (series) => {
  let n = 0;
  let last = 0;
  for (const v of series) {
    const sg = Math.sign(v);
    if (sg !== 0 && last !== 0 && sg !== last) n++;
    if (sg !== 0) last = sg;
  }
  return n;
};

function flutterSeries(from, to, start) {
  const c = new Corals();
  c.setColonies([{ id: 1, flow: [from, 0] }], start);
  c.at(start);
  c.setColonies([{ id: 1, flow: [to, 0] }], start);
  const out = [];
  for (let t = start; t <= start + 10000; t += 20) {
    const a = c.at(t);
    out.push(flutter(0.1, a.flutterMs[0], a.colonyFlow[0]));
  }
  return out;
}

test("flutter keeps its pace while the current eases late in a long run", () => {
  const steady = flips(flutterSeries(0.1, 0.1, 600000));
  const easing = flips(flutterSeries(0.1, 0.12, 600000));
  assert.ok(steady >= 4);
  assert.ok(Math.abs(easing - steady) <= steady * 0.5, `${easing} against ${steady}`);
});

test("flutter is exactly 0 in still water and wherever the lean is upright", () => {
  for (const v of [0, 0.01, 0.049, -0.049]) {
    for (const ms of [0, 123, 600000, 1e9]) assert.equal(flutter(0.37, ms, v), 0);
  }
  assert.notEqual(flutter(0.1, 100, 0.06), 0);
});

test("a colony row without a flow, or no rows, is read as still", () => {
  const c = new Corals();
  c.setColonies(undefined);
  assert.equal(c.at(0).colonyFlow.length, 0);
  c.setColonies([{ id: 1 }], 0);
  assert.deepEqual([...c.at(1000).colonyFlow], [0, 0]);
});

// A Tank of 2 x 2 cells with a CoralFeed: `frame(step)` and `picture(tag, bytes)` give it a
// message and then feed, as main.js does after each.
function fedTank() {
  const tank = new Tank();
  tank.onText(JSON.stringify({ t: "hello", protocol: 12, slabs: 8, width: 2, height: 2, species: [], band_centres_nm: [1] }));
  const corals = new Corals();
  const feed = new CoralFeed(corals);
  return {
    tank,
    corals,
    frame(step, nowMs) {
      tank.onText(JSON.stringify({ t: "frame", step, colonies: [] }));
      feed.frame(tank, nowMs);
    },
    picture(tag, bytes, nowMs) {
      assert.equal(tank.onPicture(tag, 0n, bytes), true);
      feed.pictures(tank, nowMs);
    },
  };
}

// the xenia frag one row lower: the same twelve patches but the top row's go and a row at 46 comes
function lowerXeniaBytes() {
  const b = [12, 0, 0, 0];
  for (const y of [46, 45, 44, 43]) for (const x of [52, 53, 54]) b.push(x, 0, y, 0, 0, 0, 0, 3);
  b.push(0, 0, 0, 0);
  return Uint8Array.from(b);
}

test("new_shapes_wait_for_their_state_and_the_last_pair_stays_drawn", () => {
  const t = fedTank();
  t.frame(1, 0);
  t.picture(SHAPES, xeniaBytes(), 0);
  t.picture(CORAL_STATE, stateBytes(12, 255), 0);
  const old = t.corals.shapes;
  assert.equal(t.corals.at(0).has[0], 1);
  // new shapes: the corals keep the old shapes and their state until the new state comes
  t.picture(SHAPES, lowerXeniaBytes(), 1000);
  assert.equal(t.corals.shapes, old);
  assert.notEqual(t.corals.state, null);
  const at = t.corals.at(1000);
  assert.ok(at.has.every((h) => h === 1));
  assert.equal(at.ext[11], 1);
  // the current does not wait
  t.picture(CURRENT, currentBytes(), 1000);
  assert.equal(t.tank.current.v.length, 96);
  // the state of the new shapes: both are given together, and a kept patch eases from where it was
  t.picture(CORAL_STATE, stateBytes(12, 0), 2000);
  assert.equal(t.corals.shapes, t.tank.shapes);
  assert.equal(t.corals.state, t.tank.coralState);
  const now = t.corals.at(2000);
  assert.ok(now.has.every((h) => h === 1));
  // (52, 45) was patch 0 of the old shapes and is patch 3 of the new ones: still out
  assert.equal(now.ext[3], 1);
  // (52, 46) is new: it starts at the state's value
  assert.equal(now.ext[0], 0);
});

test("shapes_without_patches_need_no_state", () => {
  const t = fedTank();
  t.frame(1, 0);
  t.picture(SHAPES, xeniaBytes(), 0);
  t.picture(CORAL_STATE, stateBytes(12, 255), 0);
  t.picture(SHAPES, EMPTY, 1000);
  assert.equal(t.corals.shapes, t.tank.shapes);
  assert.equal(t.corals.at(1000).n, 0);
});

test("after_a_rollback_the_new_pictures_start_at_their_own_values", () => {
  const t = fedTank();
  t.frame(10, 0);
  t.picture(SHAPES, xeniaBytes(), 0);
  t.picture(CORAL_STATE, stateBytes(12, 255), 0);
  t.frame(11, 1000);
  // the step goes back: the pictures held stay drawn, at their own values
  t.frame(5, 2000);
  assert.equal(t.corals.at(2000).ext[0], 1);
  // the new step's shapes (the same cells) and state: nothing is eased from the abandoned step
  t.picture(SHAPES, xeniaBytes(), 2100);
  t.picture(CORAL_STATE, stateBytes(12, 0), 2200);
  assert.equal(t.corals.at(2200).ext[0], 0);
  assert.equal(t.corals.at(2200 + EASE_MS / 2).ext[0], 0);
  // the next frame: states ease again
  t.frame(6, 3000);
  t.picture(CORAL_STATE, stateBytes(12, 255), 3000);
  assert.equal(t.corals.at(3000).ext[0], 0);
  assert.ok(Math.abs(t.corals.at(3000 + EASE_MS / 2).ext[0] - 0.5) < 1e-6);
});

test("after_a_rollback_a_state_alone_starts_at_its_own_values", () => {
  // the shapes were equal and not sent again: only the state of the new step comes
  const t = fedTank();
  t.frame(10, 0);
  t.picture(SHAPES, xeniaBytes(), 0);
  t.picture(CORAL_STATE, stateBytes(12, 255), 0);
  t.frame(5, 1000);
  t.picture(CORAL_STATE, stateBytes(12, 0), 1100);
  assert.equal(t.corals.at(1100).ext[0], 0);
});

test("a_hidden_page_given_the_rollbacks_pictures_late_still_starts_them_at_their_values", () => {
  const t = fedTank();
  t.frame(10, 0);
  t.picture(SHAPES, xeniaBytes(), 0);
  t.picture(CORAL_STATE, stateBytes(12, 255), 0);
  t.frame(5, 1000);
  // the pictures come but are not given (the page is hidden), and the next frame comes
  t.tank.onPicture(SHAPES, 0n, xeniaBytes());
  t.tank.onPicture(CORAL_STATE, 0n, stateBytes(12, 0));
  t.frame(6, 1500);
  // shown again
  t.picture(CURRENT, new Uint8Array(96), 2000);
  assert.equal(t.corals.at(2000).ext[0], 0);
});
