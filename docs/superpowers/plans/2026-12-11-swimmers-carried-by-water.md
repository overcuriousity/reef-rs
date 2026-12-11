# Swimmers carried by the whole water: turbulence and depth: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** No animal is held in a pattern the model's flat view of the water makes: an animal
adrift is carried by the water's turbulence and by its flow in depth, as a real one would be, so
the copepod ring of 2026-12-10 cannot form, and no species added later inherits that trap.

**Architecture:** One shared module, `animal/drift.rs`, adds the two parts of the water an
animal adrift does not feel today. It reads both from the solved flow, so no new free number is
introduced except the turbulent Schmidt number. The two parts:
- a turbulent random step, from the eddy viscosity the solver already computes;
- being carried between the front and the rock layer, by the flow in depth and its turbulent
  exchange.

`move_animal` calls it for every free swimmer of every species. The species' rules do not change.
The current gains the eddy viscosity (save format 23).

**Tech Stack:** Rust workspace (`reef-core`, `reef`), postcard saves frozen per format in
`crates/reef-core/src/save/vN.rs`, release builds only.

**Spec:** No separate design. The owner asked for this plan on 2026-12-11; the decisions it
rests on are in "Owner decisions before execution" below, and each is marked as the owner's or
as the author's call. Read with it:
- `docs/superpowers/specs/2026-12-10-behaviour-rules-design.md` (the shared situation layer
  every species' rule builds on; this plan adds to its shared layer, section 1);
- `docs/superpowers/specs/2026-12-07-stage3-cast-design.md`, sections 1 and 6 (the species
  planned now and later).

## What was measured (2026-12-10, a copy of the live tank at day 12.00)

- **The ring:** 206 copepods swimming in the front layer, every one 14 to 18 environment cells
  from a centre near (31, 22), none inside.
- **The eddy:** steady, its tangential current rising from 0.003 m/s at 2 cells to 0.031 m/s at
  16. Tisbe swims at 0.002 m/s (`speed_swim`).
- **Why they stay on the circle:** the in-plane radial current, as the animals read it
  (`Current::band_vector` over `FRONT_SLABS`), is outward inside about 15 cells (+0.001 m/s) and
  inward beyond (−0.0002 m/s). The circle attracts from both sides.
- **The cost:** over 6 tank hours the 206 stayed on the circle, none reached a surface (so none
  could hide in a pool), the mean reserve fell from 2.5 % to 1.2 % of body carbon, and 11 died.
  That is about 0.3 % of the population a day, against natural adult deaths of about 4 % a day.
- **Why it shows now:** commit `338af10` (PR 33) samples the current at every sub-step, so
  swimmers follow streamlines closely enough to settle on the circle. Before, one sample per
  10 s step (a 30 cm jump at 0.03 m/s) scattered them.
- **The cause (inference, confirmed by Task 1):** the flat field an animal reads is the 3D flow
  averaged over its layer's slabs. Where it converges in the plane, the water leaves in depth, but
  the animal cannot follow it in depth. The solve has turbulence (a mixing-length eddy viscosity,
  `hydro::ns::viscosity`), but the current handed to the animals drops it, so nothing knocks them
  off the circle.

## Owner decisions before execution

- **D1, turbulence (recommended):** take the turbulent spread from the solved flow, diffusivity
  `K = (ν_eff − ν) / Sc_t` per slab cell, with `Sc_t = 0.7`. Source: Tominaga & Stathopoulos
  2007, Atmos. Environ. 41:8091, a review of turbulent Schmidt numbers of 0.2 to 1.3 in CFD; 0.7
  is the common default. Recalled; to be opened when the species file's entry is written.
  Alternative: one fixed `K` for the tank, an author's call. Rejected by the author: it would be a
  new free number unconnected to the flow.
- **D2, depth (recommended):** a free swimmer is carried between the front and the rock layer,
  both ways, by the mean depth flow at the boundary plus turbulent exchange across it. Never into
  or out of the back layer: the owner, 2026-12-09, closed the back layer to animals from the rock
  layer, and this keeps that.
- **D3 (not in this plan; ask):** whether swarm species may hold the front pane, as foragers do
  (`Forager::on_glass`). A front-layer copepod would then have a surface in reach everywhere.
  Tisbe does live on aquarium glass. It is a behaviour change of its own.
- **D4 (author's call, recorded):** no species rule changes here. Tisbe already swims down to a
  surface by day (`rule::tisbe`). Drift delivers it near one, and its existing rule takes over.
  A sense of "time adrift" is not added until a species' rule needs it (see "Species this
  anticipates").

## Global Constraints

- The full normal suite (`cargo test -p reef-core --release` plus `cargo test -p reef
  --release`) stays under 8 minutes. Normal tests are unit tests on tiny worlds, a few steps at
  most.
- Release builds and tests only.
- No simulation parameter is changed without the owner. `Sc_t` is new and enters only after D1
  is answered.
- Every move is deterministic on any thread count: random numbers come from
  `crate::rng::hash64(salt, id, step, k)` and `crate::rng::unit`, as the crawler's random turn
  does (`motion.rs`, `TURN_SALT`).
- Matter is untouched: drift only moves animals. The books must close as before
  (`World::drift_since` < 1e-12 in the tests that check it).
- The back layer stays closed to animals coming from the rock layer.
- The save format rises to 23 with a frozen `v22.rs` and an upgrade in `save::UPGRADES`, the way
  every earlier format was added. A migrated tank's flow is solved anew, as the upgrade to 15
  did (`hydro::solve_flow`).
- All work goes onto `stage3`, as the owner rules. Multi-day runs are on demand and run once
  (Task 5 only).

## Review Focus

1. **A swimmer next to rock, glass or sand** gets a turbulent step into a wall. Expected: it
   slides along the wall or stays, exactly as an advected swimmer does, and never ends inside
   rock. Pinned in Task 3, test `a_turbulent_step_into_rock_slides_or_stays`.
2. **Still water** (a tank with its pumps off, or `Current::still`). Expected: no turbulent step
   and no carried crossing; the animal moves only by its own swimming. Pinned in Task 3 and
   Task 4, tests `still_water_gives_no_turbulent_step` and
   `still_water_carries_nobody_across`.
3. **Holders, the face and the back layer.** An animal on a surface (`on_surface`), on the face
   (`on_face`), or in the back layer is never drifted and never carried across. Expected: a
   holder stays where it holds. Pinned in Task 4, test
   `holders_and_the_back_layer_are_never_carried`.
4. **A tank saved before format 23** loads with its current's eddy viscosity solved anew, not
   left at zero. Expected: drift works at once after a deploy. Pinned in Task 2, test
   `a_format_22_tank_gets_its_eddy_viscosity`.
5. **Thread count and repetition.** Expected: the same tank stepped twice, or on 1 and 2
   threads, ends with the same bytes. Pinned in Task 3, test
   `turbulent_steps_are_the_same_on_any_thread_count`.

---

### Task 1: The probe that shows the trap (on demand, not in the normal suite)

**Files:**
- Create: `crates/reef-core/tests/drift_probe.rs` (an `#[ignore]`d test)

**Interfaces:**
- Consumes: `reef_core::save::load`, `Current::band_vector`, `World::step`.
- Produces: the probe's printed numbers. Task 5 runs it again and compares against them.

- [ ] **Step 1: Write `drift_probe`.** It is `#[ignore]` and reads env `WORLD` (a tank file),
  `STEPS` (default 2160) and `LAYER` (`Front`/`Rock`, default `Front`). Printed every
  `STEPS / 6` steps:
  - **swimmers:** the count of free swimmers per layer (`!on_surface && !on_face`, swarm
    species);
  - **clumping:** the share of the layer's free swimmers in the densest 2 % of its open-water
    environment cells;
  - **trap:** the mean, over free swimmers, of the in-plane convergence `−(∂u/∂x + ∂v/∂y)` of
    `band_vector` at their cell (central differences over neighbouring open cells). Positive
    means they sit where the flat field converges;
  - **depth flow:** at the same cells, the mean depth velocity `v[2]` across the front/rock
    boundary (slabs 2 and 3, averaged). This confirms the inference that the water leaves in
    depth where the plane converges;
  - **adrift and fed:** the mean steps since a free swimmer last stood on a surface (tracked in
    the probe by id), and the mean reserve as a share of carbon.
- [ ] **Step 2: Run it once on the copy of the live tank used on 2026-12-10.** Copy it again
  from the server if it is gone, never touching the live file.

  Run: `WORLD=/home/svc-reef/anim-run/live-ring.reef cargo test -p reef-core --release --test drift_probe -- --ignored --nocapture`

  Expected:
  - clumping well above 0.02;
  - trap positive;
  - depth flow non-zero with the sign that takes water out of the converging plane (front to
    rock, `v[2] > 0`, if the front layer converges).

  Write the numbers into the ledger. If the depth flow is near zero where trap is positive, the
  cause is not the depth flow: stop, and report to the owner before Task 4.
- [ ] **Step 3: Commit** `tests/drift_probe.rs` with the message "drift probe: where free
  swimmers clump, and the water's depth flow there".

### Task 2: The current carries its eddy viscosity (format 23)

**Files:**
- Modify: `crates/reef-core/src/current.rs`:
  - `Current` gains `pub nu_t: Vec<f32>`, indexed as `v`: the turbulent part of the eddy
    viscosity, m²/s;
  - `still()` fills it with zeros;
  - new `pub fn band_nu_t(&self, slabs: Range<usize>, x: usize, y: usize) -> f32`, the
    thickness-weighted mean over the slabs, as `band_vector` weights.
- Modify: `crates/reef-core/src/hydro/ns.rs`: make `viscosity` `pub(crate)`.
- Modify: `crates/reef-core/src/hydro/mod.rs`: `to_slabs` also writes `nu_t`, from
  `viscosity(..) − p.nu`, averaged into slabs with the same `weights` as the vectors. A solid
  cell gets 0.
- Create: `crates/reef-core/src/save/v22.rs`, the world as format 22 stored it. Its frozen
  `Current { w, h, v }` has no `nu_t`. `upgrade()` solves the flow anew with
  `hydro::solve_flow(&world.flow_input(), &world.params.hydro, None)`, as `v14.rs` does.
- Modify: `crates/reef-core/src/save/mod.rs`: `VERSION` = 23, `pub mod v22;`, `(22,
  upgrade_v22_to_v23)` in `UPGRADES`, and the doc line "23: the current carries the turbulent
  eddy viscosity of its solve (2026-12-11, swimmers carried by the water)". The
  `format_23_is_refused` test becomes `format_24_is_refused`.
- Test: in `current.rs`, `hydro/mod.rs` and `save/mod.rs`.

**Interfaces:**
- Produces: `Current::band_nu_t(slabs, x, y) -> f32` (m²/s, ≥ 0); `Current.nu_t`.

- [ ] **Step 1: Write the failing tests.**
  - `a_solved_current_has_eddy_viscosity_in_its_jets` (`hydro/mod.rs`, on
    `testutil::small_world`'s flow input): every open cell has `nu_t ≥ 0`, the maximum is above
    `1e-6`, and a solid cell's `nu_t` is 0.
  - `still_water_has_no_eddy_viscosity`: `Current::still(4, 3).band_nu_t(FRONT_SLABS, 1, 1) ==
    0.0`.
  - `a_format_22_tank_gets_its_eddy_viscosity` (`save/mod.rs`): write a small world as
    `v22::World::from_world(w)` with `write_as(&path, 22, ..)`, then `load_noted`. Assert the
    notes end with `v22::NOTE`, `back.current.nu_t.len() == back.current.v.len()`, some
    `nu_t > 0`, and `drift_since < 1e-12`.
- [ ] **Step 2: Run them.**

  Run: `cargo test -p reef-core --release --lib eddy_viscosity`

  Expected: they fail to compile (no `nu_t`, no `band_nu_t`, no `v22`).
- [ ] **Step 3: Implement** the changes listed under Files. `NOTE` = "format 22 upgraded to 23:
  the current is solved anew and keeps its turbulent eddy viscosity; nothing else changes".
- [ ] **Step 4: Run the save tests, the hydro tests and both suites.**

  Run: `cargo test -p reef-core --release && cargo test -p reef --release`

  Expected: PASS. Pinned world hashes that change only because `Current` gained a field are
  re-pinned with a line in the changelog saying so. Any other hash change is a fault.
- [ ] **Step 5: Commit** with the message "The current carries the eddy viscosity of its solve
  (format 23)".

### Task 3: The turbulent step of a free swimmer

**Files:**
- Create: `crates/reef-core/src/animal/drift.rs` (`mod drift;` in `animal/mod.rs`)
- Modify: `crates/reef-core/src/animal/motion.rs`: in `move_animal`'s swimming branch, after
  the advection loop, one turbulent step, tried with the same slide tries `[(sx, sy), (sx, 0.0),
  (0.0, sy)]` through the same `ok` closure. Not for a crawler, not on the face, not in a jump
  step.

**Interfaces:**
- Consumes: `Current::band_nu_t`, `senses::current_of`'s slab choice (`FRONT_SLABS`,
  `ROCK_SLABS`, `BACK_SLABS` by `Layer3`).
- Produces:
  - `pub const SC_T: f64 = 0.7`, with its source in the doc comment;
  - `pub fn eddy_diffusivity(w: &World, layer: Layer3, ex: usize, ey: usize) -> f64`, equal to
    `band_nu_t / SC_T`, in m²/s;
  - `pub fn turbulent_step(w: &World, g: &Animal, dt_s: f64) -> (f64, f64)`, in fine cells:
    two independent normal draws with standard deviation `sqrt(2 K dt_s) / FINE_M`. The draws
    use Box–Muller on `rng::unit(rng::hash64(DRIFT_SALT, g.id, w.step, k))`, `k` = 0 and 1, so
    the result does not depend on the thread count;
  - `const DRIFT_SALT: u64` (a new constant, distinct from every salt in the crate).

- [ ] **Step 1: Write the failing tests** (in `drift.rs` and `motion.rs`).
  - `still_water_gives_no_turbulent_step`: `turbulent_step` in `Current::still` returns `(0.0,
    0.0)`.
  - `the_spread_matches_the_diffusivity`: uniform `nu_t = 7e-5` (so `K = 1e-4`) and `v = 0`,
    over 2,000 ids. The mean square displacement per axis is within 10 % of `2 K dt / FINE_M²`,
    and the mean is within 3 standard errors of 0.
  - `a_ring_does_not_hold_a_turbulent_swimmer`: a built current with in-plane flow converging on
    a circle of radius 10 cells (radial `−0.002 × (r − 10) / 10` m/s, no depth flow), and 64
    swimmers on the circle. With `nu_t = 0`, after 100 `move_animal` steps with neutral outputs,
    every radius is within 1 cell of 10. With `nu_t = 7e-5`, the radii's standard deviation
    exceeds 3 cells.
  - `a_turbulent_step_into_rock_slides_or_stays`: a swimmer one fine cell from rock (use
    `senses::tests::above_rock`) with `K = 1e-3` over 200 steps never stands in
    `Spot::Solid`/`Spot::Coral`.
  - `turbulent_steps_are_the_same_on_any_thread_count`: a small world with swimmers stepped
    20 steps on 1 thread and on 2 threads gives `to_bytes()` equal.
- [ ] **Step 2: Run them.**

  Run: `cargo test -p reef-core --release --lib drift`

  Expected: fail to compile (no `drift` module).
- [ ] **Step 3: Implement** `drift.rs` and the call in `move_animal`.
- [ ] **Step 4: Run both suites.**

  Run: `cargo test -p reef-core --release && cargo test -p reef --release`

  Expected: PASS. Existing swimmer tests that pin an exact position after a step in moving
  water (e.g. `high_flow_swimmer_slides_along_left_wall_and_resamples_current`) set `nu_t = 0`
  in their built current. That keeps what they test; record it in the ledger. Note the suites'
  wall time against 8 minutes.
- [ ] **Step 5: Commit** with the message "Free swimmers take a turbulent step from the solved
  flow's eddy viscosity".

### Task 4: Carried between the front and the rock layer

**Files:**
- Modify: `crates/reef-core/src/animal/drift.rs`
- Modify: `crates/reef-core/src/animal/motion.rs`: in `move_animal`, after `cross_depth` and
  only if the animal did not ask to cross, `carried_across` decides. A carried animal keeps x
  and y, takes the other layer, and stays free (`on_surface = false`, `on_face = false`).

**Interfaces:**
- Consumes: `eddy_diffusivity` (Task 3); `Current::at` for slabs 2 (front, last) and 3 (rock,
  first); `WorldConfig::layer_depth_m`; `senses::spot_at`.
- Produces: `pub fn carried_across(w: &World, g: &Animal, dt_s: f64) -> Option<Layer3>`.
  - `None` for a holder, an animal on the face, any animal in the back layer, and a crossing
    whose landing cell in the other layer is not `Spot::Water`.
  - The boundary velocity is `w_b` = the mean of `v[2]` of slabs 2 and 3 at the animal's cell,
    positive toward the back.
  - From the front layer toward the rock: rate `λ = max(0, w_b) / h_front + K / h_front²`.
    From the rock layer toward the front: `λ = max(0, −w_b) / h_rock + K / h_rock²`.
    `h` = `layer_depth_m`; `K` = the mean of `eddy_diffusivity` in both layers at the cell.
  - Carried with chance `1 − exp(−λ dt_s)`, drawn from `rng::unit(rng::hash64(DRIFT_SALT,
    g.id, w.step, 2))`.

- [ ] **Step 1: Write the failing tests.**
  - `still_water_carries_nobody_across`: `Current::still`, 1,000 steps, no crossing.
  - `the_depth_flow_carries_front_swimmers_into_the_rock_layer`: `v[2] = 0.001` m/s in slabs 2
    and 3, `nu_t = 0`, one open column. Over 4,000 ids for one step, the carried share is within
    10 % of `1 − exp(−0.001 / h_front × DT_S)`, and none goes from the rock layer to the front.
  - `holders_and_the_back_layer_are_never_carried`: the same current. An animal with
    `on_surface`, one with `on_face`, and one in `Layer3::Back` are never carried over 1,000
    steps.
  - `nobody_is_carried_into_rock`: a front swimmer whose cell is rock in the rock layer is never
    carried.
  - `carried_crossing_conserves_the_books`: a small world with swimmers, 20 steps with depth
    flow, `drift_since < 1e-12`.
- [ ] **Step 2: Run them.**

  Run: `cargo test -p reef-core --release --lib carried`

  Expected: fail to compile (no `carried_across`).
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run both suites.**

  Run: `cargo test -p reef-core --release && cargo test -p reef --release`

  Expected: PASS, under 8 minutes.
- [ ] **Step 5: Commit** with the message "Free swimmers are carried between the front and the
  rock layer by the depth flow and its turbulence".

### Task 5: Acceptance on the live tank's copy (on demand, once), and the record

**Files:**
- Modify: `docs/params-changelog.md`: an entry for `SC_T` with its source, the format 23
  change, what the probe measured before and after, and the re-pinned hashes.
- Modify: `docs/superpowers/specs/2026-12-10-behaviour-rules-design.md`, section 1 (the shared
  layer): one paragraph, "Carried by the water". Every free swimmer of every species takes the
  water's turbulent step and is carried between the front and the rock layer. A species' rule
  decides only its own swimming.

- [ ] **Step 1: Migrate a fresh copy of the live tank** to format 23 with the new binary
  (`reef migrate … --settle-days 0`). Then run Task 1's probe on it for 2,160 steps, and once
  more for 8,640 steps (one tank day, on demand).

  Expected, against Task 1's numbers:
  - clumping falls to within a factor 2 of 0.02;
  - no circle holds swimmers: the probe's map shows no ring;
  - the mean steps adrift fall;
  - the share of free swimmers that reach a surface within the run rises above zero;
  - the books close.

  If clumping stays high, stop and report the numbers to the owner. Do not tune `SC_T`.
- [ ] **Step 2: Record and commit** the changelog and design amendment with the numbers. Push
  to `stage3`. Deploy only when the owner asks.

## Species this anticipates

Drift sits below every species' rule, so a species gets it by being a free swimmer. Nothing
per species is needed for the physics.

| Species (status) | Free in open water | What this plan gives it | Left to its own rule or design |
|---|---|---|---|
| Tisbe copepod (built) | at night by its rise; by day when let go | out of eddies, back near surfaces, where its existing "swim down by day" settles it | D3 (holding the front pane) |
| Trochus (built) | only when it lets go of the face or glass | the same; it falls back to a surface sooner | none |
| Amphipod, *Elasmopus* (stage 3, planned) | night swimming, as gammarids do | carried like Tisbe, but it swims faster, so it can make way in weak current | when to swim and when to return; a "time adrift" sense if its rule needs one (D4) |
| Bristle worm, *Capitella* (stage 3, planned) | rarely; lives in rock insides and sand | when dislodged, drift returns it to a surface | none |
| Sponge, Aiptasia (stage 3, sessile) | never as animals; Aiptasia's split-off pieces drift | its pieces should drift as coral pieces do (`coral::drift::carry`, already 3D). Turbulence for pieces is a follow-up, not this plan | the follow-up, if wanted |
| Rubble crab, fireworm, mantis shrimp, *Berghia*, stars, brittle stars, *Stomatella*, chitons, nassarius, hermit crab (later) | crawlers; free only if knocked off | drift brings them down; they are not trapped | none |
| Cleaner and pistol shrimp (later) | brief swims | as the amphipod | their rules |
| Mysid shrimp, or other demersal plankton (might come) | yes, much of the time | the same physics as Tisbe | rheotaxis (holding station against the current) through the existing `SIN_CURRENT` senses |
| Larvae (trochus cohorts, coral larvae) | as counts in the water, not as animals | unaffected: counts are well mixed | if larvae are ever simulated as individuals, they are free swimmers and get this at once |
| Clownfish (stage 4) | always, but swims far faster than the current | turbulence is a small push against its own speed | station-keeping and rheotaxis in its rule or net |

Two senses were considered and left out until a rule needs them: time adrift, and whether the
animal can make way against the local current (`speed_swim` against `SIN_CURRENT`). Both belong
to the shared situation layer of the behaviour-rules design when they come.
