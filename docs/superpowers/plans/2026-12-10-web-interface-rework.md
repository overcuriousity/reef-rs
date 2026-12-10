# Web Interface Rework & Fixes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rework the web interface's Species (living-tank summary) and Shop (searchable, retractable catalog) panels, redesign stream turbines smaller and hidden by default, switch phones to tank-only mode, polish desktop Quiet Instrument styling, and fix all audited data-wiring, interaction, and rendering bugs.

**Architecture:** Save format stays at 18 and wire protocol stays at 11 (additive JSON fields + new `GET /api/living` endpoint). Daily per-species summaries are tracked via `#[serde(skip)]` in-memory accumulators rotated at `FLOW_AT` and logged once per tank day as `"kind": "species_day"` rows in `measurements-day-*.jsonl`, with a server-side per-day cache (backfilling corals and microbes from older logs). All browser UI changes stay within embedded vanilla ES modules under `crates/reef/client/`.

**Tech Stack:** Rust (`reef-core`, `reef` with `axum`, `serde_json`, `include_dir`), Vanilla ES Modules (`crates/reef/client/js/*.js`), CSS (`crates/reef/client/style.css`), Rust integration tests (`cargo test --release`), Node client tests (`crates/reef/client-tests/*.test.mjs` when `node` is installed).

