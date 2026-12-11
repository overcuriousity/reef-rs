# Stage 3, patch 3a: bristle worms in rock and sand, and the stand-in removed Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A deposit-feeding bristle worm (*Capitella* sp.) lives as pools in every rock inside and
sand slot and as about 1 % single animals on surfaces; it swallows detritus with its microbes; the
grazer strains' stand-in death is removed everywhere (owner, 2026-12-11).

**Architecture:** The copepods' pools gain a second reach, `Burrow`: sites without fine cells in
rock insides and sand, joined by the pairs transport already uses; a burrow pool breathes and gives
off in its slot's pore water. A species flag makes grazing non-selective (deposit feeding). The
worm is a new rule species with its own file; seeding becomes one function for every swarm
species and also gives a migrated tank a few worms; the stand-in death is deleted from the code.

**Tech Stack:** Rust workspace (`reef-core`, `reef`), postcard saves frozen per format in
`crates/reef-core/src/save/vN.rs`, the page in `crates/reef/client/js/`, release builds only.

**Spec:** `docs/superpowers/specs/2026-12-11-stage3-patch3-detritus-loop-design.md` (read it
first), with `docs/superpowers/specs/2026-12-10-copepod-pools-design.md` (pools) and
`docs/superpowers/specs/2026-12-10-behaviour-rules-design.md` (rules). Literature notes for the
species file: `docs/tasks/2026-12-11-capitella-sources.md`.

## Global Constraints

- Build and test in release only: `cargo test -p reef-core --release`, `cargo test -p reef --release`.
- Both normal suites together under 8 minutes; unit tests on tiny worlds, a few steps; no test runs
  a tank day.
- Every species number is `{ value, unit, source }`; a source not opened is an "assumption".
  Every new number gets its `docs/params-changelog.md` entry before any run uses it.
- The books close (C, N, P, O, Si, Ca) through every new path; a run is the same at any thread
  count.
- Tisbe and the trochus behave exactly as before: their pools, sites, pairs and rules do not
  change.
