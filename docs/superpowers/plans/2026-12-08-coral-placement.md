# Coral placement Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Dragging a frag from the shop follows the pointer at once, snaps in the browser to a
place of the layer chosen with a Front | Middle toggle, always sets the frag where it is shown; the
Pocillopora shop frag tilts with its surface and may stand on sand in both layers.

**Architecture:** reef-core gives the shop frag its tilt and sand footing, and lists every
standable place of a species with its light/current levels and whether it lies over rock. The
server keeps that list (and the current's speeds) in `Known` and serves it at
`GET /api/species/{name}/places`. The client fetches it once per drag, snaps and judges per
animation frame from it, and asks `fit` only for the exact shape of the snapped place.

**Tech Stack:** Rust (reef-core, reef/axum), vanilla ES modules, Node's test runner
(`crates/reef/client-tests/*.test.mjs`, run by `crates/reef/tests/client.rs`).

**Spec:** `docs/superpowers/specs/2026-12-08-coral-placement-design.md`

## Global Constraints

- Always build and test in release: `cargo test -p reef-core --release`, `cargo test -p reef --release`.
- The whole normal suite stays under 8 minutes; new tests are unit tests on tiny worlds
  (`testutil::small_world`, `coral_world`), a few steps at most. No multi-day run.
- Comments and docs follow the project's prose style (plain words, full sentences, no jargon), as the
  surrounding code does.
- The interface names the layers **Front** and **Middle** (Middle = `Layer::Rock`, wire `"rock"`). No Back.
- `SHOP_FRAG_M` stays 0.05 m (17 fine cells); `SNAP_CELLS` stays 10.
- Recruits (`Corals::frag_shape`, `Frag::Small`) are not changed.
- No new field in the species sheets; no world format or protocol bump (nothing stored changes).
- Clamp of the tilt: [-90°, +90°] from upright.

## Review Focus

1. A Front drag over the rock's face: the ghost must be drawn at the depth `coralscene.depthOf`
   will use (rock depth when a cell lies over rock), so the set colony does not jump. → Task 5 test
   `front_snap_over_rock_is_searched_from_the_rock_depth`, Task 6 test `ghost_over_rock_is_drawn_at_rock_depth`.
2. The places' map not yet arrived when the pointer moves, or its request failed: grey ghost at
   the pointer, drop says "not judged", no exception. → Task 6 test `before_the_map_comes_the_frag_is_grey_and_a_drop_sets_nothing`.
3. A `fit` answer that comes after the ghost moved on, or that snapped to another cell than asked
   (tank changed): shape ignored for the shown place, generic shape kept. → Task 6 test `a_shape_for_another_place_is_not_drawn`.
4. Switching the toggle while the shop is open, then dragging: the drag uses the new layer, and the
   choice survives closing and reopening the shop. → Task 6 test `the_toggle_decides_the_layer_and_is_kept`.
5. A frag on a ceiling (rock only above): clamped to sideways, never pointing down. → Task 2 test
   `a_frag_under_an_overhang_is_held_to_sideways`.

---

### Task 1: Stony shop frags stand on sand in both layers

**Files:**
- Modify: `crates/reef-core/src/coral/frag.rs` (stony branch of `shop_frag`: `solid`, error texts)
- Test: same file, `mod tests`

**Interfaces:**
- Produces: `shop_frag` accepts a stony frag whose foot disc touches sand in the rock layer.
  Error texts: rock layer `"a frag in the rock layer needs rock or sand to stand on"`; front layer
  unchanged.

- [ ] **Step 1: Write the failing tests**
  - `a_stony_shop_frag_stands_on_rock_layer_sand`: in `small_world`, find a rock-layer fine cell
    of open water whose cell below is sand (and none of the foot disc touches rock); assert
    `shop_frag(&w.fine(Layer::Rock), None, &w.corals.species[0], x, y).is_ok()` and
    `w.corals.can_place_shop(..., 0, Layer::Rock, x, y, ...)` is `Ok` or fails only for another
    colony/patches reason (not footing).
  - `a_soft_shop_frag_on_sand_is_refused_in_both_layers`: species 1 (xenia) at a sand-top cell
    without rock near, `Layer::Rock` with `behind = None` and `Layer::Front` with
    `behind = Some(&w.grid)` (a front sand-top cell with no rock behind): both `Err`.
  - `a_recruit_still_needs_rock_in_the_rock_layer`: `Corals::frag_shape(..., None, sp0, x, y)` at
    the same rock-layer sand cell is `Err` (recruits are unchanged).
- [ ] **Step 2: Run** `cargo test -p reef-core --release coral::frag` — the first test FAILS (footing error).
- [ ] **Step 3: Implement** in the stony branch: `solid` = rock or sand in either layer (drop the
  `behind.is_some()` guard on sand); rock-layer error text as above. Update the doc comment of
  `shop_frag` ("on rock or sand").
- [ ] **Step 4: Run** `cargo test -p reef-core --release` — PASS (fix any test that asserted the old refusal).
- [ ] **Step 5: Commit** `git commit -m "A stony shop frag stands on sand in the rock layer too"`

### Task 2: The Pocillopora shop frag tilts with its surface

**Files:**
- Modify: `crates/reef-core/src/coral/frag.rs` (stony branch of `shop_frag`; new private fn)
- Test: same file

**Interfaces:**
- Produces: `fn way_out_of(fine: &Fine, behind: Option<&Grid>, x: i64, y: i64, reach: f64) -> f32`
  (private): the start angle (0 = up, positive to the right, as `dir`), clamped to ±π/2. Solid =
  rock or sand (as Task 1). Sum over solid fine cells within distance `reach` (= `branch_radius_cells + 2.0`)
  of the unit vectors from the solid cell to the foot; angle = `atan2(sum_x, -sum_y)`; zero sum or
  no solid cell → 0.0. Clamp: angles beyond ±π/2 go to ±π/2 by their sign (exactly π → +π/2 is
  fine; document the choice).

- [ ] **Step 1: Write the failing tests** (build tiny fines by hand with a `Grid`/`Occupancy`, or
  find sites in `small_world`, whichever the existing tests in this file do):
  - `a_frag_on_flat_rock_is_upright`: the existing upright test still holds: first tip angle
    before forking is 0, height 17–18, foot disc bottom at y + 2.
  - `a_frag_on_a_wall_leans_away_from_it`: foot beside rock on its left only → `tips` all have
    angle in (0, π/2 + half] and the frag's mean x is greater than the foot's x.
  - `a_frag_on_a_slope_leans_partly`: rock below and to the left (a 45° step) → start angle
    strictly between 0 and π/2 (test `way_out_of` directly).
  - `a_frag_under_an_overhang_is_held_to_sideways`: rock only above → `way_out_of` returns ±π/2, never |angle| > π/2.
  - `a_tilted_frag_is_five_centimetres_along_its_lean`: for the wall case, the extent of the cells
    projected on the start direction `(sin a, -cos a)` is 17 or 18 fine cells.
  - `the_same_place_gives_the_same_tilted_frag`: two calls, equal `FragShape`.
- [ ] **Step 2: Run** `cargo test -p reef-core --release coral::frag` — new tests FAIL.
- [ ] **Step 3: Implement**: start tip angle = `way_out_of(...)`; replace the `height` stop rule
  by the extent of `cells` projected on the start direction (max − min of `cx*sin a − cy*cos a`,
  rounded, + 1) ≥ `high`. For a = 0 this equals today's vertical span, so upright frags are unchanged.
- [ ] **Step 4: Run** `cargo test -p reef-core --release` — PASS.
- [ ] **Step 5: Commit** `git commit -m "The Pocillopora shop frag leans away from the surface it stands on"`

### Task 3: The list of a species' places

**Files:**
- Modify: `crates/reef-core/src/coral/mod.rs` (`can_place_beside` → shape-returning variant)
- Modify: `crates/reef-core/src/coral/place.rs` (`Spot`, `places_and_spots`, `fit` takes speeds)
- Modify callers of `place::fit` (`crates/reef/src/serve/inspect.rs:254`, `:1388`)
- Test: `place.rs` `mod tests`

**Interfaces:**
- Produces in `coral/mod.rs`: `pub(crate) fn placeable_shape(&self, grids: [&Grid; 2], species: usize, layer: Layer, x: usize, y: usize, p: &Params, n_patches: usize, frag: Frag) -> Result<FragShape, String>`;
  `can_place_beside` becomes `placeable_shape(..).map(|_| ())`.
- Produces in `place.rs`:
  ```rust
  pub struct Spot { pub layer: Layer, pub x: u16, pub y: u16, pub light: Level, pub flow: Level, pub over_rock: bool }
  pub fn places_and_spots(world: &World, noon: &NoonLight, speeds: &[Flow; 2], needs: &Needs, species: usize) -> (Places, Vec<Spot>)
  pub fn places(world, noon, needs, species) -> Places   // = places_and_spots(.., &world.speeds(), ..).0
  pub fn fit(world: &World, noon: &NoonLight, speeds: &[Flow; 2], needs: &Needs, species: usize, layer: Layer, x: usize, y: usize) -> Fit
  impl NoonLight { pub fn par_of(&self, layer: Layer, w: usize, cells: &[(usize, usize)]) -> Option<f64> }  // par_at uses it
  ```
  `over_rock`: some cell of the shape lies, by its environment cell (`x / FINE`, `y / FINE`), on
  `CellKind::Rock` of the rock layer's grid (`world.grid`) — the rule of `coralscene.depthOf`. Always
  false for `Layer::Rock` spots (they are drawn at rock depth anyway; the client ignores it there).
  The walk computes each shape once (from `placeable_shape`) and reuses it for the light and `over_rock`.

- [ ] **Step 1: Write the failing tests**
  - `spots_are_the_standable_cells_with_their_levels` (`coral_world(3)`, both species): the spots'
    set of (layer, x, y) equals the cells where `can_place_shop` is Ok; each spot's light/flow
    equals `fit(..)`'s; counts in the returned `Places` equal `places(..)` (and the existing
    `places_count_only_standable_cells` still passes).
  - `a_front_spot_against_the_rock_is_over_rock`: a front spot from `frag_site(&w, 1, Layer::Front, ..)`
    whose shape has a cell over rock → `over_rock`; a front spot on open sand away from rock → not.
