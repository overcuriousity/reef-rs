# Copepods hidden in the rock as pools — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Copepods live mostly as numbers in pools on the rock and sand surface slots. About 1 % (3 % at night) are single animals of one real copepod each, running the Tisbe rule. Drifting trochus eggs and larvae are drawn as motes, and copepods are drawn fainter.

**Architecture:** A new `animal/pool.rs` holds `Pool` (per surface slot: young and adult heads, their carbon, reserve and harm, the mean dials) and pure functions for a pool's body, its exchange with single animals and diffusion between pools. The body reuses `body_step` through a small refactor: a body passed in, a death chance returned. `graze_slot` is split so a pool grazes as n heads with a cap of half. `Animals` gains `pools`; save format 18; `v17.rs` freezes format 17 and moves every representative into a pool. The world seeds pools, steps them in the coral step, and exchanges heads with the single animals. The server adds `larvae_n` to the readings and the hidden copepods to the cell answer. The client adds a larva mote kind and a copepod opacity.

**Tech Stack:** Rust (reef-core, reef), plain JS modules (client) tested under Node.

**Spec:** `docs/superpowers/specs/2026-12-10-copepod-pools-design.md` (approved by the owner 2026-12-10).

## Decisions

- Owner, 2026-12-10: approach B, 99 % hidden; corals catch only single animals; pool dials averaged, weak selection accepted; `night_emerge` = 3 as a first try.
- Protocol stays **11**, with the additions noted in `wire.rs` as "added within protocol 11" (the repository's rule: added fields and routes keep the number). The spec said 12; adding fields is what the readings and cell answer do, so the rule applies. Report this deviation to the owner in the handoff.

## Global Constraints

- Release builds and tests only. Both normal suites (`cargo test -p reef-core --release` and `cargo test -p reef --release`) together under 8 minutes. Unit tests on tiny worlds, a few steps at most. No normal test runs a tank day (`CLAUDE.md`).
- Every mole booked: `World::drift_since` below 1e-12 in unit tests across pool body, births, deaths, maturation, diffusion, release, hiding, seeding and migration.
- Save format **17 → 18**. `save/v17.rs` freezes format 17 with fixture `crates/reef-core/tests/data/format17.reef`. Write the fixture with the build before any struct change.
- Tisbe `represents` = 1. No other existing parameter changes value (master spec 13). New numbers go in the Tisbe file's `[pool]` table, each `{ value, unit, source }`, under one changelog entry "2026-12-10: copepods hidden in the rock as pools (stage 3)", written in Task 1 before any simulation.
- A run does not depend on the thread count: pool work is serial in slot order, and random draws come from `Rng::new(seed ^ SALT, step, key)`.
- Wording style of the repository: comments and docs as full sentences saying what is. Commits end with the session's attribution lines.

## Author's calls (recorded in the changelog entry of Task 1)

- **Release and hiding rates.** These come from the face check's minutes (changelog 2026-12-09): 83 % of a copepod's minutes on a pooled surface (outline 44.2 + face 11.9 + sand 27.4), 17 % on glass or in open water. A copepod is out for about a day: `hide_per_day` × 0.83 = 1 per day, so `hide_per_day` = 1.2. For 1 % outside by day, `emerge_per_day` = `hide_per_day` × 0.83 / 99 = 0.0101.
- **Night.** `night_emerge` = 3 multiplies `emerge_per_day` at night, and nothing hides at night. Night for a pool means the rule's light sense at the pool's release cell lies below the pool's mean `night_light` dial (the same test as for a single copepod).
- **Diffusion.** D = ½ × `speed_crawl`² × 10 s × 0.1 activity = 1.25e-7 m²/s. Between neighbour pools 6 mm apart, `diffuse_per_day` = D / (6e-3 m)² × 86,400 ≈ 300 per day. Per coral step a pool moves the share 1 − exp(−k × n_nb × dt) of its heads, carbon and reserve, split equally among its n_nb neighbours.
- **Pool body.** Old age: adults die at an extra rate of 1 / adult `days` (24), young never. Maturation: share 1 − exp(−dt / young `days`) of the young (heads, carbon, reserve) move to the adults. Broods: when the adults' reserve is at least the pool's `breed_reserve` dial × their carbon, they give `brood_size` / `brood_days` young per adult head per day. The young are paid from the reserve at `c_egg` each, at most what the reserve above the threshold pays. Harm is the heads' mean. Pools breathe and give off into the open water at the water of their release cell (as a single copepod standing there).
- **Grazing.** A pool's stage grazes by `graze_heads(heads = n, cap = 0.5)`.
- **Release.** A released copepod's stage is drawn by the stages' head shares. It gets that stage's mean carbon and reserve per head, the pool's harm and the pool's dials mutated once. Its age is uniform over its stage's span, its brood timer 0, it stands on the pool's release cell with a random heading, and its signature is the species scent with `scent_individual` noise. A fraction of a head waits in `Pool::waiting`.
- **A hiding copepod's** carbon, reserve and harm (weighted by heads) join its stage. Its dials join the pool's carbon-weighted mean.
- **An emptied pool.** A pool with fewer than 1e-6 heads in all is dropped, and what carbon it still holds goes to its slot's particles.
- **Seeding.** Real count = `copepods_per_l_rock` × rock litres, in equal shares on the rock layer's rock pool sites. Half young, half adults by heads, at their stage's size with a quarter of `reserve_max`, paid from the dead material as now. No single animals at start.
- **Migration 17 → 18.** Each Tisbe animal goes into the pool of the nearest pool site of its layer (face slot if on a face; back layer and open water use the rock layer). Its carbon, reserve and harm join its stage with `represents` = 10 heads; its dials are weighted by carbon. A tank with no pool site keeps each as 10 single animals at its place, each a tenth of its carbon and reserve.
- **Display.** `COPEPOD_ALPHA` = 0.35. Larva motes: `MOTES_PER_LARVA_M3` = 2e-4 motes per larva per m³ (a fertilised spawning of one female, about 75,000 larvae in 0.2 m³, gives 75), at most `LARVA_MOTES_MOST` = 200. Colour `REFLECTANCE.larva` flat 0.75 from 400 to 700 nm (pale cream).

## Review Focus

- **A coral overgrows a pool's slot until no fine cell beside it can be stood on:** the pool stays and still grazes and breathes, it releases nobody, and diffusion still reaches it. Test in Task 5.
- **A big pool on a nearly bare film over many coral steps:** the film never goes negative and the pool starves rather than overdraws. Test in Task 3.
- **A tank with no rock** (sand only, or bare tank): seeding puts the copepods on sand pool sites or none at all, and nothing panics. Test in Task 5.
- **A water change, skimming or overflow export:** never touches pools; single animals as before. Test in Task 5.
- **Migration of a format-17 tank whose copepods stand in open water and the back layer:** every one lands in a pool, carbon exact. In a tank without pool sites they stay single. Test in Task 4.

---

### Task 1: The pool's numbers and one copepod per simulated copepod

**Files:**
- Modify: `crates/reef-core/animals/tisbe/species.toml` (`represents` 1 with its new source; `[pool]` table)
- Modify: `crates/reef-core/src/animal/species.rs` (`PoolDef`, `AnimalDef::pool: Option<PoolDef>`, parsed and validated)
- Modify: `docs/params-changelog.md`
- Test: `species.rs` tests

**Interfaces:**
- Produces: `pub struct PoolDef { pub emerge_per_day: f64, pub hide_per_day: f64, pub night_emerge: f64, pub diffuse_per_day: f64 }`; `AnimalDef::pool`; `AnimalBody::scaled(&self, n: f64) -> AnimalBody` (`per_representative(n)` becomes `scaled(f64::from(n))`).

Values: `emerge_per_day` 0.0101, `hide_per_day` 1.2, `night_emerge` 3.0, `diffuse_per_day` 300.0. Each source is "author's call, 2026-12-10 (design 2026-12-10-copepod-pools-design.md)" with its derivation from the author's calls above. `night_emerge` adds "owner's acceptance 2026-12-10; Alldredge & King 1977, 1985 for the nightly emergence, no share found".

- [ ] **Step 1: Failing tests:** `tisbe_has_pools_and_stands_for_one` (built-in tisbe: `represents == 1`, `pool.emerge_per_day == 0.0101`, `pool.hide_per_day == 1.2`, `pool.night_emerge == 3.0`); `a_pool_table_only_for_swarm_species` (a forager file with `[pool]` refused); `pool_numbers_need_sources`; `scaled_equals_per_representative` (`body.scaled(10.0) == body.per_representative(10)`).
- [ ] **Step 2: Run** `cargo test -p reef-core --release --lib species`: they fail.
- [ ] **Step 3: Implement.** Write the changelog entry first, with all author's calls of this plan. Fix the tests that pinned `represents` 10 (`body.rs:648`, `wire.rs:845`, `inspect.rs:1119`, the seeding count test `world.rs:8936`) to say what they test with 1 (use `tisbe_of(10)` where a test is about representation itself).
- [ ] **Step 4: Run** both crates' lib tests: pass.
- [ ] **Step 5: Commit** "The copepod's pool numbers, and one simulated copepod is one real copepod".

### Task 2: The body as a pool needs it

**Files:**
- Modify: `crates/reef-core/src/animal/body.rs`

**Interfaces:**
- Produces: `pub fn body_step_with(def: &AnimalDef, body: &AnimalBody, g: &Animal, ate: &Intake, env: &AnimalEnv, o2_share: f64, draw: f64, dt_s: f64) -> AnimalOut` (`body_step` calls it with `&def.body`); `AnimalOut::chance: f64` (the death chance of the step, before the draw); `pub(crate) fn graze_heads(w: &World, cache: &Cache, def: &AnimalDef, slot: usize, eat: f32, dt_s: f64, heads: f64, cap: f64) -> Intake` (`graze_slot` = `graze_heads(.., f64::from(def.represents), 1 − 0.5^represents)`).

- [ ] **Step 1: Failing tests:** `body_step_with_the_species_body_is_body_step` (equal outputs on the existing test animal); `the_chance_is_reported_and_a_draw_of_one_never_kills` (starving animal: `chance > 0`, `died == false` with `draw = 1.0`); `graze_heads_of_n_is_n_times_one_below_the_cap` (rich film, heads 50, cap 0.5: intake carbon = 50 × that of heads 1, within 1e-12 relative); `graze_heads_never_takes_more_than_the_cap` (bare film above refuge: every take ≤ 0.5 × reachable).
- [ ] **Step 2: Run** `cargo test -p reef-core --release --lib animal::body`: they fail.
- [ ] **Step 3: Implement** by moving the body into `body_step_with` and computing `chance` before the draw.
- [ ] **Step 4: Run**: pass, and the whole reef-core lib suite unchanged.
- [ ] **Step 5: Commit** "The body takes its numbers as given and says its death chance; grazing by a number of heads".

### Task 3: The pool and its body, pure

**Files:**
- Create: `crates/reef-core/src/animal/pool.rs` (`pub mod pool;` in `animal/mod.rs`)

**Interfaces:**
- Consumes: Task 2's `body_step_with`, `graze_heads`; `AnimalBody::scaled`; `Dials`, `DialDef`, `DIAL_BREED_RESERVE`, `DIAL_NIGHT_LIGHT`.
- Produces:
  - `#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)] pub struct Heads { pub n: f64, pub c: f64, pub reserve: f64, pub harm: f32 }` with `fn carbon(&self) -> f64`.
  - `#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] pub struct Pool { pub species: u16, pub slot: u32, pub young: Heads, pub adult: Heads, pub dials: Dials, pub waiting: f64 }` with `fn heads(&self) -> f64`, `fn carbon(&self) -> f64`.
  - `pub struct PoolOut { pub d_pool: [f64; N_FIELDS], pub d_strains: Vec<(usize, Option<usize>, f64)>, pub d_pore: Vec<(usize, [f64; N_FIELDS])>, pub d_h2o: f64, pub ate_c: f64, pub died: f64, pub born: f64 }` (heads died and born).
  - `pub fn pool_body(def: &AnimalDef, p: &mut Pool, ate: [&Intake; 2], env: &AnimalEnv, o2_share: f64, dt_s: f64) -> PoolOut`: young then adult through `body_step_with` with body `def.body.scaled(n)`, a synthetic `Animal` (age 0, draw 1.0), expected deaths `n × chance` (adults plus `1 − exp(−dt/adult days)`) as particles into `d_pool`, then maturation and broods per the author's calls.
  - `pub fn hide(p: &mut Pool, a: &Animal, def: &AnimalDef)`, and `pub fn release(p: &mut Pool, def: &AnimalDef, rng: &mut Rng, sigma: f32, scent_sigma: f32, id: u64, at: (f32, f32), layer: Layer3, on_face: bool) -> Option<Animal>` (one whole head, or `None` when fewer than one head).
  - `pub fn diffuse(pools: &mut [Pool], pairs: &[(u32, u32)], k_per_s: f64, dt_s: f64)` (pairs are indices into `pools`; each pool moves its share split over its neighbours; heads, carbon and reserve conserved exactly; harm and dials mix by heads and carbon).

- [ ] **Step 1: Failing tests** (tiny world `small_world_with_copepods` or a film world from `body.rs` tests):
  - `a_pool_books_as_a_representative_of_its_heads`: a pool of 40 adults against one `Animal` of `tisbe_of(40)` with equal c and reserve on the same slot, one coral step, eat 1: equal `ate_c`, d_pool O2, DIC, TAN, PO4 within 1e-12 relative; pool deaths = 40 × the representative's `chance` (plus old age).
  - `pool_deaths_are_particles_and_the_books_close`: harm 1, books via `drift_since` below 1e-12.
  - `young_mature_at_their_rate`: no food, dt 1 day: adult heads gained = young × (1 − exp(−1/6.2)) within 1e-9.
  - `adults_with_reserve_give_young_paid_from_the_reserve`: reserve 0.5 × c, threshold 0.35: born = n × 25 / 1.65 × dt_days, capped by the reserve above the threshold at `c_egg` each; the reserve never below 0.
  - `a_pool_never_overdraws_a_bare_film` (Review Focus): pool of 1e6 heads, film just above refuge, 50 coral steps: every strain's `pore_c` ≥ 0 and the reserve falls.
  - `release_takes_one_whole_head_with_the_means` and `hide_returns_it_exactly` (carbon, reserve, heads round trip exact; dials mean weighted by carbon).
  - `diffusion_conserves_heads_and_carbon` (three pools in a row, 10 steps).
- [ ] **Step 2: Run** `cargo test -p reef-core --release --lib animal::pool`: fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run**: pass.
- [ ] **Step 5: Commit** "A pool of copepods hidden in a surface: its heads eat, breathe, grow, brood and die as single copepods do".

### Task 4: Pools in the tank's records (format 18)

**Files:**
- Modify: `crates/reef-core/src/animal/mod.rs` (`Animals::pools: Vec<Pool>` after `water`; `elements`, `carbon_by_species`, `check` include pools; `pub fn heads_of(&self, species: u16) -> f64` = single animals × `represents` + pool heads)
- Create: `crates/reef-core/src/save/v17.rs`; `crates/reef-core/tests/data/format17.reef`
- Modify: `crates/reef-core/src/save/mod.rs` (`VERSION` 18, doc line for 18, `UPGRADES` gains `(17, upgrade_v17_to_v18)`)

**Interfaces:**
- Consumes: `Pool`, `Heads`, `hide` logic (Task 3) for the merge; Task 5's `World::pool_sites` is **not** available yet, so `v17` finds the nearest site with its own function `nearest_pool_slot(world: &World, layer: Layer3, fx: usize, fy: usize, on_face: bool) -> Option<(u32, Layer3)>`. It is placed in `animal/pool.rs` so Task 5 reuses it.
- Produces: `Animals::pools`, `Animals::heads_of`, format 18.

- [ ] **Step 1: Write the fixture** with the build as it stands (format 17): `reef new --seed 7` small tank stepped 30 steps, saved to `tests/data/format17.reef` (as `format14.reef` was made; keep the file small).
- [ ] **Step 2: Failing tests:** `format17_upgrades_with_every_copepod_in_a_pool` (load fixture: `list` holds no tisbe, `heads_of(tisbe)` = 10 × old count, carbon exact against format 17's animal carbon within 1e-12 relative, `drift_since` of the inventory unchanged); `copepods_in_open_water_and_the_back_layer_land_in_pools` (Review Focus; a built format-17 world with such animals); `a_tank_without_pool_sites_keeps_them_single` (ten single copepods each, carbon exact); `pools_are_counted_in_elements_and_checked` (a pool with negative heads is refused by `check`).
- [ ] **Step 3: Run** `cargo test -p reef-core --release --lib save animal::`: fail.
- [ ] **Step 4: Implement**, `v17.rs` after `v16.rs`'s pattern (format 17's `Animals` without `pools`; `NOTE`: "format 17 upgraded to 18: every copepod went into the pool of the nearest rock or sand surface; one simulated copepod is now one real copepod").
- [ ] **Step 5: Run** both suites' save and migrate tests (`cargo test -p reef --release --test migrate`): pass.
- [ ] **Step 6: Commit** "The tank keeps its hidden copepods in pools, and a format-17 tank's copepods go into them (format 18)".

### Task 5: Pools live in the tank

**Files:**
- Modify: `crates/reef-core/src/world.rs` (pool sites in `Cache`; `seed_copepods`; the swarm's coral step; counts)
- Modify: `crates/reef/src/serve/maintenance.rs` (ration counts and carbon include pools)

**Interfaces:**
- Consumes: Tasks 1 to 4.
- Produces:
  - `pub(crate) struct PoolSite { pub slot: u32, pub layer: Layer3, pub face: bool, pub cells: Vec<(u16, u16)> }`, with `Cache::pool_sites: Vec<PoolSite>` (sorted by slot) and `Cache::pool_pairs: Vec<(u32, u32)>` (neighbours: sites of one layer whose cells are 4-adjacent, and a rock cell's outline slot with its face slot). Built in `build_cache` from the rock and front layers' rock and sand slots that `where_is` or `face_spot` returns for at least one free fine cell, plus the slots of existing pools even when they have no cell (Review Focus: overgrown).
  - `World::seed_copepods` seeds pools (author's call).
  - In the swarm's coral step, after the single bodies: (1) each pool's body (`pool_body`) in slot order, grazing `graze_heads` per stage at its slot, env `water_conc` at its first cell (or the slot's own cell when it has none), sharing the step's `o2_share` (pool oxygen added to `asked`); (2) `diffuse`; (3) hiding: each single copepod on a pooled surface by day hides with chance 1 − exp(−`hide_per_day` × dt); (4) release: each pool adds `heads × emerge_per_day × (night ? night_emerge : 1) × dt` to `waiting` and releases whole heads at cells drawn from `cells` (none when `cells` is empty); (5) emptied pools dropped (author's call). Counts: `born`, `died` add pool heads (rounded per day as `u64` from a day float kept beside them, the builder's choice of where).
  - `maintenance.rs`: copepod ration `count` = `heads_of` rounded, `carbon` includes pool carbon.

- [ ] **Step 1: Failing tests** (tiny worlds, a few coral steps):
  - `a_new_tank_seeds_copepods_into_pools`: `small_world_with_copepods`: no single tisbe, pool heads = `copepods_per_l_rock × rock_litres` within 1, matter paid from `dead_c` (books close).
  - `a_tank_without_rock_seeds_on_sand_or_nothing` (Review Focus): sand-only and empty layouts: no panic, books close.
  - `pools_release_about_their_share_and_singles_hide`: one pool of 1e5 heads by day, 6 coral steps: released singles = 1e5 × 0.0101 × dt within ±3 σ; a single on the pooled surface over 1,000 draws hides at 1.2/day within ±3 σ.
  - `at_night_more_come_out_and_none_hide`: lamp off: release rate × 3; no single hides.
  - `an_overgrown_pool_releases_nobody_and_still_lives` (Review Focus).
  - `pools_do_not_leave_with_water` (Review Focus): water change 50 %, skimmer on, overflow: pool heads and carbon unchanged.
  - `the_books_close_with_pools`: 12 steps with pools, singles, coral catching, `drift_since` < 1e-12.
  - `the_same_on_one_and_four_threads`: 12 steps, byte-equal `to_bytes`.
  - `maintenance` test: the copepod ration counts pool heads.
- [ ] **Step 2: Run** `cargo test -p reef-core --release --lib world::` and `cargo test -p reef --release --lib maintenance`: fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** both full suites; note the time (must stay under 8 minutes together).
- [ ] **Step 5: Commit** "Hidden copepods live in their pools, crawl between them, come out and go back".

### Task 6: The readings, the cell answer and the picture

**Files:**
- Modify: `crates/reef/src/serve/frame.rs` (`Readings::larvae_n`: eggs plus larvae of all cohorts per m³ of `cache`-free pool volume, `world.volumes().pool_m3`), `crates/reef/src/serve/inspect.rs` (`cell`: `"copepods": {"young": n, "adult": n, "c": mol}` for a slot with a pool, also under `"back"` and for a face's pool), `crates/reef/src/serve/wire.rs` (notes "Added within protocol 11 (copepod pools)")
- Modify: `crates/reef/client/js/motes.js` (third kind `"larva"`, list `this.larva`, `setReadings(pom, drift, larvae)`), `crates/reef/client/js/palette.js` (`COPEPOD_ALPHA`, `MOTES_PER_LARVA_M3`, `LARVA_MOTES_MOST`, `REFLECTANCE.larva`), `crates/reef/client/js/coralscene.js` (pass `readings.larvae_n`; colour the larva kind; a copepod's pixel is mixed into what is drawn beneath at `COPEPOD_ALPHA`)
- Test: `frame.rs`, `inspect.rs` tests; `crates/reef/client-tests/motes.test.mjs`, `coralscene.test.mjs`

**Interfaces:**
- Consumes: `Animals::pools`, `Cohort`.
- Produces: `Readings::larvae_n: f64`; `larvaMoteCount(n, volumeScale)` in `motes.js`.

- [ ] **Step 1: Failing tests:** `readings_count_drifting_eggs_and_larvae` (one cohort of 1,000 eggs and 500 larvae: `larvae_n` = 1,500 / pool m³); `a_cell_answers_its_hidden_copepods`; `larva motes follow the reading and stop at 200` (JS: `larvaMoteCount(75 / 0.2 m³ …)` = 75; a huge reading gives 200; none for 0 or missing); `a copepod is drawn at its opacity` (JS: over a black pixel a copepod of colour c gives 0.35 × c).
- [ ] **Step 2: Run** `cargo test -p reef --release --lib serve::` and `cargo test -p reef --release --test client`: fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run**: pass.
- [ ] **Step 5: Commit** "Drifting eggs and larvae are drawn as motes, copepods fainter, and a rock cell says what hides in it".

### Task 7: Speed, the handoff, and the one long check

**Files:**
- Modify: `docs/gates-stage3.md` ("Copepod pools: speed"), `docs/handoff-stage3-patch2.md` (a section "Copepod pools", with the protocol deviation and what is open)
- Create: `crates/reef-core/tests/pool_probe.rs` (`#[ignore]`)

- [ ] **Step 1: Speed.** Measure as `docs/gates-stage3.md` does (default tank, 2 threads, 300 steps), with and without copepods. Record ms a step and the factor (gate 1.5×).
- [ ] **Step 2: Write `pool_probe.rs`** after `face_probe.rs` (tank from `WORLD`, `LAMP`, `FEED`, `DAYS` as there): a copy of the live tank, migrated to format 18 on load, two days by default. Every 4 hours it reports: the copepods' total heads, the share outside, films on rock, sand and glass, Pocillopora's copepod catch, and the drift. It asserts only that the books close.
- [ ] **Step 3: Run it once,** on demand, after Tasks 1 to 6 are complete, on the live-tank copy the face check used, if it is still in the session; otherwise ask the owner for an export (`WORLD=… LAMP=1000 FEED=0.18 DAYS=2 cargo test -p reef-core --release --test pool_probe -- --ignored --nocapture`). If the share outside by day lies outside 0.5 to 2 %, re-fit `emerge_per_day` once, with a changelog entry before the second run. Record the outcome in the changelog and the handoff.
- [ ] **Step 4: Check the suite time:** both normal suites together, under 8 minutes.
- [ ] **Step 5: Commit** "The copepod pools' cost, the long check and the handoff".
