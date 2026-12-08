// Asking the server: api.js, with a stand-in fetch, clock and timer.
import { test } from "node:test";
import assert from "node:assert/strict";

import { Api, ApiError, QUESTIONS_PER_S, retryDelayMs } from "../client/js/api.js";

// A clock that moves only when a timer runs; `fetch` records when it was called.
function harness(answer = () => ({ ok: true, status: 200, text: async () => '{"a":1}' })) {
  let now = 0;
  const calls = [];
  const api = new Api("http://tank/sub/", {
    now: () => now,
    setTimeout: (fn, ms) => {
      // the timer fires when its time has come, never early
      queueMicrotask(() => {
        now += ms;
        fn();
      });
    },
    fetch: async (url, init) => {
      calls.push({ at: now, url: String(url), init });
      return answer(String(url), init);
    },
  });
  return { api, calls, advance: (ms) => (now += ms) };
}

test("questions_keep_to_two_a_second", async () => {
  assert.equal(QUESTIONS_PER_S, 2);
  const h = harness();
  const answers = await Promise.all(Array.from({ length: 7 }, (_, i) => h.api.get(`api/cell?x=${i}&y=0`)));
  assert.equal(answers.length, 7);
  assert.deepEqual(answers[0], { a: 1 });
  // in the order asked
  assert.deepEqual(h.calls.map((c) => c.url), Array.from({ length: 7 }, (_, i) => `http://tank/sub/api/cell?x=${i}&y=0`));
  // no three within any one second
  for (let i = 2; i < h.calls.length; i++) {
    assert.ok(h.calls[i].at - h.calls[i - 2].at > 1000, `${h.calls.map((c) => c.at)}`);
  }
  // the first two go at once
  assert.equal(h.calls[0].at, 0);
  assert.equal(h.calls[1].at, 0);
});

test("a_question_after_a_quiet_time_goes_at_once", async () => {
  const h = harness();
  await h.api.get("api/equipment");
  await h.api.get("api/equipment");
  h.advance(5000);
  await h.api.get("api/equipment");
  await h.api.get("api/equipment");
  assert.deepEqual(h.calls.map((c) => c.at), [0, 0, 5000, 5000]);
  await h.api.get("api/equipment");
  assert.ok(h.calls[4].at > 6000);
});

test("a_failed_question_does_not_stop_the_next", async () => {
  let n = 0;
  const h = harness(() => {
    n++;
    if (n === 1) return { ok: false, status: 429, text: async () => '{"error":"too many questions"}' };
    if (n === 2) throw new TypeError("network down");
    if (n === 3) return { ok: false, status: 502, text: async () => "<html>bad gateway</html>" };
    if (n === 4) return { ok: true, status: 200, text: async () => "not json" };
    return { ok: true, status: 200, text: async () => '{"fine":true}' };
  });
  await assert.rejects(h.api.get("api/a"), (e) => e instanceof ApiError && e.status === 429 && e.text === "too many questions" &&
    e.message === "too many questions (status 429)");
  await assert.rejects(h.api.get("api/b"), (e) => e instanceof ApiError && e.status === 0 && e.text === "network down");
  await assert.rejects(h.api.get("api/c"), (e) => e.status === 502 && e.text === "<html>bad gateway</html>");
  await assert.rejects(h.api.get("api/d"), (e) => e instanceof ApiError && e.status === 200);
  assert.deepEqual(await h.api.get("api/e"), { fine: true });
  // failures count against the budget like any question
  for (let i = 2; i < h.calls.length; i++) assert.ok(h.calls[i].at - h.calls[i - 2].at > 1000);
});

test("a_repeated_question_backs_off_after_failures", () => {
  assert.equal(retryDelayMs(1000, 0), 1000);
  assert.deepEqual([1, 2, 3, 4, 5, 6, 50].map((n) => retryDelayMs(1000, n)), [2000, 4000, 8000, 16000, 30000, 30000, 30000]);
  // never sooner than the server asked
  assert.equal(retryDelayMs(1000, 1, 10), 10000);
  assert.equal(retryDelayMs(1000, 1, 1), 2000);
  assert.equal(retryDelayMs(1000, 0, 5), 5000);
});

