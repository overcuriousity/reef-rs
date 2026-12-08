# Handoff: stage 3, swarm animals as representatives with rules (2026-12-08)

Branch `stage3` (pushed). Read first, in order:

1. this file;
2. design `docs/superpowers/specs/2026-12-08-stage3-swarm-rules-design.md` (owner-approved);
3. plan `docs/superpowers/plans/2026-12-08-stage3-swarm-rules.md` (all 7 tasks done);
4. results `docs/gates-stage3.md`;
5. the earlier handoffs `docs/handoff-stage3-patch1-half1.md` and `-half2.md` (item 1 there is
   resolved by this work).

`CLAUDE.md` holds: release builds, both normal suites under 8 minutes (now 75 s together), no
tank-day runs in normal tests, and one on-demand multi-day side-world check per completed patch.

## What is waiting: rebase on `rock-face-films`, then the check once more

The owner tunes the microbes' films in branch `rock-face-films` (another session). **As soon as
it is merged into `master`, rebase `stage3` onto `master`**, then re-run the 30-day check (below)
once, and compare with `docs/gates-stage3.md`. The owner suspects the copepods starved because
the films held far too few microbes. Do not tune copepod parameters before that.

### Conflicts to expect (looked at on 2026-12-08 against `origin/rock-face-films` c7e544d)

`rock-face-films` branched from `master` at 382a564 (before stage 3) and touches 60 files under
`crates/`. The serious one is the **save format**:

- `rock-face-films` makes **its own format 9** ("every rock cell has a face; face_relief and
  back_share"). It sets `OLDEST = 9` and removes the readers for formats 7 and 8 (`save/v7.rs`,
  `save/v8.rs`, the fixtures `tiny-v7.reef`, `crates/reef/tests/fixtures/tiny-v7.reef`, the
  upgrade tests in `save/mod.rs`, `migrate.rs`, `serve/keeper.rs` and `serve/lifecycle.rs`).
- `stage3` has **format 9** (animals, the coral's catch of copepods) and **format 10** (this
  work: dials instead of networks, `copepods_per_l_rock`). It keeps the v7 and v8 readers, adds
  a frozen `save/v9.rs` with the copepod merge, and has the fixture `save/fixtures/tiny-v9.reef`.
- **Recommended resolution (confirm with the owner before doing it):** no stage 3 tank was ever
  published ("Format 9 is defined by the tasks of stage 3 together: no format 9 tank is
  published before stage 3 ends", `save/mod.rs`). So take `rock-face-films`' format 9 as the
  base and make stage 3's whole change **one** new format 10 (faces + animals + the coral's
  catch + swarm rules). Drop the stage 3 `save/v9.rs`, its copepod merge and `tiny-v9.reef`,
  and add the upgrade 9 → 10 from `rock-face-films`' format 9: no animals, the animals'
  parameter section from the defaults, `catch_copepods` from the program's species, as
  stage 3's `v8.rs` upgrade did. Freeze `rock-face-films`' world as `save/v9.rs`, with a fixture
  written by that program. Keep the doc comment on `VERSION` telling the history.
  The tests to carry over or drop with it, in `save/mod.rs`: `a_format_9_tank_loads_as_format_10`,
  `a_format_9_world_made_here_upgrades_to_itself` and
  `migrating_format_9_merges_copepods_without_gain_or_loss`, and stage 3's `tiny_v8` tests.
- Other likely conflicts:
  - `params/default.toml` and `docs/params-changelog.md`, appended on both sides;
  - `world.rs` (seeding, step order, pinned fingerprints: `rock-face-films` re-pinned "the small
    world's two fingerprints", and stage 3 seeds no copepods in `small_world`, so its pins hold
    if the animal section is skipped as before);
  - `serve/inspect.rs`, `serve/wire.rs`, `crates/reef/src/main.rs`, `migrate.rs`;
  - client `scene.js`, `layers.js`, `view.js` (stage 3 added `animals.js` and the "Animals" layer);
  - `crates/reef/tests/cli.rs`, `migrate.rs`.
- **The lamp changes** (default lamp 1000 at the surface) do not move the copepods' night
  threshold (`night_light`, PAR of about 5 µmol/m²/s), but they change film growth, which is the
  point of the re-check.
