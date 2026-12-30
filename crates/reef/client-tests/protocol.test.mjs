// Reading the stream: protocol.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import { Tank, PerTank, ProtocolMismatch, parsePictureHeader, withoutGain, KINDS, FILMS, LIGHT, ANIMALS, FOOD, GLASS } from "../client/js/protocol.js";
import { Pan } from "../client/js/fit.js";

// A tank of 2 × 2 cells: water, rock / water, sand (its kinds come as a picture).
function hello(over = {}) {
  return JSON.stringify({
    t: "hello",
    protocol: 15,
    cell_mm: 6,
    glass_tile: 4,
    cfg: { length_cells: 2, depth_m: 0.3, seed: 7 },
    width: 2,
    height: 2,
    species: [],
    flow_full_m_s: 1,
    band_centres_nm: Array.from({ length: 16 }, (_, b) => 390 + 20 * b),
    band_full_umol: new Array(16).fill(10),
    scatter: 0.1,
    scatter_reach: 3,
    ...over,
  });
}
const frame = (step) => JSON.stringify({ t: "frame", step, pictures: [KINDS, FILMS, LIGHT] });
// the rock layer's kinds, then the front layer's (water over a bed)
const kinds = (rock = [0, 1, 0, 2]) => Uint8Array.from([...rock, 0, 0, 2, 2]);
// films for `slots` slots of the rock layer, then the front layer's two (its bed)
const films = (slots = 2) => new Uint8Array((slots + 2) * 16).fill(255);
const light = () => new Uint8Array(4 * 16).fill(100);

test("hello_then_frame_then_pictures_make_it_ready", () => {
  const tank = new Tank();
  assert.equal(tank.ready, false);
  assert.equal(tank.onText(hello()), "hello");
  assert.equal(tank.ready, false);
  assert.equal(tank.onText(frame(5)), "frame");
  assert.equal(tank.frame.step, 5);
  assert.equal(tank.onPicture(KINDS, 5n, kinds()), true);
  assert.equal(tank.ready, false);
  assert.equal(tank.onPicture(FILMS, 5n, films()), true);
  assert.equal(tank.ready, false);
  assert.equal(tank.onPicture(LIGHT, 5n, light()), true);
  assert.equal(tank.ready, true);
  assert.equal(tank.onText(JSON.stringify({ t: "full", retry_after_s: 30 })), "other");
  assert.equal(tank.other.retry_after_s, 30);
});

test("another_protocol_is_refused", () => {
  const tank = new Tank();
  assert.throws(() => tank.onText(hello({ protocol: 4 })), (e) => e instanceof ProtocolMismatch && e.got === 4);
  // protocol 2 had cells of 3 mm and no `cell_mm`
  assert.throws(() => tank.onText(hello({ protocol: 2 })), (e) => e instanceof ProtocolMismatch && e.got === 2);
  assert.equal(tank.hello, null);
});

test("a_protocol_3_hello_is_refused", () => {
  // protocol 3 carried the kinds in hello and said `films` and `light` in each frame
  const tank = new Tank();
  const old = hello({ protocol: 3, kinds: [0, 1, 0, 2] });
  assert.throws(() => tank.onText(old), (e) => e instanceof ProtocolMismatch && e.got === 3);
  assert.equal(tank.hello, null);
});

test("a_picture_of_the_wrong_size_is_ignored", () => {
  const tank = new Tank();
  // before hello nothing fits
  assert.equal(tank.onPicture(LIGHT, 0n, light()), false);
  assert.equal(tank.onPicture(KINDS, 0n, kinds()), false);
  tank.onText(hello());
  tank.onText(frame(0));
  // the kinds of one layer only
  assert.equal(tank.onPicture(KINDS, 0n, Uint8Array.from([0, 1, 0, 2])), false);
  assert.equal(tank.kinds, null);
  // films before any kinds fit nothing
  assert.equal(tank.onPicture(FILMS, 0n, films()), false);
  tank.onPicture(KINDS, 0n, kinds());
  assert.equal(tank.onPicture(FILMS, 0n, new Uint8Array(3 * 16)), false);
  // the rock layer's slots alone, without the front layer's, fit nothing either
  assert.equal(tank.onPicture(FILMS, 0n, new Uint8Array(2 * 16)), false);
  assert.equal(tank.onPicture(LIGHT, 0n, new Uint8Array(4 * 16 - 1)), false);
  assert.equal(tank.onPicture(9, 0n, light()), false);
  assert.equal(tank.films, null);
  assert.equal(tank.light, null);
});

