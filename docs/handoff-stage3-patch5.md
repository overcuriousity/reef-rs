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

## Next

- **5c:** the pair that comes with live rock and with the migration to format 28, the shop, Remove,
  the wire format, pixel art, the inspector, the hatchery, and the patch's one 30-day check. If
  learning crabs do no better there than their twins that do not learn, stop and ask the owner.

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