**Spec:** [2026-12-10-web-interface-rework-design.md](file:///home/user01/Projekte/reef-rs-stage3/docs/superpowers/specs/2026-12-10-web-interface-rework-design.md)

## Global Constraints

- Always build and test in release (`cargo test -p reef-core --release` and `cargo test -p reef --release`); combined normal test runtime must stay under 8 minutes (`CLAUDE.md`).
- Normal tests are unit tests on tiny worlds (a few steps at most); no normal test simulates a full tank day (8,640 steps) or more (`CLAUDE.md`).
- Save format remains `VERSION = 18` (no breaking bincode changes to serialized `World` structs).
- Wire protocol remains `11` (only additive JSON fields and new routes; `diag.html` updated to `11`).
- Panels carry concise labels and values only (static strings in `index.html` and panel JS modules must stay `≤ 6` words to pass `crates/reef/client-tests/prose.test.mjs`); species origin/care prose comes from server `sheet.toml` responses, never hardcoded in JS.
- No external fonts, CDN assets, or third-party JS dependencies; client files stay embedded via `include_dir!`.
- Quiet Instrument palette: room `#05090A`, panel `#0D1416`, panel alt `#142023`, frame `#536166`, primary text `#E5ECEB`, muted `#93A3A6`, active/focus `#A7D9CD` / `#28473F`, warning `#D7B77A`, danger `#D0837A`; square 1 px frames, no `border-radius` or decorative `text-shadow` on UI plates.

## Review Focus

- **Rollback / import / new-tank invalidation of the 30-day living cache:** After a rollback to an earlier day or tank replacement, `/api/living` must never return stale cached future-day counts or events from the abandoned timeline; tested in Task 2.
- **Empty / brand-new / zero-coral / zero-log tanks in `/api/living` and `Species`:** A fresh tank with no `measurements-day-*.jsonl` files or no corals yet must return valid zeroed 30-day deltas (not NaN, null division, or 500) and render cleanly; tested in Task 2 and Task 4.
- **Unauthenticated vs. authenticated Shop transitions:** Locking or unlocking while Shop is open (or mid-drag) must immediately toggle `"Read-only · unlock to buy"`, drag handlers, and the `Front | Middle` layer selector with its active cue, and cancel any in-progress drag; tested in Task 5.
- **Phone resize cleanup while panels/layers/inspectors are open:** Shrinking a desktop window to `≤ 600 px` with Readouts, Layers, Inspector, or a selected coral open must immediately dismiss overlays, clear outlines, and halt 1 Hz inspector/layer polling; tested in Task 9.
- **Pixel-level occlusion and click hit-testing on rotated Trochus sprites:** A Trochus crawling behind foreground rock/coral must have occluded pixels clipped (not drawn on top), and clicking any non-transparent part of its `17 × 17` shell must pick the snail; tested in Task 8.

---

### Task 1: Per-species daily accumulators, microbe grouping, & `species_day` log rows (`reef-core`)

**Files:**
- Modify: `crates/reef-core/src/coral/mod.rs`
- Modify: `crates/reef-core/src/animal/mod.rs`
- Modify: `crates/reef-core/src/world.rs`
- Modify: `crates/reef-core/src/measure.rs`
- Test: `crates/reef-core/src/measure.rs` (unit tests), `crates/reef-core/src/world.rs` (unit tests)

**Interfaces:**
- Produces:
  - `reef_core::coral::CoralSpeciesDay { fixed_c: f64, burnt_c: f64, eaten_c: f64, spawned: u32, split: u32, died: u32 }` and `#[serde(skip)] pub today_by_species: Vec<CoralSpeciesDay>`, `pub yesterday_by_species: Vec<CoralSpeciesDay>` on `Corals`.
  - `reef_core::animal::AnimalSpeciesDay { eaten_c: f64, burnt_c: f64, born: u64, died: u64, caught: u64, exported: u64, eggs: f64, settled: f64 }` and `#[serde(skip)] pub today_by_species: Vec<AnimalSpeciesDay>`, `pub yesterday_by_species: Vec<AnimalSpeciesDay>` on `Animals`.
  - `pub fn reef_core::measure::microbe_group(abilities: u8) -> &'static str` returning `"diatoms" | "phototrophs" | "grazers" | "nitrifiers" | "denitrifiers" | "heterotrophs" | "other"` by mutually exclusive precedence: `Shell`, `Photo`, `Graze`, `AmmOx | NitOx`, `Denit`, `AerobicHet`, else `"other"`.
  - `pub fn reef_core::measure::species_day_row(world: &World) -> serde_json::Value` building the `"kind": "species_day"` JSON payload, emitted once per tank day in `LogWriter::record()` when `step > 0 && step.is_multiple_of(STEPS_PER_DAY)`.

- [ ] **Step 1: Write failing unit tests in `crates/reef-core/src/measure.rs`**

Add tests:
1. `microbe_group_precedence_is_mutually_exclusive`: asserts `Photo|Shell` → `"diatoms"`, `Photo|NFix` → `"phototrophs"`, `Graze` → `"grazers"`, `AmmOx` → `"nitrifiers"`, `NitOx` → `"nitrifiers"`, `AerobicHet|Denit` → `"denitrifiers"`, `AerobicHet` → `"heterotrophs"`, `NFix` → `"other"`, `0` → `"other"`.
2. `species_day_row_is_written_at_day_boundary_with_pools`: on a tiny world with corals, visible + pooled copepods, and trochus, sets `w.step = STEPS_PER_DAY`, calls `log.record(&w, &[])`, and asserts one `"kind": "species_day"` row exists with `"corals"`, `"animals"` (including hidden pool heads), and `"microbes"` arrays whose microbe carbon sums to `world.reg.strains` total carbon within `1e-12`.
3. `save_format_18_roundtrip_unchanged`: asserts saving and reloading a tiny world still uses `save::VERSION == 18` and succeeds with `#[serde(skip)]` fields defaulted.

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test -p reef-core --release microbe_group_precedence_is_mutually_exclusive`
Expected: FAIL (unresolved `microbe_group`).

- [ ] **Step 3: Implement per-species accumulators, `microbe_group`, and `species_day` logging**

- In `crates/reef-core/src/coral/mod.rs`: add `CoralSpeciesDay` and `#[serde(skip)] pub today_by_species` / `yesterday_by_species` on `Corals` with helper methods (`record_metabolism`, `record_spawn`, `record_split`, `record_died`). Wire calls in `world.rs` where `corals.today` and coral lifecycle events (`CoralSpawned`, `CoralSplit`, `CoralDied`) are booked.
- In `crates/reef-core/src/animal/mod.rs`: add `AnimalSpeciesDay` and `#[serde(skip)] pub today_by_species` / `yesterday_by_species` on `Animals` with helper methods (`record_ate`, `record_burnt`, `record_born`, `record_died`, `record_caught`, `record_exported`, `record_eggs`, `record_settled`). Wire calls in `world.rs` where `animals.today`, `pool::step`, `spawn`, and `larvae` book counts and carbon.
- In `World::end_corals_day()` (`crates/reef-core/src/world.rs:3065-3073`): rotate `corals.today_by_species` → `yesterday_by_species` and `animals.today_by_species` → `yesterday_by_species`.
- In `crates/reef-core/src/measure.rs`: implement `microbe_group(abilities: u8) -> &'static str`, `species_day_row(world: &World) -> Value`, and emit `species_day_row(world)` in `LogWriter::record()` when `step > 0 && step.is_multiple_of(STEPS_PER_DAY)`.

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p reef-core --release --lib measure::tests`
Expected: PASS.

- [ ] **Step 5: Commit**

Commit changes to `reef-core` (if git worktree is accessible from host; otherwise note uncommitted state for final commit).

---

### Task 2: `GET /api/living` endpoint, 30-day cached log reader, & `Frame` coral/animal carbon (`reef`)

**Files:**
- Create: `crates/reef/src/serve/living.rs`
- Modify: `crates/reef/src/serve/mod.rs`
- Modify: `crates/reef/src/serve/frame.rs:106-135,380-430`
- Modify: `crates/reef/src/serve/wire.rs:740-770`
- Modify: `crates/reef/src/serve/inspect.rs:24-150`
- Modify: `crates/reef/src/serve/http.rs:105-196,950-990`
- Test: `crates/reef/src/serve/living.rs` (unit tests), `crates/reef/tests/serve.rs`

**Interfaces:**
- Consumes: `reef_core::measure::{microbe_group, species_day_row}`, `World`, `AppState::reading`, `AppState::store_log_dir`.
- Produces:
  - Additive fields `corals_c: f64` and `animals_c: f64` on `serve::frame::Readings` (wire protocol stays 11).
  - `serve::living::LivingCache` (thread-safe `Mutex<HashMap<u64, DaySummary>>` stored on `AppState` with `clear()` called whenever `AppState` is rebuilt or rolled back).
  - `pub fn serve::living::world_part(world: &World) -> Value` and `pub fn serve::living::with_history(live: Value, log_dir: &Path, current_step: u64, cache: &LivingCache) -> Value`.
  - Route `GET /api/living` under `questions` (`limit_questions` middleware), returning `{ step, day, window_days: 30, corals: [...], animals: [...], microbes: [...] }`.
    - Each coral entry: `{ name, latin, colonies, dead_colonies, adrift, cells, patches, carbon_c, skeleton_mol, metabolism: { fixed_c, burnt_c, eaten_c }, reproduction: { spawned, split, attached }, wellbeing: { reserve_share, stress, ext_mean, bleached_share }, delta_30d: { days, carbon_c, carbon_pct, colonies, cells, died } }`.
    - Each animal entry: `{ name, latin, plan, heads, visible_heads, hidden_heads, larvae, carbon_c, metabolism: { eaten_c, burnt_c }, reproduction: { born, eggs, settled, brooding }, wellbeing: { reserve_share, harm }, delta_30d: { days, heads, heads_pct, born, settled, died } }`.
    - Each microbe group entry: `{ group, label, strains, carbon_c, open_water_share, delta_30d: { days, carbon_c, carbon_pct, born, died } }`.

- [ ] **Step 1: Write failing unit tests in `crates/reef/src/serve/living.rs` and `crates/reef/tests/serve.rs`**

Add tests:
1. `living_empty_tank_returns_valid_zeroes_without_logs`: tiny world with no log dir and no corals returns valid JSON with finite numbers (no NaN), `corals: []`, microbe groups summing to total strain carbon, and `delta_30d.days == 0`.
2. `living_aggregates_species_day_and_backfills_legacy_logs`: writes a day-1 legacy log (only `corals`, `strains`, `event` rows) and a day-2 `"species_day"` log, calls `with_history` at day 3, and verifies 30-day growth (`carbon_c`, `heads`), `born`, and `died` counts match exact expected values.
3. `living_cache_invalidates_after_rollback`: loads day 1..3 into `LivingCache`, calls `cache.clear()` (and also tests that rows above `current_step` are ignored), writes revised day-2 log, and verifies `/api/living` reflects the revised timeline without stale day-3 data.
4. `frame_readings_carry_corals_and_animals_carbon`: asserts `Frame::from_world` populates `readings.corals_c` and `readings.animals_c` (including hidden copepod pools) matching `world.corals.elements().c` and `world.animals` total carbon.

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test -p reef --release living`
Expected: FAIL (module `living` does not exist).

- [ ] **Step 3: Implement `serve::living`, `Readings` additions, and `GET /api/living` route**

- Create `crates/reef/src/serve/living.rs` implementing `LivingCache`, `world_part`, `read_day_summary` (prefers `"species_day"`, falls back to scanning last `corals`/`strains` row and `event` rows for legacy day files), and `with_history` (reads up to 30 completed days before `current_step / STEPS_PER_DAY`, caching completed days; never caches the in-progress current day).
- Update `crates/reef/src/serve/frame.rs` & `wire.rs` to compute and serialize `corals_c` and `animals_c` in `Readings`.
- Add `Question::Living` in `inspect.rs`, `living_cache: Arc<LivingCache>` in `AppState`, route `GET /api/living` in `http.rs` (mirroring `advice` handler using `app.asking` + `app.reading`), and clear `living_cache` on rollback (`http.rs::rollback` / `keeper.rs::restore`).

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p reef --release --lib living && cargo test -p reef --release --test serve`
Expected: PASS.

- [ ] **Step 5: Commit**

---

### Task 3: Extend `/api/species` and `/api/species/{name}` for sold animals (`reef`)

**Files:**
- Modify: `crates/reef/src/serve/inspect.rs:167-275,315-345`
- Test: `crates/reef/src/serve/inspect.rs` (unit tests)

**Interfaces:**
- Consumes: `World::animals.defs` (`AnimalDef` with `def.sheet`, `def.forager`, `def.body`, `def.diet`), `serve::advice::AdviceParams::builtin()`, `reef_core::animal::body::reachable_c` (or film biomass above `graze_refuge`).
- Produces:
  - `GET /api/species` returns coral entries (`kind: "coral"`, existing fields) followed by sold animal entries (`kind: "animal"`, `name`, `latin`, `plan`, `forms: []`, `represents`, `stock`, `suggested`).
  - `GET /api/species/{name}` for a sold animal returns `{ kind: "animal", name, latin, origin, plan, sheet, represents, stock, suggested, current_heads, suggested_heads, walks_glass, needs: { temp_min_c, temp_max_c, o2_min, tan_tol, no2_tol, stocking_l_per_head, feeds_on }, checks: [ { need, met, value, limit? } ... ] }` using the exact spec thresholds:
    - `temperature`: `temp_min <= temp_c <= temp_max`
    - `oxygen`: `o2 >= 2.0 * o2_min`
    - `ammonia`: `tan <= advice.tan_limit.min(0.1 * tan_tol)`
    - `nitrite`: `no2 <= advice.no2_limit.min(0.1 * no2_tol)`
    - `food`: edible grazeable film biomass above `graze_refuge` (`> 0.0`)
    - `stocking`: `current_sim < suggested` (with `value: current_heads`, `limit: suggested_heads`).
  - `GET /api/species/{name}` for corals adds `kind: "coral"` without breaking any existing field.

- [ ] **Step 1: Write failing unit tests in `crates/reef/src/serve/inspect.rs`**

Add tests:
1. `species_list_includes_corals_and_sold_animals`: asserts `/api/species` lists `pocillopora_damicornis`, `pulsing_xenia` (`kind: "coral"`) and `trochus` (`kind: "animal"`), and excludes `tisbe` (not sold).
2. `animal_species_sheet_checks_thresholds_accurately`: tests `Question::Species { name: "trochus" }` on:
   - a clean, oxygenated tank with film and 0 trochus → `temperature`, `oxygen`, `ammonia`, `nitrite`, `food`, `stocking` all `met: true`, and `sheet.summary`/`care` populated from `animals/trochus/sheet.toml`.
   - elevated TAN (`0.02 mol/m³`, above `advice.tan_limit` 0.0118 though well below `tan_tol` 1.2) → `ammonia` check has `met: false`.
   - low O₂ (`0.09 mol/m³`, below `2 * o2_min = 0.12`) → `oxygen` check has `met: false`.
   - tank stocked to `suggested` trochus → `stocking` check has `met: false`.
3. `species_fit_and_places_reject_animal_species_cleanly`: asserts `Question::Fit` / `Question::Places` for `"trochus"` returns `InspectError::BadRequest` (400), not 500.

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test -p reef --release species_list_includes_corals_and_sold_animals`
Expected: FAIL (`trochus` not returned).

- [ ] **Step 3: Implement animal support in `inspect.rs`**

Update `species_known()`, `species_list()`, `species()`, `fit()`, and `places_of()` in `crates/reef/src/serve/inspect.rs`.

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p reef --release --lib serve::inspect::tests`
Expected: PASS.

- [ ] **Step 5: Commit**

---

### Task 4: Reworked Species panel — Living Tank Summary (`sheets.js`, `index.html`, `main.js`)

**Files:**
- Modify: `crates/reef/client/js/sheets.js`
- Modify: `crates/reef/client/index.html:75-79`
- Modify: `crates/reef/client/js/main.js:134,251-255`
- Test: `crates/reef/client-tests/sheets.test.mjs`, `crates/reef/client-tests/prose.test.mjs`

**Interfaces:**
- Consumes: `GET api/living` (Task 2).
- Produces:
  - Pure formatting helpers in `sheets.js`: `livingSections(answer)` returning structured rows for Corals, Animals, and Microbes (numbers, metabolism, reproduction, wellbeing, 30-day growth & deaths), keeping every static label `≤ 6` words.
  - `Sheets` class (`setOpen(open)`, `wake()`, `refresh()`) polling `api/living` every `10000 ms` while open (paused when hidden or not live, retrying with `retryDelayMs`). No `sheetOpen` / `fitAt` tank-click interception anymore.

- [ ] **Step 1: Write failing client tests in `crates/reef/client-tests/sheets.test.mjs`**

Replace/update tests to verify:
1. `livingSections` formats coral, animal (including visible + hidden head counts), and microbe entries with numbers, metabolism, reproduction, wellbeing, and 30-day delta/deaths (including clean `"–"` / `"0"` handling when `delta_30d.days === 0`).
2. `Sheets` fetches `api/living` on `setOpen(true)`, renders the three sections (omitting empty sections or showing `"Nothing living yet"` when empty), and stops polling on `setOpen(false)`.

- [ ] **Step 2: Implement reworked `sheets.js`, update `index.html` `#species` header & `main.js` wiring**

- Remove the `"All species"` back button from `#species` in `index.html` (no longer a two-level drill-down).
- Rewrite `crates/reef/client/js/sheets.js` to render the living-tank summary from `api/living`, using compact `<dl>` / table label-value blocks per species/group.
- Update `main.js`: remove `sheets.sheetOpen` click hijack (fit-check moves to `shop` in Task 5), and call `sheets.wake()` in `visibilitychange` and `onStatus("live")`.

- [ ] **Step 3: Verify tests (including `prose.test.mjs` check)**

Run: `cargo test -p reef --release --test client` (and inspect all string literals in `sheets.js` against `prose.test.mjs`'s `≤ 6` word rule if `node` is absent).
Expected: PASS.

- [ ] **Step 4: Commit**

---

### Task 5: Reworked Shop panel — Searchable, Retractable Catalog & Animal Drag Preview (`shop.js`, `menu.js`, `ghost.js`, `index.html`, `main.js`)

**Files:**
- Modify: `crates/reef/client/js/shop.js`
- Modify: `crates/reef/client/js/menu.js:65-75`
- Modify: `crates/reef/client/js/ghost.js`
- Modify: `crates/reef/client/index.html:20-29,80-86`
- Modify: `crates/reef/client/js/main.js:143-156,247-269`
- Test: `crates/reef/client-tests/shop.test.mjs`, `crates/reef/client-tests/menu.test.mjs`, `crates/reef/client-tests/prose.test.mjs`

**Interfaces:**
- Consumes: `GET api/species`, `GET api/species/{name}` (Task 3), `trochusSprite` (`trochus.js`), `sheetRows` / `fitRows` helpers (moved into `shop.js` or shared helper), `Key`.
- Produces:
  - `menu.js`: `PUBLIC_ENTRIES = ["readouts", "layers", "species", "shop"]` (Shop visible without key when a tank exists; hidden when `noTank`).
  - `shop.js`:
    - Pure `filterCards(cards, query)` matching latin name, internal name, colour form, kind, origin, or diet/needs case-insensitively.
    - Pure `animalSurfaceNearby(scene, layer, x, y)` checking whether a rock/sand surface exists within 4 fine cells (or always true for `"glass"` over front water) for live drag feedback.
    - `Shop`: search `<input type="search" data-shop="search">`, clear `"Read-only · unlock to buy"` badge (`data-shop="readonly"`) when unauthenticated, key-holder layer toggle with unmistakable active cue (`Selected: Middle (rock)` vs `Selected: Front (foreground / glass)`), retractable accordion cards (collapsed by default, at most one expanded), explicit `"Check place"` toggle button (`aria-pressed`) in expanded coral cards routing canvas clicks via `shop.checkingFit` + `shop.fitAt(layer, x, y)`.
  - `ghost.js`: `animalGhostImage(sprite, tankW, px, py, valid)` rendering a translucent Trochus sprite ghost on the tank overlay.

- [ ] **Step 1: Write failing client tests in `crates/reef/client-tests/shop.test.mjs` and `menu.test.mjs`**

Add/update tests:
1. `menu.test.mjs`: `entriesShown({ keyed: false, noTank: false })` includes `"shop"`; `entriesShown({ keyed: false, noTank: true })` omits `"shop"`.
2. `shop.test.mjs`:
   - `filterCards` matches latin, form, origin, and food keywords case-insensitively.
   - All cards render collapsed (`aria-expanded="false"`) by default; clicking a header expands it and collapses any previously open card (accordion).
   - Unauthenticated mode displays `"Read-only · unlock to buy"`, hides the layer toggle, and disables dragging; unlocking hides the read-only note, shows the layer toggle with `"Selected: Middle (rock)"` / `"Selected: Front (foreground / glass)"`, and enables dragging; locking mid-drag cancels the drag.
   - Expanded coral card shows needs/checks + `"Check place"` button; only when `"Check place"` is pressed does `shop.checkingFit` return `true`.
   - Animal card renders server-supplied `sheet` & `checks` (zero hardcoded `"snails"` text) and dragging shows a Trochus ghost + verdict label.

- [ ] **Step 2: Implement Shop rework, Menu visibility, and Trochus ghost preview**

- Update `crates/reef/client/index.html`: remove `class="keeper" hidden` from Shop menu button; add search input, read-only badge, and active layer cue element to `#shop`.
- Update `crates/reef/client/js/menu.js`: include `"shop"` in public entries when `!noTank`.
- Update `crates/reef/client/js/ghost.js`: add `animalGhostImage(...)`.
- Update `crates/reef/client/js/shop.js`: build cards from `/api/species` + `/api/species/{name}` (both corals and sold animals), implement search filter, accordion expand/collapse, explicit `"Check place"` toggle, clear read-only banner, unmistakable `Front | Middle` active cue, and Trochus drag ghost + surface validation.
- Update `crates/reef/client/js/main.js`: replace `sheets.sheetOpen` check with `shop.checkingFit` → `shop.fitAt(at.layer, at.x, at.y)`.

- [ ] **Step 3: Verify tests**

Run: `cargo test -p reef --release --test client`
Expected: PASS.

- [ ] **Step 4: Commit**

---

### Task 6: Readouts, Lamp (Moonlight + defaults), Fast forward, Aquarium/NewTank, & `diag.html` fixes

**Files:**
- Modify: `crates/reef/client/js/readouts.js`
- Modify: `crates/reef/client/js/lamp.js`
- Modify: `crates/reef/client/js/controls.js`
- Modify: `crates/reef/client/index.html:100-125`
- Modify: `crates/reef/client/js/fastforward.js:120-127`
- Modify: `crates/reef/client/js/newtank.js:80-187`
- Modify: `crates/reef/client/js/aquarium.js:70-188`
- Modify: `crates/reef/client/diag.html`
- Test: `crates/reef/client-tests/readouts.test.mjs`, `crates/reef/client-tests/lamp.test.mjs`, `crates/reef/client-tests/controls.test.mjs`, `crates/reef/client-tests/fastforward.test.mjs`, `crates/reef/client-tests/newtank.test.mjs`, `crates/reef/client-tests/prose.test.mjs`

**Interfaces:**
- Consumes: `Readings.corals_c`, `Readings.animals_c` (Task 2), `Command::SetMoonlight` (`wire.rs:529`).
- Produces:
  - `controls.js`: `commandFor("SetMoonlight", { lunar, percents, start, end })` → `{ SetMoonlight: { lunar, levels, start_s, end_s } }`.
  - `lamp.js`: Moonlight section in `#lamp` (`data-lamp="moonlight"`), `frame(frame)` storing latest `frame.lamp` and tank local time so "By hand" defaults to live levels when on schedule.
  - `readouts.js`: `eventText()` formatting all 19 `Event` variants; `modeText()` handling `RunIn`; `compositionWithLife(strains, readings)` including corals and animals carbon; `READINGS` including `omega_arag`, `pom_c`, `drift_c`, `moon_lit`, `larvae_n`; `CHART_FIELDS` including `omega_arag` and `par_surface`.
  - `newtank.js`: accepts `onRefused` callback and calls it on `api/layout` and `api/tank/new` failures.
  - `diag.html`: `PROTOCOL = 11`, handles `NoTank`/`RunIn`, renders `back`, `glass`, and `copepods`.

- [ ] **Step 1: Write failing tests in `readouts.test.mjs`, `lamp.test.mjs`, `controls.test.mjs`, `fastforward.test.mjs`, `newtank.test.mjs`**

Add tests covering:
1. `readouts.test.mjs`: every Stage 2/3 event kind formats to plain words (`≤ 6` words, no `{` JSON); `modeText` for `RunIn` (active and failed); `compositionWithLife` includes corals and animals; `forPeople` outputs `omega_arag`, `pom_c`, `drift_c`, `moon_lit`, `larvae_n`; `CHART_FIELDS` includes `omega_arag` and `par_surface`.
2. `controls.test.mjs` & `lamp.test.mjs`: `commandFor("SetMoonlight", ...)` produces valid JSON; Lamp renders Moonlight section (lunar toggle, start/end `HH:MM`, 0–20 % sliders) and sends `SetMoonlight`; opening Lamp on schedule initializes "By hand" sliders to live `frame.lamp` instead of 100 %.
3. `fastforward.test.mjs`: changing custom water-change `%` input to `0` immediately updates `Changes` estimate to `0`.
4. `newtank.test.mjs`: 401 from `api/layout` invokes `onRefused`.

- [ ] **Step 2: Implement changes in `readouts.js`, `controls.js`, `lamp.js`, `fastforward.js`, `newtank.js`, `aquarium.js`, `index.html`, and `diag.html`**

- Add `"Local"` button to Aquarium's time zone form (`-new Date().getTimezoneOffset()`).
- Fix Lamp strength `<output>` CSS class so `"1000 µmol/m²/s"` never clips or wraps awkwardly.
- Update `diag.html` to protocol 11.

- [ ] **Step 3: Verify tests**

Run: `cargo test -p reef --release --test client`
Expected: PASS.

- [ ] **Step 4: Commit**

---

### Task 7: Layers (drop Animals overlay, front-glass microbe toggle, View section) & Inspector fixes

**Files:**
- Modify: `crates/reef/client/js/layers.js`
- Modify: `crates/reef/client/js/inspector.js`
- Modify: `crates/reef/client/js/main.js:132-270`
- Modify: `crates/reef/client/index.html:61-74`
- Modify: `crates/reef/src/serve/inspect.rs:519-578` (optional live forager top inputs/outputs in `/api/animal/{id}`)
- Test: `crates/reef/client-tests/layers.test.mjs`, `crates/reef/client-tests/inspector.test.mjs`, `crates/reef/src/serve/inspect.rs`

**Interfaces:**
- Consumes: `/api/layer/{name}` (`glass`, `glass_tile`), `/api/cell` (`pore`, `back`, `glass`, `copepods`), `/api/patch`, `/api/animal/{id}`.
- Produces:
  - `layers.js`: `LAYERS` without `"animals"` (8 layers); microbe surface sub-toggle (`Rock & sand | Front glass`, `data-l="surface"`); `layerImage()` rendering `answer.glass` tiles when `surface === "glass"`.
  - `index.html` `#layers`: separated `"Overlays"` and `"View"` headings (`Brightness`, `Turbines`, `Zoom` readout + `1×` reset button).
  - `inspector.js`:
    - `showCell()` renders `pore` chemistry, `back` (strains + hidden copepods), `glass` (front-glass film strains), and `copepods` (hidden pool young/adult/carbon).
    - `renderColony()` no longer renders duplicate `Take out` button (`#selection`'s `Remove` is the single coral removal control).
    - `takeOutAnimal()` calls `this.onAccepted()` on success and `this.onRefused(err)` on error.
    - `renderAnimal()` renders live senses/outputs when returned by `/api/animal/{id}` for foragers.
  - `main.js`: clicking a coral while `layers.name !== null` calls `inspector.showPatch(layer, fx, fy)` (using fine cell under click); clicking an animal calls `selection.select(null)` before `inspector.showAnimal(...)`; wires `inspector.onAccepted` and `inspector.onRefused`.

- [ ] **Step 1: Write failing tests in `layers.test.mjs`, `inspector.test.mjs`, and `serve/inspect.rs`**

Add tests:
1. `layers.test.mjs`: `"animals"` is not in `LAYERS`; switching microbe layer to `"glass"` renders `answer.glass` tiles at `glass_tile * cellPx` resolution.
2. `inspector.test.mjs`:
   - `showCell()` displays `pore` readings, `copepods` counts, `back` strains/copepods, and `glass` film strains when present.
   - `renderColony()` does not render a `take-out` button.
   - `takeOutAnimal()` calls `onAccepted` on 200 and `onRefused` on 401.
3. `serve/inspect.rs`: `Question::Animal` for a forager includes `inputs` and `outputs` (non-empty numeric arrays).

- [ ] **Step 2: Implement Layers, Inspector, `inspect.rs`, and `main.js` updates**

- [ ] **Step 3: Verify tests**

Run: `cargo test -p reef --release --lib serve::inspect::tests && cargo test -p reef --release --test client`
Expected: PASS.

- [ ] **Step 4: Commit**

---

### Task 8: Trochus hit-testing & occlusion, Xenia `hitStalk` outline, leaner hidden-by-default turbines, & zoom badge

**Files:**
- Modify: `crates/reef/client/js/animals.js`
- Modify: `crates/reef/client/js/coralscene.js:505-580`
- Modify: `crates/reef/client/js/ghost.js:160-189`
- Modify: `crates/reef/client/js/pumps.js`
- Modify: `crates/reef/client/js/view.js`
- Modify: `crates/reef/client/js/main.js:85-107,175-186,282-290`
- Modify: `crates/reef/client/index.html:11-18,64`
- Test: `crates/reef/client-tests/animals.test.mjs`, `crates/reef/client-tests/ghost.test.mjs`, `crates/reef/client-tests/pumps.test.mjs`

**Interfaces:**
- Produces:
  - `animals.js`:
    - `animalAt(animals, placeAt, px, py, spriteOf = null)`: when `spriteOf(i)` returns a sprite, checks hit within the sprite's rendered bounding box / non-zero pixels (with `PICK_PX` margin); otherwise checks `PICK_PX` around `(p.px, p.py)`.
    - `drawSprite(pixels, tankW, tankH, sprite, colours, x, y, d, haze, hidden = null, hideDepth = d)`: skips any sprite pixel where `hidden(px + 0.5, py + 0.5, hideDepth)` is true.
  - `ghost.js` & `inspector.js`: `outlineImage(hits, w, h, target)` unchanged signature — add `Selection.stalkShapeIndex()` in `inspector.js` mapping `(colonyIndex(), pick.stalk)` to the global index in `stalksNow()`; `main.js` passes `cs.hitStalk` and `selection.stalkShapeIndex()` when `>= 0`, else `cs.hitColony` and `selection.colonyIndex()`.
  - `pumps.js`: leaner nano-wavemaker sprite `PUMP_W = 26, PUMP_H = 14` (slim pad, compact tapered motor body, narrow shroud, spinning 3-blade impeller).
  - `main.js` & `index.html`: `pumpsShown` defaults to `false` (`localStorage.getItem("reef.pumps") === "on"`); `<input type="checkbox" data-view="pumps">` unchecked by default; `#zoom-badge` button shown when `view.pan.zoom > 1` (displays `${zoom}×`, clicks reset `view.zoomTo(1, ...)`), plus View section zoom readout/reset synced via `view.onPlace`.

- [ ] **Step 1: Write failing tests in `animals.test.mjs`, `ghost.test.mjs`, `pumps.test.mjs`**

Add tests:
1. `animals.test.mjs`:
   - `animalAt` picks a Trochus when clicking on the top of its `17 × 17` shell (8 px above the foot anchor), not only within 2 px of the foot.
   - `drawAnimals` / `drawSprite` clips Trochus pixels where `hidden(...)` returns `true` while still drawing unoccluded pixels.
2. `ghost.test.mjs`: outlining `hitStalk` with a stalk index outlines only that stalk's pixels, not sibling stalks of the same colony.
3. `pumps.test.mjs`: asserts `PUMP_W <= 30 && PUMP_H <= 18` (`26 × 14`), non-empty pixels across phases, and mirroring preserves anchor.

- [ ] **Step 2: Implement changes in `animals.js`, `coralscene.js`, `ghost.js`, `pumps.js`, `view.js`, `main.js`, and `index.html`**

- [ ] **Step 3: Verify tests**

Run: `cargo test -p reef --release --test client`
Expected: PASS.

- [ ] **Step 4: Commit**

---

### Task 9: Quiet Instrument desktop polish, z-index & `#keyform` keyboard UX, & Phone tank-only mode

**Files:**
- Modify: `crates/reef/client/style.css`
- Modify: `crates/reef/client/js/key.js`
- Modify: `crates/reef/client/js/main.js`
- Modify: `crates/reef/client/index.html`
- Modify: `docs/art/ui/style-guide.md`
- Test: `crates/reef/client-tests/key.test.mjs`, `crates/reef/client-tests/menu.test.mjs`, `crates/reef/client-tests/prose.test.mjs`

**Interfaces:**
- Produces:
  - Explicit `z-index` stack in `style.css`: `#tank` (0), `#hover` / `#caption` / `#zoom-badge` (10), `#selection` (15), `.panel` (20), `#menu` (30), `#keyform` (35), `.ghost-label` (40), `#storage-error` (50).
  - `key.js`: `setForm(true)` focuses `[data-k="input"]`; `Escape` while form is open closes it and returns focus to lock button; `main.js` closes any open menu panel when `#keyform` opens (and closes `#keyform` when a menu panel opens).
  - `main.js` `placeCorner()`: sets `#inspector` (`.panel.left`) `top` dynamically below `#hover` and `#selection` (with `max-height: calc(100vh - <top> - 8px)`).
  - `style.css`:
    - Sea-green active buttons in `#layers` (`#28473f` / `#a7d9cd` / `#e5eceb`) and `:focus-visible` (`#a7d9cd`).
    - Square 1 px `#536166` frames with zero `border-radius` and zero decorative `text-shadow` on `#hover`, `#selection`, `.ghost-label`, `.bar span`, `.swatch`.
    - Palette harmonized to Quiet Instrument (`#e5eceb`, `#93a3a6`, `#536166`, `#a7d9cd`, `#d7b77a`, `#d0837a`), including chart stroke (`#a7d9cd`), dark `::file-selector-button`, aligned Aquarium timezone & Restore rows, Lamp strength `<output>`, Shop search/accordion/read-only/layer-cue styles, and `#zoom-badge`.
    - `@media (max-width: 600px)`: `display: none !important` for `#menu`, `.panel`, `#keyform`, `#hover`, `#selection`, `#zoom-badge` (leaving `#tank`, and `#status` / `#caption` when non-empty).
  - `main.js` phone gating: `const phoneQuery = window.matchMedia("(max-width: 600px)")` — ignores canvas clicks for selection/inspection while `phoneQuery.matches` (leaving pan/drag intact), and on change to `matches === true` closes open menu panel, clears active layer, closes inspector, deselects coral, cancels shop drag, and closes keyform.
  - `docs/art/ui/style-guide.md`: updated to specify phone tank-only mode (`≤ 600 px` hides all panels/controls).

- [ ] **Step 1: Write failing tests in `crates/reef/client-tests/key.test.mjs`**

Add tests:
1. Opening `#keyform` calls `input.focus()`.
2. Pressing `Escape` while `#keyform` is open hides the form and notifies `onForm(false)`.

- [ ] **Step 2: Implement `key.js`, `main.js`, `style.css`, `index.html`, and `docs/art/ui/style-guide.md` updates**

- [ ] **Step 3: Verify tests**

Run: `cargo test -p reef --release --test client`
Expected: PASS.

- [ ] **Step 4: Commit**

---

### Task 10: Full suite verification & `prose.test.mjs` audit

**Files:**
- Modify (only if any existing test assertions need updating for intentional API/UI changes): `crates/reef/tests/*.rs`, `crates/reef/client-tests/*.test.mjs`

- [ ] **Step 1: Audit every static UI string in `index.html` and panel JS modules against `prose.test.mjs`**

Verify no panel text node or JS label exceeds 6 words (`MOST_WORDS = 6`).

- [ ] **Step 2: Run full release test suites and verify runtime < 8 minutes**

Run:
```bash
cargo test -p reef-core --release
cargo test -p reef --release
```
Expected: All tests PASS, combined runtime well under 8 minutes, zero compiler warnings.

- [ ] **Step 3: Check `git status` / `git diff --stat` and confirm clean build**

Run: `cargo build --release`
Expected: Clean release binary build with embedded client files.
