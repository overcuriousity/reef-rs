# Rock face films Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give every rock cell a small drawn face slot, so that a new tank shows a sourced, visible diatom succession within a 30-day run-in; remove the old reference tanks.

**Architecture:** A third slot per rock cell (the face) after the insides in each layer grid; today's surface slot becomes the hidden back. Faces get the face light, a skin of their own area, exchange with the open water and creep with their inside; the view draws faces. Two new parameters → save format 9 with a frozen format 8 copy.

**Tech Stack:** Rust, reef-core / reef crates, postcard saves, axum server, Playwright browser tests.

**Spec:** `docs/superpowers/specs/2026-12-08-rock-face-films-design.md`

## Global Constraints

- Normal suite (`cargo test -p reef-core --release` + `cargo test -p reef --release`) ≤ 8 minutes; normal tests are unit tests on tiny worlds, a few steps at most; no normal test runs a tank day.
- Multi-day runs (calibration, gates) are `#[ignore]`d and run on demand only, in Task 7, as user units (`systemd-run --user`), never as a plain child of the session.
- Always build and test in release. The machine has 2 cores: never run a build, a test run and a long job at once.
- Every new or changed parameter: value, unit and source (or "assumption") in `params/default.toml`, and an entry in `docs/params-changelog.md`.
- Mass is conserved: every new pair takes from one slot what it adds to the other; `World::inventory` drift stays < 1e-12 over a step.
- Branch `rock-face-films`; commits end with the attribution lines from the session's reminder.
- No deployment: format 9 needs the owner's go-ahead.

## Review Focus

