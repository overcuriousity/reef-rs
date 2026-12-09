# Stage 3, patch 2c: trochus sexes, spawning, larvae and the forager hatchery — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task (native execution, owner). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Trochus are female or male, grow up, and spawn into the open water. Eggs are fertilised by the other sex's sperm in the tank's water, by a sperm-limitation rule. The larvae drift on their yolk, are skimmed, changed out and caught by corals as drifting cells are, and settle after a few days as young snails. Each young snail carries its mother's brain, mutated. A forager hatchery selects the trochus's starter brains in side worlds.

**Architecture:** A forager gains a sex (`Forager::female`). The open water's gametes and larvae are not single animals. They live in `Animals::water` (`SpawnWater`): one sperm count per species, and a list of cohorts (`Cohort`), one per spawning female. A cohort holds counts of real eggs and larvae, the carbon of one, its age, and the mother's net mutated once. Spawning (`animal/spawn.rs`) runs in the foragers' body step. The cohorts' step (`animal/larvae.rs`) runs every coral step as a pure function returning what to book, and settlement turns larvae into young foragers through the world. Corals catch larvae at the share of drifting cells their budgets take. The forager hatchery (`crates/reef/src/hatch/forager.rs`) runs candidate nets in the coral hatchery's small side world, stepped in full with its dissolved water held, and scores the carbon alive in each candidate's snails and their young.

**Tech Stack:** Rust (reef-core, reef).

**Spec:** `docs/superpowers/specs/2026-12-07-stage3-animal-framework-design.md` sections 6 ("Foragers breed with drifting larvae", "Mating"), 8 (the animal hatchery), 11 item 2; `docs/superpowers/specs/2026-12-07-stage3-cast-design.md` section 3. Handoff `docs/handoff-stage3-patch2.md` ("2c starts from").

## Decisions

- Owner, 2026-12-09: "looks good, implement" to the proposal that larvae are cohorts in the water carrying the mother's brain, and that trade-size snails spawn if a source supports it, else the 6 cm maturity of *Rochia nilotica* holds. Found 2026-12-09: keepers report trade trochus spawning in reef tanks and young surviving (reef2reef "Trochus Snail Breeding Success", reefcentral "Banded Trochus Snail Spawning", read 2026-12-09). So the adult stage keeps `breeds = true`, and its source text records this.
- The better seed training (all layers, a behaviour check) is still the owner's open decision. It is not built here. The hatchery starts from today's `stock.bin`.
- Patch 2's multi-day check is the owner's export of the deployed stage 3 tank (owner, 2026-12-09). No multi-day run is made here, and no hatch is run. Both run on demand.

## Global Constraints

- Release builds and tests only. Both normal suites together under 8 minutes. Unit tests on tiny worlds, a few steps at most. The hatchery's test runs one generation of two candidates for a few steps (`CLAUDE.md`).
- Every mole booked: `World::drift_since` below 1e-12 in unit tests across spawning, fertilisation, egg death, larval burning, skimming, water change, catching and settling.
- Save format **16 → 17**. Freeze format 16 as `save/v16.rs` (world, `Animals`, `Forager` as stored), with upgrade 16 → 17: each forager's sex is drawn from (seed, id) as for a new one, and the water holds no gametes or larvae. The deployed tank (format 14) reaches 17 through the chain.
- No wire protocol change. `GET api/animal/{id}` gains `"sex": "female" | "male"` for foragers, an additive field noted in `wire.rs`'s list without a new number.
- No existing parameter changes value (owner, master spec 13). New species numbers go in a `[spawn]` table, each `{ value, unit, source }`, written before any outcome is seen, under one changelog entry "2026-12-09: trochus spawning and larvae (stage 3, patch 2c)".
- Wording style of the repository: comments and docs as full sentences saying what is. Commits end with the session's attribution lines.

## Author's calls (recorded in the changelog entry)

