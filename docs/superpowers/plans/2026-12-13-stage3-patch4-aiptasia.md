# Stage 3, patch 4: Aiptasia Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The glass anemone *Exaiptasia diaphana* lives in the tank as one simulated polyp per
real polyp: an animal that opens, closes on touch, creeps, tears off foot pieces that grow,
stings corals and bleaches, whose physiology is the corals' own code.

**Architecture:** Each polyp has two halves (design section 1). The animal half is a new
`Polyp` record in `Animals::polyps`. It holds the place, stage, dials and rule state, and no
carbon. The tissue half is a colony in `Corals::colonies` with `BodyPlan::Anemone` and
`CoralBehaviour::Polyp(out)`: the corals' step runs it with every other colony (light,
symbionts, uptake, catch, attack, books). The coral step does not decide for it; it takes the
outputs `out` that the polyp's rule wrote. The new code is the body's shape on the fine grid
(`coral/anemone.rs`), the rule and its life events (`animal/polyp.rs`), the joins between the
two halves, format 27, the wire picture and the sprite.

**Tech Stack:** Rust workspace (`reef-core`, `reef`). Saves are postcard, with each old format
frozen in `crates/reef-core/src/save/vN.rs`. The page is in `crates/reef/client/js/` with node
tests in `crates/reef/client-tests/`. Release builds only.

**Corrections of 2026-12-18 (before Task 1).** The plan was written before master gained the
plating Montipora (format 26) and the coral-colour work (protocol 12). Corrected throughout:
Aiptasia is **format 27** (format 26 frozen in `save/v26.rs`) and **protocol 13**; the built-in
coral species are four, `["pocillopora_damicornis", "pulsing_xenia", "montipora_capricornis",
"exaiptasia_diaphana"]` (the order in `coral/species.rs::built_in`); every match on `BodyPlan` and
`CoralRule` covers `StonyPlating`/`Montipora` as well as the anemone. A polyp stings a Montipora
as it stings any coral (the attack step does not look at the victim's plan; a stony cell stripped
of tissue is left as bare skeleton, as for Pocillopora), and the Montipora does not sting back
(its `reach_cells` is 0: no sweepers). Corals do not touch polyps (design 4: only animals do).
New changelog entries go at the end of `docs/params-changelog.md`, after the 2026-12-13 entries.

**Spec:** `docs/superpowers/specs/2026-12-13-stage3-patch4-aiptasia-design.md` (approved by the
owner 2026-12-13), with `docs/handoff-stage3-patch4.md` section 2. Patterns to follow:
- the amphipod plan (`docs/superpowers/plans/2026-12-11-stage3-patch3b-amphipods.md`): species
  file, rule, format bump with the old format frozen, sprite;
- `World::seed_rock_trochus` (in `world.rs`; search by name, line numbers move): an animal from live rock;
- `coral/drift.rs`: pieces adrift.

## Global Constraints

- Build and test in release only: `cargo test -p reef-core --release`, `cargo test -p reef --release`.
- Both normal suites together under 8 minutes on this machine. Unit tests run on tiny worlds for
  a few steps; no test runs a tank day (8,640 steps).
- The node test `rockform` "forming_the_longest_tank_takes_under_half_a_second" fails under load
  on this machine. Name it in reports; don't chase it.
- No multi-day run except the one in Task 9, run once when the patch is complete (CLAUDE.md,
  stage 3 exception).
- Every species number is `{ value, unit, source }`. A source not opened is an "assumption"; a
  value chosen without one is "author's call". Every new number gets its
  `docs/params-changelog.md` entry before any run uses it. No value is tuned after an outcome is
  seen without a changelog entry.
- The books close (C, N, P, O, Si, Ca) through every new path: creep, piece, sting, catch,
  removal, regrowth, death, letting go, settling, export, migration. A run gives the same result
  at any thread count; every random draw is keyed by `(seed ^ SALT, step, id)`.
- No outbreak mode and no count limit (design, anti-goals). Anemone colonies are not counted in
  `Corals::n_patches` against `coral.max_patches`, and nothing replaces that limit.
- One copy of the coral physiology: `coral/body.rs` is not split or copied; new code calls it.
- Panels show short labels and values, no prose (standing rule).
- `animal::N_DIALS` is 6: the polyp's rule has at most six dials. Its other numbers are fixed
  species data in `[anemone]`.
- Commit and push to `claude/intelligent-mayer-c3221n` after each task.

## Review Focus

1. **A polyp outlives its colony, or the reverse.** The colony dies in a coral step (starvation,
   heat, attack) while the polyp is mid-creep, or the colony is taken by `RemoveCoral` or by a
   stalk-cut path. Expected: the polyp is gone in the same step, with no dangling `colony` id,
   and `World::check_shape` names any orphan. Tested in Task 5
   (`a_dead_colony_takes_its_polyp_with_it`) and Task 3 (`check_names_an_orphan_polyp`).
2. **Nowhere to stand.** A creep, a torn piece, a regrowth, a settling piece or the migration's
   one polyp meets no free rock surface. This covers side panes, sand only, the front layer
   without front rock, and a foot boxed in by corals and polyps. Expected: the polyp stays where
   it is; a piece that cannot be placed stays part of its parent (nothing is torn); regrowth
   leaves nothing; the migration gives none. Tested in Tasks 5 and 6.
3. **Save and load mid-life.** A tank is saved with a creeping polyp, a fresh piece and a polyp
   adrift. Expected: after the load every polyp finds its colony or piece by id, the next steps
   match an unsaved twin step for step, and `World::check_shape` passes. Tested in Task 6
   (`a_tank_with_polyps_in_every_state_reads_back_the_same`).
