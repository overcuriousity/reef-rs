// What the readouts show: readouts.js (the pure parts).
import { test } from "node:test";
import assert from "node:assert/strict";

import {
  forPeople, quick, figure, composition, compositionWithLife, groupColour, groupName, forBar, chartPath, chartRange, tankDay, localTime,
  modeText, eventText, historyPath, Series, EventLog, CHART_FIELDS, STEPS_PER_DAY,
  commandText, latinName,
} from "../client/js/readouts.js";

// readings as a frame carries them (wire.rs): mol/m³, eq/m³, °C, pH, PSU
const readings = (over = {}) => ({
  temp_c: 25.04, ph: 8.1, o2: 0.21, tan: 0.00014, no2: 0.00002, no3: 0.0031, po4: 0.0001, si: 0.004,
  alk: 2.3, ca: 10.28, mg: 52.8, omega_arag: 3.45, salinity: 35, pom_c: 0.0005, drift_c: 0.0002,
  moon_lit: 0.5, larvae_n: 120, ...over,
});
const of = (list, key) => list.find((r) => r.key === key);

test("nutrients_are_shown_in_micromoles_per_litre", () => {
  const shown = forPeople(readings());
  const tan = of(shown, "tan");
  assert.equal(tan.name, "ammonia");
  assert.equal(tan.unit, "µmol/L");
  assert.ok(Math.abs(tan.value - 0.14) < 1e-12);
  assert.equal(tan.text, "0.140 µmol/L");
  assert.equal(of(shown, "no3").text, "3.10 µmol/L");
  assert.equal(of(shown, "o2").text, "210 µmol/L");
  // every reading of the wire is shown, each once
  assert.deepEqual(shown.map((r) => r.key).sort(), Object.keys(readings()).sort());
});

test("alkalinity_is_in_meq_per_litre", () => {
  const shown = forPeople(readings());
  assert.equal(of(shown, "alk").text, "2.30 meq/L");
  assert.equal(of(shown, "ca").text, "10.3 mmol/L");
  assert.equal(of(shown, "mg").text, "52.8 mmol/L");
  assert.equal(of(shown, "temp_c").text, "25.0 °C");
  assert.equal(of(shown, "ph").text, "8.10");
  assert.equal(of(shown, "ph").name, "pH");
  assert.equal(of(shown, "salinity").text, "35.0 PSU");
});

test("zero_is_shown_as_zero_not_as_nan", () => {
  const shown = forPeople(readings({ tan: 0, no2: null, no3: undefined }));
  assert.equal(of(shown, "tan").text, "0 µmol/L");
  assert.equal(of(shown, "tan").value, 0);
  // a number that was not finite arrives as null: said plainly
  assert.equal(of(shown, "no2").text, "no reading");
  assert.equal(of(shown, "no2").value, null);
  assert.equal(of(shown, "no3").text, "no reading");
  for (const r of forPeople({})) assert.ok(!/NaN|undefined|null/.test(r.text), r.text);
  for (const r of forPeople(undefined)) assert.equal(r.text, "no reading");
});

test("figures_have_three_significant_digits", () => {
  const cases = [
    [0, "0"], [8.1, "8.10"], [25, "25.0"], [0.14, "0.140"], [420, "420"], [1234.5, "1230"], [9.996, "10.0"],
    [99.96, "100"], [0.001234, "0.00123"], [-1.5, "-1.50"], [0.00000014, "1.40e-7"], [123456, "123000"],
  ];
  for (const [x, text] of cases) assert.equal(figure(x), text, `${x}`);
  for (const x of [NaN, Infinity, null, undefined, "7"]) assert.equal(figure(x), null, `${x}`);
});

test("the_quick_readings_are_five", () => {
  const five = quick(readings());
  assert.deepEqual(five.map((r) => r.key), ["temp_c", "ph", "tan", "no2", "no3"]);
  assert.deepEqual(five.map((r) => r.text), ["25.0 °C", "8.10", "0.140 µmol/L", "0.0200 µmol/L", "3.10 µmol/L"]);
});

const strain = (id, abilities, total_c) => ({ id, parent: null, abilities, pigment: "None", total_c, born_step: 0 });

