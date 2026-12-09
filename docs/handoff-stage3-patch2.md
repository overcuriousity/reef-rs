# Handoff: stage 3, patch 2 (trochus)

Branch `stage3`. Spec: `docs/superpowers/specs/2026-12-07-stage3-cast-design.md`, section 3.
Patch 2 is split in three plans: 2a front glass films and the wipe (done), 2b the trochus
forager (done, branch `stage3-trochus`, rebased on `stage3` at fa50f6e, not pushed), 2c
spawning, larvae and the forager hatchery. Executed natively (owner).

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
- **The seed's agreement is low**: MSE 0.012 to 0.015, but all seven outputs within 0.1 of the rule
  in only 4 to 13 % of samples (the rule switches sharply). Whether a fit this loose will do as a
  starting brain is yours to decide; 2c's hatchery will show whether the stock keeps the behaviour.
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
  strategy. All seven outputs within 0.1 of the rule in only 4 to 13 % of samples, MSE 0.012.
  Proposed to the owner and not yet decided:
  - train all layers by backpropagation through time on the same recorded pairs, weighting hold,
    eat and direction, with hand-chosen cases (blocked, on the glass, rich film);
  - then an on-demand behaviour check: stock snails against the rule on one tank for a few tank
    hours, comparing carbon grazed, distance crawled and time on the glass.

  Snails keep their brains in the save, so the deployed tank's snails keep today's stock.

## 2c starts from

- Sexes on `Forager` (none today; every trochus is alike).
- `FOUT_BREED` is the spawn output; `forager::to_outputs` sets the swarm's breed to 0 today.
- Gametes go to the pool, with the sperm-limitation curve; trochus larvae are swarm-plan animals
  with larval data, and settle into a forager carrying the parents' brain, mutated
  (`ForagerNet` mutation by `animal.mutation_sigma`).
- The forager hatchery selects from `stock.bin`; `reef seed-forager` writes the starting stock.
- Then the multi-day side-world check of patch 2, once.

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
