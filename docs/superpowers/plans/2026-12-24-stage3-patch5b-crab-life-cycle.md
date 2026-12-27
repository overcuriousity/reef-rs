# Stage 3, patch 5b: the crab's life cycle, Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Crabs moult, mate, carry a brood and release zoeae that feed and settle as young crabs
with both parents' genes; crabs fight for shelters and eat small crabs.

**Architecture:** Moult, mating and brood are state on `CrabState` and written code in a new
`animal/crab_life.rs` (`crab.rs` keeps senses, choices, hunting and nips). Meetings between
crabs run one after another in forager order after the moves. Zoeae are the existing `Cohort`s
with two genomes and a way to feed; what a drifting larva needs is split from what a spawner
into open water needs, since the crab has no free sperm.

**Tech Stack:** as plan 5a.

**Spec:** `docs/superpowers/specs/2026-12-19-stage3-patch5-crab-design.md`, sections 4 to 6.
Before it: plan 5a and `docs/handoff-stage3-patch5.md`. After it: 5c (arrival, shop, picture,
inspector, hatchery, 30-day check).

## Global Constraints

- All of plan 5a's: small unit tests in release, both suites under 8 minutes; every number with
  a source, "assumption" or "author's call", entered in `docs/params-changelog.md` before any
  simulation that uses it; draws from `Rng::new(cfg.seed ^ SALT, step, id)`; what touches another
  animal runs in forager order; every mole booked; the crab stays species 5.
- **Format 28 grows in place** (it was never deployed). Format 27 must still load: whatever
  changes shape in `Cohort` or `SpawnWater` is frozen in `save/v27.rs` first.
- Species other than the crab behave exactly as before.
- Learned weights are never inherited: young are made from the parents' `Genome` only.
- No multi-day simulation in this plan, except the seed's recording (Task 7).

## Author's calls and assumptions (frozen with this plan)

| number | value | reason |
|---|---|---|
| `moult_days_adult` | 60 days at 12 mm, in proportion to the width | assumption (spec: 2 months adult, 2 weeks young; at 3 mm this gives 15 days) |
| `moult_growth` | 1.64 times the carbon a moult | 18 % in width (*Menippe* juveniles, TW93, snippet), cubed |
| `soft_days` | 1.5 | assumption (spec: 1 to 2) |
| `moult_organic` | 0.05 of the structure | assumption: organic part of the shed shell |
| `moult_reclaim` | 0.5 of the carbonate | assumption: crabs eat part of their moult |
| `mate_scent_fine` | 100 fine cells (30 cm) | author's call: the usual scent reach of 12 mm would let a tank's one pair almost never meet |
| `broods_per_mating` | 2 | assumption (spec: one carried, one stored) |
| zoea: days to settle, most days | 15, 30 | *Xantho poressa* at 25 C (NO21); 30 is an assumption |
| zoea: clearance | 2.3e-10 m³/s (20 mL a day) | assumption |
| zoea: greatest ration | 1.0 of its carbon a day | assumption |
| zoea: carbon able to settle | 1.2e-6 mol | assumption: about five times an egg |
| zoea: deaths | 0.1 a day | assumption (*Eurytium*: "negligible" in culture) |
| zoea: settling | 0.5 a day once able | author's call |
| shelter fight | the crab with more structural carbon wins; the holder at a tie | spec section 5 |

## Review Focus

1. A brooding female that dies, is removed, exported or carried over the overflow: her eggs'
   carbon goes where hers goes. Test in Task 4.
2. The father dies or is removed between mating and hatching: the brood keeps his genome. Test
   in Task 4.
3. A cohort with no food in the water: it shrinks, never settles and dies at its last day, with
   no negative or non-finite carbon. Test in Task 5.
4. Two crabs going for one shelter in the same step, or a male entering a receptive female's:
   never two holders by accident, never a fight with a mate. Test in Task 6.
5. A moult while the crab is starved, or before it reached its next size: it gets no smaller
   shell than before and no carbon from nothing. Test in Task 2.

---

### Task 1: State, species numbers and format

**Files:** Modify `animal/crab_net.rs`, `animal/crab.rs`, `animal/mod.rs`, `animal/species.rs`,
`animal/spawn.rs`, `animal/larvae.rs`, `animals/crab/species.toml`, `save/v27.rs`,
`save/mod.rs`, `docs/params-changelog.md` (all under `crates/reef-core/` but the last).