test("strains_are_grouped_by_what_they_can_do", () => {
  // bits: 0 aerobic heterotroph, 1 ammonia oxidiser, 4 phototroph, 7 silica shell
  const groups = composition([
    strain(1, 1, 2), strain(2, 2, 1), strain(3, 1, 4), strain(4, 0b10010000, 1), strain(5, 0, 0.5),
    // not alive, not counted
    strain(6, 2, 0), strain(7, 2, null),
  ]);
  assert.deepEqual(groups.map((g) => g.group), [
    "aerobic heterotroph", "ammonia oxidiser", "phototroph, silica shell", "no ability",
  ]);
  assert.deepEqual(groups.map((g) => g.carbon), [6, 1, 1, 0.5]);
  assert.deepEqual(groups.map((g) => g.abilities), [1, 2, 0b10010000, 0]);
  assert.ok(Math.abs(groups.reduce((n, g) => n + g.share, 0) - 1) < 1e-12);
  assert.ok(Math.abs(groups[0].share - 6 / 8.5) < 1e-12);
  // every bit of the wire's list has its name
  assert.equal(groupName(0xff),
    "aerobic heterotroph, ammonia oxidiser, nitrite oxidiser, denitrifier, phototroph, nitrogen fixer, grazer, silica shell");
});

test("a_dead_tank_has_an_empty_composition", () => {
  assert.deepEqual(composition([]), []);
  assert.deepEqual(composition(undefined), []);
  assert.deepEqual(composition([strain(1, 1, 0)]), []);
  assert.deepEqual(forBar([]), []);
});

test("compositionWithLife_includes_corals_and_animals_with_colours", () => {
  const groups = compositionWithLife([strain(1, 1, 2)], { corals_c: 5, animals_c: 3 });
  assert.deepEqual(groups.map((g) => g.group), ["corals", "animals", "aerobic heterotroph"]);
  assert.ok(Math.abs(groups[0].share - 0.5) < 1e-12);
  assert.ok(Math.abs(groups[1].share - 0.3) < 1e-12);
  assert.notEqual(groupColour("corals"), groupColour(null));
  assert.notEqual(groupColour("animals"), groupColour(null));
});

test("the_bar_folds_the_smallest_groups_into_one", () => {
  const groups = composition(Array.from({ length: 12 }, (_, i) => strain(i, i + 1, 12 - i)));
  const bar = forBar(groups, 8);
  assert.equal(bar.length, 8);
  assert.deepEqual(bar.slice(0, 7), groups.slice(0, 7));
  assert.equal(bar[7].group, "5 other groups");
  assert.equal(bar[7].abilities, null);
  assert.equal(bar[7].carbon, 5 + 4 + 3 + 2 + 1);
  assert.ok(Math.abs(bar.reduce((n, g) => n + g.share, 0) - 1) < 1e-12);
  // few groups are left as they are
  assert.deepEqual(forBar(groups.slice(0, 8), 8), groups.slice(0, 8));
});

test("the_chart_of_a_flat_line_is_a_line", () => {
  const d = chartPath([[0, 8.1], [6, 8.1], [12, 8.1]], 300, 100);
  assert.ok(!d.includes("NaN"), d);
  // in the middle of the height, from the left edge to the right
  assert.equal(d, "M0 50L150 50L300 50");
});

test("the_chart_spans_the_box", () => {
  // the largest value at the top (y 0), the newest step at the right
  assert.equal(chartPath([[10, 1], [20, 3], [30, 2]], 300, 100), "M0 100L150 0L300 50");
  // points without a value are left out
  assert.equal(chartPath([[10, 1], [15, null], [20, NaN], [30, 2]], 300, 100), "M0 100L300 0");
  // one point: a dot in the middle (a line of no length, drawn with round ends)
  assert.equal(chartPath([[10, 5]], 300, 100), "M150 50L150 50");
  assert.deepEqual(chartRange([[10, 1], [15, null], [30, 2]]), { fromStep: 10, toStep: 30, min: 1, max: 2 });
  assert.equal(chartRange([]), null);
});

test("the_chart_of_no_points_is_empty", () => {
  assert.equal(chartPath([], 300, 100), "");
  assert.equal(chartPath(undefined, 300, 100), "");
  assert.equal(chartPath([[3, null]], 300, 100), "");
});

test("a_tank_day_is_8640_steps", () => {
  assert.equal(STEPS_PER_DAY, 8640);
  assert.equal(tankDay(0), 0);
  assert.equal(tankDay(8639), 0);
  assert.equal(tankDay(8640), 1);
  assert.equal(tankDay(8640 * 30 + 5), 30);
});