- Save format 23 → 24; a format-23 tank upgrades with a few worms (1 % of a new tank's density)
  and no amphipods (owner, 2026-12-11). The wire protocol stays 11 unless a task changes a
  message's shape.
- Commit messages end with the session's attribution lines; no model names in commits or code.

## Review Focus

- A worm pool in deep sand whose pore water is nearly anoxic: oxygen must never go negative, the
  worms suffer `o2_min` stress instead (Task 3 test `a_burrow_pool_never_takes_more_oxygen_than_its_pore_water_holds`).
- A rock cell turned to rock by dead skeleton, or a slot renumbered (`turn_to_rock`): burrow pools
  must follow their slots or be returned to the water with their matter, as surface pools are
  (Task 2 test `burrow_pools_survive_a_renumbering_with_their_matter`).
- A format-23 tank with almost no pore particles left: the migration's worms are capped at half
  of them, never more, and the books close (Task 6 test
  `migration_seeds_few_worms_and_never_more_than_half_the_dead_material`).
- A tank with no worms and no glass walker: grazer strains have no crowding death anywhere and
  the step stays finite and balanced (Task 7 test `grazers_have_no_crowding_death_anywhere`).
- A front-layer rock inside or sand slot: burrow sites and pairs exist in both layers, never
  across the front and rock layers except where surface pools already cross (Task 2 test
  `burrow_pairs_stay_within_their_layer`).

---

### Task 1: Deposit feeding

**Files:**
- Modify: `crates/reef-core/src/animal/species.rs` (`AnimalDef`, `AnimalFile`)
- Modify: `crates/reef-core/src/animal/body.rs` (`reachable_c`, `graze_heads`)
- Test: in `body.rs`'s tests

**Interfaces:**
- Produces: `AnimalDef::deposit: bool` (file key `deposit = true`, default false);
  `reachable_c(w, cache, slot, diet, spare_attached: bool) -> Vec<(usize, f64)>`; `graze_heads`
  and `graze_slot_scaled` pass `!def.deposit` as `spare_attached`. Every existing caller passes
  `true` (senses included), so Tisbe and the trochus are unchanged.

- [ ] **Step 1: Write the failing tests** `a_deposit_feeder_takes_attached_strains` (a tiny
  world slot whose only strain has attach wish 1.0: a Tisbe-like def takes 0, the same def with
  `deposit = true` takes > 0) and `a_deposit_feeder_keeps_the_refuge` (with
  `deposit = true` the reachable carbon equals biomass × open share, open share as today from
  `graze_refuge`).
- [ ] **Step 2: Run** `cargo test -p reef-core --release deposit_feeder` — expect both to fail
  (field missing).
- [ ] **Step 3: Implement** the field (serde default false, `deny_unknown_fields` kept) and the
  parameter. With `spare_attached = false` the attach factor is 1.0 for every strain.
- [ ] **Step 4: Run** the two tests and `cargo test -p reef-core --release animal::` — all pass.
- [ ] **Step 5: Commit** "Deposit feeders swallow the film with what holds on to it".

### Task 2: Burrow sites and their pairs

**Files:**
- Modify: `crates/reef-core/src/animal/species.rs` (`PoolDef`)
- Modify: `crates/reef-core/src/world.rs` (`PoolSite`, `Cache`, `pool_sites`, `sync_pools`,
  `pools_turn_with_o2` step 2)
- Test: `world.rs` tests

**Interfaces:**
- Produces: `pub enum Reach { Surface, Burrow }` in `species.rs` (serde, default `Surface`),
  `PoolDef::reach: Reach`; `PoolSite::burrow: bool` (true for a site with no fine cells that is a
  rock inside or a sand slot without a surface site); `Cache::burrow_pairs: Vec<(u32, u32)>`
  (slot pairs, sorted, deduplicated). `World::pool_sites()` returns
  `(Vec<PoolSite>, Vec<(u32,u32)>, Vec<(u32,u32)>)` (sites, surface pairs, burrow pairs) and
  adds burrow sites only while some species has `Reach::Burrow`.
- Pairs of a burrow species: surface pairs ∪ burrow pairs. Burrow pairs: each rock inside with
  its own surface slot (as `creep_pairs`), each rock inside with the insides of the 4-adjacent rock
  cells of its layer, each sand slot with its 4-adjacent sand slots of its layer (as
  `sand_mix_pairs`).
- `sync_pools`: a `Surface` species gets pools only at sites with cells (unchanged); a `Burrow`
  species at every site, and its pools at burrow sites are kept when empty while the site exists.

- [ ] **Step 1: Write the failing tests** on `testutil::small_world` with a test-only def
  (Tisbe's file with `reach = "Burrow"` in `[pool]`): `burrow_sites_cover_every_inside_and_sand_slot`
  (the set of burrow sites ∪ surface sites of the rock and sand of both layers = every rock inside
  and every sand slot plus today's surface sites); `burrow_pairs_stay_within_their_layer`;
  `a_surface_species_has_no_pool_at_a_burrow_site` (Tisbe's pools are the same list as before the
  change); `burrow_pools_survive_a_renumbering_with_their_matter` (after `turn_to_rock` of one
  cell the total C of pools + open water + pores is unchanged to 1e-12 relative).
- [ ] **Step 2: Run** `cargo test -p reef-core --release burrow` — fail.
- [ ] **Step 3: Implement.** The renumbering keeps a burrow pool whose slot survives and returns
  one whose slot went to the open water's particles, as `sync_pools` does today.
- [ ] **Step 4: Run** the new tests and the whole `cargo test -p reef-core --release pool` —
  pass; `world::tests::the_step_is_unchanged_by_the_review_fixes` and
  `the_daytime_step_is_unchanged` still pass unchanged (no species has `Burrow` yet).
- [ ] **Step 5: Commit** "Pools may reach into rock insides and sand (burrow sites)".

### Task 3: A burrow pool lives in pore water

**Files:**
- Modify: `crates/reef-core/src/world.rs` (`pools_turn_with_o2`, step 1)
- Test: `world.rs` tests

**Interfaces:**
- Consumes: `PoolDef::reach` (Task 2), `reachable_c(.., spare_attached)` (Task 1).
- A pool of a `Burrow` species steps its body with `AnimalEnv { conc: the slot's pore
  concentrations, slot: Some(slot) }` (surface sites included: worms live in the sediment's pore
  water, an author's call in the design). Its oxygen share is
  `min(1, coral.uptake_share × pore O2 of the slot / o2 the pool would ask)`, the ask estimated as
  `body_step_with` estimates it, so a pool never takes more than `coral.uptake_share` of its
  slot's oxygen in a coral step. `Surface` pools are unchanged.

- [ ] **Step 1: Write the failing tests:** `a_burrow_pool_breathes_and_gives_off_in_its_pore_water`
  (one burrow pool in a rock inside: after one coral step the slot's pore O2 fell, its TAN and
  PomC rose, the open water unchanged except by transport, which the test disables by stepping
  `pools_turn` alone); `a_burrow_pool_never_takes_more_oxygen_than_its_pore_water_holds` (pore O2
  set to 1e-6 mol/m³, a pool of 1e6 heads: pore O2 after ≥ (1 − uptake_share) × before, ≥ 0);
  `the_books_close_through_a_burrow_pool` (`Ledger` drift ≤ 1e-12 relative after 6 coral steps).
- [ ] **Step 2: Run** `cargo test -p reef-core --release burrow_pool` — fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the tests and `cargo test -p reef-core --release pool` — pass.
- [ ] **Step 5: Commit** "A burrow pool breathes and gives off in its slot's pore water".

### Task 4: The bristle worm's species file and rule

**Files:**
- Create: `crates/reef-core/animals/capitella/species.toml`, `crates/reef-core/animals/capitella/sheet.toml`
- Modify: `crates/reef-core/src/animal/species.rs` (`built_in_animals`: three files, order
  tisbe, trochus, capitella)
- Modify: `crates/reef-core/src/animal/rule.rs` (`Rule::Capitella`, `fn capitella`, its dial
  constants and `dial_names`)
- Modify: `docs/params-changelog.md` ("2026-12-11: bristle worm parameters frozen")
- Test: `species.rs` and `rule.rs` tests

**Interfaces:**
- Consumes: `deposit` (Task 1), `Reach::Burrow` (Task 2).
- Produces: species `capitella`, `latin = "Capitella sp."`, `plan = "Swarm"`,
  `rule = "Capitella"`, `represents = 1`, `deposit = true`, `[pool] reach = "Burrow"`; dials in
  this order: `night_light`, `food_half`, `turn_most`, `light_shun`, `breed_reserve`
  (`light_shun`: the light above which a worm outside turns away from the light's gradient and
  crawls down, in `ln(1 + PAR/100)`).
- The file's numbers come from `docs/tasks/2026-12-11-capitella-sources.md`; where a number is
  not there it is an "assumption" with its reasoning. The diet names the abilities `AerobicHet`,
  `Denit`, `AmmOx`, `NitOx`, `Photo`, `Shell`, `Graze` (weight ≥ 0.5: worms replace the
  stand-in) and `Particles`, `KeeperFood`. `emerge_per_day`, `hide_per_day`, `night_emerge` and
  `diffuse_per_day` are derived as Tisbe's (copepod pools design 2) for about 1 % outside by day
  (owner, 2026-12-11), each derivation in the changelog; `speed_swim = 0` and `sink_speed` > 0
  (it does not swim).
- The rule (`fn capitella`) writes `S_OUT` as Tisbe's: on a surface it crawls slowly after the
  taste of food (search by staying with `food_half` and `turn_most`, as Tisbe), turns down the
  light gradient when light exceeds `light_shun`, never swims or rises, breeds at
  `breed_reserve`, jumps nothing; off every surface it lets go (it sinks by `sink_speed`). Every
  branch cites its source or says "author's call".

- [ ] **Step 1: Write the failing tests:** `capitella_loads_and_validates` (name, plan, deposit,
  reach Burrow, five dials by name, every number positive where a rate, diet holds `Graze` with
  weight ≥ 0.5); `built_in_animals_are_tisbe_trochus_capitella`;
  `capitella_crawls_slowly_and_turns_in_food`; `capitella_turns_down_from_light`;
  `capitella_never_swims_up`; `each_capitella_dial_moves_its_behaviour` (as Tisbe's test).
- [ ] **Step 2: Run** `cargo test -p reef-core --release capitella` — fail.
- [ ] **Step 3: Write the files and the rule;** the changelog entry before anything runs on them.
- [ ] **Step 4: Run** `cargo test -p reef-core --release` — pass. Tests that list the built-in
  species (`trochus_loads_as_a_forager` and the like) are updated to the three names, nothing
  else.
- [ ] **Step 5: Commit** "The bristle worm, Capitella sp.: species file, sheet and rule".

### Task 5: Worm pools eat where the stand-in was

**Files:** Test only: `world.rs` tests.

**Interfaces:** Consumes Tasks 1–4.

- [ ] **Step 1: Write the test** `worm_pools_eat_grazer_strains_in_insides_and_deep_sand`: on
  `small_world` with grazer strain biomass placed in one rock inside and one deep sand slot and a
  worm pool of 100 adult heads in each, one coral step of `pools_turn` lowers that strain's
  biomass in both slots by more than its own growth over the step (step the strain with the
  pool empty for the comparison).
- [ ] **Step 2: Run** it — it passes if Tasks 1–4 are right; if it fails, fix the cause there,
  not the test.
- [ ] **Step 3: Commit** "Worms eat the grazer strains in rock insides and deep sand".

### Task 6: Seeding every swarm species; format 24

**Files:**
- Modify: `crates/reef-core/src/params.rs` (`AnimalParams::worms_per_l_rock`, validation, the
  NaN test table)
- Modify: `crates/reef-core/src/world.rs` (`seed_copepods` → `seed_swarms`, callers)
- Create: `crates/reef-core/src/save/v23.rs` (format 23 frozen: `AnimalParams` without
  `worms_per_l_rock`, upgrade sets it to 0.0 so the tank gets no worms; `NOTE`)
- Modify: `crates/reef-core/src/save/mod.rs` (`VERSION = 24`, the upgrade table, the doc line)
- Modify: `crates/reef-core/params/default.toml` (`worms_per_l_rock` beside
  `copepods_per_l_rock`, annotated as it is) and `docs/params-changelog.md`
- Test: `world.rs`, `save/mod.rs` tests

**Interfaces:**
- Produces: `pub const MIGRATED_WORM_SHARE: f64 = 0.01` in `world.rs` (author's call, owner's
  "a small amount", 2026-12-11) and `World::seed_worms_share(&mut self, share: f64)` used by the
  v23 upgrade (worms only, at `share` of the new tank's count, paid as `seed_swarms` pays).
- Produces: `World::seed_swarms(&mut self)`: for every swarm species with a pool and a density
  (`copepods_per_l_rock` for `tisbe`, `worms_per_l_rock` for `capitella`) in species order, the
  real count × rock litres into its pools in equal shares as adults with a quarter of their
  reserve; `Surface` species into the rock layer's rock surface slots (else sand) as today,
  `Burrow` species into the rock layer's rock insides and sand slots. The total of all species is
  paid from the pore particles in proportion to each slot's, never more than half of them: if
  the sum asks more, every species is scaled by the same factor.
- `worms_per_l_rock`: from the sources file's densities, or an author's call with its reason, in
  the changelog before any run.

- [ ] **Step 1: Write the failing tests:** `seeding_pays_every_swarm_from_dead_material` (total
  C/N/P before = after, worms in insides and sand only); `seeding_scales_all_species_alike_when_dead_material_is_short`;
  `format_23_upgrades_with_a_few_worms` (a format-23 file loads, its notes end with `v23::NOTE`,
  capitella heads in pools = `MIGRATED_WORM_SHARE` × `worms_per_l_rock` × rock litres to 1e-9
  relative, no single worm, books closed, every other byte of state as before but the pore
  particles that paid); `migration_seeds_few_worms_and_never_more_than_half_the_dead_material`.
- [ ] **Step 2: Run** them — fail.
- [ ] **Step 3: Implement;** re-pin `the_step_is_unchanged_by_the_review_fixes` and
  `the_daytime_step_is_unchanged` with a comment saying why (the parameter's bytes and the worms
  the small world now seeds), as the format-23 entry did. `v23::World::upgrade` builds the
  program's world and calls `seed_worms_share(MIGRATED_WORM_SHARE)`; `v23::NOTE` says so.
- [ ] **Step 4: Run** both suites — pass; note the time.
- [ ] **Step 5: Commit** "Live rock brings bristle worms; format 24".

### Task 7: The stand-in death is removed

**Files:**
- Modify: `crates/reef-core/src/metabolism.rs` (delete `CellEnv::stand_in` and the crowding term;
  delete or rewrite the tests that pinned it: `every_budget...` helpers lose the field)
- Modify: `crates/reef-core/src/world.rs` (delete `Cache::stand_in`, its build, the
  `foragers_turn` return value's use for the glass's stand-in if nothing else needs it, and the
  field where `CellEnv` is built)
- Modify: `crates/reef-core/src/params.rs`, `crates/reef-core/params/default.toml` (delete
  `microbe.graze_crowding`); `save/v23.rs` keeps it in the frozen params and drops it on upgrade
  (this task lands after Task 6, inside format 24)
- Modify: `docs/superpowers/specs/2026-12-02-reef-rs-design.md` section 6.4 and the cast design
  3b: one line each, "removed everywhere (owner, 2026-12-11)"
- Test: `metabolism.rs`, `world.rs` tests

- [ ] **Step 1: Write the failing test** `grazers_have_no_crowding_death_anywhere`: a dense
  grazer strain (1e-6 vs 1e-9 mol C) in a rock inside, deep sand, a surface and a glass tile of a
  tiny world without worms or glass walkers: lysis per mol C equal at both densities to 1e-9
  relative in every place.
- [ ] **Step 2: Run** it — fail.
- [ ] **Step 3: Delete** the mechanism; `cargo build --release` with no warnings.
- [ ] **Step 4: Run** both suites — pass; re-pin the two step pins once more with the reason in
  their comments.
- [ ] **Step 5: Commit** "The grazers' stand-in death is removed everywhere".

### Task 8: The keeper sees the worms

**Files:**
- Modify: `crates/reef/src/serve/*.rs` where the animals layer counts heads per cell (burrow
  pools counted in the environment cell of their slot) and where the inspector answers a pool
- Create: `crates/reef/client/js/capitella.js` (its look, beside `trochus.js`), and wire it where
  `spriteOf` is chosen by species name
- Modify: `crates/reef/src/serve/wire.rs` module docs if a shape changes (then `PROTOCOL` + 1)
- Test: `reef` serve tests; a browser screenshot for the owner

**Interfaces:** The animals layer's `species` entry for `capitella` sums pool heads of burrow
sites into the cell of their slot.

- [ ] **Step 1: Write the failing test** `the_animals_layer_counts_hidden_worms` (a seeded tank:
  the layer's capitella heads summed over cells equal pool heads + single worms).
- [ ] **Step 2: Implement** the count, then the look: a worm a few mm long, thin, red-brown
  segmented, drawn as a short curved line of art pixels along its heading, judged against
  photographs of *Capitella*; take a browser screenshot at deviceScaleFactor 2 of a tank with a
  worm outside.
- [ ] **Step 3: Run** `cargo test -p reef --release` — pass.
- [ ] **Step 4: Commit** "The worms in the animals layer and on the page"; send the screenshot
  to the owner (acceptance does not hold up 3b).

### Task 9: Record and measure

**Files:** `docs/params-changelog.md`, `docs/gates-stage3.md`, `docs/roadmap.md` (section 9: patch
3a done), `docs/handoff-stage3-patch3.md` (3a's state, then the notes for 3b already there).

- [ ] **Step 1:** Speed on the reference tank, as the earlier entries of `gates-stage3.md`:
  `reef new --seed 7`, `reef bench --steps 780`, 2 threads, each file twice, before (master) and
  after; record ms a step and the ratio.
- [ ] **Step 2:** Both normal suites together, timed; under 8 minutes.
- [ ] **Step 3:** Write the records; commit "Patch 3a: records and speed"; push the branch.