4. **Remove at the wrong moment.** The keeper removes a polyp that is adrift, a piece one step
   old, or a polyp whose regrowth draw finds the foot cell taken. Expected: an adrift polyp goes
   with its piece (exported); a piece is removed like any polyp; regrowth that cannot stand
   leaves nothing; the books close. Tested in Task 5.
5. **An outbreak.** A few hundred polyps, most of them touching each other. Expected: no stinging
   between polyps, and no polyp creeps into another or into a coral. The cost per tank day is
   measured in Task 9; Task 5 has a unit test with 50 packed polyps on a tiny world for a few
   steps (`packed_polyps_neither_sting_nor_overlap`).

---

### Task 1: Source the numbers

**Files:**
- Create: `docs/tasks/2026-12-13-aiptasia-sources.md`
- Modify: `docs/params-changelog.md`

**Interfaces:**
- Produces: one table row per number below, each with its value, unit, source and how the source
  was read (full text, abstract, snippet, not opened). Tasks 2 and 4 copy these into the species
  files unchanged.

- [ ] **Step 1: Read and record.** For every row of the design's section 9 table, find a
  readable source and record the number. Where none can be read, write it down as an assumption
  or the author's call, with the reason. The rows:
  - adult column height, crown span, foot diameter (mm);
  - host and symbiont carbon per tissue area (mol C m⁻²); photosynthesis, respiration and
    assimilation, as `[body]` names them (`pmax`, `maint_host`, `maint_sym`, `assim`, ...);
  - `catch_copepods` (m³ per m² per s), else Pocillopora's, marked;
  - `reach_cells`, `attack_rate` (per day), `attack_cost`;
  - `extend_s`, `retract_s`;
  - creeping: moves per week fed and starved, distance per move fed and starved (Bedgood et al.
    2020: about 4.9 moves of about 16 mm fed, about 16 moves of about 39 mm starved), creep
    speed (mm per h), the effects of blue and of strong white light (Sci. Rep. 2023,
    PMC10587101; Strumpen et al. 2022);
  - letting go per day (Lam et al. 2017: rare; rate an assumption);
  - pedal laceration: chance per move, the share of tissue a piece takes, the reserve threshold;
  - days from piece to tentacles (young) and to adult;
  - regrowth chance after removal (keepers' reports);
  - polyps a new tank's rock brings.
- [ ] **Step 2: Freeze.** Add a changelog entry "2026-12-18: Aiptasia's numbers (stage 3,
  patch 4)" at the end of the changelog, after the 2026-12-13 entries, listing every value. It says the values were frozen before any outcome was seen.
- [ ] **Step 3: Commit** `docs/tasks/2026-12-13-aiptasia-sources.md docs/params-changelog.md`
  with "Patch 4: Aiptasia's numbers, sourced and frozen".

### Task 2: The tissue half: anemone body plan, species file, shape

**Files:**
- Create: `crates/reef-core/src/coral/anemone.rs`
- Create: `crates/reef-core/species/exaiptasia_diaphana/species.toml`, `sheet.toml`
- Modify: `crates/reef-core/src/coral/species.rs` (`BodyPlan`, `SpeciesDef`, `validate`, `built_in`)
- Modify: `crates/reef-core/src/coral/controller.rs` (`CoralBehaviour`, `use_rules`)
- Modify: `crates/reef-core/src/coral/rule.rs` (`CoralRule`)
- Modify: `crates/reef-core/src/coral/mod.rs` (`n_patches`, `check`, `add_frag_of` refuses anemone)
- Modify: `crates/reef-core/src/coral/brain.rs` (`foreign`, `contacts`)
- Modify: `crates/reef-core/src/world.rs` (`patch_envs` crown areas; `grow_corals`/`spawn_corals` skip)

**Interfaces:**
- Produces:
  - `BodyPlan::Anemone` (appended last).
  - `SpeciesDef::anemone: Option<Anemone>`.
  - `pub struct Anemone { pub polyp: String, pub foot_cells: f64, pub column_cells: f64,
    pub crown_cells: f64, pub crown_m2_per_cell: f64, pub young_at_days: f64, pub adult_at_c: f64,
    pub piece_share: f64, pub creep_cells_per_h: f64, pub blue_move_gain: f64,
    pub light_move_cut: f64, pub move_cells_fed: f64, pub move_cells_starved: f64,
    pub tear_hunger: f64, pub regrow_chance: f64, pub let_go_per_day: f64, pub rock_brings: f64,
    pub attach_per_hour: f64, pub adrift_max_days: f64 }`.
    Here `polyp` is the animal species' name, the back-reference. Values from
    `docs/tasks/2026-12-13-aiptasia-sources.md` sections 3.2 (with the two drift keys listed
    after it) as revised by the owner on 2026-12-18 (`young_at_days` replaces `young_at_c`,
    `tear_hunger` replaces `tear_most`). Task 2 checks that `cells_for` at `adult_at_c` gives the
    sources' adult shape (crown cells among the body cells).
  - `CoralRule::Anemone` (no dials; `decide` returns `[0.0; N_OUT]` and is never called for a
    `Polyp` behaviour).
  - `CoralBehaviour::Polyp([f32; N_OUT])` (appended last): `answers` repeats the array for every
    input; `mutated` clones; `is_valid` means finite and in 0..=1. `use_rules` leaves it alone.
  - `pub fn Corals::is_anemone(&self, colony: &Colony) -> bool`.
  - `pub fn anemone::cells_for(tissue_c: f64, an: &Anemone) -> usize`: the cells a body of
    `tissue_c` covers, 1 for a fresh piece and up to `foot + column + crown` at `adult_at_c`.
  - `pub fn anemone::body_cells(fine: &Fine, occ: &Occupancy, foot: (usize, usize), normal: f32, n: usize, own: &HashSet<(usize, usize)>) -> Vec<(usize, usize)>`:
    the foot cell first, then the column stepping along `normal` (radians, 0 = up, as
    `Stalk::angle`), then the crown widened sideways at the top. The body stops early at a cell
    that is not water or is taken by someone else (`own` holds its own present cells).
  - `pub fn anemone::crown_areas(colony: &Colony, an: &Anemone) -> Vec<f64>`: per cell,
    `crown_m2_per_cell` for crown cells and 0 elsewhere (as `soft::crown_areas`).
  - `pub fn anemone::reshape(corals: &mut Corals, i: usize, grids: [&Grid; 2], foot: (usize, usize), normal: f32) -> (Vec<(usize, usize)>, Vec<(usize, usize)>)`:
    rebuilds colony `i`'s cells from `foot` for its tissue. Tissue, symbionts, `touch`, `stress`,
    `pigment` and `light_mean` are spread over the new cells in proportion, and their sums do not
    change. Occupancy is marked `SOFT`. Returns `(freed, taken)` for `World::shape_changed`.

