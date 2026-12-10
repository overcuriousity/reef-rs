// The key holder's controls: controls.js (the pure parts).
import { test } from "node:test";
import assert from "node:assert/strict";

import {
  acceptedText,
  channelSwatches,
  clockText,
  commandFor,
  explain,
  lampHeld,
  scheduleLevels,
  sendCommand,
} from "../client/js/controls.js";

test("feeding_builds_the_feed_command", () => {
  assert.deepEqual(commandFor("Feed", { grams: "1.5" }), { Feed: { grams: 1.5 } });
  assert.equal(JSON.stringify(commandFor("Feed", { grams: 1.5 })), '{"Feed":{"grams":1.5}}');
});

test("every_form_builds_its_command", () => {
  // the values of the core's `command_round_trips_through_json`
  const cases = [
    ["Feed", { grams: "1" }, { Feed: { grams: 1 } }],
    ["SetLampLevelCap", { channel: 2, percent: "50" }, { SetLampLevelCap: { channel: 2, cap: 0.5 } }],
    ["SetLampStrength", { surface_par: "1200" }, { SetLampStrength: { surface_par: 1200 } }],
    ["SetAlkTarget", { meq_l: "2.5" }, { SetAlkTarget: { eq_m3: 2.5 } }],
    ["SetCaTarget", { mmol_l: "10" }, { SetCaTarget: { mol_m3: 10 } }],
    ["SetTempTarget", { celsius: "25.5" }, { SetTempTarget: { celsius: 25.5 } }],
    ["SetFeeder", { times: "01:00, 02:00", grams: "0.5" }, { SetFeeder: { times_s: [3600, 7200], grams: 0.5 } }],
    ["SetSkimmer", { on: true }, { SetSkimmer: { on: true } }],
    ["SetWaterChanger", { every_days: "7", percent: "10" }, { SetWaterChanger: { every_days: 7, fraction: 0.1 } }],
    ["WaterChange", { percent: "20" }, { WaterChange: { fraction: 0.2 } }],
    ["WipeGlass", {}, { WipeGlass: {} }],
    ["RemoveAnimal", { id: "12" }, { RemoveAnimal: { id: 12 } }],
    ["AddAnimal", { species: "trochus", brain: "Naive", layer: "Front", glass: true, x: "3", y: "4" },
      { AddAnimal: { species: "trochus", brain: "Naive", layer: "Front", glass: true, x: 3, y: 4 } }],
    ["SetUtcOffset", { minutes: "-90" }, { SetUtcOffset: { minutes: -90 } }],
    ["SetMoonlight", { lunar: true, percents: ["2", "2", "0"], start: "19:00", end: "06:00" },
      { SetMoonlight: { lunar: true, levels: [0.02, 0.02, 0], start_s: 68400, end_s: 21600 } }],
  ];
  for (const [form, values, command] of cases) assert.deepEqual(commandFor(form, values), command, form);
  // no feeder times: none; what is no number or no time is refused here, with words
  assert.deepEqual(commandFor("SetFeeder", { times: " ", grams: 1 }), { SetFeeder: { times_s: [], grams: 1 } });
  assert.throws(() => commandFor("Feed", { grams: "" }), /grams/);
  assert.throws(() => commandFor("Feed", { grams: "a lot" }), /grams/);
  assert.throws(() => commandFor("SetFeeder", { times: "25:00", grams: 1 }), /25:00/);
  assert.throws(() => commandFor("SetSchedule", {}), /SetSchedule/);
});

test("percent_becomes_a_share", () => {
  assert.deepEqual(commandFor("WaterChange", { percent: "25" }), { WaterChange: { fraction: 0.25 } });
  assert.deepEqual(commandFor("SetLampLevelCap", { channel: 0, percent: 100 }), { SetLampLevelCap: { channel: 0, cap: 1 } });
});

