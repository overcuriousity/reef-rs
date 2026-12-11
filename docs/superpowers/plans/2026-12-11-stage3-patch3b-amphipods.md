# Stage 3, patch 3b: the amphipod, and pools that reach their neighbours Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A gammarid amphipod (*Elasmopus pectenicrus*, rates borrowed from *Parhyale
hawaiensis*) lives in the surface pools of rock and sand, comes out about 1 % by day and more at
night, swims at night, comes with a new tank's live rock and not with a migrated one. Thin pools,
of any species, release whole animals and mate over the neighbourhood an animal crawls. Snails,
Tisbe and the amphipod climb the front glass (owner, 2026-12-11).

**Architecture:** First the shared pool code (owner's ruling of 2026-12-11 on the open 3a
finding, "fix in 3b, neighbourhood"): a pool with less than one whole head in a stage releases
one gathered from itself and its neighbours, and its breeding counts the mates over the sites a
hidden adult crawls between broods. Then the front glass is opened to swarm animals: the
forager's glass flag moves onto `Animal` and its glass movement is shared, so Tisbe and the
amphipod climb the pane as the snail does. Then the amphipod as 3a added the worm: a species file and
sheet, `Rule::Amphipod` with dials, a density beside the others in `seed_swarms`, format 25 with
format 24 frozen, a sprite for the page.

**Tech Stack:** Rust workspace (`reef-core`, `reef`), postcard saves frozen per format in
`crates/reef-core/src/save/vN.rs`, the page in `crates/reef/client/js/`, release builds only.

**Spec:** `docs/superpowers/specs/2026-12-11-stage3-patch3-detritus-loop-design.md` (3b is every
amphipod part), with `docs/handoff-stage3-patch3.md` (owner's decisions, 3a's open findings, the
amphipod notes) and `docs/tasks/2026-12-11-amphipod-sources.md` (each number with its access).
Pattern: plan 3a (`2026-12-11-stage3-patch3a-worms.md`) and its commits 5c835a6..9ec5caf.

## Global Constraints

- Build and test in release only: `cargo test -p reef-core --release`, `cargo test -p reef --release`.
- Both normal suites together under 8 minutes (about 5 today); unit tests on tiny worlds, a few
  steps; no test runs a tank day. The page's node test `rockform`
  "forming_the_longest_tank_takes_under_half_a_second" fails on this machine at base too: named
  in reports, not chased.
- Every species number is `{ value, unit, source }`; a source not opened is an "assumption"; a
  *Parhyale* number says "borrowed from *Parhyale hawaiensis*" at the number. Every new number
  gets its `docs/params-changelog.md` entry before any run uses it.
- The books close (C, N, P, O, Si, Ca) through every new path; a run is the same at any thread
  count.
