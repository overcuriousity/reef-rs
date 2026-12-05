# Stage 2, Plan A (revised after the design round): two grids, three layers, a front layer, corals

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The stage 1 tank is rebuilt on the owner's design-round answers (environment at 6 mm, three real layers in depth, a front layer with sand), and two corals can then be placed in it by command and live or die by its water: Pocillopora damicornis and pulsing xenia, in the rock layer or the front layer. The moonlight follows the moon.

**Architecture:** The environment (water, rock, sand and the microbes: the slots) lives on a grid of 6 mm cells. Corals live on a grid of 3 mm cells laid over it: one environment cell is 2 × 2 fine cells. The tank's depth is divided into a front layer (30%), the rock layer (50%) and a back layer (20%). The rock layer is the slice of stage 1. The front layer is a second grid: a sand bed, water, and corals; the back layer is water only. All open water of the three layers is the one mixed pool. A coral is a colony: fine cells in one layer, one network, three stores of matter (tissue with symbionts, a carbohydrate reserve, the skeleton's calcium carbonate). Living coral holds no pore water and no films. A dead colony's skeleton turns into rock that films settle on.

**Tech Stack:** Rust, the crates `reef-core` and `reef`; the browser client in plain JavaScript modules. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-02-reef-rs-design.md`. **Master plan:** `docs/superpowers/plans/2026-12-04-stage2-corals.md` (the design round's options, the speed budget, Appendix A with every parameter and source, Plans B and C in outline). This file replaces the master plan's Tasks 2 to 10. Where a task below says "master plan Task N", that text applies with the changes listed here; where the two disagree, this file wins.

## The design round's answers (owner, 2026-12-05)

| Question | Answer |
|---|---|
| (a) Depth | **A2**, three real layers, fixed: front 30%, rock 50%, back 20% of the tank's depth. No setting. |
| (b) Light in caves | **B2**: every water cell gets at least `scatter ×` the unshadowed light of its row. |
| (c) Front layer | It holds water, **a sand bed and corals now**; later, animals may move there. Its water is part of the mixed pool and has no flow field of its own. |
| (d) Depth in the picture | **D1**: drawing order only. |
| (e) Cell size | **E4**, two grids: water, rock and sand all at 6 mm; corals (and later animals) at 3 mm. |
| (f) Corals on the grid | Skeleton **F1, and a dead skeleton becomes rock**; tissue **T1**; branches **G2**; xenia **X1**; shading **S1** (cells opaque, crowns cast no shade); volume **V1**. |
| (g) Brain | The master plan's table: growth rate and direction are physiology. |
| (h) Pocillopora | **H2**: both corals may go in at once. No stocking age. |
| (i) Stock | **I1**: embedded in the species package. |
| `calc_n` | 1.0 |
| Moon epoch | Meeus' mean new moon. |
| Scope of this session | Plan A only. Plans B and C are written and built later. |

## Author's calls that follow from the answers

Each is recorded in the spec by Task 1 as "(author's call)".

1. **Lengths.** `WorldConfig::length_cells` counts environment cells of 6 mm (75 to 417; the reference tank is 216). `CELL_M = 0.006`, `FINE = 2`, `FINE_M = 0.003`, `HEIGHT_CELLS = 90`, `HEIGHT_FINE = 180`.
2. **The layout is still made at 3 mm** from the same seed and merged 2 × 2 by the rule of the 6 mm experiment (`experiments/stage1/plan5/cell6mm.patch`), so a seed gives the rock it always gave.
3. **Layers.** A rock or sand cell of the slice is as deep as the rock layer (0.5 × `depth_m`). The front layer's cells are 0.3 × `depth_m` deep. The back layer holds water only (its floor is taken as bare). The pool's volume is the water of all three. The tank's surface for gas exchange stays length × full depth. Rock's front exchange (`bl_front`, `rock_sigma × volume`) is kept as it is; with the smaller volume it halves with the rock.
4. **Nothing joins the layers but the pool.** No diffusion between the slice's sand and the front bed. A front coral does not shade the rock behind it. Both are named as simplifications in the spec.
5. **The front bed's height** in column x is the number of sand cells in column x of the slice. It starts as the slice's sand starts (seawater in the pores, `start.sand_po4`, `start.sand_si`, no films).
6. **The front layer's water moves** in row y with the mean speed of the rock layer's open water in that row (the nearest row above that has water, if the row has none). Front sand tops and front coral patches take their boundary layer from that speed.
7. **Light is computed on the fine grid, once per layer.** The environment reads means: an environment water cell's light is the mean over its free fine cells; a slot's light is `at_surface` on that coarsened field, as before.
8. **The pool's mean light** is the volume-weighted mean over the rock layer's water, the front layer's water and the back layer (the unshadowed row profile).
9. **A filled environment cell.** An environment water cell with at least 2 of its 4 fine cells taken by coral (living or dead) is *filled*: the flow treats it as solid, and rock or sand beside it does not exchange through that face, and particles do not land through it. The pool's volume ignores corals (V1).
10. **A patch's flow** is the largest flow speed among the environment cell holding it and that cell's four neighbours (rock layer), or the row's speed (front layer).
11. **A colony's depth** is its width in its layer (fine cells × `FINE_M`), at least `body.depth_min_m`, at most its layer's depth.
12. **A frag stands** on rock (rock layer: a cell of the frag touches rock), or in the front layer on the front bed, on front rock, or in front of rock (the rock layer's cell at the same place is rock).
13. **Dead skeleton becomes rock** at the day's end (the step of the flow refresh): every environment water cell with at least 2 dead skeleton cells and no living coral cell becomes a rock cell with a surface and an inside, its pores filled from the pool. Slots are renumbered then, and only then. The skeleton's limestone leaves the books through the ledger, because rock's limestone is outside them. Single dead cells that fill no environment cell stay as bare skeleton.
14. **The upgrade from format 3** (a 3 mm tank, rock as deep as the tank): cells are merged 2 × 2 with amounts summed; then half of everything in rock and sand (pore water's solutes, particles, films) is booked as exported, as if half the rock and sand were taken out; the pool keeps its concentrations in its new volume, the difference booked as imported; the front bed arrives as new sand, imported. Inventory plus ledger closes to 1e-12.
15. **Wire protocol 3** tells the client the cell size; the client draws an environment cell as 4 × 4 art pixels. Plan C's coral pictures become protocol 4.
16. **One re-fit.** After the rule changes that touch a tank without corals (Tasks 2 to 8) the run-in gate and the dose test are run once. If they fail, the two nitrifier rates are calibrated as in `docs/handoff-run-in.md` (at most three runs), with a changelog entry.

## How the work is run

- One branch (`ccr-6bcd3942-68quap`). One task at a time, each through implementation, review and fixes before the next starts.
- Long runs: Task 9 (the re-fit check) and Task 18 Step 6 (the migration check), each once. No other task runs a tank day.
- Build and test in release: `cargo test -p reef-core --release` and `cargo test -p reef --release`.

## Global Constraints

- **Tests** (`CLAUDE.md`): the two normal suites together stay under 8 minutes on the machine in use. Normal tests are unit tests on tiny worlds, a few steps at most. No normal test runs a tank day or starts the `reef` binary for more than a few steps. Multi-day runs are `#[ignore]`d and named `long_…` or `gate…`.
- **Conservation is a hard rule** (spec 6.1). Carbon, nitrogen, phosphorus, oxygen and calcium are accounted for at every step. Every flux is a reaction with its real stoichiometry or a move from one store to another. The 1,000-step conservation test stays below 1e-12 relative drift after every task, with a colony in the world from Task 13 on.
- **Repeatable** (spec 3): the same world, seed and commands give the same bytes on 1, 3 and 4 threads after every task.
- **Chemistry and energy are laws; networks only choose within them** (spec 7). No coral network output may create or destroy matter or energy; each scales a rate the body allows.
- **No gradient-based training.** **Networks use the cheap activation** (`z / (1 + |z|)`, `net.rs`), never `tanh`.
- **Every parameter has value, unit and source**, in `crates/reef-core/params/default.toml` or in a species file `crates/reef-core/species/<name>/species.toml` (same `{ value, unit, source }` form). Every new or changed value gets an entry in `docs/params-changelog.md` written before the value is used. Display constants go under "Display" there.
- **Sources are honest.** A source is one of: a citation that was read (say so, with the date); a citation marked "recalled, to be verified"; or the word "assumption". Nobody invents a citation.
- **Coral parameters are frozen before any coral outcome is seen** (spec 13), in the commit of Task 10. Later changes are logged with their reason.
- **File format:** `save::VERSION` becomes 4 in Task 3, with `save::UPGRADES` gaining `(3, upgrade_v3_to_v4)` and the format 3 mirror types in `crates/reef-core/src/save/v3.rs`. Tasks 4 to 18 complete format 4 without raising the number: no format 4 tank is saved or published before Task 18. An unknown version is refused, never misread.
- **Slots.** Slots `0..grid.n_slots()` are the rock layer's (surfaces and sand in row-major order, then the rock insides); the front layer's slots follow in the same order. Living coral never has a slot. Slots are renumbered only when dead skeleton becomes rock (Task 17).
- **Coordinates.** `Grid` coordinates are environment cells. Coral cells, tips, stalks, light fields and commands that place or touch corals use fine cells (two per environment cell along each axis) and say so in their doc comments.
- **Wire protocol** becomes 3 in Task 4 and stays 3 through this plan. Corals are not on the wire until Plan C.
- **Speed:** every task that adds per-cell work states its cost. No optimisation beyond what the master plan's budget section names. `coral.max_patches` = 20,000.
- **The two pinned step tests** (`world.rs`: `the_step_is_unchanged_by_the_review_fixes`, `the_daytime_step_is_unchanged`) are re-pinned deliberately, with a comment saying why, at the end of Tasks 2, 5, 6, 7 and 8 (and Task 9 if it changes a parameter). Tasks 3, 4 and 10 to 18 must leave the constants unchanged: a tank without corals steps exactly as before.
- **Not weather.** The lamp's programme changes only by the lunar cycle (Task 8).