- [ ] **Step 1: Write the failing tests.**
  - In `coral/species.rs`: `the_anemone_species_loads_and_validates`. Built-in names become
    `["pocillopora_damicornis", "pulsing_xenia", "montipora_capricornis", "exaiptasia_diaphana"]`
    (`built_in` today pairs each species file with its `stock.bin`; the anemone has no stock, so
    its entry holds an empty `stock`, and nothing reads a stock for it); the anemone has
    `plan == BodyPlan::Anemone`, `stony.is_none()`, `soft.is_none()`, `dials.is_empty()`,
    `anemone.polyp == "aiptasia"`, and `rule == CoralRule::Anemone`.
    `an_anemone_plan_needs_an_anemone_table`: a copy of the file without `[anemone]` is refused.
  - In `coral/anemone.rs`:
    - `a_body_grows_from_one_cell_to_the_adult_shape`: `cells_for(0.0, an) == 1`;
      `cells_for(an.adult_at_c, an) == (foot + column + crown) as usize`; the count never falls
      as carbon rises.
    - `the_column_stands_out_along_the_rock_normal`: on a tiny rock grid with a top surface and
      a right-facing wall, `body_cells` from a foot on each gives a column going up, and one
      going right.
    - `a_body_stops_at_a_coral`: a `CORAL` cell in the column's path → the cells end before it.
    - `reshaping_moves_tissue_and_keeps_its_sums`: the sums of `host_c`, `sym_c` and `reserve_c`
      are equal before and after; the freed and taken cells are disjoint and match the
      occupancy.
  - In `coral/brain.rs`: `polyps_neither_feel_nor_sting_polyps`. Two anemone colonies side by
    side give `foreign()` all zeros and `contacts()` empty. An anemone beside a xenia gives
    contacts both ways when both have reach. An anemone beside a Montipora (reach 0) gives
    contacts from the anemone to the Montipora only.
  - In `coral/mod.rs`: `anemone_cells_do_not_count_against_the_patch_limit`, where `n_patches()`
    is unchanged by an anemone colony. Also `the_shop_cannot_place_an_anemone`: `add_frag` of
    the anemone species is refused. And `a_frag_cannot_be_set_into_a_polyp`: an anemone
    colony's cells are refused to a Pocillopora frag.
  - In `coral/controller.rs`: `use_rules_leaves_a_polyp_alone`.
- [ ] **Step 2: Run them** with `cargo test -p reef-core --release anemone polyp_alone patch_limit`.
  They fail to compile, or with missing species.
