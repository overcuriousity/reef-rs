# Stage 3, patch 1: the animal framework and copepods, Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Copepods (*Tisbe* sp.) live in the tank as groups with a head count: they sense, swim, crawl, graze films and drifting cells, breathe, excrete, breed and die by physics; Pocillopora catches them; they come with live rock, are saved, streamed, drawn and inspected; a hatchery breeds their brains from a seed fitted offline to their known behaviour.

**Architecture:** A new module `crates/reef-core/src/animal/` holds species definitions, the swarm brain, the group list, senses, movement, body booking and breeding; `World` gains an `animals` field stepped after the corals (senses and moves every step, body every `COR_EVERY` steps). The save format becomes 9 and the wire protocol 7. The hatchery (`crates/reef/src/hatch/`) gains an animal side world in which many founder lineages compete; the client draws each group as its head count of steady individuals.

**Tech Stack:** Rust (release builds only), serde/postcard saves, TOML species files with `{ value, unit, source }`, plain ES modules under `crates/reef/client/js/` with Node tests, Playwright screenshots against a local `reef serve`.

**Spec:** `docs/superpowers/specs/2026-12-07-stage3-animal-framework-design.md` ("the design"; section numbers below are its). Also: `docs/superpowers/specs/2026-12-07-stage3-cast-design.md` ("the cast design"), master spec `docs/superpowers/specs/2026-12-02-reef-rs-design.md`.

## Owner's decision during the build: no groups (2026-12-07)

The owner dropped groups with a head count after this plan was written: every animal is an
individual (design, "Changed to B"). Wherever the tasks below say group, read one animal. As
built: `Group` is `Animal` (no `count`; `c_head`, `reserve_head` are `c`, `reserve`);
`Animals.groups` is `Animals.list`; `group_target`, `split_oversized` and
`Params.animal.split_factor` do not exist; `move_group` is `move_animal`; `ScentMap.heads` is
`ScentMap.crowd`; a brood releases its young as single animals. Exact signatures are in
`docs/handoff-stage3-patch1-half1.md`.

## Global Constraints

- Branch `stage3` from `master`; stage 3 is not deployed until its end (cast design, section 3). Commit and push freely on it.
- Always build and test in release: `cargo test -p reef-core --release` and `cargo test -p reef --release`; together under 8 minutes (`CLAUDE.md`).
- Normal tests are unit tests on tiny worlds, a few steps at most; nothing runs a tank day. Long runs are `#[ignore]`d or CLI runs and are made only in Task 14.
- Same seed, same world, on any thread count: animals are booked in list order; random draws come from `rng.rs` keyed by world seed, step and group id; no `HashMap` iteration.
- The books close: `World::inventory` counts every animal; drift stays at rounding level through every new path.
- Behaviour is never scripted in the tank. The scripted rule of Task 12 is used only offline to make a seed.
- Every species number is `{ value, unit, source }`, source a citation with the date read or the word "assumption"; numbers are frozen before any outcome is seen and every later change goes into `docs/params-changelog.md`.
- One art pixel is 1.5 mm; fine cell 3 mm; environment cell 6 mm; layers front 30 %, rock 50 %, back 20 %. `DT_S` = 10 s, `COR_EVERY` = 6.
- No prose in panels: labels and values only.
- Commit messages: one plain sentence saying what the program now does, ending with the session's attribution lines.

## Review Focus

1. **A group at the tank's edges** (overflow, glass, water surface, sand bed, a cell a coral grows into, the back layer with nothing to stand on): it never leaves the grid, never stands inside rock or coral, and matter is never created or lost. Tests in Tasks 5 and 10.
2. **A group whose count goes to zero mid-step** (eaten by a coral and starving in the same coral step, or split then eaten): no division by zero, no group with count 0 survives the step, its last matter is booked. Tests in Tasks 6 and 8.
3. **Copepods in a tank without food or oxygen** (lamp off for days, no feeding, oxygen near zero): they starve or suffocate by physiology, become particles, and the step stays finite. Test in Task 6.
4. **A saved tank with animals reloaded mid-day**, and a format 8 tank loaded: the first continues bit-for-bit, the second loads with no animals. Tests in Task 10.
5. **Very many groups** (a group count ten times the seeding): stepping stays linear in groups, the wire frame stays under its size cap, the picture caps what it draws. Tests in Tasks 4, 11 and 13.

