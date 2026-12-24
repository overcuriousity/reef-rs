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
  (mating does nothing yet). The reward is its own carbon, harm and stress.
- The first network (`stock.bin`), fitted to a written behaviour (`crab::seed_rule`,
  `animal/crab_fit.rs`) by `reef seed-crab --out crates/reef-core/animals/crab`. Run it again when
  the senses, the rule or the network's shape change; it refuses to write a network below the gate.
- Tools for on-demand runs: `crates/reef-core/tests/crab_probe.rs` (`add_crabs`, `watch_crabs`).

Measurements: `docs/gates-stage3.md`, "Patch 5a".

## Next

- **5b:** moults, mating, brood, larvae, crabs among crabs.
- **5c:** the pair that comes with live rock and with the migration to format 28, the shop, Remove,
  the wire format, pixel art, the inspector, the hatchery, and the patch's one 30-day check. If
  learning crabs do no better there than their twins that do not learn, stop and ask the owner.

## To watch in the 30-day check

- Hunting and nipping were rare, and mating absent, when the first network was fitted.
- Whether crabs keep their reserve: in the young, bare tanks of the fit most lost theirs in 3 days.

## Found by 5a's review, left open

- A catch is digested up to a minute later, so its reward mostly goes to the choice after the hunt;
  the hunt gets it only through its trace. In a trial the chance of hunting after 10 days was 0.34
  instead of 0.37. For 5b: let the next choice wait until the gut is empty, or leave it.
- `CrabState::check` lets a bite time that is not a number through in a damaged file; that bite
  never lands.
- Format 28 grows in 5b (the father's genome, stored sperm): **tanks saved by a 5a build will not
  load in the finished patch.**
- With rewards of the size grazing gives, the network learns over weeks, not days.
