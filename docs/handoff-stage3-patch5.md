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

- Hunting, nipping and mating were almost absent when the first network was fitted.
- Whether crabs keep their reserve: in the young, bare tanks of the fit most lost theirs in 3 days.
