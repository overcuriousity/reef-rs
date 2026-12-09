# Tisbe's Behaviour Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Tisbe searches its films by staying (slow and turning in food, fast and straight without), rises at night only to a height above the surface below it, and escapes a touched coral by one jump.

**Architecture:** The rule (`animal/rule.rs`) stays a pure function of senses, dials and body. What it lacks today comes in as senses (`animal/senses.rs::sense_rule`): its heading, a random turn drawn from its id and the step, its height above the surface below, and the side a coral touches it on. The jump is a new output that `animal/motion.rs::move_animal` turns into one displacement of `body.jump_mm`. Dials grow from 5 to 6 inside save format 14.

**Tech Stack:** Rust (reef-core), TOML species files.

**Spec:** `docs/superpowers/specs/2026-12-09-tisbe-behaviour-design.md` (amends `2026-12-08-stage3-swarm-rules-design.md`, section 2).

## Global Constraints

- Release builds and tests only; `cargo test -p reef-core --release` plus `cargo test -p reef --release` together under 8 minutes.
- Normal tests are unit tests on tiny worlds, a few steps at most; no tank-day runs.
- Every parameter value is written into `docs/params-changelog.md` before it is used (master spec 13); Task 1 does this first.
- Every number in the species file is `{ value, unit, source }`; a source is a citation with its read date, or says "author's call" / "assumption".
- Runs are identical on any thread count: random turns come from `rng::hash64`, never from a shared generator.
- Save format stays 14 (owner's ruling of 2026-12-08, design section 5); formats 9 to 13 upgrade as now.
- The rule reads only senses it uses: `sense_rule` stops filling the four tastes for Tisbe.
- Commits end with the session's Co-Authored-By and Claude-Session lines; work on branch `stage3`.

## Review Focus

- A copepod at night in a column with no solid within reach below (open water above deep sand far down, or the water's surface): the height sense is capped (1.0 m) and the scan stops; never an endless loop or NaN. Test in Task 2.
- A jump toward rock, sand, coral, the glass or the water's surface: it stops before them as any move does and never lands inside; a jump in the back layer near the overflow still exports. Test in Task 3.
- Coral touching on opposite sides (the away-direction sums to zero): the jump goes straight up, never a zero-length or NaN direction. Test in Task 2 (sense) and Task 4 (rule).
- No food at all (`SIN_FOOD_HERE` 0): full crawling speed, no turn, heading kept; food very high: speed and spread approach their limits without overflow. Test in Task 4.
- Thread counts: a world with copepods stepped 3 steps on 1 and on 4 threads ends byte-identical. Test in Task 4.

---

### Task 1: The values, written down first

**Files:**
- Modify: `docs/params-changelog.md` (new entry before the Appendix)

- [ ] **Step 1: Measure the food scale (not an outcome of behaviour).** In a throwaway test (not committed), build `testutil::small_world_with_copepods(3)`, build its cache, and for every copepod on a surface at step 0 compute `sense_rule(...)[SIN_FOOD_HERE]`; print the median, the 10th and the 90th percentile. `food_half`'s start is the median rounded to two significant figures, its range a tenth to ten times it.
- [ ] **Step 2: Write the changelog entry** "2026-12-09: Tisbe searches by staying, rises to a height, escapes by a jump (stage 3)", listing, each with its source from the design's Sources section:
  - removed dials `taste_step`, `follow_gain`;
  - `food_half` (start = the median of Step 1, range ×0.1 to ×10; author's call: the food at which it crawls at half speed is the typical food on a new tank's surfaces);
  - `turn_most` (start π/2 rad, range 0.2 to π; author's call, after area-restricted search as larger turns in a patch, Leising 2000 as cited by Bochdansky & Bollens 2004);
  - `rise_height` (start 0.15 m, range 0.05 to 1.0 m; Alldredge & King 1985);
  - `body.jump_mm` = 8.0 mm (Kiørboe et al. 2010, Table 2; four beat cycles is the author's call);
  - the dial order: `night_light`, `food_half`, `turn_most`, `rise_speed`, `rise_height`, `breed_reserve`.
- [ ] **Step 3: Commit** the changelog alone: `git commit -m "Tisbe's new behaviour numbers, written down before they are used."`

### Task 2: The senses

**Files:**
- Modify: `crates/reef-core/src/animal/brain.rs` (new sense indices; `S_IN` 24 → 29)
- Modify: `crates/reef-core/src/animal/senses.rs` (`sense_rule`, tests)

**Interfaces:**
- Produces: `SIN_HEADING` (24, the stored heading, radians), `SIN_TURN` (25, from −1 to 1), `SIN_HEIGHT` (26, metres above the nearest Solid, Surface or Coral fine cell below in its layer, capped at `HEIGHT_CAP_M = 1.0`), `SIN_CORAL_X` (27), `SIN_CORAL_Y` (28): the unit vector away from the coral cells beside it (sum of the offsets of the four neighbours that are coral, negated, normalised; `(0, -1)` = up when they cancel; both 0 when no coral touches).
- `SIN_TURN = 2 × rng::unit(rng::hash64(TURN_SALT, a.id, w.step, 0)) − 1`.

- [ ] **Step 1: Write the failing tests** in `senses.rs` tests:
  - `tisbe_senses_its_heading_and_a_turn_of_its_own`: two copepods with different ids in the same cell at the same step get different `SIN_TURN` in [−1, 1]; the same animal at the same step gets the same value twice; at the next step a different one; `SIN_HEADING` equals `a.heading`.
  - `tisbe_senses_its_height_above_the_surface_below`: an animal in open water `k` fine cells above rock (use `above_rock`, then move it up `k` cells) senses `k × FINE_M` (to 1e-6); one with no solid within 1 m below senses exactly `HEIGHT_CAP_M`.
  - `tisbe_senses_which_side_a_coral_touches`: coral to the right → `SIN_CORAL_X` = −1, `SIN_CORAL_Y` = 0; coral left and right → `(0, −1)`; no coral → `(0, 0)` and `SIN_TOUCH_CORAL` 0.
  - `tisbe_no_longer_tastes_around_it`: the four `SIN_TASTE_*` are 0; `SIN_FOOD_HERE` is still filled.
- [ ] **Step 2: Run them**, `cargo test -p reef-core --release --lib tisbe_` — Expected: FAIL (indices undefined).
- [ ] **Step 3: Implement** the indices in `brain.rs` and their filling in `sense_rule`. The height scan walks down fine cells of the animal's layer with `where_is` and stops at the first non-Water spot, at the grid's bottom, or after `HEIGHT_CAP_M / FINE_M` cells. Update `sense_rule`'s doc comment.
- [ ] **Step 4: Run** `cargo test -p reef-core --release --lib animal::` — Expected: PASS.
- [ ] **Step 5: Commit** "The copepods sense their heading, a turn of their own, their height above the surface below and the side a coral touches them on."

### Task 3: The jump

**Files:**
- Modify: `crates/reef-core/src/animal/brain.rs` (`SOUT_JUMP` = 7; `S_OUT` 7 → 8)
- Modify: `crates/reef-core/src/animal/species.rs` (`AnimalBody::jump_mm: f64`, read and validated as the other body numbers: finite and above 0)
- Modify: `crates/reef-core/animals/tisbe/species.toml` (`jump_mm = { value = 8.0, unit = "mm per escape jump", source = <Task 1's> }`)
- Modify: `crates/reef-core/src/animal/motion.rs` (`move_animal`)

**Interfaces:**
- Produces: an output `out[SOUT_JUMP] > 0.5` makes `move_animal` move the animal `body.jump_mm / 1000` metres along `(out[SOUT_DIR_X], out[SOUT_DIR_Y])` (mapped as today, normalised) in that step, in parts as any move, as an animal that holds nothing (it lets go), plus the current's drift; its own swimming is not added in that step. 0.5 (every default) is no jump.

- [ ] **Step 1: Write the failing tests** in `motion.rs` tests:
  - `a_jump_carries_the_animal_its_jump_distance`: in still open water, a jump straight up moves it `jump_mm / 1000 / FINE_M` fine cells up (to 1e-4) and leaves `on_surface` false.
  - `a_jump_stops_before_rock_and_the_glass`: a jump toward rock 2 fine cells away ends in water, before the rock; a jump up from just under the water's surface stays below it.
  - `a_jump_in_the_back_layer_at_the_overflow_exports`: as the existing overflow test, with a jump.
  - in `species.rs`: the built-in Tisbe has `jump_mm == 8.0`; a species file with `jump_mm = 0` is refused.
- [ ] **Step 2: Run them** — Expected: FAIL.
- [ ] **Step 3: Implement.** Extend every `[0.5; S_OUT]` default as needed (they stay "no jump").
- [ ] **Step 4: Run** `cargo test -p reef-core --release --lib animal::` — Expected: PASS.
- [ ] **Step 5: Commit** "A copepod can jump: one escape of its species' jump distance in a step."

### Task 4: Tisbe's rule and dials

**Files:**
- Modify: `crates/reef-core/src/animal/rule.rs` (`N_DIALS` 6, the `DIAL_*` constants in the order of Task 1, `dial_names`, `tisbe`, tests)
- Modify: `crates/reef-core/animals/tisbe/species.toml` (the six `[[dial]]` entries; `taste_step`, `follow_gain` gone)
- Modify: `crates/reef-core/src/world.rs` (fingerprint re-pins only, if they move)

**Interfaces:**
- Consumes: Task 2's senses, Task 3's `SOUT_JUMP`.
- The rule, in this order:
  1. breed as today (`DIAL_BREED_RESERVE`);
  2. coral touched: let go, `SOUT_JUMP` 1, direction `(SIN_CORAL_X, SIN_CORAL_Y)`;
  3. light below `night_light`: let go; if `SIN_HEIGHT < rise_height` swim up at `rise_speed`, else speed 0 (carried);
  4. by day off a surface: down to settle, as today;
  5. by day on a surface, with `f = food / (food + food_half)` (`food` = `SIN_FOOD_HERE`): speed `1 − f`, heading `SIN_HEADING + turn_most × f × SIN_TURN`, direction its cosine and sine, hold 1. (The design's "speed_crawl × h / (h + food)" is this speed as a share of `speed_crawl`.)

- [ ] **Step 1: Write the failing tests**, replacing `tisbe_at_its_starting_dials_moves_as_the_old_rule` and adjusting `each_dial_moves_its_behaviour` and `mutated_dials_stay_in_range_over_many_broods` to six dials:
  - `tisbe_crawls_fast_and_straight_where_there_is_no_food`: food 0, heading 0, turn 1 → speed 1, direction (1, 0.5) (right), hold 1.
  - `tisbe_slows_and_turns_in_food`: food = `food_half` → speed 0.5, heading turned by `turn_most / 2`; food 100 × `food_half` → speed below 0.01, finite.
  - `tisbe_rises_at_night_only_to_its_height`: night, height 0.1 m < 0.15 → up at `rise_speed`; height 0.2 m → speed 0, hold 0.
  - `tisbe_jumps_away_from_a_coral`: coral to the right → jump 1, direction left; coral on both sides → up.
  - `each_dial_moves_its_behaviour`: one line per dial (night_light, food_half, turn_most, rise_speed, rise_height, breed_reserve).
  - in `world.rs` tests, `copepods_step_the_same_on_any_thread_count`: `small_world_with_copepods(3)` stepped 3 steps on a 1-thread and a 4-thread rayon pool gives byte-identical `to_bytes()` (skip if such a test already exists with copepods; then make sure it does).
- [ ] **Step 2: Run them** — Expected: FAIL.
- [ ] **Step 3: Implement** the rule, the dial constants and names, and the species file's dials (the values of Task 1). Rewrite the rule's doc comment with the sources of the design's Sources section. Update the species file header comment.
- [ ] **Step 4: Run both suites** — Expected: PASS, apart from pinned fingerprints if the defs' bytes moved: re-pin them with a note naming this plan.
- [ ] **Step 5: Commit** "Tisbe searches by staying, rises at night to a height above the surface below and jumps away from coral."

### Task 5: Cost and handoff

**Files:**
- Modify: `docs/gates-stage3.md` (section "Tisbe's behaviour: speed")
- Modify: `docs/handoff-stage3-patch2.md` (a short section on this change)

- [ ] **Step 1: Bench.** `reef bench --steps 780 --threads 2` on a fresh `reef new --seed 7` made by the program at this plan's base commit and by the head, each twice. Expected: the head within +5 % of the base (the rule reads fewer tastes; the height scan runs only at night). Over +25 %: stop and ask the owner.
- [ ] **Step 2: Time both suites together**; under 8 minutes.
- [ ] **Step 3: Write** the gates section (bench numbers, suite time) and the handoff section (what changed, the owner should look at the copepods at night and near corals). **Commit.**