## Review Focus

1. **A colony grows into something** (rock, sand, the glass, the water surface, another colony): the tip turns or stops; no fine cell is claimed twice, none inside a rock or sand cell, and the books still close. → Task 14.
2. **A colony dies or is removed while it shades and blocks:** soft cells become water at once, light and flow are rebuilt, all tissue and reserve are back in the water to 1e-12. → Tasks 13, 16, 18.
3. **Corals and microbes drain the same open water in one step:** nothing goes below zero; corals take at most `coral.uptake_share` of any field per coral step. → Task 13.
4. **A format 3 tank that is unusual:** a dead tank, an odd length, a changed lamp schedule, a tank saved in daylight between two light steps. The upgrade loads it and inventory plus ledger closes to 1e-12. → Tasks 3, 5, 6, 8.
5. **The clock moving back** after a fast forward: the lamp follows the tank's date without a panic or a negative phase. → Task 8.
6. **Slots renumbered when skeleton becomes rock:** every per-slot vector of every strain, the pore fields and every cached or saved slot index move together; a save and reload across the change continues exactly; repeatable on any thread count. → Task 17.
7. **Two layers, one pool:** nothing is counted twice or left out where the front layer joins (pool volume, inventory, light, landing of particles). → Tasks 5, 6.

## File Structure

```
crates/reef-core/src/config.rs          CELL_M, FINE, FINE_M, HEIGHT_FINE, layer shares, Layer
crates/reef-core/src/layout.rs          layout at 3 mm, merged 2 x 2; the front bed
crates/reef-core/src/fields.rs          Volumes per layer; the pool over three layers
crates/reef-core/src/world.rs           front grid, slot bases, cache per layer, step, from_v3
crates/reef-core/src/save/mod.rs, v3.rs VERSION 4, upgrade from 3
crates/reef-core/src/light.rs           fine light per layer, caves, at_face, moon, Moonlight
crates/reef-core/src/flow.rs            filled cells, refresh; front row speed
crates/reef-core/src/coral/mod.rs       Corals, Colony, Occupancy, Fine view; step order
crates/reef-core/src/coral/{species,body,skeleton,brain,soft,reef_rock}.rs
crates/reef-core/species/{pocillopora_damicornis,pulsing_xenia}/species.toml
crates/reef-core/src/{reactions,inventory,transport,dynamics,equipment,measure,strain,params}.rs
crates/reef/src/serve/{wire,frame}.rs, crates/reef/client/js/*.js    protocol 3, cell size
crates/reef/src/{main,migrate}.rs       lengths in 6 mm cells, notes, `reef info`
docs/params-changelog.md, docs/gates-stage2.md
```

---

### Task 1: The design round written down (no code)

**Files:**
- Modify: `docs/superpowers/specs/2026-12-02-reef-rs-design.md` (sections 5, 6.2, 6.3, 6.5, 10, 12), `docs/params-changelog.md`, `docs/superpowers/plans/2026-12-04-stage2-corals.md` (a note under its title; Appendix A corrected)

