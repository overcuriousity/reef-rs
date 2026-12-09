# The rock as one round surface for animals, Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An animal on the rock can crawl from the rock layer's outline (the rock's top and sides) onto the rock's front face and over it, graze the face's film, and let go from the face into the front layer's water, so that copepods and snails use the rock's whole visible surface as in a real tank.

**Architecture:** A flag `on_face` on `Animal`, like the trochus's `on_glass` (owner, 2026-12-09: "a flag, not a place of depth of its own"): an animal of the rock layer on its face stands at a fine cell of the rock layer's rock and touches that rock cell's face slot (format 9: every rock cell has a drawn front face slot with its own film and light). One function says what any animal stands on (`spot_of_animal`); motion, crawling, senses, eating and the picture all go through it. Save format and wire protocol each go up by one.

**Tech Stack:** Rust (`reef-core`, `reef`), the page (`animals.js`, `animalplace.js` of the companion plan).

**Spec:** the owner's remark of 2026-12-09 (under Decisions); the stage 3 framework design `docs/superpowers/specs/2026-12-07-stage3-animal-framework-design.md` section 4 (movement, layers and depth) and section 10; master spec section 6.4 for the films. Companion plan, to be built first: `docs/superpowers/plans/2026-12-09-animals-drawn-alive.md`.

## Decisions (owner, 2026-12-09)

- "the rock can be imagined as a continuous round surface, where any organism could move from the top (mid layer) to the front face - the rocks are round shapes essentially. this affects the simulation and I assumed this is already the case." It is not: today an animal of the rock layer stands only in a water cell beside rock (the outline of the rock layer's slice, grazing the rock cell's hidden back slot); the face slots, where the lit diatom film grows, are out of every animal's reach.
- Applies to every animal that crawls (the copepod and the trochus now, later species by the same code).
- The side panes stay surfaces: copepods on aquarium glass are a common sight.
- Stage 3 rules hold: change no parameter without the owner (master spec 13); this plan adds no parameter.

## Global Constraints

