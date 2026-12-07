# Keeper Panels Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the flat Controls panel with key-gated Care, Lamp, Fast forward and Aquarium panels that show server-computed advice (feeding sum, water limits with trend) and let fast forward run with chosen feeding and water change.

**Architecture:** The server gains an advice module (`serve/advice.rs`) with its own annotated parameter file, a feeding sum over organism groups in `serve/maintenance.rs`, a public `GET api/advice`, and fast-forward choices. The client's `Controls` class is split: the key into `key.js`, panels into `care.js`, `lamp.js`, `fastforward.js`, copies and time zone into `aquarium.js`, advice fetching into `advice.js`; `controls.js` keeps only its pure command helpers.

**Tech Stack:** Rust (axum, serde, toml), vanilla ES modules, Node test runner, Playwright (pre-installed Chromium).

**Spec:** `docs/superpowers/specs/2026-12-07-keeper-panels-design.md`

## Global Constraints

- Release only: `cargo test -p reef-core --release` and `cargo test -p reef --release`, together under 8 minutes. Normal tests are unit tests on tiny worlds, a few steps at most; none runs a tank day (8,640 steps).
- Panels hold labels and values, no sentences; `client-tests/prose.test.mjs` must cover every new panel and pass.
- Every parameter is `{ value, unit, source }`; a value without an opened source says `assumption` in `source`; each new parameter gets an entry in `docs/params-changelog.md`.
- The key lives in page memory only, sent as `Authorization: Bearer`.
- No frame format change; no wire change to `SetFeeder` (grams per meal) or `WaterChange`.
- Style: `docs/art/ui/style-guide.md` palette (`#0D1416` panel, `#536166` frame, `#A7D9CD` active, `#28473F` active dark, `#D7B77A` warning, `#D0837A` danger, `#93A3A6` muted), square, one-pixel frames; layout as the canvas mockups (Care panel, Fast forward panel, Menu).
- Commit messages: one plain sentence saying what the program now does, ending with the session's attribution lines.
- Every visible change is looked at in a browser (local `reef serve` on another port, scratch data dir, copy of a tank; never the live tank) with screenshots at desktop 1920×1080 and phone 390×844 before it is called done.

**Deviation from the spec, decided while planning:** the spec puts the limits in `[advice]` of `crates/reef-core/params/default.toml`. That file's `Params` is saved inside every tank (format 8, `deny_unknown_fields`), so a new section would force a save-format bump and an upgrade path for a server-side rule the simulation never reads. The limits go instead into `crates/reef/params/advice.toml`, same `{ value, unit, source }` annotation and checks, built into the binary, not saved with tanks. Task 1 records this in the spec.

## Review Focus

1. A tank with no measurement rows yet (new tank, first hour, or log days missing): advice must answer with `trend: null`, not an error. → test in Task 3.
2. A reading that is NaN/absent (wire sends null) or a limit of 0: no division by zero, never "due" from NaN. → test in Task 3.
3. The key forgotten or refused (401) while a keeper panel is open: the panel closes, keeper entries vanish, polling stops. → test in Task 6.
4. A fast forward ended by rollback/stop part-way with `water: "due"` or custom: the keeper's own changer and feeder are put back exactly. → test in Task 5.
5. Feeder set to 0 meals ("off") then on again: grams per meal kept, times re-filled with defaults; amount-a-day field empty or 0 is refused with a result line, not sent. → test in Task 7.

---

### Task 1: Advice parameters

