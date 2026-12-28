// The Care panel (care.js): feeding, the feeder, water and targets.
import { test } from "node:test";
import assert from "node:assert/strict";

import { Care, defaultTimes, feedNowG, massText, nextMeal, perMealG, micromolar } from "../client/js/care.js";
import { FakeDocument, build, settle } from "./fakedom.mjs";

test("meals_get_default_times", () => {
  assert.deepEqual(defaultTimes(1), [43200]);
  assert.deepEqual(defaultTimes(2), [32400, 64800]);
  assert.deepEqual(defaultTimes(3), [32400, 48600, 64800]);
  assert.deepEqual(defaultTimes(4), [32400, 43200, 54000, 64800]);
});

test("the_day_is_split_into_meals", () => {
  assert.equal(perMealG(0.15, 2), 0.075);
  for (const bad of ["", 0, NaN, -1]) assert.throws(() => perMealG(bad, 2), /amount a day/);
});

test("feed_now_is_one_meal_of_the_suggestion", () => {
  const advice = { feeding: { suggested_g_day: 0.15 } };
  assert.equal(feedNowG(advice, { times_s: [1, 2], grams: 0.1 }), 0.075);
  assert.equal(feedNowG(advice, { times_s: [], grams: 0.1 }), 0.15);
  assert.equal(feedNowG({ feeding: { suggested_g_day: 0.15, times_s: [36000, 57600] } }, { times_s: [], grams: 0.1 }), 0.075);
  assert.equal(feedNowG(null, { times_s: [1], grams: 0.1 }), 0);
});

test("masses_and_concentrations_read_as_people_write_them", () => {
  assert.equal(massText(0.0754), "75 mg");
  assert.equal(massText(1.234), "1.2 g");
  assert.equal(massText(0), "0 mg");
  assert.equal(micromolar(0.1844), "184");
  assert.equal(micromolar(0.00042), "0.42");
  assert.equal(micromolar(null), "–");
});

test("the_next_meal_comes_after_now_or_tomorrow", () => {
  assert.equal(nextMeal([32400, 64800], 50000), 64800);
  assert.equal(nextMeal([32400, 64800], 70000), 32400);
  assert.equal(nextMeal([], 70000), null);
});

const EQUIPMENT = {
  feeder: { times_s: [32400, 64800], grams: 0.075 },
  changer: { every_days: 7, fraction: 0.1 },
  heater: { target_c: 25.5 },
  doser: { alk_target: 2.5, ca_target: 10.3 },
  skimmer: { on: true },
  utc_offset_minutes: 0,
  fast_forward: false,
  turbines: [{ turnover_per_h: 30.000000001 }, { turnover_per_h: 30 }],
  turbine_max: 100,
};
const ADVICE = {
  feeding: { suggested_g_day: 0.15, cap_g_day: 2.27, groups: [{ group: "corals", count: 4, suggested_g_day: 0.15, eaten_yesterday_g: 0.074 }] },
  water: {
    due: true, suggested_fraction: 0.23, next_change_step: 8640 * 7,
    readings: [
      { field: "No3", now: 0.184, limit: 0.16, over: true, trend_per_day: 0.0021 },
      { field: "Po4", now: 0.0004, limit: 0.00105, over: false, trend_per_day: null },
      { field: "Tan", now: 0.00008, limit: 0.0118, over: false, trend_per_day: 0 },
      { field: "No2", now: 0.00002, limit: 0.0043, over: false, trend_per_day: 0 },
    ],
  },
  step: 8640 * 4,
};

function careOn() {
  const doc = new FakeDocument();
  const root = build(doc, ["section", { id: "care" }, ["fieldset", { "data-care": "fields" }, ["div", { "data-care": "body" }]],
    ["p", { "data-care": "result" }]]);
  doc.body.append(root);
  const posts = [];
  const api = {
    get: async (path) => (path === "api/equipment" ? EQUIPMENT : ADVICE),
    post: async (path, body, key) => (posts.push(body), { step: 1, saved: true }),
  };
  let refreshed = 0;
  const care = new Care(root, api, () => "k".repeat(24), () => {}, { refresh: () => refreshed++, latest: ADVICE });
  care.equipment = EQUIPMENT;
  care.fillEquipment(EQUIPMENT);
  care.showAdvice(ADVICE);
  const q = (name) => root.querySelector(`[data-care="${name}"]`);
  return { doc, root, care, posts, q, refreshed: () => refreshed };
}

