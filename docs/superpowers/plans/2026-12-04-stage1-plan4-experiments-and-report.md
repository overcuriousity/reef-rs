# Stage 1, Plan 4: Experiments and the Stage 1 Report — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Measure the three stage 1 findings the design names (twin test, sorting by depth, day and night swing) and the succession of the films on a matured reference tank, and write the stage 1 report: what was measured, what failed, and how the tank deviates from a real one.

**Architecture:** Each experiment is a subcommand of `reef experiment` that reads a world file or a measurement log and writes one JSON result plus a table on the terminal. The analyses are pure functions in the `reef` crate; the core gains two read-or-rearrange hooks and no change to its rules. Long runs are split into checkpoints so that an interrupted run continues instead of starting again. The report is written from the JSON results, not from memory.

**Tech Stack:** Rust, the existing crates. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-02-reef-rs-design.md`, section 13 (findings and the twin test's method), section 6.4, section 12 stage 1. Gates and known deviations: `docs/gates-stage1.md`.

**This is plan 4 of 4 for stage 1.**

## Changes decided by the owner on 2026-12-04 (these override the text below)

- **The twin test is dropped from stage 1.** Task 4 is not built and not run; tasks 5 and 6 leave it out. Reason: almost nothing has evolved in the reference tank (three new strains in 60 tank days at `mut_rate` 2 mutants per mol C of new biomass and about 0.14 mol C of living matter), so there is no evolved regulation to test. The report lists it under "not carried out" with these numbers. The hooks of task 1 (`split_strain`, `strain_outputs`) are built and stay; nothing uses them yet.
- **The silica-shell defect is fixed in stage 1** (a shelled strain could take nitrogen and phosphorus that were not there). The seed diatom carries a shell, so the fix changes the rules the reference tank was run under: the run-in is rerun from seed 7 with the fixed rule and its gates are evaluated again. The experiments use the rerun tank and its logs. `worlds/reference-seed7-matured-day82.reef` was made under the old rule; it is replaced or removed once the rerun tank exists.

## Global Constraints

- Findings are measured and reported whatever they turn out to be. No rule or parameter of the simulation is changed in this plan; a result that looks wrong goes into the report as it is.
- The costs of abilities stay as they are. If any parameter is touched after all, it gets its entry in `docs/params-changelog.md` first and the report says so.
- The hooks added to the core must not change what a world does: the hash of a world after 400 steps is the same before and after Task 1 (`a52ded2f1ecd4fa3` was the value after the last such check; measure it again at the start and compare at the end).
- Matter is conserved by every manipulation: splitting a strain into twins leaves the inventory unchanged to the last bit of each amount's sum.
- The same world, the same command and the same seed give the same result file.
- The experiments run on the reference tank (432 × 180 cells, seed 7) matured from the saved run-in tank: `worlds/reference-seed7-run-in-day22.reef` run on to day 82 with `reef run` (the weekly 10% water change, no feeding). Its measurement log from day 0 is `worlds/reference-seed7-log` (days 0 to 21) followed by the log of the maturing run.
- This machine is not the reference for timing; run times are recorded with the machine named and are not findings.
- The report states for every number where it comes from (which result file), and for every statement about the literature whether the paper was read for this report or is cited from memory.
- Results are small JSON files under `experiments/stage1/`; world files produced on the way are not committed, except the matured tank the results were measured on (`worlds/reference-seed7-matured-day82.reef`).
- `cargo test -p reef-core --release` and `cargo test -p reef --release` stay green after every task.

## Review Focus

1. A tank whose dominant strains have no regulation at all (seed strains with flat networks): the twin test must say that it cannot distinguish them, not report a tie as a result. → Task 4
2. A run of 30 tank days is interrupted (machine restart, time limit): it continues from its last checkpoint and gives the same result as an uninterrupted run. → Task 4
3. A log with missing days, a day without light, or a tank where a group has died out: the analyses report "no data" for that row and finish. → Tasks 2, 3
4. Too many strains for the twins to fit under the limit of 200: the command refuses with the count, before changing anything. → Task 4
5. A reader takes a small difference for a finding: every comparison in the report names the number of copies and the spread between them. → Task 6

## File Structure

```
crates/reef-core/src/strain.rs        + Registry::split_strain
crates/reef-core/src/world.rs         + World::strain_outputs (read-only)
crates/reef/src/main.rs               + Experiment subcommand (thin)
crates/reef/src/experiment/mod.rs     shared: groups, result files
crates/reef/src/experiment/strata.rs  where each group lives
crates/reef/src/experiment/swing.rs   day and night swing, from the log
crates/reef/src/experiment/succession.rs  groups and pigments over time, from the log
crates/reef/src/experiment/twins.rs   the twin test
crates/reef/tests/experiment.rs       command-line tests on a small tank
experiments/stage1/*.json             results
worlds/reference-seed7-matured-day82.reef
docs/stage1-report.md                 the report
```

A **group** is the set of abilities a strain carries, named by the names in `wire.rs` joined with "+", for example `ammonia oxidiser` or `phototroph+silica shell`. `experiment::group_name(abilities: u8) -> String` is the one place that builds it.

---

### Task 1: Core hooks

**Files:**
- Modify: `crates/reef-core/src/strain.rs`, `crates/reef-core/src/world.rs`

**Interfaces:**
- Produces: `Registry::split_strain(&mut self, id: u32, parts: &[Net], step: u64) -> Result<Vec<u32>, String>`. The strain's biomass is divided evenly, in the open water and in every slot, between itself and one new strain per entry of `parts`; each new strain carries the same abilities and pigment, the given network, `parent: Some(id)`, `born_step: step`, a fresh id, and a lineage record. Errors: unknown id; more than 200 living strains afterwards. The division is done so that the parts sum exactly to what was there (the original keeps the remainder).
- Produces: `World::strain_outputs(&self, strain: &Strain) -> StrainOutputs` with `pub struct StrainOutputs { pub pool: [f32; N_OUT], pub slots: Vec<(usize, [f32; N_OUT])> }`: what the strain's network says in the open water and in every slot where it lives, from the same inputs the step uses (shared with the step's own code, not written a second time). Reads only.

- [ ] **Step 1: Write the failing tests.** In `strain.rs`: `a_split_keeps_every_amount` (total carbon of the three equals the original's, slot by slot and in the pool, exactly); `the_twins_carry_the_same_abilities_and_the_given_networks`; `a_split_past_the_limit_is_refused_and_changes_nothing`; `splitting_an_unknown_strain_is_an_error`. In `world.rs`: `a_split_leaves_the_inventory_alone` (inventory before and after equal; `check_finite` passes; 50 more steps run); `outputs_of_a_flat_strain_are_the_same_everywhere` (all slots equal the pool's, and equal 0.9 for carried abilities within 1e-6); `reading_outputs_does_not_change_the_world` (bytes equal); `the_step_is_unchanged` (hash of a small world after 400 steps equals the value measured before this task; write the value into the test).
- [ ] **Step 2:** Run `cargo test -p reef-core --release split outputs`; expect compile errors.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test -p reef-core --release && cargo test -p reef --release`; expect green.
- [ ] **Step 5:** Commit: `Core: split a strain into twins; read a strain's outputs where it lives`.

### Task 2: Where each group lives

**Files:**
- Create: `crates/reef/src/experiment/mod.rs`, `strata.rs`, `crates/reef/tests/experiment.rs`
- Modify: `crates/reef/src/main.rs`, `crates/reef/src/lib.rs`

**Interfaces:**
- Produces: `reef experiment strata <world> --out <file.json>`; `strata::measure(world: &World) -> Strata`.
- `Strata` (serialised as written): `step`, `tank_day`, `depth_bins: ["0", "1", "2", "3-4", "5-9", "10+"]` (cells from the nearest water cell; 0 is a cell touching water), per bin `slots`, `mean_o2`, `mean_no3`, `mean_tan` (pore water, mol/m³) and `lit_share` (share of the bin's slots that receive any light by `LightField::at_slot`); `groups: [{ group, carbon, open_water_share, by_depth: [share of the group's attached carbon per bin], mean_depth, lit_share (share of its attached carbon on slots that receive light) }]` sorted by carbon; `rock_vs_sand: { group -> share in sand }`.
- The terminal table prints one row per group with these columns.

- [ ] **Step 1: Write the failing tests.** In `strata.rs`, on a small world: `depth_is_counted_from_the_nearest_water` (a hand-made grid: surface cell 0, the one behind it 1); `shares_of_a_group_sum_to_one`; `a_group_placed_deep_has_a_large_mean_depth` (set one strain's `pore_c` only on slots of depth 5 or more); `a_tank_without_strains_gives_an_empty_table`; `oxygen_is_averaged_per_bin` (set pore O2 by depth, read it back). In `tests/experiment.rs`: `strata_writes_its_result` (small tank run 200 steps: exit 0, the file parses, groups present); `strata_on_a_missing_file_is_an_error`.
- [ ] **Step 2:** Run `cargo test -p reef --release strata`; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test -p reef --release`; expect green. Commit: `experiment strata: where each group of strains lives`.

### Task 3: Day and night swing, and succession

**Files:**
- Create: `crates/reef/src/experiment/swing.rs`, `succession.rs`
- Modify: `crates/reef/src/experiment/mod.rs`, `main.rs`, `tests/experiment.rs`

**Interfaces:**
- Produces: `reef experiment swing <log dir>... --from-day A --to-day B --out <file.json>`; several log directories are read as one log (later directories win for a day both hold). Per tank day: `o2_min`, `o2_max`, `ph_min`, `ph_max`, the tank hour of each, `par_max`, and `light_hours` (hours with `par_surface` above 1); then over all days the mean swing (max minus min) of O2 and pH with the smallest and largest day, and `peaks_in_light` (share of days whose O2 maximum falls in the lit hours and whose minimum falls in the dark ones). A day with fewer than 1,000 `chem` rows is listed as incomplete and left out of the means.
- Produces: `reef experiment succession <log dir>... --every-days 7 --out <file.json>`: from the `strains` rows, at the end of every period: living strains, carbon per group, carbon per pigment (`None`, `Brown`, `Red`, `Green`), the number of strains born and gone in the period (from `event` rows), and the share of carbon held by strains that are not seeds (`parent` is not null). Also `first_day_dominant: { pigment -> first day on which it held the most pigmented carbon }`.
- Both read the log format documented at the top of `crates/reef-core/src/measure.rs`; look at a real file in `worlds/reference-seed7-log` before writing the readers.

- [ ] **Step 1: Write the failing tests** with hand-written log files in a temporary directory: `a_day_with_a_noon_peak_reports_it` (O2 highest at 13:00, lowest at 05:00 → swing and hours right, `peaks_in_light` 1.0); `a_flat_day_has_no_swing`; `an_incomplete_day_is_left_out_and_named`; `two_directories_read_as_one_log`; `a_missing_day_is_skipped`; `succession_sums_carbon_per_pigment`; `the_first_dominant_day_of_a_pigment_is_found`; `births_and_deaths_are_counted_per_period`; and in `tests/experiment.rs` one command-line test for each on the log of a small tank run for 2 days.
- [ ] **Step 2:** Run `cargo test -p reef --release swing succession`; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test -p reef --release`; expect green. Commit: `experiment swing and succession: the log read for day and night and for the films over time`.

### Task 4: The twin test

**Files:**
- Create: `crates/reef/src/experiment/twins.rs`
- Modify: `crates/reef/src/experiment/mod.rs`, `main.rs`, `tests/experiment.rs`

**Interfaces:**
- Consumes: `Registry::split_strain`, `World::strain_outputs`.
- Produces: `reef experiment twins <world> --dir <dir> [--copies 3] [--days 30] [--dominant 4] [--threads N] [--copy K]`.
- Method, following section 13 of the design:
  1. The **dominant strains** are the `--dominant` living strains with the most carbon.
  2. For each, three twins are split off, so four lines of equal biomass share its place: the **original**; an **identical** twin (the same network: the control that shows what chance alone does); a **flat** twin (`Net::flat` of the biomass-weighted mean of `strain_outputs` over the open water and every slot); a **shuffled** twin (within each of `w1`, `b1`, `w2`, `b2` the values are permuted, by `rng::hash64` with the copy's seed and the strain's id, so the values stay and their places do not).
  3. Each **copy** `k` (0-based) is that same world with `cfg.seed` replaced by `seed ^ (k + 1)`, which changes the mutations to come and nothing else, and its own shuffle.
  4. Each copy runs `--days` tank days under the rules `reef run` uses, with a checkpoint (`copy-K/day-NN.reef`) every 5 tank days; a rerun of the command continues from the newest checkpoint of each copy. `--copy K` runs only that copy (so copies can run side by side).
  5. The **measure** for each dominant strain and copy: the carbon of each of the four lines at the end, a line being the twin and every strain descended from it, as shares of the four together.
- Result `twins.json`: per dominant strain: `id`, `group`, `responsiveness` (the biomass-weighted standard deviation of its outputs over the places it lives, largest over the outputs; 0 for a flat network), `regulated: responsiveness > 1e-4`, and per copy the four shares; then per strain the mean and the range over copies of `original / (original + flat)` and `original / (original + shuffled)` and `original / (original + identical)`.
- A strain that is not regulated is reported with the note "no regulation to test: this strain's network does not respond to anything", and its shares are still given.
- The terminal table shows one row per strain and line with the shares per copy.

- [ ] **Step 1: Write the failing tests.** In `twins.rs` on a small world: `the_dominant_strains_are_the_largest`; `four_lines_start_with_equal_shares` (each 0.25 within 1e-12 right after the split); `the_flat_twin_of_a_flat_strain_has_the_same_network`; `the_shuffled_twin_keeps_the_values_and_moves_them` (sorted values equal, order different, for a network with distinct weights); `a_flat_strain_is_reported_as_not_regulated`; `a_responding_strain_is_reported_as_regulated` (give one strain an input weight, check `responsiveness > 1e-4`); `descendants_count_for_their_line` (hand-made lineage); `copies_differ_only_in_seed`; `too_many_strains_is_refused` (a registry of 199 strains and `--dominant 1`: error naming 202 and 200, world untouched). In `tests/experiment.rs`: `twins_run_and_report` (small tank, `--copies 2 --days 0.02 --dominant 2`: exit 0, `twins.json` parses, shares of every strain and copy sum to 1 within 1e-9); `an_interrupted_run_continues_and_gives_the_same_result` (run `--days 0.04` with checkpoints every 0.02 days through a hidden `--checkpoint-days` option; run once in full; run again in a fresh directory, delete the last checkpoint and the result, rerun; the two `twins.json` are byte-identical); `the_input_world_is_never_changed`.
- [ ] **Step 2:** Run `cargo test -p reef --release twins`; expect failures.
- [ ] **Step 3:** Implement. `--days` accepts fractions, as `reef run` does.
- [ ] **Step 4:** Run `cargo test -p reef-core --release && cargo test -p reef --release`; expect green. Commit: `experiment twins: evolved regulation against flattened and shuffled twins`.

### Task 5: Carry the experiments out

**Files:**
- Create: `experiments/stage1/strata-day82.json`, `strata-day22.json`, `swing-day75-82.json`, `swing-day15-22.json`, `succession-day0-82.json`, `twins-day82.json`, `experiments/stage1/commands.txt`, `worlds/reference-seed7-matured-day82.reef`

**Interfaces:** none new.

- [ ] **Step 1:** The matured tank: `reef run worlds/reference-seed7-run-in-day22.reef --days 60 --log <log> --out worlds/reference-seed7-matured-day82.reef` (run in pieces of 5 days, each continuing from the last; the result is the same as one run). Check with `reef info` that it is on day 82 and record its readings and number of strains.
- [ ] **Step 2:** `reef experiment strata` on the day 22 tank and on the day 82 tank.
- [ ] **Step 3:** `reef experiment swing` over days 15 to 22 and days 75 to 82; `reef experiment succession` over days 0 to 82, weekly.
- [ ] **Step 4:** `reef experiment twins worlds/reference-seed7-matured-day82.reef --copies 3 --days 30 --dominant 4`, one copy at a time or side by side as the machine allows. Do not stop a copy that is running; an interrupted copy is continued, not restarted.
- [ ] **Step 5:** Write every command as it was run, with the commit of the binary, the machine and the run time, into `experiments/stage1/commands.txt`. Run the conservation check on one finished twin copy (`reef info` shows the drift; it must be below 1e-9).
- [ ] **Step 6:** Commit: `Stage 1 experiments: results on the matured reference tank`.

### Task 6: The stage 1 report

**Files:**
- Create: `docs/stage1-report.md`
- Modify: `docs/gates-stage1.md` (a line pointing to the report), `docs/handoff-server.md` (state of the work)

**Interfaces:** none.

The report, in this order, in plain language, with every number traced to its file:

1. **What stage 1 is and what was built**, in half a page: core, warm-up, server, view, tools.
2. **Gates**: the table of `docs/gates-stage1.md` with its status, including the speed gates and the two-core serving test marked "to be confirmed on the owner's machine" with the numbers measured so far and the machine each was measured on.
3. **Findings**, one section each, with the table from the result file, what it shows, and what it does not show:
   - sorting by depth (do oxygen users sit on lit surfaces and nitrate breathers inside the rock?);
   - day and night swing of oxygen and pH (size, timing, against the 0.1 to 0.3 pH units and the oxygen swing kept reefs show; say which figure was read where);
   - succession and the film colours (did a brown, then red or green phase occur, and when; compared qualitatively with Bik et al. 2019 after reading the paper; say what was read);
   - the twin test (shares per copy, the identical twin as the yardstick for chance, which strains had any regulation to test).
4. **What failed or could not be shown**: every experiment whose outcome was negative, null or not interpretable, said first and plainly; anything not run and why.
5. **Known deviations from a real tank**: the list of `docs/gates-stage1.md` in full, plus any the experiments added, plus what the view shows that the simulation does not compute (the lit cut face of rock).
6. **Limits of the evidence**: one tank, one seed, the number of copies, the length of the runs, timing measured on which machine.
7. **What stage 2 should take from this**: the points that matter for corals (light at depth, pH and saturation swing, nutrients), without planning stage 2.

- [ ] **Step 1:** Read Bik et al. 2019 (the link in the design's references) and one source for the day and night swing in kept reef tanks; note what each says and where.
- [ ] **Step 2:** Write the report from the result files.
- [ ] **Step 3:** Check every number in the report against its file (a second person or agent does this, not the writer).
- [ ] **Step 4:** Commit: `Stage 1 report`.

---

## Not in this plan

- Any tuning in response to the findings.
- The six-month warm-up. The matured tank is 82 days old; the report says what that leaves open.
- Statistics beyond means and ranges over three copies.

## Spec points this plan settles (author's calls)

- **An identical twin is added** to the two twins the design names, as the yardstick for what chance does to equal lines.
- **"Average output"** of a flattened twin is the mean over the places the strain lives, weighted by its biomass there, at the moment of the split.
- **"Shuffled"** permutes the values within each of the network's four arrays.
- **"Different seeds"** for the copies means the seed that drives mutations; the tank's rock and history are the same in every copy.
- **The warm-up for the experiments is 82 days**, not six months, to fit the machine at hand.
