# Stage 1, Plan 2: Server, Stream, Controls, Copies and Migration — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `reef serve` loads a run-in tank, runs it in real time without attendance, streams its state to browsers, takes key-holder commands, keeps daily copies it can roll back to, and `reef migrate` carries a tank across a change of rules.

**Architecture:** The simulation runs on its own thread and owns the `World`; nothing else touches it. After each step it publishes an immutable `Frame` that the web side encodes once and hands to every viewer, so viewers cost the simulation nothing. Commands, fast forward, rollback and inspector questions reach the simulation through one bounded queue and take effect between steps.

**Tech Stack:** Rust (edition 2024). New in `crates/reef`: `tokio` (rt, macros, signal, sync, time, net), `axum` 0.8 with `ws`, `include_dir`, `serde`, `serde_json`, `flate2`, `subtle`. Dev: `tokio-tungstenite`, `reqwest` (json, no default TLS). Check each for its current version before adding.

**Spec:** `docs/superpowers/specs/2026-12-02-reef-rs-design.md` (sections 3, 6.7, 8, 9, 12 stage 1, 13). Known deviations of the tank itself: `docs/gates-stage1.md`.

**This is plan 2 of 4 for stage 1.** Plan 1 built the core and the offline tools. Plan 3 is the browser view; it replaces the diagnostic page this plan embeds and consumes the stream defined in Task 5. Plan 4 is the experiments for the findings.

## Global Constraints

- One executable, `reef`. `serve` and `migrate` are subcommands. Client files are embedded with `include_dir!`; only world files and logs live beside the binary.
- Server assumption: 2 cores, 4 GiB RAM. `serve` defaults to `--threads 2` for the simulation and one thread for the web side.
- Viewers must not slow the simulation down. The simulation thread never waits for a viewer, a socket, or the web side.
- The server streams the state of the world, not video.
- Viewing is public and read-only. Control requires the one access key. No user accounts.
- Live: the tank runs in real time, always, one step per 10 s. Nothing is fed and no water is changed unless the key holder does it or sets the equipment to.
- Fast forward: whole tank days, as fast as the machine allows, with automatic maintenance (the default water change; feeding matched to the inhabitants, which in stage 1 means none).
- No automatic rescue of a dying tank.
- Instruments read true values.
- Every key-holder action is logged with the step at which it took effect (`Event::Command`).
- The same seed and the same inputs give the same world: commands are applied between steps only, and reading state for the stream never changes it.
- The number of simultaneous viewers is capped by a setting; default 300.
- A world file whose shape changes gets a new `save::VERSION`; an unknown version is refused, never misread.
- `cargo test -p reef-core` and `cargo test -p reef --release` stay green after every task.

## Review Focus

1. A viewer that stops reading (sleeping laptop, dead link): it is dropped; the simulation and other viewers keep their pace. → Task 6
2. A wrong, missing or unset access key: every control route answers 401 and changes nothing; with no key configured the server still serves viewers; repeated wrong keys are slowed down. → Task 7
3. The process is killed at any moment, also in the middle of a save or a fast forward: the next start loads the last complete file and says how far back it is. → Tasks 3, 4
4. The server was down for hours or days: it catches up within a set limit, otherwise resumes from where it stopped with the clock re-anchored, and logs which. → Task 4
5. Rollback to a copy that is damaged or of another format, or a full disk when a copy is due: the running tank is untouched, the error is reported to the key holder and shown in the state. → Tasks 3, 4

## File Structure

```
crates/reef-core/src/world.rs        + replace_params, shift_clock
crates/reef-core/src/save.rs         + upgrade chain
crates/reef-core/src/equipment.rs    Command gains Serialize/Deserialize if it lacks them
crates/reef/Cargo.toml               new dependencies
crates/reef/src/main.rs              + Serve, Migrate subcommands (thin)
crates/reef/src/migrate.rs           convert, refresh rules, settle, judge
crates/reef/src/serve/mod.rs         options, start-up, shutdown
crates/reef/src/serve/store.rs       data directory: live file, daily copies
crates/reef/src/serve/sim.rs         simulation thread, pacing, requests
crates/reef/src/serve/maintenance.rs what live and fast forward do to the equipment
crates/reef/src/serve/frame.rs       Frame: what viewers get, built from a World
crates/reef/src/serve/wire.rs        Frame to messages; protocol version
crates/reef/src/serve/http.rs        routes, websocket fan-out, viewer cap
crates/reef/src/serve/auth.rs        access key, throttle
crates/reef/src/serve/inspect.rs     lens, strain inspector, history
crates/reef/client/index.html        diagnostic page (plan 3 replaces it)
crates/reef/tests/serve.rs           end-to-end tests against a started server
crates/reef/tests/migrate.rs
docs/deploy.md                       running it behind a web server with TLS
```

