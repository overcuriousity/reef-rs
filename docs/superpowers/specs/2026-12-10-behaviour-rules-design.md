# Behaviour by detailed rules; networks only for species that learn

Date: 2026-12-10. Branch `stage3`. Amends the master spec (`2026-12-02-reef-rs-design.md`,
section 7 "Rules for all brains" and section 8 "the hatchery") and the animal framework design
(`2026-12-07-stage3-animal-framework-design.md`, sections 3 and 8), as the swarm rules design
(`2026-12-08-stage3-swarm-rules-design.md`) did for the copepods. Written from the owner's
decisions of 2026-12-10; nothing here is built yet.

## Why

- **The trochus's network fails where its rule succeeds.** On a copy of the live tank (day 45.18),
  the two live snails stood blocked on all 600 steps of a check, one at the bottom of the front
  glass and one beside a Pocillopora. The written trochus rule, driving the same snails in the
  same places, got both out (`crates/reef-core/src/animal/snail_check.rs`;
  `docs/tasks/2026-12-10-trochus-hatch.md`). The network is a copy of that rule fitted offline
  and agrees with it in only 17 to 27 % of samples. Where it matters (blocked, or better food in
  the other layer) it does not follow it.
- **Selecting the network is very costly.** As designed, a trochus hatch (16 nets × 25 tank days a
  generation) takes about 4.4 hours a generation on the server, 9 days for the default 50
  generations. Every new species in its side world would mean hatching again.
- **The corals' networks may add nothing.** In the full coral hatches (`docs/hatch/`, 50
  generations of 10-day lives), selection raised the score over the seeded network by 6 %
  (Pocillopora: 0.04024 to 0.04281 mol) and 1 % (Xenia: 0.02483 to 0.02511). The behaviour it
  kept is nearly constant: polyps out 97 % of the time, the same by day and by night (Pocillopora
  extension 0.974 dark and 0.972 lit; Xenia's pulsing held at 0.22). In the 5-day runs a stock
  drifted far from its seed (Pocillopora: polyps out 11 % of the night) for a similar score. The
  score barely depends on behaviour, so the hatchery has little to select on.
- **The copepods already run on a rule with inherited dials** (swarm rules design), which keeps
  them cheap, readable and evolving in the tank.

## The owner's rule (2026-12-10)

1. **Simple species are modelled with rule sets or decision trees,** not networks.
2. The rules **generalise behaviours in our environment** (what any animal of the tank can sense
   and do there), **while providing extreme detail per species**: each species' rules model its
   known behaviour in the greatest detail the literature and the simulation allow.
3. **Neural networks are reserved for species that actually adapt and learn during life,** and
   that may have more complex behaviour and decisions.
4. **For the corals this holds only if a test says so:** with a backup of the local (live) tank it
   is tested whether removing the network makes sense. Until then the corals keep their
   networks.
5. **A hatch that takes this long must be resumable** (wherever a hatch remains in use).

## Which species run on what

| Species | Today | Under this design |
|---|---|---|
| copepod (*Tisbe*) | rule with dials | unchanged; brought onto the shared rule layer below |
| trochus | network (fitted stock) | **detailed rule set with dials** |
| amphipod, bristle worm (stage 3, not built) | — | detailed rule sets with dials |
| later hitchhikers of cast design section 6 (snails, stars, worms, nudibranch …) | — | detailed rule sets with dials, unless one is shown to learn in life |
| corals (Pocillopora, Xenia; later Aiptasia) | network (hatched stock) | **pending the coral test** |
| rubble crab, mantis shrimp | — | decided with each species' design: a network only where it learns in life and decides in ways a rule cannot hold (where its shelters and food are, what has hurt it); otherwise a rule set |

A species moves from rule to network only by the owner's decision, on evidence of learning in
life that matters in the tank.

## Design

### 1. Two layers: what the tank offers, and what the species does with it

**The shared layer (generalises the environment).** One set of situations, read from the senses
that already exist, the same for every animal:

- where it is: open water, on rock (top, side, the rock's face, an overhang), sand, a side pane,
  the front glass, the water's surface; in which layer, at which height; how lit; the current;
- what touches it: a coral, another animal, a blocked way (with how long it has been blocked);
- what it tastes: food here, the gradient around, in front and behind (the other layer);
- its body: reserve, time since its last meal, stage, sex, readiness to spawn, harm, the water's
  oxygen and ammonia stress;
- time: light and dark, the lamp's day, moonlight (where a species keys on it).

The shared layer also carries the motor primitives every species uses: crawl, swim, hold, let
go, cross layers, step onto or off the glass and the face, jump, turn, rest, eat, spawn. These
are the moves `move_animal` and `move_forager` already make.

**Carried by the water (2026-12-11, plan `2026-12-11-swimmers-carried-by-water.md`).** Below
every species' rule, the shared layer moves every free swimmer of every species (not a holder,
not on the face, not in the back layer) as the water would: after the current of its layer and
its own swimming, it takes the water's turbulent step, from the solved flow's eddy viscosity
(`animal::drift`, diffusivity `nu_t / SC_T`, `SC_T = 0.7`); and it is carried between the front
and the rock layer by the mean depth flow at their boundary and the turbulent exchange across
it, never into or out of the back layer. A species' rule decides only its own swimming: no rule
turns the drift on or off, so no species inherits the trap of the flat field (the copepod ring
of 2026-12-10).

**The species layer (extreme detail).** Each species is a decision tree over those situations,
in its own module, with every branch and number sourced or marked as an assumption or an
author's call (as the species files are now). For example, for the trochus: grazing lit films
and staying on the film it is eating; more active at night; turning away when blocked, and
after being blocked a while, the escape that real snails show; crossing towards the better
taste; climbing the glass; avoiding the water's surface and bare panes after a time without
food; seeking shelter when harmed; spawning conditions by sex, season or lamp cycle where known.
The detail is the point: the rule must be the best behavioural model of the species the
simulation can carry, not a sketch.

The tree's outputs are the same outputs the network gives today (`S_OUT`), so the moves, the
body, the books and the page do not change.

### 2. Dials, inheritance and evolution in the tank

As for the copepods: each rule has a few numbers ("dials", e.g. the night activity, the
blocked-escape time, the pull of a taste gradient), each with a range and a source. They are
inherited with mutation through the species' breeding (the trochus's eggs carry the mother's
dials as its cohorts carry her network today). Selection in the tank acts on them. No hatchery
is needed for a rule species: a sourced rule with mid-range dials keeps an animal alive from the
start, which a random network cannot.