---

## File structure

`crates/reef-core/src/animal/`

- `mod.rs`: `Animals` (per-species group lists, next id), `Group`, `Stage`, the step entry points.
- `species.rs`: `AnimalPlan`, `AnimalDef` from TOML, `Diet`, `built_in_animals()`.
- `brain.rs`: `SwarmNet` (24 → 8 → 7), eval, mutate, flat.
- `senses.rs`: the 24 inputs of a group; the scent map.
- `motion.rs`: swimming, crawling, layer crossing, export at the overflow.
- `body.rs`: eating, breathing, excretion, faeces, stress, death; booking against pool and pores.
- `breed.rs`: life stages, broods, splitting.
- `seed.rs`: scripted behaviours and the offline fit of a network to them.

`crates/reef-core/animals/tisbe/`: `species.toml`, `stock.bin`, `sheet.toml`.

Modified: `world.rs` (field, step, inventory, creation seeding), `metabolism.rs` and `world.rs` place setup (stand-in death per place), `coral/body.rs` and `world.rs` coral step (catching copepods), `params.rs` (`animal` section), `save/mod.rs` (format 9), `crates/reef/src/hatch/` (animal hatch), `crates/reef/src/serve/` (wire 7, inspector, layer), `crates/reef/client/js/` (`animals.js`, layer, inspector).

---

### Task 1: Branch and master spec

**Files:** Modify `docs/superpowers/specs/2026-12-02-reef-rs-design.md` (sections 6.6, 7, 8, 12 stage 3 entry).

- [ ] **Step 1:** `git switch -c stage3`.
- [ ] **Step 2:** In 6.6 add, citing the design: groups with a head count (owner), senses with species scent plus inherited individual part, foragers with memory and reward-gated Hebbian learning in stage 3 (owner), layers crossed in open water, breeding by real life with drifting larvae for foragers, front glass films (owner). In 7 add how the seed of a moving animal is made: offline fit to a scripted rule (owner). In 8 add the animal hatchery: lineage carbon score, chemistry held and food eaten down, a forager's fixed span, predators as stand-ins, CPU first with the owner's GPU offer recorded. In 12's stage 3 entry replace "The framework's internals ... get their own design round." with a pointer to the design and the speed gate (run-in at most 1.5 × stage 2's wall time on 2 cores).
- [ ] **Step 3: Verify:** `grep -n "animal-framework-design" docs/superpowers/specs/2026-12-02-reef-rs-design.md` shows at least three lines.
- [ ] **Step 4: Commit:** "The master spec carries the animal framework's design."

### Task 2: Animal species definitions and the copepod's file

**Files:** Create `animal/mod.rs` (module skeleton only), `animal/species.rs`, `crates/reef-core/animals/tisbe/species.toml`, `.../sheet.toml`; modify `lib.rs`.