- A format 8 tank with corals on rock and the front layer holding skeleton rock upgrades without losing a mole of anything and with faces in both layers → test in Task 4.
- Rock added at run time (`Grid::with_rock_at`, skeleton becoming rock) gives the new cells faces that start empty and keeps every old face's state → test in Task 3 (map) and Task 5 (world).
- A face with no slice water beside it (deep in the rock) still gets live rock, light and exchange with the front water → test in Task 5.
- The server answers `/api/cell` on a rock cell and on sand, and the layers, after the change → test in Task 6.
- A world reloaded mid-day continues exactly as an unbroken run (faces' state is all saved) → existing `resuming_equals_running_through` must still pass; Task 4 runs it.

---

### Task 1: Remove the old reference tanks

**Files:**
- Delete: `worlds/reference-seed7-run-in-day22.reef`, `worlds/reference-seed7-matured-day82.reef`, `worlds/reference-seed7-migrated-day96.reef`, `worlds/reference-seed7-stage2-day110.reef`, `worlds/reference-seed7-stage2b.reef`, `worlds/reference-seed7-log` (and `worlds/` if empty)
- Modify: `crates/reef-core/src/save/mod.rs` (delete `the_saved_reference_tank_still_loads`), `crates/reef/tests/experiment.rs` (`strata_measures_an_upgraded_format_7_tank`), `crates/reef/tests/serve.rs` (`two_cores_three_hundred_viewers`), `tools/closing/hatch.sh`

- [ ] **Step 1:** `strata_measures_an_upgraded_format_7_tank` reads `crates/reef-core/src/save/fixtures/tiny-v7.reef` instead; keep its format-7 assertion and what it checks of the places.
- [ ] **Step 2:** `two_cores_three_hundred_viewers` makes its tank with `reef new --seed 7 --out <tmp>/tank.reef` (reference size is the default of `reef new`; check `crates/reef/src/main.rs` `Cmd::New`) instead of reading the file; drop the clock-shifting comment if it no longer applies.
- [ ] **Step 3:** `tools/closing/hatch.sh` takes its starting tank from `${BASE_WORLD:?set BASE_WORLD to a format 8+ tank}` instead of `../worlds/reference-seed7-stage2b.reef`.
- [ ] **Step 4:** `git rm` the files; `grep -rn "reference-seed7" crates tools` returns nothing.
- [ ] **Step 5:** Run `cargo test -p reef-core --release save::` and `cargo test -p reef --release --test experiment strata`. Expected: PASS.
- [ ] **Step 6:** Commit "Remove the old reference tanks: they predate the rock's surface and inside, whose upgrade left their rock surfaces empty".

### Task 2: A run-in of at least 30 days

**Files:**
- Modify: `crates/reef/src/serve/runin.rs` (`Rule::STANDARD`, its doc comment, its tests), `crates/reef/src/serve/wire.rs` (tests that spell out 14), `docs/deploy.md` and any doc stating "day 14" for the run-in (`grep -rn "14" docs/deploy.md crates/reef/src/serve/*.rs | grep -i "run"`)

- [ ] **Step 1:** Test `standard_rule_needs_thirty_days`: with `Rule::STANDARD`, five clear days ending on day 29 give no `RunIn` verdict; clear days 26–30 give `RunIn` at day 30.
- [ ] **Step 2:** Run `cargo test -p reef --release runin`. Expected: FAIL.
- [ ] **Step 3:** `min_days: 30` in `Rule::STANDARD`; doc comment "Not before day 30, not after day 56".
- [ ] **Step 4:** Run `cargo test -p reef --release` (whole reef suite: the wire and sim tests that name 14). Expected: PASS after updating the literal 14s that mean the standard rule.
- [ ] **Step 5:** Commit.

### Task 3: The grid numbers a face for every rock cell

**Files:**
- Modify: `crates/reef-core/src/grid.rs`
- Test: `crates/reef-core/src/grid.rs` (tests module)

**Interfaces — Produces:**
- `Grid::n_face(&self) -> usize` (= `n_inside()`), `Grid::n_slots()` = `n_porous + n_inside + n_face`
- `Grid::is_inside(slot) -> bool` now true only for `P..P+R`; `Grid::is_face(slot) -> bool` for `P+R..P+2R`; `Grid::is_hidden(slot) -> bool` = `slot >= n_porous()` (no cell face of the slice: inside or face)
- `Grid::face_of(slot) -> Option<usize>`: the face of a back (rock porous slot); `None` otherwise
- `Grid::face_pairs(&self) -> Vec<(u32, u32)>`: (back, face) per rock cell in slot order
- `Grid::face_inside_pairs(&self) -> Vec<(u32, u32)>`: (face, inside) per rock cell
- `surface_of(slot)` returns the back for an inside and for a face; `cell_of` works for all three
- `with_rock_at` maps faces as it maps insides (new rock → `None`)
- No serialized field changes: faces derive from `inside_cells`.

- [ ] **Step 1:** Tests: on a 3×3 grid with two rock cells and one sand cell: `n_slots() == 3 + 2 + 2`; `face_of(back)` is `P+R+i` in inside order; `surface_of(face) == back`; `cell_of(face) == cell_of(back)`; `is_inside` false and `is_face` true on faces; `water_faces(face) == 0`; `slot_xy(face)` panics; `with_rock_at` map gives `Some(old face)` for old faces and `None` for the new rock's face.
- [ ] **Step 2:** Run `cargo test -p reef-core --release grid::`. Expected: FAIL.
- [ ] **Step 3:** Implement. Update the module doc (three slots). Do not change callers yet beyond what compiles; every caller of `is_inside` that means "has no slice face" is switched to `is_hidden` in this task (`grep -rn "is_inside" crates`), and each remaining `is_inside` is one that means the inside.
- [ ] **Step 4:** Run `cargo test -p reef-core --release grid::`. Expected: PASS. (World-level tests may fail until Task 4; do not commit a red normal suite: Tasks 3 and 4 are committed together if the suite is red after Task 3.)

### Task 4: Faces in the world, two parameters, save format 9

**Files:**
- Create: `crates/reef-core/src/save/v8.rs` (format 8 copies of `World`, `Params`, `Physics`, `LightParams` only; other types reused)
- Modify: `crates/reef-core/src/params.rs`, `crates/reef-core/params/default.toml`, `crates/reef-core/src/fields.rs` (`slot_waters`), `crates/reef-core/src/world.rs` (creation, `check_shape`, per-slot arrays), `crates/reef-core/src/save/mod.rs` (`VERSION` 9, `UPGRADES`), `crates/reef-core/src/save/v7.rs` (upgrade to `v8::World`), `docs/params-changelog.md`
- Test: `save/mod.rs`, `fields.rs`, `params.rs` tests modules

**Interfaces — Produces:**
- `Physics::face_relief: f64` (2.0), `LightParams::back_share: f64` (0.1), validated in `(0, ∞)` and `[0, 1]`
- `Volumes::face_m2_of_cell: f64` = `CELL_M² · face_relief` for the layer (`A_face`)
- `slot_waters`: face water `φ·A_face·f/σ`, face crowd `φ·A_face/σ`; back water today's surface water minus face water, back crowd today's minus face crowd
- `v8::World::upgrade(self) -> (crate::world::World, Vec<String>)`: inserts `R` face slots per layer after that layer's insides in every per-slot array (pore fields, `Strain::pore_c`, `Strain::active` recomputed for the new block count, any other per-slot vector `check_shape` lists); each face takes its back's concentration of every field and its back's crowding density of every strain, moved out of the back
- `v7::World::upgrade` now returns `v8::World`; the chain is 7 → 8 → 9

- [ ] **Step 1:** Tests: `a_format_8_world_upgrades_with_faces` (build a format 8 payload from a small lived-in world through `v8::World::from_current`, upgrade, check: `n_slots` per layer, inventory equal to 1e-12, every face's `O2` concentration equals its back's, every strain's face density per crowd equals its back's after the move); `a_format_7_file_loads_as_format_9` (the existing format 7 tests with 9); `slot_waters_split_the_skin` (face + back water = old surface water; face crowd = face water / f).
- [ ] **Step 2:** Run `cargo test -p reef-core --release save:: fields::`. Expected: FAIL.
- [ ] **Step 3:** Implement. Re-pin the pinned world-file tests (`world.rs`, "Re-pinned on …" doc comments) with a dated line saying faces were added.
- [ ] **Step 4:** Run the whole reef-core suite. Expected: PASS, including `round_trip_is_exact` and `resuming_equals_running_through`.
- [ ] **Step 5:** Commit (with Task 3 if needed) "Format 9: every rock cell has a face; face_relief and back_share".

### Task 5: Faces take part in the tank

**Files:**
- Modify: `crates/reef-core/src/light.rs` (`at_surface` → face and back rules), `crates/reef-core/src/world.rs` (`surface_light`, slot light cache, `film_env`, metabolism blocks, settling/creep calls, rock growth), `crates/reef-core/src/transport.rs` (`pore_pairs_open`, `surface_contacts_open`, `trap_with`), `crates/reef-core/src/dynamics.rs` (`surface_slots_open`, `spread`), `crates/reef-core/src/strain.rs` (`place_live_rock`), coral contact code that names a rock surface slot (`grep -rn "film_excess\|contacts" crates/reef-core/src/world.rs crates/reef-core/src/plume.rs`)
- Test: tests modules of those files

**Interfaces — Consumes:** Task 3's grid API, Task 4's `Volumes` fields and parameters.

- [ ] **Step 1:** Tests:
  - `a_face_gets_the_face_light_and_its_back_a_share`: a lit small world: face light per band = today's `at_surface` value; back light per band = max(`at_slot`, `back_share · share · profile[y]`).
  - `a_deep_face_lives`: a rock cell with no slice water beside it gets live rock on its face (`live_rock.c` per m³ of face water), face light > 0 by day, and a contact with the open water.
  - `faces_exchange_and_creep_with_their_inside_only`: O2 set low in one face moves only to its inside and the open water; strain carbon set in one face moves only to its inside (spread) and the pool (release).
  - `faces_trap_particles_into_their_inside`.
  - `new_rock_gets_empty_faces`: `with_rock_at` in a world: old faces keep their state, new faces hold nothing.
  - Inventory drift < 1e-12 over 20 steps of a small world with faces (extend the existing drift test).
- [ ] **Step 2:** Run the new tests. Expected: FAIL.
- [ ] **Step 3:** Implement per the spec's table and pairs. Faces run their metabolism every step.
- [ ] **Step 4:** Run the whole normal suite (both crates) and time it. Expected: PASS within 8 minutes. Run the existing ignored speed gate once (`cargo test -p reef-core --release --test gates speed -- --ignored`, as a user unit); if it fails, move backs to the insides' minute and say so in the commit.
- [ ] **Step 5:** Commit.

### Task 6: The view, the inspector and strata show faces

**Files:**
- Modify: `crates/reef/src/serve/frame.rs` (`films`, `relative_light`), `crates/reef/src/serve/inspect.rs` (`cell`, `layer`), `crates/reef/src/experiment/strata.rs` (`PLACES`), `crates/reef/src/serve/wire.rs` doc of the films picture
- Test: tests modules of those files, `crates/reef/tests/serve.rs`

- [ ] **Step 1:** Tests:
  - `a_rock_cell_is_drawn_by_its_face`: a film only on a back leaves the drawn transmission 255; the same carbon on the face darkens it by `exp(−a·C/A_face)`.
  - `the_light_picture_of_rock_is_its_faces`.
  - `cell_answers_face_back_and_inside` (`/api/cell` on rock: top-level strains are the face's, `back` and `inside` keys present; on sand neither).
  - The phototroph layer counts carbon on a face.
  - Strata: `rock face` and `rock back` places, `rock surface` gone.
- [ ] **Step 2:** Run. Expected: FAIL.
- [ ] **Step 3:** Implement. Films picture stays one entry per porous slot (rock entries come from the face), so the wire size does not change.
- [ ] **Step 4:** Run the reef suite and the browser tests (`NODE_PATH=~/shots/node_modules REEF_CHROMIUM=/usr/bin/chromium cargo test -p reef --release --test client -- --ignored --test-threads 1`). Expected: PASS.
- [ ] **Step 5:** Commit.

### Task 7: Tune the succession (on demand)

**Files:**
- Modify: `crates/reef-core/tests/runin_probe.rs` (print per day: median and 10th percentile transmission at 450/550/650 nm of drawn rock faces and of sand touching water, carbon per pigment on faces, backs and sand, open-water Si), `crates/reef-core/params/default.toml`, `docs/params-changelog.md`, `docs/gates-stage2.md` (a new dated section with the figures)

- [ ] **Step 1:** Run the probe on the fresh reference tank for 30 days (`REF=1 SEED=7 DAYS=30`, user unit, about 2 hours). Record the table against the spec's targets.
- [ ] **Step 2:** Raise the live rock's diatom seed so that a face starts at 3–10 mg C/m² (spec, "Live rock brings more film"); first run with the low end. Then tune in the spec's order: the other live rock amounts (`live_rock.c` of the other strains, `dead_c`, `start.rock_si`, `start.rock_po4`), `microbe.kin.photo.vmax` (net growth at saturation 1.2–1.6 per day, Mikhail & Gergis), `light.back_share`. One lever per run; each run's table goes into the changelog entry as evidence.
- [ ] **Step 3:** If the targets cannot be met with sourced values, or the fade needs a rule change (obligate silicate), stop and report to the owner with the tables.
- [ ] **Step 4:** Rerun the stage gates that cover the run-in and the dose test (`crates/reef-core/tests/gates.rs`, ignored) once with the final values; record in `docs/gates-stage2.md`.
- [ ] **Step 5:** Run the normal suite. Commit "Tuned: the diatom film shows by day N and fades by day M" with the figures.

### Task 8: Review and pull request

- [ ] **Step 1:** Update `CLAUDE.md`-independent docs that describe slots (`grid.rs` module doc done in Task 3; `docs/deploy.md` format note: format 9, migrate needed).
- [ ] **Step 2:** Whole-branch review (requesting-code-review skill); fix findings.
- [ ] **Step 3:** All normal suites and browser tests pass; push; open the PR to master. Do not merge or deploy without the owner.
