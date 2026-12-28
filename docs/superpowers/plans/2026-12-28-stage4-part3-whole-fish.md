# Stage 4, part 3: the whole fish, Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The gramma hunts, startles, finds a better hole, is drawn and explained on the page, and can be bought.

**Architecture:** Hunting and startling go into `animal/gramma.rs`, its choices still by the crab's network
code, refitted once for one more input. The page gets the fish through the animals picture and the falling food
through a picture of its own; the fish is drawn by a new `client/js/gramma.js`.

**Tech Stack:** Rust, release builds; plain JavaScript without a build step.

**Spec:** `docs/superpowers/specs/2026-12-27-stage4-royal-gramma-design.md`, sections 2, 3 and 7. Built only
once the second learning test has passed (`docs/gates-stage4.md`). Execution: native, in one session.

## Global Constraints

- CLAUDE.md: unit tests on tiny worlds, a few steps; both suites under 8 minutes; release only.
- Numbers go into the species file with a source, "assumption" or "author's call", and into
  `docs/params-changelog.md`, before any simulation that uses them.
- Random draws from `Rng::new(cfg.seed ^ SALT, step, id)`; every mole booked (`drift_since` below 1e-9 in tests).
- Format 29 grows in place; protocol becomes 15. No release before part 4.
- The gate of the fitted network stays: 90 % of samples, 80 % of the hard ones.
- The multi-day check is part 4's, not run here.

## Author's calls and assumptions

| number | value | reason |
|---|---|---|
| prey | copepods, amphipods and worms outside the rock, front and rock layer | spec |
| chance a strike succeeds | copepod 0.5, amphipod 0.5, worm 0.9 | assumptions; clownfish larvae of 14 days catch 30 % of adult copepods and 90 % of nauplii (srep33585) |
| time per strike | 5 s, as for morsels | as now |
| sees prey from | 20 cm | assumption: they are far smaller than a morsel is bright |
| dart | 5 times its cruising speed | spec: "several times" |
| startled for | 180 s in its hole | spec: "a few minutes" |
| a jump in light | the lamp's light at the surface changes by a fifth of its scale in a step | author's call; the lamp's own ramps are far slower |
| prey worth going for | one copepod in sight; five count as much | author's call |
| Disturb startles | one that sees the hand: within 50 cm, no rock between, not in its hole or the dark | author's call |
| a better hole | a crevice for one that has only a place on the rock's face | author's call: were nearness to the food better, it would move to the ring and the waiting could not be measured |

**Found by the review:** no harm in the simulation is sharp enough to startle it (foul water harms slowly); the
reflex stays for what may. A tank without rock cannot be made, so only "every hole taken" is tested.

**Left out:** drifting larvae. They are counts mixed in the open water and have no place to strike at.

## Review Focus

1. No prey and no food for weeks: it starves and dies, its carbon is booked. Task 1.
2. Two animals after one prey: it is caught once (crabs strike first). Task 1.
3. The lamp fails or is switched at noon: it hides, and comes out again when the light stays. Task 2.
4. A tank without rock, or with every hole taken: the shop's fish lives in open water. Task 4.
5. A page of protocol 14, or a fish whose picture has not come yet: no crash. Task 5.

### Task 1: It hunts

**Files:** modify `animals/gramma/species.toml`, `animal/species.rs`, `animal/gramma.rs`, `animal/mod.rs`.

**Produces:** `GrammaDef { catch: Vec<Catch { species, chance }>, prey_sight_fine: f32 }`; prey names go into
`eats_animals`; input `GIN_PREY = 23` (`much` of the prey carbon in sight); `AnimalSpeciesDay { by_fish, by_fish_c }`.

- [ ] Tests: `it_catches_prey_in_reach` (chance 1: the copepod is gone, its carbon in the gut, books close);
  `a_strike_can_miss` (chance 0: nothing caught, the time is spent); `it_does_not_see_prey_through_rock`;
  `a_full_fish_catches_nothing`; `it_starves_without_food`.
- [ ] Implement in `fish_eat`: morsels first, then the nearest prey. `Forage` follows morsels, else prey.
- [ ] `seed_rule`: after `Wait`, prey in sight with a gut below `SEED_WAIT_GUT` is `Forage`.
- [ ] Commit.

### Task 2: It startles, and looks for a better hole

**Files:** modify `animal/gramma.rs`, `world.rs` (`Command::Disturb`), `animal/species.rs`.

**Produces:** `FishState { startled_s: f64, light_before: f32 }`, `gramma::startle(w, layer, x, y)`.

- [ ] Tests: `a_sudden_light_sends_it_home` (darts, faster than cruising, hidden, out again after 180 s);
  `the_keepers_hand_startles_only_what_sees_it`; `new_harm_startles`; `sunrise_does_not_startle`;
  `exploring_it_takes_a_crevice_for_a_place_on_the_face`.
- [ ] Implement; commit.

### Task 3: Its network again

- [ ] `varied` and `HARD` get prey in sight. Run `reef seed-gramma` once (6 minutes); the gate test passes; commit.

### Task 4: Shop and feeding

**Files:** modify `world.rs` (`buy_forager`), `species.toml` (`sold = true`), `serve/maintenance.rs`, `serve/inspect.rs`.

- [ ] Tests: `the_shop_sells_one_gramma` (the second is refused; at `c_bought`; in the nearest open cell to the
  place; hides in a hole after some steps); `no_gramma_into_foul_water` (ammonia or nitrite above the
  species' floor without stress: refused, with the reason); `a_fish_gets_two_meals` (feeder at 10:00 and
  16:00, half the day's food each; without a fish one at noon); `an_empty_tank_without_rock_takes_it`.
- [ ] Implement; commit.

### Task 5: On the wire

**Files:** modify `serve/animals.rs`, `serve/pictures.rs`, `serve/wire.rs`, `serve/inspect.rs`,
`client/js/{animals,protocol,stream}.js`.

**Produces:** animals picture tail after the crabs: `u32 m`, then `id: u32`, `state: u8` (bits 0 to 2 its choice, 3
hidden, 4 startled), `length: u8` mm; picture 10: `u32 n`, then `x: u16`, `y: u16` tenths of a fine cell a morsel;
`/api/animal/{id}` gains `"fish": { doing, hidden, startled, gut, length_mm, expects: [[24 hours] per column] }`.

- [ ] Tests on both sides of each; protocol 15; commit.

### Task 6: On the page

**Files:** create `client/js/gramma.js`, `client-tests/gramma.test.mjs`; modify `client/js/{coralscene,inspector,shop,ghost}.js`.

**Produces:** `grammaSprite({ lengthMm, headingRad, darting, tilt })`, `GRAMMA_REFLECTANCE`.

- [ ] Tests: 33 px long at 50 mm and 53 at 80; mirrored to the left; violet in front, yellow behind; hidden in its hole not drawn.
- [ ] Morsels drawn as falling food; the inspector's facts and memory map; the shop's card and ghost.
- [ ] Screenshots of a tank with the fish by day, at a meal, and the inspector, for the owner's judgement; commit.

### Task 7: Close

- [ ] Speed: a stretch of one tank at noon with and without the fish, at most a tenth more.
- [ ] Both suites once; one fresh reviewer; fixes; push; report to the owner.