test("an_older_picture_is_kept", () => {
  const tank = new Tank();
  tank.onText(hello());
  tank.onText(frame(100));
  const l = light();
  assert.equal(tank.onPicture(LIGHT, 40n, l), true);
  assert.equal(tank.light, l);
});

test("the_header_is_read_little_endian", () => {
  const buf = new ArrayBuffer(12);
  const b = new Uint8Array(buf);
  b[0] = 2;
  // 0x0102030405060708 little-endian
  [8, 7, 6, 5, 4, 3, 2, 1].forEach((v, i) => (b[1 + i] = v));
  b[9] = 0x78;
  b[10] = 0x9c;
  b[11] = 0x03;
  const p = parsePictureHeader(buf);
  assert.equal(p.tag, 2);
  assert.equal(p.step, 0x0102030405060708n);
  assert.deepEqual([...p.body], [0x78, 0x9c, 0x03]);
  assert.throws(() => parsePictureHeader(new ArrayBuffer(8)));
});

test("slots_count_the_cells_that_are_not_water", () => {
  const tank = new Tank();
  tank.onText(hello());
  tank.onPicture(KINDS, 0n, kinds());
  assert.deepEqual([...tank.slotOfCell], [-1, 0, -1, 1]);
  assert.deepEqual([...tank.kinds], [0, 1, 0, 2]);
  assert.deepEqual([...tank.frontKinds], [0, 0, 2, 2]);
});

test("kinds_renumber_the_films_slots", () => {
  const tank = new Tank();
  tank.onText(hello());
  tank.onText(frame(1));
  tank.onPicture(KINDS, 1n, kinds());
  tank.onPicture(FILMS, 1n, films());
  tank.onPicture(LIGHT, 1n, light());
  assert.equal(tank.ready, true);
  // the same kinds again (as after a reconnect): the same array, the films stay
  const held = tank.kinds;
  tank.onPicture(KINDS, 2n, kinds());
  assert.equal(tank.kinds, held);
  assert.equal(tank.ready, true);
  // the water cell at (0, 0) became rock: three slots, numbered anew; the old films no
  // longer fit and are dropped until films of three slots come
  assert.equal(tank.onPicture(KINDS, 3n, kinds([1, 1, 0, 2])), true);
  assert.deepEqual([...tank.slotOfCell], [0, 1, -1, 2]);
  assert.equal(tank.slots, 3 + 2);
  assert.equal(tank.films, null);
  assert.equal(tank.ready, false);
  assert.equal(tank.onPicture(FILMS, 3n, films(3)), true);
  assert.equal(tank.ready, true);
  // the front layer's bed changed alone: its slots are numbered anew too
  assert.equal(tank.onPicture(KINDS, 4n, Uint8Array.from([1, 1, 0, 2, 0, 2, 2, 2])), true);
  assert.equal(tank.slots, 3 + 3);
  assert.equal(tank.films, null);
});

test("films_that_do_not_fit_the_kinds_are_ignored", () => {
  const tank = new Tank();
  tank.onText(hello());
  tank.onPicture(KINDS, 1n, kinds([1, 1, 0, 2]));
  // films of two slots for kinds of three
  assert.equal(tank.onPicture(FILMS, 1n, films(2)), false);
  assert.equal(tank.films, null);
  const f = films(3);
  assert.equal(tank.onPicture(FILMS, 1n, f), true);
  assert.equal(tank.films, f);
  // fewer slots again: the three-slot films go, and do not come back
  tank.onPicture(KINDS, 2n, kinds());
  assert.equal(tank.onPicture(FILMS, 2n, films(3)), false);
  assert.equal(tank.films, null);
});