- Each simulated forager is one sex, standing for `represents` real animals of that sex. The sex is drawn with chance `female_share` (0.5) from (seed, id).
- A female's eggs per real head and spawning are `brood_size / female_share`. The file's `brood_size` (25,000) is 50,000 halved for the sex ratio ([NA89]), so the eggs are the source's 50,000; no value changes. A male spawns the same carbon as sperm (equal gonad investment, assumption). Both pay from the reserve, as many as it pays for.
- A forager spawns when `FOUT_BREED > 0.5`, its stage breeds, its reserve is at least `brood_reserve` of its structure, and `brood_s`, now the time left before it can spawn again, is 0. After spawning, `brood_s = brood_days` (30 days). It counts down.
- A sperm's carbon becomes particles at once: sperm do not feed, and their matter is booked when spawned. What stays in the water is a count of active sperm per species, which decays with mean life `sperm_hours`.
- Fertilisation by a well-mixed collision rule (Vogel et al. 1982, not opened): eggs are fertilised at the rate `beta × S / V` per egg, `S` the active sperm of the species and `V` the pool's volume. `beta = π (d_jelly / 2)² × sperm_speed × fert_efficiency`. Unfertilised eggs die with mean life `egg_hours` and become particles.
- Larvae are lecithotrophic (FAO hatchery manuals, read 2026-12-09): they burn their own carbon at `resp_25`, by `q10`, booked as the body's burning is. They are competent from `larva_days` and settle with hazard `settle_per_day`. Those still adrift at `larva_days_max` die and become particles.
- Larvae leave as drifting cells do: the skimmer foams them out at `equipment.skim_cells`, a water change takes its fraction, and each living colony catches the share `demand.drift_c × share.drift / drifting` of them that its budget takes of drifting cells. The catch becomes prey of the colony's first patch.
- Settlement: every `represents` settled real larvae become one young simulated forager. Its stage is 0, its carbon the settled heads' carbon, its reserve 0. It gets the cohort's net, a sex by draw, the mother's signature with `animal.scent_individual` noise, and a random heading. It is placed on a standable surface (rock top, rock face or sand top, in the rock or the front layer) drawn uniformly over fine cells with up to 64 draws keyed by (seed, step, cohort). If no draw stands, the larvae stay adrift. Settlement stops at `animal.max_foragers`, and those larvae stay adrift.
- A net is mutated once per cohort by adding `animal.mutation_sigma × gauss` to every weight, plasticity number, `eta` and modulating weight. The father's net is not passed on: the sperm in a mixed pool has no single father.
- Foragers now pass through their stages as swarm animals do (`breed::advance_stage`). Before this, a young trochus from the rock stayed young.
- Forager hatchery: side world as the coral hatchery's (`side_world_of`), water held each coral step for dissolved fields only (particles and drifting cells are eaten down). Four snails per candidate, two of each sex, on rock with film. A fixed span of 25 days (design: 20 to 30). Score: carbon of the species' foragers and larvae at the end. Selection as the coral hatchery's, with `ForagerNet` mutation.

## Review Focus

- **A female spawns with no male in the tank:** all her eggs die within hours as particles, nothing settles, matter is conserved. Test in Task 4.
- **The last forager dies while its larvae drift:** the larvae still settle and the glass walkers' cache is rebuilt when they do. Test in Task 4.
- **A tank at `max_foragers`:** no larva settles, none is lost to the cap, and they die adrift at `larva_days_max`. Test in Task 4.
- **An old tank** (format 14, 15, 16) loads: its foragers get a sex, the water is empty. Test in Task 2.
- **A spawning female whose reserve cannot pay a full brood:** she releases what it pays for and her reserve never goes below 0. Test in Task 3.

---

### Task 1: The trochus's spawning numbers

**Files:**
- Modify: `crates/reef-core/src/animal/species.rs` (`SpawnDef`, `ForagerDef::spawn: Option<SpawnDef>`, parsed from `[spawn]` beside `[forager]`, validated)
- Modify: `crates/reef-core/animals/trochus/species.toml` (`[spawn]`; adult stage source text)
- Modify: `docs/params-changelog.md`

**Interfaces:**
- Produces: `pub struct SpawnDef { female_share: f64, c_sperm: f64, sperm_hours: f64, egg_hours: f64, d_jelly_um: f64, sperm_speed: f64, fert_efficiency: f64, larva_days: f64, larva_days_max: f64, settle_per_day: f64 }` with `fn beta_m3_s(&self) -> f64`; `ForagerDef::spawn`.

