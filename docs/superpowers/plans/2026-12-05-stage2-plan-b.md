# Stage 2 Plan B: Species Needs, Coral Hatchery, Reproduction — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. The owner asked for native implementation on 2026-12-05 (no subagents).

**Goal:** Corals get starter networks from an offline hatchery, breed in the tank (Pocillopora by larvae, xenia by fission), attack what touches them, and are fed in fast forward; each species states its needs from the same numbers that run its body.

**Architecture:** The hatchery does not get a model of its own. It runs the real `World` of the smallest tank with a new stepping function that advances only the clock, the light and the corals, and holds the water at fixed concentrations through the ledger. One frag per side world, one network per frag, selection with mutation between generations, no gradients. The stock is a list of networks stored in the species record (`SpeciesDef::stock`), compiled in from `species/<name>/stock.bin`, so a world file carries the stock it was stocked from. Reproduction moves existing matter (the parent's tissue and reserve) into a new colony; nothing is created.

**Tech Stack:** Rust, crates `reef-core` and `reef`, `rayon` (already a dependency of both), `postcard` (already used by `save`). No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-02-reef-rs-design.md`, sections 3, 6.1, 6.5, 7, 8 (hatchery), 9 (fast forward), 11 (species packages), 12 (stage 2). Master plan: `docs/superpowers/plans/2026-12-04-stage2-corals.md`, "Plan B" (the outline this file replaces) and its Global Constraints. Records: `docs/params-changelog.md`, `docs/gates-stage2.md`.

**State this plan starts from** (commit `422d677` and later): Plan A is built; the run-in gate passed and the stage 1 tank migrated (`docs/gates-stage2.md`); coral energy was calibrated on 2026-12-05 (changelog, "coral energy calibrated against measurements"): a naive frag of either species fixes 1.06 to 1.12 times what it burns in a day on the default lamp. No colony has yet been run for more than a few coral steps in any tank.

## Global Constraints

- **Tests** (`CLAUDE.md`): both normal suites together under 8 minutes. Normal tests are unit tests on tiny worlds, a few steps. No normal test runs a tank day, and none starts the `reef` binary to simulate more than a few steps. `reef hatch` is called through the binary in one normal test only, with 2 networks, 1 generation and 12 steps.
- **Long runs** (hatchery runs, colonies over days) are `#[ignore]`d or command-line runs, named in Task 11, run once, on demand, and not while Tasks 1 to 10 are being built.
- **Always build and test in release.**
- **Conservation** (spec 6.1): carbon, nitrogen, phosphorus, oxygen and calcium close to 1e-12 relative after every task, with colonies in the world. A larva, a split and an attack move matter between stores; held water is booked as imported or exported.
- **Repeatable** (spec 3): same world, seed and commands give the same bytes on 1, 3 and 4 threads. The hatchery gives the same `stock.bin` for the same arguments on any thread count.
- **No gradient-based training.** The hatchery is selection with mutation. Nothing here uses a GPU.
- **Networks only choose within the body's rules** (spec 7). Attack and spawning scale a rate the body allows and pay for it.
- **Every parameter has value, unit and source**, in the species file or `params/default.toml`; every new value has its changelog entry before it is used (Task 2 freezes them). Sources are honest: read (with date), recalled, or "assumption".
- **File format:** `save::VERSION` becomes 5 in Task 2 with `save/v4.rs` (mirror types of today's format 4) and `(4, upgrade_v4_to_v5)` in `save::UPGRADES`. Tasks 3 to 10 add nothing to the saved shape that Task 2 did not already add. A format 4 file written before the calibration commit `422d677` does not load and never did after it; no such file is in the repository.
- **The two pinned step tests** in `world.rs` keep their constants in every task: a tank without corals steps as before.
- **Wire protocol** stays as Plan A left it. Corals on the wire are Plan C.
- **Speed:** each task states its cost. No optimisation beyond what a task names.

## Review Focus

1. **A recruit or a split-off stalk dies young, before its skeleton is full:** the dead disc still becomes rock at the day's end with whatever skeleton it holds, and the books close. → Task 7 (`a_dead_recruit_becomes_rock_and_the_books_close`).
2. **A parent that spawns every hour until it is bare:** spawning stops while any of its patches holds less than 90% of full tissue, so a colony cannot spawn itself to death. → Task 7 (`a_thin_parent_does_not_spawn`).
3. **The tank is full** (`coral.max_patches` reached, or no free lit rock): no larva is released and nothing leaves the parent; a xenia stalk that would split stays part of its colony. → Task 7 (`no_larva_without_room`), Task 8 (`a_full_tank_keeps_the_stalk`).
4. **A stock file that does not fit the program** (wrong length, truncated, written for another network shape): the build's species list refuses it by species name at start; `reef hatch` never writes a file it could not read back. → Task 2 (`a_damaged_stock_is_refused_by_name`), Task 6 (`the_stock_reads_back`).
5. **Fast forward with corals that ate nothing yesterday because nothing was fed:** the feeding rule still feeds, by the energy the corals lacked, and never above the equipment's limit. → Task 10 (`a_hungry_tank_is_fed_up_to_the_limit`).

## Decisions this plan makes (each is a ruling; say so if one is wrong)

- **The side world is the real small tank without its microbes' step.** Cost if wrong: hatchery water does not vary over the day as the tank's does; the stock may be fitted to steadier water than it meets.
- **Held water comes from a world file** (`--water`), by default `worlds/reference-seed7-stage2-day110.reef`: its pool concentrations, temperature and drifting microbes, held constant. That tank has almost no nitrate (0.06 µmol/L) and ammonia (0.04 µmol/L); corals may be short of nitrogen in it. That is the tank they will be put into, so the hatchery uses it.
- **Fitness is tissue carbon plus reserve after the run, 0 for a dead colony.** Nothing rewards a day rhythm or withdrawal directly (master plan, author's call).
- **A larva is brooded from the parent's own tissue and reserve**, not paid in carbon alone: tissue holds nitrogen and phosphorus, the reserve does not. The recruit starts without skeleton and fills its disc before it can grow (`skeleton::grow` already asks for `cell_mol × cells`).
- **No stocking age** (owner, H2). The master plan's `stock_after_days` and `force` are dropped.
- **The sheet's prose and layout are Plan C.** This plan gives the numbers a sheet shows.
- **A need the model has no rule for is not stated.** The master plan listed `flow_max`, `temp_min`, `alk_min` and `par_max`; the body has no upper limit for flow, no cold limit and no alkalinity rule apart from the saturation. They are left out so that a sheet cannot state what the model does not do.

## File Structure

```
crates/reef-core/src/coral/needs.rs      Needs, SpeciesDef::needs                      (new, Task 1)
crates/reef-core/src/coral/species.rs    stock, mature_cells, attack_rate, attack_cost (Task 2)
crates/reef-core/species/*/species.toml  the new values                                (Task 2)
crates/reef-core/species/*/stock.bin     the stock, empty until Task 11                (Task 2)
crates/reef-core/src/save/v4.rs          format 4 mirror, upgrade to 5                 (new, Task 2)
crates/reef-core/src/coral/mod.rs        DayTotals in Corals                           (Tasks 2, 10)
crates/reef-core/src/world.rs            Stock by command; step_corals_only; hold_water; larvae, splits, attack in the step
crates/reef-core/src/coral/breed.rs      larvae, recruits, splits                      (new, Tasks 7, 8)
crates/reef-core/src/coral/body.rs       attack's cost in the budget                   (Task 9)
crates/reef-core/src/coral/brain.rs      Corals::contacts                              (Task 9)
crates/reef-core/src/dynamics.rs         Event::CoralSpawned, CoralSplit, CoralAttacked
crates/reef/src/hatch/select.rs          ranking, survivors, refill                    (new, Task 5)
crates/reef/src/hatch/side_world.rs      the side world, the timetable, one evaluation (new, Task 6)
crates/reef/src/hatch/mod.rs             the run, the log, the stock file              (new, Task 6)
crates/reef/src/main.rs                  `reef hatch`                                  (Task 6)
crates/reef/src/serve/maintenance.rs     feeding matched to the corals                 (Task 10)
crates/reef/src/serve/sim.rs, migrate.rs call the daily feeding rule                   (Task 10)
```

---

### Task 1: What a species needs, computed from its body

**Files:**
- Create: `crates/reef-core/src/coral/needs.rs`
- Modify: `crates/reef-core/src/coral/mod.rs` (`pub mod needs;`), `crates/reef/src/main.rs` (`reef info` prints the needs of each species in the file)

**Interfaces:**
- Consumes: `body::budget`, `body::Share::all()`, `brain::NAIVE`, `Lamp::default_lamp(p.equipment.surface_par).output(&[1.0; 4])`, `LightField::par`.
- Produces:
  ```rust
  pub struct Needs {
      /// PAR on the face at which a fully extended patch fixes what it burns in a day of the
      /// default schedule, µmol photons per m² per s at full power. `None`: no light is enough.
      pub par_min: Option<f64>,
      /// PAR above which the stress from unused light settles above `bleach_at`. `None`: never.
      pub par_stress: Option<f64>,
      /// The slowest current at which the patch still breaks even under the default lamp, m/s.
      pub flow_min: Option<f64>,
      pub temp_max_c: f64,
      /// Aragonite saturation below which a stony coral lays down nothing; `None` for a soft coral.
      pub omega_min: Option<f64>,
      pub feeds_on: Vec<&'static str>,
  }
  impl SpeciesDef { pub fn needs(&self, p: &Params) -> Needs }
  ```
- How: one patch as stocked (full tissue, `sym_c_m2`, extension 1), the default lamp's spectrum scaled to the PAR tried, reef water of the body tests' `env()` values, current 0.1 m/s unless searched. `par_min` and `flow_min` by bisection (40 halvings) on `fixed − burnt` summed over the 144 ten-minute steps of `default_schedule()`. `par_stress`: the PAR where `ros_k × unused share × (lit share of the day) = repair × bleach_at`, by bisection on the unused share `budget` reports through the patch's stress change. `temp_max_c` is `body.temp_max`; `omega_min` is 1.0 for a stony coral; `feeds_on` is `["particles", "drifting microbes"]`.

- [ ] **Step 1: Write the failing tests** in `needs.rs`:
  ```rust
  #[test]
  fn the_needs_are_finite_and_ordered() {
      for sp in built_in() {
          let n = sp.needs(&Params::default_params());
          let (lo, hi) = (n.par_min.unwrap(), n.par_stress.unwrap_or(f64::INFINITY));
          assert!(lo > 0.0 && lo < 300.0 && lo < hi, "{}: {lo} {hi}", sp.name);
          assert!(n.flow_min.unwrap() < 0.37, "the reference tank's current is enough");
          assert_eq!(n.temp_max_c, sp.body.temp_max);
          assert_eq!(n.omega_min.is_some(), sp.stony.is_some());
      }
  }
  #[test]
  fn more_upkeep_needs_more_light() {
      let mut sp = built_in().remove(0);
      let before = sp.needs(&Params::default_params()).par_min.unwrap();
      sp.body.maint_host *= 2.0;
      let after = sp.needs(&Params::default_params()).par_min;
      assert!(after.is_none_or(|v| v > before));
  }
  #[test]
  fn the_light_it_needs_is_the_light_it_breaks_even_at() {
      // at par_min the day's fixation equals the day's burning to 1%; just below, it does not
  }
  ```
- [ ] **Step 2:** Run `cargo test -p reef-core --release needs`; expect a compile failure (`needs` not found).
- [ ] **Step 3:** Implement `Needs` and `SpeciesDef::needs` as above. A private `day_balance(sp, par, flow, p) -> (f64, f64)` returns the day's fixed and burnt carbon and is what all three tests and both bisections use.
- [ ] **Step 4:** `reef info <file>` prints one line per species after the colonies: `needs: light from 123 µmol photons, current from 0.04 m/s, up to 30 °C, saturation above 1.0; feeds on particles, drifting microbes`. Extend `info_lists_the_colonies` in `crates/reef/tests/cli.rs` to assert the line starts with `needs: light from`.
- [ ] **Step 5:** Run both suites. Record the four numbers per species in the changelog under "Stage 2 Plan B, Task 1: needs" (they are results, not parameters). Commit: `A species states its needs from its body's numbers`.

**Cost:** none per step. `needs` runs 80 × 144 budgets of one patch: under 10 ms.

---

### Task 2: Format 5: the stock in the species record, the new values, the day's totals

**Files:**
- Create: `crates/reef-core/src/save/v4.rs`, `crates/reef-core/species/pocillopora_damicornis/stock.bin`, `crates/reef-core/species/pulsing_xenia/stock.bin` (each the postcard bytes of an empty `Vec<Net>`: one byte `0x00`)
- Modify: `crates/reef-core/src/coral/species.rs`, both `species.toml`, `crates/reef-core/src/coral/mod.rs`, `crates/reef-core/src/save/mod.rs`, `docs/params-changelog.md`

**Interfaces:**
- Produces:
  - `SpeciesDef.stock: Vec<Net>` (`#[serde(default)]`; a species file never holds it). `built_in()` fills it from `include_bytes!("../../species/<name>/stock.bin")` through `pub fn read_stock(name: &str, bytes: &[u8]) -> Result<Vec<Net>, String>`, which refuses bytes that are not exactly a postcard `Vec<Net>` with the message `"<name>: stock.bin is damaged or made for another program"`. `pub fn write_stock(nets: &[Net]) -> Vec<u8>`.
  - `Stony.mature_cells: f64`, `Body.attack_rate: f64`, `Body.attack_cost: f64`, validated as numbers that are not negative.
  - `pub struct DayTotals { pub fixed_c: f64, pub burnt_c: f64, pub eaten_c: f64 }` (mol C, all colonies); `Corals.today: DayTotals`, `Corals.yesterday: DayTotals`, both zero in a new tank. Task 10 fills them.
  - `save::VERSION = 5`; `save/v4.rs` holds the format 4 types as they are in commit `422d677` and `fn upgrade_v4_to_v5`. The upgrade keeps every colony as it is, replaces each species by the built-in of the same name (a species with no built-in keeps its values, gets the defaults below and an empty stock) and sets both totals to zero. `reef migrate` notes: `"species values replaced by the program's; the stock of starter networks added"`.
- Values, frozen in this task's commit before any outcome is seen:

  | Parameter | Value | Unit | Source |
  |---|---|---|---|
  | `[stony] mature_cells` | 60 | fine cells of 3 mm | assumption (a bush about 2.5 cm across; *P. damicornis* broods at a few cm, recalled, not opened) |
  | `[body] attack_rate` | 0.2 | share of the tissue in reach per day at full attack | assumption |
  | `[body] attack_cost` | 2.0e-7 | mol C per m² per s at full attack | assumption (as `ext_cost`) |

- [ ] **Step 1: Write the failing tests.**
  - `species.rs`: `a_damaged_stock_is_refused_by_name` (`read_stock("x", &[5, 1, 2])` is `Err` containing `"x: stock.bin"`; `read_stock("x", &write_stock(&[naive_net()]))` gives one network equal to `naive_net()`; `read_stock("x", &[0])` gives none); `the_built_in_species_carry_their_stock` (`built_in()[0].stock.len()` equals the length read from the file).
  - `save/mod.rs`: `a_format_4_tank_becomes_format_5` (a format 4 world written by the mirror types with one colony loads; the colony's cells, tissue, reserve and network are unchanged; `corals.yesterday == DayTotals::default()`; inventory equal to 1e-12); `an_unknown_species_keeps_its_values` (a format 4 tank whose species is renamed `"mine"` loads with `mature_cells == 60.0` and an empty stock).
  - `crates/reef/src/migrate.rs` tests: the note above appears for a format 4 input.
- [ ] **Step 2:** Run; expect failures to compile.
- [ ] **Step 3:** Write the changelog entry "Stage 2 Plan B, Task 2: values frozen" with the table above, then add the fields, the values, the files and the upgrade.
- [ ] **Step 4:** Migrate the repository's format 4 tank without settling days and replace it: `reef migrate worlds/reference-seed7-stage2-day110.reef --out worlds/reference-seed7-stage2-day110.reef --settle-days 0`. This is a format conversion, not a tank run.
- [ ] **Step 5:** Run both suites; the pinned step tests keep their constants. Commit: `Format 5: species carry their stock; values for breeding and attack frozen`.

**Cost:** none per step.

---

### Task 3: A network from the stock, by command

**Files:**
- Modify: `crates/reef-core/src/world.rs` (the `AddCoral` arm), `crates/reef-core/src/equipment.rs` (doc of `BrainChoice::Stock`), `crates/reef/src/serve/wire.rs` (doc), `crates/reef/src/main.rs` (`reef info` prints the stock's size per species)

**Interfaces:**
- Consumes: `SpeciesDef.stock` (Task 2).
- Produces: `Command::AddCoral { brain: BrainChoice::Stock(n), .. }` gives the colony `species.stock[n]`; refused with `"<species> has no stock network <n> (its stock holds <len>)"` when `n >= len`.

- [ ] **Step 1: Write the failing tests** in `world.rs`: `a_stock_network_is_given_to_the_frag` (push a network `Net::flat` with `COUT_EXTEND` 0.9 into `w.corals.species[0].stock`; `AddCoral` with `Stock(0)` gives a colony whose `net` equals it); change `no stock yet` in the existing refusal test to the new message, asserting it names the species and the length 0.
- [ ] **Step 2:** Run; the first fails, the second fails on the message.
- [ ] **Step 3:** Implement. **Step 4:** Run both suites. **Step 5:** Commit: `A frag may take a network from its species' stock`.

---

### Task 4: Stepping the corals alone, in held water

**Files:**
- Modify: `crates/reef-core/src/world.rs`

**Interfaces:**
- Consumes: the step's parts as they are: the equipment's lamp (`equip.lamp_output`), the light step (`LIGHT_EVERY`), `sense`, `coral_step` (`step % COR_EVERY == 2`), `grow_corals` (`step % GROW_EVERY == 2`), `skeleton_to_rock` at `FLOW_AT`.
- Produces:
  ```rust
  /// The open water's concentrations (mol per m³), its drifting microbes (mol C per m³) and
  /// its temperature, to hold a side world at.
  pub struct HeldWater { pub conc: [f64; N_FIELDS], pub drift_c: f64, pub temp_c: f64 }
  impl World {
      /// What this tank's open water holds now.
      pub fn held_water(&self) -> HeldWater;
      /// Sets the open water to `water`; what that adds is booked as imported, what it takes
      /// away as exported. Drifting microbes are not changed: `drift_c` is what the corals are
      /// told is drifting (see `step_corals_only`).
      pub fn hold_water(&mut self, water: &HeldWater);
      /// One step of the clock, the lamp, the light and the corals only. No microbe eats or
      /// grows, nothing is transported, skimmed, dosed, fed or changed, and the flow field
      /// stays as it is. `water` is put back first (`hold_water`) on every coral step.
      pub fn step_corals_only(&mut self, water: &HeldWater);
  }
  ```
  `step_corals_only` uses the same step numbers as `step` for the light, the corals, growth and the skeleton's turn to rock, and the same cache. The corals' `drift_c` comes from `water`, not from the strains: `coral_water` gains a parameter `drift_c: Option<f64>`.

- [ ] **Step 1: Write the failing tests** in `world.rs`:
  - `held_water_is_booked` (`hold_water` with twice the calcium: the pool holds it, `ledger.imported.ca` rose by the difference, `drift_since(start) < 1e-12`).
  - `corals_alone_step_like_corals_in_the_tank` (two clones of `coral_world(2)` at noon; one does `step()` once from a step number where a coral step falls, the other `step_corals_only` with its own `held_water()`: every colony's cells, reserve and skeleton are equal bit for bit, and the second's strains are untouched).
  - `corals_alone_conserve` (200 `step_corals_only` in `coral_world(2)`: `drift_since(start) < 1e-12`, `check_shape()` and `check_finite()` hold).
  - `corals_alone_repeat_on_any_thread_count` (30 steps on 1, 3 and 4 threads: equal bytes).
- [ ] **Step 2:** Run; expect failures to compile.
- [ ] **Step 3:** Implement by moving the light part and the coral part of `step` into two private functions that both `step` and `step_corals_only` call; `step` must stay byte for byte what it was (the pinned tests show it).
- [ ] **Step 4:** Add `#[ignore]`d `long_cost_of_a_corals_only_day`: one frag in the small world, 8,640 `step_corals_only`, prints the wall time. Do not run it now (Task 11).
- [ ] **Step 5:** Run both suites. Commit: `The corals can be stepped alone in held water`.

**Cost:** nothing in `step`. Expected for the side world: a few seconds per tank day, mostly the light every `LIGHT_EVERY` steps; Task 11 measures it.

---

### Task 5: Selection

**Files:**
- Create: `crates/reef/src/hatch/select.rs`, `crates/reef/src/hatch/mod.rs` (`pub mod select;`), modify `crates/reef/src/lib.rs` (`pub mod hatch;`)

**Interfaces:**
- Consumes: `reef_core::dynamics::perturb_net(net, seed, step, parent_id, p)`, `reef_core::coral::brain::naive_net()`.
- Produces:
  ```rust
  /// The first generation: the naive network, then `n - 1` mutants of it.
  pub fn first_generation(n: usize, seed: u64, p: &Params) -> Vec<Net>;
  /// Indices of `fitness` from best to worst; equal fitness keeps the lower index first.
  /// A fitness that is not finite counts as 0.
  pub fn ranking(fitness: &[f64]) -> Vec<usize>;
  /// The next generation: the best `keep` networks unchanged, in rank order, then mutants
  /// of them, taken in turn, until there are as many as before.
  pub fn next_generation(nets: &[Net], fitness: &[f64], keep: usize, seed: u64, generation: u64, p: &Params) -> Vec<Net>;
  ```
  A mutant is `perturb_net(&mut copy, seed, generation, index_of_the_new_network as u64, p)`.

- [ ] **Step 1: Write the failing tests** in `select.rs`: `the_best_survive_in_order` (fitness `[1.0, 5.0, f64::NAN, 5.0]`: ranking `[1, 3, 0, 2]`; with `keep` 2 the first two of the next generation equal networks 1 and 3); `the_rest_are_mutants_of_the_survivors` (each later network differs from every survivor and from the others, and equals a survivor in at least half its weights); `selection_repeats_for_a_seed` (same arguments, equal result; another seed, another result); `the_first_generation_starts_from_the_naive_network`.
- [ ] **Step 2:** Run `cargo test -p reef --release hatch::select`; expect a compile failure.
- [ ] **Step 3:** Implement. **Step 4:** Run. **Step 5:** Commit: `Hatchery: selection with mutation`.

---

### Task 6: The hatchery

**Files:**
- Create: `crates/reef/src/hatch/side_world.rs`
- Modify: `crates/reef/src/hatch/mod.rs`, `crates/reef/src/main.rs`, `crates/reef/tests/cli.rs`, `docs/params-changelog.md` (section "Hatchery settings")

**Interfaces:**
- Consumes: Task 4 (`HeldWater`, `hold_water`, `step_corals_only`), Task 5, Task 2 (`write_stock`, `read_stock`), `World::add_frag`, `Command::Disturb`, `testutil`-free placement: the first fine cell, row by row from the top, where `Corals::can_place` accepts the species in the rock layer.
- Produces:
  ```rust
  pub struct Settings {
      pub species: String, pub generations: u32, pub population: usize, pub days: u32,
      pub seed: u64, pub threads: usize, pub keep: usize, pub stock: usize,
      pub disturb_per_day: u32, pub water: HeldWater,
  }
  /// The side world all evaluations start from: the smallest tank of `seed` at midnight of
  /// its first day, no colony, its water set to `water`.
  pub fn side_world(seed: u64, water: &HeldWater) -> World;
  /// The steps of day `day` at which the frag is disturbed, sorted: `per_day` of them, by
  /// hash of (seed, day), never the same step twice.
  pub fn disturbances(seed: u64, day: u32, per_day: u32) -> Vec<u64>;
  /// Puts one frag with `net` into a copy of `base`, runs `steps` with the corals alone and
  /// the day's disturbances (radius 6 fine cells, at the frag), and returns its tissue
  /// carbon plus reserve in mol C; 0 if it died.
  pub fn evaluate(base: &World, species: usize, net: &Net, steps: u64, s: &Settings) -> f64;
  pub struct Generation { pub generation: u32, pub best: f64, pub median: f64, pub alive: usize }
  /// Runs the hatchery; calls `report` after every generation. Returns the best `s.stock`
  /// networks of the last generation, best first.
  pub fn run(s: &Settings, report: &mut dyn FnMut(&Generation)) -> Result<Vec<Net>, String>;
  ```
  Command: `reef hatch --species <name> [--generations 50] [--population 32] [--days 10] [--seed 1] [--threads <cores>] [--water <world file>] --out <dir>`. `keep` is a quarter of the population (at least 1), `stock` 16 (at most the population), `disturb_per_day` 3. Without `--water` the water is that of a new small tank. It writes `<dir>/stock.bin` and `<dir>/hatch-log.jsonl` (one line per generation: `generation`, `best`, `median`, `alive`, and a first line with every setting and the program's version), reads `stock.bin` back before reporting success, and prints where to copy it (`crates/reef-core/species/<name>/stock.bin`). It never writes into the source tree itself.
  Evaluations of one generation run in parallel (`rayon`, a pool of `threads`), each on its own copy of the side world stepped on one thread; the result does not depend on `threads`.

- [ ] **Step 1: Write the failing tests.**
  - `side_world.rs`: `a_side_world_conserves_with_a_frag` (evaluate's world over 200 steps: drift below 1e-12); `the_disturbances_repeat_and_differ_by_day`; `a_dead_colony_scores_nothing` (a frag whose tissue is set to nothing before the run scores 0.0); `a_frag_scores_its_tissue_and_reserve` (after 12 steps the score equals `tissue_c() + reserve_c` of the colony).
  - `mod.rs`: `a_run_repeats_on_any_thread_count` (2 generations, 4 networks, 12 steps each, on 1 and 3 threads: equal networks); `the_stock_reads_back` (the bytes written parse with `read_stock` to the networks returned); `the_best_never_gets_worse` (the best fitness of generation 2 is at least that of generation 1: survivors are re-evaluated in the same world, so they score the same).
  - `tests/cli.rs`: `hatch_writes_a_stock` (the one call through the binary: `--population 2 --generations 1 --steps 12`; a hidden `--steps` option overrides `--days` for this test; both files exist, the log has 2 lines).
- [ ] **Step 2:** Run; expect compile failures.
- [ ] **Step 3:** Implement. Write the changelog section "Hatchery settings" with the defaults above, each marked "author's call", before the first real run (Task 11).
- [ ] **Step 4:** Run both suites; check their wall time is still under 8 minutes and report it.
- [ ] **Step 5:** Commit: `The coral hatchery: reef hatch`.

**Cost:** offline only. Estimate, not measured: 10 days × 32 networks × 50 generations is 16,000 tank days of one frag; at a few seconds per tank day that is of the order of ten hours on four cores. Task 11 measures one day first and sets the run's size by it.

---

### Task 7: Pocillopora broods larvae

**Files:**
- Create: `crates/reef-core/src/coral/breed.rs`
- Modify: `crates/reef-core/src/coral/mod.rs`, `crates/reef-core/src/world.rs` (in `grow_corals`' turn, after growth), `crates/reef-core/src/dynamics.rs`, `crates/reef-core/src/measure.rs`

**Interfaces:**
- Consumes: `Corals::frag_shape`, `Corals::can_place`, `World::face_light`/the light field, `dynamics::perturb_net`, `rng::hash64`, `Stony.mature_cells`, the networks' answers of the last sense (`Sensed.exprs`), `brain::COUT_SPAWN`.
- Produces:
  - `Event::CoralSpawned { parent: u32, child: u32, step: u64 }`, written to the log as an event row.
  - `breed::wants_to_spawn(colony: &Colony, sp: &SpeciesDef, exprs: &[[f32; N_OUT]], areas: &[f64]) -> bool`: a living stony colony with at least `mature_cells` cells, the mean of `COUT_SPAWN` over its patches above 0.5, every patch at 90% or more of its full tissue (`host_c_m2 × area`), and a reserve above `reserve_keep × tissue` plus the recruit's starting reserve.
  - `breed::settle(corals, grids, light, parent: usize, seed, step, p) -> Option<u32>`: the recruit's site is chosen by `hash64(seed, step, parent id, 0)` among the fine cells of the parent's layer where a frag can be placed (`can_place`) and whose top is lit (PAR above 0 in the last light field); none, or the patch limit reached: `None`, and nothing changes. Otherwise a colony of the frag's shape with `parent: Some(id)`, the parent's form, the parent's network mutated (`perturb_net(.., seed, step, parent id, p)`), no skeleton, its patches' host and symbiont carbon taken from the parent's patches (each parent patch gives the same share), and a reserve of `reserve_start × its tissue` taken from the parent's reserve.
  - Runs with growth, every `GROW_EVERY` steps, colonies in index order; a colony releases at most one larva per turn. A new colony marks the shapes as changed (`flow_stale`, cache) as growth does.

- [ ] **Step 1: Write the failing tests** in `breed.rs` (tiny worlds, the helpers of `coral::testutil`):
  - `a_larva_is_made_of_its_parent` (inventory before and after `settle` equal to 1e-12; the parent's tissue fell by exactly the recruit's tissue, its reserve by the recruit's reserve; the recruit's skeleton is 0).
  - `a_thin_parent_does_not_spawn` (one patch at 80% tissue: `wants_to_spawn` is false; at 95% with all else met: true); `a_small_or_unwilling_colony_does_not_spawn` (59 cells; spawn output 0.4).
  - `no_larva_without_room` (`max_patches` set to the colonies' count: `settle` is `None` and the world's bytes are unchanged; the same with every free cell dark).
  - `the_child_inherits_a_mutated_network` (the child's network differs from the parent's in between 5% and 40% of its weights; `parent == Some(parent id)`).
  - `a_recruit_fills_its_disc_before_it_grows` (a recruit given skeleton for 12 of its 13 cells does not grow at the next growth turn; with 18 cells' worth it does).
  - `a_dead_recruit_becomes_rock_and_the_books_close` (a recruit killed at once: `skeleton_to_rock` turns its cells to rock; inventory to 1e-12).
  - in `world.rs`: `spawning_repeats_on_any_thread_count` (a mature colony whose network always answers spawn 1.0, 2 growth turns reached by setting `w.step`, on 1, 3, 4 threads: equal bytes, one `CoralSpawned` event per turn).
- [ ] **Step 2:** Run; expect compile failures. **Step 3:** Implement. **Step 4:** Run both suites; pinned tests unchanged.
- [ ] **Step 5:** Changelog entry "Stage 2 Plan B, Task 7: larvae" with the rules above and the three numbers that are rules, not parameters (0.5, 90%, one larva per turn), each marked "author's call". Commit: `Pocillopora broods larvae from its own tissue`.

**Cost:** one check per colony per growth turn; a placement search over the layer's fine cells only when a colony spawns.

---

### Task 8: Xenia splits

**Files:**
- Modify: `crates/reef-core/src/coral/breed.rs`, `crates/reef-core/src/coral/soft.rs` (only to report which stalk is new), `crates/reef-core/src/world.rs`, `crates/reef-core/src/dynamics.rs`, `crates/reef-core/src/measure.rs`

**Interfaces:**
- Consumes: `soft::reshape`'s result; `Soft.spread_cells`; `dynamics::perturb_net`.
- Produces:
  - `soft::Reshaped::Grew` carries the index of a newly started stalk, if any (`new_stalk: Option<usize>`).
  - `breed::split(corals, colony: usize, stalk: usize, seed, step, p) -> Option<u32>`: if the stalk's nearest other stalk of its colony is more than `spread_cells / 2` fine cells away (column distance) and the tank's patch limit allows a colony more, the stalk's cells with their tissue become a colony of their own, with `parent: Some(id)`, the form, a share of the parent's reserve equal to its share of the tissue, and the parent's network mutated. Otherwise `None` and nothing changes.
  - `Event::CoralSplit { parent: u32, child: u32, step: u64 }`.

- [ ] **Step 1: Write the failing tests** in `breed.rs`: `a_far_stalk_becomes_its_own_colony` (stalks 5 columns apart with `spread_cells` 8: split; cells, tissue and reserve of both add up to the parent's before, to 1e-12; `Corals::check` holds); `a_near_stalk_stays` (4 columns apart: `None`); `a_full_tank_keeps_the_stalk` (the patch limit reached: `None`, bytes unchanged); `the_split_off_colony_has_a_mutated_network`; in `world.rs`: `a_split_is_logged_and_repeats` (1, 3, 4 threads).
- [ ] **Step 2:** Run; expect failures. **Step 3:** Implement. **Step 4:** Both suites.
- [ ] **Step 5:** Changelog entry (rule: half of `spread_cells`, from the master plan). Commit: `A xenia stalk far from its colony becomes a colony`.

---

### Task 9: Attack

**Files:**
- Modify: `crates/reef-core/src/coral/brain.rs`, `crates/reef-core/src/coral/body.rs`, `crates/reef-core/src/world.rs` (`coral_step`, the cache), `crates/reef-core/src/dynamics.rs`, `crates/reef-core/src/measure.rs`

**Interfaces:**
- Consumes: `Body.reach_cells`, `Body.attack_rate`, `Body.attack_cost`, `brain::COUT_ATTACK`, the cache's `foreign`.
- Produces:
  - `Corals::contacts(&self) -> Vec<Contact>` with `pub struct Contact { pub attacker: (u32, u32), pub victim: (u32, u32) }` (colony index, cell index): every pair of living patches of different colonies in the same layer within the attacker's `reach_cells` (Euclidean, fine cells), sorted. Cached with the shapes, as `foreign` is.
  - In the body's budget (`prepare`, rule 7): a patch's upkeep gains `attack_cost × attack level × area × dt` when the patch has a victim in reach (`PatchEnv` gains `in_reach: bool`); otherwise attack costs nothing.
  - In `coral_step`, after all budgets are applied and in the contacts' order: each victim patch loses `attack_rate × level × dt_day` of its host and symbiont tissue per attacker patch in reach, at most what it holds; the loss goes to particles (`PomC`, `PomN`, `PomP`) as shed tissue does. The attacker gains nothing.
  - `Event::CoralAttacked { attacker: u32, victim: u32, step: u64, lost_c: f64 }`, at most one per pair of colonies and tank hour.
  - The naive network answers 1e-4 for attack (`Net::flat`'s floor): a naive colony therefore damages a neighbour by a ten-thousandth of the rate. Recorded in the changelog as known.

- [ ] **Step 1: Write the failing tests.** `brain.rs`: `contacts_are_the_patches_in_reach` (two colonies 2 fine cells apart with reach 3: contacts both ways; 5 apart: none; same colony: none; other layer: none). `body.rs`: `attack_costs_only_with_a_victim_in_reach`. `world.rs`: `an_attack_returns_tissue_to_the_water` (victim's tissue falls by rate × level × dt per attacker patch; the pool's particles rise by the same carbon, nitrogen and phosphorus; drift below 1e-12; the attacker's tissue is unchanged and its reserve fell by the cost); `attack_repeats_on_any_thread_count`; `a_colony_does_not_attack_itself`.
- [ ] **Step 2:** Run; expect failures. **Step 3:** Implement. **Step 4:** Both suites; pinned tests unchanged.
- [ ] **Step 5:** Changelog entry. Commit: `Corals attack the tissue in their reach`.

**Cost:** per coral step, one pass over the contacts; none where no two colonies are in reach.

---

### Task 10: The day's totals, and feeding in fast forward

**Files:**
- Modify: `crates/reef-core/src/world.rs` (`coral_step` adds to `corals.today`; at `FLOW_AT` `yesterday = today`, `today = 0`), `crates/reef-core/src/measure.rs` (the `corals` log row gains `"day": {fixed_c, burnt_c, eaten_c}` of yesterday), `crates/reef/src/serve/maintenance.rs`, `crates/reef/src/serve/sim.rs`, `crates/reef/src/migrate.rs`

**Interfaces:**
- Consumes: `DayTotals` (Task 2), `ColonyOut.fixed_c`, `.burnt_c`, `.eaten_c` plus the particles' carbon taken, `equipment.feed_g_per_100l_day`, `equipment.food_c`, `Command::SetFeeder`.
- Produces:
  - `pub fn coral_feed_g(world: &World) -> f64` in `maintenance.rs`: `(yesterday.eaten_c + max(0, yesterday.burnt_c − yesterday.fixed_c)) / food_c`, at most `feed_g_per_100l_day × pool litres / 100`, and 0 without a living colony.
  - `pub fn feed_for_the_day(world: &mut World)`: sets the feeder to one feeding at 12:00 of `coral_feed_g` grams, or to none when that is 0. Fast forward (`sim.rs`) and the settling days of `reef migrate` call it at the first step of every tank day. `restore` puts the key holder's feeder back as before.
  - Calcium and alkalinity are dosed in fast forward as live: `fast_forward_rules` does not touch the dosers (asserted, not changed).

- [ ] **Step 1: Write the failing tests.** `world.rs`: `the_days_totals_roll_over` (after a coral step `today.fixed_c` equals the sum of the colonies' `fixed_c`; at `FLOW_AT` it moves to `yesterday` and `today` is zero; the totals survive a save and load). `maintenance.rs`: `corals_are_fed_what_they_ate_and_lacked` (`yesterday = {fixed 1, burnt 3, eaten 0.5}` mmol: `coral_feed_g == 2.5e-3 / food_c`); `a_hungry_tank_is_fed_up_to_the_limit` (`eaten 0`, a deficit worth more than the limit: exactly the limit); `no_corals_no_food` (no living colony: 0, feeder empty); `the_key_holders_feeder_comes_back`; `fast_forward_leaves_the_dosers`.
- [ ] **Step 2:** Run; expect failures. **Step 3:** Implement. **Step 4:** Both suites.
- [ ] **Step 5:** Changelog entry: the rule, and that the limit is the existing `feed_g_per_100l_day`. Commit: `Fast forward feeds the corals what they ate and lacked`.

---

### Task 11: The long runs, once, on demand (not part of building)

Run only when Tasks 1 to 10 are complete and the owner says so. Each result goes into `docs/gates-stage2.md`, section "Plan B: hatchery and first colonies", with the command, date, machine and wall time.

- [ ] **Step 1: One side-world day, timed.** `cargo test -p reef-core --release long_cost_of_a_corals_only_day -- --ignored --nocapture`. From it, set the hatchery run's size so that one species takes at most 6 hours on the machine in use; record the size chosen and why.
- [ ] **Step 2: Naive colonies in the tank, looked at before any hatchery run** (the master plan's order). One frag of each species, naive, on rock in the migrated tank, 10 tank days by `reef run` with the log on. Record per colony and day: alive, cells, tissue, reserve, the day's fixed and burnt carbon. This is the first time a colony lives for days; the calibration's probe held the frag still. If a naive colony starves here, stop and tell the owner before running the hatchery: the calibration, not the network, is then the open question.
- [ ] **Step 3: The hatchery, once per species**, with `--water worlds/reference-seed7-stage2-day110.reef`. Copy each `stock.bin` into its species folder, commit it with its `hatch-log.jsonl` under `docs/hatch/<species>/`. Record best and median fitness of the first and last generation.
- [ ] **Step 4: Stock against naive.** The same 10 days as Step 2 with `Stock(0)` networks beside naive ones. Record the same numbers, and for one stock colony the hourly mean extension and pulsing over the last day (does it extend by day, pulse by day). No verdict is fixed in advance; what it shows is reported as found.
- [ ] **Step 5:** Both normal suites once more, wall time reported. Commit: `Plan B: hatchery stock and the first colonies, recorded`.

## Risks

- **The hatchery may find nothing.** Fitness rewards survival and growth only; stage 1 found evolution idle. A stock no better than naive is a possible, honest outcome (Step 4 shows it).
- **Nitrogen.** The migrated tank's water holds almost no ammonia or nitrate. Tissue and symbionts need nitrogen to grow; colonies may live and not grow. Step 2 shows it. Feeding in fast forward (Task 10) is the model's only answer so far.
- **Pocillopora's margin is small** (1.12 naive, 1.18 extended, on a frag held still) and depends on `o2_excess_max`, an unsourced value. Slow water starves it.
- **Hatchery time** is an estimate; the light step in a side world is not yet measured.
- **Recruits as large as a frag.** A real larva is about a millimetre; the model's smallest stony colony is a disc of 13 fine cells, 3 cm deep. A parent pays a frag's worth of tissue per larva, so spawning is rare and costly here. A smaller start shape would be a change to Plan A's shapes.
- **Mutation uses the microbes' settings** (`microbe.mut_frac`, `microbe.mut_sigma`), as the master plan fixed. Corals may want their own.

## Not in this plan

- Corals on the wire, the view, species sheets' text and layout, the key holder's stocking controls, the stage 2 gates and report: Plan C.
- Water that varies over the day in the side world; several frags or species in one side world; a hatchery that scores behaviour.
- Larvae that drift, settle later or cross layers; sexual reproduction; a recruit smaller than a frag.
- Any use of a GPU: selection of small networks in a CPU simulation does not need one.