**Interfaces, produced:**
- `Genome::diet: Vec<f32>`, one preference 0 to 1 per `[[food]]` of the species, in file order;
  `starting_genome` fills it from the file; `crossover` picks and mutates each as a learning
  number; `crab_net::check` requires finite values in 0..=1 and the species' count.
- `CrabState` gains `size_c: f64` (structure its shell was made for), `sperm: Option<Box<Genome>>`
  (the father's; its broods are the existing `broods_left`) and `brood: Option<Brood>`;
  `pub struct Brood { eggs: f64, c_each: f64, left_s: f64, father: Box<Genome> }`.
  `Forager::carbon()` counts `eggs × c_each`.
- `Cohort::parents: Option<Box<(Genome, Genome)>>`, mother first; `None` for other species.
- `pub struct LarvaDef { days, days_max, settle_per_day, mort_per_day, resp_mult, feeding:
  Option<LarvaFeeding> }`, `pub struct LarvaFeeding { clearance_m3_s, ration_per_day, settle_c }`;
  `AnimalDef::larva() -> Option<LarvaDef>` from the trochus's `[spawn]` or the crab's `[larva]`.
- `CrabDef` gains the moult and mating numbers of the table under their names there.
- `spawn::female_of` draws by `body.female_share` for a crab.

- [ ] **Step 1: Write the failing tests:** `crab_file_has_a_life_cycle` (the table's values);
  `crabs_are_of_both_sexes` (ids 0..200: 70 to 130 females; the trochus's draws unchanged);
  `a_young_crab_inherits_its_taste` (`crossover` with sigma 0 takes each `diet` value from a
  parent); `a_crab_eats_by_its_own_taste` (diet 0 for particles: a body step on particles takes
  none); `format_27_cohorts_load` (a format 27 world with a trochus cohort loads with the same
  counts and `parents == None`); `a_broken_life_state_is_refused` (`Animals::check` refuses
  non-finite or negative `size_c`, `eggs`, `c_each`, `left_s`, a wrong `diet` length, and a
  bite whose `in_s` is NaN: 5a's open review point).
- [ ] **Step 2: Run** `cargo test -p reef-core --release animal::` and `save::` — Expected: FAIL.
- [ ] **Step 3: Implement**, freezing `Cohort` and `SpawnWater` in `v27.rs` before changing them.
- [ ] **Step 4: Run** the same — Expected: PASS, the trochus's spawning tests unchanged.
- [ ] **Step 5: Commit** `Patch 5b: the crab's sexes, taste and life state`.

### Task 2: Moults

**Files:** Create `animal/crab_life.rs`; modify `animal/body.rs`, `world.rs` (`forager_body`).

**Interfaces, produced:** `moult_due_s(def, size_c) -> f64` = `moult_days_adult` ×
(`size_c`/`c_adult`)^(1/3), in s; `growth_limit(def, f) -> f64` = `size_c` × `moult_growth`, at
most the stage's target; `World::crab_moult(&mut self, f: &mut Forager, dt_s)`, called in
`forager_body` after growth.

- Between moults the body grows to `growth_limit` and no further. When `moult_s` reaches
  `moult_due_s`: `size_c = max(size_c, a.c)`, `moult_s = 0`, `soft_s = soft_days`; the organic
  share leaves the structure as particles where the crab is; half the shell's carbonate stays
  with the crab, the rest lies there as an `EmptyShell`.
- While soft its shell hardens at an even rate towards `shell_mol_per_c × c`, from the open
  water's calcium and alkalinity as `forager_body` builds shell today (none below saturation 1).
- A soft crab chooses `Shelter` and nothing else (`crab_decide`); an adult female is `receptive`
  while soft and without a brood; a softening crab drops its bite.

- [ ] **Step 1: Write the failing tests:** `a_moult_comes_by_size` (60 days at `c_adult`, 30 at
  an eighth of it); `growth_waits_for_the_moult`; `a_moult_is_conserved` (all elements to
  1e-12, an `EmptyShell` with half the carbonate); `a_starved_crab_moults_no_smaller` (Review
  Focus 5: `a.c < size_c` leaves `size_c`); `a_soft_crab_stays_in_its_shelter` (with prey and
  food near, at night); `a_soft_crab_hardens` (after `soft_days` of body steps called directly,
  within 1 % of the full shell); `only_a_soft_grown_female_is_receptive`.
- [ ] **Step 2–4:** run (FAIL), implement, run (PASS).
- [ ] **Step 5: Commit** `Patch 5b: moults`.

### Task 3: Finding a mate and mating

**Files:** Modify `animal/crab.rs` (`Around`, `CIN_MATE`, `Opt::Mate`, `is_over`),
`animal/crab_life.rs`, `world.rs` (`foragers_turn`).

**Interfaces, produced:** `Around::mate: Option<(f32, f32)>`, the way to the nearest receptive
female within `mate_scent_fine`, for an adult male that is not soft, in the front and the rock
layer alike; `CIN_MATE` = 1 − distance / `mate_scent_fine`, 0 without one;
`crabs_mate(w, foragers: &mut [Forager])`, after `crabs_nip`.

- `Mate` walks that way, crossing layers as `to_shelter` does, and ends when no female is
  sensed. Mating needs a male doing `Mate` within 2 fine cells of a receptive female, hidden or
  not: her `sperm` = his genome, `broods_left = broods_per_mating`, `receptive = false`; both get
  their own `w_mate` as reward, his choice is done. One mating per female and step.

- [ ] **Step 1: Write the failing tests:** `a_male_smells_a_receptive_female` (at 50 cells the
  sense is 0.5; 0 for a female, a young or a soft male, beyond reach, or if she is not
  receptive); `a_male_goes_to_her_and_mates` (from 10 cells, `Mate` set by hand, within 60
  steps; both rewarded once); `a_male_doing_something_else_does_not_mate`;
  `two_males_one_mating` (the first in forager order).
- [ ] **Step 2–4:** run (FAIL), implement, run (PASS).
- [ ] **Step 5: Commit** `Patch 5b: mating`.

### Task 4: The brood

**Files:** Modify `animal/crab_life.rs`, `world.rs` (`forager_body`).

**Interfaces, produced:** `World::crab_brood(&mut self, f: &mut Forager, dt_s)`, in
`forager_body` after the moult.

- An adult female with `sperm`, no brood, not soft and a reserve of at least `brood_reserve` of
  her structure lays `brood_size` eggs of `c_egg` from her reserve, or as many as it pays for;
  `broods_left` falls by one and at 0 the sperm is gone. The eggs hatch after `brood_days`,
  faster or slower by `q10`, as a `Cohort` with `larvae` set, no eggs, `parents` = (her genome,
  the father's). While she broods, `CIN_BROOD` is 1 and no moult begins; an overdue moult comes
  after the hatch. The eggs' own breathing is not modelled (author's call: 9 days of an egg's
  upkeep are a small part of its carbon); say so in the code.

- [ ] **Step 1: Write the failing tests:** `a_mated_female_lays_and_releases` (counts, carbon,
  days; the second brood without a new mating, no third); `a_thin_female_waits`;
  `the_brood_is_booked` (laying and hatching change no element's sum);
  `a_dead_mothers_eggs_go_with_her` (Review Focus 1: death, Remove and export, each conserved);
  `a_brood_keeps_its_fathers_genes` (Review Focus 2: he is removed after mating);
  `a_brooding_female_does_not_moult`; `a_brood_survives_a_save`.
- [ ] **Step 2–4:** run (FAIL), implement, run (PASS).
- [ ] **Step 5: Commit** `Patch 5b: the brood`.

### Task 5: Zoeae feed and settle

**Files:** Modify `animal/larvae.rs`, `world.rs` (`spawn_water_turn` or whatever calls
`step_water_with_o2`; `place_settler`).

**Interfaces, produced:** `larvae_feed(w: &mut World, dt_s)`, before `step_water_with_o2`.

- Each feeding cohort clears `clearance_m3_s × larvae` of drifting cells (every strain alike) and
  open-water particles, `1 − exp(−share)` of them, all cohorts sharing one step's food as the
  corals' catch does, up to `ration_per_day`. The share `body.assim` becomes `c_each` at the
  biomass ratio; the rest and any surplus nitrogen and phosphorus go to the open water as
  `body_step` books an animal's.
- A feeding larva settles only when old enough **and** `c_each >= settle_c`.
- A crab settles only on rock (`is_rock`), with `Genome` = `crossover(mother, father)` by its own
  draw, `size_c` = its carbon, no shell, soft for no time, stage young.

- [ ] **Step 1: Write the failing tests:** `zoeae_grow_on_what_they_eat` (conserved to 1e-12);
  `zoeae_without_food_never_settle` (Review Focus 3: `step_water` called with whole days,
  no world run); `a_full_ration_is_not_exceeded`; `a_settler_is_a_young_crab_of_both_parents`
  (each weight a parent's at sigma 0; two settlers differ; `Mind.now == start`; on rock);
  `trochus_larvae_live_as_before` (the same numbers as before this task, written as constants).
- [ ] **Step 2–4:** run (FAIL), implement, run (PASS).
- [ ] **Step 5: Commit** `Patch 5b: zoeae feed and settle`.

### Task 6: Crabs among crabs, and a hunt's reward on time

**Files:** Modify `animal/crab_life.rs`, `animal/crab.rs` (`is_prey`, `strike`, `choose_anew`),
`animals/crab/species.toml` (`[[prey]] species = "crab", stage = "Young"`), `world.rs`.

**Interfaces, produced:** `crabs_contest(w, foragers: &mut [Forager])`, after the moves and
before `crabs_hunt`.

- A crab that comes to hide in a shelter another crab hides in: the larger keeps it, the other
  loses its `home`, comes out and chooses anew. A male doing `Mate` at a receptive female never
  fights. Two that arrive in one step are settled in forager order.
- Only adults eat crabs, only young ones, and none that is hidden; caught at `crack_per_s`.
  Copepods and amphipods fear no more than before.
- A crab whose choice is done but whose gut is not yet digested waits, standing, for at most
  one body step before it chooses (5a's open review point), so that the catch is credited to
  the hunt.

- [ ] **Step 1: Write the failing tests:** `the_larger_crab_takes_the_shelter`,
  `the_holder_keeps_it_at_a_tie`, `two_arrivals_one_holder` and
  `a_male_does_not_fight_his_mate` (Review Focus 4); `a_grown_crab_eats_a_young_one_outside`
  (conserved; safe in its shelter; a young crab eats none); `a_hunt_is_paid_before_the_next_choice`
  (in each of the 6 phases of the body step the reward is in `mind.reward` when `learn` runs).
- [ ] **Step 2–4:** run (FAIL), implement, run (PASS).
- [ ] **Step 5: Commit** `Patch 5b: crabs among crabs`.

### Task 7: The first network again, with mates

**Files:** Modify `animal/crab_fit.rs`, `crates/reef/src/seed_crab.rs`, `animals/crab/stock.bin`,
`samples.bin`, `docs/gates-stage3.md`.

The written behaviour goes to a mate, but no crab has met one yet, so the network has never been
fitted to it.

- `record` sets half the crabs of each sex, moults at drawn phases; one in five varied samples of
  an adult gets a mate sense above 0 (`varied`). `HARD` gains `("mate near", CIN_MATE > 0)`.
- The gate stays at 90 % and 80 %. A new line in the shipped-network test: at night, an adult
  male, fed, with a mate at 0.5 most likely chooses `Mate`.

- [ ] **Step 1: Write the failing test** `the_shipped_network_seeks_a_mate` — Expected: FAIL
  with 5a's network (if it passes, say so in the ledger and refit all the same).
- [ ] **Step 2:** Run `reef seed-crab --out crates/reef-core/animals/crab` (about 8 minutes, in the
  background). If the gate fails: more epochs or 12 to 24 hidden units, never a lower gate;
  after three failed fits stop and report.
- [ ] **Step 3:** Record all agreements by kind. **Commit** `Patch 5b: the first network, refitted`.

### Task 8: Speed and records

- [ ] **Step 1:** A tank day on 2 threads with 2 crabs, and with 40 (a settled brood), each beside
  a tank without crabs as in 5a; expected under 1.5 times the tank without.
- [ ] **Step 2:** Both suites, timed — Expected: PASS, under 8 minutes.
- [ ] **Step 3:** `docs/gates-stage3.md`, `docs/params-changelog.md`, `docs/handoff-stage3-patch5.md`.
  **Commit** `Patch 5b: speed and records`.
