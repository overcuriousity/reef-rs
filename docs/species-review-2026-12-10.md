# Species Implementation Review (2026-12-10)

Audit of all implemented species in `reef-rs` (`pocillopora_damicornis`, `pulsing_xenia`, `tisbe`, `trochus`, and the 8 microbial seed groups) for bugs, cross-subsystem inconsistencies, and biological realism issues.

---

## 1. High-Impact Bugs

### Shared Animal Framework (`tisbe` & `trochus`)

1. **Zero-threshold TAN/NO2 stress permanently disables healing and freezes/kills long-lived snails**
   - `crates/reef-core/src/animal/body.rs:167-173` computes `tan_stress = (tan / tan_tol).clamp(0, 1)` and `no2_stress = (no2 / no2_tol).clamp(0, 1)` with no safe baseline threshold, and skips healing whenever `stress > 0.0` (`let heal = if stress > 0.0 { 0.0 } else { b.heal_per_day * harm * dt_d };`).
   - Because any living tank always has non-zero trace TAN and NO2 (`> 0.0`), `heal` is permanently `0.0` and `harm` grows monotonically forever.
   - For `trochus` (`lifespan_days = 5479`), even pristine reef water (`TAN = 0.001 mol/m³` or `NO2 = 0.0005 mol/m³`) drives `harm >= 0.1` within months, triggering `crates/reef-core/src/animal/rule.rs:212-215` (`if x[SIN_HARM] >= 0.1 { o[SOUT_SPEED] = 0.0; o[SOUT_CROSS] = 0.5; }`), permanently paralyzing the snail and killing it via `hazard += harm_now`.

2. **Juvenile grazing and clearance rates do not scale with body size**
   - `crates/reef-core/src/animal/body.rs:305` (`graze_slot_as`), `:344`, and `:360` (`intake`) use full adult `def.body.graze_rate` and `def.body.clearance` regardless of `g.c`.
   - A newly settled 0.2 mm `trochus` (`c = c_egg = 7.2e-9 mol C/head`, 0.00036% of `c_adult = 2.0e-3`) grazes at 100% adult rate (`2.8e-9 mol C/head/s`, ~23× its own body mass per minute). Because `reserve_max * c` is tiny, `>99%` of grazed biofilm overflows immediately (`body.rs:158-162`) into `DomLC`, `TAN`, and `PO4`. Newly hatched `tisbe` nauplii (`1.15%` of `c_adult`) do the same.

3. **Double-counting of `def.scent` in `Animal::signature`**
   - `ScentMap::build` (`crates/reef-core/src/animal/senses.rs:95`) computes `own[k] = species[k] + a.signature[k]` (treating `signature` as a zero-mean individual offset).
   - However, `seed_rock_trochus` (`world.rs:1038`), `buy_forager` (`world.rs:1571`), `pool::release` (`pool.rs:381`), and `Forager::of` (`animal/mod.rs:272`) initialize `signature` to `def.scent[i] + noise`, emitting `2 * def.scent + noise`.

### `trochus`

4. **`brood_reserve` (0.15) is lower than actual female spawning cost (0.18), causing immediate starvation on spawn**
   - `crates/reef-core/animals/trochus/species.toml:116-117` sets `brood_size = 25000` (50,000 halved for 50% females) and `brood_reserve = 0.15`.
   - `crates/reef-core/src/animal/spawn.rs:34-41` un-halves `brood_size` (`full = represents * brood_size / female_share` = 50,000 real eggs per female), costing `50_000 * 7.2e-9 = 3.6e-4 mol C = 0.18 * c_adult` per head.
   - Because `0.18 > 0.15` (the TOML comment mistakenly calculated 25,000 eggs = ~0.09), a female spawning near threshold drains her reserve to `0.0` and immediately enters starvation.

5. **5 mm juvenile Trochus (2% of adult mass) begins broadcast-spawning at day 90**
   - `crates/reef-core/animals/trochus/species.toml:147-157` ends `stage 0` ("young") at `days = 90` with `c_share = 0.02` (~5 mm).
   - At day 90 it enters `stage 1` ("adult", `breeds = true`), and `spawn.rs:28` only checks `f.a.reserve >= b.brood_reserve * f.a.c`. A 5 mm juvenile therefore dumps its entire reserve spawning every 30 days instead of growing to maturity (~2–4 cm / 1–2 yr).