test("a_command_carries_the_key_as_bearer", async () => {
  const h = harness(() => ({ ok: true, status: 202, text: async () => '{"days":2}' }));
  assert.deepEqual(await h.api.post("api/fast-forward", { days: 2 }, "s3cret"), { days: 2 });
  const { url, init } = h.calls[0];
  assert.equal(url, "http://tank/sub/api/fast-forward");
  assert.equal(init.method, "POST");
  assert.equal(init.headers.Authorization, "Bearer s3cret");
  assert.equal(init.headers["Content-Type"], "application/json");
  assert.equal(init.body, '{"days":2}');
  // the key is in no url
  assert.ok(!url.includes("s3cret"));
  // a refusal carries the status and the server's words
  const refused = harness(() => ({ ok: false, status: 401, text: async () => '{"error":"wrong key"}' }));
  await assert.rejects(refused.api.post("api/command", { Feed: { grams: 1 } }, "x"),
    (e) => e instanceof ApiError && e.status === 401 && e.text === "wrong key");
  // questions are not sent a key
  await h.api.get("api/copies");
  assert.equal(h.calls[1].init.headers, undefined);
});

test("the_fit_brings_the_snapped_place_and_the_frags_cells", async () => {
  const answer = {
    snapped: { layer: "front", x: 40, y: 80 },
    cells: [[40, 80], [41, 80]],
    stalks: [{ steps: [[41, 80], [41, 79]], angle: 0.1 }],
    tips: [],
    can_place: true,
    reason: null,
    light: "ok",
    flow: "too little",
  };
  const h = harness(() => ({ ok: true, status: 200, text: async () => JSON.stringify(answer) }));
  const fit = await h.api.fit("pulsing_xenia", 1, 38, 77);
  assert.equal(h.calls[0].url, "http://tank/sub/api/species/pulsing_xenia/fit?layer=front&x=38&y=77");
  assert.deepEqual(fit, answer);
  await h.api.fit("pocillopora_damicornis", "rock", 3, 4);
  assert.equal(h.calls[1].url, "http://tank/sub/api/species/pocillopora_damicornis/fit?layer=rock&x=3&y=4");
  // nothing near: no snap, and empty lists
  const none = harness(() => ({
    ok: true,
    status: 200,
    text: async () => '{"snapped":null,"cells":[],"stalks":[],"tips":[],"can_place":false,"reason":"no rock"}',
  }));
  const f = await none.api.fit("pulsing_xenia", 0, 1, 1);
  assert.deepEqual([f.snapped, f.cells, f.stalks, f.tips, f.can_place, f.reason], [null, [], [], [], false, "no rock"]);
});

test("the_places_of_a_species_are_asked_once", async () => {
  const h = harness(() => ({ ok: true, status: 200, text: async () => '{"rock":[1,2,5],"front":[3,4,9]}' }));
  assert.deepEqual(await h.api.places("pocillopora_damicornis"), { rock: [1, 2, 5], front: [3, 4, 9] });
  assert.equal(h.calls[0].url, "http://tank/sub/api/species/pocillopora_damicornis/places");
  const bare = harness(() => ({ ok: true, status: 200, text: async () => "{}" }));
  assert.deepEqual(await bare.api.places("pulsing_xenia"), { rock: [], front: [] });
});

test("cutting_a_stalk_is_a_key_holders_command", async () => {
  const h = harness(() => ({ ok: true, status: 200, text: async () => '{"step":7,"saved":true}' }));
  assert.deepEqual(await h.api.cutStalk(12, 2, "s3cret"), { step: 7, saved: true });
  const { url, init } = h.calls[0];
  assert.equal(url, "http://tank/sub/api/command");
  assert.equal(init.method, "POST");
  assert.equal(init.headers.Authorization, "Bearer s3cret");
  assert.deepEqual(JSON.parse(init.body), { CutStalk: { id: 12, stalk: 2 } });
  const refused = harness(() => ({ ok: false, status: 422, text: async () => '{"error":"colony 12 has no stalk 2"}' }));
  await assert.rejects(refused.api.cutStalk(12, 2, "s3cret"), (e) => e instanceof ApiError && e.status === 422);
});

test("a_failed_change_says_whether_anything_was_changed", async () => {
  const { failureText } = await import("../client/js/api.js");
  // the server refused: nothing was touched
  assert.equal(failureText({ status: 409, text: "the aquarium is being replaced" }),
    "the aquarium is being replaced; nothing was changed");
  assert.equal(failureText({ status: 400, text: "this is not a tank file" }), "this is not a tank file; nothing was changed");
  // no answer, or the server failed half way: the old aquarium may already be archived
  assert.equal(failureText({ status: 0, text: "no answer" }), "no answer; it may have been done in part: see the state and the list");
  assert.equal(failureText({ status: 500, text: "cannot save" }), "cannot save; it may have been done in part: see the state and the list");
  assert.equal(failureText(new Error("boom")), "boom; it may have been done in part: see the state and the list");
});