**Interfaces — Produces:**
- `pub enum AnimalPlan { Swarm, Forager }` (Forager unused until patch 2; the TOML refuses it for now).
- `pub enum Food { Strains { ability: Ability }, Particles, DriftingCells, KeeperFood, Species(String) }` and `pub struct Diet { pub foods: Vec<(Food, f64)> }` (preference weight per food, 0..1).
- `pub struct AnimalDef { name, latin, origin, plan, scent: [f32; SCENT_LEN], body: AnimalBody, stages: Vec<StageDef>, diet: Diet, group_target: u32, stock: Vec<SwarmNet>, sheet: Sheet }` with `from_toml(&str) -> Result<AnimalDef, String>`, `validate()`, and `pub fn built_in_animals() -> Vec<AnimalDef>` (tisbe only).
- `pub const SCENT_LEN: usize = 4;`
- `AnimalBody` fields (all per head, SI or mol): `c_adult` (mol C), `reserve_max` (share of structural C), `resp_25` (mol O2 per mol C per day at 25 °C), `q10`, `assim`, `clearance` (m³ water per head per s, for drifting cells and particles), `graze_rate` (mol C per head per s at full eat), `speed_swim`, `speed_crawl` (m/s), `tan_tol`, `no2_tol`, `o2_min` (mol/m³), `temp_min`, `temp_max`, `lifespan_days`, `starve_days`, `feed_share` (share of the kind's living C per day for automatic feeding, design 9). `StageDef { name, days, c_share, breeds: bool }`. Brood: `brood_size`, `brood_reserve` (reserve share needed), `brood_days`.

- [ ] **Step 1: Write the failing tests** in `species.rs`:
  - `tisbe_loads_and_validates`: `built_in_animals()` has one species, name `"tisbe"`, plan `Swarm`, `group_target == 50`, two stages (young, adult) with only the adult breeding, every body number finite and positive where a rate.
  - `a_number_without_source_is_refused`: the tisbe text with one `source = ""` → `Err` naming the field.
  - `forager_plan_is_refused_in_patch_one`: `plan = "Forager"` → `Err`.
- [ ] **Step 2:** Run `cargo test -p reef-core --release animal::species` → fails to compile.
- [ ] **Step 3:** Implement the types and the TOML reader in the style of `coral/species.rs` (`deny_unknown_fields`, `{value, unit, source}` read into the number).
- [ ] **Step 4:** Write `tisbe/species.toml` with every number sourced from the literature on *Tisbe* (*T. battagliai*, *T. holothuriae*, *T. furcata*: body length and dry or carbon mass per stage, development time and generation time at 25 °C, eggs per sac and sacs per female, respiration rate per mass, clearance or grazing rate, swimming speed, tolerance of ammonia and low oxygen, lifespan), each with its citation and the date read, or "assumption". `group_target = 50` (design 1, author's call). Write the species sheet (labels and values, as the coral sheets). Record "stage 3: copepod parameters frozen" in `docs/params-changelog.md`. Check the genus name against the literature (cast design: names to be checked) and note it in the file's head.
- [ ] **Step 5:** Run the tests → pass. **Commit:** "The program reads animal species files and knows the copepod Tisbe."

### Task 3: The swarm brain

**Files:** Create `animal/brain.rs`.

**Interfaces — Produces:** `pub const S_IN: usize = 24; pub const S_HID: usize = 8; pub const S_OUT: usize = 7;` `pub struct SwarmNet { w1: [[f32; S_IN]; S_HID], b1: [f32; S_HID], w2: [[f32; S_HID]; S_OUT], b2: [f32; S_OUT] }` (serde) with `eval(&[f32; S_IN]) -> [f32; S_OUT]` (activation `z/(1+|z|)` as `net.rs`, outputs in [0,1]), `flat(levels: [f32; S_OUT]) -> SwarmNet`, `mutated(&self, rng: &mut Rng, sigma: f32) -> SwarmNet`, `is_finite()`. `read_swarm_stock(name, bytes)` / `write_swarm_stock(nets)` as `coral/species.rs`'s.
Input indices (named consts `SIN_*`): 0 light here, 1 light ahead, 2–5 food taste up/right/down/left minus here, 6 food here, 7 touch rock/sand/glass, 8 touch coral tissue, 9 crowding (heads here), 10 current speed, 11–12 current along x and y, 13 reserve share, 14 harm, 15 oxygen stress, 16 ammonia stress, 17 time since last meal, 18 stage (0 young, 1 adult), 19–22 scent, 23 constant 1. Outputs (`SOUT_*`): 0 direction x, 1 direction y, 2 speed, 3 eat, 4 hold surface, 5 breed, 6 cross layer (above 0.75 frontwards, below 0.25 backwards).

- [ ] **Step 1: Tests:** `flat_answers_its_levels_whatever_the_inputs` (two random inputs, outputs within 1e-4 of levels); `mutation_is_deterministic_and_small` (same rng seed → same net; mean absolute weight change below 2 × sigma); `stock_round_trips` (write then read equals; a NaN weight is refused).
- [ ] **Step 2:** Run → fail. **Step 3:** Implement. **Step 4:** Run → pass.
- [ ] **Step 5: Commit:** "Swarm animals have a small inherited network."

### Task 4: Groups and the animals list

**Files:** `animal/mod.rs`, `world.rs` (field only), `params.rs` (`animal` section).

**Interfaces — Produces:**
- `pub enum Stage { Young, Adult }` (index into `AnimalDef::stages`).
- `pub struct Group { pub id: u64, pub species: u16, pub stage: u8, pub layer: Layer3, pub x: f32, pub y: f32 /* fine-cell units, continuous */, pub heading: f32, pub count: u32, pub c_head: f64, pub reserve_head: f64, pub age_s: f64, pub since_meal_s: f64, pub brood_s: f64, pub harm: f32, pub signature: [f32; SCENT_LEN], pub brain: SwarmNet, pub on_surface: bool }`.
- `pub enum Layer3 { Front, Rock, Back }` (the existing `config::Layer` covers only the two layers with cells; Back has no grid).
- `pub struct Animals { pub defs: Vec<AnimalDef> /* serde skip, filled from built_in on load */, pub groups: Vec<Group>, pub next_id: u64 }` with `carbon_by_species() -> Vec<f64>`, `elements() -> Elements` (per head C × count, N and P at the species' ratios), `split_oversized(&mut self)` (a group above 2 × `group_target` splits into two halves with the same brain, ids from `next_id`; order kept: the new group is inserted right after its parent).
- `World.animals: Animals` (saved, placed after `corals`).
- `Params.animal { split_factor: 2.0, mutation_sigma, scent_reach_cells, scent_individual }` with sources.

- [ ] **Step 1: Tests:** `a_group_above_twice_its_target_splits_in_two_with_the_same_brain` (count 101, target 50 → two groups 51+50 or 50+51, brains equal, ids distinct, elements unchanged to 1e-12); `groups_never_merge` (two groups on one cell stay two after `split_oversized`); `elements_scale_with_count`.
- [ ] **Step 2–4:** Run fail, implement, run pass.
- [ ] **Step 5: Commit:** "The world holds animals as groups with a head count."

### Task 5: Senses and movement

**Files:** `animal/senses.rs`, `animal/motion.rs`.

**Interfaces — Produces:**
- `pub struct ScentMap { per layer: Vec<[f32; SCENT_LEN]> on environment cells }`, `ScentMap::build(&Animals, &World) -> ScentMap` (each group adds `count.sqrt() ×` its species scent + individual part to its environment cell and spreads over `scent_reach_cells`, shifted one cell downstream by the current there).
- `pub fn sense(w: &World, g: &Group, scent: &ScentMap) -> [f32; S_IN]`. Food taste reads, by the species' diet: in open water the pool's particles and drifting cells plus the plume at that place; on a surface the reachable film biomass of the slot behind it (Task 6's `reachable_c`) plus pore particles.
- `pub fn where_is(w: &World, layer: Layer3, fx: usize, fy: usize) -> Spot` with `enum Spot { Water, Surface { slot: usize }, Solid, Coral, Outside }` (surface = free water fine cell with a rock, sand or glass neighbour; its slot is that neighbour's surface slot via `Grid::slot` and `World::slot_base`; glass has no slot until patch 2: `Surface { slot: usize::MAX }` → no film).
- `pub fn move_group(w: &World, g: &mut Group, out: &[f32; S_OUT], dt_s: f64) -> Moved` with `enum Moved { Stayed, Moved, Exported }`. In water: displacement = current at the place (`World::current`) + swim (direction from outputs 0–1, speed output 2 × `speed_swim`) × dt. Holding a surface (output 4 > 0.5 and on a surface): crawl along free fine cells at `speed_crawl`, no drift. A move into Solid or Coral stops at the last free cell. Output 6 crosses the layer if in open water (Front ↔ Rock ↔ Back). In Back the group is in water only (no grid; position kept in rock-layer coordinates; the floor is bare). Reaching the overflow cell (as `coral::drift` finds it) → `Exported`.

- [ ] **Step 1: Tests** on a tiny world (`testutil` smallest tank):
  - `a_group_never_enters_rock_or_coral` (aim a group at rock at full speed for 50 steps: every position is Water or Surface).
  - `a_group_in_still_water_moves_by_its_swimming_only` and `a_drifting_group_follows_the_current` (output speed 0: displacement equals current × dt within 1e-6).
  - `crossing_layers_works_only_in_open_water` (output 6 = 1 on a surface: layer unchanged; in water: Rock → Front).
  - `a_group_at_the_overflow_is_exported`.
  - `the_back_layer_has_nothing_to_stand_on` (in Back, `on_surface` is always false).
  - `scent_is_stronger_near_more_heads` and `the_inputs_are_finite_at_the_edges` (groups at every corner, the surface row, the overflow).
  - `stepping_cost_is_linear_in_groups` is not a timing test: assert `ScentMap::build` visits each group once (count calls with a test hook).
- [ ] **Step 2–4:** fail, implement, pass.
- [ ] **Step 5: Commit:** "Copepods sense taste, light, touch, current and scent, and swim, crawl and cross layers."

### Task 6: Body: eating, breathing, excretion, death

**Files:** `animal/body.rs`; `metabolism.rs` (expose the shelter rule).

**Interfaces — Consumes:** `CellEnv`'s shelter quantities; `World`'s `graze_refuge × crowd_m3` and the strains' attach output per slot (`Cache::attach_slot`).
**Produces:**
- `pub fn reachable_c(w: &World, cache: &Cache, slot: usize, diet: &Diet) -> Vec<(usize /*strain*/, f64)>`: per strain eaten by the diet, the biomass above the refuge share, times (1 − attach) as the grazer strains meet it (master spec 6.4). One function used by senses and eating.
- `pub struct AnimalOut { pub d_pool: [f64; N_FIELDS], pub d_pore: Vec<(usize, [f64; N_FIELDS])>, pub d_strains: Vec<(usize, Option<usize>, f64)> /* strain, slot (None = pool), mol C */, pub o2_asked: f64, pub d_count: i64, pub d_c_head: f64, pub d_reserve_head: f64, pub dead_c: f64 }`.
- `pub fn body_step(def: &AnimalDef, g: &Group, ate: &Intake, env: &AnimalEnv, o2_share: f64, dt_s: f64) -> AnimalOut`: intake (films, drifting cells and particles by clearance, keeper food as particles) × `assim` to reserve; the rest to particles (faeces); respiration `resp_25 × q10^((T−25)/10)` × C × count, paid from the reserve, oxygen from the pool (in water, on surfaces) or pore water; nitrogen and phosphorus of burnt carbon and of food beyond growth released as ammonia and phosphate where the animal is; growth of young toward the stage's `c_share × c_adult`; stress from ammonia, nitrite, low oxygen, temperature outside range adds harm; deaths per step = count × (starvation if reserve is 0 + harm + old age past `lifespan_days`) × dt; dead matter → particles where they are.
- Oxygen: animals ask with corals; `Share` gains the animals' demand (corals and animals together within `coral.uptake_share`); upkeep first.

- [ ] **Step 1: Tests:**
  - `a_fed_copepod_grows_and_a_starved_one_dies` (fixed food and none, 2 days of coral steps on the body function alone, not a world).
  - `body_step_conserves_c_n_p_o` (sum of everything in `AnimalOut` plus group change is zero to 1e-12, for eating, starving, dying in the same step).
  - `no_oxygen_kills_by_suffocation_and_stays_finite` (O2 0 for 100 coral steps: count falls to 0, all matter becomes particles, nothing NaN).
  - `firm_films_are_spared` (`reachable_c` of a strain with attach 1 is 0).
  - `a_count_that_reaches_zero_books_its_last_matter` (Review Focus 2).
- [ ] **Step 2–4:** fail, implement, pass.
- [ ] **Step 5: Commit:** "Copepods eat films, drifting cells and particles, breathe, excrete and die by their physiology."

### Task 7: Breeding and life stages

**Files:** `animal/breed.rs`.

**Interfaces — Produces:** `pub fn breed(def: &AnimalDef, g: &mut Group, out: &[f32; S_OUT], dt_s: f64, rng: &mut Rng, next_id: &mut u64, sigma: f32) -> Option<Group>`. An adult whose output 5 > 0.5 and reserve share ≥ `brood_reserve` starts a brood (`brood_s` counts); after `brood_days` it releases a new group of `brood_size × count` young at its place, their carbon and reserve paid from the parent's reserve (conserved), brain = parent's mutated, signature = parent's + noise (`scent_individual`). Young become adults after the young stage's `days` (group's `stage` changes). The new group is inserted after its parent.

- [ ] **Step 1: Tests:** `a_well_fed_adult_that_wants_to_breed_releases_young_after_its_brood_time`; `breeding_conserves_matter`; `young_do_not_breed`; `the_young_carry_a_mutated_brain_and_a_kin_signature` (signature distance to parent below distance to an unrelated group); `young_grow_up` (stage switches after `days`).
- [ ] **Step 2–5:** fail, implement, pass, commit: "Copepods carry broods, release young that inherit a mutated brain, and grow up."

### Task 8: Corals catch copepods

**Files:** `coral/body.rs` (`PatchEnv`, `prepare`, `budget`), `coral/species.rs` (`Body.catch_copepods: Option<Num>`), `world.rs` (coral step), both coral species files.

**Interfaces — Produces:** `PatchEnv.prey_heads: Vec<(u64 /*group id*/, u32 /*heads in reach*/, f64 /*C per head*/)>`. A patch catches from groups whose fine cell touches the patch: heads caught = heads × (1 − exp(−`catch_rate` × extension × dt)) per group, rounded down with the remainder as a probability from the seeded rng. The coral books the caught carbon (and N, P at biomass ratios) as caught food exactly as `caught` drifting cells are booked (they become particles before digestion). `ColonyOut.caught_heads: Vec<(u64, u32)>` returns what each group lost; the world removes those heads after the coral step, in colony order. Pocillopora's `catch_copepods` from Hoogenboom et al. 2015 (already read for `clearance`: 188 nauplii per cm² per h) scaled to copepod size, recorded with source; xenia none (`catch_copepods` absent = catches none).

- [ ] **Step 1: Tests:** `pocillopora_catches_copepods_that_touch_its_extended_polyps` (extension 1: heads lost > 0; extension at floor: fewer); `xenia_catches_none`; `catching_conserves_matter` (coral gain + particles = heads × C); `two_colonies_cannot_catch_more_heads_than_there_are` (Review Focus 2).
- [ ] **Step 2–5:** fail, implement, pass, commit: "Pocillopora catches copepods that touch its extended polyps; xenia does not."

### Task 9: Animals in the world's step; the stand-in death lifted where copepods graze

**Files:** `world.rs`, `metabolism.rs`, `animal/mod.rs`.

**Interfaces — Produces:** `World::animals_turn(&mut self, cache: &Cache, pool_m3: f64)` called in `step()` right after `corals_turn` (and in `step_corals_only` for side worlds): every step build the scent map, sense, evaluate brains, move; on `step % COR_EVERY == 2` eat, breathe, breed, apply `AnimalOut`s in group order, remove empty groups, split oversized ones. `World::inventory` adds `animals.elements()`. `check_finite` covers groups.
Stand-in death: `CellEnv` gains `stand_in: bool`; crowding death applies only where it is true. False in the open water, rock surface slots and sand slots that touch water (copepods graze there); true in rock insides and deep sand (design 11, cast design 3b). Record in the changelog.

- [ ] **Step 1: Tests:** `the_books_close_with_animals` (tiny world with 20 groups, 60 steps, inventory drift < 1e-10 relative); `same_seed_same_animals` (two runs, 60 steps, bit-identical groups; on 1 and 4 rayon threads); `grazer_crowding_death_is_gone_in_open_water_and_on_surfaces_and_stays_inside` (unit test on the per-place flag).
- [ ] **Step 2–5:** fail, implement, pass, commit: "Animals take part in every step, and the grazers' stand-in death is lifted where copepods graze."

### Task 10: Live rock brings copepods; save format 9

**Files:** `world.rs` (`create_with`), `params.rs` (`live_rock.copepods_per_m2_rock`), `save/mod.rs`, `save/v8.rs` (frozen snapshot of format 8, as `v7.rs`), `save/fixtures/tiny-v8.reef`.

**Interfaces — Produces:** A new tank seeds copepod groups of `group_target` heads on rock surfaces of the rock layer at `copepods_per_m2_rock` (assumption with source attempt; author's call, changelog), brains from the stock in order, positions from the seed. `live_rock.dead_c` (and its N, P) is reduced by exactly the seeded animals' C, N, P (cast design 4). `VERSION = 9`, `UPGRADES` gains `(8, upgrade_v8_to_v9)` which adds no animals. `reef migrate` handles 8 → 9.

- [ ] **Step 1: Tests:** `a_new_tank_holds_copepods_and_the_same_organic_load` (total organic C of rock + animals equals the stage 2 tank's to 1e-12); `a_tank_with_animals_reloads_and_continues_bit_for_bit` (save at step 30, load, step 30 more, equals 60 straight); `a_format_8_tank_loads_with_no_animals` (fixture).
- [ ] **Step 2–5:** fail, implement, pass, commit: "A new tank's live rock brings copepods, and tank files of format 9 hold animals."

### Task 11: The server: wire protocol 7, inspector, animals layer, feeding share

**Files:** `serve/wire.rs`, `serve/frame.rs`, `serve/inspect.rs`, `serve/sim.rs`, `equipment.rs` (automatic feeding).

**Interfaces — Produces:** `PROTOCOL = 7`. The frame gains `animals: Vec<[u32; 5]>` per visible group: id (low 32 bits), species, layer, packed position (x and y in tenths of a fine cell, 16 bits each), count; capped at `MAX_GROUPS_SENT = 20_000` (beyond the cap the groups with the highest ids are left out). Groups in rock insides send nothing (none in patch 1). `GET /api/inspect` answers a group by id: species, stage, count, reserve share, age, last meal. The layers gain `animals`: heads per environment cell for each species. Automatic feeding adds each animal kind's `feed_share × living C` per day under the tank's cap (design 9).

- [ ] **Step 1: Tests:** `frame_carries_groups_and_stays_under_its_cap` (25,000 groups → 20,000 sent); `inspect_answers_a_group`; `the_animals_layer_counts_heads_per_cell`; `automatic_feeding_adds_the_copepods_share`; `PROTOCOL == 7`.
- [ ] **Step 2–5:** fail, implement, pass, commit: "The server streams copepod groups, inspects them and shows them as a layer."

### Task 12: Seeds and the animal hatchery

**Files:** `animal/seed.rs`; `crates/reef/src/hatch/animal.rs`, `hatch/mod.rs`, `main.rs` (`reef hatch --species tisbe`).

**Interfaces — Produces:**
- `pub fn scripted_tisbe(x: &[f32; S_IN]) -> [f32; S_OUT]`: the copepod's known behaviour as a plain rule of the senses, each part cited in a comment: hold surfaces and graze where film food is; move up the food taste; leave the surface into the water at night (light here low) and return by day; draw away from coral touch; breed when reserve allows. Used only here.
- `pub fn fit_seed(rule: fn(&[f32; S_IN]) -> [f32; S_OUT], samples: &[[f32; S_IN]], seed: u64, iters: u32) -> SwarmNet`: (1+λ) evolution strategy minimising mean squared difference to the rule over inputs recorded from a tiny world (author's call: λ = 16, sigma 0.1 halving on stall). CPU only.
- Animal side world (`hatch/animal.rs`): the smallest tank (length 75, depth 0.3 m) with its rock, films and microbes stepping fully (`World::step`, not `step_corals_only`), dissolved fields held each coral step from the reference tank's water (`HeldWater` minus particles and drifting cells, which are not held), the feeder's particles by the tank's day as the coral hatchery's `DayCourse`, one Pocillopora frag with its built-in stock as the predator stand-in (no evolution). **(author's call)** Every generation puts `n_founders` (default 24) founder groups into one side world, each carrying a different network; a lineage is every group descended from a founder; score = carbon alive in the lineage after `days` (default 14). The best `n_keep` (default 6) are mutated into the next generation; the first generation holds the fitted seed and the flat network beside mutants of the seed. The hatch log records per generation: best score, whether the best still matches the scripted rule (mean squared difference) and the verdict "kept the seeded behaviour" or "left it" at the end (master spec 7).

- [ ] **Step 1: Tests:** `the_fit_copies_a_simple_rule` (rule = constant outputs: fit within 0.05 in 200 iters); `the_fit_is_deterministic`; `lineage_score_counts_descendants` (two founders, one breeds: its score includes the young); `the_side_world_holds_chemistry_but_not_food` (after 60 steps oxygen equals held, drifting cells fell where copepods grazed); `the_hatch_writes_a_stock_that_reads_back` (2 founders, 1 generation, 60 steps via a steps override).
- [ ] **Step 2–4:** fail, implement, pass.
- [ ] **Step 5:** Write the fitted seed (not a hatch) into `tisbe/stock.bin` as the stock until Task 14's hatch replaces it.
- [ ] **Step 6: Commit:** "The hatchery fits a copepod seed to its known behaviour and breeds copepod brains in a side world with their food and a coral."

### Task 13: The picture: copepods drawn and inspected

**Files:** create `crates/reef/client/js/animals.js` and `client-tests/animals.test.mjs`; modify `protocol.js`, `coralscene.js` or `scene.js` (draw call), `inspector.js`, `layers.js`.

**Interfaces — Produces:** `export function individuals(group, maxPerGroup) -> [{x, y}]`: `min(count, maxPerGroup)` steady offsets around the group's place from a hash of the group id and the index (no `Math.random`), within a radius of about 2 fine cells; `export function drawCopepod(ctx, x, y, scale, light)`. A *Tisbe* is about 0.7 to 1 mm: under one art pixel at zoom 1; drawn as one pixel of its simulated colour with a lighter fleck, and from zoom 3 on as a teardrop body with antennules and an egg sac on brooding adults, against photographs of *Tisbe*. `maxPerGroup` caps what is drawn per group (author's call: 50 at zoom ≥ 3, 8 below). Clicking one opens its group in the inspector. The layers panel gets "Animals".

- [ ] **Step 1: Tests (Node):** `offsets_are_steady_for_the_same_group`; `offsets_differ_between_groups`; `count_is_capped`.
- [ ] **Step 2–4:** fail, implement, pass.
- [ ] **Step 5:** Run a local `reef serve` on a scratch data directory with a new tank, take screenshots at zoom 1 and 4 by day and by night (`docs/art/ui/screens-2026-12-06/shot.cjs` adapted; save to `docs/art/ui/screens-stage3/`), compare with photographs of *Tisbe*, and show the owner. The owner's acceptance closes the patch, not this task.
- [ ] **Step 6: Commit:** "The picture draws copepods as single animals and opens their group in the inspector."

### Task 14: Patch end: hatch, speed, the multi-day check, documents (on demand, once)

**Files:** `docs/gates-stage3.md` (new), `docs/params-changelog.md`, `tisbe/stock.bin`.

- [ ] **Step 1:** Run the copepod hatch once (`reef hatch --species tisbe`, defaults) on all desktop cores; record wall time per generation. If one needed hatch takes more than about a day, stop and put the GPU question to the owner (design 8). Commit the stock and the hatch log's summary.
- [ ] **Step 2:** Measure the cost per tank day of the reference tank with copepods seeded, against stage 2's (about 2 minutes on 2 cores). Record in `docs/gates-stage3.md`. Above 1.5 ×: raise `group_target` or sense less often and record which (design 12).
- [ ] **Step 3:** The patch's one multi-day side-world check (`CLAUDE.md` exception): a side world (or the reference tank) with copepods for 30 tank days: copepods regulate the grazer strains in open water and on surfaces without the stand-in death; films are not eaten bare; the books close; Pocillopora catches copepods. Write the findings (numbers of copepods, grazer densities, film cover, whether the stock kept its seeded behaviour) into `docs/gates-stage3.md`. A failure is diagnosed and fixed; at most two repeats, then stop and tell the owner.
- [ ] **Step 4:** Both normal suites pass in release under 8 minutes; record the time.
- [ ] **Step 5:** Review of the whole patch against the design and this plan's Review Focus; push `stage3`.
- [ ] **Step 6: Commit:** "Patch 1 of stage 3 is checked: copepods hatched, the speed measured and thirty days in a side world recorded."