- [ ] **Step 2: Run** `cargo test -p reef-core --release coral::place` — FAIL (no such items).
- [ ] **Step 3: Implement** as in Interfaces; update `fit`'s callers to pass `&world.speeds()` for now (Task 4 passes the cached ones).
- [ ] **Step 4: Run** `cargo test -p reef-core --release` and `cargo build -p reef --release` — PASS.
- [ ] **Step 5: Commit** `git commit -m "The places a species' frag can stand on are listed with their light, current and depth"`

### Task 4: The server keeps the places and answers `/api/species/{name}/places`

**Files:**
- Modify: `crates/reef/src/serve/inspect.rs` (`Known`, `Question::Places`, answer, `fit` uses cached speeds)
- Modify: `crates/reef/src/serve/http.rs` (route + handler beside `fit`)
- Test: `inspect.rs` tests; `crates/reef/tests/serve.rs::species_sheets_and_fits_are_answered`

**Interfaces:**
- Consumes: `place::places_and_spots`, `place::fit` with speeds (Task 3).
- Produces: `Known { noon, needs, places, spots: Vec<Vec<Spot>>, speeds: [Flow; 2] }` (made in one
  walk per species); `Question::Places { name: String }` (in `needs_known`, `species_known`,
  `answer_known`). JSON answer:
  `{ "rock": [x, y, code, ...], "front": [x, y, code, ...] }`, flat arrays of numbers, where
  `code = light + 4 * flow + 8 * over_rock` with light 0 too little / 1 ok / 2 too much, flow 0 too little / 1 ok.
  Route `GET /api/species/{name}/places`; 404 for an unknown species (as `species`).

