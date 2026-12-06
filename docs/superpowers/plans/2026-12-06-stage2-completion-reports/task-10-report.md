# Task 10 report: plumes from corals

Worktree: /home/user01/Projekte/reef-rs/.claude/worktrees/agent-a325c3ce221a7ec8e, branch
`worktree-agent-a325c3ce221a7ec8e`. The worktree had been created at e361680; I reset it to fb06b6c
(the coordinator fast-forwarded it as well) before I read or edited anything.

Commit: a36a36f "Plumes from corals: ..."

## What was built

- `crates/reef-core/src/plume.rs` (new):
  - `PLUME_FIELDS` (O2, DIC, Alk, Ca, TAN, NO3, PO4, DomLC, DomLN, DomLP), `N_PLUME`, `plume_index`.
  - `Plume { w, h, diff: Vec<f32>, own: Vec<Own> }`, indexed `((band*h + y)*w + x)*N_PLUME + k`,
    band 0 = rock slabs, 1 = front slabs. `at(layer, x, y, field)`, `excess(layer, x, y, except: Option<colony id>)`,
    `fits(w, h)`, `is_empty()`.
  - `Own { colony, cells: Vec<(band cell, [f32; N_PLUME])> }`: each colony's own share at the cells
    it filled when the plume was worked out, plus their 4 neighbours, stored sparsely. A patch of
    colony A reads `diff − own_A`.
  - `Exchange { colony, per_s }`, `ColonyPlace { colony, layer, cells }` (environment cells),
    `Geometry { rock, front, depth_m, overflow, spread_m2_s }`.
  - `PlumeDay { secs, sums }`: the day's running sums per colony id (saved), with `add` and `exchanges`.
  - `compute_plume(current, geometry, colonies, exchange, seed) -> Plume`: 128 tracer points per
    colony, released uniformly in its cells and across its layer's depth, moved by the current
    plus a uniform random step of variance `2·spread·dt` per axis (step at most half a cell with
    the current, at most 0.5 s), until they have travelled one tank length, or for at most the
    time to cross the tank at 1 cm/s, or until they reach the overflow (back slabs, within one
    cell). Residence time per band cell over the band cell's volume, divided by the number of
    points, is the excess per 1 mol/s. Per-point random streams are SplitMix64 seeded by
    `hash64(seed ^ SALT, colony id, point, 0)`. Colonies run in parallel (rayon) and are summed
    in a fixed order.
  - `over_pool(conc, excess)`: pool + excess, never below 0.
- `World` gains three saved fields after `corals`: `plumes: bool` (true from `World::create` and
  from the 7→8 upgrade), `plume: Plume`, `plume_day: PlumeDay` (the last saved field).
- `coral_step` adds each living colony's `d_pool` to the day's sums and counts the seconds,
  only when `plumes` is on.
- At `FLOW_AT`, `end_corals_day` calls `end_plume_day`: with `plumes` on and a living colony that
  exchanged something today, it computes and stores the plume; otherwise the plume becomes
  empty. With `plumes` off it does nothing, and the sums are not counted either. The day's sums
  are reset. If the plume changed, the cache is dropped so the films' contacts are rebuilt.
- Readers: `patch_envs` gives each patch `over_pool(pool, plume.excess(layer, cell, Some(own id)))`.
  The films get a per-contact excess in the cache (`Cache.contact_excess`, `World::film_excess`):
  the mean of the plume over the slot's faces to open water in its own layer, and for a rock
  cell of the slice also its face to the front layer's water. `transport::exchange_with_plume`
  exchanges against `max(pool + excess, 0)` and books every flux against the pool;
  `exchange_with` is now that function with no excess, and gives the same results as before.
- Parameter `plume.spread_m2_s = 1e-4` (new `[plume]` section, `PlumeParams`, validated as
  not negative), changelog entry appended.