6. **Wrong depth-taste slot when Trochus is in `Layer3::Front`**
   - In `crates/reef-core/src/animal/senses.rs:655-660`, from `Depth::Layer(Layer3::Front)`, `back` is set to `Some(Depth::Layer(Layer3::Rock))`.
   - Where `Layer3::Rock` is `CellKind::Rock`, `food_at` reads `Spot::Solid` -> `grid.slot(ex, ey)` (the unlit back rock pore slot) instead of `Depth::Face` (`grid.face_of`), even though `motion::landing` places a snail crossing backward onto `Depth::Face`.

7. **Depth crossings falsely trigger `blocked`, and glass crawling cannot slide along edges**
   - `crates/reef-core/src/animal/crawl.rs:154` sets `f.blocked = out[SOUT_SPEED] > 0.1 && (after.0, after.1) == (before.0, before.1)`. Every depth crossing (glass ↔ front ↔ rock face) keeps `(x, y)` unchanged, falsely flagging `blocked = true`, incrementing `blocked_steps`, and forcing a 90° turn on the next step.
   - Glass crawling (`crawl.rs:106-112`) does not try axis-aligned slides `(px, y0)` / `(x0, py)` like rock crawling (`motion.rs:236`), so diagonal crawling into sand/coral edges immediately stalls and drops off after 12 steps.
   - `animal/rule.rs:202-209` always prefers crossing frontward over backward if both beat `cross_gain` (even when backward food is much higher), and only leaves bare glass when `FOOD_HERE <= 0.0` (exact zero) *and* 24 h have elapsed without a meal.

8. **`water.today.settled` massively double-counts larvae at `max_foragers`**
   - `crates/reef-core/src/animal/larvae.rs:60` increments `water.today.settled += settle` every minute. When `place_settler` fails (e.g. tank at `max_foragers`), `world.rs:2243-2246` moves those larvae from `c.settled` back into `c.larvae`, so they repeatedly settle and re-increment `water.today.settled` every minute for up to 6.5 days, diverging from `species_today.settled`.

### Corals (`pocillopora_damicornis` & `pulsing_xenia`)

9. **Alkalinity (`Field::Alk`) is missing from coral `Demand`, allowing negative alkalinity**
   - `CALCIFY` (`crates/reef-core/src/reactions.rs:139`) consumes `Ca: -1, Dic: -1, Alk: -2`.
   - `coral/body.rs:295-296, 667-676` populates `bound.fields[Dic]` and `bound.fields[Ca]` and caps calcification by `dic_share.min(ca_share)`, never `Field::Alk`. At low alkalinity, calcification can drive `Field::Alk` negative.

10. **Xenia pulses while fully retracted, stressed, or in total darkness**
    - `crates/reef-core/species/pulsing_xenia/species.toml:46` sets `pulse_dark.start = 0.95`, contradicting `pulsing_xenia/sheet.toml:7` (*"pulsing lifts its photosynthesis under the lamp and only costs in the dark"*).
    - `CoralRule::Xenia` (`coral/rule.rs:52-54`) leaves `COUT_PULSE = 0.95` even when `CIN_TOUCH > 0` or `CIN_STRESS >= 0.5` (polyps retracted to `0.05`).
    - `coral/body.rs:232-238` computes `stir = 1 + pulse_gain * pulse` and `pulse_cost` without multiplying by polyp extension `e`, so retracted polyps still stir water 6.8× and pay full pulsing cost.

11. **Xenia crown light-interception inflation (~6–7× incident photons)**
    - For Xenia crown cells, `world.rs:2129` sets `env.area_m2 = area + crown_m2` where `crown_m2 = polyps * polyp_area_m2 / width` (up to `8e-4 m²`, ~6× `area`).
    - `coral/body.rs:244-251` computes `face = a / b.area_factor` (~`6.2e-4 m²` on a `9e-5 m²` cell) and multiplies `par_used * face`, allowing a crown cell to intercept ~7× more photons than physically fall on its column.
    - Also in `coral/soft.rs:77`, `crown_areas` uses `.find()` on `(x, y)` — if two stalks' far ends overlap on a cell, the second stalk's crown area is dropped.

