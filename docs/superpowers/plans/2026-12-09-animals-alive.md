# Animals alive: spread in depth, moving by gait, and the rock as one round surface, Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task (one agent, native execution, one pull request; owner, 2026-12-09). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every moving animal (the copepods and the trochus now, every later species by the same code) is drawn spread through the depth of its layer, moves between the simulation's steps as its real animal moves in a reef tank, and can use the rock's whole surface: from the rock's top and sides onto its front face and back, grazing the face's film.

**Architecture:** Two parts in one branch and one pull request. Tasks 1 to 3, page only: two pure modules beside `animals.js`, `animalplace.js` (where an animal is drawn: its depth within its layer, its point on the surface it stands on) and `animalmotion.js` (where it is between two animals pictures: a gait per species, darts with pauses or a glide); `coralscene.js` draws through them every animation frame. Tasks 4 to 8, simulation: a flag `on_face` on `Animal`, like the trochus's `on_glass` (owner, 2026-12-09: "a flag, not a place of depth of its own"); an animal of the rock layer on its face stands at a fine cell of the rock layer's rock and touches that rock cell's face slot (format 9: every rock cell has a drawn front face slot with its own film and light). One function says what any animal stands on (`spot_of_animal`); motion, crawling, senses, eating and the picture go through it. Save format and wire protocol each go up by one.

**Tech Stack:** Rust (`reef-core`, `reef`); plain ES modules in `crates/reef/client/js`, Node's test module (`crates/reef/client-tests/*.test.mjs`, run by `cargo test -p reef --release --test client`), the browser tests and `~/shots` for screenshots.

**Spec:** the owner's remarks of 2026-12-09 (quoted under Decisions); the stage 3 framework design `docs/superpowers/specs/2026-12-07-stage3-animal-framework-design.md` sections 4 (movement, layers and depth) and 10 (the picture); master spec section 6.4 for the films.

**Branch and pull request:** a branch from `stage3` (e.g. `animals-alive`), one pull request into `stage3`. Tasks 1 to 3 do not depend on 4 to 8; Task 7 draws face animals through Task 1's `animalplace.js`.

## Decisions (owner, 2026-12-09)

- Observed: copepods drawn as lines along the rock layer's outline and the right side pane; every animal jumps at the same moment every few seconds (one step is 10 s of tank time: a crawling copepod covers about 5 mm a step, a swimming one about 20 mm, so each step is a visible hop).
- "copepods within the same z-layer could (visually) just be dispersed evenly among this z-layer in the visual representation. this should affect all future moving animals also, producing a natural look with any animals dispersed in depth between all visible z-layers (mid/rock and front). this would typically not affect the simulation."
- "the movement should, although the simulation is just an approximation to reality, look like in a real reef tank. this also affects any moving animal which exists and will exist in the future."
- "the rock can be imagined as a continuous round surface, where any organism could move from the top (mid layer) to the front face - the rocks are round shapes essentially. this affects the simulation and I assumed this is already the case." It is not: today an animal of the rock layer stands only in a water cell beside rock (the outline of the rock layer's slice, grazing the rock cell's hidden back slot); the face slots, where the lit diatom film grows, are out of every animal's reach.
- The rock as one surface applies to every animal that crawls.
- The side panes stay surfaces: copepods on aquarium glass are a common sight.
- Stage 3 rules hold: change no parameter without the owner (master spec 13); this plan adds no simulation parameter.

## Global Constraints

