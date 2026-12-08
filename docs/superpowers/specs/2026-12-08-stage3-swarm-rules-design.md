# Stage 3: swarm animals as representatives with inherited rules

Date: 2026-12-08. Branch `stage3`. Amends `2026-12-07-stage3-animal-framework-design.md`
(sections 1, 2, 3, 8, 12) and the cast design's anti-goal on scripted behaviour, for the **swarm
plan only**. Foragers (trochus, crab) and the sessile plan are unchanged.

## Why

Patch 1 built every copepod as one real animal with its own network. The speed gate failed:
the default tank (216 × 0.65 m, 2 threads) ran 9.5 ms a step without copepods and 23.3 ms with
9,809 (handoff `docs/handoff-stage3-patch1-half2.md`, item 1). The owner's view (2026-12-08):
for creatures this simple a network is not worth its cost, and more swarm species (bristle worms,
amphipods) arrive in later patches, so any per-animal cost multiplies. The owner decided:

- swarm animals run a **simple rule written from their known behaviour**, whose few numbers
  ("dials") are **inherited with mutation**, so selection in the tank still acts on them;
- each simulated swarm animal is a **representative of a fixed number of real animals**, its
  matter flows scaled so the tank's books are unchanged ("10 % or less");
- a new tank's copepods are counted **by rock volume**, not rock surface, because the keeper can
  build the rock from many small or few large pieces.

### Where the time went (measured 2026-12-08, default tank, 2 threads, 300 steps, timing code removed again)

| Part | ms a step |
|---|---|
| Senses (5 tastes, 5 touches, light ×2, current, water chemistry, scent) | about 4.1 |
| Network | about 1.1 |
| Scent map (built serially every step) | about 0.8 |
| Moving | about 0.6 |

The network alone was a fifth of the cost; the senses were most of it. Fewer animals cut every
part in proportion; a rule that reads only what it needs cuts the senses.

## Goals

- The copepods' extra cost on the default tank falls well under the speed gate (1.5×), aimed at
  under 0.5 ms a step, leaving room for the later swarm species.
- The tank's matter books are unchanged by representation: what a representative eats, breathes,
  excretes, broods and leaves at death is exactly what its real animals would.
- Copepods still evolve in the tank: their dials are inherited with mutation through broods.
- A new tank's starting copepods depend on rock volume, not on how the rock is cut.

## Non-goals

- No change to foragers (networks with memory and learning stay as designed for patch 2) or to
  the sessile plan.
- No hatchery for swarm species.
- No new behaviour beyond what `scripted_tisbe` already describes.

## Anti-goals

- Representation that leaks matter: a representative caught, exported, migrated or dead must
  book its whole carbon, nitrogen and phosphorus.
- A head count that varies or splits (the groups the owner rejected on 2026-12-07). The factor is
  fixed per species and never changes during an animal's life.
- Rules that read senses they do not use (the cost this design exists to remove).

## Constraints

- `CLAUDE.md`: release builds; both normal suites together under 8 minutes; unit tests on tiny
  worlds; one on-demand multi-day side-world check per completed patch.
- Master spec 13: every parameter change gets a `docs/params-changelog.md` entry; parameters are
  frozen before outcomes are seen.