### 3. Learning

A rule species does not learn during its life (the trochus's plastic weights go). If a species
is found to need a single learned quantity (e.g. habituation to touch), it is a state variable
of its rule with its own sourced rate, not a network.

### 4. The coral test (owner: with a backup of the local tank)

Before any coral network is removed:

- **Rule.** A coral rule set with dials, written from what coral behaviour is known (polyp
  extension by light, flow and food; retraction on touch and harm; Xenia's pulsing; the growth
  decisions the network makes today), with the same outputs as the coral network.
- **Tanks.** A backup copy of the live tank (on the server, from `/var/backups/` or a copy of
  `/var/lib/reef/world.reef`, format 17 or later), never the live tank itself. Two copies run
  side by side for the same days, fed and lit as the live tank: one with the colonies on their
  networks, one with the same colonies switched to the rule. A second comparison runs in the
  coral hatchery's side world, the network stock against the rule, scored as the hatchery
  scores.
- **What is compared.** Each colony's living tissue and skeleton laid down, its survival, its
  bleaching and stress, its polyp behaviour by light and dark, and the tank's books.
- **Decision.** The owner decides from the numbers. The design's expectation, written before the
  test: if the rule does at least as well within the runs' noise, the corals move to the rule
  and the coral hatchery is retired; if the networks clearly do better, the corals keep them.
- The test's days and seeds are fixed before the runs are looked at; it is an on-demand run,
  never in the normal suite.

### 5. The hatchery

- For a rule species there is no hatch. The trochus hatch task
  (`docs/tasks/2026-12-10-trochus-hatch.md`) is superseded by this design and is not to be run.
- Where a hatch stays in use (the corals until their test is decided; a learning species later),
  it must be resumable: it keeps a log per generation and the stock reached, and `--resume`
  takes a stopped run up with a result identical to a run never stopped. The coral hatch has
  this already; the forager hatch does not (it ignores `--resume` and writes only at the end).
  If any forager is ever hatched again, resume comes first, test-first.

### 6. Saves and the live tank

- Moving the trochus off its network changes the save format: a forager's brain is replaced by
  its rule's state and dials. The upgrade gives every existing trochus its species' mid-range
  dials (or the dials drawn as a new animal's are), and the trochus cohorts in the water carry
  dials instead of a network.
- The two starving live snails (13434, 13435) come right with the deploy of the trochus rule;
  they are checked with `snail_check` on a copy before the deploy, then live after a tank day.

### 7. Order of work

1. The shared situation layer and the trochus's detailed rule set with dials (it replaces the
   trochus network), with the snail check on the live tank's copy as its acceptance: both stuck
   snails get out, and in the face check snails feed and keep their reserve.
2. The copepod rule moved onto the shared layer, its behaviour unchanged (its tests as the
   proof).
3. The coral rule and the coral test on a backup of the live tank; the owner's decision.
4. Amphipods and bristle worms as detailed rule species from the start.
5. The crab's design, where the network question is asked again.

## What this changes in earlier documents

- Master spec section 7: "Networks are small and of fixed shape … Starter brains for corals and
  animals therefore come from the hatchery" holds only for species that learn in life (and for
  the corals until their test). Section 8 (the hatchery) applies to those species alone.
- Animal framework design section 8: the seed and hatchery route for foragers applies only to a
  forager that learns in life. The trochus is a rule species.
- Cast design, anti-goal on scripted behaviour: scripted, detailed, sourced behaviour is now the
  rule for simple species, with its numbers evolving in the tank.

## Open for the owner

- The coral test's span and feeding (proposed: 10 tank days, the live tank's own feeding, two
  seeds).
- Whether the shared layer's situations are enough for the hitchhikers after stage 3 (stars and
  brittle stars that split, the nudibranch that hunts Aiptasia), or each brings its own sense.
- Which, if any, hitchhiker is known to learn in life (none is assumed).