test("the_advice_is_shown", () => {
  const c = careOn();
  assert.equal(c.q("suggested").textContent, "150 mg");
  assert.equal(c.q("eaten").textContent, "74 mg");
  assert.equal(c.q("due").hidden, false);
  assert.equal(c.q("change-pct").value, "23");
  assert.equal(c.q("feed-mg").value, "75");
  const first = c.q("readings").children[0];
  assert.ok(first.textContent.includes("184") && first.textContent.includes("↗ +2.1/d"), first.textContent);
});

test("the_feeder_is_read_into_its_form", () => {
  const c = careOn();
  assert.equal(c.q("feeder-on").checked, true);
  assert.equal(c.root.querySelector('[data-meals="2"]').getAttribute("aria-pressed"), "true");
  assert.deepEqual(Array.from(c.q("times").querySelectorAll("input"), (i) => i.value), ["09:00", "18:00"]);
  assert.equal(c.q("day-mg").value, "150");
  assert.equal(c.q("per-meal").textContent, "75 mg a meal");
  c.care.frame({ mode: "Live", readings: {}, unix_s: 50000, utc_offset_minutes: 0 });
  c.care.showPerMeal();
  assert.equal(c.q("per-meal").textContent, "75 mg a meal · next 18:00");
});

test("three_meals_get_three_times_and_save_splits_the_day", async () => {
  const c = careOn();
  c.root.querySelector('[data-meals="3"]').click();
  assert.deepEqual(Array.from(c.q("times").querySelectorAll("input"), (i) => i.value), ["09:00", "13:30", "18:00"]);
  c.q("feeder-save").click();
  await settle();
  assert.deepEqual(c.posts, [{ SetFeeder: { times_s: [32400, 48600, 64800], grams: 0.05 } }]);
});

test("an_empty_amount_is_not_sent", async () => {
  const c = careOn();
  c.q("day-mg").value = "";
  c.q("feeder-save").click();
  await settle();
  assert.deepEqual(c.posts, []);
  assert.match(c.q("result").textContent, /amount a day/);
});

test("the_feeder_off_keeps_its_amount", async () => {
  const c = careOn();
  c.q("feeder-on").checked = false;
  c.q("feeder-save").click();
  await settle();
  assert.deepEqual(c.posts, [{ SetFeeder: { times_s: [], grams: 0.075 } }]);
});

test("use_suggested_fills_the_day", () => {
  const c = careOn();
  c.q("day-mg").value = "999";
  c.q("use-suggested").click();
  assert.equal(c.q("day-mg").value, "150");
});

test("a_water_change_is_sent_as_its_share", async () => {
  const c = careOn();
  c.q("change-form").dispatch({ type: "submit", preventDefault() {} });
  await settle();
  assert.deepEqual(c.posts, [{ WaterChange: { fraction: 0.23 } }]);
  assert.ok(c.refreshed() > 0, "the advice is read again");
});

test("wiping_the_glass_is_one_click", async () => {
  const c = careOn();
  c.q("wipe-glass").dispatch({ type: "click" });
  await settle();
  assert.deepEqual(c.posts, [{ WipeGlass: {} }]);
});

const type = (input, value) => {
  input.value = value;
  input.dispatch({ type: "input" });
};

test("a_typed_value_survives_new_advice_and_other_saves_until_its_form_is_saved", async () => {
  const c = careOn();
  type(c.q("change-pct"), "12");
  type(c.q("t-temp"), "26");
  c.care.showAdvice(ADVICE);
  assert.equal(c.q("change-pct").value, "12", "the advice does not overwrite it");
  // another form's save reads the settings again: the typed fields stay
  c.q("skimmer").checked = false;
  c.q("skimmer").dispatch({ type: "change" });
  await settle();
  await settle();
  assert.equal(c.q("change-pct").value, "12");
  assert.equal(c.q("t-temp").value, "26");
  // its own save lets it follow the tank again
  c.q("change-form").dispatch({ type: "submit", preventDefault() {} });
  await settle();
  await settle();
  assert.equal(c.q("change-pct").value, "23");
  assert.equal(c.q("t-temp").value, "26", "still typed: its form was not saved");
});