- [ ] **Step 1: Write the failing tests**
  - inspect.rs `places_answer_is_the_kept_spots`: `answer_known(&w, &known, &Question::Places{ name: "pocillopora_damicornis".into() })`;
    decode triples; equal to `known.spots[0]` by layer, x, y and code; length of `rock` + `front` = 3 × `known.places[0].standable`.
  - inspect.rs `fit_uses_the_kept_speeds`: set `known.speeds` to a field with every speed 9.0;
    `fit` answer's `flow_m_s` = 9.0 at a standable place.
  - serve.rs, in `species_sheets_and_fits_are_answered`: `GET /api/species/pulsing_xenia/places` is
    200 with `rock` and `front` arrays whose length is a multiple of 3; `/api/species/a_stranger/places` is 404.
- [ ] **Step 2: Run** `cargo test -p reef --release places_answer fit_uses_the_kept species_sheets` — FAIL.
- [ ] **Step 3: Implement** as in Interfaces; `inspect::fit` passes `&known.speeds`.
- [ ] **Step 4: Run** `cargo test -p reef --release` — PASS (the `sim.rs` tests that poke `known.places` still compile).
- [ ] **Step 5: Commit** `git commit -m "The server keeps a species' places and answers them in one request"`

### Task 5: Snapping in the browser (pure module)

**Files:**
- Create: `crates/reef/client/js/placing.js`
- Modify: `crates/reef/client/js/api.js` (`places(name)`)
- Test: create `crates/reef/client-tests/placing.test.mjs`; `api.test.mjs`

