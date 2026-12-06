# Completing Stage 2 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Finish stage 2: a three-dimensional current computed once per aquarium, plumes from corals, a xenia like the real animal, 5 cm shop frags, the settled parameters, a tank picture of rounded shaded bodies with depth, drag-and-drop placing, removing and cutting, then deployment and the closing runs.

**Architecture:** The simulation (`crates/reef-core`) gets a new `current` module (8 slabs, saved with the tank), a `plume` module (daily, aquariums only), path-shaped xenia stalks with drifting pieces, and a shop frag shape; the save format becomes 8 with a frozen format 7 snapshot to migrate from. The server (`crates/reef`) speaks wire protocol 6. The browser client keeps its colour pipeline and replaces what it draws: one projection module, one module that turns a cell mask into a rounded shaded body (used by rock and corals), a new scene, and new placing.

**Tech Stack:** Rust (release builds only), postcard saves, plain JavaScript modules without a build step, canvas 2D, Node tests for pure client modules, Playwright with the system Chromium for the four ignored browser tests.

**Spec:** `docs/superpowers/specs/2026-12-06-stage2-completion-design.md` ("the design"; section numbers below are its). Master spec: `docs/superpowers/specs/2026-12-02-reef-rs-design.md`. Accepted mock-ups: `docs/art/ui/mockups-2026-12-06/`.

## Global Constraints

- Always build and test in release: `cargo test -p reef-core --release` and `cargo test -p reef --release`. Together they must stay under 8 minutes.
- Normal tests are unit tests: fixed inputs, tiny worlds, a few steps. No normal test runs a tank day (8,640 steps) or starts the `reef` binary for more than a few steps. Long runs are `#[ignore]`d and are not run before Task 24.
- The same world from the same seed on every run and thread count. No `HashMap` iteration order, no wall-clock, no unseeded randomness in the simulation.
- The books close: `World::inventory` drift stays at rounding level through every new path.
- Every changed parameter gets an entry in `docs/params-changelog.md` with its source or the word "assumption".
- Colours by day are the simulation's. The only display-only brightness change is the night lift (Task 18).
- No explanatory sentences in panels: labels and values only. Confirmations before destructive actions may say what happens.
- One art pixel is 1.5 mm; tank height 360 art pixels; environment cell 6 mm (4 art pixels); fine cell 3 mm (2 art pixels).
- Nothing in the picture moves with the pointer.
- Client modules stay plain ES modules under `crates/reef/client/js/`, pure where possible, each pure module with a `crates/reef/client-tests/<name>.test.mjs`.
- Commit after every task with a message that says what changed, ending with the two attribution lines used on this branch.
- Branch: `stage2-completion-design` (already holds the design).

## Review Focus