- [ ] **Step 1:** Record every row of "The design round's answers" in the spec, dated 2026-12-05, as "decided by the owner": section 5 (two grids; three layers 30/50/20; the front layer's contents; cell kinds unchanged, corals on the fine grid; the colony's depth), 6.2 (light on the fine grid; caves; coral faces; pigments absorb), 6.3 (flow on the environment grid; filled cells; the front layer's water; flow recomputed at most daily), 6.5 (body, brain, physiology; dead skeleton becomes rock), 10 (drawing order), 12 (stage 2: the decisions; H2; the moon's mean epoch). Record each of "Author's calls that follow from the answers" in the fitting section as "(author's call)". Replace the open item "Cell size: two grids (the owner's leaning …)" in section 12 by the decision.
- [ ] **Step 2:** Take the literature check's result (`design-round-sources.md`, handed over with this task) into the master plan's Appendix A: every value, unit and citation that was read gets "read 2026-12-05" and the corrected value; every paper that could not be opened keeps its value as "assumption (recalled from …)". `calc_n` is 1.0. The moon's epoch is the mean new moon in Unix seconds as the check gives it. Redo the scale check under `Stony` if `calc_k` changed.
- [ ] **Step 3:** Add under the master plan's title: "Tasks 2 to 10 are replaced by `2026-12-05-stage2-plan-a.md` after the design round. Plans B and C below are outlines against the old answers and are rewritten when they are built: (h) is H2 (no stocking age), the wire protocol for corals is 4."
- [ ] **Step 4:** One entry in `docs/params-changelog.md`: "stage 2 design round, decisions (2026-12-05)", listing the answers and that no value is used yet.
- [ ] **Step 5:** Commit: `Spec: stage 2 design round decided`.

### Task 2: The environment on cells of 6 mm

**Expected cost per step:** about a quarter of the slots: the stage 1 report measured 7.8 ms against 34.7 ms per step.

**Files:**
- Modify: `crates/reef-core/src/config.rs`, `layout.rs`, `flow.rs`, `strain.rs`, `dynamics.rs`, `transport.rs`, `light.rs`, `world.rs`, `params.rs`, `params/default.toml`, `testutil.rs`, `crates/reef-core/tests/*.rs`, `crates/reef/src/main.rs`, any test in `crates/reef` that names a tank length, `docs/params-changelog.md`

