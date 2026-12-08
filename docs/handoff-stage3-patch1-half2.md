# Handoff: stage 3, patch 1, second half (Tasks 8 to 13)

Branch `stage3`. Plan: `docs/superpowers/plans/2026-12-07-stage3-patch1-framework-and-copepods.md`.
First half: `docs/handoff-stage3-patch1-half1.md`. Owner's ruling: no groups, every animal is an
individual; "group" in the plan reads as one animal.

## Done (one commit each)

- Task 8, 1dc01f4: Pocillopora catches copepods touching extended polyps
  (`coral::body::catch_hazard`, `World::catch_animals`; `catch_copepods` 1e-4, xenia 0).
- Task 9, da9e44e: `World::animals_turn` every step (senses, networks, moves side by side; bodies
  and breeding booked in list order on body steps). Grazer crowding death only where
  `CellEnv::stand_in` (rock insides, deep sand).
- Task 10, 09fc1f1: save format 9 (`save/v8.rs` frozen, fixture `tiny-v8.reef`); a new tank's
  rock brings copepods (`[animal] copepods_per_m2_rock` 5000, paid from the rock's dead
  material). `testutil::small_world` has none; `small_world_with_copepods` has them.
  `Animals.today/yesterday: AnimalDay`.
- Task 11: protocol 7. Picture 7 is the animals (12 bytes each, at most 20,000, lowest ids kept;
  `serve/animals.rs`), hello `animal_species`, `GET /api/animal/{id}` (low 32 bits of the id),
  layer `animals`, a feeding group per animal species (`feed_share` of its carbon;
  `AnimalDay::ate` per species). `reef run`'s feeding line names every group that eats.
- Task 12: `animal/seed.rs` (`scripted_tisbe`, `widen`, `fit_seed`: (1+16) ES over the hidden
  layer, output layer by ridge least squares, which the plain ES could not fit in 200 rounds);
  `World::animal_senses`, `rock_sites`, `add_animals`, `hold_dissolved`, `hold_fields`;
  `hatch/animal.rs` (side world with a Pocillopora on its stock, founders one animal each,
  lineage = descendants by list position, score = lineage carbon); `reef hatch --species tisbe`
  (and hidden `--seed-only`). `animals/tisbe/stock.bin` = the fitted seed (mismatch 0.0015),
  built in, so a new tank's copepods move.
- Task 13: client `animals.js` (parse, place, pick, draw), protocol 7 in the page, one art pixel
  per animal lit by its cell's light, click opens it in the inspector, layer "Animals".
  Screenshots: `docs/art/ui/screens-stage3/` (default tank, 9809 copepods, day and night, zoom
  1 and 4).

## Deviations from the plan

- No groups anywhere (owner). Task 13's per-group offsets and `maxPerGroup` are not built.
- Task 13: no finer drawing from zoom 3 on (teardrop, antennules, egg sac): it would draw below
  the art pixel, which the view never does (`view.js`). Owner to decide.
- Task 12: particles in the animal side world follow the `DayCourse` when given (held to it);
  without one they are the world's own. Dissolved fields held every step.
- Animals breathe after the corals within `uptake_share` of what is left (Task 9).
- Protocol rose to 7 although every change is additive (the plan's choice).

## Open, for the owner

1. **Speed gate fails:** default tank (216 × 0.65 m, 2 threads, this container): 9.5 ms a step
   without copepods, 23.3 ms with 9809: 2.4×, gate 1.5×. The design's remedy "raise
   `group_target`" no longer exists; "sense less often" remains. Not profiled yet.
   Measured on a fresh default tank, 2 threads, 60 warm-up steps then 720 steps, every copepod
   running the fitted seed network each step. The run was short and by day; seed, not hatched
   networks.
   **Resolved 2026-12-08** (design `docs/superpowers/specs/2026-12-08-stage3-swarm-rules-design.md`,
   plan `docs/superpowers/plans/2026-12-08-stage3-swarm-rules.md`): copepods are representatives
   of ten, run by a rule with five inherited dials, counted per litre of rock (280 per litre);
   the network, its stock and the copepod hatchery are gone. Speed gate on this machine: default
   tank (`reef new --seed 7`, 976 representatives), 2 threads, 780 steps: 5.22 ms a step without
   copepods, 5.70 ms with them, 1.09× (gate 1.5×). Suites together 75 s.
   **Owner (2026-12-08), before: needs reconsideration.** The owner finds the cost lower than expected,
   but for creatures this simple would rather lower their numbers and/or give them a simple
   scripted behaviour instead of a network. This touches the design's rule that behaviour is
   never scripted in the tank (plan, global constraints) and the owner's open note on scripted
   behaviour for the smallest animals (item 4); to be decided before Task 14.
2. **Copepods in the picture form near-solid pale bands along rock edges:** the rock layer's
   whole depth (about 33 cm) is drawn onto one silhouette line, about 5 copepods per edge fine
   cell. Options: a steady drawn depth per animal within its layer, or drawing a share. The
   colour (`REFLECTANCE.copepod`) is an assumption to check against photographs.
3. Night rise source (Alldredge & King 1977) cited from memory, not checked.
4. Scripted behaviour for the smallest animals: still open (owner's note).

## Not done: Task 14 (on demand, once)

The copepod hatch is dropped (2026-12-08: swarm species have no hatchery). What remains is the
30-day side-world check and `docs/gates-stage3.md`, and the owner's acceptance of the picture
(closes the patch).

## Suite times (this container, release)

`cargo test -p reef-core` about 1 min 45 s, `cargo test -p reef` about 2 min 05 s; together
under 4 min. Node client tests: 407 pass, 33 s.
