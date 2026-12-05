# Stage 2 Plan B2: credible conditions for corals — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Corals live under a lamp that thins with depth and is as strong as a high-end fixture, lose symbionts without nutrients, have a fair current at the front glass, and are fed in evaluation runs; then the reference tank, the hatchery stock and the first-colony checks are redone once under these rules.

**Architecture:** Three small rule changes in `reef-core` (light profile, symbiont loss, front-layer speed), carried by one new save format (6) because a parameter and a body value are added. Two changes in the `reef` command (`reef run` feeds, `reef hatch --water-log`). The long runs are Task 7 and are run once, at the end, on the fast machine.

**Tech Stack:** Rust workspace (`reef-core`, `reef`), postcard world files, rayon. Release builds only.

**Spec:** `docs/superpowers/specs/2026-12-02-reef-rs-design.md` (sections 6.2 light, 6.3 flow, the coral decisions of 2026-12-05, "Two ways of running"). Background and the measurements that led here: `docs/gates-stage2.md`, section "Plan B: hatchery and first colonies", and `docs/handoff-2026-12-05.md`.

## Global Constraints

- `CLAUDE.md` binds: both normal suites together under 8 minutes (today about 1.5 on 4 cores); normal tests are unit tests on tiny worlds, a few steps; no normal test runs a tank day or starts the `reef` binary for more than a few steps; long runs are on demand, once, after everything is implemented (Task 7); always `--release`.
- Conservation of C, N, P, Ca to 1e-12 and the same result on any thread count hold after every task; the existing tests for both must stay green.
- Every new or changed number goes into `docs/params-changelog.md` with value, unit and source, **frozen in Task 1's commit before any outcome is seen**. A later change is a new changelog entry, never a silent edit.
- Sources: a value is a citation with the date read, or the word "assumption". The lamp figures below were read on 2026-12-05 as a search result's summary of Red Sea's product page and of Bulk Reef Supply's test; the pages themselves were not opened. Say so in the source text.
- No pull request unless the owner asks. Commit per task.

## Review Focus

1. A format 5 tank (every tank that exists) must load, upgrade to 6 and keep running; its lamp must become the new default only through `reef migrate` without `--keep-params`, never silently on load. (Task 1 tests.)
2. A tank shallower or deeper than the reference one, and a lamp height of nearly zero: the light must stay finite and never exceed the surface light. (Task 2 tests.)
3. Symbiont loss in a colony with no symbionts left, or dead: no negative stores, books closed. (Task 3 tests.)
4. A front-layer row with no open rock-layer water at all, at the top of the tank: the speed falls back as before and is never NaN. (Task 4 tests.)
5. `reef run` on a tank whose key holder already set meal times: their setting is left alone. (Task 5 tests.)

---

### Task 1: Format 6 and the new numbers, frozen

**Files:**
- Create: `crates/reef-core/src/save/v5.rs`
- Modify: `crates/reef-core/src/save/mod.rs`, `crates/reef-core/src/params.rs`, `crates/reef-core/params/default.toml`, `crates/reef-core/src/coral/species.rs`, both `crates/reef-core/species/*/species.toml`, `crates/reef/src/migrate.rs`, `docs/params-changelog.md`
- Follow the pattern of commit `66d20ad` ("Format 5: species carry their stock…"), which did the same for format 4 → 5 with `save/v4.rs`.

**Interfaces:**
- Produces: `EquipmentParams.lamp_height_m: f64`; `Body.sym_loss: f64`; `save::VERSION = 6`; `fn upgrade_v5_to_v6`; `pub fn format_5_file(world: &World) -> Vec<u8>` (for tests, as `format_4_file`).

**Values (freeze them in this commit):**

| Name | Value | Unit | Source |
|---|---|---|---|
| `equipment.lamp_height_m` | 0.21 | m above the water | Red Sea's PAR map of the ReefLED 90 is taken with the fixture 21 cm above the water (search result's summary, 2026-12-05, page not opened) |
| `equipment.surface_par` | 500.0 (was 300.0) | µmol photons/m²/s at full power | Red Sea lists the ReefLED 90 at about 500 at the surface and 150 at 50 cm (same reading). Decided by the owner 2026-12-05: as strong as a high-end fixture |
| `body.sym_loss` (both species) | 0.01 | per day | assumption. Cunning et al. 2017's coRal has a symbiont turnover of 0.03 per day with 90 % recycled (0.003 net); taken higher so that water without nutrients shows within weeks |