Data directory (`--data DIR`): `world.reef` (live file), `copies/day-NNNNNN.reef`, `log/` (measurement log), `server.json` (adoption record, Task 4).

---

### Task 1: Core hooks — replace the rules, shift the clock

**Files:**
- Modify: `crates/reef-core/src/world.rs`, `crates/reef-core/src/equipment.rs`

**Interfaces:**
- Produces: `World::replace_params(&mut self, params: Params)` (stores them and drops the cache so derived values are rebuilt); `World::shift_clock(&mut self, seconds: i64)` (adds to `clock.start_unix_s`); `Command: Serialize + Deserialize` with serde's default external tagging (`{"Feed":{"grams":1.0}}`).

- [ ] **Step 1: Write the failing tests** in `world.rs`:

```rust
#[test]
fn replacing_params_with_the_same_values_changes_nothing() {
    let (mut a, mut b) = (small_world(3), small_world(3));
    for _ in 0..50 { a.step(); b.step(); }
    b.replace_params(b.params.clone());
    for _ in 0..50 { a.step(); b.step(); }
    assert!(a.to_bytes() == b.to_bytes());
}

#[test]
fn replaced_params_take_effect_at_once() {
    let (mut a, mut b) = (small_world(3), small_world(3));
    let mut p = b.params.clone();
    p.physics.surface_rock *= 2.0;          // lives in the cache
    b.replace_params(p);
    for _ in 0..50 { a.step(); b.step(); }
    assert!(a.to_bytes() != b.to_bytes());
    b.check_finite().unwrap();
}

#[test]
fn shifting_the_clock_by_whole_days_keeps_the_time_of_day() {
    let mut w = small_world(3);
    let before = w.clock.second_of_day(w.step);
    w.shift_clock(-3 * 86400);
    assert_eq!(w.clock.second_of_day(w.step), before);
    w.shift_clock(3600);
    assert_eq!(w.clock.second_of_day(w.step), (before + 3600) % 86400);
}
```

Use the module's existing helper for a smallest tank; if it has another name, use that.

- [ ] **Step 2:** Run `cargo test -p reef-core --lib --release replac shifting`; expect compile errors for the missing methods.
- [ ] **Step 3:** Implement both methods; add the serde derives to `Command` and `Schedule` if missing, with a round-trip test `command_round_trips_through_json` over one value of every variant.
- [ ] **Step 4:** Run `cargo test -p reef-core --release`; expect all green.
- [ ] **Step 5:** Commit: `Core: replace a world's parameters, shift its clock, commands as JSON`.

### Task 2: `reef migrate`

**Files:**
- Modify: `crates/reef-core/src/save.rs`, `crates/reef/src/main.rs`
- Create: `crates/reef/src/migrate.rs`, `crates/reef/tests/migrate.rs`

**Interfaces:**
- Consumes: `World::replace_params`.
- Produces: `save::load_any(path: &Path) -> Result<(World, u32), SaveError>` (the world and the format it was read from); `save::UPGRADES: &[(u32, fn(&[u8]) -> Result<Vec<u8>, SaveError>)]` (from-version and a function that rewrites that version's payload into the next version's; empty today); `migrate::migrate(input: &Path, out: &Path, opts: MigrateOptions) -> Result<Verdict, String>`.

```rust
pub struct MigrateOptions { pub settle_days: u32, pub keep_params: bool, pub threads: Option<usize> }
pub struct Verdict { pub from_version: u32, pub settled: bool, pub before: Readings, pub after: Readings, pub drift: f64, pub notes: Vec<String> }
pub struct Readings { pub tan: f64, pub no2: f64, pub no3: f64, pub ph: f64, pub strains: usize }
```

