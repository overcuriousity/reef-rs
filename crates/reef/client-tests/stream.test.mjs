// The stream's connection rules: stream.js, with a stand-in socket and timer.
import { test } from "node:test";
import assert from "node:assert/strict";
import { deflateSync } from "node:zlib";

import { connect, goneSilent, SILENT_AFTER_MS } from "../client/js/stream.js";

test("a_live_connection_that_went_silent_is_given_up", () => {
  assert.equal(SILENT_AFTER_MS, 30000);
  assert.equal(goneSilent(true, 1000, 31000), false);
  assert.equal(goneSilent(true, 1000, 31001), true);
  // one that is not live yet is the reconnect's business
  assert.equal(goneSilent(false, 1000, 99000), false);
});
import { Tank, KINDS, FILMS, LIGHT } from "../client/js/protocol.js";

// Records the sockets opened and lets the test play the server.
function harness() {
  const sockets = [];
  const timers = [];
  const statuses = [];
  const errors = [];
  class FakeSocket {
    constructor(url) {
      this.url = url;
      this.closed = false;
      sockets.push(this);
    }
    close() {
      this.closed = true;
    }
  }
  const tank = new Tank();
  const conn = connect("ws://tank/stream", tank, {
    WebSocket: FakeSocket,
    setTimeout: (fn, ms) => timers.push({ fn, ms }),
    onStatus: (s, d) => statuses.push([s, d]),
    onError: (e) => errors.push(e),
  });
  return { sockets, timers, statuses, errors, tank, conn, last: () => sockets[sockets.length - 1] };
}

// Until `done()` holds, letting queued messages (and inflating) run. Bounded by time, not by
// turns of the loop: inflating runs on another thread and can take longer on a busy machine.
async function until(done) {
  const end = Date.now() + 5000;
  while (!done() && Date.now() < end) await new Promise((r) => setTimeout(r, 1));
  assert.ok(done(), "timed out");
}

const hello = (protocol = 10) =>
  JSON.stringify({
    t: "hello",
    protocol,
    cell_mm: 6,
    cfg: { length_cells: 2, depth_m: 0.3, seed: 7 },
    width: 2,
    height: 2,
    species: [],
    flow_full_m_s: 1,
    band_centres_nm: Array.from({ length: 16 }, (_, b) => 390 + 20 * b),
    band_full_umol: new Array(16).fill(10),
    scatter: 0.1,
    scatter_reach: 3,
  });

function picture(tag, step, bytes) {
  const z = deflateSync(bytes);
  const out = new Uint8Array(9 + z.length);
  out[0] = tag;
  new DataView(out.buffer).setBigUint64(1, BigInt(step), true);
  out.set(z, 9);
  return out.buffer;
}

// the kinds of the 2 × 2 tank: water, rock / water, sand; the front layer water over a bed
// two slots of the rock layer and two of the front layer: films of 4 × 16 bytes
const KINDS_BYTES = Uint8Array.from([0, 1, 0, 2, 0, 0, 2, 2]);
const ALL = [KINDS, FILMS, LIGHT];

function goLive(socket) {
  socket.onmessage({ data: hello() });
  socket.onmessage({ data: JSON.stringify({ t: "frame", step: 3, pictures: ALL }) });
  socket.onmessage({ data: picture(KINDS, 3, KINDS_BYTES) });
  socket.onmessage({ data: picture(FILMS, 3, new Uint8Array(64).fill(200)) });
  socket.onmessage({ data: picture(LIGHT, 3, new Uint8Array(64).fill(90)) });
}

test("pictures_are_inflated_into_the_tank_and_it_goes_live", async () => {
  const h = harness();
  assert.deepEqual(h.statuses[0], ["connecting", {}]);
  assert.equal(h.last().binaryType, "arraybuffer");
  goLive(h.last());
  await until(() => h.tank.ready);
  assert.deepEqual([...h.tank.kinds], [0, 1, 0, 2]);
  assert.equal(h.tank.films[0], 200);
  assert.equal(h.tank.light[63], 90);
  await until(() => h.statuses.some(([s]) => s === "live"));
});

test("a_lost_connection_is_tried_again_ever_later_up_to_30_s", async () => {
  const h = harness();
  const waits = [];
  for (let i = 0; i < 7; i++) {
    h.last().onclose({ code: 1006 });
    await until(() => h.timers.length === i + 1);
    waits.push(h.timers[i].ms);
    h.timers[i].fn();
  }
  assert.deepEqual(waits, [1000, 2000, 4000, 8000, 16000, 30000, 30000]);
  assert.equal(h.sockets.length, 8);
  assert.equal(h.statuses.filter(([s]) => s === "lost").length, 7);
});

test("the_delay_starts_again_once_live", async () => {
  const h = harness();
  for (let i = 0; i < 3; i++) {
    h.last().onclose({ code: 1006 });
    await until(() => h.timers.length === i + 1);
    h.timers[i].fn();
  }
  goLive(h.last());
  await until(() => h.statuses.some(([s]) => s === "live"));
  h.last().onclose({ code: 4001 });
  await until(() => h.timers.length === 4);
  assert.equal(h.timers[3].ms, 1000);
  // the last picture is still held while the connection is down
  assert.equal(h.tank.ready, true);
});

