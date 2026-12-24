# Stage 3, patch 5d: full crabs stop eating, Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A crab eats less as its reserve fills and nothing when it is full, and a second 30-day
check says whether learning then pays.

**Architecture:** One function, `crab::appetite`, scales the four ways a crab eats. It is a reflex
in code like the others of the design's section 2; what a full crab does with its time stays the
network's choice, to be learned. No refit, no change of the save format.

**Tech Stack:** as plans 5a to 5c.

**Spec:** `docs/superpowers/specs/2026-12-19-stage3-patch5-crab-design.md`, sections 2, 5 and 9.
The first check and its causes: `docs/gates-stage3.md`, last two sections. The owner chose this
way on 2026-12-24.

## Global Constraints

- All of plan 5c's: unit tests on tiny worlds, in release, both suites under 8 minutes; every
  number in `docs/params-changelog.md` before a simulation uses it; every mole booked.
- Format 28 and the crab's first network (`stock.bin`) stay as they are.
- Species other than the crab behave as before.
- **One run of tank days: Task 3's check.** The owner's approval of this plan is its approval,
  since CLAUDE.md grants the patch one check and that one is used.
- If the check's learning condition fails again, or a prey is eaten out: change nothing, stop,
  bring it to the owner. No third check under this plan.

## Author's calls (frozen with this plan)

| number | value | reason |
|---|---|---|
| `APPETITE_FROM` | 0.8 of the fullest reserve | below it a crab eats as today; above it its appetite falls evenly to 0 at 1.0. No satiation curve of a xanthid was looked for; animals generally eat less when full |
| Check's tanks | 8 crabs, seeds 10, 11, 12, learning and not | as the first check, on tanks not seen before |
| Beside them | the rock's own pair, learning, seeds 10, 11, 12 | what a keeper's tank holds; a finding, no condition |

**Why the check keeps 8 crabs.** The proposal to the owner said 2. The numbers speak against it: at
night hungry crabs regained about 1.1e-4 mol C each in 3 hours, so a well-fed pair would be full
within days. A full grown crab gains only through broods, so "gained more over 30 days" would
measure the luck of mating, not learning. With 8 crabs food stays short enough to matter.
The pair runs show how crabs fare at a normal number.

**What may still spoil the check.** A crab starts half full, so without broods 8 crabs can gain at
most 4.8e-3 mol C. If crabs are full at the end in both runs of a seed, the condition says little
there; the report must say so and the condition still counts as written.

## Review Focus

1. A crab whose reserve is above the fullest (its body shrank): appetite 0, never negative.
2. A crab with no body carbon or a species without reserve: finite, appetite 0 to 1.
3. A full crab beside prey: nothing leaves the tank's animals, no meal is booked, `done` stays false.
4. A full crab that bites a coral: the coral still pulls in at the touch, loses nothing, and the
   choice ends.
5. A female that needs reserve for a brood (0.4 of the fullest) still reaches it.

---

### Task 1: Appetite

**Files:** Modify `crates/reef-core/src/animal/crab.rs`, `crates/reef-core/src/world.rs`
(`forager_body`), `docs/params-changelog.md`, the design's section 2 (one line in the reflexes).

**Interfaces:** Produces `pub(crate) fn appetite(def: &AnimalDef, a: &Animal) -> f64`, 0 to 1:
`((1 - reserve / (reserve_max × c)) / (1 - APPETITE_FROM))` held to 0 to 1; 0 where
`reserve_max × c` is not above 0.

- [ ] **Step 1: Write the failing tests** in `crab.rs`:
  - `appetite_falls_as_the_reserve_fills`: reserve share 0 → 1, 0.8 → 1, 0.9 → 0.5, 1.0 → 0,
    1.2 → 0; body carbon 0 → 0.
  - `a_full_crab_catches_nothing`: `sure_hunter` with prey in reach and a full reserve: the list
    keeps its prey, `gut_c` is 0, `done` is false, the species' `by_crabs` is 0; the same crab at
    reserve 0.5 catches it.
  - `a_full_crab_takes_nothing_from_the_pools`: hidden, pool well filled: heads unchanged.
  - `a_full_crab_bites_without_taking`: the touched cell's `touch` is 1, tissue unchanged,
    `done` true, no `CoralNipped` event.
  - `a_full_crab_grazes_nothing`: one body step on a film: film unchanged but for the step's own
    growth (compare with a twin world without the crab), books closed.
