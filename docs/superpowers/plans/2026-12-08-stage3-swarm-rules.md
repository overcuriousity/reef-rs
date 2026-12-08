# Swarm animals as representatives with inherited rules: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Copepods run a sourced rule with five inherited dials instead of a network; each simulated copepod represents 10 real ones; a new tank's copepods are counted per litre of rock.

**Architecture:** A new `animal/rule.rs` holds `Dials`, `DialDef` and `Rule` (one variant, `Tisbe`, today's `scripted_tisbe` with its constants made dials). The species file gains `rule`, `represents` and `[[dial]]`; on load the per-head body numbers that are absolute (carbon, graze rate, clearance) are multiplied by `represents`, so every existing booking path handles representatives without change. `Animal::brain` becomes `Animal::dials`; the network, its stock, the seed fitting and the animal hatchery are removed. Save format 10, with format 9 frozen and migrated by merging runs of 10 animals.

**Tech Stack:** Rust (workspace `reef-core`, `reef`), serde/postcard saves, TOML species and parameter files, plain JS client with node tests.

**Spec:** `docs/superpowers/specs/2026-12-08-stage3-swarm-rules-design.md`

## Global Constraints

- Release builds only: `cargo test -p reef-core --release`, `cargo test -p reef --release`; together under 8 minutes (today about 4).
- Normal tests are unit tests on tiny worlds, a few steps at most; no tank day (8,640 steps) in the normal suite.
- Every parameter or species-number change gets a `docs/params-changelog.md` entry, dated 2026-12-08, written before any outcome is seen; every number in a species or parameter file is `{ value, unit, source }`.
- Tisbe `represents` = 10 (owner's call, 2026-12-08).
- Dials and starting values: `night_light` 0.05, `taste_step` 0.01, `follow_gain` 10, `rise_speed` 0.3, `breed_reserve` 0.35 (share of structural carbon, = the body's `brood_reserve`). Ranges: [0.005, 0.5], [0.001, 0.1], [1, 100], [0.05, 1.0], [0.35, 0.6], all "author's call, 2026-12-08".
- Dial mutation: each dial × `exp(sigma × gauss)`, clamped to its range, once per brood (siblings share), `sigma = animal.mutation_sigma`.
- Fleeing a touched coral is at full speed (not a dial). The rule decides every 10 s step.
- Matter invariant: a representative of N books exactly what N real animals would; migration conserves carbon, nitrogen and phosphorus exactly.
- Commit messages: one plain sentence saying what the tank or program now does (house style, see `git log`), ending with the `Co-Authored-By` line.

## Review Focus

- A format 9 tank with copepods migrated to 10: carbon, nitrogen and phosphorus of the whole tank equal before and after, to rounding (Task 4 test `migrating_format_9_merges_copepods_without_gain_or_loss`).
- A tank whose rock layer has no rock: no copepods, no panic, no division by zero (Task 5 test `a_tank_without_rock_gets_no_copepods`).
- Dials after many generations: always finite and inside their ranges, even from a dial at its bound (Task 2 test `mutated_dials_stay_in_range_over_many_broods`).
- A representative whose reserve cannot pay a full brood of N-scaled eggs releases fewer young and never goes below zero reserve (Task 3 test `a_thin_representative_pays_only_the_eggs_it_can`).
- `reef hatch --species tisbe` from old notes or scripts: a clear refusal, not a crash or a coral-hatch error (Task 4 test `hatching_a_swarm_species_is_refused`).

---

### Task 1: Freeze save format 9

**Files:**
- Create: `crates/reef-core/src/save/v9.rs`, `crates/reef-core/src/save/fixtures/tiny-v9.reef`
- Modify: `crates/reef-core/src/save/mod.rs` (VERSION 10, `UPGRADES`, `upgrade_v8_to_v9`, new `upgrade_v9_to_v10`, tests), `crates/reef-core/src/save/v8.rs` (doc line on format 9 → 10 only if it names the current format), `crates/reef/tests/migrate.rs` and any test asserting the current format number

**Interfaces:**
- Produces: `save::v9::{World, Animals, Animal, SwarmNet, AnimalParams, Params, NOTE}`; `v9::World::from_current(&crate::world::World) -> v9::World`; `v9::World::upgrade(self) -> (crate::world::World, Vec<String>)`. Tasks 4 and 5 change `upgrade` (and the frozen `Animal`/`Params` conversions) as the current types change; the frozen field lists never change.

- [ ] **Step 1: Make the fixture from the current code** (before any type changes):
  `cargo run --release -p reef -- new --length-cells 75 --depth-m 0.3 --seed 3 --out crates/reef-core/src/save/fixtures/tiny-v9.reef`. It must hold copepods (default parameters). If it is far over 2 MB, ask before committing it.
- [ ] **Step 2: Write the failing tests** in `save/mod.rs` tests, following the `tiny_v8` tests:
  - `a_format_9_tank_loads_as_format_10`: `load_noted(tiny_v9())` gives `from == 9`, `notes == [v9::NOTE]`, a non-empty animal list, and `check_finite` passes.
  - `a_format_9_world_made_here_upgrades_to_itself`: `postcard::to_allocvec(&v9::World::from_current(&w))` for `small_world_with_copepods(5)`, loaded as format 9, equals `w` in inventory (`same_inventory`) and animal count (this pins the identity upgrade of this task; Task 4 changes the count expectation to the merged count).
  - `format_11_is_refused` (rename of `format_10_is_refused`).
  - The existing format 7 and 8 chain tests still pass (their notes gain nothing: the v9 → v10 note is added only when a format 9 file is read; for 7 and 8 files the chain now ends with `v9::NOTE` too, so update those `notes` assertions to include it).
- [ ] **Step 3: Run** `cargo test -p reef-core --release save::` — expect the new tests to fail (no `v9` module).
- [ ] **Step 4: Implement** `save/v9.rs`: frozen copies of every type whose stored form Tasks 4–5 change: `Animal` (with `brain: SwarmNet`), `SwarmNet` (w1, b1, w2, b2 with today's sizes 24/8/7), `Animals`, `AnimalParams` (with `copepods_per_m2_rock`), `Params`, `World` (field order exactly as `crate::world::World`'s saved fields today). Reuse current types for everything else (as `v8.rs` does). `NOTE = "format 9 upgraded to 10: copepods become representatives of ten real animals, each run by its species' rule with inherited dials; copepods are counted per litre of rock"`. `upgrade` for now maps field by field to the current world (identity). `upgrade_v8_to_v9` writes `v9::World::from_current(&world)` bytes (as `upgrade_v7_to_v8` does); `upgrade_v9_to_v10` reads `v9::World`, calls `upgrade`, returns `world.to_bytes()`. `VERSION = 10`.
- [ ] **Step 5: Run** both suites (`cargo test -p reef-core --release`, `cargo test -p reef --release`) — expect PASS.
- [ ] **Step 6: Commit** — "Save format 10 freezes format 9 so that tanks with copepods carry over."

### Task 2: Rules and dials

**Files:**
- Create: `crates/reef-core/src/animal/rule.rs`
- Modify: `crates/reef-core/src/animal/mod.rs` (`pub mod rule;`)

**Interfaces:**
- Consumes: `animal::brain::{S_IN, S_OUT, SIN_*, SOUT_*}` (unchanged constants), `animal::species::AnimalBody`, `rng::Rng`.
- Produces:
  - `pub const N_DIALS: usize = 5;` and `DIAL_NIGHT_LIGHT = 0, DIAL_TASTE_STEP = 1, DIAL_FOLLOW_GAIN = 2, DIAL_RISE_SPEED = 3, DIAL_BREED_RESERVE = 4`.
  - `#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)] pub struct Dials(pub [f32; N_DIALS]);` with `Dials::is_finite(&self) -> bool` and `Dials::mutated(&self, defs: &[DialDef], rng: &mut Rng, sigma: f32) -> Dials`.
  - `#[derive(Clone, Debug, PartialEq)] pub struct DialDef { pub name: String, pub start: f32, pub min: f32, pub max: f32 }`.
  - `pub fn starting_dials(defs: &[DialDef]) -> Dials` (unused entries 0).
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)] pub enum Rule { Tisbe }` with `Rule::dial_names(self) -> &'static [&'static str]` (Tisbe: `["night_light", "taste_step", "follow_gain", "rise_speed", "breed_reserve"]`) and `Rule::decide(self, x: &[f32; S_IN], d: &Dials, body: &AnimalBody) -> [f32; S_OUT]`.

- [ ] **Step 1: Write the failing tests** in `rule.rs`:
  - `tisbe_at_its_starting_dials_moves_as_the_old_rule`: for a set of hand-made senses covering night, coral touch, off surface, a gradient of length 0.05 to the right, flat taste — `decide` with dials `[0.05, 0.01, 10.0, 0.3, 0.35]` gives, per case: night → `SOUT_HOLD` 0, `SOUT_DIR_Y` 0, `SOUT_SPEED` 0.3; coral touch → speed 1.0, dir y 0; off surface by day → hold 1, dir y 1, speed 1; gradient right → dir x 1.0, dir y 0.5, speed 0.5 (`10 × 0.05`); flat → speed 0. `SOUT_EAT` 1 always.
  - `each_dial_moves_its_behaviour`: night_light 0.2 makes light 0.1 count as night (hold 0); taste_step 0.1 makes a 0.05 gradient flat (speed 0); follow_gain 4 makes that gradient speed 0.2; rise_speed 0.8 gives night speed 0.8.
  - `breeding_follows_the_reserve_on_the_body_scale`: with `body.reserve_max` 0.6 and `breed_reserve` 0.35, `SIN_RESERVE` 0.58 (0.348 × c) → breed 0, 0.59 (0.354 × c) → breed 1.
  - `mutated_dials_stay_in_range_over_many_broods`: start one dial at its max, mutate 10,000 times with sigma 0.5 from `Rng::new(1, k, 0)` — every value finite, within [min, max]; the same seed gives the same dials; sigma 0 leaves them unchanged.
- [ ] **Step 2: Run** `cargo test -p reef-core --release rule::` — expect FAIL (module missing).
- [ ] **Step 3: Implement** `rule.rs`. `Rule::Tisbe` is `seed.rs`'s `scripted_tisbe` with its doc comment and sources moved over, the constants replaced: `night = x[SIN_LIGHT] < d[0]`; gradient followed when `len > d[1]`, speed `(d[2] × len).clamp(0.2, 1.0)`; night rise speed `d[3]`; coral flight speed 1.0; breed when `x[SIN_RESERVE] × body.reserve_max as f32 >= d[4]`. Mutation: `v × exp(sigma × gauss)` clamped to `[min, max]`.
- [ ] **Step 4: Run** `cargo test -p reef-core --release rule::` — expect PASS.
- [ ] **Step 5: Commit** — "A copepod's known behaviour is a rule with five dials that mutate within their ranges."

### Task 3: Species files carry the rule, the dials and the representation

**Files:**
- Modify: `crates/reef-core/src/animal/species.rs`, `crates/reef-core/animals/tisbe/species.toml`, `crates/reef-core/src/world.rs` (`seed_copepods`: count ÷ `represents`), `docs/params-changelog.md`

**Interfaces:**
- Consumes: Task 2's `Rule`, `DialDef`.
- Produces: `AnimalDef { …, rule: Rule, represents: u32, dials: Vec<DialDef>, … }`; `AnimalDef::body` is per representative after loading (doc it so); `AnimalBody::per_representative(&self, n: u32) -> AnimalBody` multiplies `c_adult`, `c_egg`, `graze_rate`, `clearance` by `n` and nothing else.

- [ ] **Step 1: Write the failing tests** in `species.rs`:
  - `tisbe_represents_ten_and_its_body_is_scaled`: built-in tisbe has `represents == 10`, `rule == Rule::Tisbe`, five dials named as `Rule::Tisbe.dial_names()` with the starting values and ranges of Global Constraints; `body.c_adult`, `c_egg`, `graze_rate`, `clearance` are 10 × the file's values (parse the file text with `represents` forced to 1 to compare), every other body number equal.
  - Refusals (extend the existing refusal test): `represents = 0`; a dial name out of order or missing for the rule; a dial whose `start` is outside `[min, max]` or whose `min > max`.
  - In `breed.rs` tests: `a_thin_representative_pays_only_the_eggs_it_can`: a tisbe of the scaled body with reserve 3.5 × (scaled) `c_egg` releases 3 young each of scaled `c_egg`, reserve stays ≥ 0.
  - In `body.rs` tests: `a_representative_books_ten_times_one_animal`: the same animal and meal with `per_representative(1)` and `per_representative(10)` (carbon and meal × 10) — `body_step`'s `d_pool` and `d_pore` entries are 10 × to 1e-12 relative.
  - In `world.rs` tests: `a_new_tank_seeds_a_tenth_as_many_copepods_of_ten_times_the_carbon`: with `represents` 10 against a copy of the defs with `represents` 1 and the unscaled body, `seed_copepods` places 1/10 the animals (± rounding) and pays the same carbon from the dead material to 1e-9 relative.
- [ ] **Step 2: Run** the new tests — expect FAIL.
- [ ] **Step 3: Implement.** Species file: top-level `rule = "Tisbe"`, `represents = { value = 10, unit = "real animals per simulated animal", source = "owner's call, 2026-12-08 (design 2026-12-08-stage3-swarm-rules-design.md, section 1)" }`, and five `[[dial]]` tables `name = "…"`, `start`, `min`, `max` each `{ value, unit, source }` (starting values' sources: the rule's former constants and their reasons; `breed_reserve` start from `body.brood_reserve`; ranges "author's call, 2026-12-08"). `from_toml` strips annotations in `represents` and the dial tables, validates (the refusals above), and stores `body.per_representative(represents)`. `seed_copepods`: `wanted = round(real wanted / represents)`. Changelog entry: "2026-12-08: copepods are representatives of ten, run by a rule with inherited dials" — `represents`, the dials, their starts and ranges, the scaling rule (which body numbers scale and why the others need not).
- [ ] **Step 4: Run** both suites — expect PASS.
- [ ] **Step 5: Commit** — "A copepod in the tank stands for ten real ones: its carbon, grazing and eggs are theirs together."

### Task 4: Animals run their rule; the network, its stock and the animal hatchery go

**Files:**
- Modify: `crates/reef-core/src/animal/{mod.rs, brain.rs, breed.rs, senses.rs, species.rs}`, `crates/reef-core/src/world.rs` (`animals_turn`, `seed_copepods`, `add_animals`, tests near line 3501), `crates/reef-core/src/save/v9.rs` (`upgrade`), `crates/reef-core/src/save/mod.rs` (test expectation), `crates/reef/src/main.rs` (hatch branch), `crates/reef/src/hatch/mod.rs`
- Delete: `crates/reef-core/src/animal/seed.rs`, `crates/reef-core/animals/tisbe/stock.bin`, `crates/reef/src/hatch/animal.rs`

**Interfaces:**
- Consumes: Tasks 2–3.
- Produces: `Animal::dials: Dials` (replaces `brain`); `pub(crate) fn sense_rule(w: &World, cache: &Cache, def: &AnimalDef, a: &Animal) -> [f32; S_IN]`; `breed(def, a, out, dt_s, rng, next_id, sigma, scent_sigma)` unchanged in signature, young get `a.dials.mutated(&def.dials, rng, sigma)`; `World::add_animals(&mut self, species: usize, n: usize, seed: u64) -> Vec<u64>` (starting dials) if any caller remains, else deleted.

- [ ] **Step 1: Write the failing tests:**
  - `senses.rs`: `the_rule_reads_only_its_senses`: for every animal of `small_world_with_copepods(2)`, `sense_rule` has `SIN_ONE` 1; `SIN_LIGHT_AHEAD`, `SIN_CROWD`, `SIN_CURRENT*`, `SIN_HARM`, `SIN_O2_STRESS`, `SIN_TAN_STRESS`, `SIN_SINCE_MEAL`, `SIN_STAGE`, `SIN_SCENT..SIN_SCENT+4` all 0; `SIN_TOUCH_SOLID` 1 exactly where `where_is` gives `Spot::Surface`; `SIN_RESERVE` within [0, 1]. Keep and adapt the existing `sense` tests that cover light, taste and touch to `sense_rule`; drop those for senses no rule reads.
  - `breed.rs`: replace `the_young_carry_a_mutated_brain_and_a_kin_signature` with `the_young_carry_mutated_dials_and_a_kin_signature` (siblings share dials, dials differ from the parent's, within range).
  - `world.rs`: `copepods_follow_their_rule`: a copepod on a lit surface of `small_world_with_copepods` with taste flat stays put for one step; the same copepod with the clock at night leaves the surface within a few steps (`on_surface` false). (Use few steps.)
  - `save/mod.rs`: `migrating_format_9_merges_copepods_without_gain_or_loss`: `tiny-v9.reef` loaded: animal count = ceil(per-species count / 10) of the v9 file's count, each with starting dials; total C, N, P of the tank (`inventory`) equal before (read the v9 world through `v9::World` and sum as the old code did) and after to 1e-9 relative; replace Task 1's identity count assertion accordingly.
  - `crates/reef/tests/cli.rs`: `hatching_a_swarm_species_is_refused`: `reef hatch --species tisbe --out <tmp>` exits non-zero with stderr containing "swarm species have no hatchery".
- [ ] **Step 2: Run** the new tests — expect FAIL.
- [ ] **Step 3: Implement.**
  - `Animal`: `dials: Dials` instead of `brain`; `check_finite` checks `dials.is_finite()`; the test helper `animal(...)` in `animal/mod.rs` uses `starting_dials` of tisbe.
  - `senses.rs`: `sense_rule` fills only `SIN_LIGHT`, `SIN_FOOD_HERE`, `SIN_TASTE_UP/RIGHT/DOWN/LEFT`, `SIN_TOUCH_SOLID`, `SIN_TOUCH_CORAL`, `SIN_RESERVE`, `SIN_ONE`, matching on `def.rule` (one arm). The full `sense` is deleted; `ScentMap` stays (patch 2's foragers will read it) but `animals_turn` no longer builds it.
  - `animals_turn`: `out = def.rule.decide(&sense_rule(world, cache, def, a), &a.dials, &def.body)`; an animal of an unknown species gets `[0.5; S_OUT]` with `SOUT_EAT` 0.
  - `seed_copepods`, `add_animals`: starting dials; no fallback network.
  - Delete `SwarmNet`, `read_swarm_stock`, `write_swarm_stock` (`brain.rs` keeps the sense and output constants; its module doc says so), `AnimalDef::stock`, the stock loading in `built_in_animals`, the from_toml refusal of a `stock` key may stay. Delete `seed.rs`, `stock.bin`, `World::animal_senses`, and `hold_dissolved`/`hold_fields` only if no caller remains outside the deleted hatchery.
  - `save/v9.rs` `upgrade`: per species (in v9 list order), each run of `represents` consecutive animals of that species (skipping other species) becomes one current `Animal`: the first's id, species, stage, layer, place, heading, age, brood state, harm, signature, `on_surface`; `c` and `reserve` the sums; `since_meal_s` the first's; dials `starting_dials(&def.dials)`. A last short run is merged the same way. An animal of a species index the program does not know makes the upgrade fail with `SaveError::Invalid` naming the index.
  - `reef` crate: delete `hatch/animal.rs` and `pub mod animal;`; in `main.rs` the animal branch of `Cmd::Hatch` returns `Err(format!("{species} is a swarm species: swarm species have no hatchery; their dials evolve in the tank"))`; remove `--seed-only` and `hatch_animals`; the `--species` help line says "a coral species". Remove `animal` mentions from `--population`/`--days` help.
- [ ] **Step 4: Run** both suites and `cargo clippy --release --workspace -- -D warnings` (if the project uses clippy; at least no new warnings) — expect PASS.
- [ ] **Step 5: Commit** — "Copepods follow their rule with their own inherited dials; the network, its fitted stock and the animal hatchery are gone."

### Task 5: A new tank's copepods are counted per litre of rock

**Files:**
- Modify: `crates/reef-core/src/params.rs` (`AnimalParams`), `crates/reef-core/params/default.toml`, `crates/reef-core/src/world.rs` (`seed_copepods`), `crates/reef-core/src/save/v9.rs` (`AnimalParams::upgrade`), `docs/params-changelog.md`, any test or file naming `copepods_per_m2_rock` (`testutil.rs`, hatchery side worlds, `params.rs` NaN test)

**Interfaces:**
- Produces: `AnimalParams::copepods_per_l_rock: f64` (replaces `copepods_per_m2_rock`); `World::rock_litres(&self) -> f64` = rock cells of the rock layer × `CELL_M`² × `cfg.layer_depth_m(Layer::Rock)` × 1000.

- [ ] **Step 1: Compute the value.** On the commit before this task, make the default tank (`reef new --seed 7`) and, in a scratch test or a short `cargo run` of a throwaway binary (not committed), compute today's `area_m2` (as `seed_copepods` computes it) and `rock_litres`. `copepods_per_l_rock = 5000 × area_m2 / rock_litres`, rounded to two significant figures. Write both numbers into the changelog entry.
- [ ] **Step 2: Write the failing tests** in `world.rs`:
  - `copepods_follow_rock_volume_not_surface`: two tiny worlds with the same number of rock cells in the rock layer, one in a single block and one in several separate pieces (set cells on a copy of `small_world_with_copepods`'s grid, then reseed with `seed_copepods`): the same number of copepods (± 1), although rock surface differs.
  - `a_tank_without_rock_gets_no_copepods`: the rock layer's rock cells set to water → `seed_copepods` places none and does not panic.
  - `params.rs`: the NaN refusal names `animal.copepods_per_l_rock`.
- [ ] **Step 3: Run** — expect FAIL.
- [ ] **Step 4: Implement.** Replace the parameter (unit: "real copepods (Tisbe) per litre of rock in the rock layer, taken from live_rock.dead_c"; source: the old assumption's text plus "converted 2026-12-08 from 5000 per m² of rock surface so the default tank starts with the same count; by volume because the keeper's rock may be many small or few large pieces (owner, 2026-12-08)"). `seed_copepods`: real wanted = `copepods_per_l_rock × rock_litres`, representatives = round(real / represents). `v9::AnimalParams::upgrade` converts a format 9 tank's `copepods_per_m2_rock` by the same factor (5000 → the new default; other values scaled by `value / 5000 × new default`). Update `mutation_sigma`'s unit to "spread of the log-normal draw per dial". Changelog entry.
- [ ] **Step 5: Run** both suites — expect PASS.
- [ ] **Step 6: Commit** — "A new tank's copepods are counted per litre of rock, so the rock's cut does not change them."

### Task 6: Counts, feeding and the inspector speak of real animals and show the dials

**Files:**
- Modify: `crates/reef-core/src/world.rs` (`AnimalDay` increments at `exported`, `died`, `born`, `caught`), `crates/reef-core/src/animal/mod.rs` (`AnimalDay` docs: "real animals"), `crates/reef/src/serve/maintenance.rs` (`feeding_groups` count), `crates/reef/src/serve/inspect.rs` (`animal`), `crates/reef/src/serve/wire.rs` (protocol docs of the animal answer), `crates/reef/client/js/inspector.js`, client tests under `crates/reef/client-tests/`

**Interfaces:**
- Consumes: `AnimalDef::represents`, `AnimalDef::dials`, `Animal::dials`.
- Produces: the animal answer gains `"represents": n` and `"dials": [{"name": "...", "value": v}, …]`; `AnimalDay.born/died/caught/exported` count real animals; `GroupRation::count` of an animal group counts real animals. Protocol number stays 7 (additive; the builder may raise it if the client checks fields strictly — say so in the commit).

- [ ] **Step 1: Write the failing tests:**
  - `world.rs`: `a_caught_representative_counts_ten_and_books_its_carbon`: a Pocillopora catching one copepod (reuse the Task 8 catch test setup) → `today.caught` rises by 10, `today.caught_c` by the animal's `carbon()`.
  - `inspect.rs`: `animal_answer_names_its_representation_and_dials` → `represents` 10, five dials named as the rule's, values equal to the animal's.
  - `inspect.rs` `advice_answers_feeding_and_water`: the tisbe group's `count` is `w.animals.list.len() × 10`.
  - client test: the inspector shows a "stands for" row "10 copepods" and one row per dial.
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement.** Increments `+= u64::from(def.represents)` (born: × young count). Inspector rows: "stands for" → `${represents} animals`, then the dials by name with three significant figures.
- [ ] **Step 4: Run** both suites and the node client tests (`node --test` in `crates/reef/client-tests`, as the handoff ran them) — expect PASS.
- [ ] **Step 5: Commit** — "The day's counts and the feeding advice count real copepods, and the inspector shows what a copepod stands for and its dials."

### Task 7: Documents, speed gate, handoff

**Files:**
- Modify: `docs/superpowers/specs/2026-12-07-stage3-animal-framework-design.md` (a note at the top of sections 1, 3, 8 pointing to the 2026-12-08 design), `docs/superpowers/specs/2026-12-07-stage3-cast-design.md` (anti-goal on scripted behaviour: the owner's 2026-12-08 exception for the swarm plan), `docs/handoff-stage3-patch1-half2.md` (item 1 resolved, Task 14 without the copepod hatch)

- [ ] **Step 1: Measure the speed gate** as the handoff did: default tank (`reef new --seed 7`), `reef bench --threads 2 --steps 720` after 60 warm-up steps (run `reef bench --steps 780` and also a tank with `copepods_per_l_rock = 0` for the without figure, via a params file). Expected: with/without under 1.5×, aimed at about 1.05×.
- [ ] **Step 2: Time both normal suites**; expected under 8 minutes together.
- [ ] **Step 3: Update the documents** with the measured numbers (ms with, ms without, ratio, representatives on the default tank).
- [ ] **Step 4: Commit** — "The speed gate passes with copepods as representatives; the designs and the handoff record the change."

The patch's on-demand 30-day side-world check is not part of this plan: it waits for the owner (CLAUDE.md, stage 3 exception) together with the picture's acceptance.