12. **Newly grown coral rim/stalk cells hold active symbionts on bare skeleton (`host_c == 0, sym_c > 0`)**
    - `coral/skeleton.rs:168-191` and `coral/soft.rs:516-519` seed `sym_c > 0` onto newly added cells with `host_c == 0.0`.
    - Those cells photosynthesize at full `pmax * sym_c` with zero host tissue and zero host-pigment screening, report `CIN_SYMBIONTS = 0.0`, and are excluded from `Corals::n_patches()` (`coral/mod.rs:465`) and `serve/corals.rs` `FLAG_PATCH` (`host_c > 0.0`).
    - In `skeleton.rs:173-189`, multiple buried interior cells dumping tissue onto the same `nearest` rim cell can pile up 2–3× full `host_c`/`sym_c` on one cell while leaving adjacent rim cells bare.

---

## 2. Medium Bugs & Cross-Subsystem Inconsistencies

### Animals & World
- **Water-layer mismatch on the rock face**: `sense_forager` (`senses.rs:634`) reads water/plumes from `Layer3::Front` when `f.on_glass || a.on_face`, whereas `forager_body` (`world.rs:2570`) only checks `if f.on_glass`, and `swarm_turn` (`world.rs:2405`) always uses `a.layer`. Animals on `on_face` sense front water but breathe rock-layer plumes.
- **Asymmetric coral predation vs escape sense for `tisbe`**: `catch_animals` (`world.rs:3075`) checks a 3×3 neighborhood (8 neighbors, including diagonals), while `sense_rule` (`senses.rs:537`) only checks 4 cardinal neighbors. Diagonally adjacent copepods read `SIN_TOUCH_CORAL == 0` and never jump away, yet are eaten. For `a.on_face == true`, `a.layer` is `Layer3::Rock`, so `catch_animals` checks rock-layer corals rather than front-layer corals in front of the rock face.
- **Uncapped O2 draw in `water_turn` and unpooled `o2_share`**: `world.rs:2224-2226` subtracts larval `burnt_c` from `self.pool[O2]` with no O2 availability check (can drive `O2` negative in hypoxic water). Swarm, pools, and foragers (`world.rs:838, 2393, 2527`) cap O2 independently at `uptake_share` (0.25) sequentially rather than jointly.
- **Straight-line single-sample advection & non-sliding swimming**: `move_animal` (`motion.rs:204-236`) samples `current_of` once at `(x0, y0)` for the full 10 s step (2.5–3.5 m at 0.25–0.35 m/s flow). `MOST_PARTS = 1000` allows sub-steps > 1 fine cell above 0.3 m/s (tunneling thin coral branches), and swimmers don't slide along walls (unlike `coral/drift.rs`).
- **Pooled vs free-living `tisbe` divergences**:
  - `pool.rs:198` and `world.rs:946, 975` hardcode `DIAL_BREED_RESERVE` (index 5) and `DIAL_NIGHT_LIGHT` (index 0).
  - Pool breeding (`pool.rs:198-204`) is continuous with zero `brood_days` delay, never mutates dials inside pools, and only spends `reserve - threshold` (unlike `animal/breed.rs`).
  - Hiding (`world.rs:953`) discards `age_s` and `brood_s`.
  - `pool_body` mixes newborn eggs (`c_egg`) and near-adult juveniles (`0.6 * c_adult`, 52× larger) in one `young` compartment with memoryless exponential maturation; if `p.young.c < 0.5 * c_egg * n`, `pool.rs:168-172` kills the entire pool's young at once.
  - Free-living `tisbe` live deterministically to `lifespan_days = 30.0` then die at `1/day`, whereas pooled adults die exponentially from day 0 of adulthood at `1/24 d`; on release (`pool.rs:379`), age is drawn uniformly in `[6.2, 30.2]`, so released adults can immediately exceed `lifespan_days = 30.0` on step 1.