Rules: `load_any` reads the header, applies `UPGRADES` in order from the file's version up to `VERSION`, and fails with `UnsupportedVersion` when a step is missing or the file is newer. Unless `keep_params`, parameters are replaced by `Params::default_params()`, but everything under `World::equip` (the key holder's settings) is left alone. The tank then runs `settle_days` (default 14) under fast-forward rules (Task 4's `maintenance::fast_forward_rules`; until Task 4 exists, call `World::apply(Command::SetWaterChanger { every_days: 7.0, fraction: 0.10 })` here and switch over in Task 4). `settled` is true when `check_finite` passes, `drift_since` over the settling is below 1e-9, at least one strain lives, and over the last two settle days total ammonia stays below 3.0e-3 and nitrite below 1.0e-3 mol/m³. The output file is written either way; the exit code is 0 when settled and 2 when not, and the verdict is printed as a before/after table.

- [ ] **Step 1: Write the failing tests** (`crates/reef/tests/migrate.rs`, run in release):

```rust
#[test] fn a_current_file_migrates_and_settles()        // new + run 1 day, migrate --settle-days 3: exit 0, out loads, step advanced by 3 days
#[test] fn the_input_file_is_never_changed()            // bytes of input identical before and after
#[test] fn a_newer_format_is_refused()                  // header version VERSION+1: exit 1, message names both versions, no out file
#[test] fn an_older_format_without_a_step_is_refused()  // header version 1: exit 1, "no upgrade from format 1"
#[test] fn keep_params_keeps_them()                     // world saved with surface_rock = 7.0; with --keep-params it is still 7.0, without it is the default
#[test] fn a_tank_that_cannot_settle_says_so()          // world with every strain removed and 1 mol/m³ ammonia added: exit 2, verdict printed, out still written
```

and in `save.rs`: `upgrade_chain_is_applied_in_order` using a test-only chain passed to an inner `load_with(path, upgrades)`.

- [ ] **Step 2:** Run `cargo test -p reef --release --test migrate`; expect failures (no subcommand).
- [ ] **Step 3:** Implement `load_any`/`load_with` in `save.rs` (`load` becomes `load_any(path).map(|(w, _)| w)`), then `migrate.rs`, then the `Migrate { file, out, settle_days, keep_params, threads }` subcommand.
- [ ] **Step 4:** Run `cargo test -p reef-core --release && cargo test -p reef --release`; expect green.
- [ ] **Step 5:** Commit: `reef migrate: carry a tank to the current rules and judge whether it settles`.

### Task 3: The data directory

**Files:**
- Create: `crates/reef/src/serve/mod.rs`, `crates/reef/src/serve/store.rs`

**Interfaces:**
- Produces:

```rust
pub struct Store { /* dir, keep_copies */ }
pub struct CopyInfo { pub day: u64, pub bytes: u64 }
impl Store {
    pub fn open(dir: &Path, keep_copies: usize) -> Result<Store, String>;   // creates dir, copies/, log/
    pub fn load_live(&self) -> Result<World, String>;                        // world.reef
    pub fn save_live(&self, world: &World) -> Result<(), String>;
    pub fn save_copy(&self, world: &World) -> Result<u64, String>;           // copies/day-NNNNNN.reef for the world's tank day; then prunes to keep_copies newest
    pub fn copies(&self) -> Vec<CopyInfo>;                                   // ascending by day; unreadable names ignored
    pub fn load_copy(&self, day: u64) -> Result<World, String>;
    pub fn log_dir(&self) -> PathBuf;
}
```

`load_live` falls back to the newest loadable copy when `world.reef` is missing or damaged, and says so in its `Ok` path through a second return value: make the signature `load_live(&self) -> Result<(World, Option<String>), String>` where the string is a note for the log.

- [ ] **Step 1: Write the failing tests** in `store.rs`: `saves_and_loads_the_live_file`; `copies_are_pruned_to_the_newest_n` (save days 1..=5 with keep 3 → days 3, 4, 5); `a_damaged_live_file_falls_back_to_the_newest_copy` (truncate `world.reef`; loaded step equals the copy's; note is `Some`); `a_damaged_copy_is_an_error_and_is_skipped_by_the_fallback`; `a_leftover_tmp_file_is_ignored` (create `world.reef.tmp` with junk); `an_unwritable_directory_is_an_error` (skip when running as root).
- [ ] **Step 2:** Run `cargo test -p reef --release store`; expect failures.
- [ ] **Step 3:** Implement with `reef_core::{save, load}`.
- [ ] **Step 4:** Run the same command; expect green.
- [ ] **Step 5:** Commit: `serve: data directory with live file and daily copies`.

### Task 4: The simulation thread

**Files:**
- Create: `crates/reef/src/serve/sim.rs`, `crates/reef/src/serve/maintenance.rs`
- Modify: `crates/reef/src/migrate.rs` (use `fast_forward_rules`)

**Interfaces:**
- Consumes: `Store`, `World::shift_clock`, `frame::Frame::of` (Task 5; until then publish a stub `Frame { step }` and extend in Task 5).
- Produces:

```rust
pub trait WallClock: Send + 'static { fn now_unix_s(&self) -> i64; }
pub struct SystemClock;                                   // impl WallClock

pub enum Request {
    Command(Command),
    FastForward { days: u32 },                            // 1..=3650
    Rollback { day: u64 },
    Inspect(inspect::Question),                           // Task 8
    Shutdown,
}
pub type Reply = Result<serde_json::Value, String>;

pub struct SimOptions { pub threads: usize, pub catch_up_hours: u32, pub save_every_s: u32 }
pub struct SimHandle { /* request sender, frame receiver, join handle */ }
impl SimHandle {
    pub fn ask(&self, r: Request) -> tokio::sync::oneshot::Receiver<Reply>;   // Err("busy") at once when the queue (64) is full
    pub fn frames(&self) -> tokio::sync::watch::Receiver<Arc<Frame>>;
    pub fn join(self);                                                        // after Shutdown
}
pub fn spawn(world: World, store: Store, clock: impl WallClock, opts: SimOptions) -> SimHandle;

// maintenance.rs
pub struct Saved(/* the key holder's water changer and feeder */);
pub fn adopt_for_live(world: &mut World) -> Vec<Command>;        // water changer off, feeder without meal times; returns what it applied
pub fn fast_forward_rules(world: &mut World) -> Saved;           // default water change on; stage 1 feeds nothing
pub fn restore(world: &mut World, saved: Saved);
```

Behaviour, in the order the thread does it:

1. **Adoption.** If `server.json` in the data directory does not say `"adopted": true`, call `adopt_for_live`, log each command as `Event::Command`, write `server.json`.
2. **Anchoring.** Tank time is `clock.start_unix_s + step * 10`. Let `lag = now - tank time`. If `0 <= lag <= catch_up_hours * 3600`: run the missing steps as fast as possible under live rules and note `caught up N steps after M s down`. Otherwise (longer, or the tank is ahead): `shift_clock(k)` with `k = lag` rounded down to whole days, so the time of day is as close to real as whole days allow, then catch up the remainder (always less than a day); note `resumed after M s; clock moved by D days`.
3. **Live loop.** Step whenever tank time is at or behind `now`. Wait for the next step with `recv_timeout` on the request queue, so requests are answered at once. After every step: record to the measurement log, publish a `Frame`. Save the live file every `save_every_s` (default 600) and a copy when the tank day changes.
4. **Requests.** `Command`: `World::apply`; reply `{"step": n}` or the `CommandError` text. `FastForward`: `fast_forward_rules`, run `days * 8640` steps publishing a frame at most twice per wall second with `mode = FastForward { done, total }`, saving a copy each tank day; then `restore`, `shift_clock(-(days * 86400))`, save, and return to live. Requests other than `Inspect` and `Shutdown` get `Err("fast forward in progress")` meanwhile; `Shutdown` stops it at the next step, restores and saves. `Rollback`: `Store::load_copy`; on success the loaded world replaces the running one (re-anchored as in 2), an `Event::Command` records it in the log, reply `{"step": n}`; on failure the running world is untouched and the error is the reply.
5. **Storage errors** (a save or log write fails): keep running, set `Frame::storage_error` to the message until a later save succeeds, retry at the next due time.
6. **Shutdown.** Save the live file, flush the log, end the thread.

The stepping runs inside a rayon pool of `threads` threads built by the thread itself.

- [ ] **Step 1: Write the failing tests** in `sim.rs`, with a `TestClock(Arc<AtomicI64>)` and the smallest tank:

```rust
#[test] fn live_keeps_pace_with_the_clock()             // advance clock 100 s → step grows by exactly 10
#[test] fn it_does_not_run_ahead_of_the_clock()         // clock still → step unchanged after 200 ms real time
#[test] fn a_short_outage_is_caught_up()                // world saved, clock +1 h, spawn → step +360; note in log
#[test] fn a_long_outage_moves_the_clock_by_whole_days()// clock +10 days 3 h, catch_up_hours 48 → step +1080 (3 h), start_unix_s moved by 10 days
#[test] fn adoption_turns_automatic_maintenance_off_once() // first spawn: changer every_days 0, feeder empty, server.json written; key holder sets changer; second spawn keeps it
#[test] fn a_command_is_logged_with_its_step()
#[test] fn a_bad_command_changes_nothing()              // Feed { grams: 1e6 } → Err, world bytes equal to an untouched twin's
#[test] fn fast_forward_runs_whole_days_and_restores()  // 2 days: step +17280, time of day unchanged, changer back to the key holder's setting, two copies written
#[test] fn fast_forward_matches_an_offline_run()        // bytes equal to a twin stepped 17280 times under fast_forward_rules, then restored and shifted
#[test] fn rollback_replaces_the_tank()                 // copy of day 1, run on, Rollback{day:1} → step equals the copy's
#[test] fn a_failed_rollback_leaves_the_tank_alone()    // damaged copy → Err; step keeps advancing
#[test] fn a_full_queue_answers_busy()                  // 65 requests without the thread draining: last gets Err("busy")
#[test] fn a_failed_save_is_reported_and_retried()      // make world.reef a directory; frame.storage_error is Some; remove it; next save clears it
```

- [ ] **Step 2:** Run `cargo test -p reef --release sim`; expect failures.
- [ ] **Step 3:** Implement `maintenance.rs`, then `sim.rs`.
- [ ] **Step 4:** Run `cargo test -p reef --release`; expect green.
- [ ] **Step 5:** Commit: `serve: simulation thread with live pacing, fast forward, rollback`.

### Task 5: Frames and the wire protocol

**Files:**
- Create: `crates/reef/src/serve/frame.rs`, `crates/reef/src/serve/wire.rs`
- Modify: `crates/reef/src/serve/sim.rs` (publish real frames)

**Interfaces:**
- Produces:

```rust
pub enum Mode { Live, FastForward { done: u32, total: u32 } }
pub struct Frame {
    pub step: u64, pub unix_s: i64, pub mode: Mode,
    pub readings: Readings,            // below
    pub strains: Vec<StrainRow>,
    pub lamp: Vec<f64>,                // channel levels 0..1
    pub events: Vec<Event>,            // since the previous frame
    pub films: Option<Arc<Vec<u8>>>,   // n_porous * 16: transmission of the film per band, 255 = clear
    pub light: Option<Arc<Vec<u8>>>,   // n_cells * 16: photon flux per band, 255 = that band's value at the surface under full lamp
    pub storage_error: Option<String>,
}
pub struct Readings { pub temp_c: f64, pub ph: f64, pub o2: f64, pub tan: f64, pub no2: f64, pub no3: f64, pub po4: f64, pub si: f64, pub alk: f64, pub ca: f64, pub mg: f64, pub salinity: f64 }   // mol/m³ except temp, pH, salinity
pub struct StrainRow { pub id: u32, pub parent: Option<u32>, pub abilities: u8, pub pigment: Pigment, pub total_c: f64, pub born_step: u64 }
pub struct Hello { pub protocol: u32, pub cfg: WorldConfig, pub width: usize, pub height: usize, pub kinds: Vec<u8>, pub band_centres_nm: [f64; 16], pub lamp_channels: Vec<String>, pub max_viewers: usize }
impl Frame { pub fn of(world: &World, previous: Option<&Frame>, mode: Mode, events: Vec<Event>) -> Frame; }
pub fn hello(world: &World, max_viewers: usize) -> Hello;

// wire.rs
pub const PROTOCOL: u32 = 1;
pub struct Encoded { pub text: String, pub films: Option<Vec<u8>>, pub light: Option<Vec<u8>> }
pub fn encode_hello(h: &Hello) -> String;      // {"t":"hello",...}
pub fn encode(frame: &Frame) -> Encoded;       // text: {"t":"frame",...}; binary: tag byte (1 films, 2 light), step as u64 LE, then the bytes deflated
```

Rules: `films` is `Some` when `step % 60 == 0` or there is no previous frame. Film transmission per band is `exp(-a_band * C / A)`, with `a_band` the sum over strains of `pigment_absorption` times the strain's carbon in the slot, and `A` the slot's face area (`Volumes::face_m2`). `light` is `Some` when there is no previous frame or any lamp channel moved by more than 0.01 since the last frame that carried light, and then at most every 6 steps. Field names in JSON are the Rust names; amounts are plain numbers. `Hello.kinds` uses `Grid::kinds_bytes`. Building a frame must not change the world: `Frame::of` takes `&World`.

- [ ] **Step 1: Write the failing tests**: `building_a_frame_does_not_change_the_world` (bytes before and after equal); `films_come_with_the_first_frame_and_every_sixty_steps`; `light_is_resent_only_when_the_lamp_moves` (step through dawn: frames with light exist; at steady noon none after the first); `a_dense_phototroph_film_darkens_its_band` (set one strain's `pore_c[slot]` high: that slot's byte at the pigment's peak band is lower than at a band it does not absorb, and other slots stay 255); `hello_describes_the_tank` (width 150, height 180, kinds length 27000); `encode_round_trips` (parse the JSON back, inflate the binary, compare with the frame); `protocol_number_is_in_hello`.
- [ ] **Step 2:** Run `cargo test -p reef --release frame wire`; expect failures.
- [ ] **Step 3:** Implement; replace the stub in `sim.rs`.
- [ ] **Step 4:** Run `cargo test -p reef --release`; expect green.
- [ ] **Step 5:** Commit: `serve: frames and wire protocol 1`.

### Task 6: HTTP, websocket fan-out, viewer cap

**Files:**
- Create: `crates/reef/src/serve/http.rs`, `crates/reef/client/index.html`, `crates/reef/tests/serve.rs`

**Interfaces:**
- Consumes: `SimHandle::frames`, `wire::encode`, `wire::encode_hello`.
- Produces: `http::router(app: AppState) -> axum::Router`; `AppState { sim: Arc<SimHandle>, hello: Arc<String>, key: Option<auth::Key>, max_viewers: usize, store_log_dir: PathBuf }`; test helper `serve::start_for_test(world, opts) -> TestServer { addr, data_dir, shutdown() }`.

Routes in this task: `GET /` and other embedded files (`include_dir!("$CARGO_MANIFEST_DIR/client")`, correct content types, `cache-control: no-cache`); `GET /api/state` (the latest frame's text message); `GET /stream` (websocket).

Fan-out: one task watches `frames()`, encodes each frame once, and sends the `Arc<Encoded>` into a `tokio::sync::broadcast` channel of capacity 8. Each viewer task sends `hello`, then the latest frame with films and light (kept by the fan-out task as "latest full state"), then follows the channel. A viewer that lags the channel (`RecvError::Lagged`) or whose send does not finish within 10 s is closed. Above `max_viewers` the upgrade is refused with 503 and `retry-after: 30`. Messages from viewers are ignored and limited to 1 KiB.

The diagnostic page connects to `/stream` and prints step, mode, readings and strain totals as text. It exists so the stream can be seen working; it is not the view.

- [ ] **Step 1: Write the failing tests** (`tests/serve.rs`, tokio tests against `start_for_test` with a test clock):

```rust
#[tokio::test] async fn the_page_is_served()                       // GET / → 200, text/html
#[tokio::test] async fn a_viewer_gets_hello_then_full_state()      // first text is hello with protocol 1; then a frame; a films and a light binary message arrive
#[tokio::test] async fn frames_follow_the_tank()                   // advance the clock 30 s → three more frames, steps consecutive
#[tokio::test] async fn viewers_above_the_cap_are_refused()        // max_viewers 2: third upgrade → 503 with retry-after
#[tokio::test] async fn a_viewer_that_never_reads_is_dropped_and_harms_nobody()
// one client connects and never reads; a second reads normally. Advance the clock 300 s.
// The second received 30 consecutive frames; the tank's step advanced by exactly 30; the first is closed.
#[tokio::test] async fn state_is_available_without_a_socket()      // GET /api/state → JSON with "step"
```

- [ ] **Step 2:** Run `cargo test -p reef --release --test serve`; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test -p reef --release`; expect green.
- [ ] **Step 5:** Commit: `serve: page, state and stream for viewers`.

### Task 7: The access key and the control routes

**Files:**
- Create: `crates/reef/src/serve/auth.rs`
- Modify: `crates/reef/src/serve/http.rs`, `crates/reef/tests/serve.rs`

**Interfaces:**
- Produces: `auth::Key::from_file(path: &Path) -> Result<Key, String>` (trimmed; at least 24 characters, otherwise an error that says so); `Key::matches(&self, presented: &str) -> bool` (constant time, `subtle`); `auth::Throttle` (after 5 wrong keys within 60 s, every control request is answered 429 for 60 s, right key or not).

Routes, all requiring `Authorization: Bearer <key>`, bodies at most 16 KiB, JSON in and out:

| Route | Body | Result |
|---|---|---|
| `POST /api/command` | a `Command` as JSON | `{"step": n}`, or 422 with the `CommandError` text |
| `POST /api/fast-forward` | `{"days": n}`, 1 to 3650 | 202 `{"days": n}`; 409 when one is running |
| `POST /api/rollback` | `{"day": n}` | `{"step": n}`, or 422 with the reason |
| `GET /api/copies` | | `[{"day": n, "bytes": n}]` |

Without a configured key every route above answers 401 with `controls are disabled: no access key is set`. A full request queue answers 503. The key never appears in logs or responses.

- [ ] **Step 1: Write the failing tests**: `controls_need_the_key` (no header, wrong key → 401; tank bytes unchanged); `without_a_key_file_controls_are_off_but_viewing_works`; `a_short_key_is_refused_at_start`; `feeding_through_the_api_is_logged` (POST Feed → 200; the log has an `event` row with that step); `an_absurd_command_is_422_and_changes_nothing`; `wrong_keys_are_throttled` (5 wrong → sixth request with the right key is 429; after the test clock moves 61 s it is 200); `fast_forward_through_the_api` (202; state shows `FastForward`; later `Live` with step + 8640); `a_second_fast_forward_is_409`; `rollback_through_the_api`; `oversized_bodies_are_413`.
- [ ] **Step 2:** Run `cargo test -p reef --release --test serve`; expect failures.
- [ ] **Step 3:** Implement. `Throttle` takes its time from the same `WallClock`.
- [ ] **Step 4:** Run `cargo test -p reef --release`; expect green.
- [ ] **Step 5:** Commit: `serve: access key and key-holder controls`.

### Task 8: Lens, strain inspector, history

**Files:**
- Create: `crates/reef/src/serve/inspect.rs`
- Modify: `crates/reef/src/serve/sim.rs` (answer `Request::Inspect`), `crates/reef/src/serve/http.rs`

**Interfaces:**
- Produces:

```rust
pub enum Question { Cell { x: usize, y: usize }, Strain { id: u32 } }
pub fn answer(world: &World, q: &Question) -> Result<serde_json::Value, String>;
pub fn history(log_dir: &Path, field: &str, from_day: u64, to_day: u64) -> Result<serde_json::Value, String>;
```

`Cell`: kind of the cell; for water, the light per band; for rock or sand, pore concentrations of every dissolved field and each living strain's carbon there (id and mol C), densest first. `Strain`: abilities, pigment, born step, parent chain from `Registry::ancestors` up to the seed, total carbon, share in open water, the network's current inputs and outputs in the open water, and its weights. `history`: reads `chem` rows of the measurement log for the named field over at most 60 tank days and thins them evenly to at most 2,000 points: `{"field": "...", "points": [[step, value], ...]}`.

Routes, public: `GET /api/cell?x=&y=`, `GET /api/strain/{id}`, `GET /api/history?field=&from_day=&to_day=`. Each client address may ask 4 questions per second across these routes; above that 429. Out-of-range cells and unknown strains are 404; unknown fields and reversed or over-long ranges are 400. `history` runs in `spawn_blocking` and never goes through the simulation thread.

- [ ] **Step 1: Write the failing tests**: `a_rock_cell_lists_its_strains_densest_first`; `a_water_cell_reports_light`; `a_cell_outside_the_tank_is_404`; `a_strain_reports_its_line_of_descent` (a mutant's chain ends at its seed); `an_extinct_strain_is_404`; `history_returns_at_most_two_thousand_points_in_step_order`; `history_of_an_unknown_field_is_400`; `history_over_sixty_days_is_400`; `questions_are_limited_per_client` (fifth within a second → 429); `inspecting_does_not_change_the_tank` (bytes equal to an untouched twin's after 20 questions).
- [ ] **Step 2:** Run `cargo test -p reef --release inspect && cargo test -p reef --release --test serve`; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test -p reef --release`; expect green.
- [ ] **Step 5:** Commit: `serve: lens, strain inspector and history`.

### Task 9: `reef serve`

**Files:**
- Modify: `crates/reef/src/main.rs`, `crates/reef/src/serve/mod.rs`, `crates/reef/tests/cli.rs`

**Interfaces:**
- Produces: subcommand

```
reef serve --data DIR [--world FILE] [--listen 127.0.0.1:8080] [--key-file FILE]
           [--max-viewers 300] [--threads 2] [--keep-copies 30]
           [--catch-up-hours 48] [--save-every-s 600]
```

`--world FILE` is only for the first start: it is copied into an empty data directory as the live file; with a live file already present it is an error that says the data directory already holds a tank. Without `--world` and without a live file: an error that names both options. `serve` prints one line when it listens (`listening on http://ADDR, tank day D, step N, controls on|off`) and on SIGINT or SIGTERM asks the simulation to shut down, waits for the save, and exits 0. The default listen address is loopback on purpose: encryption is the fronting web server's job.

- [ ] **Step 1: Write the failing tests** in `tests/cli.rs`: `serve_without_a_tank_explains_what_to_do`; `serve_refuses_to_overwrite_a_tank`; `serve_starts_answers_and_saves_on_sigterm` (spawn the binary on port 0 with a small world, read the listening line, GET `/api/state`, send SIGTERM, exit code 0, `world.reef` loads and its step is at or past the start).
- [ ] **Step 2:** Run `cargo test -p reef --release --test cli serve`; expect failures.
- [ ] **Step 3:** Implement with a current-thread tokio runtime.
- [ ] **Step 4:** Run `cargo test -p reef --release`; expect green.
- [ ] **Step 5:** Commit: `reef serve`.

### Task 10: Two-core soak and deployment notes

**Files:**
- Create: `docs/deploy.md`
- Modify: `crates/reef/tests/serve.rs`, `docs/gates-stage1.md`

**Interfaces:** none new.

- [ ] **Step 1: Write the soak test** `two_cores_three_hundred_viewers` (`#[ignore]`, release): start the reference tank from `worlds/reference-seed7-run-in-day22.reef` with `--threads 2` and the system clock, connect 300 websocket viewers that read everything, run 10 minutes of real time. Assert: the tank's step advanced by 60 ± 1; no viewer was dropped; the process's resident memory stayed under 1 GiB (read `/proc/self/status`); the longest gap between consecutive frames at any viewer is under 15 s. Print step time, bytes per viewer per minute, and memory.
- [ ] **Step 2:** Run `cargo test -p reef --release --test serve -- --ignored two_cores --nocapture` with `taskset -c 0,1`; record the printed numbers in `docs/gates-stage1.md` under a new heading "Serving on two cores".
- [ ] **Step 3: Write `docs/deploy.md`**: the single binary and its data directory; first start with `--world`; creating the key file (`head -c 32 /dev/urandom | base64`, mode 600); a systemd unit (restart on failure, `KillSignal=SIGTERM`, `TimeoutStopSec=120`); a Caddy and an nginx site that terminate TLS and proxy to loopback with websocket upgrade and a read timeout above 60 s; what to back up (the data directory); how to roll back; how to move to a new build (`reef migrate` when the format changed). Every command in it must have been run once.
- [ ] **Step 4:** Run `cargo test -p reef-core --release && cargo test -p reef --release`; expect green.
- [ ] **Step 5:** Commit: `Serving measured on two cores; deployment notes`.

---

## Not in this plan

- The browser view (plan 3). The diagnostic page is a stand-in.
- Adding livestock from the hatchery (stage 2 onward); the request queue is where it will arrive.
- Carbon dosing, a refugium, sand bed depth as a setting, and the nitrite and nitrate deviations listed in `docs/gates-stage1.md` (owner deferred them on 2026-12-03).
- Encryption and rate limiting by address beyond the inspector limit; both belong to the fronting web server.

## Spec changes this plan needs

- Section 2 lists "resizing or migrating a living tank" as a non-goal. The owner asked on 2026-12-03 for a mechanism that carries a tank to new rules and lets it settle or be lost. Task 2 does that for rules and file format; resizing stays a non-goal. Reword the non-goal to "resizing a living tank" when Task 2 lands.
- Section 6.7 does not say what happens to the clock after a fast forward or an outage. Task 4 fixes it: whole days only, and the time of day stays tied to the real clock.
