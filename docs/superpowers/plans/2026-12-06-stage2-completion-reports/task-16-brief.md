### Task 16: Corals in the scene

**Files:**
- Modify: `crates/reef/client/js/coralscene.js` (rewritten), `sprites.js`, `fluorescence.js`, `coralscene.test.mjs`, `crates/reef/src/serve/http.rs` (the sprite count), remove from `assets/` and `crates/reef/client/sprites/`: `pocillopora_*_tissue*`, `pocillopora_*_tip*`, `pocillopora_skeleton_tile_base.png`

**Interfaces:**
- Consumes: `Scene`, `bodyOf`, `sampleCells`, `project`, shapes (cells, stalk paths, tips), coral state, `colonies[i].flow`/current, `adrift`.
- Produces: `class CoralScene { draw(scene, shapes, state, frame, timeS) -> pixels; colonyAt(px, py) -> { colony, stalk | null } | null }` (front layer first, then rock layer; for a soft colony the stalk whose cells are nearest).
- A stony colony: `bodyOf` its fine cells (per colony, cached until its cells change), colour per pixel from its patches by `sampleCells` (host over skeleton, symbiont cover, as `palette.js` has them), times `shadeOf`, lit by the patches' face light; dead: skeleton only. Crust: rock pixels within 3 px of the colony's body take 60 % of the colony's nearest tissue colour. Polyps: the existing 3 × 3 strips on patches. Fluorescence: on living tissue pixels where `(x·3 + y·5) % 7 == 0` or the polyp is drawn, by `fluorescence.js`.
- Xenia: each stalk's body from its path's cells; drawn shifted sideways by the colony's current, growing along the stalk (as `motion.js` leans today), and bent downward by up to 30 % of its length as its patches' `ext` goes to 0; crowns at the far end from the existing pulse and bud frames. A colony adrift: one bud frame at `project(x, y, depth)`.

- [ ] **Step 1: Failing tests**: `a_stony_coral_has_no_cell_stairs`; `its_colour_follows_its_patches` (bleached half is paler); `a_dead_colony_is_bare_skeleton`; `the_crust_joins_coral_and_rock` (rock pixels next to the foot are tinted, rock 6 px away is not); `a_coral_in_the_dark_is_dark`; `fluorescence_only_on_living_tissue`; `a_xenia_stalk_follows_its_path` (a path that bends right is drawn bending right); `it_leans_with_the_current_and_droops_with_its_polyps_in`; `nothing_moves_in_still_water_with_polyps_out`; `a_piece_adrift_is_drawn_at_its_depth` (smaller and hazier at depth 0.9 than at 0.1); `colonyAt_finds_the_front_coral_first_and_the_stalk`; Rust: the embedded sprite count assertion with the new number.
- [ ] **Step 2: Run, implement, run**; expect PASS. Commit.

