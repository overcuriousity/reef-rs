# Stage 2, Plan C2: the keeper's app. Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** After the install nothing is done on the command line: a key holder starts an aquarium in the browser, watches its run-in, stocks it, exports, imports and restores it.

**Architecture:** A tank's life cycle (new, import, restore, abandon) is a file operation on the data directory, done while no simulation runs: the server stops the simulation thread, applies the operation, and builds simulation, state and router again on the same listening socket. "No tank" is a round of that loop without a simulation thread. The run-in runs inside the simulation thread as a second kind of fast forward, its state kept in `server.json`. The page gains panels in the existing plain-JavaScript client.

**Tech Stack:** Rust (axum, tokio, serde_json, rayon, png), plain JavaScript modules tested under Node's test module, POSIX sh, GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-12-06-stage2-plan-c2-keepers-app-design.md`

## Global Constraints

- Build and test in release: `cargo test -p reef-core --release`, `cargo test -p reef --release`. Both together stay under 8 minutes.
- Normal tests are unit tests of a few steps on tiny worlds (`crate::test_world::small`). None runs a tank day. The run-in rule takes its day length and thresholds as values so tests use days of 6 steps.
- No test starts the `reef` binary to simulate more than a few steps.
- The page stays plain JavaScript modules served from the binary; pure parts are tested in `crates/reef/client-tests/*.test.mjs`.
- The key is never put in storage or in a URL.
- Every replacing action archives the live tank first and is refused if the archive cannot be written.
- Run-in rule: run in on the first day, not before day 14, on which the daily means of ammonia and nitrite have been below 3 and 1 µmol/L (0.003 and 0.001 mol/m³) for 5 days running; failed at the end of day 56. While it runs: nothing fed, 10 % of the water changed every 7 days, nothing dosed.
- Import: at most 64 MB. Log: 30 tank days kept. Tank size: `WorldConfig::validate`.
- Protocol number 5.
- Commit after every task; messages say what changed in one plain sentence, as the repository's do.

## Review Focus

1. A key holder clicks "Start the run-in" twice, or two key holders act at once: the second request gets 409, and exactly one archive entry exists.
2. The server is killed in the middle of a life-cycle operation: at the next start the data directory holds either the old tank or the new one, never neither and never a mix of two tanks' copies or log.
3. An imported file that is not a tank (an image, a truncated tank, 65 MB of zeros): refused with a sentence, the live tank untouched and not archived.
4. The run-in's server restarts on day 9: the run-in goes on from day 9 with its count of clear days, not from day 0 and not live.
5. A frag is dropped outside the tank, on a place that cannot take it, or while the stream is down: nothing is sent or the refusal is shown in words; no frag appears that the server does not hold.

---

## File structure

- Create `crates/reef/src/serve/lifecycle.rs`: the data directory's operations (archive, install, import check, restore, `server.json`).
- Create `crates/reef/src/serve/runin.rs`: the run-in's rule and state, pure.
- Create `crates/reef/src/serve/keeper.rs`: the HTTP handlers of the life cycle (`api/tank/new`, `api/layout`, `api/export`, `api/import`, `api/restore`, `api/run-in/*`) and the router of a server without a tank.
- Modify `crates/reef/src/serve/mod.rs` (the loop), `sim.rs` (run-in, `Request::Save`, `Request::GoLive`), `frame.rs` and `wire.rs` (modes, protocol 5), `store.rs` (tank rule, log pruning), `maintenance.rs` (run-in rules), `http.rs` (routes merged, body limit), `main.rs` (`--world` optional without a tank, `--keep-log-days`, `check-data`).
- Create in `crates/reef/client/js/`: `newtank.js`, `aquarium.js` (restore, export, import), `shop.js`, `runin.js`; modify `main.js`, `protocol.js`, `inspector.js`, `index.html`, `style.css`.
- Create `install.sh`, `.github/workflows/release.yml`; modify `docs/deploy.md`.

---

### Task 1: The data directory's operations

**Files:**
- Create: `crates/reef/src/serve/lifecycle.rs`; add `pub mod lifecycle;` in `serve/mod.rs`
- Modify: `crates/reef/src/serve/store.rs` (`holds_tank`)

**Interfaces:**
- Produces:
  ```rust
  pub const MAX_IMPORT_BYTES: usize = 64 * 1024 * 1024;
  #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
  pub struct RunInState { pub started_step: u64, pub clear_days: u32, pub failed: bool }
  #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
  pub struct ServerJson { #[serde(default)] pub adopted: bool, #[serde(default)] pub run_in: Option<RunInState> }
  pub fn read_server_json(dir: &Path) -> ServerJson;            // missing or unreadable: default
  pub fn write_server_json(dir: &Path, s: &ServerJson) -> Result<(), String>;  // through a .tmp and rename
  #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
  pub enum Why { NewAquarium, Import, Restore, AbandonedRunIn }
  #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
  pub struct ArchiveNote { pub id: String, pub unix_s: i64, pub why: Why, pub litres: f64, pub tank_day: u64, pub colonies: usize, pub run_in_unfinished: bool }
  pub fn archive_live(dir: &Path, why: Why, now_unix_s: i64) -> Result<Option<ArchiveNote>, String>; // None: no tank
  pub fn list_archive(dir: &Path) -> Vec<ArchiveNote>;          // newest first
  pub fn install(dir: &Path, world: &World, run_in: Option<RunInState>) -> Result<(), String>;
  pub fn read_import(bytes: &[u8]) -> Result<(World, Option<u32>), String>;  // Some(n): carried over from format n
  pub fn restore_archive(dir: &Path, id: &str, now_unix_s: i64) -> Result<ArchiveNote, String>;
  ```
