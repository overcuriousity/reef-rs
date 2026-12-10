# Species Audit Fixes & Biological Realism Design

## Intent & Context

An audit of all implemented species (`pocillopora_damicornis`, `pulsing_xenia`, `tisbe`, `trochus`, and the 8 microbial seed groups) plus verification against the day-79 production export (`reef-2026-12-10-day79.reef`) uncovered critical bugs (monotonic trace-TAN/NO2 `harm` disabling healing and paralyzing Trochus within ~17 days, bare-skeleton Pocillopora cells holding 250% symbionts, Xenia pulsing at 95% in total darkness with 6.93× crown light inflation, doubled animal scent signatures, unscaled juvenile grazing, Trochus spawning starvation and glass-crawling bugs) alongside biological realism gaps and inspector/UI mismatches. See [species-review-2026-12-10.md](../../species-review-2026-12-10.md) for the full audit.

This design specifies a single PR on top of `origin/master` (`37c72f2`, save format `v21`, which already includes `trochus-one-per-animal` / `represents = 1`) that resolves every finding in the review, including the four new biological realism mechanics requested by the owner (Trochus CaCO3 shells & empty shells, sexual Tisbe mating, diatom silica stored in microbial biomass, and small Pocillopora recruits).

## Goals, Non-Goals & Anti-Goals

**Goals**
- Fix every High, Medium, and Server/UI/Docs issue in `docs/species-review-2026-12-10.md`.
- Implement all Section 3 biological realism upgrades (Trochus CaCO3 shell calcification + empty shells on death, sexual Tisbe mating, diatom silica in biomass releasing `Opal` on lysis/predation, small 1-cell Pocillopora recruits + lunar brood cooldown, coral cold limits & symbiont Q10, Trochus maturity/larval mortality/larval respiration/size-scaled speed, open-water micro-grazers).
- Provide a clean `v21 → v22` save migration that preserves exact elemental conservation (`C, N, P, O, Ca, Si` within `1e-9`) and heals pre-existing prod saves on load (strips doubled `def.scent`, clears bogus accumulated `harm`, cleans hostless bare-skeleton `sym_c` cells).

**Non-Goals**
- Do **not** migrate corals from `CoralBehaviour::Network` to `CoralBehaviour::Rule` (owner settled `origin/master` on network corals).
- Do **not** re-hatch stock neural networks inside this PR (existing stock networks remain valid under the fixed `coral/body.rs` physics; optional re-hatching can be run separately).
- Do **not** replace the 2-compartment Tisbe hidden pool ODE (`young`/`adult`) with per-individual pool tracking; fix the concrete pool bugs within the existing 2-compartment model.

**Anti-Goals**
- Breaking conservation of any of the six tracked elements (`C, N, P, O, Ca, Si`).
- Driving any concentration (`Alk`, `O2`, `Ca`, `Dic`, `Si`) negative.
- Pushing the normal release test suite (`cargo test -p reef-core --release` + `cargo test -p reef --release`) past the 8-minute budget in `CLAUDE.md`.

## Global Constraints

- Base commit: `origin/master` (`37c72f2`, save format `v21`, `trochus.represents = 1`).
- Save format: bump `save::VERSION` from `21` to `22`; preserve full `v9..v21` migration chain.
- Element conservation: every metabolic, growth, calcification, predation, spawning, lysis, and migration path must conserve `C, N, P, O, Ca, Si` to `< 1e-9` relative error (`World::inventory()` + `Ledger`).
- Tests: unit tests only on tiny worlds for a few steps; always build & test in `--release`; no multi-day sims in normal tests (`CLAUDE.md`).
- Parameter provenance: every new or changed TOML parameter must carry `{ value, unit, source }` and be recorded in `docs/params-changelog.md`.

## Approaches Considered

1. **Incremental multi-PR split (bugs first, new mechanics later):** Lowest per-PR diff, but requires multiple save-format bumps (`v21 → v22 → v23`) and multiple prod migrations. Rejected per owner's request to fix every finding in one PR.
2. **Single PR with full fix + cohesive `v21 → v22` migration (Chosen):** Keeps all schema/parameter changes in a single save bump (`v21 → v22`), decomposes cleanly into 13 independently testable tasks (by subsystem: shared animal body → Trochus shells → Trochus reproduction/larvae → Trochus crawling/sensing → Tisbe sexual mating → Tisbe pools/motion/predation → coral physics → coral growth/attacks/rules → Pocillopora recruits → microbe silica/grazing → v21→v22 migration → server/UI/docs → verification), and heals existing prod tanks in one pass.
3. **Full pool rewrite + coral rule migration:** Unnecessarily invasive; conflicts with settled network corals on `origin/master` and owner's preference to keep the 2-compartment pool ODE. Rejected.

## Subsystem Design