Values (sources as stated; "assumption" where none was opened):
`female_share` 0.5 (FAO AG150E03 read 2026-12-09, "generally equal", citing Asano 1963; [GL97b] 411 to 394); `c_sperm` 4e-13 mol C (assumption: a gastropod sperm of some 10 pg dry, half carbon); `sperm_hours` 2 (assumption); `egg_hours` 4 (assumption); `d_jelly_um` 230 (AG150E03: eggs 220 to 240 µm with their jelly); `sperm_speed` 1e-4 m/s (assumption: marine invertebrate sperm swim 100 to 200 µm/s); `fert_efficiency` 0.1 (assumption); `larva_days` 3.5 (AG150E03: settles 3 to 4 days after fertilisation; AC902E11: ready on day 4 at 28 to 30 °C); `larva_days_max` 10 (assumption: yolk-fed larvae that find no surface); `settle_per_day` 2 (assumption; AC902E11: the hatchery phase is 3 to 5 days).

- [ ] **Step 1: Failing tests** in `species.rs`: `the_trochus_spawns_by_its_file` (built-in trochus has `spawn` with `female_share == 0.5`, `larva_days == 3.5`, and `beta_m3_s()` within 1e-9 relative of `π·(115e-6)²·1e-4·0.1`); `a_spawn_table_needs_sources` (a `[spawn]` number without `source` is refused); `spawn_only_for_foragers` (a swarm file with `[spawn]` is refused); `larva_days_max_must_exceed_larva_days`.
- [ ] **Step 2: Run** `cargo test -p reef-core --release --lib species` and see them fail.
- [ ] **Step 3: Implement.** Write the changelog entry with every author's call above, before any simulation.
- [ ] **Step 4: Run**: pass.
- [ ] **Step 5: Commit** "The trochus's spawning numbers: sexes, gametes, a collision rule for fertilisation and yolk-fed larvae".

### Task 2: Sexes and the water's gametes and larvae in the tank's records (format 17)

**Files:**
- Modify: `crates/reef-core/src/animal/mod.rs` (`Forager::female`; `SpawnWater`, `Cohort`; `Animals::water`; `elements`, `carbon_by_species`, `check`)
- Create: `crates/reef-core/src/save/v16.rs`; Modify: `crates/reef-core/src/save/mod.rs`
- Modify: `crates/reef-core/src/world.rs` (rock forager and bought forager get a sex)

**Interfaces:**
- Produces: `pub fn draw_female(seed: u64, id: u64, female_share: f64) -> bool` in `animal/spawn.rs` (created here); `pub struct Cohort { species: u16, mother: u64, net: ForagerNet, signature: [f32; SCENT_LEN], eggs: f64, larvae: f64, c_each: f64, age_s: f64, settled: f64 }` (counts of real animals; `settled` the fraction of a forager waiting); `pub struct SpawnWater { sperm: Vec<f64>, cohorts: Vec<Cohort> }`; `Animals::water: SpawnWater`.

- [ ] **Step 1: Failing tests**: `cohorts_count_in_the_elements` (a cohort of 1,000 eggs and 500 larvae of `c_each` adds `1500·c_each` of biomass to `elements` and to `carbon_by_species[1]`); `check_names_a_bad_cohort` (negative larvae, NaN `c_each`, invalid net each named); `sexes_are_drawn_evenly_and_repeatably` (over ids 0..2000 between 900 and 1100 females; same answer twice); `format_16_upgrades_with_sexes_and_an_empty_water` (fixture written by the program before this task; foragers keep places, `female` equals `draw_female(seed, id, 0.5)`, `water` empty); `format_18_is_refused`.
- [ ] **Step 2: Run** and see them fail.
- [ ] **Step 3: Implement**: write the format-16 fixture first, with the build before any struct change; then the structs, v16 freeze, the upgrade, the NOTE line.
- [ ] **Step 4: Run** both normal suites: pass.
- [ ] **Step 5: Commit** "A forager is female or male, and the open water keeps the gametes and larvae (format 17)".

### Task 3: Foragers grow up and spawn

**Files:**
- Modify: `crates/reef-core/src/animal/breed.rs` (`pub fn advance_stage(def: &AnimalDef, a: &mut Animal)` taken out of `breed`)
- Modify: `crates/reef-core/src/animal/spawn.rs` (`spawn`)
- Modify: `crates/reef-core/src/animal/forager.rs` (`ForagerNet::mutated(&self, rng: &mut Rng, sigma: f32) -> ForagerNet`; `to_outputs` passes `FOUT_BREED` to `SOUT_BREED`)
- Modify: `crates/reef-core/src/world.rs` (`forager_body` advances the stage, counts down `brood_s`, calls `spawn`, books)