**Interfaces:**
- Produces in `placing.js` (pure, no DOM):
  ```js
  export const SNAP_CELLS = 10;
  export function spotsOf(answer, fineW, fineH)   // → { rock: Int32Array grid, front: Int32Array grid, fineW, fineH }: per fine cell code+1 (0: no spot)
  export function levelsOf(code)                  // → { light: "too little"|"ok"|"too much", flow: "too little"|"ok", overRock: bool }
  export function snapIn(grid, fineW, fineH, x, y, accept = () => true) // → { x, y, code } | null; order of frag::nearest_place:
                                                  //   |dx|,|dy| ≤ SNAP_CELLS, least dx²+dy², then smaller y, then smaller x
  export function snapAt(spots, layer, tankW, sceneH, px, py) // → { layer: "rock"|"front", x, y, code, overRock } | null
  export function cellsOverRock(cells, scene)     // → bool: a cell's env cell (floor(x/2), floor(y/2)) is rock in scene.rockMask (width scene.cellsWide)
  export function verdictOf(code)                 // → the words of shop.js verdictWords for these levels ("light good, current weak")
  ```
  `snapAt`: Middle (`layer === "rock"`): unproject (`projection.js`) at `DEPTH.rock`, fine cell =
  `floor(art / 2)` clamped, `snapIn(spots.rock, ...)`. Front: unproject at `DEPTH.rock` and at
  `DEPTH.front`; `snapIn(spots.front, …, accept: overRock)` from the rock-depth cell and
  `snapIn(spots.front, …, accept: !overRock)` from the front-depth cell; of the two, the one whose
  centre projected at its own depth lies nearer (px, py) wins. Null outside the picture
  (`px`/`py` outside `[0, tankW) × [0, sceneH)`).
- `api.places(name)` → `get("api/species/NAME/places")`, with missing arrays as `[]`.

- [ ] **Step 1: Write the failing tests** (`placing.test.mjs`)
  - `codes_decode_to_levels`: `levelsOf(1 + 4 + 8)` = `{ light: "ok", flow: "ok", overRock: true }`; `levelsOf(2)` light "too much", flow "too little".
  - `snap_picks_the_nearest_then_higher_then_left`: grid with spots at (10,12), (12,10), (8,10) asked from (10,10): (8,10) and (12,10) tie at d²=4 with (10,12); expect (8,10) (y 10 < 12, then x 8 < 12).
  - `snap_reaches_ten_cells_not_eleven`: one spot at dx = 10 → found; at dx = 11 → null.
  - `middle_snaps_only_to_rock_layer_spots`: a front spot at the pointer's cell and a rock spot 3 cells away → Middle gives the rock spot.
  - `front_snap_over_rock_is_searched_from_the_rock_depth`: a front over-rock spot at the cell
    unprojected at rock depth, nothing else → Front snaps to it; the same spot without the
    over-rock bit and the pointer more than 10 cells away at front depth → null.
  - `outside_the_picture_is_no_place`.
  - `cells_over_rock_follow_the_rock_mask`.
  - `api.test.mjs`: `places` asks `api/species/pocillopora_damicornis/places` and fills missing arrays.
- [ ] **Step 2: Run** `cargo test -p reef --release --test client` — FAIL.
- [ ] **Step 3: Implement** as in Interfaces (a typed-array grid per layer; `snapIn` walks the 21×21 window).
- [ ] **Step 4: Run** `cargo test -p reef --release --test client` — PASS.
- [ ] **Step 5: Commit** `git commit -m "The browser snaps a frag to the places of the chosen layer itself"`

### Task 6: The shop's toggle and the drag

**Files:**
- Modify: `crates/reef/client/index.html` (shop panel: toggle) and its stylesheet (follow the
  look of existing pressed buttons; find with `grep -n aria-pressed crates/reef/client`)
- Modify: `crates/reef/client/js/shop.js` (`Shop`: layer, map, per-frame moves, shape fetch, drop)
- Modify: `crates/reef/client/js/ghost.js` (`ghostShape`/`ghostImage`: `overRock` → depth)
- Modify: `crates/reef/client/js/main.js` (`tankNow`: give `scene`, drop `placeOf`; `placeUnder` stays for the species sheet click)
- Test: `crates/reef/client-tests/shop.test.mjs`, `ghost.test.mjs`

