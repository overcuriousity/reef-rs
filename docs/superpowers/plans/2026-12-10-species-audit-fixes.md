# Species Audit Fixes & Biological Realism Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fix every bug, cross-subsystem inconsistency, biological realism gap, and UI/docs mismatch found in the 2026-12-10 species audit in a single cohesive PR based on `origin/master` (`37c72f2`, save format `v21`), upgrading saves cleanly via `v21 → v22`.

**Architecture:** Changes are organized bottom-up across 13 independently testable tasks: shared animal body/stress/scent → Trochus CaCO3 shells & empty shells → Trochus maturity/spawning/larvae/O2 → Trochus crawling/glass/sensing → sexual Tisbe mating → Tisbe pools/advection/predation → coral chemistry/optics/temperature → coral growth/attacks/larval-predation/rules → small Pocillopora recruits & lunar cooldown → diatom silica in microbial biomass & pelagic micro-grazers → `v21 → v22` save migration healing existing prod saves → server/UI/docs → full release & prod-export verification. Corals remain on `CoralBehaviour::Network` per `origin/master`.

**Tech Stack:** Rust 2024 (`reef-core`, `reef`, `serde`, `postcard`, `toml`, `rayon`, `axum`), Node.js client tests (`crates/reef/client-tests/*.test.mjs`).

**Spec:** [2026-12-10-species-audit-fixes-design.md](../specs/2026-12-10-species-audit-fixes-design.md) (and audit report [species-review-2026-12-10.md](../../species-review-2026-12-10.md))

## Global Constraints

- Base branch: start from `origin/master` (`37c72f2`, format `v21`, `trochus.represents = 1`). Fast-forward local `master` or branch from `origin/master` before Task 1.
- Save format: bump `save::VERSION` from `21` to `22`; preserve the entire `v9..v21` migration chain; no silent data loss.
- Exact element conservation: every step and migration must conserve `C, N, P, O, Ca, Si` to `< 1e-9` relative difference (`World::inventory()` + `Ledger`).
- No negative concentrations: `Alk`, `O2`, `Ca`, `Dic`, `Si`, `Opal` must never be driven below `0.0`.
- Build & test in `--release`; full normal test suite (`cargo test -p reef-core --release` + `cargo test -p reef --release`) must finish in `< 8` minutes; normal tests are small unit tests over a few steps only (`CLAUDE.md`).
- Corals stay on `CoralBehaviour::Network` for shop/saved colonies (`origin/master` decision); do not forcibly switch existing colonies to `Rule`.
- Every new/edited species or default TOML parameter must carry `{ value, unit, source }` and be documented in `docs/params-changelog.md`.

## Review Focus

1. **Hypoxic/low-Alk tank extremes:** A tank with near-zero `O2`, `Alk`, or `Si` running animals, Trochus shell calcification, larval respiration, corals, and diatoms in the same step must never produce negative `O2`, `Alk`, `Ca`, `Dic`, or `Si` (pinned in Tasks 2, 3, 7, 10).
2. **Prod tank v20 → v21 → v22 chained migration:** Loading a pre-v21 format-20 production save (containing doubled `Animal::signature`, non-zero trace-TAN `harm`, 43 bare-skeleton `host_c == 0, sym_c > 0` Pocillopora cells, and `represents = 3` Trochus) through `v20 → v21 → v22` must conserve all 6 elements and heal every defect without panicking (pinned in Task 11).
3. **Zero-mass / newly-settled animal edge cases:** An animal at `c = c_egg` or `c = 0.0` (juvenile grazing, crawl speed, spawning, mating, shell calcification) must never divide by zero, produce `NaN`, or overflow DOM (pinned in Tasks 1, 2, 3, 5).
4. **Diatom biomass Si under all removal paths:** Lysis, micro-grazer predation, animal grazing (swarm + pool + forager), coral drift uptake, skimmer export, water change, and `enforce_limits` must all account for `Strain::pool_si`/`pore_si` without leaking `Si` or `O` (pinned in Task 10).
5. **High-flow swimmer & glass-edge boundary conditions:** A swimmer in `> 0.35 m/s` flow near 1-cell coral branches must not tunnel through solid coral, and a snail crossing depth or crawling diagonally into glass edges must not falsely stall or drop off (pinned in Tasks 4, 6).

---

### Task 1: Shared Animal Physiology, Stress Floor, Size Scaling & Scent Offset

**Files:**
- Modify: `crates/reef-core/src/animal/species.rs` (`AnimalBody`, TOML parsing & validation)
- Modify: `crates/reef-core/src/animal/body.rs` (`tan_stress`, `no2_stress`, `body_step`, `graze_slot_as`, `intake`)
- Modify: `crates/reef-core/src/animal/breed.rs` (`advance_stage` Q10 scaling)
- Modify: `crates/reef-core/src/animal/mod.rs` (`Forager::of` zero-mean signature)
- Modify: `crates/reef-core/src/animal/motion.rs` & `crawl.rs` (size-scaled `speed_crawl` / `speed_swim`)
- Modify: `crates/reef-core/src/animal/pool.rs` (`release` zero-mean signature)
- Modify: `crates/reef-core/src/world.rs` (`seed_copepods`, `seed_rock_trochus`, `buy_forager`, `place_settler` zero-mean signatures)
- Modify: `crates/reef-core/animals/tisbe/species.toml` & `crates/reef-core/animals/trochus/species.toml` (`stress_floor`, `tisbe` determinate `stage 0` `c_share = 1.0`)

**Interfaces:**
- Consumes: `AnimalDef`, `AnimalBody`, `Animal`, `ScentMap::build` (`species[k] + a.signature[k]`).
- Produces:
  - `AnimalBody::stress_floor: f64` (share of `tan_tol`/`no2_tol` below which stress is `0.0`; default `0.05`).
  - `pub fn intake_scale(c: f64, c_adult: f64) -> f64` (`(c / c_adult).clamp(0.0, 1.0).powf(0.75)` when `c > 0.0 && c_adult > 0.0`, else `0.0`).
  - `pub fn speed_scale(c: f64, c_adult: f64) -> f64` (`(c / c_adult).clamp(0.05, 1.0).cbrt()`).
  - `pub fn advance_stage_at(def: &AnimalDef, a: &mut Animal, temp_c: f64, dt_s: f64)` (or scales effective stage duration by `q10.powf((temp_c - 25.0) / 10.0)`).
  - Invariant: `Animal::signature` holds **only** the zero-mean individual offset (never includes `def.scent`).

- [ ] **Step 1: Write failing unit tests in `animal/body.rs` and `animal/senses.rs`**

