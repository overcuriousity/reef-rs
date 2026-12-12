// Where an animal is between two pictures: animalmotion.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { AnimalMotion } from "../client/js/animalmotion.js";
import { ANIMAL_GAIT, ANIMAL_SNAP_STEPS } from "../client/js/palette.js";

const NAMES = ["tisbe", "trochus", "newt"];
const TISBE = 0, TROCHUS = 1, NEWT = 2;

// An animals picture of rows [id, x, y, species] (fine cells), all in the rock layer.
function picture(rows) {
  return {
    n: rows.length,
    id: Uint32Array.from(rows.map((r) => r[0])),
    x: Float32Array.from(rows.map((r) => r[1])),
    y: Float32Array.from(rows.map((r) => r[2])),
    species: Uint8Array.from(rows.map((r) => r[3])),
    layer: new Uint8Array(rows.length),
    stage: new Uint8Array(rows.length),
    flags: new Uint8Array(rows.length),
    heading: new Float32Array(rows.length),
  };
}

// Where animal `i` is, sampled every `every` ms from `from` to `to`: its x per sample.
function xs(m, i, from, to, every = 10) {
  const out = [];
  for (let t = from; t <= to; t += every) out.push(m.at(i, t).x);
  return out;
}

function moves(list) {
  let n = 0;
  for (let k = 1; k < list.length; k++) if (list[k] !== list[k - 1]) n++;
  return n;
}

test("a_glider_moves_evenly_between_pictures", () => {
  const m = new AnimalMotion();
  m.take(picture([[1, 10, 5, TROCHUS]]), 1n, 0, NAMES);
  m.take(picture([[1, 12, 5, TROCHUS]]), 2n, 10000, NAMES);
  assert.ok(Math.abs(m.at(0, 10000).x - 10) < 1e-9);
  assert.ok(Math.abs(m.at(0, 15000).x - 11) < 0.01);
  assert.equal(m.at(0, 20000).x, 12);
  assert.equal(m.at(0, 30000).x, 12);
});

test("a_darter_stays_still_between_darts", () => {
  const m = new AnimalMotion();
  m.take(picture([[7, 10, 5, TISBE]]), 1n, 0, NAMES);
  m.take(picture([[7, 12, 5, TISBE]]), 2n, 10000, NAMES);
  const seen = xs(m, 0, 10000, 20000);
  const g = ANIMAL_GAIT.tisbe;
  assert.ok(moves(seen) <= g.darts[1] * g.dart_ms / 10 + 5, `${moves(seen)} moving samples`);
  assert.ok(moves(seen) > 0);
  assert.equal(m.at(0, 20000).x, 12);
});

test("two_animals_do_not_dart_together", () => {
  const m = new AnimalMotion();
  m.take(picture([[7, 10, 5, TISBE], [8, 10, 9, TISBE]]), 1n, 0, NAMES);
  m.take(picture([[7, 12, 5, TISBE], [8, 12, 9, TISBE]]), 2n, 10000, NAMES);
  const first = (i) => xs(m, i, 10000, 20000).findIndex((x) => x !== 10);
  assert.notEqual(first(0), first(1));
});

test("a_long_way_is_one_flick", () => {
  const m = new AnimalMotion();
  m.take(picture([[7, 10, 5, TISBE]]), 1n, 0, NAMES);
  m.take(picture([[7, 16, 5, TISBE]]), 2n, 10000, NAMES);
  const seen = xs(m, 0, 10000, 20000, 1);
  const start = seen.findIndex((x) => x !== 10);
  const end = seen.findIndex((x) => x === 16);
  assert.ok(start >= 0 && end - start <= ANIMAL_GAIT.tisbe.dart_ms, `${start} to ${end}`);
  // in the first half of the interval
  assert.ok(start < 5000);
});

test("fast_forward_and_rollback_snap", () => {
  const m = new AnimalMotion();
  m.take(picture([[1, 10, 5, TROCHUS]]), 1n, 0, NAMES);
  m.take(picture([[1, 30, 5, TROCHUS]]), BigInt(2 + ANIMAL_SNAP_STEPS + 47), 1000, NAMES);
  assert.equal(m.at(0, 1000).x, 30);
  m.take(picture([[1, 4, 5, TROCHUS]]), 3n, 2000, NAMES);
  assert.equal(m.at(0, 2000).x, 4);
  m.take(picture([[1, 6, 5, TROCHUS]]), 3n, 3000, NAMES);
  assert.equal(m.at(0, 3000).x, 6);
});

test("a_skipped_frame_moves_over_the_longer_time", () => {
  const m = new AnimalMotion();
  m.take(picture([[1, 10, 5, TROCHUS]]), 1n, 0, NAMES);
  m.take(picture([[1, 14, 5, TROCHUS]]), 3n, 20000, NAMES);
  assert.ok(Math.abs(m.at(0, 30000).x - 12) < 0.01);
  assert.ok(m.at(0, 39000).x < 14);
  assert.equal(m.at(0, 40000).x, 14);
});

test("born_and_gone_animals_neither_slide", () => {
  const m = new AnimalMotion();
  m.take(picture([[1, 10, 5, TROCHUS], [2, 20, 5, TISBE]]), 1n, 0, NAMES);
  m.take(picture([[3, 40, 8, TISBE], [1, 11, 5, TROCHUS]]), 2n, 10000, NAMES);
  // the new one is at its place at once, the old one moves on, the gone one is not asked for
  assert.deepEqual([m.at(0, 10000).x, m.at(0, 10000).y], [40, 8]);
  assert.ok(Math.abs(m.at(1, 10000).x - 10) < 1e-9);
});