- `rock-face-films` also sets a run-in of at least 30 days ("the standard rule's earliest day
  is 30"). The 30-day check below is not a run-in gate and is unaffected.

### The 30-day check, again

`crates/reef-core/tests/copepod_check.rs` (ignored):
`cargo test -p reef-core --release --test copepod_check -- --ignored --nocapture` (about 25 min,
2 × 4 threads). It runs the reference tank (seed 7) with one naive Pocillopora, with and without
its copepods, **unfed**, and prints a line a day for each. For the re-check:

- **Feed it**, as a kept tank would be: the owner pointed out that keepers never feed hitchhiker
  copepods on purpose; they live on films and on the detritus of normal feeding. Give both
  tanks the same daily meal at noon (`Command::Feed { grams }`, sized like
  `serve::maintenance::suggested_feed_g` would, or a fixed ration stated in the doc). Record the
  choice.
- Its assertions are: the books close (drift < 1e-9), copepods live at the end, the coral caught
  some, and films hold at least half the control's carbon. The **finding to look at** is whether
  the copepods now move the grazer strains (they did not, to within 0.5 %), and whether they
  still starve (they ate about 12 % of their carbon a day and breathed about 50 %).
- Update `docs/gates-stage3.md` with a dated second section; keep the first.

## What this work did (commits 52f0168..0fce0a3 on `stage3`)

- **Representatives:** each simulated copepod stands for `represents` = 10 real ones (species
  file). `AnimalBody::per_representative` multiplies `c_adult`, `c_egg`, `graze_rate` and
  `clearance` when the file is read, so every booking path books for ten. `intake` caps per
  head (at most `1 - 0.5^N` of anything a step).
- **Rule with dials:** `animal/rule.rs`, `Rule::Tisbe` (the former `scripted_tisbe`, its sources
  kept), five dials inherited per brood (× exp(0.05 × gauss), clamped): `night_light`,
  `taste_step`, `follow_gain`, `rise_speed`, `breed_reserve` (ranges in the species file). The
  rule reads only its senses (`senses::sense_rule`); the scent map is not built (kept for
  patch 2's foragers). The rule runs every step.
- **Gone:** `SwarmNet`, the swarm stock `tisbe/stock.bin`, `animal/seed.rs`, `hatch/animal.rs`,
  `World::add_animals`, `hold_dissolved`, `hold_fields`, `animal_senses`. `reef hatch --species
  tisbe` is refused ("swarm species have no hatchery").
- **Seeding:** `[animal] copepods_per_l_rock` = 280 real copepods per litre of rock in the rock
  layer (`World::rock_litres`); converted so the default tank keeps its ≈9,800 (976
  representatives).
- **Counts:** `AnimalDay` counts real animals; the feeding advice's copepod count is real
  animals; the inspector's animal answer has `represents` and `dials` (protocol stays 7,
  additive).
- **Results:**
  - speed gate 1.09× (5.22 against 5.70 ms a step, default tank, 2 threads; gate 1.5×);
  - the 30-day check passed its assertions, with the finding above.

## Owner's decisions of 2026-12-08 (also in the design)

- Swarm animals run a sourced rule whose dials are inherited (C of the design). Foragers keep
  networks with learning.
- Representatives with a fixed factor per species, 10 for copepods.
- Copepods are seeded by rock volume.
- The feeding advice keeps its copepod share (`feed_share` 0.1): "it doesn't hurt if the food
  assessment covers them".

## Small things left as they are (the final review's minors)

- `reef hatch --species tisbe --seed-only` (the old changelog command) gets clap's "unexpected
  argument" error rather than the swarm refusal.
- `represents` is read from the compiled species file when a tank is loaded, not stored in the
  save. Changing it later rescales existing tanks silently; it would need a format bump and a
  migration then.
- `ScentMap::build` (unused until patch 2) still weighs each animal 1, not `represents`.
- The test `a_format_9_world_made_here_upgrades_to_itself` checks inventory only (moot if the
  recommended save resolution drops it).
- Stale "network" wording in comments: `animal/mod.rs` (the finite check), `motion.rs`
  ("by its network's outputs"), `world.rs` ("Senses, networks and moves").
- A warning in the `reef` crate's tests about the unused helper `edge_cell` in `serve/inspect.rs`
  was there before this work.

## Still open from patch 1 (`docs/handoff-stage3-patch1-half2.md`)

- Item 2: copepods in the picture (drawn depth within their layer; their colour). With a tenth
  as many drawn animals the pale bands along rock edges should be thinner; not looked at.
- Item 3: the night-rise source (Alldredge & King 1977) is cited from memory, not checked.
- The owner's acceptance of the picture closes patch 1.

## After that: the rest of stage 3

Patches in order:

- **2, trochus:** the first forager. A network with memory and reward-gated Hebbian learning,
  films on the front glass, spawning with larvae, sale in the shop. This is the largest
  remaining piece.
- **3, bristle worm and amphipod:** swarm species on the rule-and-dials plan, each with its own
  rule, dials and `represents`.
- **4, sponge and glass anemone:** body plans built on the coral code.
- **5, the crab.**

Then the end of stage 3:

- the corals re-hatched;
- the grazers' stand-in death removed;
- a fresh tank started from live rock carrying the whole cast, with its run-in gate and speed
  gate (1.5× stage 2).