- [ ] **Step 3: Implement.**
  - Write the species file from Task 1's numbers: `[body]` as Pocillopora's and Xenia's; no
    `[[dial]]` and no `[[form]]` pigments unless sourced; one colour form "brown".
  - Write `sheet.toml` as xenia's: short labels and values.
  - In `validate`: `plan == Anemone` ⇔ `anemone.is_some()`, with `stony` and `soft` both
    `None`.
  - Anemone colonies' cells are marked `SOFT` in the occupancy (no new kind): the occupancy
    kind match in `coral/mod.rs` (`StonyBranching | StonyPlating` → `CORAL`/`DEAD`,
    `SoftStalked` → `SOFT`) gains `Anemone` → `SOFT`. `check` accepts this.
  - Every other match on `BodyPlan` or `CoralRule` (`coral/rule.rs`, `controller.rs`,
    `skeleton.rs`, `species.rs`, the `reef` crate's `serve/frame.rs`) covers the anemone beside
    Montipora; none uses a wildcard that would let the anemone through as a stony coral.
  - `patch_envs` adds `anemone::crown_areas` where it adds the soft crowns.
  - `foreign` and `contacts` skip a pair when both colonies are anemones.
  - `grow_corals`, `spawn_corals`, `drift::let_go` and the hatchery's species loop skip anemone
    colonies and species by plan. `let_go` already needs `soft`, so it skips them on its own.
- [ ] **Step 4: Run the tests again; they pass.** Then run the whole `cargo test -p reef-core --release`:
  existing tests that list the built-in coral species change to four names (the count 3 → 4 in
  `the_built_in_species_load_and_validate`), and nothing else changes.
- [ ] **Step 5: Commit** "Patch 4: the anemone body plan, its species file and its shape on the grid".

### Task 3: The animal half: `Polyp`, the species, the joins

**Files:**
- Create: `crates/reef-core/src/animal/polyp.rs`
- Create: `crates/reef-core/animals/aiptasia/species.toml`, `sheet.toml`
- Modify: `crates/reef-core/src/animal/mod.rs` (`Animals::polyps`, `PartialEq`)
- Modify: `crates/reef-core/src/animal/species.rs` (`AnimalPlan::Polyp`, `touches_anemones`, file shape, `built_in_animals`)
- Modify: `crates/reef-core/src/animal/rule.rs` (`Rule::Aiptasia`, its dial names)
- Modify: `crates/reef-core/animals/trochus/species.toml`, `animals/elasmopus/species.toml` (`touches_anemones = true`)
- Modify: `crates/reef-core/src/world.rs` (`check_shape`, `check_finite`)

**Interfaces:**
- Consumes: Task 2's `Anemone`, `CoralBehaviour::Polyp`, `Corals::is_anemone`, `anemone::body_cells`.
- Produces:
  - `pub struct Polyp { pub id: u64, pub species: u16, pub colony: u32, pub layer: Layer, pub foot: (u16, u16), pub normal: f32, pub stage: u8, pub age_s: f64, pub dials: Dials, pub state: PolypState, pub adrift: bool }`.
    `stage` is 0 piece, 1 young or 2 adult.
  - `pub struct PolypState { pub out: [f32; N_OUT], pub creep_dir: f32, pub creep_left: f32, pub since_touch_s: f64 }`.
  - `Animals::polyps: Vec<Polyp>`, saved, and compared in `PartialEq`.
  - `AnimalPlan::Polyp`; `Rule::Aiptasia` with
    `dial_names() == ["ext_lit", "ext_dark", "touch_ext", "move_per_h", "hunger_move", "tear_per_h"]`.
  - `AnimalDef::touches_anemones: bool`: file key `touches_anemones`, false by default.
  - `AnimalDef::tissue: Option<String>`: the coral species' name, required for plan `Polyp`.
    For plan `Polyp`, the file's `body`, `stage` and `food` tables are refused, and the def holds
    `AnimalBody::none()`, a new constructor with every amount 0.
  - `pub fn World::polyp_of_colony(&self, colony_id: u32) -> Option<usize>`.
  - `pub fn World::new_polyp(&mut self, species: u16, layer: Layer, foot: (usize, usize), normal: f32, host_c: f64, sym_c: f64, reserve_c: f64, dials: Dials, stage: u8) -> Result<u64, String>`:
    makes the colony (`behaviour: CoralBehaviour::Polyp(start)`, cells from
    `anemone::body_cells`) and the polyp, and links them. Books nothing; callers book.
    `start` is the rule's output for a closed polyp.
  - `World::check_shape` names a polyp without a living colony or piece of that id, an anemone
    colony or piece without exactly one polyp, and a polyp whose `foot` is not its colony's
    first cell.

- [ ] **Step 1: Write the failing tests.**
  - `animal/species.rs`: `aiptasia_loads_as_a_polyp` checks plan `Polyp`, rule `Aiptasia`,
    `represents == 1`, `tissue == Some("exaiptasia_diaphana")` and the dial names above.
    `trochus_and_amphipods_touch_anemones_copepods_and_worms_do_not`. Built-in animal names
    become `[tisbe, trochus, capitella, elasmopus, aiptasia]`.
  - `world.rs`:
    - `a_new_polyp_is_one_colony_and_one_animal`: `new_polyp` on a tiny world gives one anemone
      colony and one polyp; `polyp_of_colony(colony) == Some(0)`; the polyp's `foot` is the
      colony's first cell; `check_shape` passes.
    - `check_names_an_orphan_polyp`: removing the colony by hand makes `check_shape` return an
      error naming the polyp's id.
- [ ] **Step 2: Run** `cargo test -p reef-core --release aiptasia polyp anemones`; they fail.
- [ ] **Step 3: Implement** the types, the loader and the checks. Write the species file from
  Task 1: the dials with start, min and max, each sourced or marked. Write the sheet.
- [ ] **Step 4: Run the tests again; they pass.** Then run the full core suite; the expected
  changes are the species lists.
- [ ] **Step 5: Commit** "Patch 4: the polyp, the animal half of Aiptasia".

### Task 4: The rule: open, close, sting, bleach; touch

**Files:**
- Modify: `crates/reef-core/src/animal/polyp.rs` (senses and decide)
- Modify: `crates/reef-core/src/world.rs` (`animals_turn` calls `polyps_turn`; new `touch_polyps`)

**Interfaces:**
- Consumes: Task 3's `Polyp` and `World::polyp_of_colony`; the coral brain inputs
  (`brain::colony_inputs`, `CIN_*`).
- Produces:
  - `pub struct PolypSenses { pub light: f32, pub light_mean: f32, pub blue_share: f32, pub hunger: f32, pub stress: f32, pub touch: f32, pub coral_in_reach: bool }`.
    The values come from the colony's cells: light, light_mean, stress and touch are crown means
    and maxima as their names say; hunger is `1 − reserve / (reserve_max × tissue)`; blue_share
    is the share of the crown light in bands below 500 nm.
  - `pub fn World::polyp_senses(&self, i: usize) -> PolypSenses`.
  - `pub fn polyp::decide(s: &PolypSenses, d: &Dials, body: &Body) -> [f32; N_OUT]`, pure:
    - `COUT_EXTEND`: `ext_lit` when lit (`light >= 0.05` on the `CIN_LIGHT` scale), else
      `ext_dark`, raised toward 1 by `hunger` (author's call: `max(base, hunger)`), and
      `touch_ext` while `touch > 0` or `stress >= 0.5`.
    - `COUT_FEED`: equal to the extension.
    - `COUT_ATTACK`: 1.0 when `coral_in_reach` and the extension is above 0.05, else 0.
    - `COUT_EXPEL`: as `CoralRule::decide`, stress above `body.bleach_at`.
    - `COUT_MUCUS`: as `CoralRule::decide`.
    - Spawn and pulse are 0.
  - `fn World::polyps_turn(&mut self)`, every step: senses, decides, and writes `out` into
    `state.out` and the colony's `CoralBehaviour::Polyp`. The cadence is every step (author's
    call) so a touch closes within one step.
  - `fn World::touch_polyps(&mut self)`, every step before `polyps_turn`. For every animal in
    `list` and `foragers` whose def has `touches_anemones` and that stands in the same coral
    layer (`on_face` counts as front, as in `catch_animals`): if any anemone cell lies in the
    3×3 fine neighbourhood of its fine cell, set `touch = 1.0` on all cells of that colony. No
    tissue is lost.

- [ ] **Step 1: Write the failing tests** (pure tests in `polyp.rs`, world tests in `world.rs`).
  - `a_polyp_opens_in_light_and_when_hungry`: in light, the extension is `ext_lit`; in the dark
    and fed it is `ext_dark`; in the dark and hungry (`hunger = 1`) it is 1.
  - `a_touch_closes_it_to_touch_ext`.
  - `it_stings_only_a_coral_in_reach_and_only_when_open`.
  - `a_polyp_beside_montipora_stings_it_and_is_not_stung_back`: after one coral step the
    Montipora cells in reach have lost tissue, the polyp's cells none, and the drift is below
    1e-12.
  - `it_bleaches_as_a_coral_does`: the expel output equals `CoralRule::Pocillopora`'s for the
    same stress.
  - `an_amphipod_beside_it_closes_it_fast_and_it_reopens_slowly`: a polyp at full extension and
    an elasmopus put beside it. After one world step every cell has `touch == 1`, and the
    extension has fallen by `min(ext, DT_S / retract_s)`. Then the amphipod is moved away. After
    `n` steps the extension has risen by at most `n × DT_S / extend_s`.
  - `a_copepod_beside_it_does_not_close_it`: tisbe in the same place leaves `touch == 0`.
  - `a_polyp_catches_a_copepod_with_closed_books`: a tisbe in its crown cell and a forced
    catch draw. The copepod leaves the list, the colony's prey carbon equals the copepod's, and
    the drift is below 1e-12.
  - `a_polyp_beside_xenia_takes_its_tissue`: after one coral step (`coral_step_now`) the xenia
    cells in reach have lost tissue, the pool's particles rose by as much, the polyp's reserve
    paid `attack_cost`, and the inventory drift is below `1e-12`.
- [ ] **Step 2: Run them**: `cargo test -p reef-core --release polyp`. They fail.
- [ ] **Step 3: Implement.** Write the rule's comments with the sources from Task 1.
- [ ] **Step 4: Run the tests again; they pass.**
- [ ] **Step 5: Commit** "Patch 4: Aiptasia's rule: opening, closing on touch, stinging".

### Task 5: Creeping, pieces, growth, death, removal, letting go

**Files:**
- Modify: `crates/reef-core/src/animal/polyp.rs` (move and tear decisions)
- Modify: `crates/reef-core/src/world.rs` (`polyps_turn`, `RemoveAnimal`, the joins after `coral_step` and `drift_step`)
- Modify: `crates/reef-core/src/coral/drift.rs` (anemone pieces: let go, carry, settle)
- Modify: `crates/reef-core/src/dynamics.rs` (events)

**Interfaces:**
- Consumes: Tasks 2 to 4; `drift::Piece`, `drift::lets_go`.
- Produces:
  - `pub fn polyp::move_chance_per_h(s: &PolypSenses, d: &Dials, an: &Anemone) -> f64`. It is
    `move_per_h × (1 + hunger_move × hunger)`, multiplied by
    `(1 + blue_move_gain × blue_share)` and by `1 / (1 + light_move_cut × white_light)`, where
    `white_light = light × (1 − blue_share)`. The rule's comments say how the two light effects
    combine (design 4, author's call).
  - `pub fn polyp::move_cells(hunger: f32, an: &Anemone) -> f32`: from `move_cells_fed` to
    `move_cells_starved` by hunger.
  - `pub fn polyp::tear_chance_per_h(hunger: f32, d: &Dials, an: &Anemone) -> f64`:
    `tear_per_h × (1 + tear_hunger × hunger)` (owner, 2026-12-18: starved polyps tear more,
    once an hour and independent of moving, option A; Clayton 1985, Bedgood et al. 2020).
  - A move: once per hour (`GROW_EVERY`), a draw keyed `(seed ^ SALT_POLYP_MOVE, step, id)`
    against the hourly chance starts a creep. The direction is away from the light along the
    surface: the neighbouring surface cell with the lowest crown light, else a random
    direction. `creep_left = move_cells`. Each hour the foot advances
    `creep_cells_per_h` cells along the rock surface (`soft::feet_along_surface`). It moves by
    `anemone::reshape` from the new foot, with that foot's `way_out` normal, and the extension is
    held at most `touch_ext` while it moves. If it is blocked, the creep ends.
  - Pedal laceration: once an hour a draw keyed `(seed ^ SALT_POLYP_TEAR, step, id)` against
    `tear_chance_per_h` tears a piece. It is left at the cell the foot left this hour if the
    polyp is creeping, else at a free rock-surface cell beside the foot (first in a fixed
    neighbour order). It is a new polyp in stage 0
    with `piece_share` of the parent's host, symbionts and reserve (each), the parent's dials
    mutated (`Dials::mutated`, `animal.mutation_sigma`), and one cell. Matter moves from the
    parent's cells in proportion and nothing is made. If the cell cannot hold it, nothing is
    torn. `Event::PolypTorn { parent: u64, piece: u64, step: u64 }`; the day's `born` counts it.
  - Growth: once an hour each polyp's colony is reshaped to `cells_for(tissue)` from its foot.
    Its stage: a piece becomes young (tentacles) at `age_s >= young_at_days` (owner,
    2026-12-18: by age, not growth; Clayton 1985), and adult when its tissue reaches
    `adult_at_c`.
  - Death: after `coral_step`, a polyp whose colony is no longer alive is removed from
    `polyps` (its matter already left as the dead colony's did). `Event::PolypDied { id: u64, step: u64 }`;
    the day's `died` counts it.
  - `RemoveAnimal { id }` finds a polyp too. It takes the colony (`Corals::remove`), or the piece
    if the polyp is adrift, and books everything exported. Then, with `regrow_chance` (keyed
    `SALT_POLYP_REGROW`, and only if the foot cell is still free rock surface), a piece of
    `piece_share` stays at the foot: that share is not exported and becomes a new stage-0 polyp.
    `Event::AnimalRemoved` as for the trochus.
  - Letting go: once an hour, `drift::lets_go(an.let_go_per_day, seed, colony_id, step)`.
    `pub fn drift::let_go_whole(corals: &mut Corals, colony: usize, grids: [&Grid; 2], step: u64) -> Option<Settled>`
    turns the anemone colony into a `Piece` holding all of it. The piece check and `drift_step`
    accept anemone pieces. They settle on a free rock-surface foot within two fine cells
    (`soft::feet_along_surface`) as a colony with `CoralBehaviour::Polyp` and the piece's id, its
    cells from `anemone::body_cells`. After `drift_step`, each polyp with `adrift` set is placed
    at its colony's foot if the colony exists again, and removed if neither colony nor piece of
    its id exists (export or death).

- [ ] **Step 1: Write the failing tests** (`world.rs` unless named).
  - `polyp.rs`:
    - `a_hungry_polyp_moves_more_and_further`;
    - `blue_light_raises_and_white_light_lowers_the_chance`;
    - `a_starved_polyp_tears_more_than_a_fed_one`: `tear_chance_per_h` at hunger 1 is
      `1 + tear_hunger` times that at hunger 0.
  - `a_still_polyp_tears_a_piece_beside_its_foot`: forced tear draw, no creep: one new stage-0
    polyp on a free surface cell beside the foot; with every neighbour taken, nothing is torn.
  - `a_creeping_polyp_moves_along_the_rock_away_from_the_light`: lamp on, one step forced into a
    creep. The new foot is a surface cell with less crown light, and tissue is unchanged.
  - `a_creep_stops_at_a_coral`.
  - `a_torn_piece_takes_its_share_and_nothing_is_made`: the parent's and the piece's tissue,
    symbionts and reserve sum to the parent's before; the piece's share is `piece_share`; the
    drift is below 1e-12.
  - `a_piece_gets_tentacles_by_age_and_grows_adult_by_tissue`: a piece without growth turns
    young when its age passes `young_at_days`; it turns adult when its tissue is set across
    `adult_at_c`, and the colony is reshaped.
  - `a_dead_colony_takes_its_polyp_with_it`: the colony's reserve and tissue are set to starve
    it; after the coral step the polyp is gone, `check_shape` passes and the books close.
  - `removing_a_polyp_exports_it_or_leaves_a_regrowing_piece`: two seeds, one drawing regrowth
    and one not. Without regrowth everything is exported. With regrowth, the exported plus the
    piece's matter equals the polyp's.
  - `removing_an_adrift_polyp_takes_its_piece`.
  - `regrowth_on_a_taken_foot_leaves_nothing`.
  - `a_polyp_lets_go_drifts_and_settles_as_one_polyp`: force a let-go, step until it attaches
    (with the current set as in `drift.rs`'s tests). There is one polyp and one anemone colony,
    the polyp's foot is the colony's first cell, and the books close.
  - `an_exported_polyp_piece_takes_its_polyp`.
  - `packed_polyps_neither_sting_nor_overlap`: 50 polyps on a tiny world for 10 steps with the
    creep chance forced to 1. Every fine cell has at most one owner, no `CoralAttacked` event
    has a polyp as both attacker and victim, and `check_shape` passes.
  - `polyps_repeat_on_one_and_four_threads`: as `pools_are_the_same_on_one_and_four_threads`.
- [ ] **Step 2: Run them**: `cargo test -p reef-core --release polyp`. They fail.
- [ ] **Step 3: Implement**, with the salts as `const`s beside the others.
- [ ] **Step 4: Run the tests again; they pass.** Then run the full core suite.
- [ ] **Step 5: Commit** "Patch 4: Aiptasia creeps, tears off pieces, grows, dies, lets go and can be removed".

### Task 6: Arrival and format 27

**Files:**
- Create: `crates/reef-core/src/save/v26.rs`
- Modify: `crates/reef-core/src/save/mod.rs` (`VERSION = 27`, `upgrade_v26_to_v27`, the format list comment)
- Modify: `crates/reef-core/src/save/v25.rs`: it reads the live `crate::animal::Animals`, which
  gains `polyps`, so it takes `v26::Animals` instead; its `missing_species` adds the program's
  species the tank lacks, which would now include the anemone, so it leaves out species with
  `plan == Anemone` (format 26 knew three). `upgrade_v25_to_v26` then writes
  `v26::World::from_world(world)` as the earlier steps write their next format, instead of
  `world.to_bytes()`.
- Modify: `crates/reef-core/src/world.rs` (`seed_rock_polyps`, `create_with`)

**Interfaces:**
- Consumes: `World::new_polyp`, `World::rock_sites`, `rock_brings_forager`'s pattern for a draw
  keyed by the seed.
- Produces:
  - `pub(crate) fn World::seed_rock_polyps(&mut self, count: usize, pay: bool) -> usize`. It
    places up to `count` adult polyps (tissue at `adult_at_c`, symbionts at `sym_c_m2` over the
    area, reserve at `reserve_start`) on distinct lit rock surface cells, drawn by
    `(seed ^ SALT_ROCK_POLYP, 0, k)`. Lit means crown light above 0 under the lamp at noon; if
    no light field exists yet, rock surface cells in the top half of the rock.
    - Without `pay` (a new tank) they come in on top.
    - With `pay` (migration), each is paid from the pores' dead particles as `seed_rock_trochus`
      pays: C, N and P in proportion to each slot's dead C, never more than half the dead
      material. One that cannot be paid is not placed.
    - Returns the number placed.
  - `create_with` calls `seed_rock_polyps(an.rock_brings as usize, false)` after
    `seed_rock_trochus`. `create_without_rock_foragers` (hatchery side worlds) seeds none.
  - `v26::NOTE`: "format 26 upgraded to 27: Aiptasia joins the tank (the anemone coral species
    and the polyp animal); one adult polyp is put on lit live rock, paid from the rock's dead
    material, and none where too little dead material lies; nothing else changes".
  - `v26::upgrade(old) -> World`. The frozen types:
    - `Animals` without `polyps`;
    - `SpeciesDef` without `anemone`;
    - `Corals` holding those frozen species, as `v25` freezes what changed.
    - Animal species are not saved (`World::from_bytes` fills `animals.defs` from the program),
      so the `aiptasia` animal def, `touches_anemones` and `tissue` need no upgrade; the new
      animal species is appended last so stored `species` indices keep their meaning.

    The upgrade appends the program's anemone coral species to `corals.species`, sets `polyps`
    empty, then calls `seed_rock_polyps(1, true)`.

- [ ] **Step 1: Write the failing tests.**
  - `world.rs`:
    - `a_new_tank_brings_its_rock_polyps_on_lit_rock`: a small world has
      `min(rock_brings, sites)` polyps; each foot is rock surface; the pores' dead particles are
      unchanged (on top).
    - `a_hatchery_world_brings_no_polyps`.
  - `save/mod.rs`:
    - `a_format_26_tank_gets_one_polyp_paid_from_its_dead_material`: write a small world as
      format 26 (`write_as`), load it, and expect `notes == [v26::NOTE]`, one polyp, an anemone
      species in `corals.species`, `inventory()` equal to the format-26 world's (the books
      close: the polyp's matter is what the pores lost), and `check_shape` passing.
    - `a_format_26_tank_without_dead_material_gets_none`.
    - `a_format_25_tank_reads_through_26_to_27`: notes `[v25::NOTE, v26::NOTE]`; Montipora is
      added by the first step and the anemone by the second, each once.
    - Existing tests: `format_27_is_refused` becomes `format_28_is_refused`; every
      migration-notes vector gains `v26::NOTE` at its end; asserts that the last note is
      `v25::NOTE` now expect `v26::NOTE`; `built_in()[2]` checks keep pointing at Montipora.
    - `a_tank_with_polyps_in_every_state_reads_back_the_same`: one polyp creeping, one piece and
      one adrift. Save and load with `to_bytes`/`from_bytes`; the worlds are equal; 20 further
      steps on each are equal.
  - The existing single `reef migrate` binary test in the `reef` crate keeps passing at format 27
    (its species list compares against `built_in()`, which now holds four).
- [ ] **Step 2: Run them**: `cargo test -p reef-core --release polyp format_2`. They fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run the tests again; they pass.** Then run both suites (the `reef` crate holds
  the migrate test).
- [ ] **Step 5: Commit** "Patch 4: live rock brings Aiptasia; format 27 gives an existing tank one polyp".

### Task 7: The server: picture, inspector, shop, corals' lists

**Files:**
- Create: `crates/reef/src/serve/polyps.rs`
- Modify: `crates/reef/src/serve/pictures.rs` (`TAG_POLYPS`, `N_TAGS`, `WIRE_ORDER`)
- Modify: `crates/reef/src/serve/wire.rs` (`PROTOCOL = 13`, the test that pins it, the format comment)
- Modify: `crates/reef/src/serve/corals.rs` (colony rows and shapes leave anemone colonies out;
  stony branching and plating colonies are sent as today)
- Modify: `crates/reef/src/serve/inspect.rs` (inspect a polyp)
- Modify: `crates/reef/src/serve/maintenance.rs` (feeding counts anemone colonies as colonies)
- Modify: the shop's species lists (corals: not the anemone; animals: not the polyp; `sold` stays false)
- Modify: `crates/reef/src/hatch/` (skip species with `plan == Anemone`: the name check refuses it,
  as it has no network to hatch; Pocillopora, Xenia and Montipora are hatched as today)

**Interfaces:**
- Consumes: `Animals::polyps`, `Corals::is_anemone`.
- Produces:
  - `pub fn polyps::picture(world: &World) -> Vec<u8>`: `u32 n`, then per polyp not adrift 16
    bytes, little-endian, in list order: `id: u32` (low 32 bits), `x: u16`, `y: u16` (foot
    fine cell), `layer: u8` (0 rock, 1 front), `stage: u8`, `normal: i8` (`angle_byte`, as
    stalks), `ext: u8` (crown mean × 255), `sym: u8` (symbiont carbon over full
    `sym_c_m2 × area`, × 255, clamped), `cells: u8`, `flags: u8` (bit 0 creeping, bit 1
    stinging), `pad: u8`.
  - The inspector's polyp entry: `stage`, `tissue` (mol C), `symbionts` (mol C), `reserve`
    (mol C), `extension`, `stress`, `age` (days). Labels and values only.

- [ ] **Step 1: Write the failing tests.**
  - `polyps.rs`: `the_picture_holds_every_settled_polyp_in_sixteen_bytes` (one adrift polyp is
    left out) and `extension_and_symbionts_scale_to_a_byte`.
  - `corals.rs`: `anemone_colonies_are_not_sent_as_corals`.
  - `inspect.rs`: `a_polyp_is_inspected_by_its_id`.
  - Shop and hatchery: `the_shop_sells_no_aiptasia`, `the_hatchery_skips_the_anemone`.
- [ ] **Step 2: Run** `cargo test -p reef --release polyp anemone aiptasia`; they fail.
- [ ] **Step 3: Implement.** Bump `PROTOCOL` from 12 to 13 here and in `client/js/protocol.js` together.
- [ ] **Step 4: Run the tests again; they pass.** Then run the full `reef` suite.
- [ ] **Step 5: Commit** "Patch 4: the server sends Aiptasia as an animal".

### Task 8: The page: Aiptasia drawn

**Files:**
- Create: `crates/reef/client/js/aiptasia.js`, `crates/reef/client-tests/aiptasia.test.mjs`
- Modify: `crates/reef/client/js/protocol.js` (read tag `TAG_POLYPS`), `coralscene.js` (draw polyps),
  `inspector.js` (the polyp entry), `layers.js` (the animals layer shows polyps)

**Interfaces:**
- Consumes: Task 7's picture.
- Produces: `export function aiptasiaSprite(view, { stage, ext, sym, normal, creeping, stinging })`,
  pure, as `trochusSprite`. Its pixel art follows the accepted mockups
  (https://claude.ai/artifact/GY9DnD9V2uHPgU7j7Lh5WE): open, closed, reopening, creeping with a
  foot piece, stinging, and bleached (`sym` low gives pale tissue). There is one look per
  stage. About 2.5 cm tall for an adult, 1.5 mm an art pixel.

- [ ] **Step 1: Write the failing tests** (`aiptasia.test.mjs`).
  - `an_adult_open_polyp_is_about_seventeen_art_pixels_tall`.
  - `a_closed_polyp_is_shorter_than_an_open_one`.
  - `a_bleached_polyp_is_paler`: the mean lightness rises as `sym` falls.
  - `a_piece_is_a_few_pixels_without_tentacles`.
  - `the_column_turns_with_the_normal`.
  - `protocol.test.mjs`: the polyps picture is decoded into records.
- [ ] **Step 2: Run them**: `PATH=<nvm node bin>:$PATH node --test crates/reef/client-tests/aiptasia.test.mjs`
  (export the nvm PATH; see memory). They fail.
- [ ] **Step 3: Implement** the sprite and wire it into the scene, the inspector and the layers.
  Particles from a sting and from a polyp's death show as motes where they leave (design 7), as
  a coral's do. Check that `motes.js` takes `CoralAttacked` for a polyp attacker and the new
  `PolypDied`, and add the latter if it does not.
- [ ] **Step 4: Run the tests again; they pass.** Then run `cargo test -p reef --release`, which
  runs the node tests.
- [ ] **Step 5: Screenshot.** Take a headless browser screenshot of a small tank with polyps in
  each state, saved to the scratchpad, for the owner to judge against the real animal
  (standing rule). The owner's acceptance closes the picture; the next task does not wait for
  it.
- [ ] **Step 6: Commit** "Patch 4: Aiptasia drawn as pixel art".

### Task 9: Speed, the one multi-day check, records

**Files:**
- Modify: `docs/gates-stage3.md` (a "Patch 4" section), `docs/handoff-stage3-patch4.md`,
  `docs/params-changelog.md` (anything changed), `docs/superpowers/specs/2026-12-07-stage3-cast-design.md`
  (patch 4 done)

- [ ] **Step 1: Speed.** Measure the cost per tank day on the reference tank as the earlier
  patches did (`docs/gates-stage3.md`), with the seeded polyps. Then measure again with 300
  polyps placed by `seed_rock_polyps(300, false)` in a scratch copy. Record both against the
  speed gate (the full cast's run-in at most 1.5 × stage 2's wall time on 2 cores). Delete the
  scratch harness afterwards; it is not part of the normal suite.
- [ ] **Step 2: Full suite.** Run both suites once in release. They pass, and the combined time
  is under 8 minutes. Record the time.
- [ ] **Step 3: The one multi-day side-world check** (CLAUDE.md stage 3 exception; run once).
  - Ask the owner before starting it, by question dialog, giving the length and the wall time
    expected from Step 1.
  - What it measures (design 8): Aiptasia's spread with and without feeding, its effect on
    corals within reach, and its bleaching under the tank's lamp.
  - Run it with `nice`, keeping the logs and world files out of git.
  - Record the findings in `docs/gates-stage3.md` without changing any value because of them.
    The owner decides.
- [ ] **Step 4: Records.** Update the handoff and mark patch 4 done in the cast design's section
  3. List the owner's open decisions there: the look, and any finding from Step 3.
- [ ] **Step 5: Commit and push** "Patch 4: speed, the multi-day check and records".

## Decisions (the ledger)

The author's calls this plan adds to the design's. The owner may overturn any of them.

- An anemone colony's cells are marked `SOFT` in the occupancy; there is no new kind.
- The polyp's rule writes its outputs into `CoralBehaviour::Polyp([f32; N_OUT])`. This is the
  "no dials" behaviour: the outputs live where the coral step reads them.
- The polyp list lives in `Animals::polyps`. A polyp finds its colony or piece by the colony's
  id, which stays the same through letting go and settling.
- The rule runs every step, so a touch closes it within one step. Moves, tearing, growth and
  letting go are decided once an hour (`GROW_EVERY`).
- Six dials: `ext_lit`, `ext_dark`, `touch_ext`, `move_per_h`, `hunger_move`, `tear_per_h`.
  The light effects on moving, the distances, the piece share, the tearing's hunger gain, the
  regrowth, the letting go and the rock's count are fixed species numbers in `[anemone]`.
- Hunger opens it: extension is `max(base, hunger)`.
- A sting is a full attack output (1.0) while open with a coral in reach.
- A torn piece that cannot stand is not torn. A regrowth that cannot stand leaves nothing.
- Removing an adrift polyp takes its piece, exported.
- The polyps picture is a new tag with 16 bytes per polyp. Protocol 13.
