# Stage 3, patch 2a: films on the front glass, and the keeper's wipe — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The inside of the front pane becomes a microbe place: a film per glass tile, lit by the lamp, fed by the open water, growing by the rules of rock-face films, drawn as a haze over the view, and wiped clean by a new key holder command.

**Architecture:** Glass tiles of 4 × 4 environment cells form a third block of slots after the rock layer's and the front layer's (`World::glass_base()`), so every vector indexed by slot, the step's metabolism, mutation and conservation work on them unchanged. What differs is their geometry: a tile's open share (of its cells that are front-layer water) scales its area, water, exchange and light; it has no pairs, landing, lifting, mixing or creep. A new picture (`TAG_GLASS`, protocol 9) sends each tile's transmission; the page draws it over everything.

**Tech Stack:** Rust (reef-core, reef), the page's plain JS modules (`crates/reef/client/js`), node tests.

**Spec:** `docs/superpowers/specs/2026-12-07-stage3-animal-framework-design.md` section 4, "Front glass films (owner)", and section 11 item 2. Patch 2 is split in three plans (this one; 2b the trochus forager; 2c spawning, larvae and the forager hatchery), each working on its own.

## Global Constraints

- Release builds and tests only. Both normal suites (`cargo test -p reef-core --release`, `cargo test -p reef --release`) together under 8 minutes; normal tests are unit tests on tiny worlds, a few steps at most; no tank-day runs (`CLAUDE.md`).
- Every mole booked: `World::drift_since` stays below 1e-12 in unit tests across every new path (exchange, growth on glass, the wipe, the upgrade).
- Save format stays **14** (stage 3's format, unpublished, defined by its tasks together; `save/mod.rs` doc comment gets a line for the glass). Format 13 and older upgrade to it through `save/v13.rs`.
- Wire protocol **8 → 9** (`crates/reef/src/serve/wire.rs` `PROTOCOL`, `crates/reef/client/js/protocol.js` `PROTOCOL`).
- Author's calls of this plan, each recorded in `docs/params-changelog.md` under one dated entry before any outcome is seen: tile edge `GLASS_TILE = 4` environment cells (24 mm; one slot per 6 mm cell would add about 18,000 slots to the default tank's 11,700, about 2.5× the step); a tile's water and crowding volume per area as a rock face's (a smooth face: `face_relief` not applied); its light the front layer's light at its cells times the share an open vertical face receives (`faces::vertical_share`); no plume excess on glass; glass starts bare; the wipe takes all of the pane's film into the open water as particles.
- Wording style of the repository: comments and docs as full sentences saying what is, no "TODO".
- Commits end with the session's attribution lines.

## Review Focus

- A tile wholly behind front sand or front rock (open share 0): zero water, no contact, no settling, no light; never a division by zero, never NaN in light or transmission. Test in Task 1 and Task 4.
- Front rock grows (`skeleton_to_rock` in the front layer) or a coral fills front cells: the glass block shifts by the new slot count and keeps every tile's films and pore water. Test in Task 1.
- A lamp fully off: glass light is zero, the films still exchange and breathe. Test in Task 2.
- The wipe on a tank with no glass film, and twice in a row: the second wipe moves nothing and books nothing; drift stays below 1e-12. Test in Task 3.
- An old page (protocol 8) or a picture of the wrong length: the page refuses the glass picture as it refuses a films picture of the wrong length, never draws garbage. Test in Task 4.

---

### Task 1: Glass tiles as a third block of slots

**Files:**
- Create: `crates/reef-core/src/glass.rs` (tile geometry), register in `crates/reef-core/src/lib.rs`
- Modify: `crates/reef-core/src/world.rs` (`slot_base`, `n_slots`, `place_of` callers, `create_with` pore seeding at ~416-437, `check_shape` ~841-904, `skeleton_to_rock` map ~2330-2341)
- Modify: `crates/reef-core/src/fields.rs` (`Volumes::with_front`)
- Modify: `crates/reef-core/src/save/v13.rs` (`World::upgrade`), `crates/reef-core/src/save/mod.rs` (format 14 doc line)
- Test: unit tests in `glass.rs`, `world.rs`, `fields.rs`, `save/v13.rs`

