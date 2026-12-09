# Animals drawn alive: depth and movement on the page, Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every moving animal, today's copepods and trochus and every later species, is drawn spread through the depth of its layer and moves between the simulation's steps the way its real animal moves in a reef tank, instead of sitting in lines in one plane and jumping all at once every step.

**Architecture:** Page only; the simulation, the save and the wire stay as they are. Two pure modules beside `animals.js`: `animalplace.js` says where an animal is drawn (its depth within its layer, its point on the surface it stands on), `animalmotion.js` says where it is drawn at a moment between two animals pictures (a gait per species: darts with pauses, or a glide). `coralscene.js` draws through them every animation frame.

**Tech Stack:** plain ES modules in `crates/reef/client/js`, Node's test module (`crates/reef/client-tests/*.test.mjs`, run by `cargo test -p reef --release --test client`), the browser tests and `~/shots` for screenshots.

**Spec:** the owner's remarks of 2026-12-09 (quoted under Decisions), the stage 3 framework design `docs/superpowers/specs/2026-12-07-stage3-animal-framework-design.md` section 10 (the picture). Companion plan: `docs/superpowers/plans/2026-12-09-rock-face-for-animals.md` (the rock as one round surface in the simulation; its last task draws animals on the face through this plan's `animalplace.js`).

## Decisions (owner, 2026-12-09)

- "copepods within the same z-layer could (visually) just be dispersed evenly among this z-layer in the visual representation. this should affect all future moving animals also, producing a natural look with any animals dispersed in depth between all visible z-layers (mid/rock and front). this would typically not affect the simulation."
- "the movement should, although the simulation is just an approximation to reality, look like in a real reef tank. this also affects any moving animal which exists and will exist in the future."
- Observed: copepods drawn as lines along the rock layer's outline and the right side pane; every animal jumps at the same moment every few seconds (one step is 10 s of tank time: a crawling copepod covers about 5 mm a step, a swimming one about 20 mm, so each step is a visible hop).

## Global Constraints

- Display only: no change to `reef-core`, the save format or the wire protocol (10).
- A display choice is a named constant in `palette.js` with a one-line reason ("a display choice", or its source), as the motes' constants are.
- Pure modules: no DOM, no clock of their own; time comes in as an argument (as `motion.js` and `motes.js` do).
- Seeded, never `Math.random`: the same tank looks the same in every browser (an animal's spread and timing come from its id).
- Every new constant and module is documented in its header comment in the house style (plain sentences, what it is and why).
- Release builds and tests only (`CLAUDE.md`); the client tests stay unit tests.

## Review Focus

- A frame skipped by the server (frames "can pass unseen", `serve/http.rs`) gives a step difference of 2 or 3: the animal still moves smoothly, over the longer time.
- Fast forward and rollback (`wentBack` in `protocol.js`): a step difference above `ANIMAL_SNAP_STEPS` or backwards shows the new places at once, with no long slide across the tank.
- An animal born, bought, eaten or exported between two pictures appears or vanishes at once; it never slides in from (0, 0).
- An animal that changes layer between two pictures moves through depth smoothly; it is never drawn hidden behind rock in the middle of a dart from the front layer.
- A click on an animal picks it where it is drawn now, not where the last picture put it.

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
- [ ] **Step 5: Look**: a local `reef serve` on port 53712 with a scratch data dir (never the live service), a new tank with copepods and a trochus, `~/shots/shot.cjs` with `LOCAL_JS=1`: one screenshot at normal speed, and twelve screenshots one second apart cut into a strip, to show the owner that the copepods spread over the rock and the water and move in darts, not together. The owner's acceptance closes the plan (standing rule: looks are judged in a browser screenshot).
- [ ] **Step 6: Commit** `git commit -m "The scene draws every animal at its place of the moment, spread in depth, hidden only behind what is drawn before it"`