test("the_local_time_follows_the_offset", () => {
  assert.equal(localTime(12 * 3600, 0), "12:00");
  assert.equal(localTime(12 * 3600 + 59, 90), "13:30");
  assert.equal(localTime(3600, -120), "23:00");
  assert.equal(localTime(86400 * 3 + 5 * 60, 0), "00:05");
});

test("the_mode_is_said_in_days", () => {
  assert.equal(modeText({ mode: "Live", behind_s: 0 }), "live");
  assert.equal(modeText({ mode: "Live", behind_s: 4200 }), "catching up, 1 h 10 min behind");
  assert.equal(modeText({ mode: "Live", behind_s: 42 }), "catching up, 42 s behind");
  assert.equal(modeText({ mode: { FastForward: { done: 4320, total: 17280 } }, behind_s: 0 }),
    "fast forward: 0.50 of 2 days");
  assert.equal(modeText({ mode: { FastForward: { done: 8640, total: 8640 } } }), "fast forward: 1.00 of 1 day");
  assert.equal(modeText({ mode: { RunIn: { day: 3, max_days: 14, failed: false } } }), "run-in: day 3 of 14");
  assert.equal(modeText({ mode: { RunIn: { day: 14, max_days: 14, failed: true } } }), "run-in: failed (day 14)");
});

test("a_latin_name_is_shown_without_its_remark", () => {
  assert.equal(latinName("Trochus sp. (trade trochus: Trochus, Tectus and Rochia spp.)"), "Trochus sp.");
  assert.equal(latinName("Gramma loreto"), "Gramma loreto");
  assert.equal(latinName(undefined), undefined);
});

test("events_are_told_in_plain_words", () => {
  assert.equal(eventText({ Born: { id: 7, parent: 3, step: 100, abilities: 17 } }),
    "strain 7 from 3: aerobic heterotroph, phototroph");
  assert.equal(eventText({ Extinct: { id: 12, step: 100 } }), "strain 12: died out");
  assert.equal(eventText({ Culled: { id: 9, step: 100 } }), "strain 9: removed (strain limit)");
  assert.equal(eventText({ Command: { step: 100, text: "Presence { x: 1, y: 2 }" } }), null);
  assert.equal(eventText({ Command: { step: 100, text: "Feed { grams: 1.0 }" } }), "feed: 1.0");
  assert.equal(commandText("SetWaterChanger { every_days: 7.0, fraction: 0.1 }"), "set water changer");
  assert.equal(commandText("Rollback { day: 3 }"), "rollback: 3");
  assert.equal(eventText({ CoralAdded: { id: 2, step: 10, species: "pocillopora" } }), "coral #2 added: pocillopora");
  assert.equal(eventText({ CoralDied: { id: 2, step: 10, cause: "starved" } }), "coral #2 died (starved)");
  assert.equal(eventText({ AnimalAdded: { id: 5, step: 10, species: "trochus" } }), "animal #5 added: trochus");
  assert.equal(eventText({ AnimalRemoved: { id: 5, step: 10 } }), "animal #5 removed");
  assert.equal(eventText({ FlowRefreshed: { step: 10, iterations: 40, converged: true } }), "flow refreshed (40 steps)");
  // an event this page does not know is shown as it came
  assert.equal(eventText({ Odd: { step: 1 } }), 'Odd: {"step":1}');
});

test("the_polyps_events_are_told_short", () => {
  assert.equal(eventText({ PolypTorn: { parent: 4, piece: 9, step: 10 } }), "aiptasia #4 tore off #9");
  assert.equal(eventText({ PolypDied: { id: 4, step: 10 } }), "aiptasia #4 died");
});

test("a_crabs_bite_is_told", () => {
  assert.equal(eventText({ CoralNipped: { crab: 7, colony: 2, step: 10, lost_c: 1e-6 } }), "crab #7 nipped coral #2");
});