### 1. Shared Animal Physiology & Stress (`animal/body.rs`, `animal/species.rs`)
- **Stress floor & smooth healing:** Add `stress_floor: f64` (`0.05` default — no TAN/NO2 stress below 5% of `tan_tol`/`no2_tol`, ramping linearly `((c - floor) / (tol - floor)).clamp(0, 1)` above). Replace hard healing cutoff (`if stress > 0.0 { 0.0 }`) with smooth recovery `heal = b.heal_per_day * harm * (1.0 - stress) * dt_d`. Clean reef water (`TAN = 6.7 µmol/L`, `NO2 = 1.1 µmol/L`) yields `stress = 0.0` and full healing.
- **Size-scaled rates:** Scale grazing, clearance, and swimming/crawling rates by body size:
  - `intake_scale = (g.c / b.c_adult).clamp(0.0, 1.0).powf(0.75)` (Kleiber/metabolic allometry; `0.0` if `g.c <= 0.0`).
  - `speed_scale = (a.c / b.c_adult).clamp(0.05, 1.0).cbrt()` (body length $\propto M^{1/3}$).
- **Growth respiration & Q10 stage development:** Growing by `grow` mol C burns `grow_resp = 0.25 * grow` from reserve to `O2: -1, Dic: +1, Tan: +RN, Po4: +RP, H2O: +1` (capped so `grow + grow_resp <= reserve`). Scale stage target rate and `advance_stage` effective age progression by `q10` (or scale `stage_end` equivalently via `temp` factor in `body_step` / `breed`). Make `tisbe` growth determinate: `stage 0` ("young") grows to `c_share = 1.0`, `stage 1` ("adult") does not grow further (`c_share = 1.0`, `grow = 0` once `c >= c_adult`).
- **Single-counted `Animal::signature`:** Every animal initializer (`Forager::of`, `seed_rock_trochus`, `buy_forager`, `pool::release`, `seed_copepods`, `place_settler`, `animal/breed.rs`) stores **zero-mean individual offset noise** (`sigma * gauss()`) in `Animal::signature`; `ScentMap::build` adds `def.scent[k] + a.signature[k]`.

### 2. Trochus CaCO3 Shell Calcification & Empty Shells (`animal/mod.rs`, `animal/body.rs`, `world.rs`, `inventory.rs`)
- Add `shell_mol_per_c: f64` to `AnimalBody` (`10.5` mol CaCO3 / mol C for `trochus`, from `[YL97]` 2.1 g aragonite shell vs 24 mg tissue C; `0.0` for `tisbe`).
- Add `pub shell_mol: f64` to `Forager`, and `pub struct EmptyShell { pub species: u16, pub layer: Layer3, pub x: f32, pub y: f32, pub shell_mol: f64 }` stored in `Animals::shells: Vec<EmptyShell>`.
- During Trochus growth (`grow > 0`, `shell_mol_per_c > 0`), calcify `d_shell = grow * shell_mol_per_c` gated by aragonite saturation `omega > 1.0` and available `Ca`, `Dic`, `Alk` (`CALCIFY`: `Ca: -1, Dic: -1, Alk: -2, H2O: +1`, never driving fields negative).
- When a Trochus dies with `shell_mol > 0`, spawn an `EmptyShell` that settles straight down in its layer to the nearest solid/sand surface below `(x, y)`. In `water_turn`, empty shells dissolve slowly when `omega < 1.0` (`Ca: +1, Dic: +1, Alk: +2, H2O: -1`) and are removed when `shell_mol < 1e-12`.
- Book `shell_mol` (`Elements { c: 1, o: 3, ca: 1 }`) in `World::inventory()`, `buy_forager` (`ledger.imported`), `RemoveAnimal` (`ledger.exported`), and `seed_rock_trochus`.

### 3. Trochus Maturity, Spawning, Larvae & Settlement (`trochus/species.toml`, `animal/spawn.rs`, `animal/larvae.rs`, `world.rs`)
- **Maturity & reserve:** Update `trochus` stages so `stage 0` ("juvenile") lasts `365.0` days (`c_share = 0.7`, `breeds = false`) and `stage 1` ("adult") lasts `5114.0` days (`c_share = 1.0`, `breeds = true`). Gate `spawn()` on `f.a.c >= 0.5 * b.c_adult`. Raise `brood_reserve` from `0.15` to `0.22` (above female egg cost `50_000 * 7.2e-9 / 2.0e-3 = 0.18`).
- **Larval mortality & respiration:** Add `larva_mort_per_day: f64` (`1.5` /day — realistic planktonic attrition) and `larva_resp_mult: f64` (`15.0` — 118 µm larval mass-specific respiration) to `SpawnDef`. Dead larvae return `C/N/P` cleanly to `PomC/PomN/PomP` (exact conservation).
- **Joint O2 cap & settlement accounting:** Cap `water_turn` larval O2 uptake against `pool[O2]` (jointly with swarm, pools, and foragers so total animal O2 demand never exceeds `uptake_share * pool[O2]`). In `world.rs::water_turn`, subtract returned unsettled larvae (`back`) from `water.today.settled` (or only increment `water.today.settled` inside `place_settler`) so `water.today.settled == species_today.settled`.