**Interfaces:**
- Produces: `pub enum Release { Eggs(Cohort), Sperm { species: u16, count: f64, c: f64 } }`; `pub fn spawn(def: &AnimalDef, f: &mut Forager, breed: f32, rng: &mut Rng, sigma: f32, scent_sigma: f32) -> Option<Release>`. It takes the carbon from `f.a.reserve` and sets `f.a.brood_s = brood_days` in seconds. World: eggs push a cohort (`AnimalDay::spawned_eggs += count`). Sperm add the count to `water.sperm[species]` and the carbon to pool particles (C, N, P by biomass ratios).

- [ ] **Step 1: Failing tests** (`spawn.rs`): `a_ready_female_releases_her_eggs` (count = `represents·brood_size/female_share` when the reserve pays; each `c_each = c_egg/represents`; the reserve falls by `count·c_each`; `brood_s` is `brood_days·86400`); `a_male_releases_the_same_carbon_as_sperm` (count = carbon / `c_sperm`); `no_spawn_while_resting_young_thin_or_unwilling` (each case `None`, reserve unchanged); `a_thin_female_releases_what_her_reserve_pays` (reserve for 3.5 eggs ⇒ 3 eggs, reserve ≥ 0); `the_cohort_carries_her_net_mutated` (net differs from hers, valid, and the same rng gives the same net). In `forager.rs`: `breed_reaches_the_swarm_outputs`. In `world.rs`: `a_young_forager_grows_up` (age past `stages[0].days` ⇒ stage 1 after a body step); `spawning_conserves_matter` (`drift_since` < 1e-12 after a female and a male spawn).
- [ ] **Step 2: Run** and see them fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** both normal suites: pass.
- [ ] **Step 5: Commit** "Trochus grow up and spawn: a female's eggs into the water as a cohort carrying her brain, a male's sperm".

### Task 4: Fertilisation, drifting larvae and settlement

**Files:**
- Create: `crates/reef-core/src/animal/larvae.rs`
- Modify: `crates/reef-core/src/world.rs` (`water_turn` each coral step after the foragers; settling; skimmer and water change shares)
- Modify: `crates/reef-core/src/animal/mod.rs` (`AnimalDay::{spawned_eggs, fertilised, settled}`)

**Interfaces:**
- Consumes: `SpawnDef::beta_m3_s`, `Cohort`, `SpawnWater`.
- Produces: `pub struct WaterOut { dead_c: f64, burnt_c: f64, settling: Vec<(usize, u64)> }` (cohort index, simulated foragers to settle) and `pub fn step_water(water: &mut SpawnWater, defs: &[AnimalDef], pool_m3: f64, temp_c: f64, dt_s: f64) -> WaterOut`. It decays sperm, fertilises (`1 − exp(−beta·S/V·dt)`), kills eggs (`1 − exp(−dt/egg_hours)`), ages, burns larval carbon, settles competent larvae (`1 − exp(−settle_per_day·dt)`), kills larvae past `larva_days_max`, and drops empty cohorts. `World::remove_drifting_share(share)` takes `share` of every cohort's eggs and larvae out as exported (skimmer, water change). World books burning with the body's stoichiometry, adds `dead_c` to particles, and places settlers (`place_settler`).