- [ ] **Step 1: Write the failing tests** in `save/mod.rs` and `params.rs`:
  - `a_format_5_tank_becomes_format_6`: `format_5_file` of a small world with one frag loads; time, colonies and matter are unchanged; `params.equipment.lamp_height_m == 0.21`; every species' `body.sym_loss == 0.01`; `params.equipment.surface_par` is **what the file held** (the upgrade does not change a tank's lamp).
  - `the_upgrade_chain_reaches_6_from_3`: a format 3 file still loads.
  - `lamp_height_must_be_positive`: `Params` with `lamp_height_m = 0.0` is refused with a message naming `equipment.lamp_height_m`.
- [ ] **Step 2:** Run them: they fail to compile or fail. **Step 3:** Implement: `save/v5.rs` holds the format 5 types as they are in commit `9e162e5`; the upgrade adds `lamp_height_m = 0.21` and gives every species the built-in of the same name's `sym_loss` (0.01 for a species with no built-in). `reef migrate`'s note for the step: `"format 5 upgraded to 6: the lamp's height and the symbionts' daily loss added"`.
- [ ] **Step 4:** Add the changelog entry "Stage 2 Plan B2: values frozen" with the table above. Run both suites. Tests that pin a light value under the default lamp will move with `surface_par`: change their expected numbers only where the test's meaning is "the default lamp", and list each in the commit message.
- [ ] **Step 5:** Commit: `Format 6: the lamp's height and the symbionts' loss; values frozen`.

### Task 2: The lamp's light thins with depth

**Files:** Modify `crates/reef-core/src/light.rs` (`row_profile`), its callers in `crates/reef-core/src/world.rs`, `docs/params-changelog.md`.

**Interfaces:**
- Consumes: `EquipmentParams.lamp_height_m`.
- Produces: `pub fn row_profile(h: usize, top: &[f64; N_BANDS], pool_conc: &[f64; N_FIELDS], p: &Params) -> Vec<[f32; N_BANDS]>` keeps its signature; row `y` (fine rows of `FINE_M`) now holds `top · through^(y+1) · H / (H + (y+1)·FINE_M)` with `H = p.equipment.lamp_height_m`.

- [ ] **Step 1: Failing tests** in `light.rs`:
  - `the_lamps_light_thins_with_depth`: with water that absorbs nothing (all `water_abs`, `cdom_a440`, `pom_atten` zero) and `H = 0.21`, the row whose lower edge is at 0.498 m (row 165 of 3 mm rows) holds `top × 0.21 / 0.708` in every band, to 1e-6 relative.
  - `light_never_exceeds_the_surface`: every row ≤ `top`, strictly decreasing with depth, for `H` of 0.001, 0.21 and 5.0.
  - `moonlight_spreads_like_the_lamp`: only if moonlight goes through `row_profile` today; then the same factor applies and the test says so. If it has its own path, leave moonlight parallel (the moon is far) and add a test that it is unchanged.
- [ ] **Step 2:** Run: fail. **Step 3:** Implement in `row_profile`. **Step 4:** Both suites; pinned light values move, treat as in Task 1 Step 4.
- [ ] **Step 5:** Changelog: the rule, under "Stage 2 Plan B2". Commit: `The lamp's light thins with the distance from it`.

### Task 3: Symbionts are lost a little every day

**Files:** Modify `crates/reef-core/src/coral/body.rs` (`budget`, the per-patch loop that computes `shed`), `docs/params-changelog.md`.

**Interfaces:**
- Consumes: `Body.sym_loss`.
- Rule: per patch and step, `shed += cell.sym_c × sym_loss × dt_day` on top of bleaching and expulsion, capped at `cell.sym_c`. The lost symbionts take the path shed symbionts already take (particles); nothing else changes. Regrowth is the existing rule 5, which needs nitrogen and phosphorus.

- [ ] **Step 1: Failing tests** in `body.rs`, using the existing helpers (`one_patch`, `env`, `run`, `assert_balanced`):
  - `without_nutrients_the_symbionts_dwindle`: a lit patch in water with `Tan`, `No3`, `Po4` and all `Pom*` at zero: after one budget of 600 s `d_sym < 0`, equal to `-sym_c × 0.01 × 600/86400` to 1e-12 relative; `assert_balanced`.
  - `with_nutrients_the_symbionts_hold`: the same patch with `Tan = 1e-3`, `Po4 = 1e-4` mol/m³: `d_sym ≥ 0`.
  - `a_patch_without_symbionts_loses_none`: `sym_c = 0`: `d_sym == 0`, books balanced.