### Corals
- **Coral predation on drifting Trochus eggs/larvae**: `world.rs:2862-2893` uses `d.drift_c * share.drift / drifting` (scaling with `body.clearance` and `COUT_FEED`, not `catch_copepods`, despite checking `catch_copepods > 0`), catches zero eggs/larvae whenever drifting microbes are `0.0`, and increments `self.animals.today.caught` without incrementing `self.animals.species_today_mut(c.species).caught`.
- **Coral attack bugs & Xenia sweeper inconsistency**:
  - `pulsing_xenia/species.toml:86-88` gives Xenia `reach_cells = 3.0, attack_rate = 0.2, attack_cost = 2e-7` (identical to Pocillopora sweepers). Under `CoralBehaviour::Rule` (`coral/rule.rs:42`) Xenia never attacks, while under `CoralBehaviour::Network` (which `Command::AddCoral` always creates in `world.rs:1425-1438`) Xenia *can* attack neighboring corals at 20%/day.
  - `world.rs:2985` only checks `envs[a][ka].area_m2 > 0.0` — bare rim cells (`host_c == 0`) and retracted polyps (`ext == 0`) still attack at full strength.
  - Multiple attacker patches within 3 fine cells stack multiplicatively on a victim patch, and attacks ignore `sym_remnant`.
  - `coral/brain.rs:174-289` computes `sense` and `foreign`/`contacts` over all `colony.cells`, including buried Pocillopora interior skeleton cells (`host_c == 0, area_m2 == 0`).
- **Minor coral metabolism & rule issues**:
  - `coral/body.rs:206-207`: Host maintenance scales with `p.microbe.q10`, while symbiont maintenance, `pmax`, and `sym_growth_max` have zero temperature dependence, and corals have no `temp_min` / cold stress.
  - `coral/body.rs:307`: DOM uptake uses raw `cell.ext` without `ext_floor`, unlike light and particle clearance.
  - `coral/rule.rs:45-46`: `COUT_MUCUS` always sheds ≥4% of income even while starving, and `COUT_EXPEL = x[CIN_STRESS]` expels symbionts even below `bleach_at = 0.5`.
  - `coral/body.rs:243`: `screen(..., cell.host_c / a)` divides bulk stalk carbon by surface area (benign while Xenia has zero pigment).
  - `coral/needs.rs:202`: Hardcodes `feeds_on: vec!["particles", "drifting microbes"]` for all corals (omitting copepods for Pocillopora and DOM for Xenia) and evaluates only `form = 0` with `NAIVE` (`pulse = 0.5`, `pigment = 1.0`).

### Microbes
- **Diatom frustules enter water `Field::Opal` immediately upon growth**: `metabolism.rs:508-511` converts `Si` directly into particulate `Field::Opal` as the diatom grows rather than holding silica in biomass and releasing `Opal` on death/grazing. Living diatoms therefore shed frustules immediately while alive, and diatom lysis produces no `Opal`.
- **Open-water micro-grazers cannot graze bacterioplankton**: `world.rs:3932` passes `prey_c: 0.0` for the open-water pool `CellEnv`, so `Ability::Graze` strains can only graze surface biofilms, not drifting microbes.

---

## 3. Biological Realism Gaps

- **`trochus`**:
  - Zero CaCO3 shell calcification (`Ca`/`Alk`/`Dic` uptake) and no empty shells on death.
  - Zero baseline larval mortality during the 3.5-day planktonic phase (`animal/larvae.rs`): without a skimmer or Pocillopora, one spawning pair settles ~130,000 larvae and saturates `max_foragers = 200` (600 snails).
  - Adult mass-specific respiration (`resp_25 = 0.027/d`) applied to 118 µm larvae (`larvae.rs:48`), ~10–30× slower than real trochophores/veligers.
  - Size-independent crawl speed (`5e-4 m/s`) and juvenile spawning at day 90.
- **`tisbe`**:
  - Asexual cloning (every adult produces 25 eggs/1.65 d without mating).
  - Indeterminate adult growth (grows for 9.6 days after adult molt), zero growth respiration cost (`animal/body.rs:150-156`), and temperature-independent `stage.days`.
- **`pocillopora_damicornis`**:
  - Settled recruit (`coral/breed.rs`) appears instantaneously as a full 5-cell × 30 mm solid `CORAL` disc with `skeleton_mol = 0` that immediately blocks light and flow.
  - No brooding cooldown or lunar cue under `CoralRule` (can spawn every hour once reserve tops up).
  - No cold limit (`temp_min`) and linear heat stress (`heat_k = 0.3/K/d` above 30 °C) without acclimation.
- **`pulsing_xenia`**:
  - Sweeper-tentacle attack capability under `Network` controller, pulsing in darkness, and 6–7× photon interception on crowns.

---

## 4. Server / UI, Commands & Documentation Inconsistencies

