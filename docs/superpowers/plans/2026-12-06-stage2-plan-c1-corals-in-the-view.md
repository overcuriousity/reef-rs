# Stage 2 Plan C1: corals in the view. Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A viewer sees the tank's corals in the browser as the simulation has them (shape, colour under the tank's light, polyps, pulsing, lean, motes, glow), can inspect a patch and its colony, and can read a species sheet with each need checked against the tank and against a place.

**Architecture:** The server sends state, never pixels: protocol 4 adds four pictures (cell kinds, coral shapes, coral state, flow) and colony rows to the frame; all pictures go through one table keyed by tag. The browser treats sprites as material: RGB becomes a 16-band reflectance once, is lit by each face's light through the existing converter, and is moved on the browser's clock from eased stream values. The simulation's rules and numbers do not change; the only core additions are read-only (the current's direction, light at a place at noon, sheet prose).

**Tech Stack:** Rust (reef-core, reef: axum, serde, flate2, include_dir), plain JS modules without a build step, `node --test` for client unit tests, Playwright for the one ignored browser test.

**Spec:** `docs/superpowers/specs/2026-12-06-stage2-plan-c1-corals-in-the-view-design.md` (approved 2026-12-06). Also binding: `docs/superpowers/specs/2026-12-02-reef-rs-design.md` sections 9 and 10, `docs/art/sprite-brief.md` ("How the program uses coral art"), `CLAUDE.md`.

## Global Constraints

- Always build and test in release: `cargo test -p reef-core --release`, `cargo test -p reef --release`. Both together stay under 8 minutes.
- Normal tests are unit tests on tiny worlds (`reef_core::testutil::coral_world`, `small_world`), a few steps at most. No test runs a tank day. Browser tests are `#[ignore]`d and are run once, in Task 13 only.
- No rule or number of the simulation changes. Nothing new is saved: the world file format stays 6.
- The view invents nothing: no lean without current, no glow without absorbed light, no mote where the water holds nothing, no health flag that paints a coral.
- Building a frame must not change the world, and viewers must not slow the simulation.
- The client has no build step; files under `crates/reef/client/` are embedded with `include_dir`.
- One art pixel is 1.5 mm: a coral (fine) cell is 2 × 2 px, an environment cell 4 × 4 px.
- Every display constant (easing times, flutter, beat rate, mote scale, tissue blend, front-face light) is a named constant in `crates/reef/client/js/palette.js` and listed under "Display" in `docs/params-changelog.md`.
- All integers on the wire are little-endian. Fine cells: x to the right, y from the surface down.
- The repository is public. Commit messages follow the repository's style (a plain sentence, no prefix).

## Deviations from the design, settled here

1. **The current's direction after loading is filled on demand, not by `from_bytes`.** The flow solve takes 1.4 s on the reference tank (measured 2026-12-06) and loading takes 9 ms; the hatchery, migration and tests load worlds constantly. `World::create` and every flow refresh fill it for free; the server calls `World::fill_current()` after it loads a tank.
2. **A coral cell is asked for at `GET /api/patch?layer=&x=&y=`**, not `/api/cell`, whose x and y are environment cells of the rock layer.
3. **Hello no longer carries `kinds`** (protocol 4): the kinds picture is the one source.
4. **The frame's `films` and `light` booleans become `pictures`**, the list of tags that follow the text, in wire order.
5. **The shapes picture has no "tip" flag on cells**; tips are their own list with a direction.
6. **"Places where a frag can stand" are counted once per tank day and shape change**, and kept (Task 6): the scan is too slow to run per question on the simulation's thread.

## Review Focus

1. **A rollback or a stopped fast forward** (the step goes back): every picture is sent again, kinds before films; the client drops eased state instead of animating from the abandoned timeline. Test in Task 3 (server) and Task 8 (client).
2. **A dead colony and a colony removed between two state pictures**: the state picture's length no longer fits the shapes the client holds. The client must ignore a state picture that does not fit and draw the last one that did; the server sends shapes before state in the same frame. Tests in Tasks 4 and 8.
3. **A tank with no corals** (the reference tank today): empty shapes and state pictures, `colonies: []`, the page shows exactly what it shows today and the stream goes live. Tests in Tasks 4, 8 and 9.
4. **Night**: every face light byte is 0. Corals are black, nothing glows, no division by zero in the blend, the converter or the fluorescence. Tests in Tasks 9 and 12.
5. **A question at a place outside the tank, in rock, or for a species that does not exist** (`/api/patch`, `/api/colony/{id}`, `/api/species/{name}`, `.../fit`): 404 or 400 as the existing routes answer, never a panic on the simulation's thread. Tests in Tasks 5 and 6.

---

## File structure

| File | Responsibility |
|---|---|
| `crates/reef-core/src/flow.rs`, `world.rs` | the current's direction beside the speed, unsaved |
| `crates/reef-core/src/coral/place.rs` (new) | light and current at a place at the lamp's brightest hour; standable places |
| `crates/reef-core/src/coral/sheet.rs` (new), `species/<name>/sheet.toml` (new) | the sheets' prose |
| `crates/reef/src/serve/pictures.rs` (new) | the picture table: tags, wire order, held and sent |
| `crates/reef/src/serve/corals.rs` (new) | bytes of the kinds, shapes, state and flow pictures; colony rows |
| `crates/reef/src/serve/frame.rs`, `wire.rs`, `http.rs`, `sim.rs` | frames, protocol 4, fan-out, filling the current after a load |
| `crates/reef/src/serve/inspect.rs` | colony, patch, species, fit |
| `crates/reef/client/sprites/`, `client/shop/` (new) | copies of the base-size art the client uses |
| `client/js/protocol.js`, `stream.js` | protocol 4, six pictures |
| `client/js/corals.js` (new) | parsing shapes, state and flow; the coral model with eased values (pure) |
| `client/js/sprites.js` (new) | decoding sprites, reflectance from RGB, strips and frames |
| `client/js/coralscene.js` (new) | drawing corals and the front layer into the picture (pure) |
| `client/js/motion.js` (new) | easing, lean, flutter, beat (pure functions) |
| `client/js/motes.js` (new) | motes (pure) |
| `client/js/fluorescence.js` (new) | absorbed and emitted light (pure) |
| `client/js/sheets.js` (new), `inspector.js`, `menu.js`, `index.html`, `style.css` | species sheets, coral inspector |
| `client-tests/*.test.mjs` | one test file per new module |