- `save/v7.rs`: freezes `Params` of format 7 (today's eight sections without `plume`). The upgrade
  sets `plume.spread_m2_s` to the frozen 1e-4, `plumes` to true, and the plume and the day's sums
  to empty. `NOTE` names the plumes.
- `crates/reef/src/hatch/side_world.rs` (not on my file list; the brief needs it): `side_world_of`
  sets `world.plumes = false`; the existing test asserts it.

## Rulings (where I departed from the brief)

1. **The switch is `World.plumes`, not `WorldConfig.plumes`.** `WorldConfig` is built with struct
   literals in about 30 places, among them `serve/keeper.rs` and `serve/frame.rs` (owned by Task
   12), and the format 7 snapshot reuses `WorldConfig`. A field there would have touched Task 12's
   files and meant freezing `WorldConfig` too. The spec only asks that "a world carries a switch".
   If this is wrong, moving the field means editing those literals.
2. **The parameter needs a frozen `v7::Params`.** Format 7 reused today's `Params`, so the new
   `[plume]` section would have made format 7 files unreadable. Only the top-level struct is
   frozen; the eight sections are reused.
3. **A colony's own share is stored sparsely at its cells and their 4 neighbours** when the plume
   is worked out. A cell the colony grows into further away later that day sees its own plume
   there until the next day's end. This is small, since growth within a day stays at the edge.
4. **Films read the plume at the water beside them.** Tracers never enter rock or sand, so the
   plume at a solid cell is always 0. A film slot meets the mean of its open faces, as described
   above. The back layer's faces are not counted (no plume is kept there).
5. **Mean over the day** = the day's sum divided by the seconds of coral steps counted that day
   (normally the whole day). A colony that existed for only part of a day is therefore
   under-weighted. A world with corals but nothing counted (for example corals added on the last
   step) gets no plume.
6. **When all corals are dead at the day's end, the plume becomes empty** rather than staying
   from the day before. The spec's "nothing changes" is read as "nothing is computed"; a plume
   from dead corals should not last.
7. Tests and implementation were written together. For RED, I stubbed `compute_plume` to return
   an empty plume: 6 of 7 plume tests failed (the day-sum test does not use it). Then I restored
   the real function.

## Tests

New, all passing:
- plume.rs: `water_downstream_of_a_coral_differs_from_water_upstream`, `the_plume_scales_with_what_the_coral_gave`,
  `a_colony_does_not_meet_its_own_plume`, `it_never_makes_a_concentration_negative`,
  `it_is_the_same_every_time` (1 and 4 threads, and another seed differs), `points_leave_through_the_overflow`,
  `the_day_sums_give_the_mean_per_second`; `long_plume_of_the_reference_tank_is_timed` (`#[ignore]`, NOT RUN).
- transport.rs: `films_meet_it` (a contact that fully equilibrates ends at pool + diff, PO4 is
  clamped at 0, the books close, and with a zero excess the result equals `exchange_with` exactly).
- world.rs `tests::plumes`: `an_aquarium_with_corals_has_a_plume_after_its_day` (computed once at
  the day's last step, saved, sums reset), `no_corals_no_plume` (no compute call; dead corals
  clear yesterday's plume), `off_in_the_hatchery` (`step_corals_only` across the day's end with
  `plumes` off: empty, nothing counted, no call), `a_colony_does_not_meet_its_own_plume`
  (patch level), `films_meet_it` (cache level), `it_never_makes_a_concentration_negative`,
  `the_books_do_not_notice` (30 steps with a strong plume, drift < 1e-12 with and without, and the
  pool differs), `a_saved_tank_ends_its_day_as_an_unbroken_run`, `a_plume_that_does_not_fit_is_refused`.
- "compute_plume not called" is checked with a test-only thread-local call counter in plume.rs.
- The pinned step tests (`the_step_is_unchanged_by_the_review_fixes`, `the_daytime_step_is_unchanged`)
  keep their constants: `bytes_without_corals` now also strips the plume fields and `params.plume`.
  This shows that a tank without corals steps exactly as before.

RED: `cargo test -p reef-core --release --lib plume::` with `compute_plume` stubbed:
`test result: FAILED. 1 passed; 6 failed; 1 ignored`.
GREEN: `cargo test -p reef-core --release --lib plume` → `test result: ok. 16 passed; 0 failed; 1 ignored`.

Both suites before the commit:
- `cargo test -p reef-core --release`: lib `ok. 505 passed; 0 failed; 10 ignored` (11.7 s); the others ok.
- `cargo test -p reef --release`: `ok. 294 passed; 0 failed; 6 ignored`, then 2, 30, 2, 8, 10, 1, 45 passed, all ok.
- Wall time of both suites together: about 2.5 min (1m21 for the first full run including the
  build, 1m10 for reef). This machine was loaded by the parallel agents' builds.
- Clippy: none of its warnings comes from this change. Only plume.rs was run through rustfmt; the
  repository is not fmt-clean overall, and formatting world.rs would have touched other tasks' lines.

A first full run found one bug, fixed before the commit: at the day's end
`plume_changed || (… && skeleton_to_rock())` short-circuited, so dead skeleton did not become rock
on days the plume changed. Both are now evaluated.

Sanity check of size (printed once and then removed): in the smallest tank with three naive
frags at night, the largest O2 excess is 3.6e-5 mol/m³ against a pool of 0.21 (0.02 %), and TAN
1.1e-10 against 6.6e-10.

## Not run (for the controller)

- `long_plume_of_the_reference_tank_is_timed` (`#[ignore]`; the brief's Step 4 bench, which must
  print under 1,000 ms): `cargo test -p reef-core --release long_plume_of_the_reference_tank_is_timed -- --ignored --nocapture`.
  It also computes the reference tank's current (about 2.4 s) before timing the plume. If it is
  too slow, the knobs are `POINTS` (128) and `DT_MAX_S` in plume.rs.

## Concerns

- The bench has not been run, so the 1 s budget is unverified. Estimate: about 50 × 128 points ×
  ~430 sub-steps on 12 threads should be well under a second.
- `step_corals_only`'s doc comment still mentions `corals.flow_stale` (stale since Task 3; not mine).
- world.rs is large (now about 6,300 lines); the plume tests sit in a `tests::plumes` submodule.
- The report could not be written to the shared checkout (this agent is isolated to its worktree);
  it is at the same relative path inside the worktree.