- The trochus behaves as before (its glass flag only moves from `Forager` to `Animal`). Tisbe
  and the worm change only by the pool neighbourhood (Task 1, the owner's ruling) and Tisbe also
  by the front glass (Task 2, owner): their sites, pairs and rules do not change.
- Save format 24 → 25 (`Animal` gains `on_glass`, `Forager` loses it, Task 2; the parameters gain
  `amphipods_per_l_rock`, Task 5); format 24's `Animal`, `Forager`, `Animals` and parameters
  frozen in `save/v24.rs` as 3a froze 23's and format 21 froze the sex's move. A format-24 (and older) tank upgrades with **no amphipods**
  (owner). `PROTOCOL` stays as it is unless a message's shape changes (none is planned to).
- Every deviation from this plan during execution is written as a decision in the **Decisions**
  section at the end of this file (the ledger), with its reason, in the commit that makes it.
- Commit messages end with the session's attribution lines; no model names in commits or code.

## Review Focus

- **A pool of a fraction of a head whose neighbourhood holds less than one head in all** (a
  migrated tank's worms): nothing comes out, nothing is lost, the pools are unchanged (Task 1 test
  `a_gather_finds_nothing_when_the_reach_holds_less_than_one`).
- **A gathered head must be exactly one head and conserve carbon and reserve** across every pool
  it came from, with harm averaged by heads (Task 1 test
  `a_thin_pool_releases_a_whole_head_from_its_neighbours`).
- **A swarm animal on the front glass whose tile closes** (sand piled, a coral grown behind the
  pane): it leaves the pane for the nearest open water above it, never into rock, as the snail
  does (Task 2 test `a_copepod_leaves_a_closed_glass_tile_for_open_water`). Isolated pools are
  pinned by Task 1's `mates_of_an_isolated_pool_are_finite`.
- **Seeding asking more than half the dead material** once amphipods join copepods and worms:
  every species cut by the same share, books closed (Task 5 test
  `seeding_with_amphipods_cuts_all_species_alike_when_short`).
- **A format-24 tank** loads with no amphipod in pools or outside, the program's density in its
  parameters, every other byte as before (Task 5 test `format_24_upgrades_without_amphipods`).

---

### Task 1: Pools release and mate over their neighbourhood (owner's ruling, 2026-12-11)

**Files:**
- Modify: `crates/reef-core/src/animal/pool.rs` (`pool_body`, `release`; new `gather_head`,
  `animal_from_head`, `mate_reach_sites`)
- Modify: `crates/reef-core/src/world.rs` (`pools_turn_with_o2`: per-species adjacency built
  before step 1, mates per pool, step 4 release)
- Modify: `docs/params-changelog.md` (entry "2026-12-11: pools release and mate over their
  neighbourhood", before any run)
- Test: `pool.rs` and `world.rs` tests

**Interfaces:**
- `pub fn mate_reach_sites(diffuse_per_day: f64, mean_neighbours: f64, brood_days: f64) -> f64`:
  with `n = mean_neighbours × diffuse_per_day × brood_days` (the crawling steps of a hidden adult
  between broods), returns `1 + π n / ln(e + n)` (distinct sites a 2-D lattice walk visits,
  Dvoretzky–Erdős asymptotic, smoothed to 1 at n = 0; author's call). Tisbe: n = 4 × 300 × 1.65 =
  1,980 → about 820 sites; the worm: 4 × 300 × 5.9 = 7,080 → about 2,510.
- `pool_body(def, p, ate, env, o2_share, dt_s, mates: f64)`: the mating factor becomes
  `mates / (mates + 1)` (was `p.adult.n / (p.adult.n + 1)`). Every caller passes `mates`; tests
  that do not care pass `p.adult.n` (the old behaviour).
- In `pools_turn_with_o2`, before step 1: the index `(slot, species) → pool` (moved up from step
  2) and for each species with a pool its adjacency `adj: Vec<Vec<u32>>` over pool indices, from
  the same pairs step 2 uses (`pool_pairs`, plus `burrow_pairs` for a burrower); step 2 reuses
  them. `mean_neighbours` of a species = 2 × its pairs / its pools (1 if none).
  `mates` of a pool = (its adult heads + its neighbours' adult heads) / (1 + its neighbours) ×
  `min(mate_reach_sites(..), the species' pool count)`.
- `pub fn gather_head(pools: &mut [Pool], adj: &[Vec<u32>], from: usize, stage: usize, most_sites: usize) -> Option<Heads>`:
  visits `from`, then breadth-first by rings (each ring in ascending pool index), summing the
  stage's heads, until the sum reaches 1 or `most_sites` pools are visited. Below 1: `None`, the
  pools untouched. Otherwise takes the share `1 / sum` of that stage from every visited pool
  (`Heads::take`) and returns their sum: n = 1, carbon and reserve conserved, harm the mean by
  heads (`Heads::add`).
- `pub fn animal_from_head(h: &Heads, stage: usize, p_species: u16, dials: &Dials, def: &AnimalDef, rng: &mut Rng, sigma: f32, scent_sigma: f32, id: u64, at: (f32, f32), layer: Layer3, on_face: bool, mated_chance: f64) -> Animal`:
  the animal `release` builds today (age, sex, signature, dials mutated, heading) from one head;
  an adult female is mated with probability `mated_chance`, with `def.body.broods_per_mating`
  broods (Task 3 adds the field; in this task use `SPERMATOPHORE_BROODS` and Task 3 switches it).
  `release` keeps its signature and behaviour for `bring_out` (whole head of its own or `None`),
  built on `animal_from_head` with `mated_chance` 1 when its adults hold ≥ 1 head, else 0.
- Step 4: the due heads stay `heads × (1 − exp(−rate × dt))` of the pool's own heads, made whole
  by chance (expected release kept). Each released head: stage drawn by the pool's own young and
  adult heads; from the pool if that stage holds ≥ 1, else `gather_head` with `most_sites` =
  `min(mate_reach_sites(..), pool count)` rounded up; `None` ends that pool's release this step.
  `mated_chance` = the pool's `mates / (mates + 1)`.

- [ ] **Step 1: Write the failing tests** in `pool.rs`:
  - `mate_reach_sites_grows_with_crawling`: `mate_reach_sites(0.0, 4.0, 1.65) == 1.0`;
    `(mate_reach_sites(300.0, 4.0, 1.65) - 820.3).abs() < 1.0`; strictly increasing in each
    argument.
  - `a_thin_pool_releases_a_whole_head_from_its_neighbours`: five pools in a chain 0–1–2–3–4,
    each 0.3 adult heads with c = 0.3 × 1e-7, reserve 0.3 × 1e-8, harm 0.1 × index; `gather_head`
    from 0 with `most_sites` 5 → `Some(h)`, `(h.n - 1.0).abs() < 1e-12`, the pools' carbon +
    `h.c` equal to before to 1e-15 relative, pool 4 untouched, `h.harm` the heads-weighted mean of
    pools 0–3.
  - `a_gather_finds_nothing_when_the_reach_holds_less_than_one`: the same chain, `most_sites` 3
    → `None`, pools equal to before.
  - `mating_counts_the_neighbourhood`: one well-fed pool of 10 adults stepped once by `pool_body`
    with `mates` 0.15 and with `mates` 100: born ratio equal to (0.15/1.15)/(100/101) to 1e-9.
  - `mates_of_an_isolated_pool_are_finite` (in `world.rs` tests): a `small_world` with one Tisbe
    pool and no pairs: mates = its adult heads × min(reach, 1), finite.
- [ ] **Step 2: Write the failing world test** `thin_pools_come_out_and_breed` (`world.rs`): on
  `testutil::small_world` with every capitella pool set to 0.2 adult heads (adult carbon, a full
  reserve) and a test copy of the defs with capitella's `emerge_per_day` 1e4, one `pools_turn`
  brings at least one capitella single out, total capitella heads (pools + singles) differ from
  before only by the step's born − died, and `Ledger` drift ≤ 1e-12 relative.
- [ ] **Step 3: Run** `cargo test -p reef-core --release pool` — the new tests fail (functions
  missing, no worm comes out).
- [ ] **Step 4: Implement**, and write the changelog entry (the reach formula, the mates
  estimate, the gather) before running anything on it.
- [ ] **Step 5: Run** both suites. Re-pin `the_step_is_unchanged_by_the_review_fixes` and
  `the_daytime_step_is_unchanged` (and any test pinning Tisbe or worm births or releases) with a
  comment: "pools mate and release over their neighbourhood (owner, 2026-12-11)". No other
  expected value changes; if one does, find why before re-pinning.
- [ ] **Step 6: Commit** "Pools release whole animals and mate over the neighbourhood they crawl".

### Task 2: Tisbe and the amphipod climb the front glass (owner, 2026-12-11)

**Files:**
- Modify: `crates/reef-core/src/animal/mod.rs` (`Animal::on_glass: bool`, documented as the
  forager's was: only ever with `layer` the front layer; `Forager::on_glass` removed, every use
  becomes `f.a.on_glass`)
- Modify: `crates/reef-core/src/animal/crawl.rs` (steps 1 and 2 of `move_forager` become
  `pub fn glass_step(w: &World, a: &mut Animal, out: &[f32; S_OUT], dt_s: f64) -> Option<Moved>`,
  `None` when the animal is neither on the pane nor stepping onto it; `move_forager` calls it)
- Modify: `crates/reef-core/src/animal/species.rs` (`AnimalDef::walks_glass()`: the forager's
  `walks_glass`, or for a swarm species the new top-level file key `walks_glass = true`,
  default false; `tisbe` gets it in its file, the amphipod in Task 3, the worm not)
- Modify: `crates/reef-core/src/world.rs` (the swarm's move: `glass_step` first for a species
  that walks the glass, then `move_animal`; where swarm intake finds its slot)
- Modify: `crates/reef-core/src/animal/senses.rs` (`spot_of_animal`: on the glass, `Surface` with
  its glass slot; `sense_rule` for Tisbe's senses on the glass: the front layer's light at its
  cell, the glass film as food here and around (`film_food` of `glass_slot`), touching a solid;
  `depth_place`: for a swarm animal of a glass-walking species in the front layer, the pane is
  the place frontwards where `glass_slot` is `Some`, and from the pane the front layer's water
  or surface is the place backwards)
- Create: `crates/reef-core/src/save/v24.rs` (format 24 frozen: `Animal` without `on_glass`,
  `Forager` with it, `Animals`, `World`; upgrade moves each forager's flag onto its animal, swarm
  animals `false`; `NOTE`); Modify: `save/mod.rs` (`VERSION = 25`, the table), `save/v23.rs` (its
  upgrade ends in format 24's `World`)
- Modify: `crates/reef/src/serve/animals.rs`, `inspect.rs`, `maintenance.rs` (`a.on_glass` for
  every animal: the wire's layer value 3 and `"layer": "glass"` already exist, so the protocol's
  shape does not change and `PROTOCOL` stays)
- Modify: `crates/reef-core/animals/tisbe/species.toml`, `docs/params-changelog.md` (entry
  "2026-12-11: swarm animals climb the front glass", before any run; source: owner's decision of
  2026-12-11, keeper reports of copepods and amphipods on aquarium glass at night as context,
  marked assumption)
- Test: `crawl.rs`, `senses.rs`, `world.rs`, `save/mod.rs`, `reef` serve tests

**Interfaces:**
- On the pane a swarm animal grazes the glass tile's film as a snail does, cannot hide (no pool
  there: it stays outside until it leaves the pane), is not carried by the current, and a jump or
  letting go puts it into the front layer's water. Tisbe's rule is unchanged: it crosses onto the
  pane and back by its food comparison (`TISBE_CROSS_GAIN`) and lets go at night to rise.
- The snail's behaviour is byte-for-byte the same: its existing glass tests pass unchanged but
  for `f.on_glass` → `f.a.on_glass`.

- [ ] **Step 1: Write the failing tests:**
  - `a_copepod_crosses_onto_the_glass_and_back` (`crawl.rs` or `world.rs`): a Tisbe in the front
    layer on a surface with a glass slot before it, outputs holding and cross 1.0 → `on_glass`,
    `on_surface`; cross 0.0 → off the pane, in the front layer.
  - `a_copepod_crawls_on_the_glass_without_the_current` (a strong current set at its cell: after
    one step it moved only by its crawl, at most `speed_crawl × dt_s`).
  - `a_copepod_leaves_a_closed_glass_tile_for_open_water`.
  - `a_worm_does_not_climb_the_glass` (capitella with the same outputs stays off the pane).
  - `a_copepod_on_the_glass_tastes_the_glass_film` (`senses.rs`: food here equals the glass
    tile's film taste; frontwards nothing, backwards the front layer).
  - `a_copepod_on_the_glass_grazes_its_tile` (`world.rs`: one coral step lowers the glass slot's
    film by what the copepod ate; books closed).
  - `a_copepod_on_the_glass_does_not_hide` (by day on the pane for many hide hazards: still a
    single animal).
  - `format_24_upgrades_with_the_glass_flag_on_the_animal` (`save/mod.rs`: a snail on the glass
    in a format-24 file loads with `a.on_glass`; every other byte as before; `v24::NOTE` last).
  - `the_wire_sends_a_copepod_on_the_glass_as_glass` (`serve/animals.rs`: layer byte 3).
- [ ] **Step 2: Run** them — fail.
- [ ] **Step 3: Implement**, with the changelog entry first.
- [ ] **Step 4: Run** both suites — pass; the snail's tests unchanged in what they assert. The
  step pins move only if a copepod in the small world stands where it can reach the pane; if
  they move, re-pin with the reason.
- [ ] **Step 5: Commit** "Copepods climb the front glass, as the snails do (format 25)".

### Task 3: The amphipod's species file and sheet; broods per mating

**Files:**
- Create: `crates/reef-core/animals/elasmopus/species.toml`, `crates/reef-core/animals/elasmopus/sheet.toml`
- Modify: `crates/reef-core/src/animal/species.rs` (`AnimalBody::broods_per_mating: u8`, file
  key optional, default `SPERMATOPHORE_BROODS`; `built_in_animals`: four files, order tisbe,
  trochus, capitella, elasmopus)
- Modify: `crates/reef-core/src/animal/breed.rs` (`mate_swarm` grants `def.body.broods_per_mating`),
  `pool.rs` (`animal_from_head` uses it)
- Modify: `crates/reef-core/src/animal/rule.rs` (`Rule::Amphipod` variant with its `dial_names`
  only; `decide` returns Tisbe's outputs until Task 4; no placeholder comment is left behind)
- Modify: `docs/params-changelog.md` ("2026-12-11: amphipod parameters frozen", before any run)
- Test: `species.rs`, `breed.rs` tests

**Interfaces:**
- Species `elasmopus`, `latin = "Elasmopus pectenicrus"`, `plan = "Swarm"`, `rule = "Amphipod"`,
  `represents = 1`, `deposit = false`, `walks_glass = true` (Task 2), `[pool] reach = "Surface"`. Dials in this order:
  `night_light`, `food_half`, `turn_most`, `light_shun`, `swim_share`, `swim_height`,
  `breed_reserve` (constants `AMP_*` 0–6 in `rule.rs`).
- The file's head names the species choice (VA2021: size, mass, brood, sex ratio, no precopula;
  rates from *Parhyale*, why: tropical, same size and habitat, co-occurs) and the dry-mass
  contradiction of VA2021. Numbers (each derivation in the file and the changelog; `B` marks
  "borrowed from *Parhyale hawaiensis*"):

  | key | value | source |
  |---|---|---|
  | `c_adult` | 6.6e-5 mol C | 8.4 mg wet × (1 − 0.667) × 0.282 C / 12.011 (VA2021 FT, GG2009 ABS): the low end, the one consistent with VA2021's water content |
  | `c_egg` | 1.2e-7 mol C | B: hatchling 0.02 mg wet (LA2025a) × 0.261 dry (VA2021) × 0.282 |
  | `reserve_max`, `brood_reserve` | 0.3, 0.1 | assumption (a brood costs 6.5 × c_egg = 0.012 of c_adult) |
  | `resp_25` | 0.014 mol O2 per mol C per day | B: 0.12 mg O2 g⁻¹ h⁻¹ at 26 °C (HP2026 FT, wet basis assumed) on 14.4 mg wet, 8.9e-5 mol C; to 25 °C by q10 |
  | `q10` | 2.0 | assumption |
  | `graze_rate` | 4.4e-10 mol C per head per s | 0.21 d⁻¹ of body mass at 13 °C (Agatz & Brown 2014, *Gammarus*, temperate fallback) × q10 to 25 °C × c_adult; growth from c_egg to c_adult in 48 d asks about 0.25 d⁻¹ at `assim`, below it |
  | `assim` | 0.55 | assumption, middle of 40–70 % |
  | `clearance` | 1.2e-11 m³ per head per s | assumption, as Tisbe (a surface grazer) |
  | `speed_crawl`, `speed_swim`, `jump_mm` | 2e-3 m/s, 2e-2 m/s, 20 mm | assumptions (not found); about 0.25, 2.5 and 2.5 body lengths |
  | `brood_size` | 6.5 | VA2021 FT (*E. pectenicrus*) |
  | `brood_days` | 15 | B: a brood about every 2 weeks at 26 °C (KAO2016, LA2025a FT), to 25 °C by q10; the embryos' 10 d lie inside it |
  | `broods_per_mating` | 1 | assumption, recalled: a female amphipod's brood is fertilised at her moult, one mating per brood |
  | `female_share` | 0.57 | VA2021 FT: 1.34 F:M adults, taken at birth (assumption) |
  | stages | young 48 d, adult 102 d | B: first precopula 50.9 d at 24 °C to 25 °C by q10; lifespan 150 d an assumption (not found; field generation 3.2–5.4 months, LA2025a) |
  | `temp_min`, `temp_max` | 18, 31 °C | B: grows and breeds at 20–29 °C, collapse at 29 °C over weeks (LA2025a); margins assumption |
  | `o2_min`, `anoxia_hours` | 0.077 mol/m³, 2 h | crustacean hypoxia LC50 2.45 mg/L (VSD2008 FT); 2 h an assumption |
  | `tan_tol`, `no2_tol`, `stress_floor` | 1.0, 2.0, 0.05 | assumptions as Tisbe (no reef amphipod value; temperate NH3 LC50s in the file as context) |
  | `starve_days` | 10 | assumption |
  | `feed_share` | 0.05 | author's call |
  | `sink_speed` | 0.01 m/s | assumption |
  | `[pool]` `hide_per_day`, `emerge_per_day` | 1.2, 0.0101 | as Tisbe's (same surface sites, same derivation hide × 0.83 / 99 for 1 % outside by day; owner) |
  | `night_emerge` | 5 | author's call: amphipods are among the strongest nocturnal emergers (Alldredge & King 1977, snippet) and keepers see them after lights out; no share found |
  | `diffuse_per_day` | 600 | Tisbe's derivation with this `speed_crawl` gives 4,800, which the 60 s pool step cannot resolve (each pool would empty into its neighbours every step); 600 keeps the step's share at 0.81; author's call |

  Diet (weights author's calls): `Particles` 1.0 (detritus dominant in gammarid guts, SNIP),
  `AerobicHet` 0.6, `Photo` 0.8 (*E. pectenicrus* possibly herbivorous, VA2021), `Graze` 0.5,
  `KeeperFood` 0.8 (*Parhyale* grows on prepared feeds), `DriftingCells` 0.2.
  Dial starts: `night_light` 0.05, `food_half` 9.2e-3, `turn_most` π/2 (as Tisbe), `light_shun`
  0.18 (as the worm), `swim_share` 0.5 (assumption), `swim_height` 0.3 m (Alldredge & King 1985:
  larger demersal forms swim higher than copepods' 0.15 m), `breed_reserve` 0.1; ranges as
  Tisbe's analogous dials, `swim_share` 0.05–0.95, `swim_height` 0.05–1.0, `breed_reserve`
  0.012–0.3.
- Sheet: summary, origin and care lines as capitella's, each naming its source and date.

- [ ] **Step 1: Write the failing tests:** `elasmopus_loads_and_validates` (name, latin, plan,
  rule `Amphipod`, reach `Surface`, seven dials by name in order, `broods_per_mating` 1, every
  rate positive, diet holds `Particles`); `built_in_animals_are_tisbe_trochus_capitella_elasmopus`;
  `a_mating_gives_the_species_broods` (`mate_swarm` on a def with `broods_per_mating` 1 → the
  female's `mated_broods` 1; Tisbe's still `SPERMATOPHORE_BROODS`);
  `an_amphipod_pool_and_a_single_have_equal_rates` (as the existing Tisbe test of pool against
  single: one coral step of a pool of one adult and of the same adult alone, equal respiration
  and intake per head to 1e-12 relative).
- [ ] **Step 2: Run** `cargo test -p reef-core --release elasmopus broods` — fail.
- [ ] **Step 3: Write the changelog entry, the files and the field.**
- [ ] **Step 4: Run** both suites — pass. Tests that list the built-in species or index the
  feeding groups (`maintenance.rs` groups) gain the fourth name, nothing else.
- [ ] **Step 5: Commit** "The amphipod, Elasmopus pectenicrus: species file and sheet".

### Task 4: The amphipod's rule

**Files:**
- Modify: `crates/reef-core/src/animal/brain.rs` (`S_IN` 44 → 45, `SIN_CHANCE` = 44: a draw of
  its own for the step, 0 to 1, the same on any thread count)
- Modify: `crates/reef-core/src/animal/senses.rs` (`sense_rule` serves `Rule::Amphipod` as Tisbe;
  fills `SIN_CHANCE` from `hash64` with its own salt for every swarm rule)
- Modify: `crates/reef-core/src/animal/rule.rs` (`fn amphipod`)
- Test: `rule.rs`, `senses.rs` tests

**Interfaces:**
- `fn amphipod(x, d, body) -> [f32; S_OUT]`, writing Tisbe's outputs. Branches, in this order,
  each with its source or "author's call" in the doc comment:
  1. Breed output as Tisbe's with `AMP_BREED_RESERVE`.
  2. Touching a coral: jump away (as Tisbe; gammarids escape by a tail flick, an assumption).
  3. Sensing a predator: jump away and cross away in depth (as Tisbe; the shared sense).
  4. Night (`SIN_LIGHT < night_light`): with `p_back = 1/60` per step (a swimming bout of about
     10 min, assumption) and `p_off = p_back × swim_share / (1 − swim_share)`, so that a share
     `swim_share` of a night out is spent swimming:
     - on a surface: if `SIN_CHANCE < p_off` it lets go and swims up at full speed; else it
       searches the surface as by day (step 6 without the light shunning);
     - in the water: if `SIN_CHANCE < p_back` it swims down holding (as Tisbe adrift by day);
       below `swim_height` it swims up at full speed; at or above it swims level along its
       heading turned by `turn_most × SIN_TURN`, at full speed (dispersal swimming, Alldredge &
       King 1985).
  5. Day, off every surface: swims down to settle, holding (as Tisbe).
  6. Day, on the front glass (`SIN_ON_GLASS`) above `light_shun`: it steps back off the pane
     (cross 0.0, holding), to hide (author's call: the pane has no shelter).
  7. Day, on a surface: above `light_shun` it crawls down away from the lamp at full speed (as
     the worm; amphipods hide by day, keeper reports); otherwise Tisbe's search by staying and its
     depth crossing with `TISBE_CROSS_GAIN` (which also takes it onto the pane where the glass
     film is clearly richer).
- `sense_rule` fills `SIN_ON_GLASS` for swarm rules too (Task 2's senses). On the glass and on
  flat rock it is drawn on its side (Task 6): gammarids lie and move on their side on flat
  surfaces (keeper observation, assumption).

- [ ] **Step 1: Write the failing tests:** `amphipod_hides_from_light_by_day`;
  `amphipod_searches_by_staying_in_dim_light` (speed 0.5 at `food_half`, as Tisbe's test);
  `amphipod_sets_off_at_night_by_its_swim_share` (on a surface at night: `SIN_CHANCE` just below
  `p_off` → lets go, up; just above → holds); `amphipod_swims_level_at_its_height`;
  `amphipod_returns_by_its_bout` (`SIN_CHANCE` below 1/60 in the water at night → down, holding);
  `amphipod_leaves_the_glass_by_day` (on the glass, light above `light_shun` → cross 0.0; at
  night on the glass it grazes or sets off as on a surface);
  `amphipod_jumps_from_coral_and_predator`; `each_amphipod_dial_moves_its_behaviour` (as Tisbe's
  dial test); `the_chance_sense_is_its_own_per_animal_and_step` (`senses.rs`: two animals differ,
  the same animal in the next step differs, within 0..1).
- [ ] **Step 2: Run** `cargo test -p reef-core --release amphipod chance_sense` — fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** both suites — pass (the step pins move only if `SIN_CHANCE` touched a draw
  another rule uses: it must not; it has its own salt).
- [ ] **Step 5: Commit** "The amphipod's rule: hides by day, swims in bouts at night".

### Task 5: Live rock brings amphipods; format 25

**Files:**
- Modify: `crates/reef-core/src/params.rs` (`AnimalParams::amphipods_per_l_rock`, validation, the
  NaN test table), `crates/reef-core/params/default.toml` (beside `worms_per_l_rock`, annotated
  as it is)
- Modify: `crates/reef-core/src/world.rs` (`swarm_density`: `"elasmopus" => amphipods_per_l_rock`)
- Modify: `crates/reef-core/src/save/v24.rs` (from Task 2: add format 24's `AnimalParams`
  without `amphipods_per_l_rock` and its `Params`; the upgrade sets the program's density and
  seeds nothing; `NOTE` says both changes)
- Modify: `docs/params-changelog.md`
- Test: `world.rs`, `save/mod.rs` tests

**Interfaces:**
- `amphipods_per_l_rock` = 36 real amphipods per litre of rock: author's call, 5 % of Kramer et
  al. 2014's 0.73 per ml of rubble (MEPS 511:105, FT; 149 per 100 cm² in 204 ml). Reason: shipped
  live rock has lost much of its fauna (the copepods were seeded near 1 % of field counts, the
  worms at the low end); and in the default tank (34.7 L of rock, 0.437 mol C of dead material,
  copepods and worms taking 0.056) 10 % would ask 0.18 mol C and push the three species past half
  the dead material, cutting all of them, while 5 % (about 1,250 amphipods, 0.09 mol C) does not.
  In the changelog before any run.
- `seed_swarms` needs no other change: amphipods go to the rock layer's rock surface slots (else
  sand) as Tisbe, paid with the others. `seed_worms_share` seeds no amphipod.

- [ ] **Step 1: Write the failing tests:** `seeding_puts_amphipods_on_rock_surfaces` (a seeded
  `small_world`: elasmopus heads in pools = 36 × rock litres × the cut, every elasmopus pool at a
  surface site, none at a burrow site; books closed); `seeding_with_amphipods_cuts_all_species_alike_when_short`
  (dead material set to a tenth: every species' seeded share equal to the same factor, half the
  dead material paid, books closed); `format_24_upgrades_without_amphipods` (a world written as
  format 24 loads with `v24::NOTE` last, no elasmopus heads in pools or singles,
  `amphipods_per_l_rock` the program's, every other byte as before);
  `format_23_upgrades_with_worms_and_without_amphipods` (the 3a test still holds through two
  upgrades). `v24.rs` exists since Task 2: this task adds format 24's `AnimalParams` and `Params`
  to it and extends its upgrade and `NOTE`.
- [ ] **Step 2: Run** them — fail.
- [ ] **Step 3: Implement;** re-pin the two step pins with the reason (the parameter's bytes and
  the amphipods the small world now seeds).
- [ ] **Step 4: Run** both suites — pass; note the time.
- [ ] **Step 5: Commit** "Live rock brings amphipods; format 25".

### Task 6: The keeper sees the amphipods

**Files:**
- Create: `crates/reef/client/js/elasmopus.js` (`ELASMOPUS_REFLECTANCE`, `elasmopusSprite(heading)`),
  `crates/reef/client-tests/elasmopus.test.mjs`
- Modify: `crates/reef/client/js/coralscene.js` (both `spriteOf` choices, as capitella's); copepods and amphipods
  with layer 3 (on the glass) drawn in front of the front layer as the snail on the glass is
- Test: `crates/reef/src/serve/inspect.rs` (`the_animals_layer_counts_hidden_amphipods`)

**Interfaces:** the look: an amphipod about 8 mm (3 art pixels a mm as the worm's scale, so
about 24 art pixels long, 6 high), seen from the side: a curved, laterally flattened body of
segments, translucent pale tan with darker gut and red-brown eye spot, antennae forward, drawn
along its heading and mirrored left–right (not upside down); judged against photographs of
*Elasmopus* and *Parhyale*.

- [ ] **Step 1: Write the failing tests:** `the_animals_layer_counts_hidden_amphipods` (seed 7:
  the layer's elasmopus heads summed = heads in pools + singles, rounded);
  `elasmopus.test.mjs` (the sprite has its pixels inside its box, a mirrored sprite for a heading
  to the left, every palette index in `ELASMOPUS_REFLECTANCE`). A browser screenshot also shows a copepod and an
  amphipod on the front glass.
- [ ] **Step 2: Implement;** take a browser screenshot at deviceScaleFactor 2 of a tank with
  amphipods out (`pool::bring_out` on a copy) for the owner.
- [ ] **Step 3: Run** `cargo test -p reef --release` and the node tests — pass but `rockform`'s
  timing test.
- [ ] **Step 4: Commit** "The amphipods in the animals layer and on the page"; send the
  screenshot (acceptance does not hold up Task 7).

### Task 7: Speed, the multi-day check, records

**Files:** `crates/reef-core/tests/detritus_probe.rs` (new, `#[ignore]`), `docs/gates-stage3.md`,
`docs/params-changelog.md`, `docs/roadmap.md` (section 9: patch 3 done), `docs/handoff-stage3-patch3.md`.

- [ ] **Step 1: Speed.** `reef new --seed 7 --start-unix 0`, `reef bench --steps 780 --threads 2`,
  each file twice, before (master 0ed2aaa: **15.91 and 15.98 ms a step**, measured 2026-12-11 on
  this session's machine) and after; record ms a step and the ratio.
- [ ] **Step 2: Both normal suites together**, timed; under 8 minutes.
- [ ] **Step 3: The patch's one multi-day side-world check** (on demand, once, design section 10).
  The probe (pattern `pool_probe.rs`): `WORLD`, `DAYS` 30, `FEED` (grams a day, 0 for unfed),
  `LAMP` 1000; prints each tank day at noon and midnight: heads of each swarm species and the
  share outside; grazer-strain carbon and all film carbon in rock insides, rock surfaces and deep
  sand (sand slots below the top); pore particles in rock and sand; the open water's phosphate;
  books drift; asserts only that the books close. Four runs, one thread each, side by side: the
  default tank of this program fed 0.18 g a day and unfed (also printing the swarm animals on
  the front glass by day and by night, since nothing hides there), and the same of the base program
  before 3a (cbfd135: stand-in, no worms, no amphipods; the probe copied into a worktree of it;
  if it does not build there, that arm runs `reef run --log` and the report names the missing
  numbers). If films are eaten bare or grazer strains bloom where the stand-in was, the numbers go
  to the owner before any value changes.
- [ ] **Step 4: Records:** gates (speed, suite time, the check's table), roadmap, the handoff
  (3b's state, the pool ruling, open findings for the owner). Commit "Patch 3b: records, speed and
  the detritus check"; push the branch.

---

## Decisions (the ledger)

Every deviation from this plan during execution, with its reason and the commit that makes it.

- 2026-12-11, before execution (owner): the 3a open finding is fixed in 3b by a neighbourhood
  release and mating in the shared pool code (Task 1).
- 2026-12-11, before execution (owner): snails, Tisbe and amphipods climb the front glass (Task
  2). The snails already did; the flag moves onto `Animal` and the movement is shared.
- 2026-12-11, before execution (owner): mating counts the heads over the sites a hidden adult
  crawls between broods (Task 1 as written), not only the pool and its direct neighbours.
- 2026-12-11, before execution (owner): the share outside stays about 1 % by day for Tisbe and
  the amphipod, with `night_emerge` 3 and 5. No measured share exists; rough field bounds
  (Alldredge & King 1977, snippet, against Kramer et al. 2014) put night swimmers at under
  0.4 % of rubble copepods and at most about 6 % of amphipods, but traps count only swimmers and
  reef hiding is driven by fish, which the tank lacks until patch 5. Tisbe's night swimming
  (about 3 % against the 0.4 % bound) is reported by the multi-day check as a finding, not
  changed in 3b. **Subject to change as soon as predators come (patch 5): hiding is then to
  follow predation, not a fixed share.**
- Task 1 (ruling): `pool_body` takes `extra_mates`, the mates beyond the pool's own adults at
  breeding time (`pool::extra_mates`: the neighbours' mean adults × (reach − 1)), not the total
  `mates`. Existing callers pass 0 and keep the old behaviour exactly; an isolated pool meets
  only its own. The isolated-pool test is in `pool.rs` (`extra_mates` is a pure function).
- Task 1 (ruling): `release` keeps its exact arithmetic and random draws (no mating draw when
  the chance is 0 or 1), so a dense pool's release is unchanged; the step pins did not move.
- Task 1 (finding): the page's node test `sheets` "the_sheet_says_met_and_not_met" fails on
  master's own files too (expects "particles and drifting microbes", gets "particles, drifting
  microbes"); not touched by this branch, reported beside `rockform`'s timing test.
- Task 2 (ruling): the face test `in_front_of_the_face_it_tastes_the_face_behind` asserted
  nothing before the front layer for a copepod; with the owner's glass decision the pane is the
  place frontwards where its tile is open, and the test says so.
- Task 2 (ruling): on a closed glass tile `spot_of_animal` answers `Solid` (the next move takes
  the animal off); a brood laid on the pane is on the pane (`on_glass` inherited, as `on_face`).
- Task 2 (ruling): the inspector names a copepod on the pane "glass" (`inspect.rs`, its own
  test), as the wire already does.
- Task 2 (finding): the page's node test `shop` "animalSurfaceNearby_detects_glass_and_nearby_solid_cells"
  fails on master's own files too (checked in a worktree of 0ed2aaa); not this branch's.
- Task 3 (ruling): `graze_rate` 3.7e-10, not the table's 4.4e-10: the table's own derivation
  (0.21 per day × 2^1.2 × c_adult) gives 3.7e-10. The body keys the table leaves out take
  Tisbe's or the worm's pattern (lifespan 150 d, harm and heal as Tisbe, no shell, jump 20 mm).
- Task 4 (ruling): the amphipod has six dials, not seven. `behaviour::Dials` is a saved array of
  `N_DIALS` = 6, and `starting_dials` silently dropped a seventh (`breed_reserve` would have
  started at 0). Widening it would change the shape of every animal and pool in every frozen save
  format. `breed_reserve` is taken out; the rule breeds at the body's `brood_reserve` (0.1), as
  the trochus does. A test now checks that every rule's dials fit `N_DIALS`.
- Task 4 (ruling): swimming level at its height, the amphipod's direction keeps only the part
  of its turned heading along the tank (`dir_y` 0.5), so the turn sets its speed left or right.
- Task 5 (finding and ruling): with amphipods the three species ask more than half the dead
  material of the small test tanks (75 cells, 0.3 m), so all are cut alike there, as
  `seed_species` intends; the default tank is not cut (about 0.17 of 0.22 mol C). The copepod
  seeding tests (`a_new_tank_seeds_copepods_into_pools`, `copepods_follow_rock_volume_not_surface`,
  `a_new_tank_holds_copepods_and_the_same_organic_load`) seed without amphipods. The step pins
  did not move (their worlds seed none).
- Task 5 (ruling): the cell inspector's "copepods" counted every species' pool at the slot; the
  amphipods share Tisbe's slots, so it now counts Tisbe's pool only (no wire change). The hidden
  amphipods and worms are not shown per cell.
- Task 5 (ruling): the amphipod's `feed_share` (0.05, the plan's) joins the feeder's day; its
  source text said keepers do not feed amphipods, which contradicted the number, and now names
  keepers feeding pod populations.
- Task 6 (ruling): the amphipod is drawn at the other animals' art scale, 1.5 mm an art pixel
  (capitella.js, trochus.js, animals.js), not the brief's "3 art pixels a mm as the worm's
  scale" (the worm is not drawn at that scale): 7 × 3 art pixels with antennae and curled tail.
  Two views only, facing right or left by the heading's sign along x (straight up or down
  faces right); drawn opaque, its paleness standing for its translucency.
- Task 6 (finding): `the_animals_layer_counts_hidden_amphipods` passed on first run: the layer
  already sums every species' pools; it pins the behaviour. The page already drew layer-3
  animals in the front pass (animals.js), so glass copepods and amphipods needed no change.
- Final review (Important, fixed): the amphipod's return down lasted one step (its draw was
  new every step), so a night bout lasted until day; the draw now holds for a one-minute window
  (`CHANCE_WINDOW_STEPS`), `AMP_P_BACK` is per window, the surface's let-go range lies above the
  return's. Tests `amphipod_back_on_a_surface_in_its_return_window_stays`,
  `the_chance_sense_is_its_own_per_animal_and_window` RED→GREEN.
- Final review (Important, fixed): corals caught worms (since 3a) and amphipods as copepods,
  against the design's non-goals; species key `coral_prey` (default true), false for both.
  Test `pocillopora_catches_no_worms_or_amphipods` RED→GREEN.
- After the final review (owner, 2026-12-11): migrated tanks get a few amphipods, as the worms:
  `MIGRATED_AMPHIPOD_SHARE` 0.01 seeded by `v24::World::upgrade` (every older format passes
  through it). Tests `format_24_upgrades_with_a_few_amphipods` and
  `format_23_upgrades_with_a_few_worms_and_amphipods` RED→GREEN; the older upgrade tests expect
  them through `migrated_as_upgraded`.