---

### Task 1: the current's direction

**Files:**
- Modify: `crates/reef-core/src/flow.rs`, `crates/reef-core/src/world.rs`
- Test: in both files' `tests` modules

**Interfaces:**
- Produces:
  - `flow::compute_current_open(grid: &Grid, filled: &[bool], pumps: &[Pump], return_flow: f64, wave_flow: f64) -> (Flow, Vec<[f32; 2]>)`: the speed as `compute_flow_open` gives it and, per environment cell, the vector `[vx, vy]` in m/s (x to the right, y down), `[0, 0]` outside open water. `compute_flow_open` calls it and drops the vectors.
  - `World.current: Vec<[f32; 2]>`, `#[serde(skip)]`, empty until filled. Filled by `World::create`, by the flow refresh in `step`, and by `World::fill_current(&mut self)` (does nothing when already filled; otherwise solves with the shapes as they are). `shape_changed` zeroes it where it zeroes the speed.
  - `World::current_at(&self, layer: Layer, ex: usize, ey: usize) -> [f32; 2]`: rock layer: the cell's vector; front layer: the vector of the fastest open water cell of row `ey` in the rock layer (the row's value above if the row has no water, as `row_speed_open`), `[0, 0]` if the front cell is not open. `[0, 0]` while `current` is empty.
  - `World::colony_current(&self, colony: usize) -> [f32; 2]`: the mean of `current_at` over the distinct open environment cells that hold or touch (4 neighbours) a cell of the colony; `[0, 0]` if none.

- [ ] **Step 1: failing tests.** In `flow.rs`: `the_vectors_have_the_speeds_length` (for every cell of `testutil::pocket_grid` with default pumps, `(vx² + vy²).sqrt()` equals `speed` to 1e-6 and is 0 outside water). In `world.rs`: `a_new_world_knows_its_currents_direction` (`current.len() == grid.w * grid.h` after `create`); `a_loaded_world_fills_the_direction_on_demand` (`from_bytes(to_bytes())` has an empty `current`; after `fill_current()` it equals the original's); `the_direction_is_not_saved` (`to_bytes()` is byte-equal before and after `fill_current`); `the_front_layer_moves_with_its_rows_fastest_water` (`current_at(Front, ..)` of an open front cell equals the rock layer's fastest vector of that row); `a_flow_refresh_refills_the_direction` (as the existing test of the refreshed flow, comparing `current` with `compute_current_open` of the shapes).
- [ ] **Step 2:** run `cargo test -p reef-core --release current direction vectors` and see them fail to compile.
- [ ] **Step 3:** implement. In `compute_current_open` the vector is the sum `through + rolling` that the speed is already taken from.
- [ ] **Step 4:** `cargo test -p reef-core --release` passes (all tests: nothing else may change, in particular `a_tank_without_corals_never_recomputes_its_flow`).
- [ ] **Step 5:** commit: `The current's direction is kept beside its speed, unsaved`.

### Task 2: one table for the stream's pictures

No change on the wire. The two pictures (films, light) are hard-coded in `frame.rs`, `wire.rs` and `http.rs`; four more come.

**Files:**
- Create: `crates/reef/src/serve/pictures.rs`
- Modify: `crates/reef/src/serve/frame.rs`, `wire.rs`, `http.rs`, `mod.rs`, `sim.rs` (where it reads `frame.films`, `frame.light`)

**Interfaces:**
- Produces, in `pictures.rs`:
  - `pub const TAG_FILMS: u8 = 1; TAG_LIGHT = 2; TAG_SHAPES = 3; TAG_CORAL_STATE = 4; TAG_FLOW = 5; TAG_KINDS = 6;`
  - `pub const WIRE_ORDER: [u8; 6] = [TAG_KINDS, TAG_FILMS, TAG_LIGHT, TAG_SHAPES, TAG_CORAL_STATE, TAG_FLOW];`
  - `pub struct Pictures { sent: [Option<Arc<Vec<u8>>>; 6], held: [Arc<Vec<u8>>; 6] }` indexed by `tag - 1`, with `sent(tag) -> Option<&Arc<Vec<u8>>>`, `held(tag) -> &Arc<Vec<u8>>`, `set(tag, bytes: Arc<Vec<u8>>)` (held and sent), `keep(tag, from: &Pictures)` (held from `from`, not sent), `any_sent() -> bool`, `sent_tags() -> Vec<u8>` in wire order.
  - `Frame.pictures: Pictures` replaces `films`, `light`, `films_held`, `light_held`; `light_checked` stays.
  - `wire::Encoded { text: String, pictures: Vec<(u8, Vec<u8>)> }` in wire order; `wire::binary(tag, step, bytes)` unchanged.
  - `http.rs`: `Held` and `Latest` keep one entry per tag; `Held::complete` adds every picture whose held allocation differs from what the fan-out last sent.
- In this task only tags 1 and 2 are ever set; the frame text still says `films` and `light`.

- [ ] **Step 1:** write `pictures.rs` with unit tests: `sent_tags_come_in_wire_order`, `keep_holds_without_sending`.
- [ ] **Step 2:** move `frame.rs`, `wire.rs`, `http.rs`, `sim.rs` onto it. The existing tests are the specification: adapt their field accesses, change no assertion's meaning.
- [ ] **Step 3:** `cargo test -p reef --release` passes; the client is untouched and `client_unit_tests_pass` passes.
- [ ] **Step 4:** commit: `The stream's pictures go through one table`.

### Task 3: protocol 4: the kinds picture, species in hello

**Files:**
- Create: `crates/reef/src/serve/corals.rs`
- Modify: `crates/reef/src/serve/frame.rs`, `wire.rs` (docs and `PROTOCOL = 4`), `sim.rs`, `crates/reef/client/js/protocol.js`, `stream.js`, `scene.js`, `main.js`, `crates/reef/client-tests/protocol.test.mjs`, `stream.test.mjs`, `scene.test.mjs`, `crates/reef/tests/serve.rs`

