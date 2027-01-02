# Berghia, part 3: eggs, larvae, young, the crab as enemy

**Spec:** `docs/superpowers/specs/2026-12-30-berghia-design.md`, sections 2, 4 and 5. Approved by the owner 2027-01-01. Executed inline.

**Constraints:** branch only, no PR before the stage 4 release; release builds; normal tests on tiny worlds; no multi-day run in this part. Format 30
is in no release, so it is extended in place (`Animals::nursery`, four more numbers in `SlugState`).

## Tasks

1. **Numbers.** `species.toml` of the slug, the crab and the gramma, and the changelog, before any run.
2. **Mating and laying** (`animal/berghia.rs`). `Doing::{Mate = 4, Lay = 5}`; `SlugState::{sperm: Option<Box<Genome>>, spirals_left: u32, since_mated_s: f64,
   spirals: u32}`; inputs `BIN_PARTNER`, `BIN_SPERM`, `BIN_RIPE`; `slugs_mate`, `slugs_lay`. Tests: two grown slugs meet and both hold the other's network; a small
   one does not mate; one with sperm and reserve lays in a shelter, pays for it, and the books close; first spirals are small.
3. **Nursery** (`animal/nursery.rs`): `Spiral`, `Group`, `Nursery`. A spiral hatches into a `Cohort` with both parents. Larvae settle at shelters near anemones into groups;
   a group burns, eats small anemones in reach, is stung, starves, and at 3 mm becomes slugs. Tests: each of these steps, books closed.
4. **Enemies.** `crab.rs`: slugs as prey, driven off by one that ate lately; spirals and groups in claw's reach. `gramma.rs`: larvae. Tests each way.
5. **Network.** Rule, recording, hard kinds, `reef seed-berghia`, gate.
6. Both normal suites once; commit; report.

## Review focus

- No anemone left: larvae and groups die out, nothing loops or divides by zero.
- `animal.max_foragers` reached: groups wait.
- A slug whose partner dies, leaves or is eaten on the way.
- A spiral whose shelter a crab takes.
- A small slug among pieces only.