- Branch `stage3`; save format 14 → 15 (freeze today's world as `save/v14.rs` with a fixture written by the program before this plan, upgrade 14 → 15 sets `on_face` false for every animal; its NOTE says so). The deployed stage 3 tank (2026-12-09) is format 14: deploying this needs `reef migrate` or a new tank (owner decides).
- Wire protocol 10 → 11, documented in `wire.rs`'s "What changed" list: the animals picture's `layer` 4 is an animal on the rock's face (rock layer); `/api/animal/{id}`'s `layer` answers `"face"` for it.
- A face is standable at fine cell (fx, fy) when the rock layer's cell there is rock, the front layer's fine cell at the same place is water (sand or coral in front of the rock covers the face), and no coral of the rock layer fills that fine cell.
- Normal tests stay unit tests on tiny worlds (`CLAUDE.md`); the multi-day look is the one on-demand check of Task 5.

## Review Focus

- A face covered later (front sand piled up by a command, a coral grown in front): the animal leaves the face for the front layer's water at its place, or else the rock layer's nearest water, as `off_a_closed_tile` does for the glass.
- An animal on the face never stands inside the rock in any other sense: the current does not carry it, it does not sink, it is never counted in the rock layer's water.
- The overflow and export rules ignore face animals (they are not in the back layer).
- A forager on the face crossing frontwards goes onto the front layer's water, not straight onto the front glass; onto the glass only from the front layer, as today.
- Booking: a copepod that grazes the face takes carbon from the face slot and nowhere else; the books still close (`World`'s conservation tests).

---

### Task 1: What an animal stands on, the face included

**Files:**
- Modify: `crates/reef-core/src/animal/mod.rs` (`Animal::on_face: bool`, `#[serde(default)]` not used: the format goes up), `crates/reef-core/src/animal/senses.rs` (`face_spot`, `spot_of_animal`), every caller that asks where an animal itself stands: `body.rs:315`, `motion.rs:180`, `crawl.rs:241`, `senses.rs:391`, `senses.rs:492`, `senses.rs:831`, `world.rs:1193` (line numbers of `stage3` at 7168a41)
- Test: unit tests in `senses.rs`

**Interfaces:**
- Produces:
  - `pub fn face_spot(w: &World, fx: usize, fy: usize) -> Spot`: `Spot::Surface { slot }` with the face slot of the rock layer's cell (`w.slot_base(Layer::Rock)` + the face index of `grid.face_pairs()`) where the face is standable (Global Constraints), else `Spot::Solid`; `Spot::Outside` beyond the tank.
  - `pub fn spot_of_animal(w: &World, a: &Animal) -> Spot`: `face_spot` at its fine cell when `a.on_face`, else `where_is(w, a.layer, …)`.
- [ ] **Step 1: Write the failing tests**: `a_rock_cell_with_water_in_front_has_a_face_to_stand_on` (Surface with the face slot, not the back slot), `sand_or_coral_in_front_covers_the_face` (Solid), `an_animal_on_the_face_stands_on_the_face_slot` (`spot_of_animal`), `an_animal_off_the_face_is_where_it_was` (same as `where_is`).
- [ ] **Step 2: Run** `cargo test -p reef-core --release face` — fail.
- [ ] **Step 3: Implement**; switch the callers listed to `spot_of_animal`. Compile errors where `Animal { .. }` is built list the rest; give them `on_face: false`.
- [ ] **Step 4: Run** both normal suites — pass (nothing stands on a face yet, so nothing else changes).
- [ ] **Step 5: Commit** `git commit -m "An animal can stand on the rock's face: the face slot of a rock cell with water in front"`

### Task 2: Crawling over the round rock, letting go of the face, landing on it

**Files:**
- Modify: `crates/reef-core/src/animal/motion.rs` (`move_animal`), `crates/reef-core/src/animal/crawl.rs` (`move_forager` step 3, a closed face like a closed glass tile)
- Test: unit tests in `motion.rs` and `crawl.rs`

**Interfaces:**
- Consumes: `face_spot`, `spot_of_animal` (Task 1).
- Produces: the movement rules, in `move_animal`'s doc comment:
  - Holding and crawling in the rock layer, a part of the move into a fine cell of rock with a standable face puts the animal on the face there (`on_face` true) instead of being refused.
  - On the face, a part into another standable face moves over it; a part into the rock layer's free water or surface takes it off the face onto that place (the rock's top and sides); a part into coral, covered rock or beyond the tank is refused (it slides, as on any surface). No current, no sinking while on the face.
  - On the face and letting go or jumping: it goes into the front layer's water at its place (`layer` Front, `on_face` false) and moves on as any swimmer that step.
  - In the front layer's open water, crossing backwards (output 6 below 0.25) where the rock layer's fine cell at its place has a standable face: it lands on the face, holding.
  - A forager (step 3 of `move_forager`): holding on a front-layer surface and asked backwards where the face behind it is standable, it steps onto the face; on the face and asked frontwards where the front fine cell is water or a surface, it steps off into the front layer, holding.
  - A face that became covered under an animal: as Review Focus line 1.
- [ ] **Step 1: Write the failing tests** (tiny world: one rock block in the rock layer, water in front): `a_crawler_on_the_rocks_top_crawls_onto_the_face`, `a_crawler_on_the_face_crawls_back_onto_the_top`, `the_face_does_not_continue_under_sand`, `letting_go_of_the_face_puts_it_in_the_front_water`, `a_swimmer_in_front_lands_on_the_face_when_it_crosses_back`, `the_current_does_not_move_an_animal_on_the_face`, `a_covered_face_lets_its_animal_go`, `a_snail_steps_between_the_front_sand_and_the_face`.
- [ ] **Step 2: Run** `cargo test -p reef-core --release --lib animal` — fail.
- [ ] **Step 3: Implement**.
- [ ] **Step 4: Run** both normal suites — pass.
- [ ] **Step 5: Commit** `git commit -m "The rock is one surface: animals crawl from its top onto its face and back, and let go of the face into the front water"`

### Task 3: Senses and eating on the face

**Files:**
- Modify: `crates/reef-core/src/animal/senses.rs` (swarm and forager inputs), `crates/reef-core/src/animal/body.rs` (grazing reads `spot_of_animal`, done in Task 1; check the slot's food and booking)
- Test: unit tests in `senses.rs` and `body.rs`

**Interfaces:**
- Consumes: Task 1, Task 2.
- Produces, for an animal on the face: food sensed and grazed is the face slot's film (`film_food` of that slot); light is the face slot's light (the light the face film grows by); the current sensed is the front layer's at its cell; the neighbours for touch and free ways are read with the face's rule (a standable face or the rock layer's water is free, a coral of either layer is coral, covered rock is solid); the height sense counts down the face to the first fine cell that is not a standable face.
- [ ] **Step 1: Write the failing tests**: `on_the_face_it_senses_the_face_film_not_the_back`, `on_the_face_it_feels_the_face_light`, `a_copepod_grazes_the_face_slot_and_the_books_close`, `a_coral_beside_the_face_is_felt`.
- [ ] **Step 2: Run** — fail.
- [ ] **Step 3: Implement**.
- [ ] **Step 4: Run** both normal suites — pass.
- [ ] **Step 5: Commit** `git commit -m "On the rock's face an animal senses and grazes the face's film under the face's light"`

### Task 4: Save format 15, protocol 11, the face on the page

**Files:**
- Create: `crates/reef-core/src/save/v14.rs` and its fixture (written by the program before this plan, as the other frozen formats are)
- Modify: `crates/reef-core/src/save/mod.rs` (`VERSION` 15, upgrade 14 → 15), `crates/reef/src/serve/animals.rs` (`layer` 4), `crates/reef/src/serve/wire.rs` (`PROTOCOL` 11 and "What changed from protocol 10"), `crates/reef/src/serve/inspect.rs` (`/api/animal` layer `"face"`), `crates/reef/client/js/animals.js` (`FACE = 4`), `crates/reef/client/js/animalplace.js` (a face animal: depth `DEPTH.rock`, drawn at its place on the rock face, `surfaceOf` gives `"face"`), `crates/reef/client/js/animalmotion.js` only if needed, `crates/reef/client/js/inspector.js` ("on the rock's face"), `docs/params-changelog.md` (format 15 entry), `crates/reef/client/js/protocol.js` (the protocol number)
- Test: `save` tests (v14 fixture loads and upgrades), `serve/animals.rs` tests, `animalplace.test.mjs`, `inspector.test.mjs`

- [ ] **Step 1: Write the failing tests**: `format_14_upgrades_with_nobody_on_the_face`, `an_animal_on_the_face_is_layer_4_in_the_picture`, `api_animal_says_face`, JS `a_face_animal_is_drawn_on_the_rock_at_its_place` (depth `DEPTH.rock`, not pulled like a rim animal), `the_inspector_says_on_the_rocks_face`.
- [ ] **Step 2: Run** both normal suites and the client tests — fail.
- [ ] **Step 3: Implement**.
- [ ] **Step 4: Run** both normal suites, the client tests and the browser tests — pass.
- [ ] **Step 5: Commit** `git commit -m "Format 15 and protocol 11: animals on the rock's face are saved, sent and drawn"`

### Task 5: The check, once

- [ ] **Step 1: Run** once (an `#[ignore]`d probe beside `settle_probe.rs`, `tests/face_probe.rs`): a new reference tank (`reef new --seed 7`) run in, with copepods and two trochus, one fed tank day (`FEED` 0.18, lamp 1000). Print the copepods' share on faces, on the rock layer's outline, on sand, on the glass, in open water; the carbon grazed from face slots against back slots; the trochus's time on faces.
- [ ] **Step 2: Look** at a local server's screenshot (port 53712, scratch data dir) of the same tank: copepods over the rock's face, spread in depth (companion plan), moving in darts.
- [ ] **Step 3: Report** the numbers and the screenshot to the owner; change no parameter. Open questions for the owner, not decided here: whether the trochus's starter brains (fitted without faces, handoff `docs/handoff-stage3-patch2.md`) and the copepod's dials need a new fit once faces exist; whether the sand bed's front face should become a surface the same way.
- [ ] **Step 4: Commit** the probe and the record in `docs/params-changelog.md` (`git commit -m "The face check: where copepods and snails stand once the rock is one surface"`).