test("a_reconnect_to_the_same_tank_keeps_the_pictures", () => {
  const tank = new Tank();
  tank.onText(hello());
  tank.onText(frame(1));
  tank.onPicture(KINDS, 1n, kinds());
  tank.onPicture(FILMS, 1n, films());
  tank.onPicture(LIGHT, 1n, light());
  tank.onText(hello());
  assert.equal(tank.ready, true);
  // another size drops them
  tank.onText(hello({ width: 4, height: 1 }));
  assert.equal(tank.ready, false);
  assert.equal(tank.light, null);
  assert.equal(tank.kinds, null);
});

test("another_lamp_or_light_parameters_drop_the_pictures", () => {
  const changes = [
    { band_full_umol: new Array(16).fill(11) },
    { band_centres_nm: Array.from({ length: 16 }, (_, b) => 395 + 20 * b) },
    { scatter: 0.2 },
    { scatter_reach: 4 },
  ];
  for (const change of changes) {
    const tank = new Tank();
    tank.onText(hello());
    tank.onText(frame(1));
    tank.onPicture(KINDS, 1n, kinds());
    tank.onPicture(FILMS, 1n, films());
    tank.onPicture(LIGHT, 1n, light());
    tank.onText(hello(change));
    assert.equal(tank.ready, false, JSON.stringify(change));
  }
});

test("a_malformed_hello_changes_nothing", () => {
  const tank = new Tank();
  tank.onText(hello());
  const before = tank.hello;
  const bad = JSON.parse(hello());
  delete bad.width;
  assert.throws(() => tank.onText(JSON.stringify(bad)), TypeError);
  assert.equal(tank.hello, before);
});

test("what_is_shown_of_a_tank_is_kept_over_a_reconnect_and_dropped_for_another_tank", () => {
  // as main.js keeps them: where the view is along the tank, and the lamp's channels
  let made = 0;
  const shown = new PerTank(() => {
    made++;
    return { pan: new Pan(400), lamp: null };
  });
  const first = shown.of(JSON.parse(hello()));
  assert.equal(made, 1);
  first.pan.drag(-60);
  first.pan.tick(1);
  first.lamp = ["violet", "white"];
  const offset = first.pan.offset;
  const direction = first.pan.direction;
  // a reconnect: hello again, a new object with the same content
  const again = shown.of(JSON.parse(hello()));
  assert.equal(again, first);
  assert.equal(made, 1);
  assert.equal(again.pan.offset, offset);
  assert.equal(again.pan.direction, direction);
  assert.deepEqual(again.lamp, ["violet", "white"]);
  // another tank, each way a tank can differ: everything anew
  const others = [
    { width: 4, height: 1 },
    { band_full_umol: new Array(16).fill(11) },
    { band_centres_nm: Array.from({ length: 16 }, (_, b) => 395 + 20 * b) },
    { scatter: 0.2 },
    { scatter_reach: 4 },
    { cfg: { length_cells: 2, depth_m: 0.3, seed: 8 } },
    { lamp_channels: ["blue"] },
  ];
  for (const [i, change] of others.entries()) {
    // each against the first tank, so that every difference is seen on its own
    const base = shown.of(JSON.parse(hello()));
    assert.equal(made, 1 + 2 * i, "the first tank again");
    base.pan.drag(-5);
    const other = shown.of(JSON.parse(hello(change)));
    assert.notEqual(other, base, JSON.stringify(change));
    assert.equal(made, 2 + 2 * i, JSON.stringify(change));
    assert.equal(other.pan.offset, 200);
    assert.equal(other.lamp, null);
  }
});

test("another_seed_or_lamp_drops_the_pictures_too", () => {
  // the same notion of the same tank as PerTank's: an old picture is never drawn in the
  // scene of a new tank
  const changes = [{ cfg: { length_cells: 2, depth_m: 0.3, seed: 8 } }, { lamp_channels: ["blue"] }];
  for (const change of changes) {
    const tank = new Tank();
    tank.onText(hello());
    tank.onText(frame(1));
    tank.onPicture(KINDS, 1n, kinds());
    tank.onPicture(FILMS, 1n, films());
    tank.onPicture(LIGHT, 1n, light());
    tank.onText(hello(change));
    assert.equal(tank.ready, false, JSON.stringify(change));
    assert.equal(tank.frame, null);
  }
  // the same lamp, named again, keeps them
  const tank = new Tank();
  tank.onText(hello({ lamp_channels: ["blue", "white"] }));
  tank.onText(frame(1));
  tank.onPicture(KINDS, 1n, kinds());
  tank.onPicture(FILMS, 1n, films());
  tank.onPicture(LIGHT, 1n, light());
  tank.onText(hello({ lamp_channels: ["blue", "white"] }));
  assert.equal(tank.ready, true);
});

