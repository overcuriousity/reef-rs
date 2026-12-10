// The key: typed in beside the lock, kept in memory only, forgotten on a 401 (key.js).
import { test } from "node:test";
import assert from "node:assert/strict";

import { Key } from "../client/js/key.js";
import { FakeDocument, build, settle } from "./fakedom.mjs";

const KEY = "k".repeat(24);

function keyOn(answers) {
  const doc = new FakeDocument();
  const lock = build(doc, ["button", { "data-k": "lock" }]);
  const form = build(doc, ["form", { "data-k": "form", hidden: "" }, ["input", { "data-k": "input" }], ["button", { type: "submit" }],
    ["span", { "data-k": "result" }]]);
  doc.body.append(lock, form);
  const asked = [];
  const api = {
    get(path, key) {
      asked.push([path, key]);
      const a = answers.shift();
      return a instanceof Error || (a && a.status) ? Promise.reject(a) : Promise.resolve(a);
    },
  };
  const key = new Key(lock, form, api);
  let changes = 0;
  key.onChange = () => changes++;
  return { doc, lock, form, key, asked, changes: () => changes, result: () => form.querySelector('[data-k="result"]').textContent };
}

test("the_lock_opens_the_form", () => {
  const k = keyOn([]);
  assert.equal(k.form.hidden, true);
  k.lock.click();
  assert.equal(k.form.hidden, false);
});

test("an_accepted_key_is_kept_and_told", async () => {
  const k = keyOn([{ copies: [] }]);
  await k.key.use(KEY);
  assert.deepEqual(k.asked, [["api/restore", KEY]]);
  assert.equal(k.key.key, KEY);
  assert.equal(k.changes(), 1);
  assert.equal(k.form.hidden, true, "the form closes");
  assert.equal(k.lock.getAttribute("aria-pressed"), "true");
});

test("a_refused_key_is_not_kept", async () => {
  const k = keyOn([{ status: 401, text: "no" }]);
  await k.key.use(KEY);
  assert.equal(k.key.key, null);
  assert.equal(k.changes(), 0);
  assert.match(k.result(), /not accepted/);
});

test("the_lock_forgets_a_kept_key", async () => {
  const k = keyOn([{ copies: [] }]);
  await k.key.use(KEY);
  k.lock.click();
  assert.equal(k.key.key, null);
  assert.equal(k.changes(), 2);
  assert.equal(k.lock.getAttribute("aria-pressed"), "false");
});

test("a_401_later_forgets_the_key", async () => {
  const k = keyOn([{ copies: [] }]);
  await k.key.use(KEY);
  k.key.refused({ status: 401, text: "no" });
  assert.equal(k.key.key, null);
  assert.equal(k.changes(), 2);
});

test("the_answer_for_a_replaced_key_is_dropped", async () => {
  let release;
  const k = keyOn([new Promise((r) => (release = r)), { copies: [] }]);
  k.key.api.get = (path, key) => (key === "first-key-of-24-characters" ? new Promise((r) => (release = r)) : Promise.resolve({ copies: [] }));
  const first = k.key.use("first-key-of-24-characters");
  await k.key.use(KEY);
  release({ copies: [] });
  await first;
  await settle();
  assert.equal(k.key.key, KEY);
});

test("the_form_tells_when_it_opens_and_closes", async () => {
  const k = keyOn([{ copies: [] }]);
  const seen = [];
  k.key.onForm = (open) => seen.push(open);
  k.lock.click();
  await k.key.use(KEY);
  assert.deepEqual(seen, [true, false]);
});

test("a_401_shows_the_form_with_its_reason", async () => {
  const k = keyOn([{ copies: [] }]);
  await k.key.use(KEY);
  const seen = [];
  k.key.onForm = (open) => seen.push(open);
  k.key.refused({ status: 401, text: "" });
  assert.equal(k.key.key, null);
  assert.equal(k.form.hidden, false, "the keeper sees why the entries went");
  assert.notEqual(k.result(), "");
  assert.deepEqual(seen, [true]);
});

test("escape_closes_the_key_form_and_opening_focuses_input", () => {
  const k = keyOn([]);
  let focused = null;
  k.form.querySelector('[data-k="input"]').focus = () => (focused = "input");
  k.lock.focus = () => (focused = "lock");
  k.lock.click();
  assert.equal(k.form.hidden, false);
  assert.equal(focused, "input");
  k.doc.dispatch({ type: "keydown", key: "Escape" });
  assert.equal(k.form.hidden, true);
  assert.equal(focused, "lock");
});
