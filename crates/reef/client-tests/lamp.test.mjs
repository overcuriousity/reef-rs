// The Lamp panel (lamp.js): the lamp's strength.
import { test } from "node:test";
import assert from "node:assert/strict";

import { Lamp } from "../client/js/lamp.js";
import { FakeDocument, build, settle } from "./fakedom.mjs";

const CHANNEL = (name) => ({ name, spectrum: new Array(16).fill(1 / 16), max_umol: 100 });
const EQUIPMENT = {
  lamp: { channels: ["violet", "royal blue", "blue", "white", "warm"].map(CHANNEL) },
  lamp_caps: [1, 1, 1, 1, 1],
  schedule: { points: [[0, [0, 0, 0, 0, 0]], [43200, [1, 1, 1, 1, 0]]] },
  schedule_default: { points: [[0, [0, 0, 0, 0, 0]], [43200, [1, 1, 1, 1, 0]]] },
  lamp_strength: 1000,
  lamp_strength_min: 100,
  lamp_strength_max: 2000,
  moon: { lunar: true, levels: [0.02, 0.02, 0.02, 0, 0], start_s: 19 * 3600, end_s: 6 * 3600 },
  fast_forward: false,
};

function lampOn() {
  const doc = new FakeDocument();
  const root = build(doc, ["section", { id: "lamp" }, ["span", { "data-lamp": "mode" }],
    ["fieldset", { "data-lamp": "fields" }, ["div", { "data-lamp": "strength" }], ["div", { "data-lamp": "caps" }],
      ["div", { "data-lamp": "hand" }], ["div", { "data-lamp": "moonlight" }]],
    ["p", { "data-lamp": "result" }]]);
  doc.body.append(root);
  const posts = [];
  const api = {
    get: async () => EQUIPMENT,
    post: async (path, body) => (posts.push(body), { step: 1, saved: true }),
  };
  const lamp = new Lamp(root, api, () => "k".repeat(24));
  lamp.fill(EQUIPMENT);
  const slider = root.querySelector('[data-lamp="strength"] input[type="range"]');
  return { root, lamp, posts, slider, shownValue: () => root.querySelector('[data-lamp="strength"] output').textContent };
}

test("the_strength_slider_shows_the_lamps_strength_within_its_limits", () => {
  const l = lampOn();
  assert.ok(l.slider, "no strength slider");
  assert.equal(l.slider.getAttribute("min"), "100");
  assert.equal(l.slider.getAttribute("max"), "2000");
  assert.equal(l.slider.value, "1000");
  assert.equal(l.shownValue(), "1000 µmol/m²/s");
});

test("moving_the_strength_slider_shows_the_value_and_set_sends_it", async () => {
  const l = lampOn();
  l.slider.value = "1450";
  l.slider.dispatch({ type: "input" });
  assert.equal(l.shownValue(), "1450 µmol/m²/s");
  assert.equal(l.posts.length, 0, "the slider alone sent a command");
  l.root.querySelector('[data-lamp="strength"] button').click();
  await settle();
  assert.deepEqual(l.posts, [{ SetLampStrength: { surface_par: 1450 } }]);
});

test("moonlight_controls_send_set_moonlight_and_hand_defaults_to_live_lamp", async () => {
  const l = lampOn();
  l.lamp.frame({ mode: "Live", lamp: [0.25, 0.5, 0.75, 0.1, 0], unix_s: 14 * 3600, utc_offset_minutes: 0 });
  l.lamp.fill(EQUIPMENT);
  const handSliders = l.root.querySelectorAll('[data-lamp="hand"] input[type="range"]');
  assert.equal(handSliders[1].value, "25", "channel 0 defaults to live lamp");
  assert.equal(handSliders[2].value, "50", "channel 1 defaults to live lamp");
  const saveMoon = l.root.querySelector('[data-lamp="moonlight"] button');
  assert.ok(saveMoon);
  saveMoon.click();
  await settle();
  assert.deepEqual(l.posts, [{
    SetMoonlight: { lunar: true, levels: [0.02, 0.02, 0.02, 0, 0], start_s: 68400, end_s: 21600 },
  }]);
});