**Interfaces:**
- Produces (in `glass.rs`):
  - `pub const GLASS_TILE: usize = 4;`
  - `pub fn tiles_wide(w: usize) -> usize` (`w.div_ceil(GLASS_TILE)`), `pub fn tiles_high(h: usize) -> usize`, `pub fn n_tiles(w: usize, h: usize) -> usize`
  - `pub fn tile_of(x: usize, y: usize, w: usize) -> usize` (environment cell → tile, row-major by tile rows)
  - `pub fn tile_cells(tile: usize, w: usize, h: usize) -> impl Iterator<Item = (usize, usize)>` (its environment cells inside the tank; edge tiles are smaller)
  - `pub fn open_share(front: &Grid, filled_front: Option<&[bool]>, tile: usize) -> f64` — share of the tile's cells (counted against a full 16) that are front-layer water and not filled by coral, in [0, 1]
  - `pub fn tile_area_m2(cfg: &WorldConfig) -> f64` — `(GLASS_TILE · CELL_M)²`
- Produces (in `world.rs`):
  - `pub fn glass_base(&self) -> usize` = `grid.n_slots() + front.n_slots()`
  - `pub fn n_slots(&self)` now `glass_base() + glass::n_tiles(w, h)`
  - `pub enum SlotPlace { Rock(usize), Front(usize), Glass(usize) }` and `pub fn slot_place(&self, slot: usize) -> SlotPlace`; `place_of` stays for slots below `glass_base()` and says so (debug-asserts it). Every existing `place_of` caller is checked and routes glass explicitly.
- Produces (in `fields.rs`): `Volumes::with_front` appends per tile `crowd_m3 = open_share · tile_area_m2 · porosity_rock / rock_sigma` and `pore_water_m3 = rock_surface_share · crowd_m3` (the face rule per area, without `face_relief`), open share from the front grid without corals.

- [ ] **Step 1: Write the failing tests**

```rust
// glass.rs
#[test]
fn tiles_cover_the_pane() {
    assert_eq!((tiles_wide(216), tiles_high(90), n_tiles(216, 90)), (54, 23, 1242));
    assert_eq!(tile_of(0, 0, 216), 0);
    assert_eq!(tile_of(5, 9, 216), 2 * 54 + 1);
    assert_eq!(tile_cells(n_tiles(216, 90) - 1, 216, 90).count(), 4 * 2); // the last row is 2 cells high
}

#[test]
fn a_tile_behind_sand_is_closed() {
    // a front grid 8 x 8 with sand in the bottom 4 rows
    let front = crate::testutil::front_with_sand_rows(8, 8, 4);
    assert_eq!(open_share(&front, None, tile_of(0, 0, 8)), 1.0);
    assert_eq!(open_share(&front, None, tile_of(0, 6, 8)), 0.0);
}

// world.rs
#[test]
fn glass_slots_follow_the_front_layers() {
    let w = testutil::small_world(7);
    let tiles = glass::n_tiles(w.grid.w, w.grid.h);
    assert_eq!(w.n_slots(), w.grid.n_slots() + w.front.n_slots() + tiles);
    assert_eq!(w.slot_place(w.glass_base()), SlotPlace::Glass(0));
    assert_eq!(w.pore.f[0].len(), w.n_slots());
    assert!(w.reg.strains.iter().all(|s| s.pore_c.len() == w.n_slots()));
    // glass starts bare, its water as the open water's
    assert!(w.reg.strains.iter().all(|s| s.pore_c[w.glass_base()..].iter().all(|&c| c == 0.0)));
}

#[test]
fn front_rock_keeps_the_glass_films() {
    // as front_rock_shifts_only_front_slots, with a film put on one open glass tile first
    // ... after the rock grows: the same tile's film and pore water are found at the new glass_base() + tile
}

// fields.rs
#[test]
fn a_tiles_water_follows_its_open_share() {
    // small_world: an open tile has crowd = tile_area · porosity_rock / rock_sigma; a closed one 0
}

// save/v13.rs
#[test]
fn a_format_13_tank_gains_bare_glass() {
    // upgrade a format-13 world (as the existing v13 tests build one): n_slots grows by the tiles,
    // glass pore_c 0, glass pore water at the pool's concentrations taken from the pool's amounts,
    // drift_since(inventory before) < 1e-12, check_shape passes
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p reef-core --release glass` → FAIL (module `glass` not found).