**Interfaces:**
- Consumes: Task 5's `spotsOf`, `snapAt`, `cellsOverRock`, `verdictOf`, `api.places`; `api.fit`.
- Produces:
  - index.html: `<p data-shop="layer" class="layer-toggle"><button type="button" data-layer="front" aria-pressed="false">Front</button><button type="button" data-layer="rock" aria-pressed="true">Middle</button></p>` before `data-shop="cards"`.
  - `Shop.layer`: `"rock"` (default) or `"front"`, set by the buttons, kept for the page's life.
  - `tankNow()` returns `{ artAt(x, y), scene, live, hold(on), ghost(shape, form) }` (no `placeOf`).
  - `Shop` options gain `frame` (default `requestAnimationFrame`; tests pass `(fn) => fn()`).
  - `ghostShape(fit, place, last, soft)` keeps its signature; returned shape gains `overRock`
    (bool): from `place.overRock` for grey/generic and moved shapes, from `cellsOverRock(fit.cells, scene)`
    for an exact one (ghostShape gets `scene` as a 5th optional argument for that). `ghostImage`
    draws at `DEPTH.rock` unless `layer === "front" && !overRock`.
  - The label text: `"Middle · " + verdict` / `"Front · " + verdict`; "no room here" without a snap.
- Behaviour (spec §6–13): `begin` fetches `api.places(species)` once and builds `spotsOf`; until it
  comes (or if it fails) the ghost is grey at the pointer and a drop keeps "not judged". Pointer
  moves are coalesced: `moveTo` stores the latest (x, y), schedules one `frame` callback which
  snaps (`snapAt(spots, this.layer, …)`) and redraws only if the snapped place or shape changed.
  The exact shape is asked with the existing `DragFit` (`gapMs: 0`) for the snapped place; answers
  go into a `Map` cache keyed `layer:x:y` (at most 32 entries, oldest dropped); an answer whose
  `snapped` differs from the place asked is not used as its shape. Drop over the tank (not under a
  panel) with a snapped place sends `addCoralOf(card, snapped, brain)` at once; without one,
  "no room here".

- [ ] **Step 1: Write the failing tests** (`shop.test.mjs`, with the fake DOM and a fake api whose
  `places` and `fit` resolve on demand)
  - `the_toggle_decides_the_layer_and_is_kept`: press Front → `shop.layer === "front"`, aria-pressed swaps; close and reopen the shop → still front; a drag then snaps only to front spots.
  - `a_drop_sets_the_frag_at_the_snapped_place_without_waiting_for_its_shape`: map resolved, `fit` never resolves; move, drop → one `AddCoral` posted with the snapped layer/x/y.
  - `before_the_map_comes_the_frag_is_grey_and_a_drop_sets_nothing`: `places` unresolved (and in a second case rejected) → ghost `grey: true`, drop posts nothing, label "not judged".
  - `moves_in_one_frame_snap_once`: with a deferred `frame`, three `moveTo` calls → one snap and one `tank.ghost` call when the frame runs.
  - `a_shape_for_another_place_is_not_drawn`: `fit` answers for place A after the pointer moved to B → ghost not drawn with A's cells; a `fit` answer whose `snapped` differs from what was asked → generic shape kept.
  - `the_label_names_the_layer_and_the_verdict`: "Middle · light good, current weak".
  - Remove or rewrite the old tests built on `tankNow().placeOf` and the 250 ms gap.
  - `ghost.test.mjs` `ghost_over_rock_is_drawn_at_rock_depth`: the same front shape with `overRock` true and false → `ghostImage(...).left/top` equal `project(..., DEPTH.rock)` resp. `DEPTH.front`.
- [ ] **Step 2: Run** `cargo test -p reef --release --test client` — FAIL.
- [ ] **Step 3: Implement** as in Interfaces; update the header comments of `shop.js` and `ghost.js` to say how placing works now.
- [ ] **Step 4: Run** `cargo test -p reef --release --test client` — PASS.
- [ ] **Step 5: Try it in the app** (the `run` skill): start `reef serve` on a test tank, open the
  shop, drag a Pocillopora card over the rock with Middle and with Front, onto the front sand and
  onto rock-layer sand; check the ghost follows without lag, the label, the tilt on a slope, and
  that the set colony appears where the ghost was. Screenshot.
- [ ] **Step 6: Commit** `git commit -m "The shop places a frag in the layer chosen, snapping as the pointer moves"`

### Task 7: Whole suite and timing

- [ ] **Step 1: Run** `time (cargo test -p reef-core --release && cargo test -p reef --release)` — PASS, under 8 minutes.
- [ ] **Step 2: Run** `cargo clippy --release --all-targets -- -D warnings` and `cargo fmt --check` — clean.
- [ ] **Step 3: Commit** any fixes.