```rust
#[test]
fn trace_tan_and_no2_below_floor_cause_zero_stress_and_allow_healing() {
    // At TAN = 0.007 mol/m3 (0.6% of trochus tan_tol = 1.2) and NO2 = 0.001,
    // stress == 0.0 and an animal with harm = 0.2 heals (out.d_harm < 0.0).
}

#[test]
fn partial_stress_still_allows_proportional_healing() {
    // At stress = 0.2 and harm = 0.8, heal = heal_per_day * harm * (1.0 - stress) * dt_d > 0.
}

#[test]
fn juvenile_grazing_and_clearance_scale_with_body_mass_and_zero_mass_is_safe() {
    // A trochus at c = c_egg grazes <= intake_scale(c_egg, c_adult) * graze_rate * dt_s
    // and produces zero NaN when c = 0.0.
}

#[test]
fn growth_burns_respiration_and_conserves_elements() {
    // Growing by grow > 0 consumes grow * 1.25 from reserve (0.25 burnt to O2/DIC/TAN/PO4/H2O)
    // and body_step element balance error is < 1e-12.
}

#[test]
fn signature_is_zero_mean_offset_not_doubled_scent() {
    // Forager::of(&def, ..).a.signature == [0.0; 4]; ScentMap::build emits def.scent + signature.
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p reef-core --release animal::body::tests animal::senses::tests`
Expected: FAIL on the new assertions.

- [ ] **Step 3: Implement `stress_floor`, smooth healing, size-scaled intake/speed, growth respiration, Q10 stage speed, and zero-mean `signature`**
  - Add `stress_floor: f64` (`0.05` in both `tisbe` and `trochus` TOMLs, validated in `0.0..1.0`).
  - Update `tan_stress` and `no2_stress` to `((c - floor) / (tol - floor)).clamp(0.0, 1.0)` where `floor = b.stress_floor * tol`.
  - Update healing in `body_step`: `let heal = b.heal_per_day * harm * (1.0 - stress) * dt_d;`.
  - Apply `intake_scale(a.c, def.body.c_adult)` in `intake` and `graze_slot_as` (pass `scale` parameter), and `speed_scale` in `motion.rs` and `crawl.rs`.
  - Add `GROW_RESP_SHARE = 0.25`: cap `grow` by `(reserve / (1.0 + GROW_RESP_SHARE))`, deduct `grow_resp = grow * GROW_RESP_SHARE` from `reserve` and emit to `O2: -grow_resp, Dic: +grow_resp, Tan: +grow_resp * RN, Po4: +grow_resp * RP, d_h2o: +grow_resp` (also include in `o2_asked`).
  - Scale `stage` growth rate by `temp` (`q10`), set `tisbe` stage 0 `c_share = 1.0` so adults are determinate, and track/scale stage advancement with `q10`.
  - Zero-center `Animal::signature` in `Forager::of` (`[0.0; SCENT_LEN]`), `seed_copepods`, `seed_rock_trochus`, `buy_forager`, `pool::release`, and `place_settler`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p reef-core --release animal::`
Expected: PASS (updating any existing tests that asserted `signature == def.scent`).

- [ ] **Step 5: Commit**

```bash
git add crates/reef-core/src/animal/ crates/reef-core/src/world.rs crates/reef-core/animals/
git commit -m "fix(animal): add TAN/NO2 stress floor, size-scaled grazing/speed, growth respiration, and single-counted scent"
```

---

### Task 2: Trochus CaCO3 Shell Calcification & Empty Shells

**Files:**
- Modify: `crates/reef-core/src/animal/mod.rs` (`Forager::shell_mol`, `EmptyShell`, `Animals::shells`)
- Modify: `crates/reef-core/src/animal/species.rs` (`AnimalBody::shell_mol_per_c`)
- Modify: `crates/reef-core/animals/trochus/species.toml` & `crates/reef-core/animals/tisbe/species.toml` (`shell_mol_per_c`)
- Modify: `crates/reef-core/src/animal/body.rs` (`BodyOut::d_shell_mol`, aragonite calcification in `body_step`)
- Modify: `crates/reef-core/src/world.rs` (`forager_body`, `buy_forager`, `RemoveAnimal`, `seed_rock_trochus`, `water_turn` shell dissolution, `World::inventory()`)

**Interfaces:**
- Consumes: `CALCIFY` (`Ca: -1, Dic: -1, Alk: -2, H2O: +1`), `carbonate::saturation`, `Elements { c: 1, o: 3, ca: 1 }`.
- Produces:
  - `AnimalBody::shell_mol_per_c: f64` (`10.5` for `trochus`, `0.0` for `tisbe`).
  - `Forager::shell_mol: f64`.
  - `pub struct EmptyShell { pub species: u16, pub layer: Layer3, pub x: f32, pub y: f32, pub shell_mol: f64 }`.
  - `Animals::shells: Vec<EmptyShell>`.
  - `pub fn shell_elements(mol: f64) -> Elements` (`Elements { c: mol, o: 3.0 * mol, ca: mol, ..Default::default() }`).

- [ ] **Step 1: Write failing unit tests in `animal/body.rs` and `world.rs`**

```rust
#[test]
fn trochus_growth_calcifies_shell_and_conserves_ca_c_o_and_alk() {
    // Growing a juvenile trochus at omega > 1 increases shell_mol by grow * 10.5,
    // consumes Ca (-1), Dic (-1), Alk (-2), produces H2O (+1), and conserves all 6 elements.
}

#[test]
fn low_alk_caps_trochus_calcification_without_negative_alk() {
    // At Alk = 1e-6 mol, calcification is capped so final Alk >= 0.0 and Ca >= 0.0.
}