**Interfaces:**
- Consumes: `Pictures`, `World::fill_current`.
- Produces, server:
  - `corals::kinds(world: &World) -> Vec<u8>`: `w × h` bytes of the rock layer row-major (0 water, 1 rock, 2 sand), then `w × h` bytes of the front layer.
  - `Hello` loses `kinds`; gains `species: Vec<SpeciesRow>` and `flow_full_m_s: f64` (1.0: what a flow byte of 127 stands for). `SpeciesRow { name, latin, plan: BodyPlan, host_c_m2: f64, sym_c_m2_max: f64, forms: Vec<FormRow> }`, `FormRow { name, pigments: Vec<HostPigment> }` (all of a pigment's fields, serialised under their Rust names).
  - Frame text: `films` and `light` go; `pictures: [tags]` in wire order.
  - `Frame::of` builds the kinds on every frame that may carry pictures and sends them when the bytes differ from the held ones (a 39 kB compare), and always on the first frame and when the step went back.
  - `Sim` calls `world.fill_current()` wherever it takes up a world: at start, after a rollback, after a fast forward's restore.
- Produces, client (`protocol.js`):
  - `PROTOCOL = 4`; `KINDS = 6, SHAPES = 3, CORAL_STATE = 4, FLOW = 5`.
  - `Tank.kinds: Uint8Array | null` (the rock layer's half), `Tank.frontKinds`, `Tank.slotOfCell`, `Tank.slots` recomputed from each kinds picture; a films picture whose length does not fit the kinds now held is ignored. `ready` needs hello, frame, kinds, films and light. `sameTank` no longer compares kinds.
  - `Scene.setKinds(kinds)`: rebuilds `kinds`, `slotOfCell` and the grain's rock factor, and forgets `seenLight` so the next `update` redraws. `main.js` calls it when a kinds picture came, before `update`.

- [ ] **Step 1: failing tests.** Rust (`frame.rs`, `corals.rs`): `the_kinds_picture_holds_both_layers` (length `2 × w × h`; a rock cell of `small_world` reads 1, a front bed cell 2 in the second half); `kinds_come_with_the_first_frame_and_not_again` ; `kinds_are_resent_when_the_step_goes_back`; `kinds_follow_skeleton_that_became_rock` (set one rock-layer water cell of the world's grid to rock by hand between two frames: the second frame sends kinds); `hello_names_the_species` (two species, Pocillopora with forms `pink` and `green`, `sym_c_m2_max` 0.25). `tests/serve.rs`: the existing protocol test now expects 4. Node: `a_protocol_3_hello_is_refused` (ProtocolMismatch with `got` 3), `kinds_renumber_the_films_slots`, `films_that_do_not_fit_the_kinds_are_ignored`, `the_scene_redraws_after_new_kinds`.
- [ ] **Step 2:** run them, see them fail.
- [ ] **Step 3:** implement; rewrite the module docs of `wire.rs` for protocol 4 (what changed from 3, the picture tags, the order "kinds, films, light, shapes, coral state, flow", `pictures`).
- [ ] **Step 4:** both suites pass.
- [ ] **Step 5:** commit: `Protocol 4: the cell kinds are a picture, hello names the species`.

### Task 4: the coral pictures and the colony rows

**Files:**
- Modify: `crates/reef/src/serve/corals.rs`, `frame.rs`, `wire.rs` (docs)

**Interfaces:**
- Consumes: `World::face_light`, `World::colony_current`, `World::current_at`, `Pictures`.
- Produces:
  - `corals::shapes(world: &World) -> Vec<u8>`:
    `u32 n_cells`, then per cell 8 bytes `x: u16, y: u16, colony: u16, layer: u8 (0 rock, 1 front), flags: u8` (bit 0 patch: the colony lives and the cell's `host_c > 0`; bit 1 soft; bit 3 dead: the colony is dead), colonies in the order of `corals.colonies`, cells in each colony's order; `colony` is the index into the frame's `colonies`.
    Then `u16 n_stalks`, per stalk 9 bytes `colony: u16, x: u16, base_y: u16, height: u16, polyps: u8` (`soft::polyps`).
    Then `u16 n_tips`, per live tip 7 bytes `colony: u16, x: u16, y: u16` (rounded) `, dir: u8` (0 up, 1 up-left, 2 up-right: the angle nearer than 22.5° to straight up is 0; a tip pointing below the horizontal is sent as its side).
  - `corals::state(world: &World, full: &[f64; N_BANDS]) -> Vec<u8>`: per cell with the patch flag, in the shapes' order, 20 bytes: `ext` (× 255), `pulse` (× 255), `sym` (symbiont carbon per m² of tissue against the species' `sym_c_m2_max`, 255 = full, capped), `host` (host carbon per m² of tissue against the species' `host_c_m2`, 127 = that value, capped at 255), then the 16 bands of `face_light` scaled as the light picture (`to_byte(v / full[b])`).
  - `corals::flow(world: &World) -> Vec<u8>`: per environment cell of the rock layer two `i8`: `round(v / 1.0 m/s × 127)`, clamped.
  - `ColonyRow { id: u32, species: u16, form: u8, layer: u8, cells: u32, alive: bool, flow: [f32; 2] }` and `Frame.colonies: Vec<ColonyRow>`, in the frame text as `colonies`.
  - `Readings` gains `pom_c`, `drift_c` (mol C per m³ of open water: `Field::PomC`, and the drifting microbes as the corals' food counts them), `omega_arag`, `moon_lit` (0 to 1, `light::moon_lit`).
  - `Frame::of`: shapes, state and flow are built on every frame that may carry pictures and sent when their bytes differ from the held ones; always on the first frame and when the step went back. A frame built by `without_pictures` (fast forward, catch-up) carries none, so during a fast forward they come at the pictures' rhythm.

- [ ] **Step 1: failing tests** (`corals.rs`, on `testutil::coral_world`, which holds a frag of each species; read it first): `the_shapes_bytes_of_a_hand_made_colony` (a world with one xenia frag at a known site: `n_cells` = 12, each cell's bytes spelled out, one stalk with height 4, no tips); `a_stony_frag_has_one_tip_pointing_up`; `the_state_follows_the_patches` (length = 20 × the number of patch flags; set one cell's `ext` to 0.5 and `sym_c` to half the full density: bytes 128 and 128 ± 1); `a_dead_colony_has_dead_flags_and_no_state`; `a_tank_without_corals_has_empty_pictures` (shapes = `[0,0,0,0, 0,0, 0,0]`, state empty, `colonies` empty); `the_flow_picture_is_signed` (a cell with current to the left has a negative first byte); `the_face_light_is_scaled_as_the_light_picture` (at night all 16 bytes are 0). In `frame.rs`: `coral_state_comes_only_when_it_changed` (two frames of an unchanged world: the second sends neither shapes nor state; after `ext` moved: state only); `shapes_come_before_state` (a frame that sends both lists tag 3 before tag 4 in `sent_tags`); `every_picture_is_resent_when_the_step_goes_back`; `building_a_frame_does_not_change_the_world` still passes with corals in the world.
- [ ] **Step 2:** run, see them fail.
- [ ] **Step 3:** implement; add the pictures and `colonies` to the docs in `wire.rs`.
- [ ] **Step 4:** measure once, by hand, the time of `Frame::of` on a world at `max_patches` (20,000 patches; build it in an `#[ignore]`d test `frame_time_at_the_cap` that prints the mean of 20 frames). Write the figure into the commit message. If it is over 10 ms, compute the 16 light bytes only when the light picture is checked (every `LIGHT_EVERY` steps) or the shapes changed, and reuse the held ones otherwise; measure again.
- [ ] **Step 5:** both suites pass. Commit: `The stream carries the corals: shapes, state, flow and colony rows`.

### Task 5: the inspector's answers for a colony and a patch

**Files:**
- Modify: `crates/reef/src/serve/inspect.rs`, `http.rs`, `wire.rs` (docs), `crates/reef/tests/serve.rs`

**Interfaces:**
- Produces:
  - `Question::Colony { id: u32 }`, `Question::Patch { layer: Layer, x: usize, y: usize }` (fine cells).
  - `GET /api/colony/{id}` → `{"id","species","latin","form","layer","alive","cells","patches","born_step","age_days","parent","depth_m","tissue_c","reserve_c","skeleton_mol","sym_per_host" (the colony's symbiont over host carbon),"flow":[vx,vy],"mean_inputs":[N_IN],"mean_outputs":[N_OUT],"input_names":[...],"output_names":[...]}`; the means are over the living patches (`World::patch_view`); a dead colony has empty means. 404 when no colony has the id.
  - `GET /api/patch?layer=rock|front&x=X&y=Y` → `{"layer","x","y","colony","alive","light":[16] (µmol per band, the face light),"par","ext","pulse","sym_c_m2","host_c_m2","stress","touch","light_mean","inputs":[N_IN],"outputs":[N_OUT]}`; for a cell without tissue (inside a branch, a dead colony) `inputs` and `outputs` are empty and the tissue values 0. 404 when no coral cell is there or the place is outside the tank; 400 for a missing or malformed number or layer.
  - Both are public and behind `limit_questions`, like `/api/cell`.
  - The names of the network's inputs and outputs come from `coral::brain` (add `pub const INPUT_NAMES: [&str; N_IN]` and `OUTPUT_NAMES` there if it has none, beside the indices it already defines).

- [ ] **Step 1: failing tests** (`inspect.rs`, `coral_world`): `a_colony_reports_its_stores` (tissue_c equals `Colony::tissue_c`, `cells` its cell count, `species` its name); `a_patch_reports_what_its_network_senses` (inputs equal `patch_view`'s); `a_place_without_coral_is_not_found`; `a_place_outside_the_tank_is_not_found`; `an_unknown_colony_is_not_found`; `a_dead_colony_answers_without_means`; `inspecting_corals_does_not_change_the_tank`. `tests/serve.rs`: `/api/patch?layer=sideways&x=1&y=1` is 400.
- [ ] **Step 2 to 4:** fail, implement, both suites pass.
- [ ] **Step 5:** commit: `The inspector answers for a colony and a patch`.

### Task 6: species sheets and the fit at a place

**Files:**
- Create: `crates/reef-core/src/coral/place.rs`, `crates/reef-core/src/coral/sheet.rs`, `crates/reef-core/species/pocillopora_damicornis/sheet.toml`, `crates/reef-core/species/pulsing_xenia/sheet.toml`
- Modify: `crates/reef-core/src/coral/mod.rs`, `crates/reef/src/serve/inspect.rs`, `http.rs`, `sim.rs`, `wire.rs` (docs)

**Interfaces:**
- Produces, core:
  - `place::NoonLight`: the light of both layers on the fine grid at the brightest step of the tank's own lamp schedule (the lamp's caps applied, no moonlight), with the shapes as they are. `NoonLight::of(world: &World) -> NoonLight`; `par_at(&self, world: &World, species: usize, layer: Layer, x: usize, y: usize) -> Option<f64>`: the largest PAR (bands from 400 nm, µmol/m²/s) over the fine cells the frag would take (`Corals::frag_shape`), `None` if the frag has no shape there.
  - `place::Fit { can_place: Result<(), String>, par_noon: Option<f64>, flow_m_s: f64, light: Level, flow: Level }`, `enum Level { TooLittle, Ok, TooMuch }`; `place::fit(world, noon: &NoonLight, needs: &Needs, species, layer, x, y) -> Fit`. Light is `Ok` from `par_min` to `par_stress` inclusive (`None` for `par_min`: never `Ok`; `None` for `par_stress`: no upper end). Current is the speed at the place's environment cell (front layer: its row's), `Ok` at or above `flow_min`, never `TooMuch`.
  - `place::Places { standable: u32, lit: u32, swept: u32, both: u32 }`; `place::places(world, noon, needs, species) -> Places`: over every fine cell of both layers where `can_place` is `Ok`.
  - `sheet::Sheet { summary: String, origin: String, care: Vec<Statement> }`, `Statement { text: String, source: String }` (`source` is a citation with the date read, or `"recalled"`); `SpeciesDef.sheet: Sheet`, `#[serde(skip)]`, filled by `species::built_in()` from `include_str!` of `sheet.toml`; `refresh_species` brings it to a loaded tank's species as it brings the other program values.
- Produces, server:
  - `GET /api/species` → `[{"name","latin","plan","forms":[names]}]`.
  - `GET /api/species/{name}` → `{"name","latin","origin","plan","forms":[{"name","pigments"}],"sheet":{"summary","origin","care":[{"text","source"}]},"needs":{"par_min","par_stress","flow_min","temp_max_c","omega_min","feeds_on"},"checks":[{"need":"light"|"current"|"temperature"|"saturation"|"food","met":bool,"value":number,"places":n|null}],"places":{"standable","lit","swept","both"},"stress_light_conditions":"a fully extended patch in even light at 0.18 m/s"}`. Temperature: `temp_c <= temp_max_c`. Saturation: `omega_arag >= omega_min` (left out for a soft coral). Food: particles plus drifting cells above 0. Light: `places.lit > 0`; current: `places.swept > 0`. 404 for an unknown name.
  - `GET /api/species/{name}/fit?layer=&x=&y=` → `{"can_place":bool,"reason":string|null,"par_noon","par_min","par_stress","light":"too little"|"ok"|"too much","flow_m_s","flow_min","flow":"too little"|"ok"}`. 404 unknown species or outside the tank, 400 malformed.
  - The simulation thread keeps one `(NoonLight, Vec<Places>)` and makes it anew when asked and the tank day, the shapes picture's allocation or the kinds picture's allocation differ from when it was made; a fit question uses the kept `NoonLight`.

- [ ] **Step 1: failing tests.** Core (`place.rs`, tiny worlds): `a_place_in_rock_cannot_take_a_frag` (the reason is `frag_shape`'s); `a_dark_place_has_too_little_light` (lamp caps at 0: `TooLittle`); `a_place_brighter_than_the_stress_light_is_too_much` (a `Needs` with `par_stress: Some(1.0)`); `a_place_between_is_ok`; `noon_light_does_not_depend_on_the_hour` (the same world at night and at noon gives the same `NoonLight` PAR at a cell); `places_count_only_standable_cells` (`both <= lit`, `both <= swept`, `lit <= standable`); `making_the_noon_light_does_not_change_the_world`. Core (`sheet.rs`): `every_built_in_species_has_a_sheet` (non-empty summary, every statement has a source). Server (`inspect.rs`): `a_sheet_checks_each_need` (low alkalinity so that Ω < 1: the saturation check of Pocillopora is `met: false`; xenia has no saturation check); `the_fit_names_why_a_frag_cannot_stand`; `an_unknown_species_is_not_found`.
- [ ] **Step 2 to 3:** fail, implement. Write the two `sheet.toml` files: summary (two or three sentences: what it is, how it looks, how it behaves in this tank), origin (the species file's line, expanded), and four to six care statements. Open a source for each statement where the network allows and cite it with today's date; otherwise mark it `recalled`. State nothing the simulation contradicts (pulsing pays by day; Pocillopora's polyps extend at night is a real-world statement, mark it as such).
- [ ] **Step 4:** measure `places` on the reference tank once in an `#[ignore]`d test that prints the time; put the figure in the commit message.
- [ ] **Step 5:** both suites pass. Commit: `Species sheets, and the fit of a frag at a place`.

### Task 7: the art, checked and embedded; sprites as material

**Files:**
- Create: `tools/check_coral_art.py`, `docs/art/review/c1-technical-check.md`, `crates/reef/client/sprites/*.png`, `crates/reef/client/shop/*.png`, `crates/reef/client/js/sprites.js`, `crates/reef/client-tests/sprites.test.mjs`
- Modify: `crates/reef/src/serve/http.rs` (PNG content type if missing; a test), `crates/reef/client/js/colour.js`

**Interfaces:**
- Produces:
  - Copies, byte-equal, of the base-size coral and mote sprites (`pocillopora_*_base.png`, `pocillopora_*_swatch.png`, `xenia_cream_*_base.png`, `xenia_cream_symbiont_swatch.png`, `mote_*_base.png`) in `client/sprites/`, and of the portraits and origin pictures in `client/shop/`. A Rust unit test `the_embedded_sprites_are_the_delivered_ones` compares each with `assets/`.
  - `colour.js`: `reflectanceOf(r, g, b, out)`: a smooth 16-band reflectance (each band 0 to 1) from an sRGB byte triple such that `converter` under equal-energy white light gives back the triple to 2 of 255; white gives 1 in every band, black 0. (Smits 1999 is the master plan's suggestion: seven smooth basis spectra for white, cyan, magenta, yellow, red, green, blue. The accuracy test decides.)
  - `sprites.js`: `SPRITES` (the list of file names per species and form: tissue, tissue glow, tips, polyp strips by lean, skeleton tile, swatch; stalk, stalk base, stalk top, pulse strips by lean, bud; motes); `class Sprite { width, height, rgba }`; `frames(sprite, n)` cuts a strip into n equal frames; `materialOf(sprite) -> { width, height, refl: Float32Array (16 per pixel), alpha: Uint8Array }`; `async loadSprites(baseUrl, decode)` where `decode(url) -> Promise<Sprite>` is the browser's (an `Image` drawn to a canvas) and is given by tests.
- `tools/check_coral_art.py` checks each delivered file against the brief: size, frame count (polyp strips 4 frames of 3 × 3, pulse strips 6 of 12 × 12, bud 3 of 12 × 12), seamless repeat of the tiles (edge rows and columns against their opposite within a tone step), at most 16 colours, the xenia frames' attachment pixel at bottom centre, glow masks covering only pixels the base covers. It prints a table; its findings go to `docs/art/review/c1-technical-check.md` as a list for the artist. The view must work with the art as it is: a finding is recorded, not fixed.

- [ ] **Step 1: failing tests.** Node: `white_reflects_everything_and_black_nothing`; `a_sprite_colour_comes_back_under_white_light` (for 200 fixed pseudo-random triples and the eight corners: within 2 of 255 per channel); `reflectance_stays_within_0_and_1`; `a_strip_is_cut_into_equal_frames`; `material_keeps_transparency`. Rust: the byte-equality test; `GET /sprites/pocillopora_pink_tissue_base.png` is served as `image/png`.
- [ ] **Step 2 to 4:** fail, implement, run the checker and write the findings, both suites pass.
- [ ] **Step 5:** commit: `The coral art is checked against the brief and embedded; a sprite's colour becomes a reflectance`.

### Task 8: the client's coral model

**Files:**
- Create: `crates/reef/client/js/corals.js`, `crates/reef/client/js/motion.js`, `crates/reef/client-tests/corals.test.mjs`, `motion.test.mjs`
- Modify: `crates/reef/client/js/protocol.js`, `stream.js`, `palette.js`

**Interfaces:**
- Consumes: the byte layouts of Task 4, `hello.species`, `hello.flow_full_m_s`, `frame.colonies`.
- Produces:
  - `corals.js`: `parseShapes(bytes) -> { cells: {x, y, colony, layer, flags}[] as typed arrays (x: Uint16Array, ...), nPatches, patchOfCell: Int32Array, stalks, tips }` (throws on a length that does not fit its own counts); `parseState(bytes, shapes) -> { ext, pulse, sym, host: Uint8Array, light: Uint8Array (16 per patch) } | null` (null when the length is not `20 × nPatches`); `parseFlow(bytes, width, height) -> Int8Array | null`.
  - `class Corals`: `setShapes(shapes, nowMs)`, `setState(state, nowMs)`, `setFlow(flow)`, `setColonies(rows)`, `reset()`; `at(nowMs)` gives the eased `ext` and `pulse` per patch (Float32Array, 0 to 1) and the eased current per colony. A new shapes picture keeps the eased values of patches whose (layer, x, y) it still holds and starts the others at their first state. `reset()` (the step went back, another tank) drops everything.
  - `motion.js`: `ease(from, to, sinceMs, overMs)` (linear, clamped); `leanOf(vx)` → `{ strip: "upright" | "slight" | "strong", mirrored: bool }` by `LEAN_SLIGHT_M_S`, `LEAN_STRONG_M_S`; `flutter(phase, speedMs, nowMs)` → −1 to 1, 0 at speed 0, quicker in faster water; `phaseOf(x, y)` a fixed pseudo-random phase per cell; `beatFrame(pulse, phase, nowMs, nFrames)`: full pulsing is `XENIA_BEATS_PER_MIN` (36) beats a minute, in proportion to `pulse`, the frame standing still at 0 (the beat's phase is integrated, so a changing `pulse` never jumps a frame backwards); `polypFrame(ext, nFrames)`: frame 0 at 0, the last at 1; `rowShift(row, rows, lean)`: whole pixels, 0 at the foot, most at the top.
  - `Tank` keeps `shapes`, `coralState`, `flow` (parsed) and tells whether the frame's step went back (`Tank.wentBack`, true for the first frame after a smaller step than before). A state picture that does not fit the shapes held is ignored. `stream.js` counts the three new tags as pictures; "live" still needs only frame, kinds, films and light of this connection.
  - `palette.js` (display constants): `EASE_MS = 10000` (one step of tank time on live pace), `LEAN_SLIGHT_M_S = 0.05`, `LEAN_STRONG_M_S = 0.2`, `FLUTTER_SHARE = 0.25`, `FLUTTER_HZ_PER_M_S = 4`, `XENIA_BEATS_PER_MIN = 36`.

- [ ] **Step 1: failing tests.** `the_bytes_of_one_xenia_frag_parse` (the bytes of Task 4's hand-made colony, typed in); `shapes_that_do_not_fit_their_counts_throw`; `a_state_that_does_not_fit_the_shapes_is_ignored`; `an_empty_tank_parses_to_nothing`; `values_ease_from_the_last_state` (ext 0 → 255 at t: 0.5 at t + 5000 ms, 1 from t + 10000 ms); `a_new_shape_keeps_the_patches_it_still_holds`; `a_step_back_drops_the_eased_state`; `no_current_no_lean` (`leanOf(0)` is upright; `flutter` at speed 0 is 0 at every time); `a_current_to_the_left_mirrors`; `still_xenia_does_not_beat` (`beatFrame(0, ..)` is the same frame at every time); `full_pulsing_beats_36_times_a_minute`; `the_polyp_frame_follows_the_extension`.
- [ ] **Step 2 to 4:** fail, implement, `cargo test -p reef --release client_unit_tests_pass` passes.
- [ ] **Step 5:** commit: `The page holds the corals: parsed pictures, eased values, motion rules`.

### Task 9: drawing skeleton, tissue and the front layer

**Files:**
- Create: `crates/reef/client/js/coralscene.js`, `crates/reef/client-tests/coralscene.test.mjs`
- Modify: `crates/reef/client/js/view.js`, `main.js`, `scene.js` (header comment: a cell is 4 × 4 px), `palette.js`, `docs/params-changelog.md` (new section "Display: corals in the view")

**Interfaces:**
- Consumes: `Scene` (its `pixels`, `converter`, `rowLight`, `scatter`), `Corals`, `materialOf`, `reflectanceOf`.
- Produces:
  - `class CoralScene { constructor(scene, hello, materials, options) }` with `pixels: Uint8ClampedArray` the size of the scene's; `draw(tank, corals, nowMs)` composes one picture: the scene's pixels; the rock layer's corals; the front layer's solid cells; the front layer's corals. Within a layer: skeleton and tissue, then tips, then polyps and crowns (Task 10 adds those two; this task leaves hooks `drawTips`, `drawPolyps`, `drawStalks` that do nothing yet for polyps and stalks).
  - A coral cell is 2 × 2 art px at `(2x, 2y)`. Tissue: the form's tissue tile sampled at `(px mod 16, py mod 16)` in tank coordinates, so that neighbouring cells continue the tile.
  - **The tissue blend** (display): per pixel, with `s = sym / 255`: reflectance = `lerp(skeleton, host, HOST_OVER_SKELETON + (1 − HOST_OVER_SKELETON) × s)`, then multiplied band by band by `lerp(1, swatch, SYMBIONT_COVER × s)`; `host` is the tissue tile's reflectance, `skeleton` the skeleton tile's at the same pixel (plain white for xenia), `swatch` the symbiont swatch's reflectance. `HOST_OVER_SKELETON = 0.35`, `SYMBIONT_COVER = 0.6`. A dead cell is the skeleton tile alone. A cell of a living stony colony without the patch flag (inside a branch) is drawn as tissue with the mean `sym` and light of its colony's patches.
  - The lit colour is `converter.shown(light16, reflectance, lin, 0)` with the patch's 16 face light bytes; a patch with no light is black.
  - **The front layer's solid cells** (display): sand or rock reflectance with the scene's grain, under `scatter × rowLight[y]` (the rule the scene already uses for the bed's front face); no films.
  - Tips: the tip sprite (8 × 8) drawn centred on a live tip, the 45° sprite's left or right half for `dir` 1 or 2, lit by the nearest patch's light, blended as tissue.
  - `View` draws `coralScene.pixels` instead of the scene's when a coral scene is set, and repaints on every animation frame while the tank holds a living colony (`corals.moving`), otherwise only when something changed, as today.
  - `main.js`: loads the sprites once (`loadSprites`), builds the coral scene per tank, feeds `Corals` from the tank after each picture and frame, calls `corals.reset()` when `tank.wentBack`.

- [ ] **Step 1: failing tests** (materials made by hand: one-colour tiles): `a_tank_without_corals_is_the_scenes_picture` (pixels byte-equal to the scene's); `a_coral_cell_covers_its_four_pixels_and_no_others`; `a_coral_in_the_dark_is_black`; `a_bleached_patch_is_whiter_than_a_full_one` (sym 0 against sym 255 under white light: every channel at least as bright, the sum brighter); `a_dead_cell_shows_the_skeleton_tile`; `the_tile_continues_across_cells` (two neighbouring cells of a two-colour 16 × 16 tile show the tile's own pixels at their tank coordinates); `front_corals_cover_rock_layer_corals`; `the_front_bed_covers_a_rock_layer_coral_behind_it`; `blue_light_makes_a_coral_bluer_than_white_light`; `drawing_allocates_no_new_picture` (the `pixels` array is the same object after `draw`).
- [ ] **Step 2 to 4:** fail, implement, client tests pass.
- [ ] **Step 5:** commit: `The view draws coral skeleton and tissue, lit by each face's light`.

### Task 10: polyps, xenia and motion

**Files:**
- Modify: `crates/reef/client/js/coralscene.js`, `crates/reef/client-tests/coralscene.test.mjs`, `docs/params-changelog.md`

**Interfaces:**
- Consumes: `motion.js`, `Corals.at(nowMs)`, the polyp strips (4 frames of 3 × 3 per lean), the pulse strips (6 frames of 12 × 12 per lean), the bud strip (3 frames), stalk tile (6 × 12), stalk base and top (6 × 4).
- Produces:
  - Pocillopora: per patch one polyp, centred on the cell (it reaches one pixel over the neighbours); the frame by `polypFrame(ext eased)`; the strip by `leanOf` of the colony's current, the flutter moving it between the lean's strip and the next weaker one (`FLUTTER_SHARE` of the time, by the cell's phase); mirrored for a current to the left.
  - Xenia: per stalk the stalk tile repeated over its `height` rows (2 px each), the base piece on the lowest 4 px and the top piece on the highest 4 px; each pixel row shifted sideways by `rowShift` of the lean plus flutter; a crown of `polyps` polyps anchored (bottom centre) along the stalk's top, spread evenly over the stalk's width plus 3 px either side, drawn back to front by a fixed order per stalk; each from the pulse strip of the lean at `beatFrame(pulse eased, its phase)`, or from the bud strip at `polypFrame(ext)` when `ext` (the mean of the stalk's top row of patches) is below `BUD_BELOW = 0.3`. Stalk and crown are lit and blended by the patch they belong to (crown: the stalk's top patches' mean); bleached xenia shows white through.
  - Skeleton never moves: tissue, tips and dead cells are drawn where their cells are.
  - With `prefers-reduced-motion` nothing changes in what is drawn: the motion is the simulation's.

- [ ] **Step 1: failing tests:** `a_withdrawn_polyp_shows_the_first_frame_and_an_extended_one_the_last` (strip frames of distinct flat colours); `no_current_draws_the_upright_strip_at_every_time`; `a_current_to_the_left_draws_the_mirrored_strong_strip`; `a_stalk_in_still_water_is_straight` (every row at shift 0 at every time); `a_stalk_in_a_current_leans_more_at_the_top`; `still_xenia_shows_one_pulse_frame`; `a_stalk_with_polyps_drawn_in_shows_buds`; `the_crown_has_as_many_polyps_as_the_stalk_has`; `skeleton_pixels_are_the_same_at_every_time`.
- [ ] **Step 2 to 4:** fail, implement, client tests pass.
- [ ] **Step 5:** commit: `Polyps come out and go in, xenia pulses, and soft parts lean with the current`.

### Task 11: motes

**Files:**
- Create: `crates/reef/client/js/motes.js`, `crates/reef/client-tests/motes.test.mjs`
- Modify: `crates/reef/client/js/coralscene.js`, `palette.js`, `docs/params-changelog.md`

**Interfaces:**
- Consumes: `frame.readings.pom_c`, `drift_c`; the parsed flow picture; the eight mote sprites (four "snow", four "cell").
- Produces:
  - `moteCount(conc, volumeScale, perMol)`: `floor(conc × MOTES_PER_MOL_C_M3)`, no floor above zero: clear water has none. `MOTES_PER_MOL_C_M3 = 4000` for both kinds (0.01 mol C/m³ of particles: 40 flakes in view of the whole tank), capped at `MOTES_MOST = 400` each. Snow from `pom_c`, cells from `drift_c`.
  - `class Motes { step(dtMs, flow, kinds, width, height) }`: each mote has a place in art pixels and a sprite; it moves with the flow picture's vector of its cell times `MOTE_PX_PER_M = 1 / 0.0015` and the real time passed (the tank's seconds are real seconds on live pace), with no motion of its own; a mote that leaves the water or the tank is put at a random open water cell (a fixed-seed generator); when the count falls, the newest motes go; when it rises, new ones appear at random open water cells.
  - Drawn after the rock layer's corals and before the front layer, lit by the light picture's bytes of their cell, their sprite colour as a reflectance.

- [ ] **Step 1: failing tests:** `clear_water_has_no_motes`; `more_particles_more_motes_up_to_the_cap`; `a_mote_in_still_water_does_not_move`; `a_mote_drifts_with_the_current` (flow byte 127 to the right for 1 s: about 667 px, wrapped to a new place when it leaves; with byte 13: 68 ± 2 px to the right, 0 down); `a_mote_never_rests_in_rock`; `motes_in_the_dark_are_black`.
- [ ] **Step 2 to 4:** fail, implement, client tests pass.
- [ ] **Step 5:** commit: `Motes drift where the water holds particles and cells`.

### Task 12: fluorescence

**Files:**
- Create: `crates/reef/client/js/fluorescence.js`, `crates/reef/client-tests/fluorescence.test.mjs`
- Modify: `crates/reef/client/js/coralscene.js`, `colour.js` (if the converter needs an entry that takes an emitted spectrum besides the reflected one)

**Interfaces:**
- Consumes: `hello.species[].forms[].pigments` (`absorb_nm`, `absorb_width_nm`, `emit_nm`, `emit_width_nm`, `quantum_yield`, `peak_m2_per_mol_c`), `hello.species[].host_c_m2`, the state's `host` byte, `hello.band_centres_nm`, the glow masks.
- Produces:
  - `pigmentBands(pigment, bandNm) -> { absorb: Float64Array, emit: Float64Array }`: as `coral::pigment_bands` in `crates/reef-core/src/coral/mod.rs` (a bell over the bands by `light::gaussian_bands`: port that function exactly, its band edges included; the largest absorption band equals `peak_m2_per_mol_c`; the emission shares sum to 1, all 0 at yield 0).
  - `emitted(light16, pigments, hostCm2, out)`: per pigment, absorbed photons per band = `light × (1 − exp(−absorb × hostCm2))` taken as `coral::screen` takes them (all pigments' depths added, the absorbed light shared among the pigments by their share of the depth in that band); emitted photons = absorbed total × `quantum_yield`, spread by `emit`; `out` is the sum in light-byte units per band.
  - In the coral scene: the emitted spectrum of a patch is added to the reflected one before the converter, on pixels the pigment's glow mask covers; a pigment whose form has no glow mask (the pink form's red protein) glows over the whole tissue tile. The absorption is not taken out of the reflected light.
  - A Rust unit test in `crates/reef/src/serve/corals.rs` pins the port: `the_pages_pigment_bands_are_the_simulations` writes `pigment_bands` of Pocillopora's green pigment as numbers into the test's expectation, and the node test `pigment_bands_match_the_simulation` asserts the same numbers (to 1e-6), so a change on either side fails one of them.

- [ ] **Step 1: failing tests:** `never_more_emitted_than_absorbed` (sum of `out` ≤ the sum of absorbed photons, for random lights); `no_blue_light_no_green_glow` (light only in bands above 520 nm: the green form's emission is 0); `no_light_no_glow`; `a_pigment_without_yield_does_not_glow`; `greener_under_blue_than_under_white_at_equal_par` (the drawn green channel of a green-form patch is higher under the blue channel's spectrum than under the white channel's at the same PAR); `the_pink_form_glows_over_its_whole_tile`; `the_green_glow_stays_inside_its_mask`; `pigment_bands_match_the_simulation`.
- [ ] **Step 2 to 4:** fail, implement, both suites pass.
- [ ] **Step 5:** commit: `The corals glow by the light their pigments absorb`.

### Task 13: the coral inspector, the species sheets, the browser test, the art review

**Files:**
- Create: `crates/reef/client/js/sheets.js`, `crates/reef/client-tests/sheets.test.mjs`, `crates/reef/client-tests/corals-browser.mjs`, `docs/art/review/c1-in-the-tank.md`
- Modify: `crates/reef/client/js/inspector.js`, `menu.js`, `main.js`, `lens.js` (only where a click is routed), `index.html`, `style.css`, `crates/reef/tests/client.rs`, `docs/handoff-2026-12-06.md`, `docs/handoff-server.md`, `README.md` (if it lists what the page shows)

**Interfaces:**
- Consumes: `/api/patch`, `/api/colony/{id}`, `/api/species`, `/api/species/{name}`, `/api/species/{name}/fit`, `Corals`' shapes.
- Produces:
  - `corals.js`: `cellAt(shapes, artX, artY) -> { layer, x, y, colony } | null`: the coral cell under an art pixel, the front layer's first.
  - A click on the tank (not in lens mode) on a coral cell opens the inspector on its patch: light (PAR and a 16-band bar), extension, pulsing, symbionts, stress, what the network senses and answers (names and values), and a line to its colony; the colony sheet shows species, form, age in tank days, parent, cells, stores (tissue, reserve, skeleton), symbionts per host, the current. Both refresh once a second while open, like the strain sheet; a colony or patch that is gone says so and stops asking.
  - `sheets.js`: `sheetRows(answer) -> [{label, value, met: true | false | null, note}]` (pure): light "at least N µmol; stress above M (a fully extended patch in even light at 0.18 m/s)", "met at K of S places"; current; temperature; saturation (stony only); food. `fitText(fit)`: one sentence, e.g. "A frag can stand here. Light at noon 240: ok. Current 0.21 m/s: ok." or the server's reason. `class Sheets`: the menu's new entry "Species" opens a panel with the list; a species opens its sheet (portrait and origin picture from `shop/`, the summary, the care statements with their sources, the rows); while a sheet is open, a click on the tank asks the fit at that fine cell in the rock layer, or the front layer if the click is on the front bed, and shows `fitText`.
  - The look follows `docs/art/ui/` (panels, type, the met and not-met marks); nothing is drawn that needs a key.
  - `tests/client.rs`: `corals_in_a_browser`, `#[ignore]`d: a `coral_world`-sized tank if the server takes one, otherwise the reference tank, with one frag of each species (placed with `World::add_frag` at sites found as `tools/place-frags` finds them), at noon: the page goes live; the canvas pixels at each colony's cells differ from the same page's pixels of the tank without corals; two screenshots a second apart differ inside xenia's crown only if its `pulse` is above 0; a click on a coral opens the inspector with the species' name; the Species panel lists two species. Screenshots at noon and at night under moonlight go to `target/client-screenshots/`.

- [ ] **Step 1: failing node tests:** `a_click_finds_the_front_coral_first`; `a_click_on_water_finds_nothing`; `the_sheet_says_met_and_not_met`; `a_soft_coral_has_no_saturation_row`; `the_fit_gives_the_servers_reason`; `the_light_row_states_its_conditions`.
- [ ] **Step 2 to 3:** fail, implement; client tests pass.
- [ ] **Step 4:** both normal suites pass; time them together and record the time (limit 8 minutes).
- [ ] **Step 5:** run the ignored browser tests once: `cargo test -p reef --release --test client -- --ignored`. Fix what they find.
- [ ] **Step 6: the art review in the tank** (the brief's Task 4). Look at the noon and moonlight screenshots (and one with `?adapt=` if useful) and write `docs/art/review/c1-in-the-tank.md`: per piece (tissue tiles, tips, skeleton, polyp strips, stalk, crown, buds, motes, glow masks) what reads well and what does not under the default lamp and under moonlight, as a list for the artist, with the screenshots' crops copied beside it. The view is not changed to hide a finding.
- [ ] **Step 7:** update `docs/handoff-2026-12-06.md` (C1 built; what C2 can rely on: the fit route, the shop pictures embedded, `AddCoral`; what was left) and `docs/handoff-server.md` (protocol 4). List every display constant in `docs/params-changelog.md`.
- [ ] **Step 8:** commit: `Coral inspector and species sheets; corals checked in a browser; the art reviewed in the tank`.

---

## Not in this plan

- C2 (the keeper's app) has no design; its design round needs the owner (four open points in the handoff).
- C3 (gates and report) needs runs of many tank days; `CLAUDE.md` and the handoff say to ask where to run them.
- The two long runs of another session (xenia's 150-day check, xenia's hatch).
