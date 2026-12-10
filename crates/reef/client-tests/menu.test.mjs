// When the menu and the hover text are to be seen: menu.js's Fading, with a stand-in timer.
import { test } from "node:test";
import assert from "node:assert/strict";

import { Fading, FADE_IN_MS, FADE_OUT_MS, HIDE_AFTER_MS } from "../client/js/menu.js";

// Timers that run when the test moves the time on.
function harness() {
  let now = 0;
  let next = 1;
  const timers = new Map();
  const seen = [];
  const fading = new Fading({
    onChange: (visible) => seen.push([now, visible]),
    setTimeout: (fn, ms) => {
      timers.set(next, { at: now + ms, fn });
      return next++;
    },
    clearTimeout: (id) => timers.delete(id),
  });
  const pass = (ms) => {
    const end = now + ms;
    for (;;) {
      const due = [...timers].filter(([, t]) => t.at <= end).sort((a, b) => a[1].at - b[1].at)[0];
      if (!due) break;
      timers.delete(due[0]);
      now = due[1].at;
      due[1].fn();
    }
    now = end;
  };
  return { fading, seen, pass, timers };
}

test("the_times_are_the_briefs", () => {
  assert.equal(FADE_IN_MS, 200);
  assert.equal(HIDE_AFTER_MS, 3000);
  assert.ok(FADE_OUT_MS > 0 && FADE_OUT_MS <= 1000);
});

test("it_is_not_seen_at_rest", () => {
  const h = harness();
  assert.equal(h.fading.visible, false);
  h.pass(60_000);
  assert.deepEqual(h.seen, []);
});

test("a_movement_shows_it_for_three_seconds", () => {
  const h = harness();
  h.fading.stir();
  assert.equal(h.fading.visible, true);
  h.pass(2999);
  assert.equal(h.fading.visible, true);
  h.pass(1);
  assert.equal(h.fading.visible, false);
  assert.deepEqual(h.seen, [[0, true], [3000, false]]);
});

test("every_movement_starts_the_three_seconds_again", () => {
  const h = harness();
  h.fading.stir();
  h.pass(2000);
  h.fading.stir();
  h.pass(2999);
  assert.equal(h.fading.visible, true);
  h.pass(1);
  assert.equal(h.fading.visible, false);
  // told once each way, and one timer at most at a time
  assert.deepEqual(h.seen, [[0, true], [5000, false]]);
  assert.equal(h.timers.size, 0);
});

test("an_open_panel_or_the_pointer_over_it_keeps_it", () => {
  const h = harness();
  h.fading.stir();
  h.fading.hold("panel", true);
  h.pass(60_000);
  assert.equal(h.fading.visible, true);
  h.fading.hold("over", true);
  h.fading.hold("panel", false);
  h.pass(60_000);
  assert.equal(h.fading.visible, true);
  // let go: three seconds from then
  h.fading.hold("over", false);
  h.pass(2999);
  assert.equal(h.fading.visible, true);
  h.pass(1);
  assert.equal(h.fading.visible, false);
  // holding shows it, too (a panel opened by the keyboard)
  h.fading.hold("panel", true);
  assert.equal(h.fading.visible, true);
  // letting go of what was not held changes nothing
  const idle = harness();
  idle.fading.hold("over", false);
  assert.equal(idle.fading.visible, false);
  assert.deepEqual(idle.seen, []);
});

// ---- which entries the menu shows ----

import { Menu, KEEPER_ENTRIES, entriesShown } from "../client/js/menu.js";
import { FakeDocument, build } from "./fakedom.mjs";

test("a_visitor_sees_only_what_is_read", () => {
  assert.deepEqual(entriesShown({ keyed: false, noTank: false }), ["readouts", "layers", "species", "shop"]);
  assert.deepEqual(entriesShown({ keyed: false, noTank: true }), ["readouts", "layers", "species"]);
});

test("the_key_holder_sees_the_keepers_entries", () => {
  assert.deepEqual(KEEPER_ENTRIES, ["care", "lamp", "fastforward", "aquarium"]);
  assert.deepEqual(entriesShown({ keyed: true, noTank: false }), ["readouts", "layers", "species", "shop", ...KEEPER_ENTRIES]);
  assert.deepEqual(entriesShown({ keyed: true, noTank: true }), ["readouts", "layers", "species", "aquarium"]);
});

function menuOn({ before = null } = {}) {
  const doc = new FakeDocument();
  // a listener of the page's that was there before the menu (as the coral's selection is)
  if (before) doc.addEventListener("keydown", before);
  doc.documentElement = { style: { setProperty() {} } };
  const names = ["readouts", "layers", "species", "shop", ...KEEPER_ENTRIES];
  const nav = build(doc, ["nav", { id: "menu" }, ...names.map((n) => ["button", { "data-panel": n }, n])]);
  doc.body.append(nav);
  for (const n of names) doc.body.append(build(doc, ["section", { id: n, hidden: "" }]));
  const toggled = [];
  const menu = new Menu(doc, nav, { onToggle: (name, open) => toggled.push([name, open]) });
  const button = (n) => nav.querySelector(`button[data-panel="${n}"]`);
  return { doc, nav, menu, button, toggled };
}

test("hidden_entries_are_not_offered", () => {
  const m = menuOn();
  m.menu.setShown(entriesShown({ keyed: false, noTank: false }));
  assert.equal(m.button("readouts").hidden, false);
  for (const n of KEEPER_ENTRIES) assert.equal(m.button(n).hidden, true, n);
  m.menu.setShown(entriesShown({ keyed: true, noTank: false }));
  for (const n of KEEPER_ENTRIES) assert.equal(m.button(n).hidden, false, n);
});

test("an_open_panel_whose_entry_goes_is_closed", () => {
  const m = menuOn();
  m.menu.setShown(entriesShown({ keyed: true, noTank: false }));
  m.button("care").click();
  assert.equal(m.doc.getElementById("care").hidden, false);
  m.menu.setShown(entriesShown({ keyed: false, noTank: false }));
  assert.equal(m.doc.getElementById("care").hidden, true);
  assert.deepEqual(m.toggled, [["care", true], ["care", false]]);
  assert.equal(m.menu.open, null);
  // an open panel that stays is left open
  m.button("readouts").click();
  m.menu.setShown(entriesShown({ keyed: false, noTank: true }));
  assert.equal(m.doc.getElementById("readouts").hidden, false);
});

test("escape_closes_the_open_panel_and_nothing_else", () => {
  const others = [];
  const m = menuOn({ before: (e) => others.push(e.key) });
  m.button("readouts").focus = () => {};
  m.button("readouts").click();
  m.doc.dispatch({ type: "keydown", key: "Escape" });
  assert.equal(m.doc.getElementById("readouts").hidden, true);
  assert.deepEqual(others, [], "the panel's Escape is the panel's only");
  // with no panel open, Escape goes on to the others
  m.doc.dispatch({ type: "keydown", key: "Escape" });
  assert.deepEqual(others, ["Escape"]);
});