test("closing_care_lets_typed_values_go", () => {
  const c = careOn();
  type(c.q("feed-mg"), "500");
  c.care.setOpen(false);
  c.care.showAdvice(ADVICE);
  assert.equal(c.q("feed-mg").value, "75");
});

test("a_feeder_turned_on_again_starts_from_its_kept_amount", () => {
  const c = careOn();
  c.care.fillEquipment({ ...EQUIPMENT, feeder: { times_s: [], grams: 0.04 } });
  assert.equal(c.q("feeder-on").checked, false);
  assert.deepEqual(Array.from(c.q("times").querySelectorAll("input"), (i) => i.value), ["12:00"]);
  assert.equal(c.q("day-mg").value, "40", "one meal of the kept grams");
});

test("a_feeder_off_with_nothing_kept_takes_the_suggestion_once_it_comes", () => {
  const c = careOn();
  c.care.advice.latest = null;
  c.care.fillEquipment({ ...EQUIPMENT, feeder: { times_s: [], grams: 0 } });
  assert.equal(c.q("day-mg").value, "");
  c.care.showAdvice(ADVICE);
  assert.equal(c.q("day-mg").value, "150");
});

test("more_than_four_meals_are_shown_and_kept", async () => {
  const c = careOn();
  const times = [3600, 7200, 10800, 14400, 18000];
  c.care.equipment = { ...EQUIPMENT, feeder: { times_s: times, grams: 0.01 } };
  c.care.fillEquipment(c.care.equipment);
  assert.equal(c.q("times").querySelectorAll("input").length, 5);
  assert.ok(Array.from(c.root.querySelectorAll("[data-meals]")).every((b) => b.getAttribute("aria-pressed") === "false"));
  assert.equal(c.q("day-mg").value, "50");
  c.q("feeder-save").click();
  await settle();
  assert.deepEqual(c.posts, [{ SetFeeder: { times_s: times, grams: 0.01 } }]);
});

test("targets_shown_rounded_are_not_sent_again", async () => {
  const c = careOn();
  const e = { ...EQUIPMENT, heater: { target_c: 25.1234567 } };
  c.care.equipment = e;
  c.care.fillEquipment(e);
  c.q("targets-save").click();
  await settle();
  assert.deepEqual(c.posts, []);
});

test("turning_the_automatic_change_off_needs_no_share", async () => {
  const c = careOn();
  c.q("changer-on").checked = false;
  c.q("pct").value = "";
  c.q("changer-save").click();
  await settle();
  assert.deepEqual(c.posts, [{ SetWaterChanger: { every_days: 0, fraction: 0.1 } }]);
});

test("the_trend_column_names_the_advice_window", () => {
  const c = careOn();
  c.care.showAdvice({ ...ADVICE, water: { ...ADVICE.water, trend_days: 5 } });
  assert.equal(c.root.querySelector('[data-care="trend-head"]').textContent, "5 d");
});

test("the_turbines_are_read_into_their_fields_and_a_changed_one_is_sent", async () => {
  const c = careOn();
  assert.equal(c.q("turbine-0").value, "30");
  assert.equal(c.q("turbine-1").value, "30");
  assert.equal(c.q("turbine-0").getAttribute("max"), "100");
  // nothing changed: nothing sent
  c.q("turbines-save").click();
  await settle();
  assert.deepEqual(c.posts, []);
  c.q("turbine-1").value = "45";
  c.q("turbine-1").dispatch({ type: "input" });
  c.q("turbines-save").click();
  await settle();
  assert.deepEqual(c.posts, [{ SetTurbine: { turbine: 1, turnover_per_h: 45 } }]);
});

test("a_tank_with_one_turbine_shows_one_row", () => {
  const c = careOn();
  c.care.fillEquipment({ ...EQUIPMENT, turbines: [{ turnover_per_h: 20 }] });
  assert.equal(c.q("turbine-row-0").hidden, false);
  assert.equal(c.q("turbine-row-1").hidden, true);
  c.care.fillEquipment({ ...EQUIPMENT, turbines: undefined });
  assert.equal(c.q("turbines").hidden, true);
});