**Interfaces:**
- Consumes: `experiments/stage1/plan5/cell6mm.patch` (read it; it is the tested starting point, written on an older commit; do not apply it blindly).
- Produces, `config.rs`: `CELL_M: f64 = 0.006`; `FINE: usize = 2`; `FINE_M: f64 = 0.003`; `HEIGHT_CELLS: usize = 90`; `HEIGHT_FINE: usize = 180`; length limits 75 to 417; `WorldConfig::reference` is 216 long. Doc comments say which cell each counts.
- Produces, `layout.rs`: `generate_fine(cfg) -> Vec<CellKind>` (the 3 mm layout, exactly the old `generate_layout` for a tank of `length_cells × FINE` fine cells) and `merge_fine(fine: &[CellKind], fine_w: usize) -> Vec<CellKind>` (the patch's rule: sand by mean thickness with ties alternating every 8 columns; a cell above the sand is rock when it holds fine rock and more than half its fine cells are solid, with exactly half when column + row is even; rock cut loose is turned to water). `generate_layout` = merge of fine. `merge_fine` is `pub(crate)`: Task 3 merges a saved tank with it.
- Produces: every length that was given in 3 mm cells keeps its physical size: `light.scatter_reach` 5 cells; the grazers' reach in `dynamics.rs`; `live_rock.depth` stays 9 mm (1.5 cells: the second cell at half density, as the patch does); the wavemaker's `REACH_CELLS` 1; the overflow in row 1. For the three things the experiment left unadjusted, decide and log each: the sand's flushed layer (one cell: now 6 mm), the lit top sand cell (twice the volume), a mutant's starting carbon (keep the amount, not the density). Each changed parameter or constant gets its changelog entry first.

- [ ] **Step 1: Write the failing tests.**
  - `config.rs`: `reference_volume` (still 454.896 L), `limits` (74 refused, 75 and 417 accepted, 418 refused).
  - `layout.rs`: `a_merged_cell_follows_the_majority` (hand-made 4 × 4 fine grid), `merged_sand_keeps_its_mean_thickness`, `the_same_seed_gives_the_same_rock_at_both_sizes` (the merged layout of a seed equals `merge_fine(generate_fine)`, and the rock share of fine and merged layouts differ by less than 3 percentage points), `no_rock_floats_after_merging`.
  - `strain.rs`: `live_rock_starts_with_the_same_amounts_per_rock_face` (films reach 9 mm: the second cell holds half).
  - Existing tests that count cells, slots or rows are corrected to the new sizes, each with its physical size in a comment.
- [ ] **Step 2:** Run `cargo test -p reef-core --release`. Expect compile errors and failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run both suites. Re-pin the two pinned step tests ("re-pinned in stage 2 Task 2: the environment is on 6 mm cells"). Report the suites' wall time.
- [ ] **Step 5:** Commit: `Core: the environment on cells of 6 mm`.

### Task 3: File format 4 and the upgrade from a 3 mm tank

**Expected cost per step:** none.

**Files:**
- Create: `crates/reef-core/src/save/v3.rs`
- Modify: `crates/reef-core/src/save/mod.rs`, `world.rs` (`from_v3`, `to_v3` under test), `grid.rs`, `equipment.rs` (places in cells), `crates/reef/src/migrate.rs`, `crates/reef/tests/migrate.rs`

**Interfaces:**
- Consumes: `layout::merge_fine`.
- Produces: `save::VERSION = 4`; `save::UPGRADES = &[(2, upgrade_v2_to_v3), (3, upgrade_v3_to_v4)]`. `upgrade_v2_to_v3` now writes format 3 bytes through `v3::World`. `save/v3.rs` holds `World` and whatever it contains that differs, as format 3 stored them, with `v3::World::check`.
- Produces: `World::from_v3(old: v3::World) -> Result<World, String>`:
  1. The grid's kinds are merged with `merge_fine`. A tank of odd length gets its last fine column doubled first (the tank grows by 3 mm; said in the notes).
  2. Every fine cell's matter goes to its environment cell: surface and sand slots into the surface or sand slot, insides into the inside (into the sand slot if the cell is now sand). Where the environment cell is water, into the nearest rock or sand cell (smallest squared distance, ties to the lower slot). This holds for every pore field and every strain's `pore_c`. Amounts are summed, nothing is scaled.
  3. The pool's amounts, the registry, the ledger, the events, the clock, the parameters and the equipment's settings are kept. Places stored in cells (pumps, anything else in `Equipment`) are halved. Saved slot indices (`best_slot`) follow their cell.
  4. The flow is computed anew. The light and its profile are computed from the lamp at the last light step, as `from_v2` does.
  5. `cfg.length_cells` is the new length in environment cells.
- Produces: `upgrade_notes(old: &v3::World, new: &World) -> Vec<String>` used by `reef migrate`: "file format 3 upgraded to 4: cells of 3 mm merged into cells of 6 mm", the rock and sand cell counts before and after, and the odd-length note where it applies.
- A format 3 tank's pool volume changes a little with the merged rock; amounts are kept, so concentrations shift by that ratio. The notes state the ratio.

- [ ] **Step 1: Write the failing tests.**
  - `save/mod.rs`: `a_format_3_world_is_upgraded` (a small format 3 world built in the test with the mirror types on a hand-made fine grid: loads; every element of the inventory equal to 1e-12; the registry's strain count equal); `merged_matter_lands_in_its_own_cell_or_the_nearest_rock` (a marked amount in one fine cell is found whole in the expected slot, for a cell that stays rock and one that becomes water); `an_upgraded_dead_tank_loads`; `an_odd_length_gains_a_column`; `format_2_still_upgrades_through_3`; `format_5_is_refused`; `a_saved_best_slot_follows_its_cell`.
  - `crates/reef/tests/migrate.rs`: `migrating_a_format_3_tank_says_so`.
- [ ] **Step 2:** Run `cargo test -p reef-core --release save` and `cargo test -p reef --release migrate`. Expect failures.
- [ ] **Step 3:** Implement. Building format 3 test worlds needs the 3 mm constants: keep them private to `save/v3.rs`.
- [ ] **Step 4:** Run both suites. The pinned step tests must be unchanged.
- [ ] **Step 5:** Commit: `World file format 4: a 3 mm tank is merged onto cells of 6 mm`.

### Task 4: Server and view on cells of 6 mm (wire protocol 3)

**Files:**
- Modify: `crates/reef/src/serve/wire.rs`, `frame.rs`, any of `serve/*.rs` that assumes 180 rows or 3 mm; `crates/reef/client/js/protocol.js`, `fit.js`, `lens.js`, `scene.js`, `view.js` and whichever others assume 2 art pixels per cell or 180 rows; `crates/reef/client-tests/*.mjs`; `crates/reef/tests/serve.rs`; `docs/params-changelog.md` ("Display")

**Interfaces:**
- Produces: `PROTOCOL = 3`. `hello` gains `cell_mm` (6) and its `height` is 90. A protocol 2 client is refused with the existing version message.
- Produces: the client draws an environment cell as `cell_mm / 1.5` art pixels (4 × 4), so the tank on screen is as large as before; the lens covers the same physical window (12 cells of 6 mm); every "180" and every "2 art pixels" becomes a value derived from `hello`.
- Not in this task: corals on the wire or in the view (Plan C).

- [ ] **Step 1:** Write the failing tests: `wire.rs` `hello_names_the_cell_size`; client tests `fit` (a 216 × 90 tank fills what a 432 × 180 tank filled), `lens` (the window's physical size is unchanged), `protocol` (a version 2 hello is refused); the existing serve tests corrected.
- [ ] **Step 2:** Run `cargo test -p reef --release` and the client tests as `crates/reef/tests/client.rs` or the repo's notes say they are run. Expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run both suites and the client unit tests. The pinned step tests must be unchanged.
- [ ] **Step 5:** Commit: `Server and view: cells of 6 mm, wire protocol 3`.

### Task 5: Three real layers

**Expected cost per step:** none (the same cells; other volumes).

**Files:**
- Modify: `crates/reef-core/src/config.rs`, `fields.rs`, `pool.rs`, `world.rs` (`create`, `build_cache`, `pool_light`, `from_v3`), `equipment.rs` (`sized_for`, if it sizes by volume), `save/mod.rs`, `inventory.rs` or the ledger as needed, `crates/reef/src/main.rs` (`info`), `crates/reef/src/migrate.rs`, `docs/params-changelog.md`

**Interfaces:**
- Produces, `config.rs`: `FRONT_SHARE = 0.30`, `ROCK_SHARE = 0.50`, `BACK_SHARE = 0.20`; `enum Layer { Rock = 0, Front = 1 }` (`Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug`); `WorldConfig::layer_depth_m(&self, layer: Layer) -> f64`; `WorldConfig::cell_m3_of(layer)`, `face_m2_of(layer)`. `cell_m3()` and `face_m2()` are removed or made to mean the rock layer, whichever leaves fewer silent uses of the full depth; every use is checked.
- Produces, `fields.rs`: `Volumes` built from layer depths. The pool: `pool_m3 = CELL_M² × depth_m × (ROCK_SHARE × water cells of the slice + FRONT_SHARE × all cells + BACK_SHARE × all cells) × volume_factor` (the front layer is all water until Task 6). Rock and sand cells hold pore water for a depth of `ROCK_SHARE × depth_m`.
- Produces: `World::pool_light` is the volume-weighted mean over the slice's water cells, the front layer (the row profile) and the back layer (the row profile).
- Produces: `World::from_v3` gains the step "half the rock and sand is taken out": after the merge, every pore field amount and every strain's `pore_c` is multiplied by `ROCK_SHARE`, the rest booked through the ledger as exported; the pool's amounts are scaled to keep each concentration in the new volume, the difference booked as imported. `upgrade_notes` gains "the tank's depth is now divided: rock and sand hold half of what they held; the water gained N litres".
- The gas exchange surface, the lamp and the tank's gross litres do not change.

- [ ] **Step 1: Write the failing tests.**
  - `config.rs`: `the_layers_fill_the_depth` (shares sum to 1; depths sum to `depth_m`).
  - `fields.rs`: `the_pool_holds_the_water_of_three_layers` (a hand-made grid: the formula above to 1e-12); `rock_pores_are_as_deep_as_the_rock_layer`; `gross_litres_are_unchanged`.
  - `world.rs`: `a_new_world_is_seawater_in_every_layer` (concentrations of pool and pores equal at creation, as today); `the_open_waters_mean_light_weighs_the_layers`.
  - `save/mod.rs`: `the_upgrade_takes_out_half_the_rock_through_the_ledger` (inventory after + exported − imported = inventory before, per element to 1e-12; pool concentrations bit-close to before to 1e-12 relative; each strain's rock biomass halved).
  - `crates/reef/tests/migrate.rs`: the notes contain "the tank's depth is now divided".
- [ ] **Step 2:** Run `cargo test -p reef-core --release`. Expect failures.
- [ ] **Step 3:** Implement. Changelog entry first: "rule change (owner's decision A2): three real layers, 30/50/20", with what it does: the reference tank holds half the rock and sand it held and about a quarter more water; fitted run-in values rest on the old rock volume and are checked in Task 9.
- [ ] **Step 4:** Run both suites. Re-pin the two pinned step tests ("re-pinned in stage 2 Task 5: three real layers").
- [ ] **Step 5:** Commit: `Core: the tank's depth divided into front water, rock and back water`.

### Task 6: The front layer and its sand bed

**Expected cost per step:** the front bed adds sand slots: for the reference tank about one slot per sand cell of the slice (the report counted 4,902 rock and sand cells; sand is the smaller part). State the measured slot count before and after in the commit message.

**Files:**
- Modify: `crates/reef-core/src/layout.rs`, `world.rs` (struct, `create`, cache, step, checks, inventory, `from_v3`), `fields.rs`, `transport.rs`, `dynamics.rs`, `strain.rs`, `flow.rs`, `light.rs`, `metabolism.rs` only if it reads a cell's place, `measure.rs`, `save/mod.rs`, `save/v3.rs`, `crates/reef/src/serve/*.rs` where a slot is turned into a cell, `crates/reef/src/main.rs` (`info`), `docs/params-changelog.md`

**Interfaces:**
- Produces: `World::front: Grid` (saved after `grid`): `cfg.length_cells × HEIGHT_CELLS`, sand in the bottom `s(x)` rows of column x where `s(x)` is the number of sand cells in column x of `grid`, water above. `layout::front_bed(grid: &Grid) -> Grid`.
- Produces: one numbering of slots over both layers: `World::slot_base(layer) -> usize` (0 for the rock layer, `grid.n_slots()` for the front), `World::n_slots() -> usize` (both), `World::place_of(slot) -> (Layer, usize)` (the layer and the slot within its grid), `World::layer_grid(layer) -> &Grid`. Pore fields and every strain's `pore_c` have `n_slots()` entries.
- Produces: `Volumes` holds what differs by layer (`cell_m3`, `face_m2` per layer; `pore_water_m3`, `crowd_m3` per slot of both). The pool's volume counts the front layer's water cells only.
- Produces: every list of the cache that is built from a grid (`pairs`, `diffusion`, `contacts`, `landing`, `mix`, `surface`, `creep_inside`) is built for each layer with that layer's depth and concatenated with the slot base. No pair joins the layers.
- Produces, `flow.rs`: `row_speed(grid: &Grid, flow: &Flow) -> Vec<f64>`: per row the mean speed of the slice's water cells; a row without water takes the value of the nearest row above with water (0 if none). Front sand tops use it for their boundary layer and for the landing of particles, where the slice uses the speed of the water cell beside it.
- Produces: light for the front layer. `World::light_front: LightField` and its use for the front slots, computed where `light` is computed, with the same lamp and water: the beam stops at the front bed. The pool's mean light takes the front layer's water cells from it. (Task 7 moves both fields to the fine grid.)
- Produces: the front bed starts as the slice's sand starts. In `World::create` it is part of the tank. In `from_v3` it is booked as imported, after the layers' step; the pool then keeps its concentrations in the volume the bed leaves it.
- Produces: `check_shape` and `check_finite` cover the front grid and its slots; inventory covers them by construction.
- The server keeps working: where it turns a slot into a cell for a picture or the inspector, front slots are left out of the pictures of the slice (Plan C draws the front layer). `reef info` reports the front bed's cells.

- [ ] **Step 1: Write the failing tests.**
  - `layout.rs`: `the_front_bed_is_as_high_as_the_slices_sand`.
  - `world.rs`: `front_slots_follow_the_rock_layers`; `a_front_sand_cell_takes_oxygen_from_the_pool` (pores at zero oxygen: after one step the top front cell holds some, the pool less by the same amount); `no_pair_joins_the_layers`; `films_can_settle_on_the_front_bed` (a strain's drifting cells attach to a front top cell); `the_front_bed_is_lit_from_above` (its top cells' light equals the row's unshadowed light to f32, cells below are dark); `the_pool_counts_the_front_water_only_above_the_bed`; `matter_is_conserved_with_a_front_bed` (1,000 steps, drift below 1e-12); `thread_count_does_not_change_the_world` still holds.
  - `flow.rs`: `a_row_without_water_takes_the_speed_above`.
  - `save/mod.rs`: `the_upgrade_brings_the_front_bed_through_the_ledger`.
- [ ] **Step 2:** Run `cargo test -p reef-core --release`. Expect failures.
- [ ] **Step 3:** Implement. Changelog entry first: "rule change (owner's decision): the front layer holds a simulated sand bed".
- [ ] **Step 4:** Run both suites. Re-pin the two pinned step tests ("re-pinned in stage 2 Task 6: the front layer's sand bed").
- [ ] **Step 5:** Commit: `Core: a front layer with its own sand bed`.

### Task 7: Light on the fine grid, and into caves

**Expected cost per step:** the light of two layers on 3 mm cells every light step: twice what stage 1's 3 mm tank paid for light (stage 1: `compute_light` over 77,760 cells every 6 steps). State the measured milliseconds for the reference tank in the commit message (one timing run of `compute_light`, not a tank run).

**Files:**
- Modify: `crates/reef-core/src/light.rs`, `world.rs` (create, cache, `derive_light`, `pool_light`, the step's light section, `from_v3`), `save/v3.rs`, `crates/reef/src/serve/frame.rs` and `inspect.rs` where the light picture is built, `docs/params-changelog.md`

**Interfaces:**
- Produces, `light.rs`: `trait Opaque { fn w(&self) -> usize; fn h(&self) -> usize; fn solid(&self, x: usize, y: usize) -> bool; }` on the fine grid, and `struct FineOf<'a>(pub &'a Grid)` implementing it (a fine cell is solid when its environment cell is rock or sand). `compute_light` takes `&impl Opaque`, steps `FINE_M` per row, and returns a `LightField` of `w × h` fine cells. `row_profile` has `HEIGHT_FINE` rows. `light.scatter_reach` is given in fine cells again (10).
- Produces: B2. A third pass: every fine water cell takes, per band, the larger of its value and `scatter ×` the unshadowed light of its row.
- Produces: `LightField::coarsen(&self, opaque: &impl Opaque) -> Vec<[f32; N_BANDS]>`: per environment cell the mean over its fine cells that are not solid (zeros if all are). `LightField::at_surface` works on the coarsened field and the profile's mean of two fine rows, with the rule it had.
- Produces: `World::light` and `World::light_front` are fine fields; the cache holds both coarsened fields; `pool_light` is the volume-weighted mean over fine water cells of both layers and the back layer's profile.
- Produces: the server's light picture stays one value per environment cell (the coarsened rock layer field).

- [ ] **Step 1: Write the failing tests.**
  - `light.rs`: `water_in_a_cave_gets_the_front_share` (a pocket closed by rock: every band equals `scatter × profile[y]` to f32); `lit_water_is_unchanged` (an open column equals `row_profile`); `a_solid_fine_cell_casts_a_shadow` (an `Opaque` with one extra solid fine cell: the cell below holds `scatter × profile`); `coarsening_averages_the_free_fine_cells`; `a_fine_column_matches_two_coarse_rows` (the attenuation over two fine rows equals one 6 mm row to 1e-5 relative).
  - `world.rs`: `sand_under_an_overhang_gets_scatter_squared_of_the_row` (the rule's consequence, to f32).
- [ ] **Step 2:** Run `cargo test -p reef-core --release light world`. Expect failures.
- [ ] **Step 3:** Implement. Changelog entry first: "rule change, no new parameter: light is computed on 3 mm cells; water in caves and under overhangs gets the front share of its row's light", with what it does to sand under overhangs.
- [ ] **Step 4:** Run both suites. Re-pin the two pinned step tests ("re-pinned in stage 2 Task 7: fine light; shadowed water is lit from the front").
- [ ] **Step 5:** Commit: `Core: light on the fine grid; light reaches caves from the front`.

### Task 8: The lunar cycle of the moonlight

Master plan Task 9, in full, with these changes:

- The two constants are `SYNODIC_DAYS` = 29.530588861 and `NEW_MOON_UNIX_S` = 947_168_374 (Meeus' mean new moon, as in the master plan's Appendix A). The test `published_moons_agree` is replaced by `the_mean_cycle_returns_to_new_moon_after_whole_lunations` (`moon_lit` is 0 to 1e-9 at the epoch plus 1, 100 and 330 lunations, and 1 at half a lunation more). A check against a published table could not be made (no table could be opened on 2026-12-05) and stays open for the owner.
- The upgrade steps live in `World::from_v3` as Tasks 3 to 6 left it.
- The pinned step tests are re-pinned at the end ("re-pinned in stage 2 Task 8: the evening's moonlight follows the moon").
- Commit: `Core: the moonlight follows the lunar cycle`.

### Task 9: The run-in on the new tank, checked once (long runs, on demand)

**Files:**
- Modify: `crates/reef-core/tests/gates.rs` (only if a tank length or a limit named there must follow the new sizes), `docs/gates-stage2.md` (create), `docs/params-changelog.md` and `crates/reef-core/params/default.toml` (only if a calibration is needed)

- [ ] **Step 1:** Run the run-in gate with its dose test once: `cargo test -p reef-core --release --test gates -- --ignored gate_run_in --nocapture` (read `docs/gates-stage1.md` for the exact name and form). Record in `docs/gates-stage2.md`, section "The run-in on the stage 2 tank (6 mm, three layers, front bed, light in caves, lunar moonlight)": command, the days, the dose test's numbers, limit, verdict, date, machine, wall time, beside stage 1's numbers.
- [ ] **Step 2:** If it passes: stop here. If it fails: calibrate `microbe.kin.amm_ox.vmax` and `microbe.kin.nit_ox.vmax` against the dose test, at most three runs, as `docs/handoff-run-in.md` describes. Changelog entry with the reason and every run's numbers. Re-pin the two pinned step tests if a value changed. If three runs do not pass: record the gap as a known deviation and stop tuning.
- [ ] **Step 3:** Time the step once: the mean of 600 steps of a fresh reference tank on 2 threads (an existing ignored test or probe if there is one; otherwise a small `#[ignore]`d `long_step_time_of_the_reference_tank` in `world.rs`). Record it in the same section beside stage 1's 34.7 ms (3 mm) and 7.8 ms (6 mm experiment).
- [ ] **Step 4:** Run both normal suites; report their wall time.
- [ ] **Step 5:** Commit: `Gates: the run-in on the stage 2 tank, checked once`.

### Task 10: Coral cells on the fine grid, species definitions, the colony record

Master plan Task 2, with these changes:

- **No new `CellKind`.** `Grid` is untouched. Coral cells live in `coral::Occupancy`, one per layer.
- Produces, `coral/mod.rs`:
  - `pub const FREE: u8 = 0; pub const CORAL: u8 = 3; pub const SOFT: u8 = 4; pub const DEAD: u8 = 5;`
  - `struct Occupancy { w: usize, h: usize, kind: Vec<u8> }` on fine cells (`w = length_cells × FINE`, `h = HEIGHT_FINE`); `Occupancy::new(w, h)`; `get(x, y) -> u8`; `set(&mut self, grid: &Grid, x, y, kind: u8)` panics with "coral stands in water only" if the environment cell is rock or sand;
  - `struct Fine<'a> { pub grid: &'a Grid, pub occ: &'a Occupancy }` with `is_water(x, y)` (environment cell water and the fine cell free), `is_rock(x, y)`, `is_sand(x, y)`, `in_bounds(x: i64, y: i64)`; it implements `light::Opaque` (solid = not water);
  - `Occupancy::filled(&self, ex: usize, ey: usize) -> bool`: at least 2 of the environment cell's 4 fine cells are not `FREE`;
  - `struct Corals { species: Vec<SpeciesDef>, colonies: Vec<Colony>, next_id: u32, flow_stale: bool, occ: [Occupancy; 2] }` (index = `Layer as usize`);
  - `Colony` as in the master plan plus `layer: Layer`; `CoralCell`, `Tip`, `Stalk` in fine cells;
  - `Corals::new(cfg: &WorldConfig) -> Corals`; `Corals::elements`; `Corals::check(&self, grids: [&Grid; 2]) -> Result<(), String>`: every colony cell is `CORAL`, `SOFT` or (in a dead colony) `DEAD` in its layer's occupancy as its body plan says; every taken fine cell belongs to exactly one colony; none lies in a rock or sand cell; indices exist; every amount is finite and not negative.
- `save::VERSION` is already 4: this task adds `World::corals` (the last saved field) and `Corals::new` in `from_v3`; `Params::coral`. The pinned step tests keep their constants (no `to_v3` hashing is needed).
- Species files: every value, unit and source of the master plan's Appendix A **as corrected by Task 1**. The changelog entry "stage 2: coral parameters frozen" lists every value with its source class before any is used. There is no `stock_after_days` (answer H2).
- Tests: the master plan's Step 1 lists for `coral/species.rs`, `coral/mod.rs`, `world.rs` (`a_new_world_has_both_species_and_no_colony`) and `save/mod.rs` (`an_upgraded_tank_has_no_colony_and_two_species`), and in place of the `grid.rs` list: `a_coral_cell_changes_no_slot`, `coral_in_rock_is_refused` (`#[should_panic(expected = "coral stands in water only")]`), `two_fine_cells_fill_an_environment_cell`, `check_names_a_coral_cell_inside_rock`.
- Commit: `Core: coral cells on the fine grid, species definitions and colonies`.

### Task 11: Light on coral faces and through the tissue's pigments

Master plan Task 3 without its cave pass (done in Task 7), with these changes:

- `World::light` is computed with `Fine { grid, occ: &corals.occ[0] }` as the `Opaque`, `light_front` with the front grid and `occ[1]`: coral cells stop the beam on the fine grid.
- `LightField::at_face(&self, fine: &Fine, profile, x, y, p)` takes fine coordinates.
- `coarsen` already skips taken fine cells (they are solid).
- The cache's `face_light` is per colony and cell, from the colony's layer's field.
- Tests: `a_coral_cell_casts_a_shadow`, `a_coral_face_is_lit_like_a_rock_face`, `an_inner_coral_cell_is_dark`, `a_front_coral_is_lit_by_the_front_field`, `the_screen_conserves_photons`, `emission_shares_sum_to_one_or_zero`, `the_open_waters_mean_light_ignores_coral_cells`. Occupancy is set by hand in these tests (no frag exists yet).
- The pinned step tests keep their constants.
- Commit: `Core: coral faces lit; host pigments absorb`.

### Task 12: Flow and exchange follow the shapes

Master plan Task 4, with these changes:

- The flow is solved on the environment grid. `compute_flow` takes the open cells as a mask: an environment cell is open when it is water and not `filled` in the rock layer's occupancy. The front layer has no flow field.
- `surface_contacts`, `landing_sites` and every other cache list that asks "is the neighbour water" ask the same mask, per layer, so rock or sand beside a filled cell exchanges less.
- `World::shape_changed(&mut self, layer: Layer, cells: &[(usize, usize)])` (fine cells): sets the flow speed to 0 in rock layer cells that became filled, sets `corals.flow_stale`, drops the cache.
- Step 1's measurement is of `compute_flow` for the reference tank at 6 mm.
- Tests as the master plan's, with `rock_behind_coral_exchanges_less` using a filled cell, plus `one_fine_cell_does_not_block_the_flow` and `a_front_coral_never_makes_the_flow_stale_field_change` (the flow's bytes are equal after a refresh caused by a front layer change).
- Commit: `Core: flow recomputed at the day's end after a shape changed`.

### Task 13: The coral's books and body

Master plan Task 5, with these changes:

- A patch is a coral fine cell with a water neighbour (`Fine::is_water`, 4 neighbours). Its tissue area is `FINE_M × colony.depth_m × body.area_factor`.
- `Colony::set_depth(&mut self, cfg: &WorldConfig, sp: &SpeciesDef)`: width in fine cells × `FINE_M`, at least `body.depth_min_m`, at most `cfg.layer_depth_m(self.layer)`.
- `Corals::add_frag(…, layer: Layer, x, y, …)` in fine cells. A stony frag is a disc of `stony.branch_radius_cells` (fine cells); a soft frag one stalk.
- `PatchEnv::flow_m_s`: rock layer: the largest flow speed among the environment cell holding the patch and its four neighbours; front layer: `row_speed` of its row.
- `testutil::coral_world(seed)`: the small world with a naive frag of each species on rock in the rock layer, and a xenia frag on the front bed.
- Step 6's measurement stands.
- Commit: `Core: the coral's body: light, symbionts, feeding, upkeep, with closed books`.

### Task 14: Calcification and the growing skeleton

Master plan Task 6, with these changes:

- `cell_mol(depth_m, st)` uses `FINE_M²`.
- Tips move on the fine grid of their colony's layer. A disc may not touch rock, sand, the tank's edge, row 0 or a fine cell within 1 cell of another colony, each asked of the colony's own layer.
- `grow` takes `&mut Occupancy` and the layer's `&Grid` in place of `&mut Grid`, and reports the cells through `World::shape_changed(layer, …)`.
- One more test: `a_front_colony_grows_in_the_front_layer_only`.
- Commit: `Core: calcification by saturation state; Pocillopora's branches grow and fork on the grid`.

### Task 15: The colony's brain

Master plan Task 7, with these changes:

- `Corals::disturb(&mut self, pool, layer: Layer, x, y, radius_cells, p)` in fine cells.
- `World::patch_view(&self, colony_id: u32, x: usize, y: usize)` in fine cells of the colony's layer.
- Commit: `Core: one network per colony, run by every patch on what it senses`.

### Task 16: Pulsing xenia

Master plan Task 8, with these changes:

- `cells_afforded` uses `FINE_M²`; stalk sizes are fine cells.
- A free foot is `stalk_width_cells` fine water cells in a row, none within 1 cell of another colony, each directly above rock (rock layer), or each directly above front sand or front rock, or each with rock behind it in the rock layer (front layer).
- `reshape` takes `&mut Occupancy` and the layer's grids as `grow` does.
- One more test: `a_front_xenia_spreads_along_the_bed`.
- Commit: `Core: pulsing xenia: stalks that grow, spread and shrink; pulsing that stirs the water`.

### Task 17: Dead skeleton becomes rock

**Expected cost per step:** none while nothing dies. On a day's end after a death: one renumbering of the slots (every strain's per-slot vector copied once) and the cache rebuild.

**Files:**
- Create: `crates/reef-core/src/coral/reef_rock.rs`
- Modify: `coral/mod.rs` (death marks cells `DEAD`), `coral/body.rs` (rule 11), `grid.rs` (a cell turned to rock), `world.rs` (step, the renumbering), `strain.rs`, `fields.rs`, `dynamics.rs` (`Event::SkeletonBecameRock`), `measure.rs`, `docs/params-changelog.md`

**Interfaces:**
- Consumes: `Occupancy`, `World::shape_changed`, `FLOW_AT`, the ledger.
- Produces: on death a stony colony's cells become `DEAD` in the occupancy and stay the colony's; `alive` is false. (Soft cells become water at once, as before.)
- Produces, `grid.rs`: `Grid::with_rock_at(&self, cells: &[(usize, usize)]) -> (Grid, Vec<Option<u32>>)`: the grid with those water cells turned to rock, and for every new slot the old slot it continues (`None` for a new one). Panics with "only water turns to rock" otherwise.
- Produces, `coral/reef_rock.rs`: `ready(corals: &Corals, layer: Layer) -> Vec<(usize, usize)>`: the environment cells (row-major) holding at least 2 `DEAD` fine cells and no `CORAL` or `SOFT` cell.
- Produces: `World::skeleton_to_rock(&mut self)`, called in the step when `step % 8640 == FLOW_AT`, before the flow refresh, and only if a dead colony exists. For each layer with ready cells:
  1. The layer's grid is replaced by `with_rock_at`; every per-slot vector (each pore field, each strain's `pore_c`, anything else saved per slot) and every saved slot index (`best_slot`) is renumbered by the map, over both layers (the front's slots shift when the rock layer gains slots).
  2. The new surface and inside take their pore water from the pool at the pool's concentrations (amounts moved, not created). No films, no particles, no `rock_po4` or `rock_si`.
  3. The `DEAD` fine cells of those environment cells leave their colonies and the occupancy; any free fine cell of the environment cell is rock now by its cell. The skeleton they held (`skeleton_mol × cells leaving / cells of the colony`) is booked as exported. A dead colony without cells is removed.
  4. `corals.flow_stale` is set, the cache dropped, `Event::SkeletonBecameRock { step, layer, cells }` recorded.
- The pool's volume shrinks by the new rock cells (they are no longer water); the pool's amounts stay except what filled the pores.

- [ ] **Step 1: Write the failing tests.**
  - `grid.rs`: `a_cell_turned_to_rock_shifts_the_slots_after_it` (the map names every old slot once, in order); `only_water_turns_to_rock`.
  - `coral/reef_rock.rs`: `two_dead_cells_make_a_cell_ready_and_one_does_not`; `a_cell_shared_with_living_coral_waits`.
  - `world.rs`: `dead_skeleton_becomes_rock_at_the_days_end` (a colony killed by hand: after the step `FLOW_AT` its environment cells are rock with a surface and an inside; lone dead cells remain `DEAD`); `the_new_rock_holds_pool_water_and_the_books_close` (inventory + exported − imported constant to 1e-12; the exported calcium equals the skeleton that left); `every_strain_keeps_its_biomass_where_it_was` (per strain, the biomass at each cell before equals after, by cell not by slot); `films_settle_on_the_new_rock` (after the change a strain's drifting cells can attach to the new surface); `a_reload_across_the_change_continues_exactly`; `the_change_is_the_same_on_any_thread_count`; `front_rock_shifts_only_front_slots`; `a_tank_without_dead_coral_never_renumbers`.
- [ ] **Step 2:** Run `cargo test -p reef-core --release`. Expect failures.
- [ ] **Step 3:** Implement. Changelog entry first: "rule (owner's decision): a dead colony's skeleton becomes rock", with the threshold (2 of 4 fine cells, author's call).
- [ ] **Step 4:** Run both suites. The pinned step tests must be unchanged.
- [ ] **Step 5:** Commit: `Core: a dead colony's skeleton becomes rock that films settle on`.

### Task 18: Stocking by command, the log, and the stage 1 tank carried over

Master plan Task 10, with these changes:

- `Command::AddCoral { species: String, form: String, brain: BrainChoice, layer: Layer, x: usize, y: usize }` and `Command::Disturb { layer: Layer, x: usize, y: usize, radius_cells: u8 }`, both in fine cells. No stocking age (H2).
- `Corals::can_place(&self, grids: [&Grid; 2], species: usize, layer: Layer, x: usize, y: usize, p: &Params) -> Result<(), String>`: every fine cell of the frag is water; the frag stands as author's call 12 says; none lies within 2 cells of another colony or in row 0; the tank stays within `max_patches`.
- `RemoveCoral` of a dead colony takes its remaining `DEAD` cells out as well.
- The log's coral row gains `"layer"`. `reef info` lists the colonies with their layer and reports both grids.
- For a format 3 input `reef migrate` notes: "no corals yet; cells are 6 mm; the depth is divided into three layers and the front layer has a sand bed; light reaches water in caves; the moonlight follows the moon".
- Tests: the master plan's list, with `a_frag_must_stand_and_be_in_free_water` covering both layers (in open water, inside rock, beside another colony, in row 0: each `Refused`, world bytes unchanged; on the front bed and in front of rock: accepted), and `a_frag_of_each_species_lives_a_hundred_steps` with one frag in each layer.
- Step 6, the migration check, once, when everything above is done:

  ```
  taskset -c 0,1 reef migrate worlds/reference-seed7-migrated-day96.reef --out worlds/reference-seed7-stage2-dayMM.reef --threads 2
  ```

  with 14 settling days as the master plan says. Record in `docs/gates-stage2.md`, section "The stage 1 tank carried to format 4": the verdict, the notes, before and after for ammonia, nitrite, nitrate, phosphate, pH and living strains, and the time the run took. If it did not settle: record the numbers, do not tune, tell the owner.
- Commits: `Corals are stocked, removed and disturbed by command, and logged`; `The stage 1 tank carried to format 4; migration recorded`.

---

## Risks

- **The foundation is rebuilt before the first coral.** Tasks 2 to 7 change what every tank does. Nothing but Task 9's one check says the run-in still works. If it does not after three calibration runs, the gap is recorded and the owner decides.
- **Half the rock, a quarter more water.** The tank's nitrifying capacity per litre falls by more than half. The migrated tank may not settle (Task 18 Step 6).
- **6 mm was shown workable, not equivalent** (stage 1 report): a fifth less nitrate, larger daily swings.
- **Slots renumbered on a death** (Task 17) is the one place where a per-slot index can silently point at the wrong cell. Review Focus 6.
- **Two layers in one numbering** (Task 6) touches every list the step uses. Review Focus 7.
- **Most coral numbers are assumptions** (master plan, Appendix A).

## Not in this plan

- Plans B (species packages' sheets, hatchery, reproduction, feeding in fast forward) and C (corals on the wire, the view of corals and of the front layer, gates and the stage 2 report).
- Shading between layers; diffusion between the slice's sand and the front bed; sand or anything else in the back layer; flow fields in the front or back layer.
- Animals; movement in depth.
- Everything the master plan lists under "Not in this plan", except "dead skeleton turned into rock", which is Task 17.