test("a_refusal_is_explained", () => {
  assert.equal(explain(401, "wrong key"), "that key was not accepted");
  assert.equal(explain(409, "busy"), "a fast forward is already running");
  assert.equal(explain(422, "feed grams must be between 0 and 3"), "feed grams must be between 0 and 3");
  assert.equal(explain(429, ""), "too many wrong keys; controls are paused for a minute");
  assert.equal(explain(429, "", true), "too many questions; trying again shortly");
  assert.equal(explain(503, ""), "the tank is busy; try again");
  assert.equal(explain(0, "network down"), "the server did not answer (network down)");
  assert.equal(explain(500, "oops"), "the server answered 500: oops");
});

test("each_channel_row_shows_its_colour", () => {
  // R, G, B per channel at full level, as the lamp's colours come
  const colours = new Uint8ClampedArray([10, 40, 200, 120, 130, 110, 255, 0, 0]);
  assert.deepEqual(channelSwatches(colours, 3), ["rgb(10, 40, 200)", "rgb(120, 130, 110)", "rgb(255, 0, 0)"]);
  // not yet known, or not one colour per row: no colour
  assert.deepEqual(channelSwatches(null, 2), ["", ""]);
  assert.deepEqual(channelSwatches(colours, 2), ["", ""]);
});

test("the_lamp_is_held_by_hand_with_a_schedule_of_one_point_and_given_back_its_programme", () => {
  assert.deepEqual(commandFor("HoldLamp", { percents: ["100", "50", "0", "25"] }),
    { SetSchedule: { points: [[0, [1, 0.5, 0, 0.25]]] } });
  assert.throws(() => commandFor("HoldLamp", { percents: ["x"] }));
  const day = { points: [[0, [0, 0]], [36000, [1, 1]], [68400, [0, 0]]] };
  assert.deepEqual(commandFor("ReleaseLamp", { schedule: day }), { SetSchedule: day });
  assert.deepEqual(lampHeld({ points: [[0, [1, 0.5]]] }), [1, 0.5]);
  assert.equal(lampHeld(day), null);
  assert.equal(lampHeld(undefined), null);
});

test("a_command_is_sent_with_the_key", async () => {
  const posts = [];
  const api = { post: async (path, body, key) => (posts.push([path, body, key]), { step: 7, saved: true }) };
  const answer = await sendCommand(api, "the-key", { Feed: { grams: 0.1 } });
  assert.deepEqual(posts, [["api/command", { Feed: { grams: 0.1 } }, "the-key"]]);
  assert.deepEqual(answer, { step: 7, saved: true });
});

test("the_answer_to_a_command_is_said", () => {
  assert.equal(acceptedText({ step: 7, saved: true }), "accepted");
  assert.equal(acceptedText({ step: 7, saved: false }), "accepted; not yet on disk");
});

test("the_programme_eases_between_its_points_as_the_server_does", () => {
  const s = { points: [[0, [0]], [1000, [1]], [2000, [1]], [3000, [0]]] };
  const at = (t) => scheduleLevels(s, t)[0];
  assert.ok(Math.abs(at(100) - 0.028) < 1e-9);
  assert.ok(Math.abs(at(500) - 0.5) < 1e-9);
  assert.equal(at(1000), 1);
  assert.equal(at(1500), 1);
  // over midnight: from 3000 (0) back to 0 (0) the next day
  assert.equal(at(50000), 0);
  // a held lamp (one point) gives its levels all day
  assert.deepEqual(scheduleLevels({ points: [[0, [0.2, 0.7]]] }, 43200), [0.2, 0.7]);
  assert.deepEqual(scheduleLevels({ points: [] }, 0), []);
  // the wrap: halfway from 18:00 (1) to 06:00 (0) is midnight
  const night = { points: [[6 * 3600, [0]], [18 * 3600, [1]]] };
  assert.ok(Math.abs(scheduleLevels(night, 0)[0] - 0.5) < 1e-9);
});

test("clock_text_gives_hours_and_minutes", () => {
  assert.equal(clockText(0), "00:00");
  assert.equal(clockText(8 * 3600 + 30 * 60), "08:30");
  assert.equal(clockText(86399), "23:59");
});