- `archive_live`: makes `archive/<YYYYMMDDTHHMMSSZ>-day<N>/`, moves `world.reef` and `log/` into it, writes `note.json` (`run_in_unfinished` from `server.json`'s `run_in`), deletes `copies/` (with `abandoned/`) and `server.json`. Order: note and moved files go into `archive/<id>.tmp/`, renamed to `archive/<id>/` last; a start that finds a `*.tmp` entry and no `world.reef` moves its files back.
- `install`: requires no `world.reef`; saves the world (`reef_core::save`), writes `server.json` with `adopted: false` and `run_in`.
- `read_import`: refuses more than `MAX_IMPORT_BYTES`; loads the current format, else carries an older one over as `migrate` does without settling (reuse the function `migrate.rs` uses to load and convert; make it `pub(crate)` if it is not); then `check_shape` and `check_finite`.
- `restore_archive`: archives the live tank (`Why::Restore`), then moves the entry's `world.reef` and `log/` back, writes `server.json` with `run_in` set if the note says unfinished, removes the entry. An entry of an older format is converted as an import.
- `store::holds_tank(dir)`: true if `world.reef` exists or `copies/` holds a copy (unchanged rule, now stated in its comment as "no tank is no live file and no copy").

- [ ] **Step 1: Write the failing tests** in `lifecycle.rs` (`#[cfg(test)]`, temp directories, `crate::test_world::small(3, 0)`):
  - `archiving_moves_the_tank_and_its_log_and_deletes_its_copies`: a directory with `world.reef`, `log/a.jsonl`, `copies/day-000001.reef`, `server.json`; after `archive_live(dir, Why::Import, 1_800_000_000)`: `holds_tank(dir)` is false, `copies/` holds no copy, the entry holds `world.reef`, `log/a.jsonl`, `note.json`; `list_archive` returns one note with `why == Why::Import`, `tank_day == 0`, `run_in_unfinished == false`.
  - `archiving_nothing_is_none`: empty directory gives `Ok(None)` and no `archive/`.
  - `an_unfinished_run_in_is_noted_and_resumes_on_restore`: `server.json` with `run_in: Some(RunInState { started_step: 0, clear_days: 2, failed: false })`; archive; `restore_archive` of it; `read_server_json(dir).run_in.unwrap().clear_days == 2`; the archive no longer lists the entry.
  - `restoring_archives_the_live_tank_first`: two tanks of different seeds; after restore the live file loads as the archived seed and the archive lists the other with `Why::Restore`.
  - `an_import_that_is_no_tank_is_refused`: `read_import(b"not a tank")`, a truncated tank file (first half of its bytes), and `vec![0; MAX_IMPORT_BYTES + 1]` each give `Err`; the too-large one's text contains "64 MB".
  - `an_import_of_the_current_format_loads`: `read_import(&bytes_of_small_world)` gives `(world, None)` with the same seed.
  - `install_refuses_a_directory_with_a_tank`.
  - `a_half_made_archive_entry_is_undone`: create `archive/x.tmp/world.reef` by hand with no live file; `recover(dir)` (the function a start calls) moves it back; `holds_tank(dir)`.
- [ ] **Step 2: Run** `cargo test -p reef --release lifecycle` and see them fail to compile.
- [ ] **Step 3: Implement** the functions above and `pub fn recover(dir: &Path) -> Result<(), String>`.
- [ ] **Step 4: Run** `cargo test -p reef --release lifecycle`; all pass.
- [ ] **Step 5: Commit.**

### Task 2: The log keeps 30 tank days

**Files:**
- Modify: `crates/reef/src/serve/store.rs`, `crates/reef/src/serve/sim.rs` (at the day boundary where the daily copy is made), `crates/reef/src/serve/mod.rs` (`ServeOptions::keep_log_days`), `crates/reef/src/main.rs` (`--keep-log-days`, default 30)

**Interfaces:**
- Produces: `impl Store { pub fn prune_log(&self, today: u64, keep_days: u64) -> usize }`: deletes `log/measurements-day-NNNNNN.jsonl` with `N + keep_days <= today`; returns how many; other files stay. `SimOptions::keep_log_days: u64`.

- [ ] **Step 1: Failing test** `the_log_keeps_the_last_days` in `store.rs`: files for days 0, 9, 10, 11, 40 and `notes.txt`; `prune_log(40, 30)` returns 3; days 0, 9 and 10 are gone; days 11 and 40 and `notes.txt` remain.
- [ ] **Step 2: Run it; it fails.**
- [ ] **Step 3: Implement** `prune_log`; call it in the simulation thread wherever `copy_pending` is set for a new day, with `world.step / STEPS_PER_DAY`.
- [ ] **Step 4: Run** `cargo test -p reef --release store`; pass.
- [ ] **Step 5: Commit.**

### Task 3: The run-in's rule

**Files:**
- Create: `crates/reef/src/serve/runin.rs`; `pub mod runin;` in `serve/mod.rs`

**Interfaces:**
- Consumes: `lifecycle::RunInState`.
- Produces:
  ```rust
  #[derive(Clone, Copy, Debug, PartialEq)]
  pub struct Rule { pub steps_per_day: u64, pub min_days: u32, pub max_days: u32, pub need_clear_days: u32, pub tan_limit: f64, pub no2_limit: f64 }
  impl Rule { pub const STANDARD: Rule = Rule { steps_per_day: STEPS_PER_DAY, min_days: 14, max_days: 56, need_clear_days: 5, tan_limit: 0.003, no2_limit: 0.001 }; }
  #[derive(Clone, Copy, Debug, PartialEq)]
  pub enum Verdict { GoOn, RunIn, Failed }
  /// The day `day` (1 = the first) has ended with these daily means, mol/m³.
  pub fn day_ended(rule: &Rule, state: &mut RunInState, day: u32, mean_tan: f64, mean_no2: f64) -> Verdict;
  /// A running mean of the day's readings: `add` every step, `take` at the day's end.
  pub struct DayMean { /* sums and count */ }
  impl DayMean { pub fn new() -> Self; pub fn add(&mut self, tan: f64, no2: f64); pub fn take(&mut self) -> (f64, f64); }
  ```
- `day_ended`: a clear day (both means below their limits; NaN is not clear) adds one to `state.clear_days`, any other day sets it to 0; `RunIn` if `clear_days >= need_clear_days && day >= min_days`; else `Failed` if `day >= max_days` (and sets `state.failed`); else `GoOn`.

- [ ] **Step 1: Failing tests** in `runin.rs`:
  - `five_clear_days_before_day_14_wait_for_day_14`: clear days 1 to 13 give `GoOn`, day 14 gives `RunIn`.
  - `a_dirty_day_starts_the_count_again`: days 1 to 12 clear, day 13 with `mean_no2 = 0.0011`, days 14 to 17 clear give `GoOn`, day 18 gives `RunIn`.
  - `day_56_without_five_clear_days_fails`: every day dirty; day 55 `GoOn`, day 56 `Failed`, `state.failed`.
  - `clear_on_day_56_is_run_in`: days 52 to 56 clear, the rest dirty: day 56 gives `RunIn`.
  - `a_reading_that_is_no_number_is_not_clear`.
  - `the_days_mean_is_the_mean_of_its_steps`: `add(1.0, 3.0)`, `add(3.0, 5.0)`, `take() == (2.0, 4.0)`, then `take()` of nothing is `(NaN, NaN)`.
- [ ] **Step 2: Run** `cargo test -p reef --release runin`; fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run; pass.**
- [ ] **Step 5: Commit.**

### Task 4: The run-in in the simulation thread; modes; protocol 5

**Files:**
- Modify: `crates/reef/src/serve/sim.rs`, `frame.rs`, `wire.rs`, `maintenance.rs`, `inspect.rs` (equipment answer's `fast_forward` true during a run-in as well)

**Interfaces:**
- Consumes: `runin::{Rule, day_ended, DayMean, Verdict}`, `lifecycle::{read_server_json, write_server_json, RunInState}`, `maintenance::{restore, before_step, adopt_for_live}`.
- Produces:
  - `frame::Mode::RunIn { day: u32, min_days: u32, max_days: u32, tan: f64, no2: f64, clear_days: u32, need_clear_days: u32, failed: bool }` (`tan`, `no2`: the last ended day's means, mol/m³; NaN before the first), encoded as `{"RunIn":{...}}` beside `"Live"` and `{"FastForward":{...}}`; NaN as `null`.
  - `wire::PROTOCOL = 5`, with the paragraph "What changed from protocol 4" in the module's notes.
  - `maintenance::run_in_rules(world: &mut World) -> Saved`: feeder off, automatic water change every 7 days of 10 %, dosing targets off; returns what `restore` puts back.
  - `SimOptions::run_in_rule: Rule` (`Rule::STANDARD` from `mod.rs`).
  - `Request::Save` (saves the live file now; answers `{"step": n}`), `Request::GoLive` (only after a failed run-in; else `Conflict`).
- Behaviour: at the start of `Sim::run`, if `server.json` has `run_in` and it has not failed, the thread runs `run_in()` before it goes live; if it has failed, it publishes `Mode::RunIn { failed: true, .. }` every `FRAME_GAP` without stepping and answers only `Inspect`, `Save`, `GoLive` and `Shutdown` (others: `Conflict("the run-in did not finish")`). `run_in()` is `fast_forward`'s loop with these differences: rules from `run_in_rules`; no fixed total; `DayMean` fed every step from the open water's ammonia and nitrite; at each whole day `day_ended`, a checkpoint as a fast forward's, and `server.json` rewritten with the state; `RunIn` ends it as a finished fast forward does (rules restored, clock moved back by the days run, `server.json` without `run_in`, then `adopt` and `anchor`); `Failed` restores the rules and leaves the tank stopped. Requests during it: `Inspect` answered, `Save` answered, `Shutdown` stops after the last whole day, everything else `Conflict("the run-in is under way")`. The run-in's day is `(world.step - started_step) / rule.steps_per_day + 1`.

- [ ] **Step 1: Failing tests** in `sim.rs` (the existing test helpers; a rule with `steps_per_day: 6, min_days: 2, max_days: 4, need_clear_days: 1` and limits of `f64::INFINITY` or `0.0` to force the outcome):
  - `a_run_in_ends_live_on_the_first_clear_day_from_the_least`: `server.json` with a fresh `RunInState`, limits infinite: frames show `Mode::RunIn` with `day` 1 then 2, then `Mode::Live`; the world has run exactly 12 steps; `read_server_json(dir).run_in == None` and `adopted`.
  - `a_run_in_that_never_clears_fails_and_stays_stopped`: limits 0: after 24 steps the frames' mode is `RunIn { failed: true, day: 4, .. }`, the step no longer rises, a `Request::Command(Feed..)` gets `Conflict`, `Request::GoLive` makes the mode `Live`.
  - `a_run_in_taken_up_again_keeps_its_day_and_its_clear_days`: stop the thread after 7 steps (`Request::Shutdown`), spawn again from the store: the first frame's `day` is 2 and the world's step is 6 (the last whole day).
  - `commands_are_refused_during_a_run_in`, `a_run_in_feeds_nothing_and_changes_water_weekly` (`run_in_rules` on a world: feeder off, changer every 7 days at 0.1; `restore` puts the old values back).
  - in `wire.rs`: `the_run_in_mode_is_encoded` (`v["mode"]["RunIn"]["day"] == 3`, `["tan"]` null for NaN, `["failed"] == false`), and the protocol assertion changed to 5.
- [ ] **Step 2: Run** `cargo test -p reef --release serve::sim serve::wire`; the new ones fail.
- [ ] **Step 3: Implement** as described; share the loop's common part with `fast_forward` in a helper rather than copying it.
- [ ] **Step 4: Run** `cargo test -p reef --release`; all pass (the client tests that assert protocol 4 are changed in Task 7; if they fail here, change the number in `client/js/protocol.js` and its test in this task).
- [ ] **Step 5: Commit.**

### Task 5: The server's loop, and a server without a tank

**Files:**
- Modify: `crates/reef/src/serve/mod.rs`, `crates/reef/src/main.rs` (`reef serve` without `--world` on an empty directory starts with no tank)
- Create: `crates/reef/src/serve/keeper.rs`

**Interfaces:**
- Consumes: `lifecycle::*`.
- Produces:
  ```rust
  /// What a key holder asks of the tank's life cycle.
  pub enum Op {
      New { length_cells: usize, depth_m: f64, seed: u64 },
      Import { world: Box<World>, from_format: Option<u32> },
      RestoreArchive { id: String },
      AbandonRunIn,
  }
  pub type OpMsg = (Op, oneshot::Sender<Result<serde_json::Value, (StatusCode, String)>>);
  pub fn no_tank_router(key: Option<Key>, ops: mpsc::Sender<OpMsg>, /* throttle, behind_proxy */) -> Router;
  pub fn apply(dir: &Path, op: Op, now_unix_s: i64) -> Result<serde_json::Value, (StatusCode, String)>;
  ```
- `run_server` becomes a loop over rounds. A round: `lifecycle::recover`; if the directory holds a tank, build simulation, `AppState` and router as today, plus `ops`; else serve `no_tank_router`. The listening socket is bound once (a `std::net::TcpListener`, cloned per round with `try_clone` and handed to tokio). A round ends on a signal (the server stops, as today), on the simulation's death (as today), or on an `Op`: the web side of the round is shut down gracefully (`WEB_STOP_WAIT`), the simulation is stopped and saved (`stop_simulation`), `apply` runs, its result is sent to the asker **before** the web side is shut down if it is an error (nothing changed, the round goes on) and after `apply` otherwise, and the next round starts. Only one `Op` is taken per round; a second one waiting gets 409 "the aquarium is being replaced".
- `apply`: `New` checks `WorldConfig::validate` (400), archives (`Why::NewAquarium`), creates the world with the current time, `install`s it with `Some(RunInState { started_step: 0, clear_days: 0, failed: false })`. `Import` archives (`Why::Import`) and installs with no run-in. `RestoreArchive` calls `restore_archive` (404 for an unknown id). `AbandonRunIn` requires a run-in in `server.json` (409 otherwise) and archives with `Why::AbandonedRunIn`. Each answers `{"archived": id or null}`.
- With no tank: `GET api/state` answers `{"protocol":5,"mode":"NoTank"}`; `/stream` accepts, sends that same text as its hello and nothing more; every other `api/` question answers 404 `no aquarium`; the page's files are served as always.
- `TestOptions`/`start_for_test` gain a way to start on a data directory without a world (`start_in_dir_for_test(dir, opts)`), so tests can drive rounds.

- [ ] **Step 1: Failing tests**:
  - in `keeper.rs`: `a_new_tank_archives_the_old_and_starts_a_run_in` (`apply(dir, Op::New { length_cells: 75, depth_m: 0.3, seed: 4 }, t)` on a directory with a tank: one archive entry, `read_server_json(dir).run_in.is_some()`, the live file's seed is 4); `a_new_tank_of_a_wrong_size_changes_nothing` (`length_cells: 10`: 400, no archive entry, the old live file still there); `abandoning_without_a_run_in_is_a_conflict`; `restoring_an_unknown_entry_is_not_found`.
  - in `crates/reef/tests/serve.rs`: `a_server_without_a_tank_says_so` (empty directory: `GET api/state` has `"mode":"NoTank"`, `GET api/equipment` is 404 with `no aquarium`, `GET /` is the page); `a_second_operation_is_refused_while_one_runs` (two `POST api/tank/new` sent together with the key: one 200 and one 409, one archive entry at most; uses Task 6's route, so this test is written in Task 6).
- [ ] **Step 2: Run; fail.**
- [ ] **Step 3: Implement** the loop, `apply`, `no_tank_router`.
- [ ] **Step 4: Run** `cargo test -p reef --release`; pass, and the existing serve tests still pass unchanged.
- [ ] **Step 5: Commit.**

### Task 6: The life cycle's routes

**Files:**
- Modify: `crates/reef/src/serve/keeper.rs`, `crates/reef/src/serve/http.rs` (merge the routes under `authorize`; `DefaultBodyLimit` of `MAX_IMPORT_BYTES` on `api/import` only), `wire.rs` (the routes in the module's notes)

**Interfaces:**
- Consumes: `Op`, `OpMsg`, `Request::Save`, `Request::GoLive`, `lifecycle::{read_import, list_archive}`, `reef_core::{generate_layout, WorldConfig}`.
- Produces (all need the key; all exist in both routers unless noted):
  - `GET api/layout?length_cells=&depth_m=&seed=`: `image/png` of the rockscape (encode in memory with the `png` crate as `write_layout_png` does; add `pub fn layout_png(grid: &Grid) -> Vec<u8>` to `reef_core::layout` and let `write_layout_png` use it), header `X-Reef-Litres` with `gross_litres` to one decimal. 400 for a size `validate` refuses.
  - `POST api/tank/new {"length_cells","depth_m","seed"}`: sends `Op::New`.
  - `GET api/export` (tank only): `Request::Save`, then the live file's bytes with `Content-Disposition: attachment; filename="reef-<YYYY-MM-DD>-day<N>.reef"`; 409 "the run-in is not finished" while `server.json` has a run-in.
  - `POST api/import` (body: the file): `read_import` first (400 with its sentence; nothing is stopped or archived), then `Op::Import`; answers `{"archived": id, "carried_over_from": n or null}`. 409 during a run-in or a fast forward.
  - `GET api/restore`: `{"copies":[{"day","bytes"}],"archive":[ArchiveNote...]}`, both newest first. `POST api/restore {"copy": day}` is the rollback; `{"archive": "id"}` sends `Op::RestoreArchive`.
  - `POST api/run-in/abandon`: `Op::AbandonRunIn`. `POST api/run-in/go-live`: `Request::GoLive`.

- [ ] **Step 1: Failing tests** in `crates/reef/tests/serve.rs` (tiny tanks, a rule with 6-step days through `TestOptions`):
  - `a_layout_is_a_picture_with_its_litres`: 200, `image/png`, the PNG's width is `length_cells`, `X-Reef-Litres` parses; without the key 401; `length_cells=10` is 400.
  - `a_new_tank_starts_its_run_in_and_goes_live`: `POST api/tank/new` on a server without a tank; `api/state` shows `RunIn`, later `Live`.
  - `a_second_operation_is_refused_while_one_runs` (Review Focus 1).
  - `an_export_imports_again`: `GET api/export` on a live tank, `POST api/import` of those bytes: 200, `archived` is an id, `api/restore` lists one archive entry with `why: "Import"`; the tank's seed is unchanged.
  - `an_import_that_is_no_tank_changes_nothing` (Review Focus 3): body `not a tank`: 400; `api/restore`'s archive is empty; the tank still answers.
  - `an_import_over_64_mb_is_refused`: a body one byte over the limit: 413 or 400, nothing archived.
  - `no_export_during_a_run_in`: 409.
  - `restoring_an_archive_entry_brings_that_tank_back`.
  - `an_abandoned_run_in_leaves_no_tank_and_can_be_restored_into_its_run_in` (Review Focus 4's restore half): abandon, `api/state` is `NoTank`, restore the entry, `api/state` is `RunIn` with its day.
- [ ] **Step 2: Run; fail.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p reef --release` and `cargo test -p reef-core --release`; pass.
- [ ] **Step 5: Commit.**

### Task 7: The page knows the modes; what viewers see; the run-in's progress

**Files:**
- Modify: `crates/reef/client/js/protocol.js` (`PROTOCOL = 5`, the modes), `main.js`, `index.html`, `style.css`, `controls.js` (disabled during a run-in as during a fast forward)
- Create: `crates/reef/client/js/runin.js`, `crates/reef/client-tests/runin.test.mjs`

**Interfaces:**
- Produces in `runin.js` (pure):
  - `modeOf(state)`: `"none" | "runin" | "failed" | "live" | "ff"` from a hello or frame's `mode`.
  - `captionOf(mode)`: `"No aquarium yet."`, `"Running in: day N"`, `"The run-in did not finish."`, or `""`.
  - `progressOf(mode, pace)`: `{ day, earliest: 14, latest: 56, ammonia: {value, limit: 3, ok}, nitrite: {value, limit: 1, ok}, clearDays, needClearDays, etaEarliestS, etaLatestS }`, readings in µmol/L; `pace` is tank days per second measured by `Pace`; an ETA is `null` while the pace is unknown, and `etaEarliestS` is 0 once `day >= min_days`.
  - `class Pace { add(day, nowS); get value() }`: tank days per second over the last 30 s of frames.
- The page: with `"none"` the canvas shows the empty dark glass and the caption; with `"runin"` and `"failed"` the tank as the stream shows it, with the caption on the tank's top left. For a key holder (a key typed in the controls panel) the controls panel shows, during a run-in, the progress block and "Abandon the run-in" (confirmation, `POST api/run-in/abandon`); after a failed one the two readings, "Start a new aquarium" (opens Task 8's panel) and "Go live anyway" (`POST api/run-in/go-live`).

- [ ] **Step 1: Failing tests** in `runin.test.mjs`: `modeOf` for `"NoTank"`, `"Live"`, `{FastForward:{done:1,total:2}}`, `{RunIn:{..., failed:false}}`, `{RunIn:{..., failed:true}}`; `captionOf` gives the three sentences above exactly; `progressOf` with `tan: 0.0021, no2: 0.0004`, day 9, pace 0.01 days/s gives `ammonia.value` 2.1 and `ok` true, `etaEarliestS` 500, `etaLatestS` 4700; with `tan: null` the value is `null` and `ok` false; `Pace` over frames at (day 1, 0 s), (day 2, 10 s) is 0.1 and is `null` with one frame. Update `protocol.test.mjs` for protocol 5.
- [ ] **Step 2: Run** `cargo test -p reef --release client_unit_tests_pass`; fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run; pass.**
- [ ] **Step 5: Commit.**

### Task 8: New aquarium

**Files:**
- Create: `crates/reef/client/js/newtank.js`, `crates/reef/client-tests/newtank.test.mjs`
- Modify: `index.html` (menu entry "Aquarium", shown to everyone, its contents the key holder's), `main.js`, `style.css`, `api.js` (`getBlob(path, key)` for pictures and the export)

**Interfaces:**
- Consumes: `GET api/layout`, `POST api/tank/new`.
- Produces in `newtank.js`: pure `sizeOf(lengthCm, depthCm)` giving `{ length_cells, depth_m, litres }` (cells of 0.6 cm; height 54 cm; `litres` to match `gross_litres`; clamps to 45..250 cm and 30..70 cm); `fourSeeds(random)` giving four distinct whole numbers below 2^32; `summaryOf(size, liveDay)` giving the sentences of step 3, with `"Your aquarium of tank day N will be archived first."` when a tank is live. `class NewTank` drives the three steps of the spec's sketch: sliders with litres and an outline to scale; four pictures (`api/layout` through `getBlob`, shown with `URL.createObjectURL`, revoked when replaced), one chosen, "Four others"; summary, "Start the run-in", and a second confirmation when a tank is live. A 409 or 400 is shown in the server's words.

- [ ] **Step 1: Failing tests** in `newtank.test.mjs`: `sizeOf(129.6, 65)` gives `length_cells` 216, `depth_m` 0.65 and `litres` 454.9 to one decimal; `sizeOf(10, 10)` clamps to 75 cells and 0.3 m; `fourSeeds` with a fixed sequence gives four different numbers; `summaryOf(size, null)` has no archive sentence and `summaryOf(size, 124)` has it with "124".
- [ ] **Step 2: Run; fail.** - [ ] **Step 3: Implement.** - [ ] **Step 4: Run; pass.**
- [ ] **Step 5: Commit.**

### Task 9: Restore, export and import in the page

**Files:**
- Create: `crates/reef/client/js/aquarium.js`, `crates/reef/client-tests/aquarium.test.mjs`
- Modify: `index.html` (inside the "Aquarium" panel, under "New aquarium"), `main.js`, `controls.js` (its rollback part goes; the panel links to "Aquarium")

**Interfaces:**
- Consumes: `GET/POST api/restore`, `GET api/export`, `POST api/import`.
- Produces: pure `rowsOf(answer)`: one list, newest first, of `{ kind: "copy" | "archive", label, day, body }` where `label` is `"Daily copy, tank day N"` or `"Archived <date>: <why in words>, tank day N, L litres"` (`why` words: "replaced by a new aquarium", "replaced by an import", "replaced by a restore", "abandoned run-in"; " (run-in unfinished)" appended when so) and `body` is what `POST api/restore` takes. `class Aquarium`: the list with a "Restore" button and confirmation each; "Export" (download through a blob link, the server's file name); "Import" (a file input; files over 64 MB are refused in the page before anything is sent; the answer's `carried_over_from` shown as "carried over from format N, not settled").

- [ ] **Step 1: Failing tests**: `rowsOf` on an answer with two copies and two archive entries orders them newest first within their kinds, copies first; labels as above; an empty answer gives `[]`; `tooLarge(64 * 1024 * 1024 + 1)` is true and `tooLarge(64 * 1024 * 1024)` false.
- [ ] **Step 2 to 4: fail, implement, pass.**
- [ ] **Step 5: Commit.**

### Task 10: The shop

**Files:**
- Create: `crates/reef/client/js/shop.js`, `crates/reef/client-tests/shop.test.mjs`
- Modify: `index.html` (menu entry "Shop"), `main.js`, `inspector.js` ("Take out"), `style.css`; `crates/reef/src/serve/inspect.rs` (the species answer gains `"stock": n`, the count of stock networks, and `"places": n`, the count of places that suit it, from `coral::place::places`)

**Interfaces:**
- Consumes: `api/species`, `api/species/{name}` (with `stock`, `places`), `api/species/{name}/fit`, `POST api/command` with `AddCoral` / `RemoveCoral`, `corals.js: cellAt`, `fit.js`.
- Produces in `shop.js`: pure `cardsOf(speciesAnswers)` (one card per species and colour form: `{ species, form, title, latin, origin, needs: [sentences], fitLine }`, `fitLine` being `"N places suit it"` or `"No place suits it: <reason>"`); `brainOf(stock, random)` giving `"Naive"` for 0 and `{ Stock: n }` with `n` in `0..stock` otherwise; `fitWords(fit)` giving the line shown while dragging (light and current as "too little", "right", "too much"; `can_place`'s reason if it cannot stand); `addCoralOf(card, place, brain)` giving the command's JSON; `class DragFit` that asks the fit at most 4 times a second and drops answers that arrive for an older place. `class Shop`: the cards; pointer drag of a card's frag over the canvas (the tank's place from `cellAt`), the fit line following the pointer, drop sends the command with the key and shows a refusal in the server's words; on touch: tap the card, then tap the place. Without a key the cards show and the frags do not drag. Outside the tank's cells, or with the stream not live, a drop sends nothing and says "not placed".
- Inspector: a colony's view gets "Take out" for a key holder: confirmation, then `RemoveCoral` with the colony's id.

- [ ] **Step 1: Failing tests**: in `shop.test.mjs`: `brainOf(0, r)` is `"Naive"`; `brainOf(16, () => 0.99)` is `{ Stock: 15 }`; `cardsOf` on Pocillopora's answer with forms green and pink gives two cards with the same `latin`; `fitWords` for a place that cannot take a frag gives the reason; `addCoralOf` equals `{"AddCoral":{"species":"pulsing_xenia","form":"cream","brain":{"Stock":3},"layer":"Rock","x":324,"y":49}}`; `DragFit` given places A then B with A's answer arriving last reports B's. In `inspect.rs`: `a_species_answer_counts_its_stock_and_places`.
- [ ] **Step 2 to 4: fail, implement, pass** (`cargo test -p reef --release`).
- [ ] **Step 5: Commit.**

### Task 11: The page in a browser

**Files:**
- Modify: `crates/reef/client-tests/browser.mjs` and its ignored test in `crates/reef/tests/client.rs` (a second server started without a tank, with a rule of 6-step days)

- [ ] **Step 1: Add to the browser script**: without a tank the caption "No aquarium yet." shows; with the key typed, "Aquarium" opens the new-aquarium panel, four pictures load, "Four others" changes all four, "Start the run-in" leads to the caption "Running in: day"; when live, the shop shows a card per form, a frag dragged to a place adds a colony to the stream's colony rows, a drop outside the tank adds none and says "not placed" (Review Focus 5), "Take out" removes it; "Export" downloads a file whose import is accepted; no console error.
- [ ] **Step 2: Run** `cargo test -p reef --release -- --ignored the_view_in_a_browser` (needs Chromium and Playwright; if they are missing, say so in the commit message and leave the step unchecked).
- [ ] **Step 3: Commit.**

### Task 12: Release workflow, installer, `reef check-data`, deployment notes

**Files:**
- Create: `.github/workflows/release.yml`, `install.sh`
- Modify: `crates/reef/src/main.rs` (`check-data`), `crates/reef/tests/cli.rs`, `docs/deploy.md`, `README.md` (the one-liner)

**Interfaces:**
- `reef check-data DIR`: exit 0 and "readable" if `DIR` holds no live file or one of this program's format; exit 1 and a sentence naming the file's format and `reef migrate` otherwise; exit 1 for a directory that cannot be read.
- `release.yml`: on tags `v*`; `ubuntu-latest`; installs the `x86_64-unknown-linux-musl` target and `musl-tools`; runs both normal suites; `cargo build --release -p reef --target x86_64-unknown-linux-musl`; uploads `reef-x86_64-linux` and `reef-x86_64-linux.sha256` to the tag's release (`gh release create`/`upload` with the workflow's token; `permissions: contents: write`).
- `install.sh` (POSIX sh, `set -eu`), in this order: refuse unless `uname -s` is Linux, `uname -m` is x86_64, the user is root and `systemctl` exists; download `https://github.com/overcuriousity/reef-rs/releases/latest/download/reef-x86_64-linux` and its `.sha256` to a temporary directory and check with `sha256sum -c`; if `/usr/local/bin/reef` exists, run the new binary's `check-data /var/lib/reef` and, if it fails, print its sentence and `docs/deploy.md`'s section name "Moving to a new build" and exit 1 leaving everything as it was; create the account `reef` (system, no shell, home `/var/lib/reef`) if missing; `install -d -m 750 -o reef -g reef /var/lib/reef`, `install -d -m 755 /etc/reef`; if `/etc/reef/key` is missing, write 32 random characters from `/dev/urandom` (`tr -dc 'A-Za-z0-9'`), mode 640, group `reef`, and print it once; install the binary; write `/etc/systemd/system/reef.service` (`ExecStart=/usr/local/bin/reef serve --data /var/lib/reef --key-file /etc/reef/key --listen 127.0.0.1:8080 --behind-proxy`, `User=reef`, `Restart=on-failure`, taken from `deploy.md`'s unit); `systemctl daemon-reload`, `enable`, and `restart`; print `http://127.0.0.1:8080` and that nginx is the operator's, with `deploy.md`'s section name. Environment variables `REEF_PREFIX` (default `/`) and `REEF_NO_SYSTEMD=1` let it run against a scratch root without root rights, for the test.
- `deploy.md`: the one-liner first; an nginx example (`proxy_pass http://127.0.0.1:8080;`, `proxy_http_version 1.1`, `Upgrade` and `Connection` headers for `/stream`, `X-Forwarded-For`, `client_max_body_size 64m`); "The log grows" rewritten for the 30 days and `--keep-log-days`; a section on the archive (never pruned; what an entry holds; how to delete one by hand); `--world` now optional.

- [ ] **Step 1: Failing tests** in `cli.rs`: `check_data_says_whether_the_program_reads_a_directory` (an empty directory: exit 0; one with a small tank saved by this program: exit 0; one whose `world.reef` is the bytes `not a tank`: exit 1 and stderr names `world.reef`); `the_installer_refuses_what_it_cannot_serve` (run `sh install.sh` with a fake `uname` first on the path that prints `Darwin`: exit 1, stderr contains "Linux"; skipped with a note if `sh` is missing); `the_installer_is_valid_sh` (`sh -n install.sh`).
- [ ] **Step 2: Run** `cargo test -p reef --release cli`; fail.
- [ ] **Step 3: Implement** `check-data`, `install.sh`, the workflow, the documents.
- [ ] **Step 4: Run** both normal suites; pass. Time them together: under 8 minutes.
- [ ] **Step 5: Compare the static build's speed** once: build the musl target locally if the target is installed and run `reef bench` on a small tank against the normal build; if it is more than a tenth slower, change the workflow to build in a `debian:bullseye` container against glibc and say so in `deploy.md`. If the target is not installed, leave this step unchecked and say so.
- [ ] **Step 6: Commit.**

---

## After the last task

- Update `docs/handoff-2026-12-06.md`: C2 built, what was not run (the browser test without Chromium, the musl comparison), and that a release needs a tag `v*` pushed by the owner.
- The spec's master document (`docs/superpowers/specs/2026-12-02-reef-rs-design.md`, sections 8 and 9) gets a paragraph each on the server without a tank, the run-in in the browser and the archive.