#[test]
fn dead_trochus_drops_empty_shell_on_substrate_and_conserves_inventory() {
    // Killing a trochus with shell_mol = 0.021 pushes an EmptyShell onto animals.shells
    // at substrate y >= death y; World::inventory() rel_diff < 1e-12; at omega < 1.0 it dissolves.
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p reef-core --release trochus_growth_calcifies dead_trochus_drops_empty_shell`
Expected: FAIL (missing `shell_mol` / `shells`).

- [ ] **Step 3: Implement Trochus shell calcification, `EmptyShell` drop/dissolution, and `World::inventory()` accounting**
  - Add `shell_mol_per_c` to `AnimalBody` (`10.5` in `trochus/species.toml`, `0.0` in `tisbe/species.toml`).
  - Pass water saturation (`omega`) and available `[Ca, Dic, Alk]` into `body_step` (or compute `d_shell_mol` in `forager_body` / `body_step` capped by `(avail_ca).min(avail_dic).min(0.5 * avail_alk).max(0.0)` when `omega > 1.0`).
  - On `Forager::of` / `buy_forager`, set `shell_mol = f.a.c * def.body.shell_mol_per_c`; book `shell_elements(f.shell_mol)` into `ledger.imported` (and `ledger.exported` on `RemoveAnimal`); in `seed_rock_trochus`, initialize `shell_mol = c * shell_mol_per_c` and deduct `CALCIFY` from `self.pool` (capped by available pool) or book to `ledger.imported`.
  - On forager death with `f.shell_mol > 0.0`, trace straight down in `f.a.layer` to the first solid/sand cell below `(f.a.x, f.a.y)` and push `EmptyShell` to `self.animals.shells`.
  - In `water_turn`, if `omega < 1.0`, dissolve `d = shell.shell_mol * (1.0 - omega) * 0.02 * dt_d` returning `Ca: +d, Dic: +d, Alk: +2d, H2O: -d` to `self.pool` and drop shells with `shell_mol < 1e-12`.
  - Include `foragers.shell_mol` + `shells.shell_mol` in `World::inventory()`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p reef-core --release animal:: world::tests`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef-core/src/animal/ crates/reef-core/src/world.rs crates/reef-core/animals/
git commit -m "feat(trochus): add aragonite CaCO3 shell calcification and persistent empty shells"
```

---

### Task 3: Trochus Maturity, Spawning Cost, Larval Attrition/Respiration, O2 Cap & Settlement Count

**Files:**
- Modify: `crates/reef-core/animals/trochus/species.toml` (`brood_reserve = 0.22`, stage 0 `days = 365.0, c_share = 0.7`, stage 1 `days = 5114.0`, `spawn.larva_mort_per_day = 1.5`, `spawn.larva_resp_mult = 15.0`)
- Modify: `crates/reef-core/src/animal/species.rs` (`SpawnDef::larva_mort_per_day`, `SpawnDef::larva_resp_mult`)
- Modify: `crates/reef-core/src/animal/spawn.rs` (size gate `f.a.c >= 0.5 * b.c_adult`)
- Modify: `crates/reef-core/src/animal/larvae.rs` (`step_water` larval mortality to `Pom`, `larva_resp_mult`, O2 cap `o2_share`, remove premature `water.today.settled` increment)
- Modify: `crates/reef-core/src/world.rs` (`animals_turn` joint `o2_share` across swarm/pools/foragers/water, `water_turn` capped O2 & exact `water.today.settled`)

**Interfaces:**
- Consumes: `SpawnDef`, `AnimalWater`, `Animals::place_settler`.
- Produces:
  - `SpawnDef::larva_mort_per_day: f64` (`1.5`), `SpawnDef::larva_resp_mult: f64` (`15.0`).
  - `step_water(..., o2_share: f64)` returning `WaterOut` whose `burnt_c <= o2_share * pool_o2` and whose `dead_c` includes baseline planktonic larval mortality returned to `PomC/N/P`.
  - Invariant: `water.today.settled` equals actual placed settled larvae (`species_today.settled`) even when `foragers.len() == max_foragers`.

- [ ] **Step 1: Write failing unit tests in `animal/spawn.rs`, `animal/larvae.rs`, and `world.rs`**

```rust
#[test]
fn spawning_female_trochus_does_not_starve_and_juvenile_cannot_spawn() {
    // Adult female at reserve = brood_reserve * c_adult spawns 50,000 eggs and retains reserve > 0.
    // A 5mm juvenile (c = 0.02 * c_adult) returns None from spawn() even if stage == 1.
}

#[test]
fn larvae_experience_baseline_mortality_elevated_respiration_and_capped_o2() {
    // Over 1 day, larvae lose ~1 - exp(-1.5) to Pom with element conservation < 1e-12;
    // in anoxic pool (O2 = 0.0), water_turn never drives pool[O2] negative.
}

#[test]
fn water_today_settled_does_not_double_count_at_max_foragers() {
    // With max_foragers = 0 and competent larvae, stepping 10 minutes leaves
    // water.today.settled == 0.0 (matching species_today.settled == 0.0).
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p reef-core --release animal::spawn:: animal::larvae::`
Expected: FAIL.

- [ ] **Step 3: Implement Trochus maturity, spawning reserve margin, larval mortality/respiration, joint O2 cap, and exact settlement counter**
  - Update `trochus/species.toml` and `SpawnDef` validation.
  - Gate `spawn()` on `f.a.c >= 0.5 * b.c_adult`.
  - In `larvae.rs::step_water`: burn yolk at `resp_25 * sp.larva_resp_mult * temp * dt_d * o2_share`, apply `mort = 1.0 - (-sp.larva_mort_per_day * dt_d).exp()` to `c.larvae` sending dead mass to `PomC/PomN/PomP`, and do NOT increment `water.today.settled` in `step_water` — increment `water.today.settled += represents` inside `world.rs::place_settler` when a settler is actually placed.
  - In `world.rs::animals_turn`: compute one joint `o2_share = (uptake_share * pool_o2 / total_o2_asked).clamp(0.0, 1.0)` across swarm, pools, foragers, and drifting larvae (or pass capped per-turn share so `pool[O2]` can never go negative).

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p reef-core --release animal::spawn:: animal::larvae:: world::tests`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef-core/animals/trochus/species.toml crates/reef-core/src/animal/spawn.rs crates/reef-core/src/animal/larvae.rs crates/reef-core/src/animal/species.rs crates/reef-core/src/world.rs
git commit -m "fix(trochus): raise maturity and brood_reserve, add larval mortality/respiration, cap O2, fix settled counter"
```

---

### Task 4: Trochus Depth Sensing, Rock-Face Water Layer, Glass Crawling & Rule Fixes

**Files:**
- Modify: `crates/reef-core/src/animal/senses.rs` (`sense_forager` `Front → Depth::Face` lookup)
- Modify: `crates/reef-core/src/animal/crawl.rs` (`f.blocked` excludes depth crossings, glass axis-aligned edge sliding)
- Modify: `crates/reef-core/src/animal/rule.rs` (compare frontward vs backward depth food; relax bare-glass leave threshold)
- Modify: `crates/reef-core/src/world.rs` (`forager_body` and `swarm_turn` use `Layer3::Front` when `a.on_face`)

**Interfaces:**
- Consumes: `Grid::face_of`, `Depth::Face`, `CrawlMoved`.
- Produces:
  - `sense_forager` reads `Depth::Face` when looking backward from `Layer3::Front` into a `CellKind::Rock` cell.
  - `crawl_forager` sets `f.blocked = false` whenever depth (`layer`, `on_glass`, `on_face`) changed on that step, and tries `[(px, py), (px, y0), (x0, py)]` on glass.

- [ ] **Step 1: Write failing unit tests in `animal/senses.rs`, `animal/crawl.rs`, and `animal/rule.rs`**

```rust
#[test]
fn front_layer_forager_tastes_rock_face_not_back_slot() {
    // Put rich film in grid.face_of(slot) and 0 in grid.slot(ex, ey);
    // sense_forager from Layer3::Front reports SIN_FOOD_BACK > 0.
}

#[test]
fn depth_crossing_does_not_flag_blocked_and_glass_crawling_slides_along_edge() {
    // Crossing onto glass keeps (x,y) unchanged and leaves f.blocked == false, blocked_steps == 0.
    // Diagonal crawl into glass sand boundary slides along x or y instead of blocking.
}

#[test]
fn trochus_rule_prefers_richer_depth_direction_and_leaves_near_bare_glass() {
    // When FOOD_BACK > FOOD_FRONT > FOOD_HERE + cross_gain, o[SOUT_CROSS] < 0.5 (crosses backward).
    // On glass with FOOD_HERE = 0.001 and since_meal = 8h, snail crosses off glass.
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p reef-core --release animal::senses:: animal::crawl:: animal::rule::`
Expected: FAIL.

- [ ] **Step 3: Implement depth-taste, rock-face water parity, glass sliding, `blocked` fix, and rule improvements**
  - In `senses.rs:655-660`: when `Depth::Layer(Layer3::Front)`, if `w.grid.kind(ex, ey) == CellKind::Rock`, set `back = Some(Depth::Face)`, else `Some(Depth::Layer(Layer3::Rock))`.
  - In `world.rs::forager_body` and `swarm_turn`: use `Layer3::Front` water/plumes whenever `f.on_glass || a.on_face` (foragers) or `a.on_face` (swarm).
  - In `crawl.rs`: try `[(px, py), (px, y0), (x0, py)]` on glass; track `depth_changed = (before_depth != after_depth)` and set `f.blocked = !depth_changed && out[SOUT_SPEED] > 0.1 && (after.0, after.1) == (before.0, before.1)`.
  - In `rule.rs:202-210`: pick front vs back by comparing `front_gain` vs `back_gain`; leave bare glass when `x[SIN_FOOD] < 0.01 && x[SIN_MEAL] >= 0.25` (6 h of 24 h scale).

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p reef-core --release animal::`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef-core/src/animal/senses.rs crates/reef-core/src/animal/crawl.rs crates/reef-core/src/animal/rule.rs crates/reef-core/src/world.rs
git commit -m "fix(trochus): fix front-to-face tasting, rock-face water layer, glass sliding, depth-cross blocked flag, and rule depth choice"
```

---

### Task 5: Sexual `tisbe` Mating

**Files:**
- Modify: `crates/reef-core/src/animal/mod.rs` (move `pub female: bool` onto `Animal`, add `pub mated_broods: u8`, remove `Forager::female`)
- Modify: `crates/reef-core/src/animal/species.rs` (`AnimalBody::female_share: f64`)
- Modify: `crates/reef-core/animals/tisbe/species.toml` (`female_share = 0.5`, `brood_size = 45.0`, `reserve_max = 0.65`, `brood_reserve = 0.55`, `breed_reserve` dial min/start/max `0.55..0.65`)
- Modify: `crates/reef-core/animals/trochus/species.toml` (`body.female_share = 0.5`, keep `spawn.female_share` in sync or read from `body`)
- Modify: `crates/reef-core/src/animal/breed.rs` (require `a.female && a.mated_broods > 0`, decrement on brood release, assign deterministic sex to newborns)
- Modify: `crates/reef-core/src/animal/pool.rs` (scale pool breeding by `female_share * adult.n / (adult.n + 1.0)`)
- Modify: `crates/reef-core/src/world.rs` (`mate_swarm()` in `swarm_turn`, assign deterministic sex on `seed_copepods` & `pool::release`, update `f.female` → `f.a.female` across codebase)

**Interfaces:**
- Consumes: `Rng`, `Animal::stage`, `StageDef::breeds`.
- Produces:
  - `Animal::female: bool`, `Animal::mated_broods: u8` (`SPERMATOPHORE_BROODS: u8 = 4`).
  - `pub fn mate_swarm(defs: &[AnimalDef], list: &mut [Animal])` (spatial hash by `(layer, fx, fy)`, grants `mated_broods = 4` to any breeding adult female sharing a 3×3 fine neighborhood with a breeding adult male of the same species).

- [ ] **Step 1: Write failing unit tests in `animal/breed.rs` and `animal/pool.rs`**

```rust
#[test]
fn unmated_or_male_tisbe_cannot_brood_while_mated_female_broods_four_times() {
    // Male with full reserve never starts a brood.
    // Unmated female (mated_broods = 0) never starts a brood.
    // After mate_swarm() with an adjacent adult male, female has mated_broods = 4,
    // produces 4 broods of ~45 eggs, then requires re-mating.
}

#[test]
fn solitary_pool_copepod_does_not_clone_at_full_rate() {
    // Pool breeding rate scales by female_share * adult.n / (adult.n + 1.0);
    // at adult.n == 0.0 breeding is 0, at large adult.n it approaches female_share * brood_size.
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p reef-core --release animal::breed:: animal::pool::`
Expected: FAIL.

- [ ] **Step 3: Implement sexual `tisbe` mating across `Animal`, `breed.rs`, `pool.rs`, and `world.rs`**
  - Move `female` onto `Animal`, add `mated_broods: u8`, update all `f.female` references to `f.a.female` (in `spawn.rs`, `world.rs`, `serve/living.rs`, `serve/inspect.rs`, `save/`).
  - Add `female_share` to `AnimalBody` (`0.5` for both species).
  - Implement O(N) spatial-cell `mate_swarm()` in `animal/breed.rs` called once per coral step (1 min) in `swarm_turn`.
  - Update `tisbe/species.toml` brood parameters (`brood_size = 45.0`, `reserve_max = 0.65`, `brood_reserve = 0.55`, `breed_reserve` dial range `0.55..0.65`).

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p reef-core --release animal::`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef-core/src/animal/ crates/reef-core/src/world.rs crates/reef-core/animals/ crates/reef/src/serve/
git commit -m "feat(tisbe): add sexual mating with spermatophore storage and sexed Animal model"
```

---

### Task 6: `tisbe` Pool Hygiene, Multi-Step Advection & Predation Symmetry

**Files:**
- Modify: `crates/reef-core/src/animal/motion.rs` (per-sub-step `current_of` resampling, max step `0.5` fine cell, wall-sliding for swimmers)
- Modify: `crates/reef-core/src/animal/pool.rs` (named/rule-safe dial lookup, clamp release age `<= lifespan_days`, size-scaled `graze_slot_as`, gradual young starvation instead of instant wipeout)
- Modify: `crates/reef-core/src/animal/senses.rs` (3×3 cardinal+diagonal coral touch check matching `catch_animals`)
- Modify: `crates/reef-core/src/world.rs` (rule-safe `night_light` dial lookup in `sync_pools`, `catch_animals` uses `Layer::Front` when `a.on_face`)

**Interfaces:**
- Consumes: `current_of`, `intake_scale`, `AnimalDef::dial_index(&self, name: &str) -> Option<usize>`.
- Produces:
  - `AnimalDef::dial_value(&self, dials: &Dials, name: &str, fallback: f32) -> f32`.
  - Swimmer advection sub-stepping with step length `<= 0.5` fine cell and `[(px, py), (px, y0), (x0, py)]` sliding.
  - Exact 3×3 neighborhood symmetry between `sense_rule` (`SIN_TOUCH_CORAL`) and `world.rs::catch_animals`.

- [ ] **Step 1: Write failing unit tests in `animal/motion.rs`, `animal/pool.rs`, `animal/senses.rs`, and `world.rs`**

```rust
#[test]
fn high_flow_swimmer_resamples_current_slides_along_wall_and_never_tunnels_thin_coral() {
    // At 0.4 m/s across a 1-cell coral barrier, swimmer stops or slides cleanly without crossing it.
}

#[test]
fn released_pool_adult_never_exceeds_lifespan_and_starving_pool_young_decay_gradually() {
    // 1000 releases all have age_s <= lifespan_days * 86400.0.
    // A pool with young.c < 0.5 * c_egg * n loses only a starvation fraction per step, not 100% instantly.
}

#[test]
fn diagonal_coral_is_sensed_and_on_face_uses_front_layer_corals() {
    // Copepod diagonally adjacent to CORAL reads SIN_TOUCH_CORAL > 0.
    // Copepod with on_face == true is caught by Layer::Front coral, not buried Layer::Rock coral.
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p reef-core --release animal::motion:: animal::pool:: animal::senses::`
Expected: FAIL.

- [ ] **Step 3: Implement advection resampling/sliding, pool fixes, and predation/sense symmetry**
  - In `motion.rs`: iterate sub-steps of length `<= 0.5` fine cell (recomputing `current_of` at `(x, y)` each sub-step, with safety cap `4000` sub-steps) and try `[(nx, ny), (nx, y), (x, ny)]` for swimmers.
  - In `pool.rs`: scale `graze_slot_as` by `intake_scale(mean_c, def.body.c_adult)`; clamp released adult `age_s` to `[young_days, lifespan_days] * 86_400.0`; replace `if p.young.c < 0.5 * c_egg * n` wipeout with `starve_days` exponential mortality (returning lysed C/N/P to `Pom`).
  - Add `AnimalDef::dial_value` and use it in `pool.rs` (`"breed_reserve"`) and `world.rs` (`"night_light"`).
  - In `senses.rs`: extend `SIN_TOUCH_CORAL` check to all 8 neighbors + self (3×3), matching `world.rs::catch_animals`; in `catch_animals`, select `Layer::Front` when `a.on_face`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p reef-core --release animal:: world::tests`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef-core/src/animal/motion.rs crates/reef-core/src/animal/pool.rs crates/reef-core/src/animal/senses.rs crates/reef-core/src/animal/species.rs crates/reef-core/src/world.rs
git commit -m "fix(tisbe): resample current and slide swimmers, harden pools, and align diagonal/face coral sensing with predation"
```

---

### Task 7: Coral Chemistry (`Alk` Demand), Xenia Pulsing/Optics, Cold Limits & Dead Params

**Files:**
- Modify: `crates/reef-core/src/coral/species.rs` (`Body::temp_min`, remove dead `k_tan`, `k_no3`, `k_po4`)
- Modify: `crates/reef-core/src/params.rs` & `crates/reef-core/params/default.toml` (remove dead `scatter_reach`)
- Modify: `crates/reef-core/species/pocillopora_damicornis/species.toml` & `crates/reef-core/species/pulsing_xenia/species.toml` (add `temp_min = 18.0`, remove `k_tan`/`k_no3`/`k_po4`)
- Modify: `crates/reef-core/src/coral/body.rs` (`Field::Alk` in `Demand` & `budget`, `ext`-scaled pulsing stir & cost, crown `face` capped to horizontal column area, Q10 on symbionts, cold stress below `temp_min`, `ext_floor` on `dom_uptake`, `screen` host density cap)
- Modify: `crates/reef-core/src/coral/soft.rs` (`crown_areas` sums overlapping stalk far ends)

**Interfaces:**
- Consumes: `CALCIFY`, `FINE_M`, `Colony::depth_m`.
- Produces:
  - `coral::body::Body::temp_min: f64` (`18.0 °C`).
  - `coral::body::CellEnv::column_area_m2: f64` (`FINE_M * colony.depth_m`), capping light-interception `face` to `face.min(env.column_area_m2)`.
  - `Demand::fields[Field::Alk]` populated with `2.0 * calc_mol` and `alk_share` included in `budget()` calcification cap.

- [ ] **Step 1: Write failing unit tests in `coral/body.rs` and `coral/soft.rs`**

```rust
#[test]
fn coral_calcification_respects_alk_demand_and_never_drives_alk_negative() {
    // prepare() sets bound.fields[Alk] == 2.0 * calc_mol; budget() at low Alk caps calc so Alk >= 0.
}

#[test]
fn retracted_xenia_does_not_stir_water_or_pay_full_pulse_cost() {
    // At ext = 0.05 and pulse = 1.0, stir <= 1.0 + pulse_gain * 0.05 and pulse cost scales by e.
}

#[test]
fn xenia_crown_light_interception_is_capped_at_column_horizontal_area() {
    // Crown cell with area + crown_m2 = 9.35e-4 on a 9e-5 m2 column intercepts at most par * 9e-5 photons.
}

#[test]
fn overlapping_xenia_stalk_crowns_sum_instead_of_dropping() {
    // Two stalks with identical far_end() contribute 2x single-stalk crown area to that cell.
}

#[test]
fn corals_suffer_cold_stress_below_temp_min_and_symbionts_scale_with_q10() {
    // At 12 C (< temp_min 18 C), coral accumulates stress > 0 and pmax/maint_sym are lower than at 25 C.
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p reef-core --release coral::body:: coral::soft::`
Expected: FAIL.

- [ ] **Step 3: Implement coral chemistry, optics, temperature, DOM `ext_floor`, and dead-parameter cleanup**
  - Add `bound.fields[Field::Alk as usize] += 2.0 * calc_mol` in `prepare()` and cap calcification by `dic_share.min(ca_share).min(alk_share)` in `budget()`.
  - Scale `stir = 1.0 + so.pulse_gain * pulse * e` and `pulse_cost_c = so.pulse_cost * crown_m2 * pulse * e * dt_s`.
  - Add `column_area_m2` to `coral::body::CellEnv` (`FINE_M * colony.depth_m`) and compute `let face = (a / b.area_factor).min(env.column_area_m2);`.
  - Change `soft.rs::crown_areas` to accumulate `out[k] += ...` across all stalks matching each far-end cell.
  - Add `temp_min` (`18.0`) to `coral::species::Body`, compute `cold_stress = (b.temp_min - env.temp_c).max(0.0) * b.heat_k`, scale `maint_sym`, `pmax`, `sym_growth_max` by `q10`, apply `e` (with `ext_floor`) to `dom_uptake`, cap `screen` host density at `b.host_c_m2`, and remove `k_tan`, `k_no3`, `k_po4`, and `scatter_reach`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p reef-core --release coral::`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef-core/src/coral/ crates/reef-core/src/params.rs crates/reef-core/params/default.toml crates/reef-core/species/ crates/reef-core/src/world.rs
git commit -m "fix(coral): add Alk demand, scale pulsing by ext, cap Xenia crown light, add cold stress and Q10, remove dead params"
```

---

### Task 8: Coral Bare-Skeleton Fix, Attack/Predation Fixes, `CoralRule` & `Needs`

**Files:**
- Modify: `crates/reef-core/src/coral/skeleton.rs` (seed `host_c` from reserve/buried tissue before `sym_c`; cap buried-cell transfer at `host_c_m2 * area` with excess to `colony.reserve_c`)
- Modify: `crates/reef-core/src/coral/soft.rs` (ensure new stalk cells have `host_c > 0` before `sym_c`)
- Modify: `crates/reef-core/species/pulsing_xenia/species.toml` (`reach_cells = 0.0`, `attack_rate = 0.0`, `attack_cost = 0.0`, `pulse_dark.start = 0.05`)
- Modify: `crates/reef-core/src/coral/brain.rs` (skip `host_c == 0` interior cells in `sense` and `foreign`/`contacts`)
- Modify: `crates/reef-core/src/coral/rule.rs` (zero `COUT_PULSE` when touched/stressed; clamp `COUT_MUCUS` to `[0, 1]` and `0` when starving; expel only above `bleach_at`)
- Modify: `crates/reef-core/src/coral/needs.rs` (derive `feeds_on` dynamically from `catch_copepods`, `dom_uptake_m_per_day`, `clearance`)
- Modify: `crates/reef-core/src/world.rs` (gate attacks on `host_c > 0 && ext > 0.05`, additive attack cap `<= 1.0/day`, preserve `sym_remnant`, fix larval predation using `catch_copepods` without `drifting > 0` gate, increment `species_today_mut(c.species).caught`)

**Interfaces:**
- Consumes: `Colony::reserve_c`, `Body::sym_remnant`, `Body::catch_copepods`.
- Produces:
  - Invariant: no coral cell ever has `host_c == 0.0 && sym_c > 0.0`.
  - `pulsing_xenia` cannot attack (`attack_rate == 0.0`).
  - Coral larval predation works even when `drifting == 0.0` and books `species_today.caught`.

- [ ] **Step 1: Write failing unit tests in `coral/skeleton.rs`, `coral/rule.rs`, `coral/needs.rs`, and `world.rs`**

```rust
#[test]
fn new_rim_cells_never_have_symbionts_without_host_and_never_pile_above_full_host() {
    // Growing a branch leaves 0 cells with host_c == 0 && sym_c > 0, and every cell has
    // host_c <= host_c_m2 * area + 1e-12 with exact carbon conservation.
}

#[test]
fn retracted_or_bare_cells_do_not_attack_xenia_cannot_attack_and_sym_remnant_holds() {
    // Attack with ext = 0 or host_c = 0 deals 0 damage; Xenia attack_rate == 0;
    // heavy multi-patch attack leaves sym_c >= sym_remnant * sym_c_m2 * area.
}

#[test]
fn coral_catches_trochus_larvae_without_drifting_microbes_and_logs_species_caught() {
    // With 0 drifting microbes and competent Trochus larvae, Pocillopora catches larvae
    // via catch_copepods and increments species_today(trochus).caught == today.caught.
}

#[test]
fn xenia_rule_stops_pulsing_when_retracted_and_needs_lists_actual_foods() {
    // CoralRule::Xenia outputs COUT_PULSE == 0 when CIN_TOUCH > 0 or CIN_STRESS >= 0.5.
    // Pocillopora needs.feeds_on includes "copepods"; Xenia includes "dissolved organic matter".
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p reef-core --release coral::skeleton:: coral::rule:: coral::needs::`
Expected: FAIL.

- [ ] **Step 3: Implement bare-skeleton fix, attack/predation fixes, rule fixes, and `needs.rs` diet derivation**
  - In `skeleton.rs`: cap buried-cell transfer to `nearest` at `full_host = sp.body.host_c_m2 * area` (excess C goes to `colony.reserve_c`); for any newly added rim cell still at `host_c == 0.0`, transfer a starter tissue seed (`0.05 * full_host`, capped by `colony.reserve_c`) before seeding proportional `sym_c` (if `host_c` remains `0.0`, seed `0.0` symbionts).
  - In `soft.rs`: verify new stalk cells receive `host_c > 0.0` before `sym_c`.
  - In `world.rs`: gate attacker cells on `cell.host_c > 0.0 && cell.ext > 0.05`; accumulate incoming attack fraction per victim cell additively clamped to `1.0 * dt_d`; floor victim `sym_c` at `sym_remnant * sym_c_m2 * area`.
  - In `world.rs:2862-2893`: compute larval catch share from `catch_copepods * area * ext * dt_s / pool_m3` directly (independent of `drifting > 0.0` and `COUT_FEED`) and increment `species_today_mut(c.species).caught`.
  - Update `pulsing_xenia/species.toml`, `coral/brain.rs`, `coral/rule.rs`, and `coral/needs.rs`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p reef-core --release coral:: world::tests`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef-core/src/coral/ crates/reef-core/species/pulsing_xenia/species.toml crates/reef-core/src/world.rs
git commit -m "fix(coral): eliminate hostless symbiont cells, fix attacks, larval predation, CoralRule, and needs diet"
```

---

### Task 9: Small Pocillopora Recruits & Lunar Brooding Cooldown

**Files:**
- Modify: `crates/reef-core/src/coral/mod.rs` (`Colony::last_spawn_step: u64`, `Colony::set_depth` supporting juvenile `depth_m` growth)
- Modify: `crates/reef-core/src/coral/species.rs` (`Stony::brood_cooldown_days: f64`)
- Modify: `crates/reef-core/species/pocillopora_damicornis/species.toml` (`stony.brood_cooldown_days = 29.5`)
- Modify: `crates/reef-core/src/coral/breed.rs` (1-cell `3 mm` recruit at `depth_m = FINE_M`, cooldown + lunar phase check in `wants_to_spawn`)
- Modify: `crates/reef-core/src/coral/skeleton.rs` (grow juvenile `depth_m` from `FINE_M` toward `depth_min_m` as `skeleton_mol` accretes before branching)
- Modify: `crates/reef-core/src/world.rs` (pass `step` and lunar phase into `spawn_corals` / `wants_to_spawn`)

**Interfaces:**
- Consumes: `lunar_phase` (from `light.rs` / `clock`), `FINE_M = 0.003`.
- Produces:
  - `Colony::last_spawn_step: u64`.
  - `Stony::brood_cooldown_days: f64` (`29.5`).
  - Settled Pocillopora recruits start with `cells.len() == 1` and `depth_m == FINE_M` (`0.003 m`).

- [ ] **Step 1: Write failing unit tests in `coral/breed.rs` and `coral/skeleton.rs`**

```rust
#[test]
fn pocillopora_recruit_starts_as_one_cell_3mm_juvenile_and_deepens_as_it_calcifies() {
    // settle() creates a 1-cell colony with depth_m == FINE_M (0.003), conserving all carbon.
    // As skeleton_mol increases, depth_m grows smoothly toward depth_min_m (0.03) before branching.
}

#[test]
fn pocillopora_respects_lunar_brooding_cooldown() {
    // Immediately after spawning, wants_to_spawn returns false for brood_cooldown_days (29.5 d)
    // even with abundant reserve, and requires the lunar spawn window.
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p reef-core --release coral::breed::`
Expected: FAIL.

- [ ] **Step 3: Implement 1-cell recruits, progressive juvenile `depth_m` growth, and lunar brooding cooldown**
  - Add `last_spawn_step: u64` to `Colony` and `brood_cooldown_days` to `Stony` (`29.5` in `pocillopora_damicornis/species.toml`).
  - Gate `wants_to_spawn` on `(step - colony.last_spawn_step) as f64 * DT_S >= st.brood_cooldown_days * 86_400.0` (or `last_spawn_step == 0`) and lunar window (`lunar_window_open`, same lunar cue convention as Trochus).
  - In `breed::settle`: place a 1-cell recruit at `(rx, ry)` with `depth_m = FINE_M` (`0.003`), taking exact tissue & reserve carbon from parent; set `parent.last_spawn_step = step`.
  - In `skeleton.rs::grow`: if `colony.depth_m < target_depth`, grow `colony.depth_m` proportionally to `skeleton_mol` up to `target_depth` before adding new branch cells.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p reef-core --release coral::breed:: coral::skeleton::`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef-core/src/coral/ crates/reef-core/species/pocillopora_damicornis/species.toml crates/reef-core/src/world.rs
git commit -m "feat(pocillopora): settle 1-cell 3mm juvenile recruits and add lunar brooding cooldown"
```

---

### Task 10: Diatom Silica in Microbial Biomass & Open-Water Micro-Grazers

**Files:**
- Modify: `crates/reef-core/src/strain.rs` (`Strain::pool_si`, `Strain::pore_si`, `Strain::total_si`, `attach_detach_with`, `spread`, `mutate`, `enforce_limits`)
- Modify: `crates/reef-core/src/metabolism.rs` (`Budget::d_biomass_si`, store `si_taken` in biomass, release proportional `Opal` on lysis, update `budget_elements`)
- Modify: `crates/reef-core/src/place.rs` (or wherever `place()` aggregates strain budgets & grazing prey removal — release proportional `Opal` when a micro-grazer eats a `Shell` strain)
- Modify: `crates/reef-core/src/equipment.rs` (export proportional `pool_si` on skimmer & water change into `ledger.exported`)
- Modify: `crates/reef-core/src/world.rs` (apply `d_bio_si`, release proportional `Opal` on animal grazing & coral drift uptake, pass drifting `prey_c` into open-water `CellEnv`, include `strain.total_si()` in `World::inventory()`)

**Interfaces:**
- Consumes: `Ability::Shell`, `Field::Si`, `Field::Opal`, `field_elements(Field::Opal)`.
- Produces:
  - `Strain::pool_si: f64`, `Strain::pore_si: Vec<f64>` (length `n_slots` iff `has(Ability::Shell)`, else empty).
  - `Strain::take_pore_c(&mut self, slot: usize, c: f64) -> f64` (returns proportional frustule Si to release as `Field::Opal`).
  - `Strain::take_pool_c(&mut self, c: f64) -> f64` (returns proportional frustule Si to release as `Field::Opal` or export).
  - `Budget::d_biomass_si: f64`.

- [ ] **Step 1: Write failing unit tests in `metabolism.rs`, `strain.rs`, and `world.rs`**

```rust
#[test]
fn diatom_growth_stores_si_in_biomass_and_lysis_releases_opal() {
    // Growing a Shell strain decreases Field::Si, increases d_biomass_si, and leaves Field::Opal == 0.
    // Starving/lysing a Shell strain with si_per_c > 0 decreases d_biomass_si and adds to Field::Opal.
    // budget_elements() balances C, N, P, O, Si to < 1e-12.
}

#[test]
fn grazing_skimming_and_enforce_limits_conserve_diatom_silica() {
    // Animal grazing, coral drift uptake, micro-grazer predation, skimmer export, and enforce_limits
    // on a Shell strain conserve Si and O in World::inventory() + Ledger to < 1e-12.
}

#[test]
fn pelagic_micro_grazer_eats_drifting_bacteria_in_open_water() {
    // In open water with drifting AerobicHet and Graze strains, Graze strain consumes pool_c prey > 0.
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p reef-core --release metabolism:: strain::`
Expected: FAIL.

- [ ] **Step 3: Implement `Strain` biomass Si tracking across all transfer/removal paths and open-water `prey_c`**
  - Add `pool_si` and `pore_si` to `Strain` (allocated only for `has(Ability::Shell)`) with helper methods `take_pore_c`, `take_pool_c`, `si_ratio_at`, `total_si`.
  - Update `metabolism.rs`: pass current biomass `si_per_c` ratio into `budget_from`; put `si_taken` into `d_biomass_si` instead of `Field::Opal`; on lysis release `lysed * current_si_per_c` into `Field::Opal` and subtract from `d_biomass_si`.
  - Update `attach_detach_with`, `spread`, `mutate`, `enforce_limits`, `place()`, `equipment.rs` (skimmer + water change), `world.rs` (animal grazing, coral drift uptake, `World::inventory()`), and open-water `CellEnv::prey_c`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p reef-core --release metabolism:: strain:: world::tests`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef-core/src/strain.rs crates/reef-core/src/metabolism.rs crates/reef-core/src/equipment.rs crates/reef-core/src/world.rs crates/reef-core/src/
git commit -m "feat(microbe): store diatom silica in biomass releasing Opal on death/grazing and enable open-water micro-grazing"
```

---

### Task 11: Save Format `v21 → v22` Migration & Production Tank Healing

**Files:**
- Create: `crates/reef-core/src/save/v21.rs` (format-21 deserialization structs + `upgrade()` to format-22 `World`)
- Modify: `crates/reef-core/src/save/mod.rs` (`VERSION = 22`, wire `v21` into `load()` chain, update version doc comment)
- Modify: `crates/reef-core/src/save/v20.rs` (and earlier chained upgraders if they construct `v21` types)

**Interfaces:**
- Consumes: `save::v20::upgrade`, `built_in_animals`, `built_in_species`, `shell_elements`.
- Produces:
  - `save::VERSION = 22`.
  - `save::v21::upgrade(old: V21World) -> World`:
    1. Strips doubled `def.scent` from every `Animal::signature` and `Cohort::signature`.
    2. Resets bogus accumulated `harm` to `0.0` across `animals.list`, `animals.foragers`, and `animals.pools`.
    3. Moves `Forager::female` → `Animal::female`, draws deterministic `female` for `tisbe`, sets `mated_broods = 4` for existing adult females.
    4. Initializes `Forager::shell_mol = f.a.c * def.body.shell_mol_per_c` (booking `shell_elements(shell_mol)` into `ledger.imported`) and `Animals::shells = Vec::new()`.
    5. Heals hostless bare-skeleton coral cells (`host_c == 0.0 && sym_c > 0.0`) by transferring their `sym_c` into `colony.reserve_c` (zeroing `cell.sym_c` — exact C/N/P conservation).
    6. Sets `Colony::last_spawn_step = 0`, `Strain::pool_si = 0.0`, `Strain::pore_si = vec![0.0; n_slots]` (for `Shell` strains, empty otherwise).
    7. Refreshes species defs & params (drops dead `k_tan`/`k_no3`/`k_po4`/`scatter_reach`, adds `stress_floor`, `shell_mol_per_c`, `female_share`, `larva_mort_per_day`, `larva_resp_mult`, `temp_min`, `brood_cooldown_days`).

- [ ] **Step 1: Write failing unit tests in `save/mod.rs` (and `save/v21.rs`)**

```rust
#[test]
fn v21_to_v22_migration_heals_scent_harm_bare_sym_and_conserves_all_elements() {
    // Build a format-21 save containing:
    // - Tisbe with doubled signature (def.scent + 0.01) and harm = 0.08
    // - Trochus with harm = 0.05 and female = true
    // - Pocillopora with a bare_sym cell (host_c = 0.0, sym_c = 1e-4)
    // - Diatom strain with Ability::Shell
    // Load through v21 -> v22 and assert:
    // - tisbe signature == [0.01, ...], harm == 0.0, mated_broods set on adult females
    // - trochus shell_mol == c * 10.5, harm == 0.0
    // - bare_sym cell has sym_c == 0.0 and colony.reserve_c increased by 1e-4
    // - World::inventory() + Ledger matches pre-migration elements (rel_diff < 1e-9).
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p reef-core --release save::`
Expected: FAIL.

- [ ] **Step 3: Implement `crates/reef-core/src/save/v21.rs` and wire `VERSION = 22` in `save/mod.rs`**
  - Keep `v9..v20` decoding into `v21` types cleanly so format-20 production exports (like `reef-2026-12-10-day79.reef`) upgrade automatically via `v20 → v21 → v22`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p reef-core --release save::`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef-core/src/save/
git commit -m "feat(save): bump format v21 -> v22 with migration healing scent, harm, bare-skeleton cells, shells, sex, and diatom Si"
```

---

### Task 12: Server, Inspector, UI & Documentation Fixes

**Files:**
- Modify: `crates/reef/src/serve/living.rs` (`brooding` for swarm vs `resting` for foragers; expose `shells` count/summary)
- Modify: `crates/reef/src/serve/inspect.rs` (`brooding` vs `resting`; `layer("animals")` multiplies by `represents` and adds `animals.pools` heads per cell)
- Modify: `crates/reef/src/serve/animals.rs` (expose `shells` array for rendering empty Trochus shells)
- Modify: `crates/reef/src/serve/maintenance.rs` (`feeding_groups` includes `animals.foragers` weighted by `feed_share`)
- Modify: `crates/reef/src/serve/wire.rs` & `crates/reef/client-tests/*.test.mjs` (update fixtures for `resting` / `shells` / `animals` layer if needed)
- Modify: `crates/reef-core/species/pocillopora_damicornis/sheet.toml` (add `"brown"` morph)
- Modify: `crates/reef-core/species/pulsing_xenia/species.toml` (fix stale `clearance` comment claiming DOM uptake isn't simulated)
- Modify: `crates/reef-core/animals/trochus/sheet.toml` (document broadcast spawning, lunar cue, planktonic larvae, CaCO3 shell)
- Modify: `docs/params-changelog.md` (record all parameter and format-22 changes with rationale and date)

**Interfaces:**
- Consumes: `Animals::shells`, `Animals::pools`, `Animals::represented`, `AnimalDef::plan`.
- Produces:
  - `living.rs` & `inspect.rs`: `brooding: bool` (`plan == Swarm && brood_s > 0`), `resting: bool` (`plan == Forager && brood_s > 0`).
  - `inspect.rs::layer("animals")`: per-cell count includes `list` (`× represents`), `foragers` (`× represents`), and `pools` (`heads().round()` / summed per cell).

- [ ] **Step 1: Write failing unit tests in `serve/living.rs`, `serve/inspect.rs`, and `serve/maintenance.rs`**

```rust
#[test]
fn resting_male_trochus_reports_resting_true_and_brooding_false() {
    // Male trochus with brood_s > 0 has brooding == false, resting == true in living and inspect.
}

#[test]
fn inspect_animals_layer_includes_represents_and_hidden_pools() {
    // Tank with 10 free-living Tisbe and 500 pooled Tisbe reports sum(cells) == 510 in layer("animals").
}

#[test]
fn feeding_groups_includes_fed_foragers() {
    // A forager species with feed_share > 0 contributes to feeding_groups().
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p reef --release serve::`
Expected: FAIL.

- [ ] **Step 3: Implement server/inspector/UI fixes and update sheets & `docs/params-changelog.md`**
  - Update `living.rs`, `inspect.rs`, `animals.rs`, `maintenance.rs`, and client tests.
  - Update `pocillopora_damicornis/sheet.toml`, `pulsing_xenia/species.toml`, `trochus/sheet.toml`, and `docs/params-changelog.md`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p reef --release` and `node --test crates/reef/client-tests/*.test.mjs`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef/ crates/reef-core/species/ crates/reef-core/animals/ docs/params-changelog.md
git commit -m "fix(serve,docs): separate brooding/resting, include pools in animal layer and foragers in feeding, update sheets and changelog"
```

---

### Task 13: Full Release Suite & Production Export Verification

**Files:**
- No code changes (verification gate only)

**Interfaces:**
- Consumes: All changes from Tasks 1–12 and `/home/user01/Downloads/reef-2026-12-10-day79.reef`.
- Produces: Verified passing release test suites, client tests, and clean prod-tank migration/stepping check.

- [ ] **Step 1: Run full `reef-core` and `reef` release test suites and check runtime (< 8 min)**

Run:
```bash
time cargo test -p reef-core --release
time cargo test -p reef --release
```
Expected: All tests PASS, combined wall time `< 8` minutes (`CLAUDE.md`).

- [ ] **Step 2: Run client tests and clippy check**

Run:
```bash
node --test crates/reef/client-tests/*.test.mjs
cargo clippy --workspace --all-targets --release
```
Expected: All client tests PASS; zero new clippy warnings.

- [ ] **Step 3: Verify prod export (`reef-2026-12-10-day79.reef`) loads cleanly via `v20 → v21 → v22`**

Run `reef info` and a short in-memory diagnostic on a copy of `reef-2026-12-10-day79.reef`:
- `bare_sym` cells == `0` (all 43 healed into `reserve_c`).
- All Tisbe `harm == 0.0` on load and remain `0.0` after 100 steps in `TAN = 6.73 µmol/L`.
- Newly added Trochus keep `harm == 0.0` over 100 steps, grow `shell_mol` when fed, drop `EmptyShell` on death, and have zero-mean `signature`.
- `inspect::layer("animals")` reports all ~235,764 Tisbe heads (including pooled heads).
- Exact conservation (`World::inventory()` + `Ledger`) holds across migration and stepping (`rel_diff < 1e-9`).