- [ ] **Step 3: Implement**

`glass.rs` as in Interfaces. `World::create_with`: `n_slots` from the three blocks; glass pore water starts as the same seawater as every pore (the loop already does this through `vol.pore_water_m3`); the leach rule's `sand` test becomes `grid.n_slots() <= slot < glass_base` for sand and glass gets no phosphate or silicate start. `seed_registry` and `place_live_rock` take the larger count unchanged (live rock fills the slice only). `check_shape` derives `n` from `self.n_slots()`. `skeleton_to_rock`: the map chains the glass block after the new front block (old `old_rock + old_front + t` → new `glass_base + t`). `v13::World::upgrade`: append `n_tiles` zeros to every `pore.f[*]` and `pore_c`, recompute `active`, then move each glass tile's pore water amounts out of the pool at the pool's concentration. Add `testutil::front_with_sand_rows(w, h, rows) -> Grid` if no such helper exists.

- [ ] **Step 4: Run the tests, then both suites**

Run: `cargo test -p reef-core --release` and `cargo test -p reef --release` → PASS. The two pinned small-world fingerprints (`world.rs` ~3027, ~3082) are re-pinned: same length as the bytes now are, new hash; say so in the commit message.

- [ ] **Step 5: Commit**

```bash
git add crates/reef-core
git commit -m "The front pane's inside is a third block of slots, one per glass tile of 4 x 4 cells, bare when a tank is made or carried over."
```

### Task 2: Glass films live: light, exchange and settling

**Files:**
- Modify: `crates/reef-core/src/faces.rs` (new `vertical_share`)
- Modify: `crates/reef-core/src/world.rs` (`build_cache` ~998-1084, `slot_light` ~2514, `film_excess` ~2174)
- Modify: `crates/reef-core/src/transport.rs` (new `glass_contacts`)
- Test: unit tests in `faces.rs`, `transport.rs`, `world.rs`