test("a_server_without_a_tank_is_none", () => {
  const tank = new Tank();
  tank.onText(hello());
  assert.equal(tank.none, false);
  assert.equal(tank.onText(JSON.stringify({ t: "hello", protocol: 15, mode: "NoTank" })), "none");
  assert.equal(tank.none, true);
  assert.equal(tank.hello, null, "nothing of the tank before is held");
  assert.equal(tank.ready, false);
  // a tank has come
  assert.equal(tank.onText(hello()), "hello");
  assert.equal(tank.none, false);
  // another protocol is refused before anything else is read
  assert.throws(() => tank.onText(JSON.stringify({ t: "hello", protocol: 4, mode: "NoTank" })), ProtocolMismatch);
});

test("a_protocol_5_hello_is_refused", () => {
  // protocol 5 sent the flow of the rock layer in two dimensions and stalks as columns
  const tank = new Tank();
  assert.throws(() => tank.onText(hello({ protocol: 5 })), (e) => e instanceof ProtocolMismatch && e.got === 5);
  assert.equal(tank.hello, null);
});

test("a_light_picture_is_read_with_the_gain_of_its_frame", () => {
  const tank = new Tank();
  tank.onText(hello());
  // a dim picture at gain 50: the bytes as sent are kept, and the light without the gain
  tank.onText(JSON.stringify({ t: "frame", step: 1, pictures: [LIGHT], light_gain: 50 }));
  const sent = new Uint8Array(4 * 16).fill(100);
  sent[0] = 255;
  sent[1] = 0;
  assert.equal(tank.onPicture(LIGHT, 1n, sent), true);
  assert.equal(tank.lightSent, sent);
  assert.equal(tank.lightGain, 50);
  assert.deepEqual([tank.light[0], tank.light[1], tank.light[2]], [5, 0, 2]);
  // a later frame without a light keeps both
  tank.onText(JSON.stringify({ t: "frame", step: 2, pictures: [], light_gain: 50 }));
  assert.equal(tank.lightGain, 50);
  assert.equal(tank.lightSent, sent);
  // by day, gain 1: the light is the picture itself
  tank.onText(JSON.stringify({ t: "frame", step: 3, pictures: [LIGHT], light_gain: 1 }));
  const day = new Uint8Array(4 * 16).fill(200);
  tank.onPicture(LIGHT, 3n, day);
  assert.equal(tank.light, day);
  assert.equal(tank.lightGain, 1);
  // a frame without the field counts as gain 1
  tank.onText(JSON.stringify({ t: "frame", step: 4, pictures: [LIGHT] }));
  tank.onPicture(LIGHT, 4n, sent);
  assert.equal(tank.light, sent);
  assert.deepEqual([...withoutGain(Uint8Array.from([255, 128, 3]), 2.5)], [102, 51, 1]);
});

test("the_animals_picture_is_kept_and_a_bad_one_ignored", () => {
  const tank = new Tank();
  // nothing kept before hello
  assert.equal(tank.onPicture(ANIMALS, 1n, new Uint8Array(4)), false);
  tank.onText(hello());
  const one = new Uint8Array(4 + 12 + 4 + 4);
  one[0] = 1;
  one[4] = 9; // id 9
  assert.equal(tank.onPicture(ANIMALS, 1n, one), true);
  assert.deepEqual([tank.animals.n, tank.animals.id[0]], [1, 9]);
  assert.equal(tank.onPicture(ANIMALS, 2n, one.subarray(0, 10)), false);
  assert.equal(tank.animals.n, 1, "kept as it was");
  // another tank drops them
  tank.onText(hello({ cfg: { length_cells: 2, depth_m: 0.3, seed: 8 } }));
  assert.equal(tank.animals, null);
});