test("an_unknown_species_glides", () => {
  const m = new AnimalMotion();
  m.take(picture([[1, 10, 5, NEWT]]), 1n, 0, NAMES);
  m.take(picture([[1, 12, 5, NEWT]]), 2n, 10000, NAMES);
  assert.ok(Math.abs(m.at(0, 15000).x - 11) < 0.01);
});

test("depth_moves_with_the_way", () => {
  const m = new AnimalMotion();
  m.take(picture([[1, 10, 5, TROCHUS]]), 1n, 0, NAMES, () => 0.4);
  m.take(picture([[1, 12, 5, TROCHUS]]), 2n, 10000, NAMES, () => 0.6);
  const a = m.at(0, 15000);
  assert.equal(a.depthFrom, 0.4);
  assert.equal(a.depthTo, 0.6);
  assert.ok(Math.abs(a.t - 0.5) < 0.01);
  assert.equal(m.at(0, 20000).t, 1);
});

test("busy_while_any_animal_is_on_its_way", () => {
  const m = new AnimalMotion();
  m.take(picture([[1, 10, 5, TROCHUS]]), 1n, 0, NAMES);
  assert.equal(m.busy(0), false);
  m.take(picture([[1, 12, 5, TROCHUS]]), 2n, 10000, NAMES);
  assert.equal(m.busy(15000), true);
  assert.equal(m.busy(20001), false);
});

// A picture as `picture`, each row's fifth entry its heading in radians.
function headed(rows) {
  const p = picture(rows);
  p.heading = Float32Array.from(rows.map((r) => r[4] ?? 0));
  return p;
}

test("the_first_picture_after_a_page_load_does_not_shorten_the_ways", () => {
  // the page loads in the middle of a step: the second picture comes 3 s after the first,
  // though the steps are 10 s apart
  const m = new AnimalMotion();
  m.take(picture([[1, 10, 5, TROCHUS]]), 1n, 0, NAMES);
  m.take(picture([[1, 11, 5, TROCHUS]]), 2n, 3000, NAMES);
  m.take(picture([[1, 12, 5, TROCHUS]]), 3n, 13000, NAMES);
  // still on its way 9.5 s on: it does not stand still before the next picture
  assert.ok(m.at(0, 22500).x < 12, `at ${m.at(0, 22500).x}`);
  assert.ok(m.busy(22500));
});

test("a_burst_of_pictures_does_not_shorten_the_ways", () => {
  // steady pictures 10 s apart, then two that come at once (the end of a catch-up, a stalled
  // connection), then steady again
  const m = new AnimalMotion();
  let t = 0, x = 10;
  for (let s = 1n; s <= 5n; s++, t += 10000) m.take(picture([[1, x++, 5, TROCHUS]]), s, t, NAMES);
  m.take(picture([[1, x++, 5, TROCHUS]]), 6n, t, NAMES);
  m.take(picture([[1, x++, 5, TROCHUS]]), 7n, t + 30, NAMES);
  t += 10000;
  m.take(picture([[1, x, 5, TROCHUS]]), 8n, t, NAMES);
  assert.ok(m.at(0, t + 9500).x < x, `at ${m.at(0, t + 9500).x}`);
});

test("the_ways_follow_a_faster_step", () => {
  // steps come every second: after a few pictures the ways take about a second
  const m = new AnimalMotion();
  let t = 0;
  for (let s = 1n; s <= 8n; s++, t += 1000) m.take(picture([[1, Number(s), 5, TROCHUS]]), s, t, NAMES);
  t -= 1000;
  assert.equal(m.at(0, t + 1100).x, 8);
});

test("the_heading_turns_along_the_way", () => {
  const m = new AnimalMotion();
  m.take(headed([[1, 10, 5, TROCHUS, 0]]), 1n, 0, NAMES);
  m.take(headed([[1, 10, 5, TROCHUS, Math.PI / 2]]), 2n, 10000, NAMES);
  assert.equal(m.at(0, 10000).heading, 0);
  assert.equal(m.at(0, 20000).heading, Math.fround(Math.PI / 2));
  const mid = m.at(0, 15000).heading;
  assert.ok(mid >= 0 && mid <= Math.PI / 2);
  // an animal that only turns keeps the picture moving
  assert.ok(m.busy(15000));
});

test("a_heading_turns_the_short_way_round", () => {
  const m = new AnimalMotion();
  m.take(headed([[1, 10, 5, TROCHUS, 0.1]]), 1n, 0, NAMES);
  m.take(headed([[1, 10, 5, TROCHUS, 2 * Math.PI - 0.1]]), 2n, 10000, NAMES);
  for (let t = 10000; t <= 20000; t += 500) {
    const h = m.at(0, t).heading;
    const off = Math.abs(Math.atan2(Math.sin(h), Math.cos(h)));
    assert.ok(off <= 0.1 + 1e-6, `heading ${h} at ${t}`);
  }
});

test("animals_do_not_all_turn_at_the_same_moment", () => {
  // twenty gliders each turning by one sixteenth of a turn: the moments their sprite's
  // sixteenth changes are spread over the way
  const m = new AnimalMotion();
  const step = (2 * Math.PI) / 16;
  const rows = (h) => Array.from({ length: 20 }, (_, k) => [k + 1, 10 + k, 5, TROCHUS, h]);
  m.take(headed(rows(0)), 1n, 0, NAMES);
  m.take(headed(rows(step)), 2n, 10000, NAMES);
  const moments = new Set();
  for (let i = 0; i < 20; i++) {
    for (let t = 10000; t <= 20000; t += 50) {
      if (Math.round(m.at(i, t).heading / step) === 1) {
        moments.add(t);
        break;
      }
    }
  }
  assert.ok(moments.size >= 10, `${moments.size} moments`);
});