test("a_polyps_colony_is_named_as_its_aiptasia", () => {
  const polypOf = new Map([[21, 4]]);
  assert.equal(eventText({ CoralAttacked: { attacker: 21, victim: 2, step: 10 } }, polypOf), "aiptasia #4 attacked coral #2");
  assert.equal(eventText({ PieceLetGo: { parent: 21, piece: 21, step: 10 } }, polypOf), "aiptasia #4 let go");
  assert.equal(eventText({ PieceAttached: { id: 21, step: 10 } }, polypOf), "aiptasia #4 attached");
  assert.equal(eventText({ PieceLost: { id: 21, step: 10, how: "Overflow" } }, polypOf), "aiptasia #4 lost (Overflow)");
  assert.equal(eventText({ CoralGrew: { id: 21, step: 10, cells: 1 } }, polypOf), "aiptasia #4 grew (+1)");
  // a coral's events are as they were
  assert.equal(eventText({ CoralAttacked: { attacker: 2, victim: 3, step: 10 } }, polypOf), "coral #2 attacked coral #3");
  assert.equal(eventText({ PieceLetGo: { parent: 2, piece: 30, step: 10 } }, polypOf), "coral #2 shed piece #30");
  // the polyp's death is told once, by its PolypDied
  assert.equal(eventText({ CoralDied: { id: 21, step: 10, cause: "starved" } }, polypOf), null);
});

test("a_polyps_death_is_told_once_though_its_frame_no_longer_lists_it", () => {
  const log = new EventLog();
  log.add([], [[4, 21]]);
  // the frame that tells the death lists the polyp no more
  log.add([{ CoralDied: { id: 21, step: 20, cause: "starved" } }, { PolypDied: { id: 4, step: 20 } }], []);
  assert.deepEqual(log.list.map((e) => e.text), ["aiptasia #4 died"]);
});

test("the_last_twenty_events_are_kept_newest_first", () => {
  const log = new EventLog();
  log.add([{ Extinct: { id: 1, step: 5 } }]);
  // the same frame again after a reconnect: not told twice
  log.add([{ Extinct: { id: 1, step: 5 } }]);
  assert.equal(log.list.length, 1);
  for (let i = 2; i <= 30; i++) log.add([{ Extinct: { id: i, step: 5 + i } }]);
  assert.equal(log.list.length, 20);
  assert.deepEqual(log.list[0], { step: 35, day: 0, text: "strain 30: died out" });
  assert.equal(log.list[19].text, "strain 11: died out");
  log.add([{ Command: { step: 8640 * 2 + 1, text: "Rollback" } }]);
  assert.equal(log.list[0].day, 2);
  log.add(undefined);
  assert.equal(log.list.length, 20);
});

test("history_is_asked_for_whole_days", () => {
  // day 9 and a bit: the last day reaches back into day 8
  const step = 8640 * 9 + 100;
  assert.equal(historyPath("ph", 1, step), "api/history?field=ph&from_day=8&to_day=9");
  assert.equal(historyPath("Tan", 7, step), "api/history?field=Tan&from_day=2&to_day=9");
  // a young tank has no days before its first
  assert.equal(historyPath("O2", 30, step), "api/history?field=O2&from_day=0&to_day=9");
  assert.equal(historyPath("O2", 7, 6), "api/history?field=O2&from_day=0&to_day=0");
  // the fields offered are readings, by their names in the log
  assert.deepEqual(CHART_FIELDS.map((f) => f.field),
    ["ph", "temp_c", "Tan", "No2", "No3", "Po4", "Si", "O2", "Alk", "Ca", "Mg", "omega_arag", "PomC", "par_surface"]);
  assert.deepEqual(CHART_FIELDS.map((f) => f.key),
    ["ph", "temp_c", "tan", "no2", "no3", "po4", "si", "o2", "alk", "ca", "mg", "omega_arag", "pom_c", "par_surface"]);
});

test("the_newest_point_is_appended_from_frames", () => {
  const s = new Series(1);
  // an answer of the history: only the last day of it is kept
  s.load([[0, 1], [6, 2], [8640, 3], [8646, 4]], 8650);
  assert.deepEqual(s.points, [[8640, 3], [8646, 4]]);
  // frames come every step, the log has a point a tank minute: so has the chart
  s.add(8650, 5);
  assert.equal(s.points.length, 2);
  s.add(8652, 6);
  assert.deepEqual(s.points[2], [8652, 6]);
  // no value, no point
  s.add(8700, null);
  assert.equal(s.points.length, 3);
  // points older than the days shown fall out
  s.add(8640 + 8646, 7);
  assert.deepEqual(s.points, [[8646, 4], [8652, 6], [17286, 7]]);
  // a rollback: what was after the step no longer holds
  s.add(8650, 9);
  assert.deepEqual(s.points, [[8646, 4], [8650, 9]]);
  // an empty history starts with the frame's point
  const young = new Series(7);
  young.load([], 6);
  young.add(6, 8.1);
  assert.deepEqual(young.points, [[6, 8.1]]);
});