- [ ] **Step 1: Failing tests** (`larvae.rs`): `eggs_need_sperm` (no sperm: none fertilised, after 24 h no eggs left, all their carbon in `dead_c`); `a_male_nearby_fertilises_most` (sperm of one simulated male in 0.45 m³ spawned with the eggs: over 70 % fertilised within 6 h); `larvae_settle_only_when_competent` (no settling before `larva_days`, most settled by `larva_days + 2`); `unsettled_larvae_die_at_the_last_day`; `sperm_fades` (after `5·sperm_hours`, below 1 %); `step_water_conserves_carbon` (carbon before = after + dead + burnt + settling's carbon). In `world.rs`: `settlers_become_young_foragers_with_the_cohorts_net` (stage 0, the cohort's net, `from_stock` `None`, on a standable spot); `larvae_are_skimmed_and_changed_out`; `a_lone_female_leaves_only_particles`; `larvae_settle_after_the_last_snail_died` (glass walkers' cache rebuilt); `no_settling_beyond_max_foragers`; `the_water_turn_conserves_matter` (`drift_since` < 1e-12 over a spawn, fertilisation, a settler, skimming).
- [ ] **Step 2: Run** and see them fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** both normal suites: pass.
- [ ] **Step 5: Commit** "Eggs meet sperm in the open water, larvae drift on their yolk and settle as young trochus".

### Task 5: Corals catch larvae

**Files:**
- Modify: `crates/reef-core/src/world.rs` (`coral_step`: each colony's share of the larvae, as prey of its first patch)

- [ ] **Step 1: Failing tests**: `corals_catch_larvae_as_they_eat_drifting_cells` (a Pocillopora with larvae in the water: larvae fall by the colony's drifting-cell share, `animals.today.caught_c` grows by their carbon, `drift_since` < 1e-12); `xenia_takes_larvae_only_by_its_drift_share` (the rule is the drift share, whatever the species).
- [ ] **Step 2: Run** and see them fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** both normal suites: pass.
- [ ] **Step 5: Commit** "Corals catch drifting larvae as they catch drifting cells".

### Task 6: The inspector names a forager's sex

**Files:**
- Modify: `crates/reef/src/serve/inspect.rs` (`"sex"`), `crates/reef/src/serve/wire.rs` (the additive note)

- [ ] **Step 1: Failing test** `api_animal_says_sex` (a bought trochus answers `"sex"` equal to its flag; a copepod has no `"sex"`).
- [ ] **Step 2–4:** Implement; run `cargo test -p reef --release`: pass.
- [ ] **Step 5: Commit** "The inspector says whether a snail is female or male".

### Task 7: The forager hatchery

**Files:**
- Create: `crates/reef/src/hatch/forager.rs`
- Modify: `crates/reef/src/hatch/mod.rs`, `crates/reef/src/main.rs` (`reef hatch --species trochus` runs it; it now needs `--tank` for the water, as `seed-forager` does)
- Modify: `crates/reef-core/src/world.rs` (`World::hold_dissolved(&HeldWater)`: as `hold_water` for every field but `PomC`, `PomN`, `PomP`)

**Interfaces:**
- Produces: `pub struct ForagerSettings { species: String, population: usize, generations: u32, keep: usize, days: f64, snails: usize, threads: usize, seed: u64 }`; `pub fn first_forager_generation(stock: &[ForagerNet], n: usize, seed: u64, sigma: f32) -> Vec<ForagerNet>` (stock nets, the naive net, then mutants of the stock); `pub fn forager_score(w: &World, species: u16) -> f64` (mol C of the species' foragers and larvae); `pub fn run_forager_hatch(base: &World, water: &HeldWater, s: &ForagerSettings, report: &mut dyn FnMut(u32, f64, f64)) -> Result<Vec<ForagerNet>, String>` (best `keep` nets, best first).

- [ ] **Step 1: Failing tests**: `the_first_generation_holds_the_stock_and_the_naive_net`; `the_score_counts_snails_and_larvae`; `hold_dissolved_leaves_particles_alone` (core); `a_tiny_forager_hatch_runs` (one generation, two candidates, 2 snails, `days` such that it is 12 steps: returns 1 net, valid; same seed gives the same net).
- [ ] **Step 2: Run** and see them fail.
- [ ] **Step 3: Implement.** The CLI writes the result as `stock.bin` (`write_forager_stock`) to `--out` and prints a line per generation.
- [ ] **Step 4: Run** both normal suites and time them (under 8 minutes).
- [ ] **Step 5: Commit** "The forager hatchery: trochus brains selected in side worlds by the carbon alive in the snails and their young".

### Task 8: Speed, handoff, records

**Files:**
- Modify: `docs/gates-stage3.md` ("Patch 2c: speed": ms per step on the default tank, 2 threads, with 0 and 21 snails, with a cohort adrift), `docs/handoff-stage3-patch2.md` (2c done, open points), `docs/superpowers/specs/2026-12-07-stage3-cast-design.md` nothing (no amendment).

- [ ] **Step 1:** Measure the step cost (`reef bench` or the existing speed measure used for 2b).
- [ ] **Step 2:** Write the handoff: what was built, the author's calls, what is open for the owner (the seed training decision, the hatch run, the tank export as the check, the assumed spawning numbers).
- [ ] **Step 3: Commit** "Patch 2c's cost and the handoff".
