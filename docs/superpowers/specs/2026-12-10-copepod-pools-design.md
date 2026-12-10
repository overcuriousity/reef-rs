# Stage 3: copepods hidden in the rock as pools, the few outside as single animals

Date: 2026-12-10. Branch `stage3`. Amends the swarm rules design
(`2026-12-08-stage3-swarm-rules-design.md`, section 1, representatives) for Tisbe. Approach B
chosen by the owner in conversation on 2026-12-10, with "hide 99 %".

## Why

In the live tank the copepods look unnatural: thousands of dots on the rock's outline, on the
sand and in the water. In a real tank most harpacticoids are out of sight, in crevices and on the
backs and undersides of the stones, and are seen mostly on the glass and at night. The tank shows
a slice of the rock, and every copepod sits on what that slice shows: in the face probe 44 % of
their minutes on the rock's outline, 27 % on sand, 13 % on the glass, 12 % on the face, 3 % in
open water. At day 38 the tank held about 6,700 simulated copepods (each standing for 10 real
ones, about 67,000 real).

The owner (2026-12-10): when most copepods would be hidden anyway, a drawn copepod should stand
for one real copepod, a larger share should be hidden in the rock, and the hidden ones need not
run the rule but are simulated as numbers.

Two display wishes come with this change: drifting trochus eggs and larvae get a look, like the
food particles; copepods are drawn fainter.

## Goals

- **Two forms of one copepod.** In every surface slot of rock and sand a **pool** holds the
  copepods hidden there, kept as numbers per life stage. Outside the rock, copepods are
  **single animals**: each stands for one real copepod and runs the Tisbe rule as now.
- **99 % hidden.** The rates of leaving and entering the pools are set so that in a default tank
  about 1 % of the copepods are single animals (owner, 2026-12-10).
- **One body.** A pool eats, breathes, grows, broods and dies by the same species numbers and
  the same body functions as single copepods; its per-head rates equal theirs.
- **The books stay exact.** Carbon, nitrogen, phosphorus and oxygen are conserved through every
  exchange between pool and single animal, and through migration.
- **Cost follows what is drawn.** Single animals cost as today per animal; pools are stepped per
  slot at the coral step's pace.
- **Larvae are seen.** Drifting trochus eggs and larvae are drawn as motes.
- **Copepods are drawn fainter.**

## Non-goals

- No pools for trochus or the later foragers. The later swarm species (bristle worms,
  amphipods) may reuse the pools; that is their patch's decision.
- No change to the Tisbe rule, its dials or the body's numbers.
- No pools on the glass or in rock insides and deep sand (copepods do not reach them; the
  bristle worms will, cast design 3b).

## Anti-goals

- A pool whose per-head rates differ from a single copepod's, so that the population depends on
  where it sits.
- Matter made or lost at an exchange, at migration or at a water change.
- A run that differs by thread count.
- Values chosen after seeing outcomes (master spec 13): every new number gets its
  `docs/params-changelog.md` entry before any run.

## Constraints

- `CLAUDE.md`: release builds; both normal suites together under 8 minutes; unit tests on tiny
  worlds; one on-demand multi-day side-world check when the change is complete.
- Speed gate 1.5× (master spec 13).
- Save format and protocol may change; `reef migrate` carries format 17 tanks forward.

## Approaches

- **A. Hiding only in the picture.** Keep 10 real copepods per simulated one, draw only a share
  picked from each copepod's id. Small and reversible; the simulation unchanged; no time saved.
- **B. Pools in the rock, single animals outside at one real copepod each.** The picture becomes
  the simulation's state; cost falls with the hidden share; a save format, a migration and a
  second form of the body to keep in step.
- **C. As B, single animals standing for a few each.** Only if B's single animals cost too much.

**Chosen: B (owner, 2026-12-10).** At 99 % hidden, about 670 single animals stand for 67,000
copepods, a tenth of today's simulated count.

## Design

### 1. Pools

- A pool belongs to one surface slot: a slot of rock or sand that meets water, in the rock
  layer, the front layer, or a face slot (`graze_slot` already grazes by slot). The rock layer's
  film stands for the layer's whole depth, so the hidden copepods graze the same film the single
  ones do.