**Interfaces:**
- Consumes: Task 1's `glass::*`, `World::glass_base`, `SlotPlace`.
- Produces:
  - `pub fn vertical_share(scatter: f64) -> f64` in `faces.rs`: the light an open, unshaded vertical face receives as a share of a level open surface, from the same `directions(asin(1/WATER_INDEX), BEAM_EXPONENT)` and the even upper half-sky as `FaceShares::compute`, for a face whose normal points horizontally into the water. The header's sentence "the walls take no light" gets the exception: a film on the inside of the pane absorbs rays before they reach the glass-air surface, so it receives light as any vertical face does.
  - `pub fn glass_contacts(cfg: &WorldConfig, front: &Grid, filled_front: &[bool], front_flow: &Flow, base: usize, p: &Params) -> Vec<(u32, f64)>` in `transport.rs`: per tile with open share > 0, `d_solute / boundary_layer_m(mean speed over its open cells, p) · open_share · tile_area_m2 · DT_S`, through the same cap as faces (the closure `capped` in `surface_contacts_open` is lifted to a private function both use).
  - In `build_cache`: glass contacts appended to `contacts`; glass tiles appended to `surface` with area `open_share · tile_area_m2 / vol.face_m2` (in the slice's cell faces), so `stand_in` is false there; `contact_excess` gets zeros for glass slots (`film_excess` returns `[0.0; N_PLUME]` for `SlotPlace::Glass`). No glass entries in `pairs`, `diffusion`, `landing`, `lifting`, `mix`, `creep_inside`.
  - In `slot_light`: `SlotPlace::Glass(t)` → mean over the tile's open cells of `light_front.coarsen(..)` at the cell, times `vertical_share(params.light.scatter)` (the field `FaceShares::compute` is given today); zero for a closed tile.

- [ ] **Step 1: Write the failing tests**

```rust
// faces.rs
#[test]
fn an_open_vertical_face_gets_about_a_quarter() {
    let s = vertical_share(0.3);
    assert!((0.2..0.35).contains(&s), "{s}");
    assert!(vertical_share(1.0) > 0.0 && vertical_share(0.0) > 0.0);
}

// world.rs
#[test]
fn glass_films_are_lit_by_day_and_dark_at_night() {
    // small_world at noon: an open tile's light is vertical_share · its cells' front light (rel 1e-5);
    // a closed tile's is 0; with the lamp fully off every glass light is 0
}

#[test]
fn glass_films_meet_the_water_and_animals_graze_them() {
    // build_cache: every open tile has one contact with conductance > 0, closed tiles none;
    // surface holds every open tile; stand_in is false on open tiles
}

#[test]
fn a_film_on_the_glass_grows_and_the_books_close() {
    // small_world by day: put 1e-7 mol C of the first photosynthetic strain on an open tile,
    // step 12 times: its carbon there changes, the world stays finite, drift_since < 1e-12
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p reef-core --release glass` → FAIL.

- [ ] **Step 3: Implement as in Interfaces.**

- [ ] **Step 4: Run both suites**

Run: `cargo test -p reef-core --release` and `cargo test -p reef --release` → PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "Films on the front glass are lit as an open vertical face, meet the open water through their boundary layer and are settled on as any surface."
```

### Task 3: The key holder wipes the glass

**Files:**
- Modify: `crates/reef-core/src/equipment.rs` (`Command::WipeGlass`, `validate`)
- Modify: `crates/reef-core/src/world.rs` (`apply`)
- Modify: `crates/reef/src/serve/wire.rs` (command docs ~480-511)
- Modify: `crates/reef/client/js/care.js` (a "Wipe the glass" button beside the water change), `crates/reef/client/js/controls.js` if `commandFor` needs the form
- Test: `world.rs` unit tests; the client's node tests for the button's command

**Interfaces:**
- Produces: `Command::WipeGlass` (unit variant; JSON `"WipeGlass"`), always valid; `World::apply` moves every strain's carbon on every glass slot into the open water's particles (`PomC`, `PomN` at `BIOMASS_N_PER_C`, `PomP` at `BIOMASS_P_PER_C`, as `dynamics::bury` books it), sets it to 0, leaves the glass's pore water, invalidates nothing else, and logs `Event::Command` as every command does.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn wiping_the_glass_puts_its_film_in_the_water() {
    let mut w = testutil::small_world(7);
    let g = w.glass_base();
    w.reg.strains[0].pore_c[g] = 2e-7;
    w.reg.strains[1].pore_c[g + 1] = 1e-7;
    let (start, pom) = (w.inventory(), w.pool[Field::PomC as usize]);
    w.apply(Command::WipeGlass).unwrap();
    assert!(w.reg.strains.iter().all(|s| s.pore_c[g..].iter().all(|&c| c == 0.0)));
    assert!((w.pool[Field::PomC as usize] - pom - 3e-7).abs() < 1e-18);
    assert!(w.drift_since(start) < 1e-12);
    assert!(matches!(w.drain_events().last(), Some(Event::Command { .. })));
    let pom = w.pool[Field::PomC as usize];
    w.apply(Command::WipeGlass).unwrap();
    assert_eq!(w.pool[Field::PomC as usize], pom);
}
```

Client: `care.test.js` (or the test file `FORM_OF_COMMAND` is tested in) asserts the button posts `"WipeGlass"`.

- [ ] **Step 2: Run to see it fail** — `cargo test -p reef-core --release wiping` → FAIL (no variant).

- [ ] **Step 3: Implement as in Interfaces.**

- [ ] **Step 4: Run both suites and the node tests** (`cd crates/reef/client && node --test` as the repository runs them) → PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "The key holder can wipe the front glass: its film goes into the water as particles, and the wipe is logged."
```

### Task 4: The glass in the picture and the inspector (protocol 9)

**Files:**
- Modify: `crates/reef/src/serve/pictures.rs` (`TAG_GLASS = 8`, `N_TAGS = 8`, `WIRE_ORDER` with `TAG_GLASS` last)
- Modify: `crates/reef/src/serve/frame.rs` (new `fn glass(world: &World) -> Vec<u8>`, sent whenever `films` is)
- Modify: `crates/reef/src/serve/wire.rs` (`PROTOCOL = 9`, the picture's docs; hello gains `glass_tile: 4`)
- Modify: `crates/reef/src/serve/inspect.rs` (`layer()`: a `glass` array per tile of microbe carbon per m² of open area; `cell()` of a front-layer cell: its tile's film)
- Modify: `crates/reef/client/js/protocol.js` (`PROTOCOL = 9`, parse tag 8: length `tilesWide · tilesHigh · N_BANDS` from the hello's `glass_tile` and the kinds' size, refuse any other length), `crates/reef/client/js/scene.js` (draw the haze last, over corals, animals and the front sand: per art pixel multiply by its tile's transmission per band, bilinear between tile centres so tile edges do not show)
- Test: frame tests in `frame.rs`; node tests for parsing and for the haze draw

**Interfaces:**
- Consumes: Task 1's `glass::*`, `World::glass_base`.
- Produces: `glass(world) -> Vec<u8>`: per tile in tile order, `N_BANDS` bytes `to_byte(exp(-Σ a·C / (open_share · tile_area_m2)))` over pigmented strains, as `films` computes; a closed tile sends 255 in every band.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_glass_picture_has_one_entry_per_tile() {
    let w = testutil::small_world(7);
    let g = glass(&w);
    assert_eq!(g.len(), glass::n_tiles(w.grid.w, w.grid.h) * N_BANDS);
    assert!(g.iter().all(|&b| b == 255)); // bare glass is clear
}

#[test]
fn a_film_on_the_glass_darkens_its_tile() {
    // a photosynthetic strain on tile 0: some band of tile 0 below 255, every other tile 255
}
```

Node: a glass picture of the right length is parsed into a `Uint8Array` per tile; a wrong length is refused (the same error path as films); the haze over a clear pane leaves the picture's pixels unchanged; a tile at transmission 128 halves its pixels.

- [ ] **Step 2: Run to see them fail.**

- [ ] **Step 3: Implement as in Interfaces.**

- [ ] **Step 4: Run both suites and the node tests** → PASS.

- [ ] **Step 5: Screenshot.** Run the server on a scratch tank (`reef new --seed 7` into the scratchpad, `reef serve` as `docs/deploy.md` describes for local runs), put a film on the glass by stepping a short run with the lamp on (no tank days: a test helper or a debug command is not added; instead start from the scratch tank and fast-forward a few hours), take a browser screenshot of the view before and after a wipe, save under `docs/art/ui/screens-stage3/glass-*.png` for the owner. If the film after a few hours is too thin to see, say so in the commit and the handoff rather than tuning anything.

- [ ] **Step 6: Commit**

```bash
git commit -am "The page draws the front glass's film as a haze over the view, and the inspector shows it (protocol 9)."
```

### Task 5: Cost, changelog and the handoff

**Files:**
- Modify: `docs/params-changelog.md` (one dated entry with the author's calls of the Global Constraints)
- Modify: `docs/gates-stage3.md` (a section "Patch 2a: speed")
- Modify: `docs/handoff-stage3-swarm-rules.md` or a new `docs/handoff-stage3-patch2.md` (what 2a built, what 2b starts from)

- [ ] **Step 1: Measure.** Default tank, 2 threads, `reef bench --steps 780`, each twice, at the commit before Task 1 and at Task 4's: the step time with glass against without. Expected: about +10 % (1,242 tiles on about 11,700 slots). If it is more than +25 %, stop and report to the owner before going on.
- [ ] **Step 2: Time both normal suites together** → under 8 minutes.
- [ ] **Step 3: Write the changelog entry, the gates section and the handoff; commit.**

```bash
git commit -am "Patch 2a's cost and author's calls are recorded."
```

The multi-day side-world check of patch 2 (films on the glass grow and the trochus grazes them) runs once when patch 2c is complete, not here.
