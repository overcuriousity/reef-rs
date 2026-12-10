# Handoff: stage 3, patch 2 (trochus)

Branch `stage3`. Spec: `docs/superpowers/specs/2026-12-07-stage3-cast-design.md`, section 3.
Patch 2 is split in three plans: 2a front glass films and the wipe (done), 2b the trochus
forager (done, merged into `stage3`), 2c spawning, larvae and the forager hatchery (done).
Executed natively (owner).

## 2026-12-10: the trochus is now a rule species

Commits 8f47f65, 106bba6, 50093e3 and 5b7f9d9 supersede the network/stock/hatchery decisions in
the historical patch-2 account below. The trochus runs its detailed, statically dispatched rule
with six inherited dials and explicit `RuleState`; movement, physiology, diet, spawning bodies,
matter bookkeeping and motor outputs remain the shared implementations. Cohorts carry their
mother's dials mutated once and settlers copy them exactly. Tisbe remains on its unchanged rule.

- **Animal migration is format 18; current save format is 19 after the coral-controller addition.**
  Format 17 is frozen in `save/v17.rs`; every old snail and cohort gets its
  species' starting dials, every snail default rule state, and place, sex, body, counts and matter
  stay unchanged. The supplied day-45 aquarium loaded through the real path and its SHA-256 stayed
  `8832edb3d7d5e210b6de3b21ef87d653f9eecbdffe43df7a8a00c187e43a5ccd`.
- The inspector answers rule, named dials and blocked steps. `AddAnimal.brain` remains accepted but
  ignored. The trochus stock, fitting command and forager hatch route are gone. **No trochus hatch
  is to be run.** The coral networks, stocks and resumable coral hatchery are untouched.
- The 600-step check passed: snail 13434 moved 5.1 fine cells with 1 blocked step; snail 13435
  moved 18.0 with 0 blocked steps. The one-day face probe passed with all five snails alive; the
  added snails spent 44.7 % and 99.9 % of minutes on faces and ended at 11 % and 6 % reserve. Full
  numbers are in `docs/gates-stage3.md` and `docs/params-changelog.md`.
- Both normal release suites passed together in 2 min 44 s. Nothing was pushed or deployed. The
  owner's live post-deploy checks remain: confirm both former live snails move and feed after a
  tank day, inspect their dials/state, and check spawning only under the rule's dark, dim-moon and
  body conditions.

## 2026-12-10: coral controllers and the fixed comparison

Commits 73053c2 and 4a0b0de add `CoralBehaviour::{Network,Rule}` to every colony and drifting
piece, format 18→19 with exact old-network preservation, typed Pocillopora/Xenia rules and frozen
inherited dials, and the fixed comparison command. Recruitment, splitting, fragments and drift
inherit the appropriate controller; attachment leaves the already-inherited controller unchanged.
Shop defaults, every network stock and the resumable coral hatchery remain. Physiology, growth,
feeding physics, stress, bleaching, motor outputs and matter bookkeeping stay common.

The single comparison ran for 10 tank days at seeds 1 and 2 with two threads. Its complete report
is `target/tmp/coral-rule/comparison.json`; settings, all run rows and interpretation are in
`docs/params-changelog.md`, with the gate summary in `docs/gates-stage3.md`. The read-only input's
SHA-256 remained `8832edb3d7d5e210b6de3b21ef87d653f9eecbdffe43df7a8a00c187e43a5ccd`.

- All 21 colonies survived every run. Pocillopora networks lost 1.831/1.842 % of tissue at seeds
  1/2 against 5.628/5.622 % on rules, gained 0.055755/0.055683 mol skeleton against
  0.048109/0.048168, and scored 0.061708/0.060446 against 0.055903/0.055512. These network
  advantages exceed the observed seed spreads.
- Xenia networks lost 1.277/1.278 % against 2.616/2.707 % on rules. Network/rule scores were
  0.027667/0.024414 at seed 1 and 0.029330/0.027399 at seed 2. The mean arm gap lies between the
  two arms' different seed spreads, so it is not beyond every within-spread reading.
- Rules gave both species lower stress and higher ending symbionts/host. Networks extended about
  98 %; rules about 62 % for Pocillopora and 65 % for Xenia in the tank. Xenia pulsing remained
  close in absolute terms. Lit/dark values were close within each arm.