test("a_full_server_is_tried_again_after_the_time_it_names", async () => {
  const h = harness();
  h.last().onmessage({ data: JSON.stringify({ t: "full", retry_after_s: 30 }) });
  h.last().onclose({ code: 1013 });
  await until(() => h.timers.length === 1);
  assert.equal(h.timers[0].ms, 30000);
  assert.deepEqual(h.statuses[h.statuses.length - 1], ["full", { retryS: 30 }]);
});

test("another_protocol_is_never_tried_again", async () => {
  const h = harness();
  h.last().onmessage({ data: hello(3) });
  await until(() => h.last().closed);
  h.last().onclose({ code: 1005 });
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(h.statuses[h.statuses.length - 1], ["mismatch", { got: 3 }]);
  assert.equal(h.timers.length, 0);
  assert.equal(h.sockets.length, 1);
});

test("a_message_that_cannot_be_handled_is_reported", async () => {
  const h = harness();
  // not JSON: ignored quietly
  h.last().onmessage({ data: "not json" });
  // a hello without `width`: reported, and nothing of it kept
  const bad = JSON.parse(hello());
  delete bad.width;
  h.last().onmessage({ data: JSON.stringify(bad) });
  await until(() => h.errors.length > 0);
  assert.equal(h.errors.length, 1);
  assert.ok(h.errors[0] instanceof TypeError, `${h.errors[0]}`);
  assert.equal(h.tank.hello, null);
});

test("after_a_reconnect_it_is_live_only_with_a_fresh_frame_and_pictures", async () => {
  const h = harness();
  goLive(h.last());
  await until(() => h.statuses.some(([s]) => s === "live"));
  h.last().onclose({ code: 1006 });
  await until(() => h.timers.length === 1);
  h.timers[0].fn();
  const lastStatus = () => h.statuses[h.statuses.length - 1][0];
  const settle = () => new Promise((r) => setTimeout(r, 20));
  const ws = h.last();
  ws.onmessage({ data: hello() });
  await settle();
  // the old pictures are still held (and drawn, dimmed), but the page is not live
  assert.equal(h.tank.ready, true);
  assert.equal(lastStatus(), "connecting");
  ws.onmessage({ data: JSON.stringify({ t: "frame", step: 9, pictures: ALL }) });
  ws.onmessage({ data: picture(KINDS, 9, KINDS_BYTES) });
  ws.onmessage({ data: picture(FILMS, 9, new Uint8Array(64).fill(100)) });
  await until(() => h.tank.films[0] === 100);
  await settle();
  assert.equal(lastStatus(), "connecting");
  ws.onmessage({ data: picture(LIGHT, 9, new Uint8Array(64).fill(50)) });
  await until(() => lastStatus() === "live");
});

test("pictures_before_the_frame_do_not_make_it_live", async () => {
  const h = harness();
  const settle = () => new Promise((r) => setTimeout(r, 20));
  const ws = h.last();
  ws.onmessage({ data: hello() });
  ws.onmessage({ data: picture(KINDS, 3, KINDS_BYTES) });
  ws.onmessage({ data: picture(FILMS, 3, new Uint8Array(64).fill(200)) });
  ws.onmessage({ data: picture(LIGHT, 3, new Uint8Array(64).fill(90)) });
  await until(() => h.tank.films !== null && h.tank.light !== null);
  await settle();
  // both pictures are held, but no frame has come: nothing to draw from, not live
  assert.equal(h.tank.ready, false);
  assert.deepEqual(h.statuses.map(([s]) => s), ["connecting"]);
  ws.onmessage({ data: JSON.stringify({ t: "frame", step: 3, pictures: [] }) });
  await until(() => h.statuses.some(([s]) => s === "live"));
  assert.equal(h.tank.ready, true);
  assert.deepEqual(h.errors, []);
});

test("it_is_not_live_without_the_kinds", async () => {
  const h = harness();
  const settle = () => new Promise((r) => setTimeout(r, 20));
  const ws = h.last();
  ws.onmessage({ data: hello() });
  ws.onmessage({ data: JSON.stringify({ t: "frame", step: 3, pictures: [FILMS, LIGHT] }) });
  // films before any kinds fit nothing and are ignored
  ws.onmessage({ data: picture(FILMS, 3, new Uint8Array(64).fill(200)) });
  ws.onmessage({ data: picture(LIGHT, 3, new Uint8Array(64).fill(90)) });
  await until(() => h.tank.light !== null);
  await settle();
  assert.equal(h.tank.films, null);
  assert.deepEqual(h.statuses.map(([s]) => s), ["connecting"]);
  ws.onmessage({ data: JSON.stringify({ t: "frame", step: 4, pictures: ALL }) });
  ws.onmessage({ data: picture(KINDS, 4, KINDS_BYTES) });
  ws.onmessage({ data: picture(FILMS, 4, new Uint8Array(64).fill(200)) });
  await until(() => h.statuses.some(([s]) => s === "live"));
  assert.equal(h.tank.ready, true);
});

test("a_server_without_a_tank_is_said_and_the_connection_kept", async () => {
  const h = harness();
  h.last().onmessage({ data: JSON.stringify({ t: "hello", protocol: 10, mode: "NoTank" }) });
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(h.statuses[h.statuses.length - 1], ["none", {}]);
  assert.equal(h.last().closed, false);
  assert.equal(h.sockets.length, 1);
});