### 4. Trochus Crawling, Glass & Sensing (`animal/senses.rs`, `animal/crawl.rs`, `animal/rule.rs`, `world.rs`)
- **Front → Rock-Face depth taste:** In `sense_forager`, when `Depth::Layer(Layer3::Front)` looks backward at a `CellKind::Rock` cell, sample `Depth::Face` (`grid.face_of`) instead of `Spot::Solid` back-rock slot.
- **Rock-face water layer parity:** In `forager_body` and `swarm_turn`, read front-layer water/plumes whenever `on_glass || a.on_face`, matching `sense_forager`.
- **Glass crawling & blocked flag:** In `crawl.rs`, never set `f.blocked = true` on a step that changed depth (`layer`, `on_glass`, or `on_face`); add axis-aligned edge sliding `[(px, py), (px, y0), (x0, py)]` on glass matching `motion.rs`. In `animal/rule.rs`, compare frontward vs backward depth food and cross toward the larger gain, and allow leaving bare glass when `FOOD_HERE < 0.01 && since_meal >= 6 h`.

### 5. Sexual `tisbe` Mating (`animal/mod.rs`, `animal/breed.rs`, `animal/pool.rs`, `tisbe/species.toml`, `world.rs`)
- Move `pub female: bool` onto `Animal` (removing duplicate `Forager::female`) and add `pub mated_broods: u8` onto `Animal`. Add `female_share: f64` (`0.5`) to `AnimalBody` (or read uniformly from `AnimalBody`, keeping `SpawnDef::female_share` synchronized/unified).
- Update `tisbe/species.toml`: `brood_size = 45.0` (per female, un-halved from 25), `reserve_max = 0.65`, `brood_reserve = 0.55` (clutch cost = `0.5175 < 0.55`).
- Add `mate_swarm()` in `world.rs::swarm_turn`: adult males (`!female && stage.breeds`) within 1 fine cell of an adult female (`female && stage.breeds && mated_broods == 0`) grant `mated_broods = 4` (spermatophore storage across up to 4 broods). `animal/breed.rs` requires `a.female && a.mated_broods > 0` to start a brood and decrements `mated_broods` on release.
- In `animal/pool.rs`, scale pool breeding by `female_share * (adult.n / (adult.n + 1.0))` so solitary individuals cannot clone while populated pools reproduce smoothly.

### 6. `tisbe` Pool, Movement & Predation Fixes (`animal/motion.rs`, `animal/pool.rs`, `animal/senses.rs`, `world.rs`)
- **Multi-step advection & sliding:** In `motion.rs::move_animal`, sub-step at `<= 0.5` fine cell per sub-step resampling `current_of` at each sub-step's position, and allow wall sliding `[(px, py), (px, y0), (x0, py)]` for swimmers.
- **Pool hygiene (keeping 2-compartment ODE):** Replace hardcoded `DIAL_BREED_RESERVE` / `DIAL_NIGHT_LIGHT` indices with named/rule-checked lookup helpers; clamp released adult age to `<= lifespan_days * 86_400.0`; scale pool `graze_slot_as` by `size_scale`; replace instant whole-pool young wipeout (`p.young.c < 0.5 * c_egg * n`) with gradual starvation mortality (`starve_days`).
- **Predation/sense symmetry:** Make `sense_rule` check the same 3×3 neighborhood (cardinal + diagonal) as `catch_animals`, and make `catch_animals` check `Layer::Front` corals when `a.on_face == true`.