- Strict matter-drift validation is not wholly green: network seeds 1/2 gave 1.498e-12/1.456e-12,
  above the plan's 1e-12 tolerance; rules gave 4.895e-13/5.204e-13. The values are far below the
  existing 30-day 1e-9 gate, but their per-element source is not captured and no fix is claimed.

Both normal release suites passed in 2 min 59.338 s. The JSON passed metadata, pairing, finite-value
and mean checks. No parameters or protocol changed after outcomes, and there was no second run,
push or deploy. **Owner decision pending: keep coral networks or adopt rules.** Any removal,
production-default change, hatchery retirement or deployment is separately reviewed work.

## 2a: done (plan `docs/superpowers/plans/2026-12-09-stage3-patch2a-glass-films.md`)

- 503af77..2e92ad2 (tasks 1 and 2): the front pane's inside is a microbe place. Glass slots
  follow the front grid's (`World::glass_base()`, `SlotPlace::Glass`), one per tile of
  `glass::GLASS_TILE` = 4 cells (24 mm): 54 × 23 = 1,242 in the default tank. A tile's open share
  (front water not filled by coral) scales its water, area, exchange and light. Light: the front
  layer's at the open cells × `faces::vertical_share` (0.27). Exchange through the front slab's
  boundary layer at the pane (`transport::glass_contacts`). Settled on as any surface. Save
  format stays 14; formats 13 and older get bare glass on upgrade (`save/v13.rs`).
- 16ada1c (task 3): `Command::WipeGlass {}` (key holder only; the care panel's "Front glass"
  button). All glass film goes to the open water as particulate C, N, P; the command is logged.
- f39003b (task 4): protocol 9. Picture 8 is the per-tile transmission in 16 bands; hello
  `glass_tile`. The page multiplies the finished picture by a per-tile tint, blended between tile
  centres (`client/js/glass.js`, `View.setGlass`). Microbe layers in the inspector gain `glass`;
  a cell's answer holds the film on the glass in front of it.
- f9f2185: the glass's grazers keep the stand-in crowding death (no animal reaches the glass
  until 2b).
- Cost: +7 % per step (10.05 → 10.76 ms, default tank, 2 threads). Suites: 103 s, 1,131 tests.
  `docs/gates-stage3.md` "Patch 2a: speed"; `docs/params-changelog.md` 2026-12-09 glass entry.

## 2b: done (plan `docs/superpowers/plans/2026-12-09-stage3-patch2b-trochus-forager.md`)

Branch `stage3-trochus`, f2e60cf..2d0303a on `stage3` (fa50f6e). Not pushed: `origin/stage3-
trochus` holds the two plan commits from before the rebase, so a push needs `--force-with-lease`.
The rebased commits f2e60cf to 868e342 do not build on their own: the trochus file gains the
`jump_mm` the Tisbe work made required only in 4a457e2.

- f2e60cf: the trochus (*Rochia nilotica*, WoRMS 1251282) is the first forager species
  (`animals/trochus/species.toml`, `sheet.toml`): its numbers with their sources read 2026-12-09,
  or marked assumption or author's call; `represents` 3; `[forager]` walks the glass, sold, 30 L a
  head, rock chance 1/3. Changelog entry written before any simulation was seen.
- a38d698: `ForagerBrain` (`animal/forager.rs`): 32 senses, 16 recurrent hidden, 7 outputs;
  reward-gated Hebbian learning (gain from its meals, harm), clamped; the stock file `stock.bin`.
- d985313: `Animals::foragers`, checked and saved in format 14 (format-14 files from before 2b no
  longer load; scratch only).
- 09d9c9f, cf08e57: the glass as a flag (`on_glass`, front layer only); senses (`sense_forager`),
  crawling (`animal/crawl.rs`: onto and off the pane, across layers, sinking when it lets go),
  grazing the glass's film (`body::graze_slot`), learning, dying, the overflow. The glass's
  grazers lose their stand-in only while a glass walker lives (`build_cache`). Every mole is booked.
- 7ae292f: protocol 10. The animals picture carries foragers after the capped swarm, `layer` 3 =
  the glass, `flags` bits 1 to 4 every animal's heading.
- 8b92aeb: `client/js/trochus.js`: the snail as pixel art, its shell from the side on rock and sand,
  its foot through the glass, turned in 16 steps.
- afe5d66: `reef seed-forager` fits the starter brains offline to a written rule of the trochus's
  behaviour (`animal/seed.rs`); the stock is 8 nets from the one on-demand fit
  (`docs/gates-stage3.md` "Patch 2b: the trochus seed").