- [ ] **Step 2:** Run: the first fails. **Step 3:** Implement. **Step 4:** Both suites; `every_budget_balances` must stay green untouched.
- [ ] **Step 5:** Commit: `Symbionts are lost a little every day and need nutrients to come back`.

### Task 4: The front layer moves with the fastest open water of its row

**Files:** Modify `crates/reef-core/src/world.rs` (where `coral_water` builds `rows`, the per-row speed that `patch_envs` gives `Layer::Front` and that the front sand tops use), `docs/params-changelog.md`.

**Interfaces:**
- Rule (spec 6.3, changed 2026-12-05): the front layer's speed in row `y` is the **largest** speed among the rock layer's open-water cells of that row, instead of their mean; a row without open water takes the nearest row above that has some, as before.

- [ ] **Step 1: Failing test** in `world.rs`: `the_front_layer_moves_with_the_fastest_open_water_of_its_row`: in a small world, set `flow.speed` of one row's open cells to known unequal values (for example 0.05, 0.20, 0.10); the row's front speed is 0.20. A second assertion: a row with no open water equals the row above it; no value is NaN.
- [ ] **Step 2:** Run: fails (gets the mean). **Step 3:** Implement. **Step 4:** Both suites.
- [ ] **Step 5:** Run the short diagnostic once and paste its eight lines into the changelog entry: `cargo test -p reef-core --release long_daily_budget_of_a_frag -- --ignored --nocapture` (seconds). Before this plan Pocillopora's front-layer ratio was 0.79 naive against 1.12 on rock. Commit: `The front layer moves with the fastest open water of its row`.

### Task 5: `reef run` feeds a tank that holds living coral

**Files:** Modify `crates/reef/src/serve/maintenance.rs`, `crates/reef/src/main.rs` (`run_forward`, the `Run` command), `docs/params-changelog.md`.

**Interfaces:**
- Produces: `pub fn evaluation_meal(world: &mut World)` in `maintenance.rs`: if at least one colony is alive **and** the feeder has no meal times, set the feeder to one meal at `MEAL_AT_S` of `feed_g_per_100l_day × cfg.gross_litres() / 100` grams; otherwise leave the feeder alone. Called by `run_forward` before the first step and at every step divisible by `STEPS_PER_DAY`.
- `reef run` gains `--no-feed` (default: feeds). With feeding on, the run prints one line at its start: `feeding: <g> g a day at noon (the tank holds living coral)` or `feeding: none (no living coral)`.
- Fast forward and `reef migrate`'s settling keep Plan B's rule (`feed_for_the_day`); this task does not touch them.

- [ ] **Step 1: Failing tests** in `maintenance.rs` (fixtures as in the existing tests there):
  - `an_evaluation_run_feeds_a_tank_with_coral`: one living frag, feeder without times → after `evaluation_meal` the feeder holds `[MEAL_AT_S]` and the grams above.
  - `no_coral_no_evaluation_meal`: feeder untouched without a living colony.
  - `a_key_holders_meal_times_are_left_alone`: feeder with times `[3600.0]` and 0.1 g stays exactly so.
- [ ] **Step 2:** Run: fail. **Step 3:** Implement; wire `--no-feed`. **Step 4:** Both suites (the one binary test of `reef run`, if any, runs a few steps only).
- [ ] **Step 5:** Commit: `reef run feeds a tank that holds living coral`.

### Task 6: The hatchery keeps its frags in a day's mean water

**Files:** Modify `crates/reef/src/hatch/mod.rs`, `crates/reef/src/hatch/side_world.rs`, `crates/reef/src/main.rs` (the `Hatch` command).

**Interfaces:**
- `reef hatch` gains `--water-log <DIR>` (needs `--water`): the held concentrations are the mean, field by field, of the `"kind":"chem"` rows of the log's **last full tank day** (rows whose `step / 8640` equals the last day that has rows for all of it); the field names in a row are the `Field` names (`PomC`, `Po4`, …). Temperature and drifting cells stay those of the `--water` file. A log without a full day is refused: `"<dir>: no full tank day of chem rows"`.
- Produces: `pub fn day_mean_of_log(dir: &Path) -> Result<[f64; N_FIELDS], String>` in `side_world.rs`. The settings line of `hatch-log.jsonl` records the concentrations used, as today.

- [ ] **Step 1: Failing tests** in `side_world.rs`, writing a small log into a temp directory by hand:
  - `the_held_water_is_the_last_full_days_mean`: rows for day 3 (two rows, `PomC` 1.0 and 3.0) and a partial day 4 (one row, `PomC` 100.0) → `PomC` mean 2.0.
  - `a_log_without_a_full_day_is_refused`.