### 7. Coral Physics, Growth, Attacks, Rules & Small Recruits (`coral/*.rs`, `species/*.toml`, `world.rs`)
- **Alkalinity demand:** Add `Field::Alk` (`2 * calc_mol`) to coral `Demand` and cap calcification by `dic_share.min(ca_share).min(alk_share)`.
- **Xenia pulsing & crown optics:** Multiply `stir` excess (`pulse_gain * pulse * e`) and `pulse_cost * pulse * e` by polyp extension `e`; cap crown light-interception `face` to physical horizontal cell column area `(FINE_M * depth_m)` while retaining full `a` for gas/boundary-layer exchange; fix `soft.rs::crown_areas` to sum (`+=`) overlapping stalk far-ends.
- **Temperature & DOM:** Add `temp_min: f64` (`18.0 °C`) and cold stress to coral `Body`; scale `maint_sym`, `pmax`, and `sym_growth_max` by `q10`; apply `ext_floor` to `dom_uptake`; cap `screen` host density at `host_c_m2` for volumetric stalks; remove dead parameters `k_tan`, `k_no3`, `k_po4`, `scatter_reach`.
- **No hostless symbiont cells:** When `skeleton.rs` or `soft.rs` adds new rim/stalk cells, seed initial `host_c` (from `colony.reserve_c` / transferred buried tissue, capped at `host_c_m2 * area` per cell with excess returning to `colony.reserve_c`) before seeding proportional `sym_c`; never leave `host_c == 0 && sym_c > 0`.
- **Attacks & predation:** Set `pulsing_xenia` `reach_cells = 0.0, attack_rate = 0.0, attack_cost = 0.0`; gate attacks in `world.rs` on `cell.host_c > 0.0 && cell.ext > 0.05`; combine multiple attackers additively capped at `1.0/day`; enforce `sym_remnant` floor under attack; exclude buried interior cells (`host_c == 0`) from `coral/brain.rs` `sense`/`foreign`/`contacts`. Fix coral larval predation in `world.rs` to use `catch_copepods * area * ext * dt / pool_m3` independent of `drifting > 0.0` and increment `species_today_mut(c.species).caught`.
- **CoralRule & Needs:** Set `pulsing_xenia` `pulse_dark.start = 0.05`; zero `COUT_PULSE` when `CIN_TOUCH > 0 || CIN_STRESS >= 0.5`; clamp `COUT_MUCUS` to `[0, 1]` and `0` when starving; expel symbionts only above `bleach_at`. Compute `needs.feeds_on` dynamically from species fields.
- **Small Pocillopora recruits & lunar brooding cooldown:** Add `last_spawn_step: u64` to `Colony` and `brood_cooldown_days: f64` (`29.5`) to `Stony`. Settle recruits as a 1-cell (`3 mm`) colony at `depth_m = 0.003` (`FINE_M`), growing `depth_m` gradually toward `depth_min_m` (`0.03 m`) as skeleton accretes before branching.

### 8. Microbes: Silica in Biomass & Open-Water Grazers (`strain.rs`, `metabolism.rs`, `world.rs`, `inventory.rs`)
- Add `pub pool_si: f64` and `pub pore_si: Vec<f64>` (allocated only when `has(Ability::Shell)`) to `Strain`, and `pub d_biomass_si: f64` to `Budget`.
- Diatom growth moves `Field::Si → d_biomass_si`; lysis, micro-grazing, animal grazing, coral drift uptake, and `enforce_limits` release proportional biomass Si into `Field::Opal`; skimmer/water change exports proportional `pool_si` to `ledger.exported`; `World::inventory()` counts `strain.total_si()` as `SiO2` (`Si: 1, O: 2`).
- Pass drifting non-self microbial carbon as `prey_c` into open-water `CellEnv` (`world.rs`) so `Ability::Graze` strains can graze bacterioplankton.

### 9. Save Migration (`v21 → v22`) & Server/UI/Docs
- Bump `save::VERSION = 22` and add `crates/reef-core/src/save/v21.rs`:
  - Strip doubled `def.scent` from every `Animal::signature` and `Cohort::signature`.
  - Reset bogus accumulated `harm` to `0.0` across `list`, `foragers`, and `pools`.
  - Migrate `Forager::female` → `Animal::female`, assign deterministic sex to `tisbe` and `mated_broods = 4` to existing adult females.
  - Initialize `Forager::shell_mol = f.a.c * def.body.shell_mol_per_c` (booking added aragonite into `ledger.imported`), `Animals::shells = vec![]`.
  - Heal hostless bare-skeleton coral cells (`host_c == 0 && sym_c > 0`) by moving their `sym_c` into `colony.reserve_c` (100% C/N/P conserved inside the colony, immediately eliminating hostless cells).
  - Initialize `Colony::last_spawn_step = 0`, `Strain::pool_si = 0.0`, `Strain::pore_si` (`vec![0.0; n_slots]` for `Shell` strains, empty otherwise).
  - Upgrade `Params` / species defs (drop dead params, add new defaults).
- Server/UI/Docs:
  - Distinguish `"brooding"` (swarm) vs `"resting"` (forager cooldown) in `serve/living.rs` and `serve/inspect.rs`.
  - Fix `serve/inspect.rs::layer("animals")` to multiply by `represents` and include `animals.pools` heads per cell.
  - Include `animals.foragers` in `serve/maintenance.rs::feeding_groups` and expose `animals.shells` in `serve/animals.rs` & `serve/living.rs`.
  - Update `pocillopora_damicornis/sheet.toml`, `pulsing_xenia/species.toml`, `trochus/sheet.toml`, and `docs/params-changelog.md`.