- Save format and protocol may change (worlds are disposable until stage 4's release); `reef
  migrate` carries old tanks forward.

## Approaches

**How a swarm animal decides:**

- **A. Network per animal (as built).** Most open to selection; the cost measured above.
- **B. A fixed rule.** Cheapest; every copepod alike forever, nothing to select.
- **C. A rule with inherited dials.** Almost B's cost; selection acts on a handful of numbers
  with a meaning (how dark is night, how strongly food is followed).

**Chosen: C (owner, 2026-12-08).** It loosens the framework design's rule "behaviour is never
scripted in the tank" for the swarm plan, which the owner's note of 2026-12-07 (framework
design, section 3) had left open.

**How many swarm animals are simulated:**

- **A. Every real animal (as built).** Cost in proportion to real densities.
- **B. Groups with a varying head count.** Rejected by the owner on 2026-12-07.
- **C. Representatives with a fixed factor per species.** Each representative has its own place
  and dials; its matter is its real animals' together; cost falls by the factor.

**Chosen: C (owner, 2026-12-08), factor 10 for copepods to start.**

## Design

### 1. Representatives

- Each swarm species' file gets `represents = { value, unit, source }`: how many real animals
  one simulated animal stands for. Tisbe: 10 (owner's call, 2026-12-08). Foragers have none (1).
- **Matter is per representative.** An animal's `c` and `reserve` hold the carbon of all its
  real animals. The species' body numbers stay per head in the file (they are sourced per head);
  rates that are per head (graze rate, clearance, egg carbon, adult carbon, the starting sizes) are
  multiplied by the factor where they act. Shares and per-carbon rates (respiration per mol C,
  reserve shares, assimilation, stress, harm) need no factor. (Builder's call how to carry the
  factor through the code; the invariant is that a representative of N books exactly what N real
  animals would.)
- **Broods.** A representative brood releases `brood_size` young representatives, each of N real
  young carrying N × `c_egg` (N parents × `brood_size` young each = `brood_size` × N real young).
  The cost to the parent is N times a real parent's.
- **Catching and eating a representative.** A coral (and later a predator) that catches one takes
  it whole: N animals' carbon at once (author's call, accepted by the owner 2026-12-08). The catch
  chance per touch is unchanged, so the expected flow equals the real one; it is lumpier.
- **Death, export, migration.** A dead or exported representative books its whole matter, as now.
- **The picture and inspector** show representatives: one drawn animal each (fewer dots, which
  also eases the pale bands of handoff item 2). The inspector shows "represents N" and the dials.
  The daily counts (`AnimalDay`) report real animals (representatives × factor), and say so.
- **Scent and crowd.** No swarm rule reads scent or crowd. The scent map is built only when some
  species in the tank reads it (none until a forager does); when built, a representative weighs N.
  Signatures stay on every animal, inherited as now, for future predators to smell.

### 2. Rules with inherited dials

- `Animal::brain: SwarmNet` is replaced by `dials: Dials`, a short fixed array of numbers. Each
  swarm species has one rule, a plain function from its senses and dials to the same outputs
  the network gave (direction, speed, eat, hold, breed, cross), so `move_animal`, `intake` and
  `breed` keep their interface.
- **Tisbe's rule** is today's `scripted_tisbe` (its sources stay with it), with its constants made
  dials. Starting values are today's constants; each dial gets a sourced or author's-call range in
  the species file:
  - `night_light`: the light below which it takes it for night (today 0.05, log-scaled PAR);
  - `taste_step`: the taste difference that counts as a way to go (today 0.01);
  - `follow_gain`: how fast it crawls per unit of taste gradient (today speed = len / (10 ×
    taste_step), clamped 0.2 to 1);
  - `rise_speed`: its speed swimming up at night (today 0.3);
  - `breed_reserve`: the reserve at which it breeds, as a share of structural carbon (the scale
    of the body's `brood_reserve`). Today's rule threshold of 0.5 of the full reserve is
    0.3 × c, below the body's own check of 0.35 × c, so today the body decides alone. The dial
    therefore starts at the body's `brood_reserve` (0.35, same behaviour as today) and its range
    starts there, so every value it can take has an effect and selection can act on it
    (author's call, 2026-12-08, after the builder check).
  Fleeing a touched coral stays at full speed (not a dial: an escape is as fast as the animal can).
- **Senses for the rule.** A swarm species reads only what its rule uses. Tisbe: light here, food
  taste here and in four directions, touch of a surface, touch of coral in four directions, its
  reserve. No light ahead, current, chemistry, crowd, scent or since-meal. (Builder's call how to
  select senses per species: a small per-species sense routine is simplest.)
- **Decisions every step.** The rule runs every 10 s step, as the network did. The design
  conversation proposed deciding every 60 s; with representatives the cost is already small, and
  deciding every step keeps the coral escape immediate and needs no stored decision (author's
  call, 2026-12-08). Deciding less often stays the next lever if later species need it.
- **Inheritance.** A brood's young carry the parent's dials, each mutated once for the brood
  (siblings share them, as the brain was shared): multiplied by `exp(sigma × gauss)` and clamped to
  the dial's range (author's call; `animal.mutation_sigma` reused). Signatures as now.
- **New tanks** give every copepod the starting dials (no stock, no mutation at start).

### 3. Seeding by rock volume

- `[animal] copepods_per_m2_rock` is replaced by `copepods_per_l_rock`: real copepods per litre of
  live rock in the rock layer (rock cells of the rock layer × cell area × the rock layer's depth).
  Representatives placed = real count / factor, rounded, on rock sites as now; their matter is paid
  from `live_rock.dead_c` as now.
- The value is converted so the default tank (`reef new --seed 7`) starts with the same real count
  as today (about 9,800, so about 980 representatives). Its source stays "assumption", with the
  conversion stated; a changelog entry records the change before any outcome is seen.

### 4. What goes

- `SwarmNet`, the swarm stock (`animals/tisbe/stock.bin`, `read_swarm_stock`,
  `write_swarm_stock`), `seed.rs`'s fitting (`widen`, `fit_seed`, `mismatch`, the least-squares
  solver), `hatch/animal.rs` and `reef hatch --species <swarm species>` (refused with a message
  that swarm species have no hatchery; their dials evolve in the tank). `scripted_tisbe` moves into
  the rule module. Git history keeps the fitting code for patch 2's forager seeds. (author's call)
- Task 14's copepod hatch is dropped. The patch's on-demand 30-day side-world check remains.

### 5. Save format, migration, protocol

- Save format 10: `Animal` carries `dials` instead of `brain`; `save/v9.rs` is frozen with a
  fixture, as `v8.rs`.
- **Migration from 9:** the animals of each swarm species are merged in list order, each run of N
  consecutive animals becoming one representative at the first's place, stage and layer, its
  carbon and reserve the sum (exact for carbon), dials the species' starting values, age and
  brood state of the first. A last run shorter than N becomes a representative of its own carbon
  (author's call: matter is never lost or made; the factor is per species, so its count is
  "fewer than N" only in its carbon).
- Protocol: picture 7 unchanged in form. The animal inspector answer gains `represents` and
  `dials`; whether that needs a protocol number is the builder's call (additive).

### 6. Documents to update

- Framework design: a note at the top of sections 1, 3 and 8 pointing here.
- Cast design: the anti-goal on scripted behaviour gets the owner's 2026-12-08 exception for the
  swarm plan (rules from sources, dials inherited).
- `docs/params-changelog.md`: `represents`, the dials and their ranges, `copepods_per_l_rock`.

### 7. Tests (normal suite, unit tests on tiny worlds)

- The rule: each branch (night, coral touch, off surface, gradient, flat taste, breeding) from
  fixed senses and dials.
- Dial mutation: deterministic for a seed, stays in range.
- Representation: a representative's intake, respiration, excretion, brood and death book N times
  a single real animal's (factor 1 against factor N on the same tiny world).
- A coral catching a representative books its whole carbon.
- Seeding: the count follows rock volume (two tiny rock layouts of equal volume, different
  surface, give the same count).
- Migration 9 → 10 on the frozen fixture: carbon conserved exactly.
- The existing network and stock tests go with the code they test.

### 8. Gates

- Speed: re-measured on the default tank, 2 threads, as the handoff measured it, with and
  without copepods. Expected about 1.05×; the gate is 1.5×.
- The patch's on-demand 30-day side-world check, once, when this change is complete.

## Left to the builder

- How the factor is carried through the code (section 1).
- How senses are selected per species (section 2).
- The dials' exact ranges, each with source or "author's call", fixed before outcomes are seen.
- Whether the inspector change raises the protocol number.

## Still open for the owner (not part of this change)

- Handoff item 2: drawn depth of animals within their layer; the copepod's colour.
- Handoff item 3: the night-rise source, unchecked.
