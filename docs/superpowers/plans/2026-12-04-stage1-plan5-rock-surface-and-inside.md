# Stage 1, Plan 5: The Rock's Surface and Inside — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every rock cell becomes a lit surface that faces the open water in front of and behind the rock, plus a hidden inside that exchanges only with its surface. The inside runs short of oxygen behind productive films, and nitrate breathers live there. The run-in gates still pass.

**Architecture:** The slot list grows. Slots `0..n_porous` stay exactly as today: one per rock or sand cell, in the same order. For rock cells these are the surfaces. The rock insides follow as slots `n_porous..n_slots`, one per rock cell in slot order. All per-slot state (pore fields, strains' `pore_c`, blocks, caches) simply becomes `n_slots` long. Code may ask about a slot only through `Grid::cell_of`, `Grid::is_inside`, `Grid::inside_of` and `Grid::surface_of`. Every helper that would treat an inside as a face is made to refuse or to answer "no face". New physics:
- an inside ↔ surface diffusion pair for each rock cell;
- a front-and-back contact with the pool for each rock surface;
- particles move from surface to inside (first order);
- particles mix into the sand bed.

Light gains one unshadowed profile per row, kept in the cache.

**Tech Stack:** Rust, the existing crates. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-02-reef-rs-design.md`, sections 5, 6.1–6.4, 9, 10 and 12, as amended on 2026-12-04 ("the rock has a lit surface and a hidden inside"). The numbers come from the oxygen diagnosis: `.superpowers/sdd/2026-12-04-stage1-plan4-experiments-and-report/oxygen-diagnosis.md` in the main checkout. What implementers need of it is in the appendices here. Gates and known deviations: `docs/gates-stage1.md`.

**This is plan 5 of stage 1.** It comes after plans 1, 2 and 4 and before the rest of plan 3. See "What this changes in plans 3 and 4" at the end.

## Global Constraints

- Conservation is a hard rule. Every new movement (inside exchange, front contact, trap, sand mixing, migration split) takes from one place and adds to another. A 1,000-step conservation test stays below 1e-12 relative drift after every task.
- The same world, the same seed and the same commands give the same bytes on 1, 3 and 4 threads after every task.
- Every new or changed parameter has value, unit and source in `crates/reef-core/params/default.toml`, and an entry in `docs/params-changelog.md` written before the value is used. New parameters (values from Appendix A):
  - `physics.rock_sigma` = 150 m²/m³;
  - `physics.rock_surface_share` = 0.20;
  - `physics.bl_front` = 7.6e-4 m;
  - `organic.k_trap` = 0.02 /day;
  - `organic.d_mix_sand` = 1.0e-10 m²/s.
- Slots `0..grid.n_porous()` keep today's numbering, so anything indexed per porous cell (the wire's films, the lens, the strata depth map) stays valid. Inside slots exist only for rock cells.
- No inside–inside exchange. An inside has no light, no pool contact, no settling and no attachment from the water.
- `save::VERSION` becomes 3. A version-2 file is upgraded on load. An unknown version is refused, never misread.
- Wire protocol becomes 2: the light byte of rock cells changes meaning.
- No optimisation in this plan unless a speed gate fails after Task 6 (then Task 8).
- `cargo test -p reef-core --release` and `cargo test -p reef --release` stay green after every task.
- The two pinned step tests (`world.rs`: `the_step_is_unchanged_by_the_review_fixes`, `the_daytime_step_is_unchanged`) are **re-pinned deliberately** at the end of Tasks 1, 2, 3 and 4. Each of those tasks changes what a world does or how it is laid out in bytes. Task 1 alone changes the vector lengths and the parameter set, and the surface slot now holds a fifth of the cell's water. A re-pin happens only after that task's own tests, conservation and repeatability pass. The test's comment and the commit message say "re-pinned in Task N because …". Tasks 5 to 7 must leave the pinned values unchanged.

## Review Focus

1. **An inside slot handed to a face helper** (`slot_xy`, `water_faces`, `open_above`, `Flow::exposure`, `LightField::at_slot`, `landing_sites`, `surface_slots`):
   - `slot_xy` refuses with a panic naming `cell_of`;
   - the others answer "no face" (0, false, zero light, not listed).

   → Task 1 (grid helpers), Task 3 (light).
2. **Porosity read from a slot's water.** `pore_pairs` today derives porosity as `pore_water / cell_m3`, which for a rock surface would give f_s·φ. In-plane conductances must equal today's values exactly (porosity from the cell kind). → Task 2
3. **A version-2 tank that is unusual:** strains only in sand, a dead tank, a tank with no rock. The upgrade loads it, conserves every element to 1e-12, and refuses a damaged file as before. → Task 1
4. **The lamp off for hours, a world reloaded in the dark:** surface light is zero and is rebuilt when the lamp comes on. The profile is saved with the world (ruling in Task 3), so a reload at any step, lamp on or off, continues byte for byte. → Task 3
5. **A dense film on a rock cell hidden inside the outline** (no water neighbour in the slice): with the front contact alone, its surface stays oxic. Steady state with today's lit-film oxygen use (6.7 mol/m³/d on the cell's pore water) keeps the surface above 0.1 mol/m³. → Task 2

## File Structure

```
crates/reef-core/src/grid.rs        insides: n_slots, cell_of, is_inside, inside_of, surface_of, inside_pairs
crates/reef-core/src/fields.rs      Volumes: n_slots long, surface/inside split, crowd_m3
crates/reef-core/src/params.rs      five new parameters + validation
crates/reef-core/params/default.toml
crates/reef-core/src/transport.rs   inside pairs, front contacts, trap, sand mixing, sand flush at the top
crates/reef-core/src/light.rs       row profile, surface light
crates/reef-core/src/world.rs       cache, step order, crowding, shape check, surface_light, upgrade constructor
crates/reef-core/src/dynamics.rs    attach weights, creep between surface and inside
crates/reef-core/src/strain.rs      seed_registry(n_slots), place_live_rock
crates/reef-core/src/save.rs        VERSION 3, UPGRADES, v2 mirror types
crates/reef/src/migrate.rs          verdict note about clean surfaces
crates/reef/src/serve/frame.rs      films per porous cell, light picture with surface light
crates/reef/src/serve/wire.rs       PROTOCOL 2, docs
crates/reef/src/serve/inspect.rs    cell: surface and inside; lens: surface
crates/reef/client/index.html       diagnostic page shows the inside
crates/reef/src/experiment/strata.rs  places: rock surface, rock inside, behind films, sand by depth
crates/reef-core/tests/gates.rs     unchanged gates; numbers recorded
docs/params-changelog.md, docs/gates-stage1.md, experiments/stage1/
```

---

### Task 1: Slots with rock insides, the file format and migration

**Files:**
- Modify: `crates/reef-core/src/grid.rs:19-135`, `fields.rs:105-140`, `params.rs`, `params/default.toml`, `world.rs:221-262` (create), `world.rs:407-445` (check_shape), `world.rs:472-499` (cache sizes), `world.rs:687+` (block count), `strain.rs:207` (seed_registry), `strain.rs:256-305` (place_live_rock: only sizes here), `save.rs`, `crates/reef/src/migrate.rs`, `docs/params-changelog.md`.

**Interfaces:**
- Produces, `Grid`:
  - `n_porous()` is unchanged: porous cells, which are the surface and sand slots;
  - `n_inside() -> usize` and `n_slots() -> usize`;
  - `is_inside(slot) -> bool`;
  - `cell_of(slot) -> (usize, usize)`, valid for every slot;
  - `inside_of(slot) -> Option<usize>` (the inside of a rock porous slot);
  - `surface_of(slot) -> usize` (identity for porous slots);
  - `inside_pairs() -> Vec<(u32, u32)>`: (surface, inside), one per rock cell, in slot order;
  - `slot_xy(slot)` panics for an inside slot with "inside slot N has no face; use cell_of";
  - `water_faces` returns 0 and `open_above` returns false for inside slots.
- The grid stores `inside_cells: Vec<u32>` (the porous slot of each inside), derived in `Grid::new` and compared in `Grid::check` like `cell_of_slot`.
- Produces, `Volumes`: `pore_water_m3` is `n_slots` long.
  - Rock surface: `rock_surface_share`·φ_rock·V. Inside: (1 − share)·φ_rock·V. Sand: as today.
  - New `crowd_m3: Vec<f64>` (`n_slots`): the whole cell's pore water φ·V for porous slots, the inside's own water for insides.
- Produces: `PoreFields::new(n_slots)`, `seed_registry(n_slots, …)`. `Strain::pore_c` is `n_slots` long; `active` covers `n_slots.div_ceil(BLOCK)` blocks.
- Produces: `save::VERSION = 3` and `save::UPGRADES = &[(2, upgrade_v2_to_v3)]`. The v2 mirror types live in `crates/reef-core/src/save/v2.rs` (turn `save.rs` into `save/mod.rs`). They are `World` and `Params` as of format 2, reusing every unchanged type.
- Produces: `World::from_v2(old: v2::World) -> World`. It does the following:
  - rebuilds the grid with `Grid::new`;
  - gives the parameters the new fields' default values;
  - splits each dissolved field (0..N_DISSOLVED) of a rock cell between surface and inside by volume, so concentrations are kept;
  - moves all particulate fields (`PomC/N/P`, `Opal`) and all of every strain's `pore_c` in rock cells to the inside, so the surface starts clean;
  - leaves sand untouched;
  - rebuilds `active` with `refresh_active`.

- [ ] **Step 1: Write the failing tests.**
  - In `grid.rs`:
    - `insides_follow_the_porous_cells` (4×3 hand-made grid with 2 rock and 1 sand cell: `n_slots` 5, `is_inside(3)`, `cell_of(3) == cell_of(0)`, `inside_of(2) == None` for sand);
    - `an_inside_has_no_face` (`water_faces` 0, `open_above` false);
    - `slot_xy_refuses_an_inside` (`#[should_panic(expected = "use cell_of")]`);
    - `check_refuses_a_wrong_inside_list`.
  - In `fields.rs`:
    - `a_rock_cell_keeps_its_pore_water` (surface + inside = φ_rock·V to 1e-18; ratio = `rock_surface_share`);
    - `crowding_counts_the_whole_cell_for_a_surface`.
  - In `world.rs`:
    - `a_new_world_has_seawater_in_its_insides` (every inside's O2, DIC, Ca concentration equals the pool's);
    - `insides_hold_matter_and_the_books_close` (1,000 steps, drift < 1e-12);
    - `check_shape_names_a_short_inside_list`.
  - In `save.rs`:
    - `a_format_2_world_is_upgraded` (write a v2 world's bytes with the mirror types, then load: `n_slots` is right, the inventory is equal to 1e-12 relative per element, every rock surface `pore_c` is 0, every inside O2 concentration equals its surface's);
    - `an_upgraded_dead_tank_loads`;
    - `format_4_is_refused`.
  - In `crates/reef/tests/migrate.rs`:
    - `migrating_a_format_2_tank_warns_about_clean_surfaces` (the printed verdict contains "rock surfaces start clean").
- [ ] **Step 2:** Run `cargo test -p reef-core --release grid fields save world` and `cargo test -p reef --release --test migrate`. Expect compile errors and failures.
- [ ] **Step 3: Implement.**
  - Everything that sized a per-slot vector from `n_porous()` now uses `n_slots()`: pore fields, `seed_registry`, the `attach_slot` cache, `slot_light`/`slot_par`, block count and `block_span`, `check_shape` (pore fields, `pore_c`, `active`, the `best_slot` bound).
  - Loops that mean "every face" keep `0..n_porous()`.
  - Add the five parameters with Appendix A's values and sources. Validation: `rock_sigma` > 0, 0 < `rock_surface_share` < 1, `bl_min` ≤ `bl_front` ≤ `bl_max`, `k_trap` ≥ 0, `d_mix_sand` ≥ 0.
  - In this task nothing moves into or out of an inside yet.
  - `migrate.rs`: when the input was format 2, add to the verdict's notes: "Rock surfaces start clean: all films, nitrifiers included, were moved to the rock insides. Expect ammonia and nitrite to rise for days to weeks until the surfaces are grown over again from the open water."
  - Changelog entry for the five parameters.
- [ ] **Step 4:** Run `cargo test -p reef-core --release && cargo test -p reef --release`. Expect green except the two pinned step tests. Re-pin them as the Global Constraints say.
- [ ] **Step 5:** Commit: `Core: rock cells get an inside slot; world file format 3 with an upgrade from 2`.

### Task 2: Transport for surfaces and insides

**Files:**
- Modify: `crates/reef-core/src/transport.rs:16-198`, `world.rs` (cache: new pair lists; step section "7. Water moves matter", about line 822).

**Interfaces:**
- Consumes: Task 1's grid helpers, `Volumes`, the parameters.
- Produces, in `transport.rs`:
  - `pore_pairs(grid, vol, p) -> Vec<(u32, u32, f64)>`:
    - in-plane pairs exactly as today, except that porosity comes from the cell kind (`porosity_rock`/`porosity_sand`), not from `pore_water / cell_m3`;
    - sand flush: a sand–sand pair uses `flush_sand` only if one of the two touches water (`water_faces > 0`), otherwise 1.0. Rock–sand pairs are as today.
    - a rock–rock pair joins two surface slots, which hold only the share `rock_surface_share` of the cell's pore water: its conductance is today's (with `flush_rock`) times `rock_surface_share`.
    - Then, appended, one pair per rock cell (surface, inside) with conductance `2 · D_s · φ_rock · σ² · V · DT_S`, where `D_s = d_solute / (1 − ln φ_rock²)` (Boudreau tortuosity, no flush) and `V = cell_m3`.
  - `surface_contacts(grid, flow, vol, p)`:
    - for every porous slot with `water_faces > 0`: today's in-plane term `per_step`;
    - plus, for every rock surface slot: the front-and-back term `d_solute / bl_front · rock_sigma · cell_m3 · DT_S`, with no `surface_rock` factor (σ is already the outline area of real pieces);
    - the two terms are summed before the exact-approach formula, using the slot's own water;
    - a rock cell with no water neighbour therefore gets a contact from the front term alone. Insides get none.
  - `trap_with(grid: &Grid, rate: f64, pore: &mut PoreFields)`: moves the share `rate` of `PomC`, `PomN`, `PomP` and `Opal` of every rock surface slot to its inside. `rate = k_trap · DT_S / 86400`.
  - `sand_mix_pairs(grid, vol, p) -> Vec<(u32, u32, f64)>`: sand–sand pairs with conductance `d_mix_sand · φ_sand · face_m2 / CELL_M · DT_S`.
  - `mix_particles_with(pairs, pore_water_m3, pore)`: like `diffuse_with`, over `PomC`, `PomN`, `PomP`, `Opal`.
- Step order in `World::step`, section 7: `diffuse_with`, `exchange_with`, `settle_with`, `trap_with`, `mix_particles_with`, `hydrolyse`.

- [ ] **Step 1: Write the failing tests** in `transport.rs`:
  - `in_plane_conductances_are_unchanged` (for every in-plane pair that is not rock–rock the value equals today's formula with kind porosity; a rock–rock pair, hand-computed: 2e-9·0.16·3·0.20·face/CELL·DT);
  - `an_inside_exchanges_only_with_its_surface` (oxygen spike in one inside: after one diffusion step only it and its surface changed);
  - `the_inside_rate_is_the_derived_one` (conductance / inside water / DT = 2·D_s·σ²/(1−f_s) = 3.43 /day ± 1% with defaults);
  - `a_hidden_rock_cell_touches_the_pool_through_its_front` (rock cell with no water neighbour is in `surface_contacts`, its inside is not);
  - `a_hidden_film_keeps_its_surface_oxic` (transport only, the pool at 0.212, a sink of 6.7 mol/m³/d × the cell's pore water on that surface slot, iterate to steady state: surface O2 > 0.10);
  - `deep_sand_is_not_flushed` (sand–sand pair two rows below the bed surface: no `flush_sand` factor);
  - `particles_move_inside_and_nothing_is_lost` (`trap_with` 8640 times: surface POM falls by `exp(-0.02)` ± 1e-4, surface + inside conserved to 1e-13);
  - `particles_mix_into_the_bed` (POM on the top sand row spreads to the next row, not to rock);
  - `moving_matter_conserves_each_field` (extended to the new functions).
- [ ] **Step 2:** Run `cargo test -p reef-core --release transport`. Expect failures.
- [ ] **Step 3:** Implement. The cache gets `mix: Vec<(u32, u32, f64)>`. The inside pairs live in `diffusion`.
- [ ] **Step 4:** Run both suites, then re-pin the two step tests.
- [ ] **Step 5:** Commit: `Core: rock insides exchange with their surface; front faces meet the water; particles move in`.

### Task 3: Light on rock surfaces

**Files:**
- Modify: `crates/reef-core/src/light.rs:160-250`, `world.rs:472-510` (`build_cache`, `derive_light`), `world.rs:596-617` (`strain_outputs` uses the cache's light).

**Interfaces:**
- Produces: `light::row_profile(h: usize, top: &[f64; N_BANDS], pool_conc: &[f64; N_FIELDS], p: &Params) -> Vec<[f32; N_BANDS]>`. Row `y` gets `top[b] · through[b]^(y+1)`, with `through` computed as in `compute_light` (extract that into one shared function).
- Produces: `LightField::at_surface(&self, grid, profile: &[[f32; N_BANDS]], slot, p) -> [f32; N_BANDS]`:
  - inside slot: zeros;
  - sand slot: `at_slot`;
  - rock porous slot: per band, the larger of `at_slot` and `light.scatter · profile[y]`.
- Produces: the cache holds `profile` and refreshes it whenever `light` is recomputed (same place, same condition). `slot_light` is filled with `at_surface` for every slot.
- Produces: `World::surface_light(&self) -> Vec<[f32; N_BANDS]>` (`n_porous` entries) for the server. It is computed from the saved `light` and the saved profile, never from a cache (ruling in Task 3: the profile is part of format 3).

- [ ] **Step 1: Write the failing tests.**
  - In `light.rs`:
    - `the_profile_is_the_light_of_an_open_column` (equals `compute_light`'s cell in a column of water only, all rows, to f32 precision);
    - `a_rock_face_gets_scattered_light_from_the_front` (rock cell with no water neighbour: `scatter · profile[y]`);
    - `rock_under_open_water_keeps_the_light_from_above` (the larger value wins);
    - `an_inside_is_dark`;
    - `deep_sand_is_dark`.
  - In `world.rs`:
    - `surface_light_after_a_reload_in_the_dark_is_zero_then_follows_the_lamp` (save at midnight, load, `surface_light` all zero; step to morning; non-zero at rock cells);
    - `hidden_rock_films_photosynthesise_by_day` (small world at noon: a rock surface slot with no water neighbour and a phototroph strain gains carbon over 100 steps).
- [ ] **Step 2:** Run `cargo test -p reef-core --release light surface_light hidden`. Expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run both suites; re-pin the two step tests.
- [ ] **Step 5:** Commit: `Core: rock surfaces lit from the front and back water`.

### Task 4: Microbes on surfaces and in insides

**Files:**
- Modify: `crates/reef-core/src/world.rs:555-680` (`block_sense`, `block`), `dynamics.rs:46-109` (`surface_slots`, `attach_detach_with`, `spread`), `strain.rs:256-305` (`place_live_rock`), `world.rs:472-491` (cache: surface list, creep pairs).

**Interfaces:**
- Consumes: `Volumes::crowd_m3`, `Grid::inside_pairs`.
- Produces: everywhere a slot's biomass becomes a density, divide by `crowd_m3[slot]` instead of the slot's pore water. That covers the networks' own-density and total-density inputs, `CellEnv::total_c_m3` (room), `CellEnv::water_m3` as used for prey density and grazer crowding, and `sheltered_c = graze_refuge · crowd_m3`. Concentrations of dissolved fields stay per the slot's own water.
- Produces: `surface_slots(grid, vol, p) -> Vec<(usize, f64)>`. Each rock surface slot and each sand slot touching water is listed with weight `water_faces + rock_sigma·cell_m3 / face_m2` (rock) or `water_faces` (sand). `attach_detach_with` uses that weight as today's `faces`. Insides never attach or detach.
- Produces: `spread(reg, pairs, inside_pairs, p, dt_s)`. In-plane creep is as today. Between surface and inside, flux = `d_bio · σ·V / L · Δc` with `L = 1/(2σ)` and `c` per pore water.
- Produces: `place_live_rock` selects cells by today's rule (rock within `live_rock.depth` of water). It puts `live_rock.c` (per m³ of pore water) on both the surface and the inside of those cells, and all of `dead_c · φ·V` (today's amount per cell) into the inside.

- [ ] **Step 1: Write the failing tests.**
  - In `world.rs`:
    - `a_film_on_a_surface_is_as_crowded_as_on_todays_cell` (`total_c_m3` seen by `rates` for a surface slot equals carbon / (φ·V));
    - `nitrate_breathers_grow_in_an_anoxic_inside` (small world, an inside given 0 O2, 1 mol/m³ labile DOC and nitrate, a denitrifier seed: its carbon there rises over 200 steps);
    - `insides_never_receive_cells_from_the_water`.
  - In `dynamics.rs`:
    - `hidden_rock_surfaces_are_settled_from_the_water`;
    - `creep_reaches_the_inside_slowly` (rate within 5% of `d_bio·2σ²` per day);
    - `creep_conserves_carbon`.
  - In `strain.rs`:
    - `dead_material_is_placed_inside` (surface POM 0; inside POM = `dead_c · φ·V` per selected cell);
    - `live_rock_films_sit_on_surface_and_inside`.
- [ ] **Step 2:** Run `cargo test -p reef-core --release`. Expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run both suites; re-pin the two step tests.
- [ ] **Step 5:** Commit: `Core: films count their crowding per cell; insides colonised from their surface; live rock placed in both`.

### Task 5: The server, the inspector and the strata tool

**Files:**
- Modify: `crates/reef/src/serve/frame.rs:246-280` (`films`, `light`), `wire.rs:216` (PROTOCOL) and module docs, `inspect.rs:59-118` (`region`, `cell`), `crates/reef/client/index.html`, `crates/reef/src/experiment/strata.rs`, `crates/reef/src/main.rs:402`, `crates/reef/tests/serve.rs`, `crates/reef/tests/experiment.rs`.

**Interfaces:**
- Produces: `wire::PROTOCOL = 2`. Documented change: in the light picture, a rock cell now carries the light its surface receives (`World::surface_light`). A sand cell carries `at_slot` (zero below the bed surface). Water is as before.
- Produces: `films` takes `pore_c[..n_porous]` only (one entry per porous cell, as before).
- Produces: `/api/cell` for a rock cell. `pore` and `strains` are the surface's, as before. A new object `inside: { pore, strains }` holds the inside's. Sand and water are unchanged.
- Produces: `/api/lens` lists surface strains only.
- Produces: `strata::measure` returns `places` instead of `bins`:
  - `"rock surface"`, `"rock inside"`, `"rock inside behind films"` (insides whose surface holds ≥ 20 mol C per m³ of the cell's pore water);
  - `"sand 0"`, `"sand 1"`, `"sand 2"`, `"sand 3-4"`, `"sand 5-9"`, `"sand 10+"`.
  - Each place has `slots`, `mean_o2`, `mean_no3`, `mean_tan`, `lit_share` and `below_10pct_o2` (share of slots with O2 < 0.021 mol/m³).
  - Each group has `by_place` shares. `rock_vs_sand` is kept.
  - The terminal table follows the new rows.
- The diagnostic page shows the inside's readings under a rock cell's details.

- [ ] **Step 1: Write the failing tests.**
  - In `frame.rs`:
    - `rock_cells_carry_their_surface_light` (small world at noon: a rock cell with no water neighbour has non-zero light bytes);
    - `deep_sand_is_dark_in_the_picture`;
    - `films_are_one_per_porous_cell`.
  - In `wire.rs`: `protocol_is_2`.
  - In `inspect.rs`:
    - `a_rock_cell_reports_surface_and_inside`;
    - `the_lens_shows_the_surface`.
  - In `strata.rs`:
    - `places_cover_every_slot_once` (sum of `slots` = `n_slots` minus the behind-films subset);
    - `an_anoxic_inside_counts_below_ten_percent`;
    - `a_group_placed_inside_has_its_share_there`.
  - In `tests/serve.rs`: `hello_says_protocol_2`.
- [ ] **Step 2:** Run `cargo test -p reef --release`. Expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run both suites. The pinned step tests must be unchanged.
- [ ] **Step 5:** Commit: `serve and strata: rock surface and inside, wire protocol 2`.

### Task 6: Re-fit and the gates (at most two attempts)

**Files:**
- Modify: `crates/reef-core/params/default.toml`, `docs/params-changelog.md`, `docs/gates-stage1.md`.

**Interfaces:** none new.

The owner's rule: the values fitted to the dose test are revisited once, with at most two attempts. These values are `physics.flush_rock` (3.0), `physics.surface_rock` (3.0), `microbe.kin.amm_ox.vmax` (24) and `microbe.kin.nit_ox.vmax` (150). `organic.k_trap` (an assumption) may be adjusted within the same two attempts. A changelog entry with the reason is written before each attempt.

- [ ] **Step 1: Measure with the plan's defaults.** This is not an attempt.
  - Run `taskset -c 0,1 cargo test -p reef-core --release --test gates -- --ignored --nocapture --test-threads 1`. This covers run-in, conservation 30 days, repeatable, and both speed gates.
  - Run `strata` on the run-in gate's tank (smallest tank, seed 11) at day 22 noon, saved by the probe `crates/reef-core/tests/runin_probe.rs` with `DAYS=22`.
  - Record all numbers.
- [ ] **Step 2: Attempt 1.** Set `flush_rock` to 1.0. Its source becomes molecular diffusion through porous rock: with the code's φ² law it matches Boudreau 1997 within 13%. Li et al. 2017 found live-rock insides poorly flushed. This is the diagnosis's recommendation whatever Step 1 showed. If Step 1 already failed the dose test, also apply the one change Step 1's numbers point to (most likely `surface_rock` lowered within Yuen's 1.5 to 4, since front faces add about 12 m² of exchange area). Run the gates again.
- [ ] **Step 3: Attempt 2,** only if attempt 1 fails a gate or leaves the small tank's insides behind films above 10% saturation at day 22 noon. One change, named from attempt 1's numbers. Run the gates again.
- [ ] **Step 4:** Record in `docs/gates-stage1.md` a new section "After the rock got a surface and an inside (plan 5)": every gate's result, both attempts, and the values chosen. A gate still failing after attempt 2 becomes a known deviation with its numbers. It is not tuned further.
- [ ] **Step 5: The migration check, once.** Run `reef migrate worlds/reference-seed7-run-in-day22.reef --out <tmp> --threads 2` with `taskset -c 0,1`. Record the verdict and the table whatever they are, including the note about clean surfaces. The migrated file is not kept.
- [ ] **Step 6:** Run both suites. Commit: `Run-in re-fitted for rock with a surface and an inside; gates recorded`.

### Task 7: The matured tank migrated and the experiments redone

Owner's decision (2026-12-04): the matured tank is migrated, not re-run from seed. Migration presents clean rock surfaces and the tank has to balance itself, as a real owner's tank would. This replaces the re-run of 42 days (about 7 hours here) by about 14 days.

**Files:**
- Create: `worlds/reference-seed7-migrated-day96.reef` (the name carries the tank day actually reached), `experiments/stage1/plan5/*.json`
- Keep: `worlds/reference-seed7-run-in-day22.reef` and `worlds/reference-seed7-matured-day82.reef` as they are (format 2, made under the old rules). They are the "before" tanks and prove the upgrade path.
- Modify: `docs/gates-stage1.md`, `experiments/stage1/commands.txt`

**Interfaces:** none new. The "before" results stay where they are in `experiments/stage1/`.

- [ ] **Step 1: Migrate** `worlds/reference-seed7-matured-day82.reef` with `reef migrate` (no settle days, so that everything after the migration is logged). Record the printed verdict. Run `strata` on the result at once (rock surfaces clean, everything inside): this is the starting point.
- [ ] **Step 2: Let it balance.** `reef run` for 14 days with the log on, the way plan 4 matured the tank (weekly 10% water change, no feeding). Recovered means: on the last day, ammonia and nitrite in the open water are each at most twice their value before migration (0.18 and 0.51 µmol/L). If not recovered, run 7 more days, at most twice (28 days in all); if still not recovered, save the tank as it is, record the numbers as a known deviation and tell the owner. Save `worlds/reference-seed7-migrated-dayNN.reef`.
- [ ] **Step 3: Redo plan 4's experiments** on the migrated tank: `strata` at the end, saved and at noon; `swing` over the last 7 days; `succession` over all days since the migration (it must show the ammonia and nitrite rise and the regrowth of the surfaces). Write them into `experiments/stage1/plan5/`. The comparison is with the old day-82 numbers.
- [ ] **Step 4: The plan's finding gate,** measured by `strata` on the migrated tank at its end, at tank noon. All of these must hold:
  - **(a)** In `"rock inside behind films"`, `below_10pct_o2` ≥ 0.70.
  - **(b)** `"rock surface"` mean O2 ≥ 0.10 mol/m³ (about half saturation).
  - **(c)** At least half of the attached carbon of every group carrying nitrate breathing sits in `"rock inside"` plus sand 3 cells or deeper.
  - **(d)** Mean nitrate in `"rock inside behind films"` is below half the open water's.
  - **(e)** Open-water nitrate is below its value before migration (15.9 µmol/L).

  Caution on (c): migration puts all rock biomass inside, so (c) holds trivially on day 0. Report next to it the share of rock surfaces that carry films again (≥ 20 mol C/m³ of cell pore water); (a) is measured only behind those. If fewer than a tenth of the rock surfaces carry films at the end, the gate is "not yet measurable": say so, do not call it passed.

  Expected besides, not a gate: `"rock inside"` as a whole has `below_10pct_o2` between 0.2 and 0.5 (Appendix A). A failing criterion is recorded as a known deviation with its numbers.
- [ ] **Step 5:** Update `docs/gates-stage1.md` (the reference tank section: which tank, its history under two rule sets, the migration verdict, the recovery numbers, the finding gate, the run times) and `experiments/stage1/commands.txt`. Commit: `Matured tank migrated to rock surfaces and insides; stage 1 experiments redone`.

### Task 8 (conditional): Speed

Only if a speed gate failed in Task 6. It is **expected**: the worst case measured 428 ms per step with 200 strains in every slot (limit 500 ms), and the slot count grows by 1.72×.

**Files:**
- Modify: `crates/reef-core/src/world.rs` (step, block), `metabolism.rs` (`rates`, `budget_from` take `dt_s`).

**Interfaces:**
- Produces: inside slots run their metabolism every `INSIDE_EVERY = 6` steps, with `dt_s = 6 · DT_S`, on the step where `step % 6 == 5`. Surfaces and sand run every step as today. An inside's exchange time with its surface is about 7 hours (k_i 3.4 /day), so a minute's stride is far below it. No new parameter: it is a constant like `LIGHT_EVERY`.

- [ ] **Step 1: Write the failing tests:**
  - `a_strided_inside_matches_one_long_step` (6 steps of 10 s against one of 60 s on a lone inside: carbon within 1%);
  - `strides_keep_the_books` (1,000 steps, drift < 1e-12);
  - `strides_are_repeatable_on_any_thread_count`.
- [ ] **Step 2:** Run them and expect failure. Implement. Run the speed gates again and record the result. If the worst case still fails, record it as a known deviation.
- [ ] **Step 3:** Re-pin the two step tests (stride changes the bytes). Commit: `Core: rock insides step their metabolism once a minute`.

---

## Not in this plan

- Flow in the front and back layers; how the tank's depth is divided between layers; movement in depth (stage 2's design round).
- Sulfate reduction and sulfide. Carbon an anoxic inside cannot burn stays there as particles and dissolved matter and diffuses back to the surface, where it is burnt with oxygen. That is a stand-in for sulfide reoxidised at the surface.
- A presence cutoff per slot, or any optimisation beyond Task 8.
- Re-fitting anything other than the values named in Task 6.
- The rest of plan 3 (the browser view). It follows this plan.

## Spec points this plan settles

1. **Slots** (controller's ruling): rock cells have two slots, surface and inside; sand cells one. Slots `0..n_porous` are today's porous cells (rock surfaces and sand), followed by the rock insides. Code asks only through `cell_of`, `is_inside`, `inside_of` and `surface_of`. Face helpers refuse or answer "no face" (Review Focus 1).
2. **Surface share** `rock_surface_share` = 0.20. The oxic skin of real rock and sand is 1 to 2 mm (Rasheed et al. 2004, O2 1–2 mm in reef sand). At σ = 150 m²/m³, 1.33 mm of skin is 0.20 of the volume. Crowding (`b_max`), grazing shelter and the networks' density inputs of a surface count the whole cell's pore water, so today's films fit.
3. **Inside exchange:** molecular diffusion through porous rock, D_s = `d_solute`/(1 − ln φ²) = 0.71e-9 m²/s (Boudreau 1997), with no flush. The length is L = 1/(2σ) = 3.3 mm. With `rock_sigma` = 150 m²/m³ (Yuen et al. 2009: 1 to 2.4 cm² of outline per gram; at an assumed 1.4 g/cm³ bulk density, 140 to 340 m²/m³), the inside rate is k_i = 2·D_s·σ²/(1 − f_s) = 3.4 per day. No inside–inside exchange.
4. **Front and back faces:** every rock surface exchanges with the pool over the outline area σ·V through a boundary layer `bl_front` = 0.76 mm. That is the median boundary layer of the reference tank's in-plane contacts (measured 2026-12-04), i.e. a front face is swept like a typical exposed face. `bl_max` (5 mm) would make a dense film's own surface anoxic (Appendix A). The front term is added to today's in-plane faces where a cell touches water. In-plane diffusion between neighbouring porous slots stays as today, with porosity taken from the cell kind.
5. **Light:** the unshadowed profile per row is saved with the world (format 3), written wherever `light` is written; otherwise a tank reloaded in daylight between two light steps would differ from an unbroken run. A rock surface gets, per band, max(`at_slot`, `scatter` × profile at its row). `scatter` is the share `at_slot` already gives a face lit from the side.
   - The light picture on the wire carries that surface light in rock cells.
   - A sand cell against the glass with no water neighbour carries **0** in the picture, which is what the simulation gives it. Nothing grows there, and the wire carries the tank's truth.
   - If the view wants the sand bed visible through the glass, it may light those cells for the picture only by plan 3's fall-off from the nearest lit sand above. That rule is listed in the stage 1 report as display-only. This is the simplest honest rule: one zero on the wire, one flagged display rule.
6. **Particles:** a share of what forms in a rock surface slot moves to the inside, first order with `k_trap` = 0.02 per day (an assumption, fitted). That is the share of about 0.18 against hydrolysis that a lit film's particle turnover needs to keep its inside below 10% saturation at σ = 150. Particles from the water land on surfaces as today. Sand:
   - particles mix between sand cells with `d_mix_sand` = 1e-10 m²/s, about 9 mm (3 cells) deep against hydrolysis. Rusch & Huettel 2000 (Limnol. Oceanogr. 45:525) found advective particle transport at least 1.5 cm into permeable sand. Bioturbation coefficients in shallow sediments are 1e-11 to 3e-10 m²/s (Boudreau 1994, recalled);
   - `flush_sand` applies only to pairs with a sand cell touching water.
7. **Migration:** format 3 with an upgrade from 2. Dissolved matter in rock cells is split by volume. All attached biomass and all particles of rock cells go to the inside, so the surface starts clean (the owner's wish). Consequence, written into migrate's verdict: the nitrifiers are off the surfaces and ammonia and nitrite will rise for days to weeks. By the owner's decision the matured tank is migrated all the same and left to balance itself (Task 7); the rise and the recovery are measured and recorded. The migration check also runs once on the old day-22 tank and its verdict is recorded whatever it is.
8. **Re-fit:** one task, at most two attempts. A gate still failing afterwards becomes a known deviation.
9. **Speed:** no optimisation unless a speed gate fails; then Task 8.
10. **Protocol 2:**
    - `/api/cell` reports surface and inside;
    - the lens reports the surface;
    - the diagnostic page follows;
    - `strata` reports rock surface, rock inside, insides behind films, and sand by depth.
11. **The finding gate:** see Task 7 Step 4 for the criteria and thresholds. Expected share of all rock insides below 10% saturation in the unfed tank: 0.2 to 0.5.

## What this changes in plans 3 and 4

- **Plan 3 (browser view):** rock is drawn from the light picture, which now carries each rock cell's surface light. The "cut face" rule of plan 3 Task 3 (light the cells without a water neighbour from the nearest lit surface) is dropped for rock. It survives only as the optional display rule for sand against the glass (settled point 5). The client checks for protocol 2. Plan 3's tasks 2 onward are carried out after this plan, against protocol 2. Task 1 is done.
- **Plan 4 (experiments):** the experiments are redone on the migrated tank (Task 7). The "before" numbers stay in `experiments/stage1/` (results on the tanks made under the old rules). The report compares before and after. The old tanks stay; the migrated tank (`worlds/reference-seed7-migrated-dayNN.reef`) is the one stage 2 starts from.

## Author's objections

Done the controller's way. Noted here:

1. **Moving all attached biomass of rock cells inside on migration** removes the nitrifiers from contact with the water. The open water holds about 0.4% of the ammonia oxidisers' carbon, and creep from the inside to the surface runs at about 0.008 per day. A migrated matured tank would lose most nitrification for weeks. I would move the biomass of cells that touch water in the slice to their surface and the rest inside.
2. **Lateral diffusion between rock surfaces at today's full conductance** (with `flush_rock`). Physically the skin is thin. That conductance is about 8 times the surface–inside one, so it smooths the surfaces sideways more than their own insides do. I would scale it by `rock_surface_share` for rock–rock pairs. With every rock surface now in contact with the pool, the effect is small. **Accepted by the controller: Task 2 scales rock–rock pairs by `rock_surface_share`.**
3. **Task 8 is not really conditional.** The worst-case speed gate stood at 428 ms against a 500 ms limit; 1.72 times as many slots makes about 740 ms.
4. **`bl_front` is sourced from the model's own median boundary layer,** itself built on assumptions (`bl_delta0`). A measured diffusive boundary layer over reef surfaces at 5–10 cm/s would be a better source; the values I recall (0.2 to 1 mm) are unverified.
5. **Volumes still stand for the whole column.** The rock gets the exchange area of small pieces (σ), not of its shape. Cells touching water in the slice also count their 65-cm in-plane walls, about twice the area for those cells. The water in front of and behind the rock is missing from the pool: about 16% too little if rock filled a third of the depth. This is a note for stage 2.

---

## Appendix A: Design numbers

From the oxygen diagnosis, measured on the plan-4 day-82 reference tank (19:39 tank time) and derived. W = pore water of one rock cell = 0.40 × 5.85e-6 m³ = 2.34e-6 m³. Open water 0.3386 m³. Saturation ≈ 0.21 mol/m³ O2.

**Why the inside is oxic today** (measured; per m³ of pore water):

| depth bin (cells from water) | 0 | 1 | 2 | 3-4 | 5-9 | 10+ |
|---|---|---|---|---|---|---|
| O2 (mol/m³) | 0.202 | 0.190 | 0.190 | 0.189 | 0.185 | 0.171 |
| O2 use (mol/m³/day) | 7.2 | 0.50 | 0.099 | 0.015 | 0.0008 | 0.00016 |
| living C (mol C/m³) | 41 | 7.2 | 1.5 | 0.21 | 0.0096 | 0.0016 |
| particles (mol C/m³) | 30 | 3.1 | 0.69 | 0.10 | 0.005 | 0.001 |
| labile DOC (mol C/m³) | 1.3e-3 | 1.3e-4 | 1.1e-4 | 8.5e-5 | 9.1e-5 | 1.6e-4 |

The cause is that oxygen use is missing, not that supply is too fast. Pore diffusion is 3.4× molecular (`flush`). Even without it, frozen demand leaves the deep bins at 45% saturation.

**Two-box rock cell** (derived):

| σ (m²/m³) | L = 1/(2σ) | k_i (f_s 0.2) | inside use for < 10% sat. | per cell | trap share needed | k_trap |
|---|---|---|---|---|---|---|
| 75 | 6.7 mm | 0.86 /d | 0.15 mol/m³/d | 2.9e-7 mol C/d | 0.044 | 0.005 /d |
| **150** | **3.3 mm** | **3.4 /d** | **0.61** | **1.15e-6** | **0.18** | **0.02 /d** |
| 300 | 1.7 mm | 13.7 /d | 2.5 | 4.6e-6 | 0.71 | 0.24 /d |

- The trap share is relative to a lit rock cell's particle turnover: 27.9 mol C/m³ × 0.1/d × W = 6.5e-6 mol C/day.
- The condition per cell is 0.36·D_s·σ²·W, independent of f_s.
- Dissolved organic matter alone can burn at most DOC/O2 = 0.6% of the oxygen diffusing in.
- Deposition from the water in the unfed tank is about 2e-5 mol C/day for the whole tank, against 9.1e-3 of particle turnover in the pores. Hence the trap acts on particles formed on the surface.

**Surface O2 of a film like today's lit rock** (6.7 mol/m³/d on W), front contact only:

| σ | δ 0.5 mm | 0.76 mm | 1.0 mm | 5 mm |
|---|---|---|---|---|
| 150 | 0.16 | 0.13 | 0.11 | anoxic |

**Nitrate and ammonia, reference tank** (σ 150, anoxic nitrate-limited insides):

| case | nitrate removal | NH4 released inside (relocated) |
|---|---|---|
| all 14,027 rock insides | 4.4 µmol/L/day | 8.9 µmol/L/day |
| insides behind today's 977 water-touching rock cells | 0.31 | 0.62 |

Anoxic insides hold about 33 µmol/L of ammonium. The surface nitrifiers see about 2% of their capacity from it.

**Cost** (measured, loaded 4-core machine, 2 threads): 134 ms per step on the day-82 tank, of which transport is 2.7 ms. 11 strains are present in all 19,586 slots. Metabolism scales with slots: 33,613 slots means about 1.7× the step time.

## Appendix B: Every place that assumed "slot = one porous cell"

| place | file:line (before this plan) | what this plan does | task |
|---|---|---|---|
| numbering, `slot_xy`, `n_porous` | grid.rs:74, 83, 90 | `n_slots`, `cell_of`, `is_inside`; `slot_xy` refuses insides | 1 |
| `porous_pairs` | grid.rs:105 | unchanged (porous only); `inside_pairs` added | 1 |
| `water_faces`, `open_above` | grid.rs:122, 128 | 0 / false for insides | 1 |
| grid check | grid.rs:44 | also checks `inside_cells` | 1 |
| pore volumes | fields.rs:128 | surface/inside split, `crowd_m3` | 1 |
| `PoreFields::new` | fields.rs:108 | `n_slots` | 1 |
| world creation | world.rs:221-262 | sizes; insides get seawater, phosphate and silicate as rock | 1 |
| `check_shape` | world.rs:407 | `n_slots`, blocks from `n_slots` | 1 |
| cache sizes, block count | world.rs:472, 541, 697, 732 | `n_slots` | 1 |
| `seed_registry` | strain.rs:207 | `n_slots` | 1 |
| save / migrate | save.rs:14, 85, 97; migrate.rs | VERSION 3, upgrade, verdict note | 1 |
| `pore_pairs` | transport.rs:23 | kind porosity, sand flush at top, inside pairs | 2 |
| `surface_contacts` | transport.rs:65; flow.rs:200 `exposure` | front term for rock surfaces; insides none (`exposure` 0) | 2 |
| `landing_sites` | transport.rs:119 | unchanged (`open_above` false for insides) | 2 |
| `hydrolyse` | transport.rs:159 | unchanged | 2 |
| trap, sand mixing | new | `trap_with`, `mix_particles_with` | 2 |
| `at_slot`, `derive_light`, `strain_outputs` | light.rs:227; world.rs:493, 607 | `at_surface`; insides dark | 3 |
| densities in `block_sense`, `block` | world.rs:555-680 | `crowd_m3` | 4 |
| `surface_slots`, `attach_detach_with`, attach cache | dynamics.rs:46, 56; world.rs:697 | area weights; insides excluded | 4 |
| `spread` | dynamics.rs:86 | plus surface–inside creep | 4 |
| `place_live_rock` | strain.rs:256 | films both, dead material inside | 4 |
| `mutate`, `bury`, `split_strain` | dynamics.rs:139, 224; strain.rs:157 | unchanged (work per slot) | — |
| films | reef/src/serve/frame.rs:246 | `pore_c[..n_porous]` | 5 |
| light picture | frame.rs:269 | `surface_light` in porous cells | 5 |
| `/api/cell`, lens | reef/src/serve/inspect.rs:93, 59 | surface + inside; lens surface | 5 |
| strata | reef/src/experiment/strata.rs:72-220 | places | 5 |
| CLI count | reef/src/main.rs:402 | prints cells and slots | 5 |
| tests that assume slot = cell | transport.rs, dynamics.rs, light.rs, strain.rs, frame.rs:323, 444 | updated where they size by `n_porous` | 1–5 |