- **Resting/male Trochus reported as `"brooding": true`**: `crates/reef/src/serve/living.rs:195` and `crates/reef/src/serve/inspect.rs:724` treat `a.brood_s > 0.0` as `"brooding": true`, even though for `trochus` `brood_s` is the 30-day post-spawn refractory timer for both sexes (`spawn.rs:39`).
- **`inspect` animal layer ignores `represents` and hidden pools**: `serve/inspect.rs:667-675` counts `per[y*w+x] += 1` per simulated animal (showing 1 per Trochus instead of 3 heads and omitting the ~99% of Tisbe in hidden pools).
- **`feeding_groups` omits `foragers`**: `serve/maintenance.rs:189` only sums `animals.list` and `animals.pools`.
- **`Command::AddAnimal` ignores `brain`; `Command::AddCoral` cannot select `Rule`**: `world.rs:1514` ignores `_brain: BrainChoice`, while `world.rs:1425-1438` only constructs `CoralBehaviour::Network`.
- **Stale docs & dead parameters**:
  - `pulsing_xenia/species.toml:77` says *"The uptake of dissolved organic carbon is not simulated"*, contradicted by `dom_uptake_m_per_day = 0.13` (line 92).
  - `pocillopora_damicornis/sheet.toml:7` says *"pink or green in this tank"*, omitting the `"brown"` morph (`species.toml:135`).
  - `trochus/sheet.toml` omits broadcast spawning, lunar cues, and planktonic larvae.
  - `k_tan`, `k_no3`, `k_po4`, and `scatter_reach` in coral TOMLs / `default.toml` are validated on load but unused in simulation code.

---

## 5. Production Tank Verification (`reef-2026-12-10-day79.reef`)

Inspected the exported production tank (`step 682640`, tank day `79.01`, `175 L`, `145.5 L` open water, `24.8 °C`, `tod = 19.39 h` / dark, skimmer ON, Ca/Alk doser ON, `TAN = 6.73 µmol/L`, `NO2 = 1.06 µmol/L`, `NO3 = 259.4 µmol/L`, `PO4 = 17.19 µmol/L`).

**Population snapshot:**
- **Corals:** 21 alive (`10 pocillopora_damicornis`, `11 pulsing_xenia`), all `CoralBehaviour::Network`, all added on day `30.0` (`parent = None`).
- **`tisbe`:** `235,764.5` real heads (`15,809` free-living in `animals.list`, `219,955.5` across `2,390` hidden pools).
- **`trochus`:** `0` present (`animals.foragers.len() == 0`, `animals.water.cohorts.len() == 0`). Trochus-specific bugs are therefore **not yet active** in this save, but their impact if Trochus are introduced was measured on an in-memory clone.

### Issues Actively Showing in the Prod Tank