**Files:**
- Create: `crates/reef/params/advice.toml`
- Create: `crates/reef/src/serve/advice.rs` (parameters part only in this task)
- Modify: `crates/reef/src/serve/mod.rs` (add `pub mod advice;`)
- Modify: `crates/reef-core/src/params.rs:247` (`strip_annotations` → `pub`)
- Modify: `docs/params-changelog.md`, `docs/superpowers/specs/2026-12-07-keeper-panels-design.md` §5 (note the file's place and why)

**Interfaces:**
- Produces: `pub struct AdviceParams { pub no3_limit: f64, pub po4_limit: f64, pub tan_limit: f64, pub no2_limit: f64, pub target_share: f64, pub min_change: f64, pub max_change: f64, pub trend_days: u64 }` (limits in mol/m³), `impl AdviceParams { pub fn builtin() -> &'static AdviceParams; pub fn from_toml(s: &str) -> Result<AdviceParams, String> }`.

- [ ] **Step 1: Look up sources.** Search reef-keeping literature/practice for upper limits of nitrate, phosphate, total ammonia and nitrite in reef aquaria. Record each with the source and the date read. If no source can be opened, use these as assumptions (say so in `source`): no3 0.16 mol/m³ (≈10 mg/L NO₃⁻), po4 0.001 (≈0.1 mg/L PO₄³⁻), tan 0.0036 (≈0.05 mg/L N), no2 0.0036. Fixed values: `target_share` 0.8, `min_change` 0.05, `max_change` 0.25 (spec §5), `trend_days` 3.
- [ ] **Step 2: Write failing tests** in `advice.rs`: `builtin_parameters_load` (all fields finite, limits > 0, `0 < target_share < 1`, `min_change <= max_change <= 0.5`, `trend_days == 3`); `an_entry_without_a_source_is_refused` (a copy of the file with one `source` removed → `Err`); `an_unknown_key_is_refused`.
- [ ] **Step 3: Run** `cargo test -p reef --release advice::` — expected FAIL (module missing).
- [ ] **Step 4: Implement** `from_toml` with `reef_core::params::strip_annotations` then `toml` → struct with `#[serde(deny_unknown_fields)]`, plus the range checks above as `Err`; `builtin()` via `OnceLock` over `include_str!("../../params/advice.toml")`.
- [ ] **Step 5: Run** the tests — expected PASS. Add the changelog entry and the spec note.
- [ ] **Step 6: Commit.**

### Task 2: Feeding as a sum over groups

**Files:**
- Modify: `crates/reef/src/serve/maintenance.rs`
- Test: same file's tests

**Interfaces:**
- Consumes: nothing new.
- Produces: `pub struct GroupRation { pub group: &'static str, pub count: usize, pub suggested_g_day: f64, pub eaten_yesterday_g: f64 }`; `pub fn feeding_groups(world: &World) -> Vec<GroupRation>` (today one entry, `"corals"`, count = living colonies, `suggested_g_day` = the uncapped ration of today's `coral_feed_g`, `eaten_yesterday_g` = `world.corals.yesterday.eaten_c / food_c`); `pub fn feed_cap_g(world: &World) -> f64` (`feed_g_per_100l_day * gross_litres / 100`); `pub fn suggested_feed_g(world: &World) -> f64` (sum of groups, finite and > 0 else 0, min cap). `coral_feed_g` is removed; `feed_for_the_day` and `evaluation_line` use `suggested_feed_g`. A comment at `feeding_groups` says a new organism kind adds its entry there.

- [ ] **Step 1: Write failing tests:** `the_suggestion_is_the_sum_of_the_groups_under_the_cap` (one group → equals its ration; with tissue raised until the ration exceeds the cap → equals `feed_cap_g`); `eaten_yesterday_is_in_grams_of_food` (`yesterday.eaten_c = 0.5` → `0.5 / food_c`); `no_living_coral_suggests_nothing` (all `alive = false` → 0, group count 0). Existing tests that call `coral_feed_g` switch to `suggested_feed_g` with unchanged expectations.
- [ ] **Step 2: Run** `cargo test -p reef --release maintenance::` — FAIL.
- [ ] **Step 3: Implement** as in Interfaces.
- [ ] **Step 4: Run** — PASS (including the old feeding tests).
- [ ] **Step 5: Commit.**

### Task 3: Water advice and trends

**Files:**
- Modify: `crates/reef/src/serve/advice.rs`

**Interfaces:**
- Consumes: `AdviceParams` (Task 1).
- Produces:
  - `pub const WATCHED: [Field; 4] = [Field::No3, Field::Po4, Field::Tan, Field::No2];`
  - `pub struct Reading { pub field: &'static str, pub now: Option<f64>, pub limit: f64, pub over: bool, pub trend_per_day: Option<f64> }` (`field` is `Field::name()`: "No3" etc.)
  - `pub fn slope_per_day(points: &[(u64, f64)]) -> Option<f64>` — least squares, x in tank days (`step / STEPS_PER_DAY` as f64); `None` with fewer than 2 points or zero x-spread.
  - `pub fn trends(log_dir: &Path, current_step: u64, days: u64) -> Result<[Option<f64>; 4], String>` — one pass over `measurements-day-*.jsonl` of the last `days` tank days up to `current_step` (missing files skipped, rows above `current_step` skipped, same chem-row filter as `inspect::history`), slope per `WATCHED` field.
  - `pub fn suggested_fraction(readings: &[Reading], p: &AdviceParams) -> Option<f64>` — `None` when none `over`; else worst `f = 1 − target_share·limit/now` over the `over` readings, rounded **up** to whole percent, clamped to `[min_change, max_change]`.
  - `pub fn readings_now(world: &World, p: &AdviceParams) -> [Reading; 4]` (from `world.conc_pool()`, `trend_per_day: None`; `now: None` and `over: false` for a non-finite value).
  - `pub fn next_change_step(world: &World) -> Option<u64>` — the next step that is a multiple of `round(every_days·DAY_S/DT_S)` after `world.step`, `None` when the changer is off or `fraction == 0` (mirror `run_devices`).

- [ ] **Step 1: Write failing tests:** `slope_of_a_straight_line` (points (0,1.0),(8640,3.0),(17280,5.0) → 2.0); `slope_needs_two_points` (`[]`, one point → None); `nothing_over_suggests_no_change`; `the_worst_reading_sets_the_change` (with `target_share` 0.8, no3 limit 0.16: now 0.20 → 0.36 → clamped 0.25; now 0.165 → 0.2242 → 0.23; now 0.161 → 0.2050 → 0.21; with a second reading over by less, the larger fraction wins); `a_small_excess_gets_the_least_change` (params with `target_share` 0.98: now 0.161 → 0.0261 → 0.03 → raised to `min_change` 0.05). Round up as `(f * 100.0 - 1e-9).ceil() / 100.0`; `a_missing_reading_is_never_over` (NaN in the pool → `now: None, over: false`); `trends_without_logs_are_none` (empty temp dir → `[None; 4]`); `trends_read_chem_rows` (write two day files with three chem rows rising in No3 → slope as computed; a row with step > current_step ignored); `next_change_follows_the_changer` (every 7 d at step 10 → 7·8640; off → None).
- [ ] **Step 2: Run** `cargo test -p reef --release advice::` — FAIL.
- [ ] **Step 3: Implement** per Interfaces.
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit.**

### Task 4: `GET api/advice`

**Files:**
- Modify: `crates/reef/src/serve/inspect.rs` (`Question::Advice`), `crates/reef/src/serve/http.rs` (route + handler), `crates/reef/src/serve/advice.rs` (`answer`)

**Interfaces:**
- Consumes: Tasks 2, 3.
- Produces: `pub fn world_part(world: &World) -> Value` in `advice.rs`, answered by `Question::Advice`; the handler then calls `trends` in `spawn_blocking` behind `app.reading` (as `history`) and merges. Answer shape (the client relies on these names):

```json
{ "feeding": { "suggested_g_day": 0.15, "cap_g_day": 2.27,
               "groups": [ { "group": "corals", "count": 4, "suggested_g_day": 0.15, "eaten_yesterday_g": 0.074 } ] },
  "water": { "due": true, "suggested_fraction": 0.23, "next_change_step": 604800,
             "readings": [ { "field": "No3", "now": 0.184, "limit": 0.16, "over": true, "trend_per_day": 0.0021 } ] },
  "step": 587520 }
```

  `trend_per_day` null when unknown or the log read failed (a failed read is logged with `note`, the answer still 200). Units: mol/m³ and mol/m³ per tank day.

- [ ] **Step 1: Write failing tests:** in `inspect.rs` `advice_answers_feeding_and_water` (tiny reef world: `feeding.groups[0].group == "corals"`, `water.readings.len() == 4`, `due == false` for a fresh tank, `suggested_fraction` null); `advice_is_due_when_nitrate_is_over` (set `pool[No3]` so conc = 2·limit → `due`, fraction 0.25). In `http.rs`'s tests (as `equipment` is tested there) `advice_route_is_public` (GET without key → 200 with `water`).
- [ ] **Step 2: Run** `cargo test -p reef --release advice` — FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** — PASS.
- [ ] **Step 5: Commit.**

### Task 5: Fast forward with choices

**Files:**
- Modify: `crates/reef/src/serve/maintenance.rs`, `crates/reef/src/serve/sim.rs` (`Request::FastForward`, `fast_forward`), `crates/reef/src/serve/http.rs` (`FastForwardBody`)

**Interfaces:**
- Consumes: `suggested_feed_g` (Task 2), `readings_now`, `suggested_fraction`, `AdviceParams::builtin` (Tasks 1, 3).
- Produces:
  - `#[derive(Clone, Debug, PartialEq, Deserialize)] #[serde(rename_all = "lowercase")] pub enum FeedChoice { Livestock, Feeder, None }` (default `Livestock`)
  - `#[derive(Clone, Debug, PartialEq, Deserialize)] #[serde(untagged)] pub enum WaterChoice { Named(WaterName), Custom { every_days: f64, fraction: f64 } }` with `#[serde(rename_all = "lowercase")] pub enum WaterName { Changer, Due, None }`; absent field = today's behaviour (new tank's default changer from params) — represent as `Option<WaterChoice>` = `None`.
  - `pub struct FastForwardPlan { pub feeding: FeedChoice, pub water: Option<WaterChoice> }` with `Default`.
  - `pub fn fast_forward_rules(world: &mut World, plan: &FastForwardPlan) -> Saved` — feeder: Livestock → `feed_for_the_day`; Feeder → unchanged; None → no times. Changer: `None` (absent) → params default; Changer → unchanged; Due → off (every_days 0); Custom → as given **after** the same check `SetWaterChanger` uses (`reef_core::equipment::validate`), refused with 422 before starting; None → off.
  - `pub fn before_step(world: &mut World, plan: &FastForwardPlan)` — at each day's first step: Livestock → `feed_for_the_day`; Due → if `suggested_fraction(&readings_now(..), p)` is `Some(f)`, an automatic water change of `f` via new `pub fn World::automatic_water_change(&mut self, fraction: f64)` in `reef-core/src/world.rs` (the body of the `Command::WaterChange` arm, no `Event::Command`; the arm calls it).
  - `Request::FastForward { days: u32, plan: FastForwardPlan }`; the log's command text stays `FastForward { days: n }` for a default plan and adds `, feeding: …, water: …` otherwise. `run-in` keeps its own `before_step` path (pass `&FastForwardPlan::default()` where it calls it today, or give it its own function — must stay behaviour-identical).
  - HTTP body: `{ "days": n, "feeding"?: "livestock"|"feeder"|"none", "water"?: "changer"|"due"|"none"|{ "every_days", "fraction" } }`; unknown values → 422 naming the field.

- [ ] **Step 1: Write failing tests** in `maintenance.rs`: `a_default_plan_is_todays_fast_forward` (existing `fast_forward_uses_the_default_water_change_and_restore_puts_everything_back` passes with `&FastForwardPlan::default()`); `my_feeder_is_kept` (Feeder → feeder unchanged after rules and `before_step` at step 0); `no_feeding_sets_no_meals`; `due_changes_water_only_when_over` (pool no3 below limit at a day's first step → pool unchanged; above → no3 lowered by the suggested share, and `drain_events()` holds no `Event::Command`); `restore_after_any_plan` (for each plan: rules then `restore` → feeder and changer equal to before). In `http.rs`: `fast_forward_body_parses_choices` (the four water forms, three feeding forms, bad `"feeding":"lots"` → 422). In `sim.rs`: update the existing `Request::FastForward { days }` uses to `{ days, plan: Default::default() }`.
- [ ] **Step 2: Run** `cargo test -p reef --release maintenance:: fast_forward` — FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** both suites — PASS, time noted (< 8 min).
- [ ] **Step 5: Commit.**

### Task 6: Key, menu gating and panel split

**Files:**
- Create: `crates/reef/client/js/key.js`, `crates/reef/client/js/lamp.js`
- Modify: `crates/reef/client/index.html` (menu, remove `#controls`, add `#care`, `#lamp`, `#fastforward` sections and the lock button/key form), `crates/reef/client/js/controls.js` (keep only the pure exports: `commandFor`, `explain`, `valuesOf`, `lampHeld`, `channelSwatches`; remove the class), `crates/reef/client/js/aquarium.js` (daily copies with roll back, time zone form), `crates/reef/client/js/menu.js`, `crates/reef/client/js/main.js`, `crates/reef/client/style.css`
- Test: `client-tests/menu.test.mjs`, `client-tests/controls.test.mjs`, `client-tests/aquarium.test.mjs`, new `client-tests/key.test.mjs`

**Interfaces:**
- Produces:
  - `menu.js`: `export const KEEPER_ENTRIES = ["care", "lamp", "shop", "fastforward", "aquarium"];` `export function entriesShown({ keyed, noTank }) -> string[]` — `["readouts","layers","species"]` plus: keyed & tank → all of `KEEPER_ENTRIES`; keyed & no tank → `["aquarium"]`. `Menu#setShown(names)` hides the other entries' buttons and closes an open panel whose entry is hidden.
  - `key.js`: `export class Key { constructor(lockButton, form, api); key: string|null; onChange: () => void; use(candidate): Promise<void>; forget(why: string): void; refused(err): void /* 401 → forget */ }` — the `useKey`/`forget`/attempt-counter logic moved from `Controls` unchanged in behaviour; the lock toggles the form when locked and forgets when unlocked; result text is shown beside the form.
  - `lamp.js`: `export class Lamp { constructor(root, api, keyNow, onRefused); setOpen(open); frame(frame); setChannelColours(c) }` — the caps and by-hand code moved from `Controls.fill`.
  - `aquarium.js`: gains copies list + `rollback(day)` (confirm text as before) and a time-zone form sending `SetUtcOffset`.
  - A shared helper for sending a command and saying its result: `export async function sendCommand(api, key, body) -> { step, saved }` in `controls.js` (throws the api error); each panel shows the result in its own `.result` line.

- [ ] **Step 1: Write failing tests:** `entriesShown` cases (no key; key+tank; key+no tank); `Menu.setShown` hides buttons and closes an open hidden panel (fakedom, as existing menu tests); `key.test.mjs`: accepted key sets `key` and calls `onChange`; 401 forgets and calls `onChange`; an answer for a replaced attempt is dropped (port the existing Controls key tests). `controls.test.mjs` keeps its pure-function tests; drop tests of the removed class.
- [ ] **Step 2: Run** `cargo test -p reef --release --test client client_unit_tests_pass` — FAIL.
- [ ] **Step 3: Implement**; `main.js` calls `menu.setShown(entriesShown(...))` on key change and on tank/no-tank change; `controls.onKey` consumers move to `key.onChange`.
- [ ] **Step 4: Run** — PASS. Start a local server, check in Chromium: visitor sees three entries and the lock; key shows the rest; lock hides them and closes an open keeper panel.
- [ ] **Step 5: Commit.**

### Task 7: Advice source and Care panel

**Files:**
- Create: `crates/reef/client/js/advice.js`, `crates/reef/client/js/care.js`
- Modify: `index.html` (`#care`), `main.js`, `style.css`, `client-tests/prose.test.mjs` (include `care.js`)
- Test: new `client-tests/advice.test.mjs`, `client-tests/care.test.mjs`

**Interfaces:**
- Consumes: `api/advice` shape (Task 4), `sendCommand`, `commandFor`, `valuesOf` (Task 6), `Key` (Task 6).
- Produces:
  - `advice.js`: `export const POLL_MS = 300000;` `export class AdviceSource { constructor(api, keyNow); latest: object|null; onChange: (advice) => void; refresh(): Promise<void>; frame(frame) /* stops polling while mode is FastForward or RunIn, refreshes once when it ends */; keyChanged() /* starts on key, stops and clears on none */ }`; pure `export function anyDue(advice) -> boolean` (`water.due`); `export function trendArrow(perDay, limit) -> "↑"|"↗"|"→"|"↘"|"↓"|""` — `""` for null; `|perDay| < 0.01·limit` → "→"; `< 0.05·limit` → "↗"/"↘"; else "↑"/"↓".
  - `care.js` pure: `export function defaultTimes(meals) -> number[]` (seconds: 1 → [43200]; 2 → [32400, 64800]; 3 → [32400, 48600, 64800]; 4 → [32400, 43200, 54000, 64800]); `export function perMealG(dayG, meals) -> number` (throws `"amount a day is not a number"` for non-finite or ≤ 0); `export function feedNowG(advice, feeder) -> number` (suggested / meals, or whole suggestion with no meals; 0 without advice); `export function massText(g) -> string` ("75 mg" under 1 g, rounded to whole mg; else "1.2 g"); `export function nextMeal(times_s, nowS) -> number|null`; `export function micromolar(molM3) -> string` (×1000, 3 significant figures).
  - `care.js` class: `export class Care { constructor(root, api, keyNow, onRefused); setOpen(open); show(advice, equipment, frame) }` — sections Feeding (advice block: suggested a day, eaten yesterday, one line per group "corals 150 mg", cap), Feed now (filled with `feedNowG`), Automatic feeder (on switch, meal buttons 1–4 that refill times with `defaultTimes`, `<input type=time>` per meal, amount a day, Use suggested, derived line "N mg a meal · next HH:MM", Save → `SetFeeder { times_s, grams: perMealG }`; off → `SetFeeder { times_s: [], grams: current per-meal }`), Water (badge "Change due" when `water.due`; table rows Nitrate/Phosphate/Ammonia/Nitrite with µmol/L now, arrow + per-day figure, limit; Change now filled with `round(suggested_fraction·100)` or empty; Automatic change on/every/percent/Save; "next in N d" from `next_change_step`, omitted when null), Targets (now from frame readings, inputs from equipment, one Save sending the changed ones in sequence), Skimmer (switch sends `SetSkimmer` on change). Re-reads `api/equipment` and calls `advice.refresh()` after each accepted command.
  - The menu's Care button gets class `due` (amber mark, `aria-label` "Care, advice due") while `anyDue(advice.latest)`.

- [ ] **Step 1: Write failing tests:** `defaultTimes` four cases; `perMealG(0.15, 2) === 0.075`, throws on `""`, `0`, `NaN`; `feedNowG` with 2 meals / no meals / null advice; `massText(0.0754) === "75 mg"`, `massText(1.234) === "1.2 g"`; `trendArrow` six cases incl. null; `nextMeal([32400, 64800], 50000) === 64800`, wraps to next day's first; `AdviceSource`: no request without key; one request on key; none while a frame says FastForward; one when it ends (fake api counting calls, fake timers). Care with fakedom: turning meals from 2 to 3 fills three time inputs with 09:00, 13:30, 18:00; Save sends `SetFeeder` with `grams` = day/3; empty amount shows the error in the result line and sends nothing.
- [ ] **Step 2: Run** `cargo test -p reef --release --test client client_unit_tests_pass` — FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** — PASS (prose test included). Browser check against a local server with a tank holding corals; screenshot Care at desktop and phone width.
- [ ] **Step 5: Commit.**

### Task 8: Fast forward panel

**Files:**
- Create: `crates/reef/client/js/fastforward.js`
- Modify: `index.html` (`#fastforward`), `main.js`, `style.css`, `client-tests/prose.test.mjs`
- Test: new `client-tests/fastforward.test.mjs`

**Interfaces:**
- Consumes: `AdviceSource` (Task 7), equipment answer, `explain` (Task 6), the HTTP body of Task 5.
- Produces: pure `export function fastForwardBody({ days, feeding, water, everyDays, percent }) -> object` (water `"custom"` → `{ every_days, fraction: percent/100 }`; throws on days not a whole number ≥ 1); `export function estimate({ days, feeding, water, advice, equipment }) -> { foodG: number|null, changes: number|null }` (food: livestock → suggested·days; feeder → meals·grams·days; none → 0. changes: changer/custom → floor(days/every_days); due → null shown as "when due"; none → 0); class `FastForward { constructor(root, api, keyNow, onRefused); setOpen(open); show(advice, equipment); frame(frame) }` — days buttons 1/3/7/14/30 + field, feeding radios (by livestock with "150 mg/d now", my feeder with its meals, none), water radios (my automatic change with its figures, when due, every N d P %, none), summary (Food ≈, Changes ≈, Dosers as set), Start button "Start N days" with a `confirm()` naming the choices, and while running a progress bar with "Day x of n" and nitrate from the frame; the form is disabled while running.

- [ ] **Step 1: Write failing tests:** `fastForwardBody` for each choice and the custom form; refuses days 0 and 1.5; `estimate` for livestock 7 days at 0.15 g/d → 1.05; feeder 2×0.075 → 1.05; changer every 7 d over 30 days → 4; due → null. Panel with fakedom: choosing "every" enables its two inputs; Start posts the body from the choices (fake api + confirm stub returning true).
- [ ] **Step 2: Run** client tests — FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** — PASS. Browser check: start a 1-day fast forward on the local server's scratch tank, screenshot the running state.
- [ ] **Step 5: Commit.**

### Task 8b: A click opens the organism's sheet

**Files:**
- Modify: `crates/reef/client/js/inspector.js` (`Selection`), `crates/reef/client/js/main.js`, `crates/reef/client/index.html` (`#selection`: drop the `name` button)
- Test: `client-tests/inspector.test.mjs`

**Interfaces:**
- Consumes: `Key` (Task 6) for `keyNow`.
- Produces: `Selection` gains `context.onSelect(pick)` called by `select(pick)` with the new pick or `null`; `main.js` wires it to `inspector.showColony(pick.id)` for a pick, and to closing the Inspector for `null` (only when the Inspector shows a colony, not a cell sheet). The bar is shown only when a pick exists **and** a key is held (Remove/Cut); `context.onName` and the name button are removed. Escape with a selection deselects (and so closes the sheet).

- [ ] **Step 1: Write failing tests** (fakedom, as the existing Selection tests): a hit on a colony calls `onSelect` with its id once; a hit on nothing calls `onSelect(null)`; without key the bar stays hidden after a pick; with key it shows Remove (and Cut stalk for a stalk); there is no `[data-sel="name"]` button.
- [ ] **Step 2: Run** client tests — FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** — PASS. Browser check: click a coral as visitor → sheet opens, no bar; as keeper → sheet plus bar with Remove.
- [ ] **Step 5: Commit.**

### Task 9: Browser tests, documents, look

**Files:**
- Modify: `crates/reef/client-tests/keeper-browser.mjs` (open the lock, not `#controls`; check keeper entries appear; open Care and Fast forward; check a visitor sees no Shop/Aquarium/Care), any other `*-browser.mjs` touching `#controls`; `README.md` and wire notes that describe Controls or `api/fast-forward`; `docs/art/ui/screens-2026-12-07/` (new screenshots)
- Test: `cargo test -p reef --release` (browser tests included)

- [ ] **Step 1: Update the browser tests** as listed; run `cargo test -p reef --release --test client` — PASS.
- [ ] **Step 2: Update documents** (README panel list; wire notes: `GET api/advice` shape, fast-forward body).
- [ ] **Step 3: Screenshots** of visitor menu, keeper menu, Care, Lamp, Fast forward, Aquarium at 1920×1080 and 390×844 into `docs/art/ui/screens-2026-12-07/keeper-*.png`; look at each, fix what is off.
- [ ] **Step 4: Run both full suites** in release, note the time (< 8 minutes).
- [ ] **Step 5: Commit and push**; show the owner the screenshots.