- Per pool and life stage (young, adult): the number of real copepods (a float), their
  structural carbon and reserve together, and their mean harm. Per pool: the carbon-weighted mean
  of the dials. Booking is per pool; the pools of a tank are one list in slot order.
- **Body.** A pool of n heads is stepped as one aggregate through the body's functions with its
  sums: eating by `graze_slot` at n heads' rate, capped as one step of a single copepod is: a
  pool takes at most half of what its slot's film offers in a coral step (author's call: so a
  large pool cannot strip a film in one step) (the rule's eat output is 1 for a pool, as a
  copepod on a surface eats), breathing at the shared oxygen share, growth towards the stage's
  size, excess reserve to dissolved matter, harm from stress. Where a single copepod's fate is
  drawn by chance (death, the fraction of a brood), the pool takes the expected share:
  n × chance die, as particles in that slot's water.
- **Stages and age.** Young move to adult at a rate of 1 / young `days`; adults die of old age at
  a rate that gives the adult stage's mean length (24 days). (Author's call: the pool keeps no
  ages. A single copepod's fixed stage time and lifespan become rates with the same means.)
- **Broods.** Adults whose reserve is at least the pool's mean `breed_reserve` dial times their
  carbon give young at a rate of `brood_size` / `brood_days` per adult, paid from the reserve at
  `c_egg` each; young are born into the same pool. (Author's call: no brood timer in a pool.)
- **Moving inside the rock.** Each coral step a share of each pool moves to its neighbouring
  surface slots in the same layer (copepods crawl through the rock), as a diffusion whose rate
  follows `speed_crawl` (form and rate: the builder's, as an author's call with its derivation).
  Without it, pools could only spread through the 1 % outside.
- **Predators.** Corals and Aiptasia catch only single animals (they touch what is outside). A
  later predator that digs (the crab) may eat from pools; that is its patch's decision.

### 2. Leaving and entering

- **Leaving.** Each step a pool releases heads with hazard `emerge_per_day` (new species number
  in `[pool]`). Each released head becomes a single animal standing on that surface (on the
  face for a face slot), in its stage, with its stage's mean carbon and reserve of the pool. Its
  dials are the pool's mean, mutated once (`mutation_sigma`), its signature the species' scent
  with individual noise. Its age is drawn uniformly over its stage's span and its brood timer is
  0 (author's call: a single copepod is outside for about a day before it hides again, so the
  difference between its fixed lifespan and the pool's rate barely counts). Released heads are whole animals: the pool keeps a fraction until it
  makes a whole one (as larvae waiting to settle do, `Cohort::settled`).
- **Entering.** A single animal standing on a pooled surface by day enters that slot's pool with
  hazard `hide_per_day`: its carbon, reserve, harm and dials are added; it is removed. At night
  (light below its `night_light` dial) it does not enter (it is out for the night rise).
- **The share.** `hide_per_day` = 99 × `emerge_per_day` × (a factor for the copepods outside not
  standing on a pooled surface, in open water or on the glass), so that about 1 % are outside
  by day in the default tank. The builder fixes both numbers from the face probe's minutes before
  any run, with the derivation in the changelog. Whether the default tank lands near 1 % is a
  finding of the multi-day check; one re-fit is allowed (changelog entry).
- **Night.** `emerge_per_day` is higher at night by `night_emerge` (species number), so more
  copepods are out at night, as real demersal copepods emerge at night (Alldredge & King 1977,
  1985). Value 3 (owner, 2026-12-10, below).

### 3. Single animals

- `represents` for Tisbe becomes 1. Single copepods run the rule, move, eat, brood and are caught
  as today. Their broods release their young as single animals (as now); those young enter pools
  like any copepod.
- Everything else of the swarm rules design stays.

### 4. Seeding, counts, water changes, migration

- **New tank.** `copepods_per_l_rock` × rock litres real copepods are put into the pools of the
  rock layer's rock surface slots, in equal shares, as adults with the reserve single seeded
  animals get today, paid from `live_rock.dead_c` as now. No single animals at the start.
- **Counts.** `AnimalDay` and the inspector's counts are pools plus single animals, real heads.
- **Water changes and export.** Pools are inside rock and sand; water changes take only single
  animals in open water, as now.
- **Save format 18.** `Animals` gains the pools. Format 17 freezes in `save/v17.rs` with a
  fixture. **Migration 17 → 18:** every Tisbe representative goes, whole, into the pool of the
  nearest surface slot of its layer (the face slot for one on a face; one in the back layer or
  open water into the nearest pool of the rock layer); its 10 heads, carbon, reserve and harm are
  added, its dials weighted by carbon. (Author's call: no single animals after migration; the
  pools release their 1 % within hours.) Carbon is conserved exactly.

### 5. Picture and inspector

- **Copepods** are drawn at a fixed opacity `COPEPOD_ALPHA` = 0.35 (palette.js): a Tisbe is about
  0.85 mm long against a 1.5 mm art pixel, about a third of its area. Display choice.
- **Larvae motes.** The tank readings (`frame.rs`) gain `larvae_n`: drifting eggs and larvae of
  all cohorts per m³ of open water. `motes.js` gains a third kind, pale cream
  (`REFLECTANCE.larva`, display choice), 1 art pixel, its count `larvae_n` ×
  `MOTES_PER_LARVA_M3`, at most `LARVA_MOTES_MOST` = 200. Display choices; until a trochus
  spawns there are none.
- **Inspector.** Clicking a rock or sand cell shows its slot's hidden copepods (young, adults,
  carbon). Protocol 12 (the readings and the cell answer grow).

### 6. Tests (normal suite, tiny worlds)

- A pool of n heads books the same eating, breathing, growth and excretion in one coral step as
  one representative of n (the existing body path with `represents` = n) of the same carbon and
  reserve on the same slot (deterministic parts exact,
  expected-value parts within a stated tolerance).
- Leaving and entering conserve every element; released heads carry the pool's mean per head.
- Diffusion between pools conserves heads and carbon.
- Seeding puts the real count into pools; no single animals at start.
- Migration 17 → 18 on the frozen fixture: carbon conserved exactly, no representative lost.
- `larvae_n` reading; the larva mote count; the copepod opacity in the scene's draw.
- Existing tests that rely on `represents` = 10 or on seeded single copepods are changed to say
  what they test with factor 1 and pools.

### 7. Gates

- Speed: default tank, 2 threads, as `docs/gates-stage3.md` measures it.
- One on-demand multi-day side-world check when complete, on the copy of the live tank the face
  probe used (`crates/reef-core/tests/face_probe.rs`): the copepods' total, the share outside by
  day and at night, the film on rock and glass, Pocillopora's copepod catch, set beside the face
  probe's numbers (changelog, the face check of 2026-12-09). These are findings, not pass marks;
  the check fails only on conservation. The one re-fit of `emerge_per_day` and `hide_per_day` is
  made if the share outside by day lies outside 0.5 to 2 % (author's call).

## Decided by the owner (2026-12-10)

- **Corals catch only single animals (accepted).** Pocillopora's copepod catch falls with the
  share outside. It was already negligible: in the 30-day copepod check
  (`docs/gates-stage3.md`) the coral caught 180 real copepods in all, none after day 2, about
  3.6e-5 mol C against 3.9e-2 mol C of tissue. The corals were hatched without copepods and are
  hatched again after patch 5 (cast design, section 3); if that hatch shows corals need the
  catch, letting corals catch from the pools under them is the fallback.
- **Dials:** the pool's mean, mutated when a copepod leaves; selection acts only on the copepods
  outside and is weak (accepted).
- **Night:** `night_emerge` = 3, so about 3 % are outside at night against 1 % by day (author's
  proposal, accepted as a first try; an assumption, no source gives the share).

## Left to the builder

- The pool's data layout and how the aggregate reuses `body_step` and `graze_slot`.
- The diffusion's form and rate between neighbouring pools.
- `emerge_per_day` and `hide_per_day` from the face probe's minutes, before any run.
- How a released copepod is placed on its slot's surface (a fine cell beside the slot).