1. **A format 7 tank with living corals is migrated** (the owner's production tank): xenia stalks keep exactly their cells, no matter appears or vanishes, the tank steps afterwards. Test in Task 11.
2. **A frag dragged where nothing fits** (deep inside rock, at the surface row, on another coral, outside the tank): the ghost is grey, the drop places nothing, and the page says why in a few words. Tests in Tasks 8 and 20.
3. **A drifting xenia piece at the edges**: it reaches the overflow, the glass, the surface, a tank full of corals, or it is saved and loaded mid-drift; it never leaves the grid, never duplicates or loses matter. Tests in Task 5.
4. **Zero light and tiny light in the picture**: new moon, lamp switched off, a light picture of all zeros or all ones; the picture is dark but readable, without bands and without division by zero. Tests in Task 18.
5. **A viewer without the key, or on a phone-sized screen**: sees the tank and can zoom and pan; no placing, removing or cutting control is shown or reachable. Tests in Tasks 20 to 22.

---

## File structure

`crates/reef-core/src/`
- `current.rs` (new): the 8-slab current. Replaces `flow.rs`'s field; `flow.rs` keeps `Pump` and is otherwise removed once nothing uses it.
- `plume.rs` (new): colony footprints and the daily differences.
- `coral/soft.rs`: stalks as paths, creeping, letting go. `coral/drift.rs` (new): pieces adrift.
- `coral/frag.rs` (new): the shop frag shapes and the nearest place.
- `save/v7.rs` (new): the frozen format 7 structures and the upgrade to 8.

`crates/reef/src/serve/`: `wire.rs`, `corals.rs`, `pictures.rs`, `frame.rs`, `keeper.rs`, `lifecycle.rs`, `http.rs` change for protocol 6.

`crates/reef/client/js/`
- `projection.js` (new): depth mapping both ways.
- `body.js` (new): cell mask to outline, height, normals.
- `scene.js` (rewritten): box, rock, sand. `coralscene.js` (rewritten): corals. `motes.js`, `colour.js`, `palette.js`, `fit.js`, `view.js`, `shop.js`, `main.js`, `inspector.js`, `protocol.js`, `corals.js`, `controls.js`, `readouts.js`, `lens.js`, `sheets.js` change.
- `night.js` (new): the night lift. `surround.js` (new): lamp fixture, rim, cabinet.

---

### Task 1: Parameters and small server changes

**Files:**
- Modify: `crates/reef-core/params/default.toml` (`feed_share_per_day`), `crates/reef-core/src/params.rs` tests that pin 0.02
- Modify: `crates/reef/src/serve/keeper.rs` (`new_tank`), `crates/reef/src/serve/lifecycle.rs` (`restore_archive`, `install`), `crates/reef/src/serve/sim.rs` (`adopt`)
- Modify: `docs/params-changelog.md`, master spec section 7 (`maint_host`)

**Interfaces:**
- Produces: `equipment.feed_share_per_day` default `0.3`. `install(..., adopt: bool)`: a restore passes `false` (equipment as saved), an import and a new tank pass `true` as today.

- [ ] **Step 1: Failing tests.** `default_feed_share_is_three_tenths` (params: `Params::default().equipment.feed_share_per_day == 0.3`); `a_new_aquarium_during_a_fast_forward_is_refused` (keeper: status 409, the running tank untouched); `a_restored_archive_keeps_its_feeder_times_and_water_changes` (lifecycle: archive a tank with two meal times and `every_days = 7`, restore, both unchanged after `Sim::adopt`); `an_imported_file_is_still_adopted_for_live_running` (meal times cleared, as today).
- [ ] **Step 2: Run** `cargo test -p reef-core --release default_feed_share` and `cargo test -p reef --release fast_forward_is_refused restored_archive imported_file`; expect the three new ones to fail.
- [ ] **Step 3: Implement.** In `new_tank`, refuse with the same 409 answer other commands give while a fast forward runs. Give `install` the `adopt` flag and write `adopted: !adopt` into `server.json`.
- [ ] **Step 4: Run both suites**; expect PASS. Fix any test that pinned 0.02 as a default (not tests that set it on purpose).
- [ ] **Step 5: Changelog and spec.** Entries: feeding share 0.3 (owner, 2026-12-06); Pocillopora `maint_host` 0.045 confirmed (owner, 2026-12-06); the films' nitrate cycling stays, unverified (owner). Commit.

### Task 2: The current, as a module on its own

**Files:**
- Create: `crates/reef-core/src/current.rs`; add `pub mod current;` to `lib.rs`
- Test: in the module

**Interfaces:**
- Consumes: `grid::Grid`, `grid::CellKind`, `flow::Pump`.
- Produces:
  ```rust
  pub const SLABS: usize = 8;
  pub const FRONT_SLABS: std::ops::Range<usize> = 0..3;
  pub const ROCK_SLABS: std::ops::Range<usize> = 3..6;
  pub const BACK_SLABS: std::ops::Range<usize> = 6..8;
  /// Thickness of each slab in metres: front 0.30/3, rock 0.50/3, back 0.20/2 of the depth.
  pub fn slab_thickness_m(depth_m: f64) -> [f64; SLABS];
  #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
  pub struct Current { pub w: usize, pub h: usize, /* (s*h + y)*w + x; x along, y down, z to the back; m/s */ pub v: Vec<[f32; 3]> }
  pub fn compute_current(rock: &Grid, front: &Grid, depth_m: f64, pumps: &[Pump], return_flow: f64, mean_flow: f64) -> Current;
  impl Current {
      pub fn at(&self, s: usize, x: usize, y: usize) -> [f32; 3];
      pub fn speed(&self, s: usize, x: usize, y: usize) -> f32;
      /// Mean speed over the given slabs at (x, y), counting a cell in `filled` as still.
      pub fn band_speed(&self, slabs: std::ops::Range<usize>, x: usize, y: usize, filled: Option<&[bool]>) -> f32;
      /// The vector at a point given in cells (x, y) and depth share 0..1, nearest cell.
      pub fn at_point(&self, x: f32, y: f32, depth_share: f32) -> [f32; 3];
  }
  ```
  Solid cells: in `ROCK_SLABS` where `rock` is rock or sand; in `FRONT_SLABS` where `front` is rock or sand; none in `BACK_SLABS`. Corals are not part of it.

- [ ] **Step 1: Failing tests** on worlds of at most 24 × 12 cells:
  - `no_water_is_made_or_lost`: for every open cell the sum of face fluxes (velocity × face area, using `slab_thickness_m`) is below 1e-6 of the largest flux.
  - `nothing_passes_solids_glass_or_lid`: velocity is 0 in solid cells; the normal component at every wall, floor and lid face is 0.
  - `a_hole_through_the_rock_carries_water`: a wall of rock across the rock slabs with one hole: speed in the hole's cells is above the mean.
  - `water_goes_round_the_rock_through_the_front`: the same wall without a hole: the front slabs beside it have a non-zero along-tank component and z components of opposite sign before and behind the wall.
  - `a_closed_pocket_is_nearly_still`: a cavity closed on all sides in the slice (open only to itself): speed below 1 % of the mean.
  - `the_two_parts_are_scaled`: with `return_flow` 0 the mean speed over open cells equals `mean_flow` within 1 %; with `mean_flow` 0 it equals `return_flow`.
  - `it_is_the_same_every_time`: two calls give bit-identical results.
- [ ] **Step 2: Run** `cargo test -p reef-core --release current::`; expect compile failure, then failures.
- [ ] **Step 3: Implement `compute_current`** as the design's 4.1: solve `∇²p = ∇·f` with no-flux at solids, walls and lid; `u = f − ∇p` on faces, cell vectors from face means. `f` for the wavemaker: +x in the upper fifth of the water rows, all slabs. The pump part: source at the return, sink at the overflow, both placed in slab 7 at the pumps' (x, y). Scale each part to its mean and sum. The cells are 6 mm by several centimetres: use a solver that copes with that (conjugate gradients with a line or incomplete-Cholesky preconditioner, or multigrid); single-threaded and deterministic. Another method is allowed if all tests of Step 1 pass.
- [ ] **Step 4: Run the tests**; expect PASS.
- [ ] **Step 5: Add the timing bench** `long_current_of_the_reference_tank_is_timed` (`#[ignore]`, prints milliseconds for `WorldConfig::reference(7)`). Run it once: `cargo test -p reef-core --release -- --ignored long_current_of_the_reference_tank_is_timed --nocapture`. It must print under 120,000 ms; write the figure into the commit message. Commit.

### Task 3: Freeze format 7, and the world uses the current

**Files:**
- Create: `crates/reef-core/src/save/v7.rs` (the serialised structures of format 7 as they are now, following `v6.rs`)
- Modify: `save/mod.rs` (`VERSION = 8`, `UPGRADES` gains 7 → 8), `world.rs`, `transport.rs`, `coral/place.rs`, `coral/body.rs` callers, `crates/reef/src/hatch/side_world.rs`, `crates/reef/src/serve/{sim.rs,corals.rs,inspect.rs}`
- Remove: the field code of `flow.rs` once unused (keep `Pump`, `default_pumps`)

**Interfaces:**
- Consumes: Task 2's `Current`.
- Produces: `World.current: Current` (saved; computed in `World::new` and by the 7 → 8 upgrade, nowhere else). `World::speed_rock(x, y) -> f32` (rock band, filled cells still), `World::speed_front(x, y) -> f32` (front band), `World::speed_back(x, y) -> f32` (slab 6). Removed: `World.flow`, the unsaved vectors, `fill_current`, `flow_stale`, `FLOW_AT`, `Event::FlowRefreshed`, `row_speed_open`, `row_current_open`, `front_flow_open`, `bl_front`'s fixed contact.
- The design's 4.1 "who uses it": slice faces use the mean of open neighbours' `speed_rock`; a rock cell's front face uses `speed_front`, its back face `speed_back`, each through the same boundary-layer formula as slice faces; front sand tops and front corals use `speed_front`; a rock-layer patch uses the largest `speed_rock` of its cell and four neighbours; placement fit and the brain's flow input follow; `colony_current` returns the mean `[f32; 3]` over the cells touching the colony in its band.

- [ ] **Step 1: Freeze.** Copy today's saved structures into `save/v7.rs` with an `upgrade(v7) -> World` that for now converts field by field and computes the current. Test `a_format_7_file_loads_as_format_8` using a format 7 tank built by the test from the v7 structures (tiny world).
- [ ] **Step 2: Failing tests** in `world.rs`: `the_current_is_computed_once` (step a tiny world with a growing coral across a day's end: `world.current` is bit-identical before and after); `a_filled_cell_is_still_and_flows_again_when_freed` (`speed_rock` is 0 in a cell a coral fills and equals the computed speed after `RemoveCoral`); `a_rock_face_meets_the_front_water` (the front contact of a rock cell changes when the front slab's speed there is changed in a hand-made `Current`); `the_current_survives_save_and_load` (round trip equal).
- [ ] **Step 3: Implement**; delete what the Interfaces block lists as removed; update every caller the compiler names. The hatchery builds its side world once per hatch and clones it; check that no per-network path calls `compute_current`.
- [ ] **Step 4: Run both suites.** Tests that asserted exact values of the flat field are rewritten against the new one with the same intent (fast over exposed rock, still in pockets); none is deleted without a replacement.
- [ ] **Step 5: Commit.**

### Task 4: Xenia stalks as paths

**Files:**
- Modify: `crates/reef-core/src/coral/mod.rs` (`Stalk`), `coral/soft.rs` (rewritten), `coral/species.rs` + `crates/reef-core/species/pulsing_xenia/*.toml` (new numbers), `world.rs` callers, `save/v7.rs` (stalk conversion)
- Test: in `soft.rs`

**Interfaces:**
- Produces:
  ```rust
  pub struct Stalk {
      /// Centre cells from the foot outward, fine cells; steps[0] touches rock.
      pub steps: Vec<(u16, u16)>,
      /// Direction of the next step, radians, 0 = up, positive to the right.
      pub angle: f32,
  }
  impl Stalk { pub fn height(&self) -> usize; pub fn far_end(&self) -> (u16, u16); }
  /// The fine cells a stalk holds: the discs of radius `stalk_width_cells / 2` round its steps.
  pub fn stalk_cells(stalk: &Stalk, so: &Soft) -> Vec<(usize, usize)>;
  /// Free feet along the rock surface within `reach` cells of `from`, measured along the surface, nearest first: (foot cell, outward angle).
  pub fn feet_along_surface(fine: &Fine, behind: Option<&Grid>, occ: &Occupancy, from: (usize, usize), reach: usize) -> Vec<((usize, usize), f32)>;
  ```
  New `Soft` numbers (species file, each "assumption" in the changelog): `straight_steps = 3`, `steer_deg_per_step = 10.0`. `polyps` counts by `height()` as today. Attachment: rock only in the rock layer; in the front layer front rock or rock behind; not sand.
- 7 → 8: a format 7 stalk `(x, base_y, height)` becomes `steps` = the centre column from `base_y` upward, `angle` 0, holding exactly the same cells (assert in the upgrade test that the cell set is unchanged; where the 3-wide rectangle and the discs differ, the upgrade keeps the colony's saved cells and only derives `steps`).

- [ ] **Step 1: Failing tests** (tiny worlds): `a_stalk_grows_straight_out_of_a_wall` (foot on a vertical rock face: after 3 growth steps the far end is 3 cells from the wall along the outward normal); `then_it_turns_toward_the_light` (light from above: after 12 steps the far end is higher than the foot and `angle` is within 0.2 rad of up); `a_stalk_hangs_from_an_overhang_and_bends_out` (foot under a ledge, lit from the side: it ends outside the ledge's column); `it_shrinks_from_the_far_end` (starved: `height()` falls by one, the freed cells are water again, books closed); `a_new_stalk_goes_round_a_corner` (well fed, top crowded: the new stalk's foot is on the side face, reached along the surface); `no_stalk_stands_on_sand`; `a_colony_split_by_distance_along_the_surface` (the existing split rule with surface distance).
- [ ] **Step 2: Run** `cargo test -p reef-core --release soft::`; expect failures.
- [ ] **Step 3: Implement** `reshape` on paths. Growing claims the disc at the next step if all its cells are free water; if blocked, try 30° and 60° to each side as stony tips do; else the stalk does not grow this hour. Steering after `straight_steps`: compare the light three cells ahead to each side, as `skeleton.rs` does, turn by at most `steer_deg_per_step`.
- [ ] **Step 4: Run both suites**; fix callers (`crown_areas`, `top_row` users, `serve/corals.rs` stalk rows) to use `far_end`/`height`. Expect PASS.
- [ ] **Step 5: Commit.**

### Task 5: Xenia lets pieces go; pieces adrift

**Files:**
- Create: `crates/reef-core/src/coral/drift.rs`
- Modify: `coral/mod.rs` (`Colony.adrift`), `coral/soft.rs` (letting go), `world.rs` (step, events, inventory), species file, `save/v7.rs` (`adrift: None`)

**Interfaces:**
- Consumes: `Current::at_point`, `feet_along_surface`.
- Produces:
  ```rust
  pub struct Adrift { pub x: f32, pub y: f32, /* 0 front glass .. 1 back glass */ pub depth: f32, pub since_step: u64 }
  // Colony gains: pub adrift: Option<Adrift>  (a colony adrift holds no cells and no stalks; its tissue, symbionts and reserve are in `adrift_matter`)
  pub fn drift_step(world: &mut World, dt_s: f64);   // called once per step from World::step when any colony is adrift
  pub enum Event { .., PieceLetGo { parent: u32, piece: u32 }, PieceAttached { id: u32, layer: Layer, x: u16, y: u16 }, PieceLost { id: u32, how: Lost } }
  pub enum Lost { Overflow, Died }
  ```
  New `Soft` numbers ("assumption"): `let_go_per_day = 0.1`, `attach_per_hour = 0.5`, `adrift_max_days = 2.0`. A piece adrift keeps its polyps in: no pulsing, no catching, no dissolved uptake; its upkeep runs on its reserve with the pool's water. Seeded chance: `hash64(world seed, colony id, step)`.

- [ ] **Step 1: Failing tests**: `a_crowded_well_fed_colony_lets_a_stalk_go` (no free foot within reach, chance forced to 1: one outer stalk becomes a colony with `adrift`, its cells are water, inventory unchanged to 1e-12 relative); `a_piece_follows_the_current` (hand-made uniform `Current` of +x: after n steps `x` grew by n·u·dt/cell); `a_piece_attaches_where_it_touches_rock` (chance forced to 1: it becomes a colony with one stalk of the cells its tissue affords, in the band it was in, event `PieceAttached`); `a_piece_in_the_back_slabs_attaches_nowhere`; `a_piece_at_the_overflow_leaves_the_tank` (its matter is in `ledger.exported`, event `PieceLost { how: Overflow }`); `a_piece_dies_after_two_days` (matter goes to the water by the existing death path, inventory closed); `a_piece_never_leaves_the_tank` (start it at each wall, the floor and the lid with a current pointing outward: position stays inside for 1,000 steps); `a_piece_survives_save_and_load`.
- [ ] **Step 2: Run** `cargo test -p reef-core --release drift:: soft::`; expect failures.
- [ ] **Step 3: Implement.** Move with `at_point`, clamp at walls, floor and lid (slide along them). "Touches rock": a rock cell of the band within 2 fine cells of the point with a free foot from `feet_along_surface` (reach 2). Overflow: within one environment cell of the overflow pump's (x, y) while in `BACK_SLABS`.
- [ ] **Step 4: Run both suites**; expect PASS. `Corals::check` accepts a colony adrift (no cells) and nothing else without cells.
- [ ] **Step 5: Commit.**

### Task 6: Xenia takes up dissolved organic matter

**Files:**
- Modify: `coral/body.rs` (a new reaction beside `DIGEST_C`), `coral/species.rs`, both species files (`dom_uptake_m_per_day`: xenia fitted, Pocillopora 0), `docs/params-changelog.md`

**Interfaces:**
- Produces: `Body.dom_uptake_m_per_day: f64` (a piston speed: uptake of `DomLC` = it × tissue-and-crown area × concentration × `ext`, with `DomLN`, `DomLP` in the water's own ratio; carbon to the reserve, N and P toward the needs, any surplus back as it is for digested food). Subject to the shared `coral.uptake_share` cap.

- [ ] **Step 1: Read Bednarz et al. 2012** (search for the paper; it reports dissolved organic carbon uptake of a xeniid). If it gives a rate per area, convert it; if only the ratio to particle uptake is available, set the piston speed so that at the reference tank's usual `DomLC` and `Pom` (read them from `worlds/reference-seed7-stage2-day110.reef` with the existing readout) carbon by dissolved uptake is 15 times carbon by particle catch for a fully extended xenia. Record the working in the changelog.
- [ ] **Step 2: Failing tests**: `xenia_takes_dissolved_carbon_into_its_reserve` (one step in water with `DomLC`: reserve rises by what the pool lost, books balanced with `assert_balanced`); `the_ratio_to_particles_is_about_fifteen` (at the reference concentrations of Step 1: between 10 and 20); `pocillopora_takes_none`; `no_uptake_with_polyps_in` (`ext` 0).
- [ ] **Step 3: Implement**, run `cargo test -p reef-core --release body::`, expect PASS.
- [ ] **Step 4: Check xenia's budget by calculation** on one patch at noon and at night at the reference water (a unit test that prints carbon in and out per day): if income now exceeds what `reserve_max` and growth can take by more than 3 times, lower `clearance` or raise `maint_host` no further than the sources in the species file allow, and record it. Commit.

### Task 7: Cutting a stalk

**Files:**
- Modify: `coral/mod.rs` (`Corals::cut_stalk`), `world.rs` (`Command::CutStalk`), `crates/reef/src/serve/wire.rs` (documented command)

**Interfaces:**
- Produces: `Command::CutStalk { id: u32, stalk: u16 }` (index into the colony's `stalks`); the stalk's cells are freed, its share of tissue, symbionts and reserve (by cell count) goes to `ledger.exported`; cutting the last stalk removes the colony as `RemoveCoral` does. Refused with a reason for a stony colony, an unknown id or index, or a colony adrift.

- [ ] **Step 1: Failing tests**: `cutting_a_stalk_takes_its_share_out_of_the_tank` (inventory closed, the other stalks untouched); `cutting_the_last_stalk_removes_the_colony`; `a_stony_coral_cannot_be_cut`; `an_unknown_stalk_is_refused`.
- [ ] **Step 2: Run, implement, run** `cargo test -p reef-core --release cut_`; expect PASS. Commit.

### Task 8: Shop frags of 5 cm and the nearest place

**Files:**
- Create: `crates/reef-core/src/coral/frag.rs`
- Modify: `coral/mod.rs` (`add_frag` takes a shape), `world.rs` (`AddCoral`), `coral/place.rs` (fit and the count of places use the shop shape), `crates/reef/src/hatch/side_world.rs`, `tools/place-frags/src/main.rs`, `crates/reef/src/lib.rs`

**Interfaces:**
- Produces:
  ```rust
  pub const SHOP_FRAG_M: f64 = 0.05;
  pub struct FragShape { pub cells: Vec<(usize, usize)>, pub tips: Vec<Tip>, pub stalks: Vec<Stalk> }
  /// The 5 cm frag of `sp` with its foot at (x, y), or why it cannot stand there.
  pub fn shop_frag(fine: &Fine, behind: Option<&Grid>, sp: &SpeciesDef, x: usize, y: usize) -> Result<FragShape, String>;
  /// The nearest (x, y) within `radius` fine cells where `Corals::can_place` holds for the shop frag; ties by smaller y, then smaller x.
  pub fn nearest_place(corals: &Corals, grids: [&Grid; 2], species: usize, layer: Layer, x: usize, y: usize, radius: usize, p: &Params) -> Option<(usize, usize)>;
  ```
  Stony: from one upright tip, advance and fork by the species' `branch_radius_cells`, `fork_half_angle_deg` and fork distance without steering until the highest cell is `SHOP_FRAG_M` above the foot; tips live. Soft: three stalks on the three nearest feet (`feet_along_surface`), heights 5 cm, 4 cm, 4 cm, straight along each foot's outward angle. `breed::settle` keeps `Corals::frag_shape`.

- [ ] **Step 1: Failing tests**: `a_pocillopora_frag_is_five_centimetres_high_with_branches` (highest cell 16 or 17 fine cells above the foot, at least 3 live tips); `a_xenia_frag_is_three_stalks` (tallest 16 or 17 steps); `the_same_place_gives_the_same_frag`; `a_frag_is_filled_like_a_healthy_coral` (tissue, symbionts, reserve and skeleton per cell as `add_frag` sets them; all booked as imported; inventory closed); `a_frag_that_does_not_fit_is_refused_with_a_reason` (inside rock, at the surface row, on another colony, outside the grid: `Err`, nothing changed); `the_nearest_place_is_found_or_none` (a foot 5 cells away is returned with radius 10, `None` with radius 3); `a_recruit_is_still_small` (`settle` gives 13 cells).
- [ ] **Step 2: Run, implement, run both suites**; hatchery and tool tests that counted a frag's cells are updated. Commit.

### Task 9: The corals' need for phosphate

**Files:**
- Modify: both species files, `coral/body.rs` only if the reach of uptake is changed, `docs/params-changelog.md`

- [ ] **Step 1: Try to open Godinot et al. 2009** (phosphate uptake kinetics of a scleractinian coral) and a source for coral tissue or symbiont C:P. Note what opened.
- [ ] **Step 2: Failing test** `growth_at_0_3_umol_phosphate_is_at_least_four_fifths_of_full` in `body.rs`: one patch, light and food ample, nitrogen ample, 200 steps at 0.3 µmol/L and at 2 µmol/L phosphate: tissue gained at 0.3 is at least 0.8 of that at 2. For both species.
- [ ] **Step 3: Fit** the best-supported of `k_po4`, the phosphorus needed per carbon grown, and the uptake's reach until the test passes; a value from an opened source wins over an assumption. Changelog entry per number, marked "author's call until Godinot et al. 2009 is read" where it is one. Run `cargo test -p reef-core --release body::`. Commit.

### Task 10: Plumes

**Files:**
- Create: `crates/reef-core/src/plume.rs`
- Modify: `config.rs` (`WorldConfig.plumes: bool`, true by default, false in `side_world_of`), `world.rs` (daily sums per colony, the day's-end call, where patches and films read the water), `transport.rs` (film contacts), `save/v7.rs` (zeros)

**Interfaces:**
- Consumes: `Current`, colonies.
- Produces:
  ```rust
  /// The dissolved fields a plume carries, as indices into the pool's fields.
  pub const PLUME_FIELDS: &[usize];   // O2, DIC, alkalinity, Ca, TAN, NO3, PO4, DomLC, DomLN, DomLP
  #[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
  pub struct Plume { /* per band (0 rock, 1 front), environment cell, field: mol/m³ over the pool's value */ pub diff: Vec<f32> }
  impl Plume { pub fn at(&self, layer: Layer, x: usize, y: usize, field: usize) -> f64; }
  /// What each living, attached colony gave to the water (+) or took (−) per second, mean over the day, per plume field.
  pub struct Exchange { pub colony: u32, pub per_s: Vec<f64> }
  pub fn compute_plume(current: &Current, world_geometry: &Geometry, colonies: &[ColonyPlace], exchange: &[Exchange], seed: u64) -> Plume;
  ```
  `World` keeps `plume: Plume` (saved) and per-colony running sums for the day. At the last step of a tank day, if `config.plumes` and a living attached colony exists: compute and store; otherwise leave zeros. Readers: a coral patch of colony A sees `pool + diff` built from all colonies except A (store per-colony footprints sparsely for the day, or subtract A's own share; the builder chooses) and never below 0; a film slot on rock or sand sees `pool + diff` of all colonies. All uptake and release stay booked against the pool.

- [ ] **Step 1: Failing tests** (tiny worlds, hand-made uniform `Current` along +x): `water_downstream_of_a_coral_differs_from_water_upstream` (one colony releasing oxygen: `diff` for O2 is positive in cells downstream, about 0 upstream and far to the side); `the_plume_scales_with_what_the_coral_gave` (double exchange, double `diff`); `a_colony_does_not_meet_its_own_plume`; `films_meet_it` (a film slot's contact concentration equals pool + diff); `it_never_makes_a_concentration_negative`; `the_books_do_not_notice` (30 steps with a strong plume: inventory drift as without); `no_corals_no_plume` and `off_in_the_hatchery` (`diff` all zero, and `compute_plume` not called); `it_is_the_same_every_time`.
- [ ] **Step 2: Run** `cargo test -p reef-core --release plume::`; expect failures.
- [ ] **Step 3: Implement.** Footprint by seeded tracer points released at the colony's cells and followed through the current with a small random spreading (a set diffusivity, "assumption", in `params/default.toml` as `plume.spread_m2_s = 1e-4`) until they have travelled one tank length or left through the overflow; a cell's share is the time points spend in it over the cell's volume, normalised so that a release of 1 mol/s gives the excess in mol/m³. Deterministic point seeds from `(seed, colony id, point index)`.
- [ ] **Step 4: Bench** `long_plume_of_the_reference_tank_is_timed` (`#[ignore]`, 50 colonies spread over the reference rock): run once, must print under 1,000 ms. Run both suites. Commit.

### Task 11: Migration to format 8, whole

**Files:**
- Modify: `save/v7.rs`, `crates/reef/src/main.rs` (`reef migrate`), `crates/reef/tests/` (the one normal test that calls `reef migrate` through the binary), `docs/gates-stage2.md`

- [ ] **Step 1: Failing tests**: `a_format_7_tank_with_corals_migrates_without_gain_or_loss` (a tiny format 7 world built from the v7 structures with one Pocillopora and one two-stalk xenia: after the upgrade the colonies' cell sets are identical, the inventory is equal to 1e-12 relative, `Corals::check` passes, and 5 steps run); `the_feeding_share_of_an_old_tank_becomes_0_3` (0.02 → 0.3; a tank that held 0.1 keeps 0.1); `the_migrated_tank_has_a_current_and_no_plume`.
- [ ] **Step 2: Implement, run both suites.** The binary test migrates a format 7 fixture written by the previous release: commit a tiny fixture `crates/reef/tests/fixtures/tiny-v7.reef` produced from `master` before this branch's format change (`git stash`-free: build it with `git worktree add /tmp/... master` and `reef new` on the smallest tank, a few steps).
- [ ] **Step 3: Commit.**

### Task 12: Wire protocol 6

**Files:**
- Modify: `crates/reef/src/serve/{wire.rs,corals.rs,pictures.rs,frame.rs,http.rs}`, `crates/reef/client/js/{protocol.js,corals.js,api.js}`, their tests

**Interfaces:**
- Produces (document each in `wire.rs`'s header as the others are):
  - hello: `protocol: 6`, `slabs: 8`, `slab_share: [f32; 8]` (each slab's share of the depth).
  - Picture tag 5 (current): for each slab, each environment cell: `vx, vy, vz` as i8, 127 = `flow_full_m_s`; sent once per viewer on join (and after a rollback or a new tank).
  - Picture tag 3 (shapes): cells as today; then stalks as `colony u16, n u16, n × (x u16, y u16), angle i8 (127 = π)`; then tips as today.
  - Frame text: `colonies[i].adrift: null | {x, y, depth}`; `light_gain: f32` (the light picture's bytes are `light × gain`, gain chosen per picture so the largest byte is 255, at most 64; 1 by day).
  - `GET api/species/{name}/fit?layer&x&y`: gains `snapped: null | {layer, x, y}` (`nearest_place`, radius 10 fine cells = 3 cm) and `cells: [[x, y], ...]`, `stalks`, `tips` of the shop frag at the snapped place; the verdict fields are for the snapped place.
  - Command `{"CutStalk":{"id":n,"stalk":k}}`, key holders only.
  - Client: `parseCurrent(bytes, hello) -> { slabs, w, h, v: Int8Array }`, `parseShapes` returns `stalks: [{ colony, steps: [[x, y]], angle }]`; `api.fit` returns the new fields; `api.cutStalk(id, stalk)`.

- [ ] **Step 1: Failing tests**: Rust: `the_current_picture_holds_three_bytes_per_cell_and_slab`, `a_stalk_goes_out_as_its_path`, `a_dim_light_picture_uses_the_whole_byte_range` (largest byte 255, `light_gain` such that byte / gain restores the old byte within 1), `a_dark_picture_has_gain_1_and_zeros`, `the_fit_answers_with_the_snapped_place_and_the_frags_cells`, `the_fit_of_a_place_with_nothing_near_has_no_snap`, `cut_stalk_needs_the_key`. Node: `protocol.test.mjs` and `corals.test.mjs` parse hand-built bytes of each new layout; `api.test.mjs` for the new fit fields.
- [ ] **Step 2: Run, implement, run** `cargo test -p reef --release`; expect PASS (client drawing may still use the old data; keep `parseFlow` consumers compiling by deriving the rock band's 2D field in `corals.js` until Task 17 removes it). Commit.

### Task 13: Projection, zoom and moving

**Files:**
- Create: `crates/reef/client/js/projection.js`, `crates/reef/client-tests/projection.test.mjs`
- Modify: `fit.js`, `view.js`, `fit.test.mjs`

**Interfaces:**
- Produces:
  ```js
  // Depth share d: 0 = front glass, 1 = back glass. The picture frame is the front glass.
  export const BACK_SCALE = 0.86;          // the back wall's size against the frame
  export const EYE_Y = 120;                // art pixels from the tank's top (a third of 360)
  export const DEPTH = { front: 0.15, rock: 0.55, back: 1 };
  export function scaleAt(d);                               // 1 − (1 − BACK_SCALE)·d
  export function project(tankW, x, y, d);                  // tank art px at depth d -> picture art px [px, py]
  export function unproject(tankW, px, py, d);              // the inverse
  export function layerSize(tankW, tankH, d);               // whole-pixel size and offset of a layer's picture: { w, h, left, top }
  // fit.js
  export function fit(screenW, screenH, tankW, dpr, tankH, zoom = 1);   // scale = base × zoom, zoom a whole number 1..6
  export class Pan { /* gains y and zoomAt(zoom, artX, artY): keeps the art pixel under the pointer in place */ }
  ```
  `view.js`: wheel changes zoom by whole steps about the pointer; drag pans x and, when zoomed, y; the drift runs only at zoom 1 and is held while zoomed, placing or in the Lens. `view.artAt(clientX, clientY)` returns picture art pixels; callers turn them into cells with `unproject` for the layer they mean.

- [ ] **Step 1: Failing tests**: `project_and_unproject_are_inverse` (within 1e-9 for d in {0, 0.15, 0.55, 1}); `the_front_glass_is_the_frame` (`project(w, x, y, 0)` is `[x, y]`); `the_back_wall_is_0_86_of_the_frame_about_the_eye` (corners); `zoom_keeps_the_pixel_under_the_pointer`; `zoom_is_whole_and_between_1_and_6`; `the_drift_stops_while_zoomed`; `a_small_screen_still_fits_the_tank_at_zoom_1`.
- [ ] **Step 2: Run** `cargo test -p reef --release --test client`; implement; run; expect PASS. Commit.

### Task 14: A body from a cell mask

**Files:**
- Create: `crates/reef/client/js/body.js`, `crates/reef/client-tests/body.test.mjs`

**Interfaces:**
- Produces:
  ```js
  // mask: Uint8Array cw × ch (1 = solid). pxPerCell: output pixels per cell (may be fractional).
  // Returns { w, h, inside: Uint8Array, height: Float32Array, nx, ny, nz: Float32Array } at output resolution.
  export function bodyOf(mask, cw, ch, pxPerCell, { edge = 1, bulge = 3, rough = 0.1, seed = 0, below = 1 } = {});
  // The shading factor of a pixel for light from above and slightly in front; its mean over a body is 1.
  export function shadeOf(body, { strength = 1 } = {});      // Float32Array
  // Bilinear sample of a per-cell quantity (n channels) at output pixel (x, y), using only cells where mask is 1.
  export function sampleCells(values, n, mask, cw, ch, pxPerCell, x, y, out);
  ```
  `inside` is the mask smoothed (box blur of radius `edge` cells, threshold ½): the outline differs from the cells' by at most half a cell. `height` rises from the outline to the middle of thick parts (blur radius `bulge` cells) plus seeded value noise. `below`: what counts outside the grid's bottom (1 = solid, for rock sunk in sand).

- [ ] **Step 1: Failing tests**: `no_stair_remains` (a diagonal staircase mask: along the outline no run of more than `pxPerCell/2 + 1` pixels is axis-aligned); `the_outline_is_within_half_a_cell` (every `inside` pixel is within half a cell of a mask cell and every pixel more than half a cell inside the mask is `inside`); `a_hole_stays_open` (a 2 × 2 cell hole: its centre is not `inside`); `a_one_cell_bridge_is_kept` (connected mask stays connected); `thick_parts_bulge` (height at the middle of a 10-cell block above height near its edge); `the_shade_averages_one` (within 2 %); `undersides_are_darker_than_tops`; `the_same_seed_gives_the_same_body`; `an_empty_mask_gives_nothing` and `a_full_mask_gives_a_flat_body` (no NaN).
- [ ] **Step 2: Run, implement** (the mock-up `docs/art/ui/mockups-2026-12-06/corals-grown-v2.html`, functions `paintRock` and `paintCorals`, shows one working way), **run**; expect PASS. Commit.

### Task 15: The scene: box, rock and sand

**Files:**
- Modify: `crates/reef/client/js/scene.js` (rewritten), `palette.js`, `scene.test.mjs`
- Consumes: `projection.js`, `body.js`, the converter (`colour.js`, unchanged), kinds, films and light pictures, `light_gain`

**Interfaces:**
- Produces: `class Scene { constructor(hello, kinds, options); setKinds(kinds); update(light, films, lightGain); pixels /* RGBA, tankW × 360 picture art px */; rockBody /* bodyOf result, for the corals' crust */; bedTopAt(px) /* picture y of the bed's top at the front glass */; faceAt(px, py) -> "bed" | "rockface" | "water" /* what the front-most drawn thing is, for placing */ }`.
- Drawing, back to front (design 5.1 to 5.3): side glass and back wall lit by the row's unshadowed light as the back pane is today; the surface band; the bed's top from the back wall forward to the rock's depth; the rock body at `DEPTH.rock` (light and film tint per pixel by `sampleCells`, times `shadeOf`, through the converter); the bed's top from the rock's depth to the front glass; the cut at the front glass. Haze: each pixel at depth d is mixed toward the back pane's colour of its row by `HAZE × d` (`HAZE = 0.25`). Shafts: `SHAFTS = 0.08` × the lamp's level, added before the converter's output, none at level 0. The body and the bed's geometry are rebuilt only in `setKinds`.

- [ ] **Step 1: Failing tests**: `no_block_edge_shows` (a staircase rock under even light: no 4-pixel run of identical colour ends at a cell border along the outline for more than half the outline); `the_rock_keeps_the_simulations_brightness` (mean colour of the rock's pixels within 3 % of today's flat colour for the same light and films); `a_film_tints_its_place_and_fades_into_the_next` (two neighbouring cells with different film: colours at their centres differ, the pixel between is between them); `a_hole_shows_the_back_wall`; `the_bed_runs_from_the_glass_to_the_back_wall` (a column of pixels at the bottom middle: cut, then top, then back wall, no gap); `the_beds_height_is_the_simulations` (`bedTopAt` equals the front kinds' top); `things_further_back_are_hazier`; `no_shafts_with_the_lamp_off`; `geometry_is_not_rebuilt_per_frame` (`update` twice: `rockBody` is the same object); `faceAt_tells_bed_rockface_and_water`.
- [ ] **Step 2: Run, implement, run** the client tests; expect PASS. Tests of the old block scene are replaced one for one where their intent still holds (light, films, back pane), deleted where it was the blocks themselves. Commit.

### Task 16: Corals in the scene

**Files:**
- Modify: `crates/reef/client/js/coralscene.js` (rewritten), `sprites.js`, `fluorescence.js`, `coralscene.test.mjs`, `crates/reef/src/serve/http.rs` (the sprite count), remove from `assets/` and `crates/reef/client/sprites/`: `pocillopora_*_tissue*`, `pocillopora_*_tip*`, `pocillopora_skeleton_tile_base.png`

**Interfaces:**
- Consumes: `Scene`, `bodyOf`, `sampleCells`, `project`, shapes (cells, stalk paths, tips), coral state, `colonies[i].flow`/current, `adrift`.
- Produces: `class CoralScene { draw(scene, shapes, state, frame, timeS) -> pixels; colonyAt(px, py) -> { colony, stalk | null } | null }` (front layer first, then rock layer; for a soft colony the stalk whose cells are nearest).
- A stony colony: `bodyOf` its fine cells (per colony, cached until its cells change), colour per pixel from its patches by `sampleCells` (host over skeleton, symbiont cover, as `palette.js` has them), times `shadeOf`, lit by the patches' face light; dead: skeleton only. Crust: rock pixels within 3 px of the colony's body take 60 % of the colony's nearest tissue colour. Polyps: the existing 3 × 3 strips on patches. Fluorescence: on living tissue pixels where `(x·3 + y·5) % 7 == 0` or the polyp is drawn, by `fluorescence.js`.
- Xenia: each stalk's body from its path's cells; drawn shifted sideways by the colony's current, growing along the stalk (as `motion.js` leans today), and bent downward by up to 30 % of its length as its patches' `ext` goes to 0; crowns at the far end from the existing pulse and bud frames. A colony adrift: one bud frame at `project(x, y, depth)`.

- [ ] **Step 1: Failing tests**: `a_stony_coral_has_no_cell_stairs`; `its_colour_follows_its_patches` (bleached half is paler); `a_dead_colony_is_bare_skeleton`; `the_crust_joins_coral_and_rock` (rock pixels next to the foot are tinted, rock 6 px away is not); `a_coral_in_the_dark_is_dark`; `fluorescence_only_on_living_tissue`; `a_xenia_stalk_follows_its_path` (a path that bends right is drawn bending right); `it_leans_with_the_current_and_droops_with_its_polyps_in`; `nothing_moves_in_still_water_with_polyps_out`; `a_piece_adrift_is_drawn_at_its_depth` (smaller and hazier at depth 0.9 than at 0.1); `colonyAt_finds_the_front_coral_first_and_the_stalk`; Rust: the embedded sprite count assertion with the new number.
- [ ] **Step 2: Run, implement, run**; expect PASS. Commit.

### Task 17: Motes in three dimensions

**Files:**
- Modify: `crates/reef/client/js/motes.js`, `motes.test.mjs`, `corals.js` (drop the 2D field derived in Task 12)

**Interfaces:**
- Consumes: `parseCurrent`, `project`, the shapes' filled cells.
- Produces: each mote has `x, y` (cells) and `depth` (0..1); `step(dt)` moves it by the current at its slab plus a seeded wobble of `WOBBLE = 0.15` × the local speed; solids and filled cells stop it (it slides); a mote that reaches the overflow or cannot move for 30 s is set anew at a seeded open place. `draw(pixels, scene)` draws motes behind the rock (depth above 0.8), between (0.3 to 0.8, only in open cells of the slice) and in front, each at `project` of its place, 2 px in front of depth 0.3, 1 px behind, hazed like the scene.

- [ ] **Step 1: Failing tests**: `a_mote_in_a_rock_hole_leaves_it` (a field circling in a hole with a small through-flow in z: after 2,000 steps the mote's depth has left the rock band); `no_mote_stays_on_a_closed_loop` (a purely circular field: after 500 steps its distance from the loop's radius has changed); `a_mote_never_enters_rock`; `motes_behind_the_rock_are_hidden_by_it`; `the_same_seed_gives_the_same_motes`; `still_water_still_motes` (zero field: no movement).
- [ ] **Step 2: Run, implement, run**; expect PASS. Commit.

### Task 18: The night lift

**Files:**
- Create: `crates/reef/client/js/night.js`, `night.test.mjs`
- Modify: `scene.js`, `coralscene.js` (both light through one function), `palette.js`

**Interfaces:**
- Produces:
  ```js
  export const NIGHT_BELOW = 0.05;   // lamp light (share of full, luminance) below which the lift begins
  export const NIGHT_FLOOR = 0.10;   // lit sand's brightness at no light, share of full scale
  export const NIGHT_DESATURATE = 0.55;
  export const NIGHT_TINT = [0.62, 0.78, 1.0];   // the floor's colour, linear RGB
  // weight 0 by day, 1 at no light, smooth between
  export function nightWeight(lampShare);
  // linear RGB of a surface: `lit` from the converter, `reflect` its reflectance in linear RGB under white, `shade` its body's factor
  export function lifted(lit, reflect, shade, weight, out);
  ```
  `lifted` = `lit` + weight × `NIGHT_FLOOR` × `NIGHT_TINT` × grey(`reflect`) mixed `NIGHT_DESATURATE` toward grey × `shade`, and `lit` itself is mixed toward its grey by weight × `NIGHT_DESATURATE`. `lampShare` comes from the frame's lamp levels; the light picture's `light_gain` is divided out before the converter.

- [ ] **Step 1: Failing tests**: `by_day_nothing_changes` (weight 0: `lifted` returns `lit` bit for bit); `at_no_light_lit_sand_is_a_tenth` (within 0.02); `a_full_moon_is_lighter_than_a_new_moon`; `the_change_is_gradual` (`nightWeight` continuous and monotone from `NIGHT_BELOW` to 0); `shapes_stay_readable_at_new_moon` (a shaded rock's brightest and darkest pixel differ by at least 3 of 255); `nothing_is_bright_at_new_moon` (no channel above 80 of 255); `a_dim_light_picture_shows_no_bands` (moonlight bytes with `light_gain` 50: at least 20 distinct brightness levels down a lit column); `all_zero_and_all_one_pictures_do_not_divide_by_zero`.
- [ ] **Step 2: Run, implement, run**; expect PASS. Update the master spec's section 10 sentence "no automatic exposure, so night is dark". Commit.

### Task 19: Lamp, rim, cabinet, room; the channels' colours in Controls

**Files:**
- Create: `crates/reef/client/js/surround.js`, `surround.test.mjs`
- Modify: `view.js`, `fit.js` (the lamp's height), `controls.js`, `style.css`, `palette.js`

**Interfaces:**
- Consumes: `lampColours` (scene.js), the lamp's levels.
- Produces: `drawSurround(ctx, place, lamp)`: a housing `LAMP_HOUSING_ART_PX = 10` high hanging `LAMP_GAP_ART_PX = 8` above the tank's rim, as long as 0.8 of the tank, dark (`#15191b`), with a 2 px glow strip beneath in `mixedLampColour(colours, levels)` (the channels' screen colours added and clipped; black when all levels are 0); a 2 px glass rim round the tank lighter than the room; a cabinet of the tank's width with a top edge, two doors and a plinth in three greys; the room stays `#05090A`. `controls.js`: each lamp channel row gets a square swatch in that channel's colour at full level.

- [ ] **Step 1: Failing tests**: `the_glow_is_the_sum_of_the_channels` ; `the_glow_is_black_with_the_lamp_off`; `no_single_channel_segment_is_drawn` (the strip is one colour along its length); `the_fixture_fits_the_room_above_or_is_left_out` (with less than 20 art px above the tank nothing is drawn there); `each_channel_row_shows_its_colour`.
- [ ] **Step 2: Run, implement, run**; expect PASS. Commit.

### Task 20: Placing by dragging the card

**Files:**
- Modify: `crates/reef/client/js/shop.js`, `sheets.js` (`fitPlace`), `main.js`, `view.js`, `index.html`, `style.css`, `shop.test.mjs`
- Consumes: `api.fit` (Task 12), `Scene.faceAt`, `unproject`, `CoralScene` for drawing the ghost

**Interfaces:**
- Produces:
  ```js
  // Which layer and fine cell a pointer place means (design 6.1): over the bed -> front, on the bed's top; over the rock's drawn face -> front, in front of the rock; else rock.
  export function placeUnder(scene, tankW, px, py);          // { layer: "rock" | "front", x, y }
  export function verdictWords(fit);                         // e.g. "light good, current weak"; "no room here" when nothing snaps
  class Shop { /* pointerdown anywhere on a .card (with the key) starts a drag after 4 px of movement; the panel gets .away; pointermove asks DragFit; pointerup places at fit.snapped or cancels; Escape cancels */ }
  ```
  The ghost is drawn in the tank picture by `CoralScene` from `fit.cells`/`stalks`/`tips` at the snapped place with the card's colour form, at 70 % opacity; grey (`NIGHT`-style desaturated) at the pointer's own place when `snapped` is null. The words sit in a small label beside the ghost. Without the key a card cannot be dragged and shows no drag cursor. "Take a frag", `.frag`, `.frag-ghost` and the tap-then-tap path are removed.

- [ ] **Step 1: Failing tests** (Node, with a fake DOM as the existing shop tests use): `dragging_a_card_starts_placing_and_hides_the_shop`; `a_click_without_movement_does_not_start_placing`; `the_ghost_is_the_frags_cells_at_the_snapped_place`; `where_nothing_fits_the_ghost_is_grey_and_a_drop_places_nothing` (no `AddCoral` sent, the label says "no room here"); `letting_go_places_at_the_snapped_place` (`AddCoral` with `snapped.layer/x/y`); `letting_go_outside_the_tank_cancels`; `escape_cancels`; `a_refused_placing_says_why` (422: the server's reason in the label, shop back); `without_the_key_cards_do_not_drag`; `placeUnder_bed_rockface_water`; `verdictWords` for good/weak/too strong light and current.
- [ ] **Step 2: Run, implement, run**; expect PASS. Commit.

### Task 21: Selecting, removing, cutting

**Files:**
- Modify: `main.js`, `inspector.js`, `index.html`, `style.css`, `inspector.test.mjs`
- Consumes: `CoralScene.colonyAt`, `api.command({RemoveCoral})`, `api.cutStalk`

**Interfaces:**
- Produces: a click on a coral (not in Lens mode, not placing) selects it: an outline 1 px round its body and a small bar at the tank's top left with the species' name and, with the key, `Remove` and, for a xenia stalk, `Cut stalk`. Each asks once (`confirm`) with what happens ("Remove this coral from the aquarium?", "Cut this stalk off?"). The inspector's colony view opens from the bar's name as before. Clicking water deselects.

- [ ] **Step 1: Failing tests**: `clicking_a_coral_selects_it`; `with_the_key_remove_is_offered_and_sends_RemoveCoral_after_confirm`; `a_xenia_stalk_offers_cut_and_sends_CutStalk_with_its_index`; `declining_the_confirmation_sends_nothing`; `without_the_key_neither_is_shown`; `clicking_water_deselects`; `a_refusal_is_shown_in_the_bar`.
- [ ] **Step 2: Run, implement, run**; expect PASS. Commit.

### Task 22: Panels without prose; the browser tests

**Files:**
- Modify: `index.html`, `controls.js`, `readouts.js`, `lens.js`, `sheets.js`, `style.css`, `crates/reef/client-tests/{browser,full,corals-browser,keeper-browser}.mjs`, `crates/reef/tests/client.rs`

- [ ] **Step 1: Remove** every `.note` paragraph and explanatory sentence in the Controls, Readouts, Lens and Species panels; where a note carried a fact, turn it into a label and value (for example "Key: this tab only"). A Node test `no_panel_holds_a_sentence` reads `index.html` and the panels' rendered text from each module's test fixture and fails on any text node inside a `.panel` with more than 6 words, confirmations excepted.
- [ ] **Step 2: Bring the four browser tests up to the new markup and picture**: dragging `#shop .card` into the tank places a coral; selecting and removing one; the canvas `data-*` attributes they read; a check at 390 × 844 that the tank is shown and no placing control exists.
- [ ] **Step 3: Run** the Node tests in the normal suite, then the four ignored browser tests once (`NODE_PATH=<playwright>/node_modules REEF_CHROMIUM=/usr/lib64/ungoogled-chromium/chromium-browser cargo test -p reef --release --test client -- --ignored`); expect PASS. Take screenshots of the tank by day, at dusk and at new moon from the browser test into `docs/art/review/` for the report. Commit.

### Task 23: The documents follow; the whole is checked; push

**Files:**
- Modify: master spec (sections 5, 6.3, 6.5, 7, 10 and the stage 2 list: the current once per aquarium in 8 slabs, plumes, xenia, frags, the night, the picture), `docs/gates-stage2.md`, `docs/deploy.md`, `README.md`, a new `docs/handoff-2026-12-07.md`

- [ ] **Step 1: Bring the documents into line** with what was built; nothing in them may describe the flat field, the block picture or "night is dark" as current.
- [ ] **Step 2: Run both normal suites, timed**: `time (cargo test -p reef-core --release && cargo test -p reef --release)`; under 8 minutes. `cargo clippy --release --all-targets` clean as on `master`.
- [ ] **Step 3: Whole-branch review** (a fresh reviewer on the diff against `master`, with the design and this plan's Review Focus); fix what it finds.
- [ ] **Step 4: Push** the branch, open a pull request to `master`, merge it when the review's findings are closed.

### Task 24: Deploy to production (the owner's order: before the long runs)

- [ ] **Step 1: Build** `cargo build --release`; note the binary's step time on the reference tank (`reef` prints it as the workflow does).
- [ ] **Step 2: Try the migration on a copy first.** Ask the owner for a copy of the production data directory or run on the server: copy the data directory aside (`sudo cp -a <data> <data>.before-v8`), run `reef migrate` on a second copy, start the new binary on it on another port, load the page, look at the tank.
- [ ] **Step 3: Update** as `docs/deploy.md` says (copy `target/release/reef`, install to `/usr/local/bin/reef`, stop the service, `reef migrate` on the data directory, start the service). `sudo` on the server needs the owner's password: give the owner the exact commands, in order, with the way back (stop, restore `<data>.before-v8` and the old binary, start).
- [ ] **Step 4: Check** `https://reef.overcuriousity.org` loads, shows the migrated tank in the new picture, and a frag can be dragged in with the key (the owner, or the browser test pointed at production without placing).

### Task 25: Closing runs (each once; a fault is fixed and the run repeated at most twice, then stop and report to the owner)

- [ ] **Step 1: The run-in gate and the dose test** on the reference seed (`docs/gates-stage2.md`); re-fit the two nitrifier rates if they fail (at most three runs, changelog entry).
- [ ] **Step 2: The full hatch** of both species (50 generations, 32 networks, 10 days), with the shop frags, without plumes; install both `stock.bin` into `crates/reef-core/species/<name>/`; the normal suites pass with them; commit.
- [ ] **Step 3: The 100-day check** (`docs/gates-stage2.md`, "The check: a grown xenia"), both species stocked, plumes on, feeding share 0.3, in 10-day pieces, read with `tools/coral_readout.py`. Passes when: both species alive and larger than set (Pocillopora advanced tips, xenia gained stalks); books closed; ammonia and nitrite within the run-in gate's bounds; xenia holds less than half of the rock's free surface; creeping and letting go happened at least once, or the report says why not. Also record what Pocillopora's tenfold catch does to particles and drifting cells.
- [ ] **Step 4: The stage 2 gates and the report** `docs/stage2-report.md`: every gate with its figures, the pictures of Task 22, every assumption without a source (the films' nitrate cycling, the plume's spreading, xenia's new numbers, the phosphate fit), the hatch's findings on pulsing and the touch reflex, whether the hatched stocks hold up under plumes.
- [ ] **Step 5: Release.** Merge, tag `v0.2.0`, watch `.github/workflows/release.yml`; if the static build's step time is more than a tenth slower than the normal one, build against an old glibc. Try `install.sh`'s download in a clean container or directory. Give the owner the commands to put the release with the new stocks on the server.