- [ ] **Step 2:** `cargo test -p reef-core --release --lib -- animal::crab`. Expected: the new
  tests FAIL (first: `appetite` not defined, then the assertions).
- [ ] **Step 3: Implement.** Multiply by the appetite: the hazards `strike_per_s` and
  `crack_per_s` in `strike`; `per_day` of `take_from_pools`; `nip_c` in `crabs_nip`; a crab's
  `eat` in `forager_body`.
- [ ] **Step 4:** the same command. Expected: PASS. Then both suites: PASS, under 8 minutes.
- [ ] **Step 5:** Changelog entry. **Commit** `Patch 5d: a full crab stops eating`.

### Task 2: The check says where the carbon goes

**Files:** Modify `crates/reef-core/src/animal/body.rs` (`AnimalOut`), `animal/mod.rs`
(`AnimalSpeciesDay`), `world.rs`, `crates/reef-core/tests/crab_probe.rs`.

**Interfaces:** Produces `AnimalOut::over_c`, the reserve given off as more than the body holds,
mol C, and `AnimalSpeciesDay::over_c`, its sum over the day (in memory only, not saved).

- [ ] **Step 1: Write the failing test** `what_a_body_cannot_hold_is_told` in `body.rs`: a full
  animal that eats gives `over_c` equal to its gain in `DomLC` from that source; a hungry one 0.
- [ ] **Step 2:** run it: FAIL. **Step 3:** implement, sum it in `forager_body`. **Step 4:** PASS.
- [ ] **Step 5: `crab_check`:** each species' `over_c` and `burnt_c` in the line; env `CRABS`: 8
  (default) as before, or `pair`, which keeps the rock's own two and puts in none. What takes the
  larvae is told already (the crab species' `caught` less `by_crabs`).
- [ ] **Step 6: Trial** of one tank hour, seed 10, `CRABS=8` with `LEARN=1` and `0`, and
  `CRABS=pair`. Expected: books closed to 1e-6, every number finite, 8, 8 and 2 crabs.
- [ ] **Step 7:** Repeat the scratch measurement of the gates document (tanks of day 3, all
  crabs' reserve set to full, 3 night hours). Expected: caught carbon at least 80 % below the
  1.64e-3 and 4.13e-4 measured without appetite, and `over_c` below a tenth of what is caught.
  Otherwise the change does not do its work: stop and find out why before Task 3.
- [ ] **Step 8: Commit** `Patch 5d: the check prepared`.

### Task 3: Review, the second 30-day check, closing

- [ ] **Step 1:** One fresh final review of this plan's range; Critical and Important findings
  fixed test first; both suites green.
- [ ] **Step 2: The check, once:** seeds 10, 11, 12 × (`CRABS=8 LEARN=1`, `CRABS=8 LEARN=0`,
  `CRABS=pair LEARN=1`), nine runs of 30 days in the background, at most 8 at once with one
  thread each, `nice -n 10`. The first check's six took 3.2 h; nine are likely to take 4 to 6.
- [ ] **Step 3: Judge** by the first check's script, unchanged but for the seeds: learning crabs
  gain more in all 3 seeds and by a tenth pooled; days 1 to 3 out by day at most a fifth of the
  night; no prey below a tenth of its reference. Findings: waste, hunger over time, grown
  amphipods in the open, what learning crabs do when full, broods, larvae and who caught them,
  the three pairs.
- [ ] **Step 4:** Record all in `docs/gates-stage3.md`, whatever the result, beside the first
  check, which stays. Update the handoff. **Commit** `Patch 5d: the second 30-day check`.
- [ ] **Step 5:** Closing report for 5c and 5d with every ruling and deferred minor. Passed: ask
  the owner about the pull request. Failed: stop, bring it to the owner.

## Not in this plan

- **Larvae.** They are eaten by the check's six Pocillopora. In a tank with many such corals
  almost no young will survive, as corals do eat larvae; without them the measured loss is about a third
  a day. Nothing is changed.
- Refitting the network so that full crabs hide from the first day: learning is meant to find it.
- The minors open from 5b and 5c.
