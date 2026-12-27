# Stage 3, patch 5c: the crab arrives, Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every tank gets a pair of crabs, the shop sells them, the page draws and explains them,
their young have a fair chance, and the 30-day check says whether learning helps.

**Architecture:** The larvae's food is measured first and their feeding changed by a rule fixed
here. The pair comes through one function used by new tanks and by the upgrade to format 28. The
page learns of crabs through a short tail on the animals picture (protocol 14) and a `crab` part
in the animal answer. The check is a probe outside the normal suite.

**Tech Stack:** as plans 5a and 5b; the page is plain JavaScript modules tested with node.

**Spec:** `docs/superpowers/specs/2026-12-19-stage3-patch5-crab-design.md`, sections 7 to 9 and
the hatchery line of its goals. Before it: `docs/handoff-stage3-patch5.md`.

## Global Constraints

- All of plans 5a's and 5b's: unit tests on tiny worlds, in release, both suites under 8 minutes;
  every number with a source, "assumption" or "author's call", entered in
  `docs/params-changelog.md` before any simulation that uses it; every mole booked; draws keyed
  by seed, step and id; the crab stays species 5.
- **Always one male and one female** come with live rock and with format 28 (owner, 2026-12-20).
- Format 28 may still change in place; formats up to 27 must load. Nothing is deployed, pushed or
  merged without the owner's word.
- Species other than the crab behave as before.
- The network's gate stays at 90 % and 80 %; after three failed fits stop and report.
- **Runs of tank days in this plan are two:** Task 1's measurement (20 tank days, one tank; the
  owner's approval of this plan is its approval, since CLAUDE.md grants the patch one check) and
  Task 12's 30-day check. Nothing else runs a whole tank day, except Task 3's fit.

## Author's calls (frozen with this plan)

| number | value | reason |
|---|---|---|
| Larva's clearance, if Task 1 calls for it | `clearance_m3_s × c_each / c_egg` | its breathing already grows with its carbon; a clearance that does not caps its size (5b's review) |
| `SEED_YOUNG_FED` | reserve 0.4 | a young crab with more stays hidden at night too; twice the reserve at which any crab leaves its shelter by day |
| Rock's pair | adults at `c_adult`, half the greatest reserve, start of the adult stage, moult at a drawn time of its cycle | as a bought crab; the spec asks for random moult phases |
| Paying for the pair | from the pores' dead material, at most half of it; the rest booked as imported | "always" (owner) goes before "paid from the pores" (spec) |

Two facts to work with. With today's fixed clearance, food carbon (drifting cells and particles)
of 5.7e-3 mol per m³ holds an egg's weight and 2.75e-2 reaches `settle_c`, at 25 °C. With the
clearance above, 5.7e-3 holds the weight at every size, 6.7e-3 reaches `settle_c` within 30 days
and 7.6e-3 within 15.

## Review Focus

1. An old tank with little dead material, or with `max_foragers` nearly full, is upgraded: it gets
   both crabs with closed books, or none and a note that says so; never one. Tests in Task 5.
2. A crab is bought onto the front glass, where it cannot walk: refused in plain words. Test in
   Task 6.
3. A visitor clicks where a crab hides: nothing is picked and nothing drawn, unless the animals
   layer is on. Test in Task 8.
4. A page of protocol 13 meets the new server, and the new page an animals picture without
   crabs: the first says "reload", the second draws as before. Tests in Task 7.
5. The inspector is asked about a crab that just settled, is soft, or carries a brood, and about
   one that dies while open: every field finite, then "gone". Test in Task 9.

---

### Task 1: The food in a matured tank

**Files:** Modify `crates/reef-core/tests/crab_probe.rs`, `docs/gates-stage3.md`.

- [ ] **Step 1:** Probe `watch_food` (ignored; `WORLD`, `DAYS`, `FEED_G`): for each tank day the
  mean over its minutes of drifting cells and of `PomC`, mol C per m³ of open water, the lowest
  hour's and the highest hour's mean, and the temperature.
- [ ] **Step 2:** Try it on one hour of the default tank. Expected: finite numbers above 0, books
  closed to 1e-6.
- [ ] **Step 3:** In the background, on 4 threads: the default tank (`reef new --seed 7
  --start-unix 0`) with patch 4's lamp and feeding (0.18 g a day in two meals), without crabs, 20
  days. Tasks 4 to 10 go on meanwhile. F is the mean of days 11 to 20.
- [ ] **Step 4:** Record F and the daily table. **Commit** `Patch 5c: the larvae's food measured`.

### Task 2: Larvae that clear more as they grow

**Files:** Modify `animal/larvae.rs`, `animals/crab/species.toml`, `docs/params-changelog.md`.

