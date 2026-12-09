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

## Done 2026-12-09: rebased on master (5b9940d, PR #26, the tank's flow)

`stage3` was rebased three times: on 2026-12-08 onto f0b2b57 (PR #18, rock-face-films; stage 3
was format 10 then), on 2026-12-09 onto 44cf20f (PR #24, the corals' light; format 13), and on
2026-12-09 onto 5b9940d (PR #26, the water solved as a fluid; master's own format 13):

- **Save format 14.** Master's format 13 is frozen in `save/v13.rs` (a copy of the parameters
  without `[animal]`, of a coral's body and species without `catch_copepods`, of the world
  without `animals`). `v12` still builds the program's world to solve the water anew, then
  writes it as format 13 (`v13::World::from_world`); `v11` and `v12` keep their corals in
  `v13`'s species copy. `v13` upgrades to the current format: no animals, the animals' section
  from the program's defaults, each species' catch from the program's species of the same
  name. Master's real format-12 tank (`tests/data/format12.reef`) loads through the whole chain.
- **Wire protocol 8.** Stage 3's additions (picture 7, the animals; `animal_species`;
  `api/animal`; the animals layer; the feeding groups) are protocol 8, made in the commit that
  streams the animals; master's protocol 7 is the front layer's sand.
- The pumps are jets with a kind now: the animals' export at the overflow, and two tests, find
  it by `PumpKind::Overflow` (it is still in the back layer).
- `tests/film_budget_probe.rs` (master's) sets `CellEnv::stand_in` to false: faces are grazed
  by animals, as in the step; it changes only a grazer's budget.
- The two small-world fingerprints were re-pinned (same length as master's, new hash);
  `bytes_without_corals` keeps the `hydro` parameters, as master's does.
- Every rebased commit passes `cargo check --all-targets`; at the last one both normal suites
  pass, and the node client tests.

Earlier tips are kept as local branches `backup/stage3-origin-pre-rebase` (4789ff2, what
`origin/stage3` held), `backup/stage3-local-pre-rebase` (8b3fb4b) and
`backup/stage3-rebased-on-44cf20f`. **The 30-day check below is still to run**, now on master's
films and its solved water.

## Still waiting: the 30-day check, again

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
