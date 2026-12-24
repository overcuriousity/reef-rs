# Handoff: stage 3, patch 5 (the rubble crab)

Branch `claude/intelligent-mayer-c3221n`, from master cb7d21c. Design:
`docs/superpowers/specs/2026-12-19-stage3-patch5-crab-design.md` (approved by the owner). Patch 5
is built in three plans and stays on the branch until the third is done: **format 28 must not be
deployed half built.**

## 5a: the crab lives and learns (built 2026-12-24)

- The species (`crates/reef-core/animals/crab/`), its state on the forager (`CrabState`, format 28).
- The network that learns in life (`animal/crab_net.rs`): 32 senses, 16 hidden units, 6 choices;
  the genome is inherited, what was learned is not.
- What it senses, chooses and does (`animal/crab.rs`): shelter, graze, hunt, nip, explore, mate
  (mating since 5b). The reward is its own carbon, harm and stress.
- The first network (`stock.bin`), fitted to a written behaviour (`crab::seed_rule`,
  `animal/crab_fit.rs`) by `reef seed-crab --out crates/reef-core/animals/crab`. Run it again when
  the senses, the rule or the network's shape change; it refuses to write a network below the gate.
- Tools for on-demand runs: `crates/reef-core/tests/crab_probe.rs` (`add_crabs`, `watch_crabs`).

Measurements: `docs/gates-stage3.md`, "Patch 5a".

## 5b: the crab's life cycle (built 2026-12-24)

- **Moults** (`animal/crab_life.rs`): growth in steps. A soft crab hides, and its new shell takes
  its calcium carbonate from the water.
- **Mating and brood**: a male smells a receptive (soft, grown) female and goes to her. She
  carries the eggs with the father's genome, and one mating serves two broods.
- **Larvae** (`animal/larvae.rs`): they drift, feed on drifting cells and particles, and settle in
  the rock's shelters as young crabs with a genome crossed from both parents.
- **Crabs among crabs**: one crab to a shelter, the larger wins; grown crabs eat young ones they
  meet outside. A hunt is paid before the next choice.
- **The first network fitted again**, with mates in the recording.

Measurements: `docs/gates-stage3.md`, "Patch 5b". Numbers: `docs/params-changelog.md`.

## 5c: the crab arrives (built 2026-12-24)

- **The pair**: `World::seed_rock_crabs`, for new tanks and for the upgrade to format 28.
- **The shop** sells crabs, never onto the glass; Remove takes one out with her brood.
- **Protocol 14**: the animals picture ends with what each crab does (`serve/animals.rs`).
- **The page**: pixel art (`client/js/crab.js`), a crab hidden in its shelter is not drawn unless the
  animals layer is on; the inspector says what a crab does and what it has come to prefer. Moult
  shells are counted apart, as `shed_shells`.
- **The hatchery**: a real crab beside the frag instead of three disturbances a day
  (`World::add_hatchery_crab`). No hatch was run.
- **Larvae clear more as they grow**; the food of a tank of three weeks was measured first.
- **Fed young crabs hide by night too**, and the first network was fitted again.

Measurements: `docs/gates-stage3.md`, "Patch 5c".

## Next

- **Two 30-day checks were run on 2026-12-24 and both failed their learning condition**
  (`docs/gates-stage3.md`). Between them plan 5d made full crabs stop eating, which works. In the
  second, learning crabs gained less than their twins in all three seeds, and seed 11 also failed
  the day-and-night condition. **The owner decides how to go on; plan 5d allows no third check.**
- **Fault found, not fixed: crabs get stuck.** They head in a straight line for the nearest shelter,
  are held back by rock, and pick the same shelter again (`crab.rs`, `to_shelter`). They then stay outside for
  hours, by day too. Hunting may suffer from the same.
- The corals' re-hatch with the cast.

## To watch in the 30-day check

- Hunting, nipping and mating were rare when the first network was fitted (0.2 %, 0.6 % and
  under 0.1 % of the choices watched).
- Whether pairs meet, broods hatch and any larva settles: 5b tests each step on tiny worlds only,
  never the whole cycle in a running tank.
- Whether crabs keep their reserve: in the young, bare tanks of the fit most lost theirs in 3 days.

## Found by 5a's review, left open

- Format 28 grew in 5b (the father's genome, stored sperm): **tanks saved by a 5a build do not
  load any more.**
- With rewards of the size grazing gives, the network learns over weeks, not days.

## Found by 5b's review, open

- **Larvae probably starve before they can settle** (5c: the food was measured, and larvae now clear
  more as they grow; the 30-day check shows whether any settle). With the shipped numbers a
  larva needs about 5.7e-3 mol C of drifting cells and particles per m³ at 25 °C to keep an egg's
  weight, and about 2.75e-2 to reach the settling size. Two young default tanks held 7.7e-4 and
  3.4e-3 after five tank hours, and the larvae there shrank. A matured, fed tank has not been
  measured. The clearance per larva is fixed while its breathing grows with its carbon, which caps
  its size. Read the food of a matured tank before the 30-day check. If it is too low, choose:
  clearance that grows with the larva, slower breathing (`resp_mult`), a smaller `settle_c`, or no
  offspring.
- **Young crabs that settle are soon eaten** (5c: fed young ones now hide by night; fewer are caught). In five night hours two grown
  crabs ate 4 of 20 young ones, and 40 ate all 20 (the reviewer's probe). A crab is young for 300
  days and has no sense of a larger crab. Choices: young ones that hide more, a sense of larger
  crabs, or a lower chance to be caught.
- In the 30-day check, record the larvae's `c_each` over time and the young crabs caught.
- Minor: a settler's bite and reach shrink only to 14 % and 37 % of a grown crab's
  (`speed_scale` stops at a twentieth of the weight), so its bite is a third of its own body.
- Minor: a moult's empty shell counts as a shell of the species on the page and may last long; a
  keeper may take it for a dead crab. Done in 5c.
- Minor: a male looks for the nearest receptive female in either layer, then mates only within his
  own, so a nearer one in the other layer can hide one within reach (`crab_life::nearest_receptive`).
- Minor: a larger crab can drive a soft one out of its shelter, except a male a soft female.
- Minor: `with_own_taste` copies the whole species definition for each crab with a mutated taste.