test("the_glass_picture_is_one_entry_per_tile_and_a_bad_one_ignored", () => {
  const tank = new Tank();
  assert.equal(tank.onPicture(GLASS, 1n, new Uint8Array(16)), false, "nothing before hello");
  tank.onText(hello());
  // 2 x 2 cells with tiles of 4: one tile
  const one = new Uint8Array(16).fill(200);
  assert.equal(tank.onPicture(GLASS, 1n, one), true);
  assert.equal(tank.glass, one);
  assert.deepEqual([tank.glassTilesWide, tank.glassTilesHigh], [1, 1]);
  assert.equal(tank.onPicture(GLASS, 2n, new Uint8Array(32)), false);
  assert.equal(tank.glass, one, "kept as it was");
  tank.onText(hello({ cfg: { length_cells: 2, depth_m: 0.3, seed: 8 } }));
  assert.equal(tank.glass, null, "another tank drops it");
  // a tank of 9 x 5 cells has 3 x 2 tiles
  tank.onText(hello({ width: 9, height: 5, cfg: { length_cells: 9, depth_m: 0.3, seed: 8 } }));
  assert.equal(tank.onPicture(GLASS, 3n, new Uint8Array(6 * 16).fill(255)), true);
});

test("the_polyps_picture_is_decoded_into_records", async () => {
  const { POLYPS } = await import("../client/js/protocol.js");
  assert.equal(POLYPS, 9);
  const tank = new Tank();
  assert.equal(tank.onPicture(POLYPS, 1n, new Uint8Array(4)), false, "nothing before hello");
  tank.onText(hello());
  // two polyps of 16 bytes each
  const bytes = new Uint8Array(4 + 32);
  const dv = new DataView(bytes.buffer);
  dv.setUint32(0, 2, true);
  dv.setUint32(4, 77, true);
  dv.setUint16(8, 12, true);
  dv.setUint16(10, 30, true);
  bytes.set([1, 2, 64, 255, 128, 9, 3, 0], 12); // front, adult, a quarter turn right, open, half its symbionts, 9 cells, creeping and stinging
  dv.setUint32(20, 78, true);
  dv.setUint16(24, 5, true);
  dv.setUint16(26, 6, true);
  bytes.set([0, 0, 0xc1, 0, 0, 1, 0, 0], 28); // rock, a piece, turned left (-63), closed
  assert.equal(tank.onPicture(POLYPS, 1n, bytes), true);
  const [a, b] = tank.polyps;
  assert.equal(tank.polyps.length, 2);
  assert.deepEqual([a.id, a.x, a.y, a.layer, a.stage, a.cells, a.creeping, a.stinging], [77, 12, 30, 1, 2, 9, true, true]);
  assert.ok(Math.abs(a.normal - (64 * Math.PI) / 127) < 1e-9);
  assert.equal(a.ext, 1);
  assert.ok(Math.abs(a.sym - 128 / 255) < 1e-9);
  assert.deepEqual([b.id, b.x, b.y, b.layer, b.stage, b.ext, b.creeping, b.stinging], [78, 5, 6, 0, 0, 0, false, false]);
  assert.ok(b.normal < 0, "a signed angle");
  // a picture of the wrong length is ignored, the last kept
  assert.equal(tank.onPicture(POLYPS, 2n, bytes.subarray(0, 30)), false);
  assert.equal(tank.polyps.length, 2);
  // none at all is an empty list
  assert.equal(tank.onPicture(POLYPS, 3n, new Uint8Array(4)), true);
  assert.deepEqual(tank.polyps, []);
  tank.onPicture(POLYPS, 4n, bytes);
  tank.onText(hello({ cfg: { length_cells: 2, depth_m: 0.3, seed: 8 } }));
  assert.equal(tank.polyps, null, "another tank drops them");
});

test("the_food_picture_is_kept_and_a_bad_one_ignored", () => {
  const tank = new Tank();
  tank.onText(hello());
  assert.equal(tank.onPicture(FOOD, 1n, Uint8Array.from([144, 1, 0, 0, 0, 0])), true);
  assert.deepEqual([tank.food.ring, tank.food.n], [40, 0]);
  assert.equal(tank.onPicture(FOOD, 2n, new Uint8Array(3)), false);
  assert.equal(tank.food.ring, 40);
});