- 0eefa3e: a new tank's live rock brings one young trochus with chance 1/3, paid from the rock's
  dead material (cast design section 4 amended). Seed 7, the default tank, draws one.
- 2ae4d0e: `AddAnimal` / `RemoveAnimal` (logged; imported and exported in the ledger),
  `animal.max_foragers` 200; hello's `sold`, `stock`, `represents`, `suggested`; a shop card per sold
  species; the inspector's Take out.
- 868e342: `api/animal` answers foragers with their brain; the animals layer counts them.
- 4a457e2: after the rebase, a forager's jump is 0 (only swarm species must jump).
- e38c4d2 (asked by the owner during 2b): **a predator sense**. A species file may name the
  animals it eats (`eats_animals`); a swarm animal senses the nearest such animal within 2 fine
  cells (`SIN_PREDATOR`, `S_IN` 32) and Tisbe jumps away from it as from a coral. Nothing eats an
  animal yet (trochus grazes films), so no tank changes. A forager gets no new input: its
  network would learn to flee from what it smells (owner: coded in a swarm's rule, learnt by a
  network). A predator forager will need its own input and a refit of its stock.
- 2d0303a (final review): learning moves a weight at most 4 (`W_LEARN_MAX`) from what it inherited,
  not to ±4, since the fitted stock nets hold weights up to 11.8 that the old clamp cut down at a
  snail's first meal. The corals' hatchery side worlds get no rock trochus
  (`World::create_without_rock_foragers`).
- Cost: about +1 % a step (8.28 to 8.41 ms before, 8.38 to 8.44 ms with 1 and 21 snails).
  Suites: 93 s, 1,193 tests. `docs/gates-stage3.md` "Patch 2b: speed".

## Open for the owner

- The haze has **not been seen in a browser** (no browser extension or Chromium here). Look at a
  tank a few days old, then press "Wipe the front glass".
- **The snail's drawing has not been seen** (no browser was driven here; a headless Chromium
  exists only in another project's Playwright cache). Look at a trochus on the rock, on the sand
  and on the glass, buy one from the shop (toggle at Front, let go over open water: the glass), and
  open it in the inspector. Check that a drop in the middle of a large rock face, which may find
  no surface within 4 fine cells and be refused, is acceptable.
- **The seed's agreement is low**: the first stock had MSE 0.012 to 0.015, all seven outputs
  within 0.1 of the rule in only 4 to 13 % of samples (the rule switches sharply). The stock
  refitted on the live tank with the rock's face (34fb643, owner's request): MSE 0.0116 to
  0.0138, agreement 17 to 27 %. Whether a fit this loose will do as a starting brain is yours to
  decide.
- The weakest trochus numbers (changelog entry): `graze_rate` derived from juvenile growth, no
  ammonia, nitrite or low-oxygen value of a trochid (an abalone stood in), a derived sinking speed,
  and `c_adult` that may be about three times too low (Soekendarsai 1997).
- The predator sense's reach (2 fine cells) is an assumption; it acts only once a species eats
  copepods.
- The patch's multi-day side-world check is run once when the whole of patch 2 is complete (2c),
  not after 2a or 2b.

## Stage 3 deployed early (owner, 2026-12-09)

- After 2b was merged, the owner decided to deploy `stage3` now (copepods and trochus) as a new
  tank: run in, corals and trochus placed, some days of fast forward. The owner hands that
  tank's export to the agent doing 2c, and inspecting it is patch 2's multi-day check (this
  overrides section 3 of the cast design: stage 3 on a branch until the end, the check after 2c).
  Report findings; change no parameter without the owner (master spec 13).
