# Stage 4, parts 1 and 2: food at a place, and the learning test, Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Meals enter the tank at one place and fall from there; a simple swimming gramma with a
food memory is tested on learning where and when they come.

**Architecture:** Meals become `Morsel`s in a new `food.rs`, held in `World::food`, and crumble into
the open water's particles. The gramma is a forager (species 6) with `Forager::fish`, run by a new
`animal/gramma.rs`; its memory is `animal/food_memory.rs`, pure functions without a `World`. It
chooses with the crab's network code (`crab_net`), its first network fitted as the crab's.

**Tech Stack:** Rust, release builds.

**Spec:** `docs/superpowers/specs/2026-12-27-stage4-royal-gramma-design.md`, sections 1 to 4 and 7.
The owner approved parts 1 and 2 to be built in one go (2026-12-28), up to the learning test's result.
Execution: native, in this session.

## Global Constraints

- CLAUDE.md: unit tests on tiny worlds, a few steps; both suites under 8 minutes; release only.
- Every number has a source, "assumption" or "author's call", entered in `docs/params-changelog.md`
  before any simulation that uses it.
- Random draws from `Rng::new(cfg.seed ^ SALT, step, id)`; the same on any thread count.
- Every mole booked: `drift_since` stays below 1e-9 in the tests here.
- Format 29 carries a format 28 tank over; it grows in place until the release after part 4.
- The gramma is species 6, not sold and not in live rock. No hunting, no page, no startling yet (part 3).
- The learning test's condition is the spec's, unchanged.

## Measured before planning

In a half tank (seed 10) water at the surface moves 5 to 10 cm/s, so loose food goes round the tank
in about 20 seconds: food let in at three different places gave nearly the same map of food. A place
to wait at would not exist. **Author's call:** the feeding spot is a floating **feeding ring**, as keepers
use. Morsels float in it for a while (each a drawn time, mean 2 min, at most 10) and then sink and drift.

## Author's calls and assumptions (frozen with this plan)

| number | value | reason |
|---|---|---|
| morsels a meal | one per mg of dry food, 1 to 200 | small pellets are of that size; the spec's most |
| time afloat | exponential, mean 120 s, at most 600 s | assumption: food soaks before it sinks |
| sinking | 0.01 m/s | assumption: soaked small pellets |
| half-life | 600 s, afloat too | spec |
| ring | the calmest front surface, 10 cm from the walls and a fifth of the length from the overflow | author's call |
| memory places | 33 fine cells (10 cm) long, three heights; 24 hours, each blurred by 0.6 h | spec; the toy |
| memory rate | 0.2 a ten minutes of looking | the toy |
| food that counts as half of "much" | 2.5e-4 mol C | half a day's need of a 5 cm fish |
| gramma's body | the species file | sources there |

## Review Focus

1. A meal in a tank whose ring stands over coral or rock that grew: the food still falls. Task 1.
2. A tank saved in the middle of a meal goes on the same. Task 1.
3. No light all day, or no meal ever: the fish stays in its hole; its memory stays finite. Task 3.
4. No free hole: the fish does not fail, it stays in open water. Task 3.
5. Rock or coral closes the fish's cell or its way: it does not end up inside. Task 3.

### Task 1: Food falls at a place

**Files:** create `crates/reef-core/src/food.rs`, `src/save/v28.rs`; modify `equipment.rs`, `world.rs`,
`save/mod.rs`, `lib.rs`, `measure.rs` (format number).

**Produces:** `food::Food { ring: u16 /* fine x */, morsels: Vec<Morsel> }`,
`food::Morsel { layer: Layer3, x: f32, y: f32, afloat_s: f32, left: [f64; 3] /* C N P */ }`,
`Food::elements() -> Elements`, `food::ring_place(&World) -> u16`,
`equipment::feed(grams, pool, food, seed, step, ledger, p)`, `World::food_turn(&mut self)`, `World::food`.

- [ ] Tests in `food.rs`: `a_meal_starts_in_the_ring` (a fifth dissolved, the rest in one morsel a mg,
  at most 200, within 4 cm of the ring at the surface); `food_sinks_and_crumbles` (after 60 steps about
  half is in the water or below; the books close to 1e-9); `the_ring_keeps_off_the_overflow_and_the_walls`;
  `food_under_coral_still_leaves` (every cell under the ring closed: crumbles, nothing lost).
- [ ] Tests in `save/mod.rs`: a saved half-eaten meal resumes byte for byte; a format 28 tank opens as 29.
- [ ] Implement; the existing tests that read `PomC` right after a meal count `food` too.
- [ ] `cargo test -p reef-core --release`; commit.

### Task 2: The food memory

**Files:** create `src/animal/food_memory.rs`.

**Produces:** `FoodMemory::new(length_fine: usize)`, `places(&self) -> usize`,
`middle(place) -> (f32, f32)`, `place_of(x, y) -> usize`, `see(place, hour: f64, amount: f32, dt_s: f64)`,
`expects(place, hour) -> f32`, `best(hour) -> Option<(usize, f32)>` (the strongest over the next half hour),
`check() -> Result<(), String>`.

- [ ] Tests: `it_learns_the_hour_and_the_place` (14 days of looking all day at two places, food at one at 10:00 for 15 min:
  `best(9.75)` is that place, at least five times what it expects there at 14:00);
  `it_forgets_what_stops_coming` (7 more days without: below half); `an_empty_memory_expects_nothing`;
  `midnight_is_no_edge` (food at 23:50 is expected at 00:10).
- [ ] Implement; run; commit.

### Task 3: The simple gramma

**Files:** create `animals/gramma/{species,sheet}.toml`, `src/animal/gramma.rs`; modify `animal/mod.rs`,
`animal/species.rs`, `animal/rule.rs`, `world.rs`, `animal/crab.rs` (`resp_mult`), `save/v28.rs`.

**Produces:** `Forager::fish: Option<Box<FishState>>`, `AnimalDef::gramma: Option<GrammaDef>`,
`Rule::Gramma`, `gramma::Doing { Hide, Hover, Forage, Wait, Explore }`, `gramma::seed_rule`,
`gramma::fish_turn(w, cache, def, f)` (senses, remembers, chooses, swims),
`gramma::fish_eat(w, foragers)`, `gramma::add(w, layer, x, y) -> Option<u64>`.

- [ ] Tests: it goes round a rock to its hole and is hidden there; never inside rock or coral; hides in
  the dark; eats morsels in reach until full and the books close; goes to the place its memory expects food
  at; a fish with `remembers` off keeps an empty memory; no free hole; saved and loaded it goes on the same.
- [ ] Implement; run; commit.

### Task 4: Its first network

**Files:** modify `animal/crab_fit.rs` (weights of samples as a parameter); create
`animal/gramma_fit.rs`, `animals/gramma/{stock,samples}.bin`, `crates/reef/src/seed_gramma.rs`.

- [ ] Test: the shipped network agrees with `seed_rule` in 90 % of samples it was not fitted to and 80 % of
  the important ones (food in sight, food expected, dusk and dawn).
- [ ] `reef seed-gramma`, run once; commit the network.

### Task 5: The learning test

**Files:** create `crates/reef-core/tests/gramma_check.rs` (ignored), `docs/gates-stage4.md`.

- [ ] Write the conditions into `docs/gates-stage4.md` before the run (the spec's, with what "at the
  spot" means in cells).
- [ ] Run the full suites once, then the test: 3 seeds, with and without the memory, 21 days.
- [ ] Record the result as it is; report to the owner.