- [ ] **Step 2:** Run: fail. **Step 3:** Implement. Decide "full day" by the log's own row spacing: a day is full when it holds as many chem rows as the fullest day. **Step 4:** Both suites.
- [ ] **Step 5:** Commit: `The hatchery keeps its frags in a day's mean water`.

### Task 7: The long runs, once, on the fast machine

Run after Tasks 1–6 are committed and the whole-branch review is done. Each run once. Record command, date, machine, cores, wall time and results in `docs/gates-stage2.md` under a new section "Plan B2: the tank under the new lamp, fed". Helpers: `tools/place-frags` (build with `cargo build --release` inside it; `place-frags <in.reef> <out.reef> <species index>:<naive|stockN> …` sets frags on lit, well-flushed rock and prints place, flow and noon light) and `tools/coral_readout.py <log dir>` (per-day water, per-colony table, day totals, events, books). Rebuild `place-frags` after every change to `reef-core`.

- [ ] **Step 1: The reference tank under the new rules.** `reef migrate worlds/reference-seed7-stage2-day110.reef --out worlds/reference-seed7-stage2b.reef` (settling, parameters replaced by the defaults, so the new lamp applies). Record the verdict and the before/after table as the earlier migrations in the gates file did, plus phosphate (`reef info`). If the verdict is "not settled", stop and report; do not tune.
- [ ] **Step 2: The stage gates** not run in Plan B: `cargo test -p reef-core --release --test gates -- --ignored gate_run_in gate_conservation_30_days gate_repeatable --nocapture`.
- [ ] **Step 3: Needs under the new lamp.** `reef info worlds/reference-seed7-stage2b.reef`: record both species' needs lines. Place naive frags (`0:naive 1:naive`) and record the noon light on their faces. Report plainly if the light on the upper rock exceeds a species' stated stress light; that is a finding for the owner, not something to tune.
- [ ] **Step 4: Naive frags, fed, 10 tank days** with `reef run … --days 10 --log <dir>`. Record what `tools/coral_readout.py` prints. Compare with the unfed run in the gates file: particles' carbon (was 0.01 µmol/L; real reef water 2–10), phosphate (fell to 0.003), nitrate, eaten carbon (was 0.5 % of what was burnt), fixed over burnt (was 1.07–1.18), cells gained.
- [ ] **Step 5: Hatchery, full size**, both species, in that run's water: `reef hatch --species <name> --generations 50 --population 32 --days 10 --seed 1 --water <day-10 file of Step 4> --water-log <log of Step 4> --out <dir>`. Copy each `stock.bin` to `crates/reef-core/species/<name>/stock.bin` and each log to `docs/hatch/<name>/hatch-log.jsonl`; rebuild; both suites; commit `Hatched stock under the new lamp, in fed water`. Record best and median of the first and last generation.
- [ ] **Step 6: Stock against naive**, fed, 10 days, twice with the places swapped (`0:naive 0:stock0 1:naive 1:stock0`, then `0:stock0 0:naive 1:stock0 1:naive`), after `reef migrate <tank> --out <tmp> --settle-days 0 --keep-params` has given the tank the new stock. Record per colony: reserve gained, cells, symbionts per host carbon, extension and pulsing by tank hour on the last day. Questions to answer in the record: does Pocillopora's stock now beat naive at both places; does xenia's stock pulse by day and rest at night; do polyps come out at night when there is food.
- [ ] **Step 7: Nutrient starvation.** Naive frags, `reef run --no-feed --days 60 --log <dir>`: record symbionts per host carbon, fixed over burnt and whether colonies live, every 10 days. Expected by the rule: symbionts dwindle once phosphate is gone.
- [ ] **Step 8: Fast forward's own feeding.** One fast forward of 10 days on a tank with frags (through `reef migrate --settle-days 10 --keep-params`, which runs under the fast-forward rules): record the meal set each day if it is visible, particles and phosphate at the end. Plan B's rule feeds what the corals ate and lacked the day before; in empty water that may stay near zero. Report what it does; the owner decides whether the rule stands.
- [ ] **Step 9:** Both normal suites with wall time. Write the section. Commit `Plan B2: the tank under the new lamp, recorded`. Push.

## Not in this plan

- Corals on the wire and in the view, motion, motes, species sheets, stocking controls: Plan C (spec sections 9 and 10, including "Motion").
- Xenia's pulsing numbers stay as measured (owner's decision 2026-12-05); Step 6 re-tests the behaviour.
- Calcification stays the saturation-and-light law.
- An unsteady current.