- **Open: the trochus starter brains are untested in behaviour.** The stock was fitted by solving
  only the output layer over random input and recurrent layers, plus a short (1+1) evolution
  strategy. All seven outputs within 0.1 of the rule in only 4 to 13 % of samples, MSE 0.012
  (17 to 27 % after the refit of 34fb643; in the face check two snails of the new stock kept 40
  and 43 % of their reserve, while the live tank's two snails, on their older brains, starved).
  Proposed to the owner and not yet decided:
  - train all layers by backpropagation through time on the same recorded pairs, weighting hold,
    eat and direction, with hand-chosen cases (blocked, on the glass, rich film);
  - then an on-demand behaviour check: stock snails against the rule on one tank for a few tank
    hours, comparing carbon grazed, distance crawled and time on the glass.

  Snails keep their brains in the save, so the deployed tank's snails keep today's stock.

## 2c: done (plan `docs/superpowers/plans/2026-12-09-stage3-patch2c-trochus-spawning.md`)

On `stage3` (rebased on origin/stage3, last at 34fb643), 8ef003b..c0621c6. The owner said
"looks good, implement" to: larvae as cohorts in the water carrying the mother's brain, and
trade-size snails spawning if a source supports it (keepers' reports found, so they do).

- 8ef003b: the trochus file's `[spawn]` table (sex ratio, egg with jelly 230 um, larvae settle
  after 3.5 days: FAO hatchery manuals read 2026-12-09; sperm and egg lifetimes, sperm mass and
  speed, fertilisation efficiency, last larval day and settling hazard are assumptions).
  Changelog "2026-12-09: trochus spawning and larvae (stage 3, patch 2c)" holds every author's
  call. No existing value changed.
- 776add2: **save format 17**: `Forager::female` and `Animals::water` (`SpawnWater`: active
  sperm per species, drifting `Cohort`s, a day's `SpawnDay` counts). Format 16 is frozen in
  `save/v16.rs`; older tanks get each forager's sex drawn from the seed and its id. The deployed
  tank (format 14) loads through the chain.
- 56eca7a: foragers pass through their stages (`breed::advance_stage`; before this a rock
  trochus stayed young forever) and spawn (`animal/spawn.rs`): breeding output above 0.5,
  breeding stage, reserve at least `brood_reserve`, rested `brood_days` (`brood_s` counts a
  forager's rest down). A female's 50,000 eggs per real head become a cohort carrying her net
  mutated once; a male's sperm carbon becomes particles at once and its count the water's sperm.
- 6797ca0: `animal/larvae.rs` steps the water every body step: fertilisation by a collision rule
  (`beta x S / V`), egg death, larvae burning their yolk, settling after `larva_days`, death at
  `larva_days_max`; the skimmer and water changes take eggs and larvae as drifting cells; every
  3 settled larvae become a young simulated trochus on a rock or sand surface (`place_settler`),
  up to `animal.max_foragers`, beyond which they stay adrift.
- b8fa94b, 44119da: corals that catch zooplankton (`catch_copepods > 0`: Pocillopora, not xenia)
  take eggs and larvae at the share of drifting cells their budget takes, as prey.
- 54c2124: the inspector shows a snail's sex and whether it rests after spawning
  (`api/animal` gains `"sex"`, protocol stays 11).
- ae91f56: **the forager hatchery**: `reef hatch --species trochus --water TANK.reef` runs
  candidate nets (the stock, the naive net, mutants) as 4 snails, two of each sex, in the coral
  hatchery's small side world for 25 days, the dissolved water held and particles eaten down,
  scored by the carbon of the snails and their larvae; writes `out/stock.bin`.
- Cost: none measurable (`docs/gates-stage3.md` "Patch 2c: speed"). Suites: 1,256 tests, 2 min 54 s.

## Open for the owner after 2c

- **No snail in a tank spawns yet.** The written seed rule says breed 0, so the fitted stock
  (the refit of 34fb643 too)
  keeps the breeding output near 0, and the naive net sits at exactly 0.5 (spawning needs above
  0.5). Spawning starts only once a stock asks for it: by a refit of the seed with a spawning rule
  (part of the open decision on better seed training), or by a forager hatch selecting for it
  (its score counts young). Neither has been run. **But the final review found that the
  hatchery's score, as the design sets it (carbon alive after 25 days), selects against
  spawning:** a full brood costs a female about 18 % of her carbon, a male's sperm turns to
  particles, and the few young that settle in 25 days weigh almost nothing. A hatch run will
  keep non-spawners. Before a hatch is run, the owner decides: a longer span, a score that
  counts young by number, a seed rule that spawns, or something else.
- **The forager hatch has not been run** (on demand: 16 nets x 25 days per generation is a long
  run). The side world is the default small tank with the reference tank's water; its lamp is the
  small tank's own (author's call).
- **The spawning numbers are mostly assumptions** (changelog entry). The weakest:
  `fert_efficiency` 0.1, `sperm_hours` 2, `egg_hours` 4. A real tank with few snails then
  fertilises few eggs unless a male spawns within hours of a female, as the design wants.
- Settlement is bounded by `animal.max_foragers` (200); a fertilised spawning can bring tens of
  thousands of larvae, so a tank where snails spawn together will fill to the cap with young that
  then live or starve by the films. Whether that is acceptable, or the cap should be lower for
  settlers, is the owner's to judge once spawning happens.
- Smaller points from the final review, left as they are: a settler can be placed in open
  water against a side pane (that counts as a surface for copepods); the day's settled count
  counts again larvae sent back adrift at the cap; larvae burn oxygen without the body's
  oxygen limit (a tiny amount); `hold_dissolved` holds particulate silica (opal); water changes
  and the skimmer do not dilute the active sperm count.
- **Patch 2's multi-day check** is the owner's export of the deployed stage 3 tank (owner,
  2026-12-09); no multi-day run was made here. The deployed tank is format 14: the new program
  reads it, gives its snails a sex, and starts with an empty water.

## Between 2a and 2b: Tisbe's behaviour (plan `2026-12-09-tisbe-behaviour.md`)

Asked by the owner after asking whether the copepods' rule is realistic (design
`2026-12-09-tisbe-behaviour-design.md`, with its sources).

- By day on a surface Tisbe searches by staying: slow and turning where there is food, fast and
  straight where there is little (dials `food_half`, `turn_most`; a turn of its own each step
  from its id and the step, the same on any thread count).
- At night it swims up only to `rise_height` (0.15 m) above the rock, sand or coral below it
  (Alldredge & King 1985), then is carried.
- Touching coral it jumps 8 mm away from it (`body.jump_mm`; Kiørboe et al. 2010).
- Six dials, still save format 14 (format-14 files made before this no longer load; scratch
  only). Speed: about 2 % faster. Open for the owner: look at the copepods by day on the films,
  at night, and beside the corals.

## Copepod pools (plan `2026-12-10-copepod-pools.md`)

Asked by the owner after seeing far too many copepods spread through the depth of the live tank
(design `2026-12-10-copepod-pools-design.md`, approach B, "hide 99 %").

- A simulated copepod outside the rock is one real copepod (`represents` 1). The others hide as
  numbers in a pool per rock or sand surface slot (rock layer, front layer, faces): young and
  adults with their carbon, reserve, harm and the pool's mean dials. A pool eats its slot's
  film, breathes, grows, broods and dies by the single copepod's body with expected shares
  instead of draws; its heads crawl to neighbouring pools; it releases copepods (`emerge_per_day`,
  three times at night) and copepods standing on a pooled surface by day hide in it
  (`hide_per_day`). Corals catch only the copepods outside (the catch was already negligible
  against their tissue, owner's acceptance).
- Save format 18; `reef migrate` puts every copepod of a format-17 tank, as its ten heads, into
  the nearest pool. Counts, the feeding advice and the inspector count hidden heads too;
  `GET /api/cell` answers `"copepods"` for a slot with a pool.
- Picture: copepods at opacity 0.35; drifting trochus eggs and larvae as pale motes (none until
  a snail spawns).
- **Protocol stays 11** (deviation from the design, which allowed a new number): `larvae_n` in the
  readings and `"copepods"` in the cell answer are fields a page of protocol 11 may ignore,
  recorded in `wire.rs` as added within protocol 11.
- Speed: no measurable change (`gates-stage3.md`, "Copepod pools: speed").
- The one check (changelog, "copepod pools as built, and the one check") found that pools never
  released a copepod once crawling had spread them thin; fixed (release rounded by chance). On a
  new default tank the share outside by day was about 1 % on day 1 and 2.3 to 2.5 % on day 2,
  still rising.

Open for the owner:

- **Run the check on the live tank.** `WORLD=<export of the live tank> LAMP=1000 FEED=0.18 DAYS=2
  cargo test -p reef-core --release --test pool_probe -- --ignored --nocapture`. If the share
  outside by day settles outside 0.5 to 2 %, `emerge_per_day` gets its one re-fit (changelog
  entry first). The rising share on the new tank comes from copepods off a pooled surface (open
  water, glass, back layer) that never hide; if that holds in the live tank, the fix may be a
  hiding rule for them rather than a smaller `emerge_per_day`.
- A new tank's copepods fall by about a third in two days (the program before the pools: about
  a quarter): the films of a new tank are too thin for them. Whether new tanks should be seeded
  with fewer copepods is the owner's call.
- Look at the picture: copepods by day and at night, and the larva motes once a snail spawns.
- Smaller points: pools and single copepods each take up to `coral.uptake_share` of the open
  water's oxygen in a body step (together up to twice that); the day's born and died counts of
  pools are rounded by chance per step.