- Tasks 1 to 3 are display only: no change to `reef-core`, the save or the wire there.
- A display choice is a named constant in `palette.js` with a one-line reason ("a display choice", or its source), as the motes' constants are.
- Pure page modules: no DOM, no clock of their own; time comes in as an argument (as `motion.js` and `motes.js` do). Seeded, never `Math.random`: the same tank looks the same in every browser (an animal's spread and timing come from its id).
- Save format 14 → 15 (freeze today's world as `save/v14.rs` with a fixture written by the program before this plan, upgrade 14 → 15 sets `on_face` false for every animal; its NOTE says so). The deployed stage 3 tank (2026-12-09) is format 14: deploying this needs `reef migrate` or a new tank (owner decides).
- Wire protocol 10 → 11, documented in `wire.rs`'s "What changed" list: the animals picture's `layer` 4 is an animal on the rock's face (rock layer); `/api/animal/{id}`'s `layer` answers `"face"` for it.
- A face is standable at fine cell (fx, fy) when the rock layer's cell there is rock, the front layer's fine cell at the same place is water (sand or coral in front of the rock covers the face), and no coral of the rock layer fills that fine cell.
- Every new constant and module is documented in its header comment in the house style (plain sentences, what it is and why).
- Release builds and tests only; normal tests stay unit tests on tiny worlds (`CLAUDE.md`); the multi-day look is the one on-demand check of Task 8.

## Review Focus

- A frame skipped by the server (frames "can pass unseen", `serve/http.rs`) gives a step difference of 2 or 3: the animal still moves smoothly, over the longer time. Fast forward and rollback (`wentBack` in `protocol.js`): a step difference above `ANIMAL_SNAP_STEPS` or backwards shows the new places at once.
- An animal born, bought, eaten or exported between two pictures appears or vanishes at once; it never slides in from (0, 0). One that changes layer, or goes onto or off the face, moves through depth smoothly and is never drawn hidden behind rock in the middle of a dart.
- A click on an animal picks it where it is drawn now, not where the last picture put it.
- A face covered later (front sand piled up by a command, a coral grown in front): the animal leaves the face for the front layer's water at its place, or else the rock layer's nearest water, as `off_a_closed_tile` does for the glass. An animal on the face is never carried by the current, never sinks, never exported at the overflow.
- Booking: a copepod that grazes the face takes carbon from the face slot and nowhere else; the books still close (`World`'s conservation tests). A forager on the face crossing frontwards goes into the front layer's water, not straight onto the front glass.

---

### Task 1: Where an animal is drawn (`animalplace.js`)

**Files:**
- Create: `crates/reef/client/js/animalplace.js`
- Modify: `crates/reef/client/js/palette.js` (constants below), `crates/reef/client/js/animals.js` (`placeOf` delegates to `drawPlace`; `ANIMAL_DEPTH` stays only as the glass's depth)
- Test: `crates/reef/client-tests/animalplace.test.mjs`

**Interfaces:**
- Consumes: `parseAnimals` (`animals.js`: `id`, `x`, `y` in fine cells, `layer` 0 rock / 1 front / 2 back / 3 glass, `flags` bit 0 on a surface); `project`, `DEPTH`, `FRONT_TO` (`projection.js`); the scene's `bedY(x, d)`, `kinds`, `frontKinds`, `cellPx`, `width`.
- Produces:
  - `spread(id: number, salt: number) -> number` in [0, 1), a seeded hash of the id.
  - `depthOf(layer: number, onSurface: boolean, surface: string, id: number) -> number`: the depth share an animal is drawn at.
  - `surfaceOf(world, layer, fx, fy) -> "rock" | "sand" | "glass" | "none"`: what the animal stands on, from its layer's cells beside its fine cell (below first, then left, right, above, as `where_is` in `reef-core/src/animal/senses.rs`); a side pane or the bottom is `"glass"`; `"none"` in open water or the back layer. `world` is `{ w, h, kinds, frontKinds }`.
  - `drawPlace(world, animals, i, view) -> { px, py, depth }`: picture art pixels (not rounded) and the depth share. `view` is `{ tankW, cellPx, bedY }`.
  - `palette.js`: `ANIMAL_BANDS = [[0.32, 0.78], [0.02, 0.28], [0.82, 0.98]]` (rock, front, back; inside the layers' shares 0.30 / 0.50 / 0.20 of `reef-core/src/config.rs`, kept off their borders), `ANIMAL_RIM_IN_PX = 3` (how far onto the rock's rounded shoulder an animal on the rock layer's outline is drawn, art pixels).

- [ ] **Step 1: Write the failing tests** in `animalplace.test.mjs`:
  - `spread_is_stable_and_even`: the same id and salt give the same value; 10,000 ids fall in ten even bins with no bin below 800 or above 1,200.
  - `animals_in_open_water_fill_their_layers_depth`: `depthOf` for 1,000 ids in layer 1 (front) open water lies within `ANIMAL_BANDS[1]`, its spread (max − min) above 0.2; layer 0 within `ANIMAL_BANDS[0]`; layer 2 within `ANIMAL_BANDS[2]`; layer 3 (glass) is 0.
  - `an_animal_on_sand_or_glass_spreads_too`: `depthOf(0, true, "sand", id)` and `"glass"` lie in the rock band and differ between two ids.
  - `an_animal_on_the_rocks_outline_is_drawn_on_the_rock`: `depthOf(0, true, "rock", id)` is `DEPTH.rock`; `drawPlace` for an animal standing in the water cell above a rock cell is drawn up to `ANIMAL_RIM_IN_PX` art pixels toward the rock from where `project` puts its fine cell, never away from it, and two animals on the same fine cell with different ids are drawn at different points.
  - `an_animal_on_sand_is_drawn_on_the_beds_top`: its `py` is `bedY(px, depth)` within one art pixel.
  - `surface_of_reads_the_cells_beside`: rock below gives `"rock"`, sand below `"sand"`, the left end of the tank `"glass"`, open water `"none"`, the back layer `"none"`.
- [ ] **Step 2: Run** `cargo test -p reef --release --test client` — the new file fails (module missing).
- [ ] **Step 3: Implement** `animalplace.js` and the constants. The depth of an animal not on rock is `lo + spread(id, 1) · (hi − lo)` of its layer's band; on rock it is `DEPTH.rock` (the rock face is drawn flat at that depth). The rim's pull: the direction from the animal's fine cell to the rock beside it, length `spread(id, 2) · ANIMAL_RIM_IN_PX`. `placeOf` in `animals.js` calls `drawPlace` so picking and drawing agree.
- [ ] **Step 4: Run** the client tests — all pass, `animals.test.mjs` included (adjust its expected places only where the depth now spreads; say so in the commit).
- [ ] **Step 5: Commit** `git commit -m "Animals are drawn spread through the depth of their layer, and on the rock's shoulder, not in one plane"`

### Task 2: Where an animal is between two pictures (`animalmotion.js`)

**Files:**
- Create: `crates/reef/client/js/animalmotion.js`
- Modify: `crates/reef/client/js/palette.js` (gaits and timing constants)
- Test: `crates/reef/client-tests/animalmotion.test.mjs`

**Interfaces:**
- Consumes: `parseAnimals`; `spread` (Task 1); species names from hello's `animal_species` (`"tisbe"`, `"trochus"`).
- Produces:
  - `palette.js`: `ANIMAL_GAIT = { tisbe: { kind: "dart", darts: [2, 5], dart_ms: 140, flick_fine: 3 }, trochus: { kind: "glide" } }`, `ANIMAL_GAIT_DEFAULT = { kind: "glide" }`, `ANIMAL_SNAP_STEPS = 3`, `ANIMAL_STEP_MS = 10000` (the starting guess of a step's wall time). Reasons in their comments: harpacticoids move in short darts with pauses and flick away when disturbed; a snail glides at an even pace; above three steps a picture's path is not known well enough to draw.
  - `class AnimalMotion` with
    - `take(animals, step: bigint, nowMs: number, names: string[])`: a new animals picture. For every id also in the last picture, the way runs from where it is drawn at `nowMs` to its new place, over `msPerStep · Δstep`; ids new to this picture start at their place; ids gone are dropped. `Δstep` above `ANIMAL_SNAP_STEPS`, zero or negative: every animal is at its new place at once. `msPerStep` is a running mean (weight 0.2) of wall time over step difference between pictures with `Δstep` from 1 to `ANIMAL_SNAP_STEPS`, starting at `ANIMAL_STEP_MS`.
    - `at(i: number, nowMs: number) -> { x, y, depthFrom, depthTo, t }`: fine cells along the way, and how far through the depth change it is (`t` from 0 to 1), for animal `i` of the last picture.
  - Gaits (decide each animal's timing from `spread(id ^ low bits of step, …)` so no two animals move together):
    - `"dart"`: the way is cut into `n` darts (`n` from `darts`), each `dart_ms` long, eased out (fast start, soft stop), at start times spread over the interval; still between darts. A way longer than `flick_fine` fine cells is one dart (the escape jump) at a random moment in the first half of the interval.
    - `"glide"`: an even pace over the whole interval.
- [ ] **Step 1: Write the failing tests** in `animalmotion.test.mjs`:
  - `a_glider_moves_evenly_between_pictures`: pictures at step 1 (x 10) and step 2 (x 12) with 10,000 ms between them; halfway it is at x 11 ± 0.01, at the end at 12.
  - `a_darter_stays_still_between_darts`: a tisbe moving 2 fine cells; sampled every 10 ms over the interval, the position changes in at most `5 · 140 / 10 + 5` samples and is still in the rest; it ends at its new place.
  - `two_animals_do_not_dart_together`: two tisbe with different ids moving the same way in the same picture have different first dart times.
  - `a_long_way_is_one_flick`: a tisbe moving 6 fine cells moves in one dart of at most `dart_ms`.
  - `fast_forward_and_rollback_snap`: a picture 50 steps after the last, and one at an earlier step, put every animal at its new place at once.
  - `a_skipped_frame_moves_over_the_longer_time`: pictures at steps 1 and 3 with 20,000 ms between them (msPerStep 10,000) take the full 20,000 ms.
  - `born_and_gone_animals_neither_slide`: an id new in the second picture is at its place at once; an id missing from it is not asked for.
  - `an_unknown_species_glides`: a species with no `ANIMAL_GAIT` entry moves as `ANIMAL_GAIT_DEFAULT`.
- [ ] **Step 2: Run** the client tests — the new file fails.
- [ ] **Step 3: Implement** `animalmotion.js` and the constants.
- [ ] **Step 4: Run** the client tests — pass.
- [ ] **Step 5: Commit** `git commit -m "Between two pictures an animal moves by its species' gait: copepods dart and pause, snails glide"`

### Task 3: The scene draws animals where they are now

**Files:**
- Modify: `crates/reef/client/js/coralscene.js` (`drawAnimals`, the passes that call it), `crates/reef/client/js/animals.js` (`drawAnimals`, `animalAt` take the moment's places), `crates/reef/client/js/main.js` (feed each animals picture to one `AnimalMotion`; redraw the animals every animation frame while any animal is between two places), `crates/reef/client/js/protocol.js` only if the picture's step is not already kept with `tank.animals`
- Test: `crates/reef/client-tests/coralscene.test.mjs`, `crates/reef/client-tests/animals.test.mjs`; screenshots with `~/shots`

**Interfaces:**
- Consumes: `drawPlace` (Task 1), `AnimalMotion.take` / `.at` (Task 2).
- Produces: `drawAnimals(pixels, tankW, cellPx, animals, layers, colourOf, haze, hidden, spriteOf, placeAt)` where `placeAt(i) -> { px, py, depth }` is the moment's place (the depth mixed from `depthFrom` to `depthTo` by `t`); `animalAt(animals, placeAt, px, py)`.

- [ ] **Step 1: Write the failing tests**:
  - `coralscene.test.mjs` `animals_are_drawn_where_the_motion_puts_them`: with a stub motion giving x + 1 for every animal, the copepod's pixel is one fine cell to the right of its picture's place.
  - `animals.test.mjs` `a_click_picks_an_animal_where_it_is_drawn_now`: `animalAt` with a `placeAt` that moved animal 0 ten pixels finds it at the new point and not at the old.
  - `animals.test.mjs` `an_animal_deep_in_the_rock_layer_is_hidden_behind_the_rock`: an animal of layer 0 drawn at a depth above `DEPTH.rock` is left out where `rockInFront` is true; one at a depth below `DEPTH.rock` is drawn over it.
- [ ] **Step 2: Run** the client tests — fail.
- [ ] **Step 3: Implement**: the hidden test becomes by depth (behind `DEPTH.rock` and over drawn rock: hidden; behind `DEPTH.front` and over the front layer's drawn solids: hidden, as `Motes.hidden` does), for every layer, not only the back. Animals of every layer are drawn in the pass of the depth they are drawn at (front of `FRONT_TO` with the front layer's pass, the rest with the rock layer's), so a copepod spread to depth 0.1 is drawn over the rock and one at 0.7 under the corals in front of it.
- [ ] **Step 4: Run** the client tests and the browser tests (`NODE_PATH=~/shots/node_modules REEF_CHROMIUM=/usr/bin/chromium cargo test -p reef --release --test client -- --ignored --test-threads 1`) — pass.
- [ ] **Step 5: Look**: a local `reef serve` on port 53712 with a scratch data dir (never the live service), a new tank with copepods and a trochus, `~/shots/shot.cjs` with `LOCAL_JS=1`: one screenshot at normal speed, and twelve screenshots one second apart cut into a strip, to show the owner that the copepods spread over the rock and the water and move in darts, not together. The owner's acceptance of the look is asked in the pull request (standing rule: looks are judged in a browser screenshot).
- [ ] **Step 6: Commit** `git commit -m "The scene draws every animal at its place of the moment, spread in depth, hidden only behind what is drawn before it"`

### Task 4: What an animal stands on, the face included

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

### Task 5: Crawling over the round rock, letting go of the face, landing on it

**Files:**
- Modify: `crates/reef-core/src/animal/motion.rs` (`move_animal`), `crates/reef-core/src/animal/crawl.rs` (`move_forager` step 3, a closed face like a closed glass tile)
- Test: unit tests in `motion.rs` and `crawl.rs`

**Interfaces:**
- Consumes: `face_spot`, `spot_of_animal` (Task 4).
- Produces: the movement rules, in `move_animal`'s doc comment:
  - Holding and crawling in the rock layer, a part of the move into a fine cell of rock with a standable face puts the animal on the face there (`on_face` true) instead of being refused.
  - On the face, a part into another standable face moves over it; a part into the rock layer's free water or surface takes it off the face onto that place (the rock's top and sides); a part into coral, covered rock or beyond the tank is refused (it slides, as on any surface). No current, no sinking while on the face.
  - On the face and letting go or jumping: it goes into the front layer's water at its place (`layer` Front, `on_face` false) and moves on as any swimmer that step.
  - In the front layer's open water, crossing backwards (output 6 below 0.25) where the rock layer's fine cell at its place has a standable face: it lands on the face, holding.
  - A forager (step 3 of `move_forager`): holding on a front-layer surface and asked backwards where the face behind it is standable, it steps onto the face; on the face and asked frontwards where the front fine cell is water or a surface, it steps off into the front layer, holding.
  - A face that became covered under an animal: as Review Focus line 4.
- [ ] **Step 1: Write the failing tests** (tiny world: one rock block in the rock layer, water in front): `a_crawler_on_the_rocks_top_crawls_onto_the_face`, `a_crawler_on_the_face_crawls_back_onto_the_top`, `the_face_does_not_continue_under_sand`, `letting_go_of_the_face_puts_it_in_the_front_water`, `a_swimmer_in_front_lands_on_the_face_when_it_crosses_back`, `the_current_does_not_move_an_animal_on_the_face`, `a_covered_face_lets_its_animal_go`, `a_snail_steps_between_the_front_sand_and_the_face`.
- [ ] **Step 2: Run** `cargo test -p reef-core --release --lib animal` — fail.
- [ ] **Step 3: Implement**.
- [ ] **Step 4: Run** both normal suites — pass.
- [ ] **Step 5: Commit** `git commit -m "The rock is one surface: animals crawl from its top onto its face and back, and let go of the face into the front water"`

### Task 6: Senses and eating on the face

**Files:**
- Modify: `crates/reef-core/src/animal/senses.rs` (swarm and forager inputs), `crates/reef-core/src/animal/body.rs` (grazing reads `spot_of_animal`, done in Task 4; check the slot's food and booking)
- Test: unit tests in `senses.rs` and `body.rs`

**Interfaces:**
- Consumes: Task 4, Task 5.
- Produces, for an animal on the face: food sensed and grazed is the face slot's film (`film_food` of that slot); light is the face slot's light (the light the face film grows by); the current sensed is the front layer's at its cell; the neighbours for touch and free ways are read with the face's rule (a standable face or the rock layer's water is free, a coral of either layer is coral, covered rock is solid); the height sense counts down the face to the first fine cell that is not a standable face.
- [ ] **Step 1: Write the failing tests**: `on_the_face_it_senses_the_face_film_not_the_back`, `on_the_face_it_feels_the_face_light`, `a_copepod_grazes_the_face_slot_and_the_books_close`, `a_coral_beside_the_face_is_felt`.
- [ ] **Step 2: Run** — fail.
- [ ] **Step 3: Implement**.
- [ ] **Step 4: Run** both normal suites — pass.
- [ ] **Step 5: Commit** `git commit -m "On the rock's face an animal senses and grazes the face's film under the face's light"`

### Task 7: Save format 15, protocol 11, the face on the page

**Files:**
- Create: `crates/reef-core/src/save/v14.rs` and its fixture (written by the program before this plan, as the other frozen formats are)
- Modify: `crates/reef-core/src/save/mod.rs` (`VERSION` 15, upgrade 14 → 15), `crates/reef/src/serve/animals.rs` (`layer` 4), `crates/reef/src/serve/wire.rs` (`PROTOCOL` 11 and "What changed from protocol 10"), `crates/reef/src/serve/inspect.rs` (`/api/animal` layer `"face"`), `crates/reef/client/js/animals.js` (`FACE = 4`), `crates/reef/client/js/animalplace.js` (a face animal: depth `DEPTH.rock`, drawn at its place on the rock face, `surfaceOf` gives `"face"`), `crates/reef/client/js/animalmotion.js` only if needed, `crates/reef/client/js/inspector.js` ("on the rock's face"), `docs/params-changelog.md` (format 15 entry), `crates/reef/client/js/protocol.js` (the protocol number)
- Test: `save` tests (v14 fixture loads and upgrades), `serve/animals.rs` tests, `animalplace.test.mjs`, `inspector.test.mjs`

- [ ] **Step 1: Write the failing tests**: `format_14_upgrades_with_nobody_on_the_face`, `an_animal_on_the_face_is_layer_4_in_the_picture`, `api_animal_says_face`, JS `a_face_animal_is_drawn_on_the_rock_at_its_place` (depth `DEPTH.rock`, not pulled like a rim animal), `the_inspector_says_on_the_rocks_face`.
- [ ] **Step 2: Run** both normal suites and the client tests — fail.
- [ ] **Step 3: Implement**.
- [ ] **Step 4: Run** both normal suites, the client tests and the browser tests — pass.
- [ ] **Step 5: Commit** `git commit -m "Format 15 and protocol 11: animals on the rock's face are saved, sent and drawn"`

### Task 8: The check, once

- [ ] **Step 1: Run** once (an `#[ignore]`d probe beside `settle_probe.rs`, `tests/face_probe.rs`): a new reference tank (`reef new --seed 7`) run in, with copepods and two trochus, one fed tank day (`FEED` 0.18, lamp 1000). Print the copepods' share on faces, on the rock layer's outline, on sand, on the glass, in open water; the carbon grazed from face slots against back slots; the trochus's time on faces.
- [ ] **Step 2: Look** at a local server's screenshot (port 53712, scratch data dir) of the same tank: copepods over the rock's face, spread in depth (Task 1), moving in darts.
- [ ] **Step 3: Report** the numbers and the screenshot to the owner; change no parameter. Open questions for the owner, not decided here: whether the trochus's starter brains (fitted without faces, handoff `docs/handoff-stage3-patch2.md`) and the copepod's dials need a new fit once faces exist; whether the sand bed's front face should become a surface the same way.
- [ ] **Step 4: Commit** the probe and the record in `docs/params-changelog.md` (`git commit -m "The face check: where copepods and snails stand once the rock is one surface"`).

### Finish

- [ ] Both normal suites, the client tests and the browser tests pass on the branch; one fresh review of the whole branch on the most capable model; its faults fixed.
- [ ] Push the branch and open one pull request into `stage3` with the screenshots of Tasks 3 and 8 and the check's numbers. Do not merge it and do not deploy: the owner decides both (the format change needs `reef migrate` or a new tank).