| # | Finding | Prod Tank Evidence |
|---|---|---|
| **1** | **Zero-threshold TAN/NO2 stress & disabled healing** | **100% of free-living `tisbe` (`15,809 / 15,809`)** and **98.9% of pools (`2,363 / 2,390`)** have `harm > 0` (`mean = 0.0320`, `max = 0.1529` in `list`; `max = 0.1079` in `pools`). Harm climbs monotonically with age (`<5 d: 0.0134`, `5–15 d: 0.0385`, `15–25 d: 0.0544`). Over 10 simulated minutes (`60 steps`), **`15,792` free-living copepods increased `harm` and `0` healed**. *If Trochus are added to this tank:* on an in-memory clone, added Trochus gained `harm` on every single body step (`17/17`, `0` heals) at **`+0.00593/day`**, reaching permanent paralysis (`harm = 0.1`) in **~16.9 days**. |
| **2** | **Juvenile grazing at 100% adult rate** | Free-living `tisbe` juveniles (`stage 0`, `n = 7,418`, mean `c = 12.1%` of `c_adult`) carry **2.7× higher relative reserve** (`mean reserve/c = 0.258`) than adults (`stage 1`, `n = 8,391`, `mean c = 14.9%` of `c_adult`, `mean reserve/c = 0.096`) because juveniles graze at full adult rate (`17.4×` their stage-0 growth rate). Because the population is food-limited right now (`0%` of free-living animals at `reserve_max` cap), massive DOM overflow is not actively happening at night, though `14` pools' young compartments are hitting the cap. |
| **3** | **Double-counted `def.scent` in `Animal::signature`** | Free-living `tisbe` mean signature is `[0.800, -0.400, 0.200, 0.501]` — equal to `def.scent = [0.8, -0.4, 0.2, 0.5]`. `ScentMap::build` therefore emits **`2 × def.scent`** (`[1.6, -0.8, 0.4, 1.0]`) for every animal. Newly added Trochus likewise get `signature ≈ def.scent` (`[-0.31, 0.54, 0.31, -0.22]`). |
| **10** | **Xenia pulsing in total darkness** | At `tod = 19.39 h` (`PAR = 0.0`), all 11 Xenia colonies' **`99` crown cells average `cell.pulse = 0.901`** (network outputs `COUT_PULSE ≈ 0.950`, `COUT_EXTEND ≈ 0.980`), continuing to pulse at `~95%` after an additional simulated dark hour. |
| **11** | **Xenia crown light-interception inflation** | Every Xenia crown cell has `env.area_m2 = 9.35e-4 m²` (`base 1.35e-4 + crown 8.00e-4`), giving `face = area / area_factor = 6.23e-4 m²` on a `9.0e-5 m²` (`3 mm × 30 mm`) fine cell column — **`6.93×` horizontal light-interception inflation** across all `99` crown cells. (No overlapping stalk far ends occurred on these 11 colonies: `ov_crown = 0`.) |
| **12** | **Bare-skeleton Pocillopora cells holding active symbionts (`host_c == 0, sym_c > 0`)** | **43 cells across 5 of 10 Pocillopora colonies** (`C#2: 9`, `C#4: 7`, `C#6: 10`, `C#7: 13`, `C#8: 4`) have **`host_c == 0.0` with `sym_c` pegged at `219%–250%` of full `sym_c_m2`** (`4.60e-3 mol C`, **5.42% of all Pocillopora symbionts in the tank**!). They show `pigment = 0.23`, `CIN_SYMBIONTS = 0.00`, `ext = 0.97–0.98`, and are excluded from `patches` (`1,087` reported instead of `1,130`). (No buried-cell `host_c > 1.0×` piling is visible at day 79; `max_host/full` is `0.90–1.00`.) |
| **Med** | **Diagonal-only coral predation on blind `tisbe`** | Over 1 simulated hour (`360 steps`), Pocillopora caught `47` Tisbe (`45` from cardinal neighbors and **`2` (`4.3%`) from diagonal-only neighbors** where `SIN_TOUCH_CORAL == 0`). |
| **Med** | **Xenia sweeper-attack path active on foreign contact** | `C#8` (`pocillopora_damicornis`, Front) and `C#15` (`pulsing_xenia`, Front) are within 3 fine cells (`(131,112)` vs `(128,112)`), both sensing `CIN_FOREIGN = 1.000` with `attack_rate = 0.2`. In this save the stock Xenia network outputs `COUT_ATTACK = 0.0001` (negligible damage), so the bug is present in the active codepath but dormant with this specific stock network. |
| **Med** | **Diatom `Opal` emitted immediately on growth & open-water grazers starved** | Total particulate `Opal` is `7.60e-3 mol` (**40×** total dissolved `Si = 1.90e-4 mol`, vs `5.48e-3 mol` expected in living diatom frustules for `strain #4 = 4.22e-2 mol C`). Micro-grazer `strain #6` has `0.29%` (`1.85e-5 mol C`) in open water where `prey_c = 0.0`. |
| **UI** | **`inspect::layer("animals")` omits hidden pools** | Reports **`15,809`** animals instead of `235,764.5` real Tisbe heads — **`219,955.5` heads (`93.3%`) are invisible** in the layer output. |

### Issues Not Triggered (or Not Yet Applicable) in This Save

- **All Trochus runtime bugs (#4–#8, UI `"brooding"` flag, `on_face` mismatch):** `0` Trochus are currently in the tank (though #1 and #3 trigger immediately as soon as a Trochus is added, as verified above).
- **Missing `Field::Alk` in coral `Demand` (#9):** The Alk doser (`alk_target = 2.50 eq/m³`) keeps open-water `Alk = 2.500 eq/m³` and minimum pore `Alk = 2.476 eq/m³` (`0` negative-Alk slots).
- **Pocillopora brood-recruit bugs:** None of the 21 colonies have reproduced yet (`parent = None` for all 21, `COUT_SPAWN = 0.00`).