**The rule, fixed before F is known:** F at or above 2.75e-2: change nothing and skip to the
record. F below it: make the change. If F is also below 6.7e-3, larvae will still not settle:
make the change, write it down for the closing report, and tune nothing else.

- [ ] **Step 1: Write the failing tests:** `a_larger_larva_clears_more` (at the same food a larva
  of 4 × `c_egg` takes 4 times the carbon of one at `c_egg`, to 1e-9, below its ration);
  `at_egg_size_nothing_changes` (same intake as today's constant); extend
  `zoeae_grow_on_what_they_eat` with food of 8e-3 mol C per m³ held for 15 days through
  `step_water` and `larvae_feed` alone: it reaches `settle_c`; at 5e-3 it never does.
- [ ] **Step 2–4:** run (FAIL), implement in `larvae_feed`, run (PASS).
- [ ] **Step 5:** Changelog entry with F and the rule. **Commit** `Patch 5c: larvae clear by size`.

### Task 3: Young crabs that hide more, and the first network again

**Files:** Modify `animal/crab.rs` (`seed_rule`, `SEED_YOUNG_FED`), `animal/crab_fit.rs`,
`animals/crab/stock.bin`, `samples.bin`, `crab_probe.rs`, records.

- `seed_rule`: after "home before dawn", a crab that is not adult and has
  `CIN_RESERVE > SEED_YOUNG_FED` shelters. Hungry young ones forage as now.
- `record`: every fourth crab is young (stage 0, half the young stage's carbon). `varied`: one in
  four samples has `CIN_ADULT` 0 and then `CIN_MATE` 0. `HARD` gains `("young at night",
  CIN_ADULT < 0.5 && CIN_LIGHT <= SEED_DAY_LIGHT)`.
- [ ] **Step 1: Write the failing tests:** `a_fed_young_crab_stays_in_at_night`,
  `a_hungry_young_crab_goes_out` (reserve 0.4 and below), `an_adult_is_as_before` (the rule on
  200 varied adult samples against its old answers), and `the_shipped_network_hides_the_young`
  (three night hours, reserve 0.7, hidden and not: most likely `Shelter`). The last fails until
  Step 3.
- [ ] **Step 2:** Implement the rule and the recording; the first three pass.
- [ ] **Step 3:** `reef seed-crab --out crates/reef-core/animals/crab` in the background (about 9
  minutes). Gate as before. Record all agreements by kind.
- [ ] **Step 4:** Probe `watch_young` (ignored): 20 settlers beside 2 adults for the first 5 night
  hours, with settlers' reserve at 0 and at 0.7, with the old network and the new, 3 seeds each;
  count those caught. 5b's review saw 4 of 20 caught. Record the four means. If the new network
  does not lower the count at reserve 0.7, say so in the closing report; do not tune.
- [ ] **Step 5: Commit** `Patch 5c: young crabs hide more`.

### Task 4: The pair in a new tank

**Files:** Modify `world.rs` (beside `seed_rock_trochus`), `testutil.rs`,
`crates/reef/src/lib.rs` (`test_world`), `docs/params-changelog.md`.

**Interfaces, produced:** `World::seed_rock_crabs(&mut self) -> bool`: puts both or neither.
Draws from a new `SALT_ROCK_CRABS`.

- A female and a male in two distinct shelters (`crab::shelters`), `hidden`, `home` set, doing
  `Shelter`; body and paying as in the table; shells booked as imported, as the trochus's.
- Called from `create_with`, last, so that the trochus's and polyps' draws stay. Not from
  `create_without_rock_foragers` nor `create_without_rock_polyps` (the hatchery and the small
  test worlds hold no crab); their doc comments say so.
- Neither comes if there are fewer than two shelters or `max_foragers` leaves no room for two.
- [ ] **Step 1: Write the failing tests:** `live_rock_brings_a_pair` (seeds 1 to 5 of the
  smallest tank: one female, one male, both hidden in different shelters, moult times differ);
  `the_pair_is_paid_or_imported` (with rich, poor and no dead material: what the pores lost plus
  what was imported is what the crabs hold, C, N and P to 1e-12, at most half the dead material
  taken); `no_room_no_crabs`; `the_same_seed_brings_the_same_pair`.
- [ ] **Step 2–4:** run (FAIL), implement, run (PASS). Then the whole of both suites once: a new
  tank now holds foragers, so tests that counted them may need a new expectation. Change only
  counts that the pair explains.
- [ ] **Step 5: Commit** `Patch 5c: live rock brings a pair of crabs`.

### Task 5: The pair in an upgraded tank

**Files:** Modify `save/v27.rs`, `save/mod.rs`.

**Interfaces, consumed:** `seed_rock_crabs`. **Produced:** `v27::World::upgrade(self) ->
(World, String)`, the note naming what happened.

- A tank of format 27 or older gets the pair as a new tank does, if it has room; otherwise the
  note says that no crabs came and why.
- [ ] **Step 1: Write the failing tests:** `an_old_tank_gets_a_pair` (the stored `format26.reef`
  and `format17.reef`: one of each sex, all else as before the crabs, `drift_since` below 1e-12
  over 6 steps); `a_full_tank_gets_none_and_says_so`; `a_tank_of_format_28_gets_no_second_pair`
  (save, load, count).
- [ ] **Step 2–4:** run (FAIL), implement, run (PASS); adapt the older formats' comparisons as
  `aiptasia_as_upgraded` does for the polyp.
- [ ] **Step 5: Commit** `Patch 5c: older tanks get the pair`.

### Task 6: Shop and Remove

**Files:** Modify `world.rs` (`buy_forager`), `crates/reef/src/serve/inspect.rs`
(`animal_feeds_on`), `client/js/shop.js`, `client/js/ghost.js`, `animals/crab/sheet.toml`.

- `buy_forager` refuses `glass` for a species with `walks_glass = false`: "a crab cannot stand on
  the glass". A bought crab comes in doing `Shelter` and goes looking for one.
- The crab's `feeds_on` adds "coral polyps"; its sheet gains a care line: it may be sold, but many
  keepers take it out, and a pair already came with the rock.
- [ ] **Step 1: Write the failing tests:** `a_crab_is_bought_and_seeks_shelter` (sex drawn by
  `female_share`, over 40 purchases both occur; imported to the mole); `no_crab_on_the_glass`;
  `a_removed_crab_takes_her_brood_along` (through `RemoveAnimal`); in `shop.test.mjs`
  `the_shop_offers_the_crab_and_not_on_the_glass`.
- [ ] **Step 2–4:** run (FAIL), implement, run (PASS). **Step 5: Commit** `Patch 5c: crabs in the
  shop`.

### Task 7: Protocol 14

**Files:** Modify `serve/animals.rs`, `serve/wire.rs`, `serve/living.rs`, `client/js/protocol.js`,
`client/js/animals.js`, `client/diag.html`, `client/js/sheets.js`, tests that name 13.

- The animals picture gets a tail after its animals: `u32 m`, then per crab, in forager order,
  `id: u32` and `state: u8`: bits 0 to 2 what it is doing (`Opt` order, 0 to 5), bit 3 hidden, bit
  4 soft, bit 5 carrying a brood. `parseAnimals` returns `crab: Map(id → { doing, hidden, soft,
  brood })`.
- `living.rs` names a crab species' empty shells `"shed_shells"` and gives `"shells": 0`, so that
  a moult is not read as a death; `brooding` counts females with eggs. The page says "shed shells".
- [ ] **Step 1: Write the failing tests:** `the_picture_tells_what_crabs_do` (each bit),
  `a_picture_without_crabs_ends_with_a_count_of_none`, `a_moult_is_no_dead_crab`; in
  `animals.test.mjs` a round trip with crabs, one without, and a cut tail (null).
- [ ] **Step 2–4:** run (FAIL), implement, run (PASS). **Step 5: Commit** `Patch 5c: protocol 14`.

### Task 8: The crab drawn

**Files:** Create `client/js/crab.js`, `client-tests/crab.test.mjs`; modify `client/js/coralscene.js`,
`client/js/animals.js`, `client/js/palette.js`.

**Interfaces, produced:** `crabSprite({ headingRad, young, doing, soft, brood, view }) ->
{ w, h, px, ax, ay }` and `CRAB_REFLECTANCE`, as `elasmopus.js` gives them.

- An adult is 8 art pixels wide without its legs, a young one 4. It walks sideways: the body stays
  level and only the legs change with the heading. Claws are raised while it hunts or nips, a soft
  crab is pale, eggs show under a brooding female. On the rock's face it is seen from above.
- A hidden crab is neither drawn nor picked; with the animals layer on, both (Review Focus 3).
- [ ] **Step 1: Write the failing tests:** sizes, a mirror image for the opposite heading, that
  each of `soft`, `brood`, claws raised changes the pixels, every palette index in range, and
  `a_hidden_crab_is_neither_drawn_nor_picked`.
- [ ] **Step 2–4:** run (FAIL), implement, run (PASS).
- [ ] **Step 5:** Screenshots of day, night, a hunt and a brooding female in a local browser, for
  the owner to judge; the look does not hold up later tasks. **Commit** `Patch 5c: the crab drawn`.

### Task 9: The crab in the inspector

**Files:** Modify `serve/inspect.rs`, `serve/wire.rs`, `client/js/inspector.js`; `animal/crab.rs`
(a public `preferences`).

**Interfaces, produced:** `crab::preferences(w: &World, f: &Forager) -> [(Opt, f32, f32); 6]`: for
what it senses now, the chance of each choice by its learned network and by its starting one.

- `GET /api/animal/{id}` of a crab gains `"crab"`: `doing`, `hidden`, `soft_h`, `next_moult_days`,
  `reward_today`, `reward_yesterday`, `eggs`, `hatch_days`, `choices: [{name, now, at_first}]`.
- The card shows them in plain words, and the choices as "graze 41 % (at first 35 %)". For a crab
  it leaves out "resting after spawning" and the rule's dials.
- [ ] **Step 1: Write the failing tests:** `a_crab_answers_what_it_does_and_prefers` (both sets
  sum to 1; equal for a crab that has not learned, different after one weight is changed);
  `every_crab_answers_finite_numbers` (Review Focus 5); in `inspector.test.mjs`
  `a_crabs_card_reads_plainly` and `a_crab_that_died_is_gone`.
- [ ] **Step 2–4:** run (FAIL), implement, run (PASS). **Step 5: Commit** `Patch 5c: a crab
  explained`.

### Task 10: A real crab in the corals' hatchery

**Files:** Modify `crates/reef/src/hatch/side_world.rs`, `hatch/mod.rs`.

- The three daily disturbances give way to one adult crab with the starting network, in the
  shelter nearest the frag, learning but never replaced by young. `Settings.disturb_per_day`
  becomes `crab: bool`, on by default.
- Before every step its reserve and harm are put back to their starting values: the side world's
  films do not regrow, and a starved crab would stop nipping halfway (author's call).
- No hatch is run here; the corals' re-hatch is its own step after the patch.
- [ ] **Step 1: Write the failing tests:** `the_side_world_has_one_crab_near_the_frag`;
  `its_nip_takes_tissue` (forced to `Nip` beside the frag: the frag loses host carbon);
  `the_crab_does_not_starve` (a few steps from a set low reserve); `the_same_seed_scores_the_same`.
- [ ] **Step 2–4:** run (FAIL), implement, run (PASS). **Step 5: Commit** `Patch 5c: a crab in the
  hatchery`.

### Task 11: The check prepared, speed, records, final review

**Files:** Modify `crab_probe.rs`, `docs/gates-stage3.md`, `docs/handoff-stage3-patch5.md`.

- [ ] **Step 1:** Probe `crab_check` (ignored; `SEED`, `DAYS`, `LEARN`, `OUT`), one JSON line a
  tank day. The default tank of that seed, fed as in Task 1; the rock's pair taken out; 8 adults,
  4 of each sex, drawn shelters and moult times, the same for `LEARN=1` and `LEARN=0`. With
  `LEARN=0` every crab, settlers too, has `learning` off.
- [ ] **Step 2: What it writes:** all of the spec's section 9 list, and: larvae's `c_each` by
  cohort, food as in Task 1, young crabs settled, caught and alive, matings, and the crabs'
  preferences at noon and midnight. The gain of a run is the 8 first crabs' structure, reserve and
  carried eggs at day 30, plus the carbon of the broods they released, less what they started
  with; a dead crab counts with what it released and nothing else.
- [ ] **Step 3:** A trial of one tank hour each way. Expected: the same tank at the start, books
  closed, every field present.
- [ ] **Step 4:** Both suites timed (under 8 minutes); half a tank day of `reef bench` with and
  without the pair, side by side. Records. **Commit** `Patch 5c: the check prepared`.
- [ ] **Step 5:** The fresh final review of the whole plan and its fixes, as the executing skill
  says, **before** the check, so that the check runs on the finished program.

### Task 12: The 30-day check, once

- [ ] **Step 1:** Seeds 7, 8 and 9, each with and without learning: 6 runs at once in the
  background, 2 threads each, `nice -n 10` (patch 4's took about 85 minutes alone; six at once may
  take longer).
- [ ] **Step 2: Judge by the conditions fixed in the spec:** the learners gain more in all 3 seeds,
  and pooled by at least a tenth of the twins' gain (of its size, if that is negative); in the
  first 3 days the share of daylight hours outside is at most a fifth of the night's. A prey
  species below 10 % of patch 4's count at day 30 counts as eaten out.
- [ ] **Step 3:** Record everything, passed or not, in `docs/gates-stage3.md`. **If learning does
  not pay, or a prey species is eaten out, change nothing, stop and bring it to the owner.**
- [ ] **Step 4:** Handoff and memory brought up to date. **Commit** `Patch 5c: the 30-day check`.
  Then ask the owner whether to open the pull request.
