# Visual overhaul of rock, shadows, sand and layers: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rock with real pixel-art form, soft believable shadows, a sand bed that reads as a bed
behind glass, and a layer overlay that lines up with what is drawn. New layouts come without
comb teeth, and old ones have them hidden in the picture.

**Architecture:** Two new pure modules hold the new shape work. `rockform.js` repairs the comb
in the display mask and computes the rock's shade (height, normals, key, AO, self-shadow, rim,
normalised locally, quantised with dithering). `sandform.js` holds the bed's ripples, grains, lip
and glass-face texture and the cast shadow. `scene.js` calls them in `setKinds`/`layOut` and
gains a per-pixel cell map that `layers.js` and `main.js` use. One Rust change in
`layout.rs::merge_fine` fixes the comb at the source.

**Tech Stack:** Plain ES modules (no build step) tested with `node --test`; Rust (`reef-core`).

**Spec:** `docs/superpowers/specs/2026-12-07-visual-overhaul-design.md`

## Global Constraints

- Every shape factor on rock or sand averages 1 over a window of `ROCK_SHADE_WINDOW` cells (about 3) so the sim's brightness and colour survive at cell scale (spec 5).
- With no light, and with the lamp off, everything stays as dark as today (`with_no_light_everything_is_black` keeps passing).
- No invented hues: grain and tint variations change lightness only; no coralline or algae.
- No burrows, tunnels or layers in the sand face (owner: "no ant farm").
- Shape work happens in `setKinds`/`layOut`; per-frame paint at most ~25 % slower than today on the reference tank.
- Plain modules, no dependencies, no build step; pure modules stay pure and get Node tests in `crates/reef/client-tests/`.
- New or changed display constants go in `client/js/palette.js` with a source line ("display choice" or "assumption").
- Release builds only; `cargo test -p reef-core --release` plus `cargo test -p reef --release` together under 8 minutes; no multi-day runs.
- The simulation, the layers, the hover and the inspector keep the real cells; the comb repair is in the picture only.
- No game's art is copied.

## Review Focus

1. **One-cell bridges and branches.** The comb repair and the new height must keep a one-cell rock bridge drawn as connected (body.js's CORE rule). Test in Task 3.
2. **Night and the moonlit lift.** Quantised, dithered shade under the night lift (`night.js`) must not show bands or brighten anything. Test in Task 4 (`the_rock_at_night_is_no_brighter_than_before`).
3. **Tank sizes 75 and 417 cells.** `setKinds` on the longest tank must stay fast enough for coral skeleton turning to rock mid-run. Timing check in Task 8, and a unit bound in Task 4.
4. **Rock touching the top margin, a side margin or a hole.** AO and self-shadow must not read outside the body or darken through a hole. Test in Task 4 (`a_hole_casts_no_occlusion_on_the_back_wall`).
5. **Pixel exactness.** Dithering must stay on whole art pixels, so the browser test's "one flat square per art pixel" check still holds. Run in Task 8.

---

### Task 1: Layout without comb teeth (Rust), re-baselined tests, doc notes

**Files:**
- Modify: `crates/reef-core/src/layout.rs` (`merge_fine`, ~lines 616–655; its tests module)
- Modify: any `reef-core`/`reef` test whose expected values depend on a seed's exact layout (find by running the suites)
- Modify: `docs/gates-stage1.md`, `docs/gates-stage2.md`, `docs/stage1-report.md`, `docs/stage2-report.md`, `docs/params-changelog.md`

**Interfaces:**
- Produces: `merge_fine(fine: &[CellKind], fine_w: usize) -> Vec<CellKind>`, same signature, new tie rule.

- [ ] **Step 1: Write the failing test** in `layout.rs`'s tests:

```rust
#[test]
fn a_straight_edge_on_an_odd_fine_row_merges_straight() {
    // a slab of fine rock on sand whose top edge lies on an odd fine row
    let fine_w = 40;
    let mut fine = fine_water(fine_w);
    let top = FINE_H - 30 + 1; // odd offset inside an environment cell
    for y in top..FINE_H - 12 { for x in 8..32 { fine[y * fine_w + x] = CellKind::Rock; } }
    for y in FINE_H - 12..FINE_H { for x in 0..fine_w { fine[y * fine_w + x] = CellKind::Sand; } }
    let k = merge_fine(&fine, fine_w);
    let w = fine_w / FINE;
    // every row of the merged slab is all rock or all water across its columns: no alternation
    for y in 0..HEIGHT_CELLS {
        let row: Vec<bool> = (5..15).map(|x| k[y * w + x] == CellKind::Rock).collect();
        assert!(row.iter().all(|&r| r) || row.iter().all(|&r| !r), "row {y} alternates: {row:?}");
    }
}
```

- [ ] **Step 2: Run it to verify it fails**

Run: `cargo test -p reef-core --release a_straight_edge_on_an_odd_fine_row_merges_straight`
Expected: FAIL with "row … alternates".

- [ ] **Step 3: Replace the `(x + y)` parity tie in `merge_fine`.** For an exactly half-solid cell, decide by the solid share of the cell together with a one-fine-cell border (a 4×4 window, edges clamped). If that is also exactly half, decide by the cell to its left once it has been decided (a whole run takes one decision). The rule is deterministic, column-major order. The doc comment above `merge_fine` is updated to say this.

- [ ] **Step 4: Run the new test and the layout tests**

Run: `cargo test -p reef-core --release layout`
Expected: all pass, including `the_same_seed_gives_the_same_rock_at_both_sizes` and `no_rock_floats_after_merging`.

- [ ] **Step 5: Run both full suites and re-baseline.** Run `cargo test -p reef-core --release` and `cargo test -p reef --release`. For every failure, check that it fails only because a fixed seed now has a different layout (expected cell counts, positions, hashes, snapshot values). Update those expected values. Any failure that is not a layout-dependent expectation is a bug in Step 3: fix it, don't re-baseline it. Keep the total time under 8 minutes.

- [ ] **Step 6: Add the doc notes.** In each listed doc, under its title, add one line: "Results here were recorded with layouts made before 2026-12-07; since the comb fix in `merge_fine` the same seeds give slightly different rock." Add a `docs/params-changelog.md` entry for the merge rule (source: owner, 2026-12-07).

- [ ] **Step 7: Commit**

```bash
git add -A crates/reef-core crates/reef docs
git commit -m "The layout's merge breaks exact ties by the cell's surroundings, not by parity, so no rock edge becomes a comb."
```

---

### Task 2: The cell under each picture pixel; overlay, hover and inspector use it

**Files:**
- Modify: `crates/reef/client/js/scene.js` (`layOut`, new method)
- Modify: `crates/reef/client/js/layers.js` (`layerImage`, `cellUnder`, `Layers.image`)
- Modify: `crates/reef/client/js/main.js:165`, `:230`
- Modify: `crates/reef/client/index.html` (overlay note text), if the note lives there
- Test: `crates/reef/client-tests/scene.test.mjs`, `crates/reef/client-tests/layers.test.mjs`

**Interfaces:**
- Produces: `Scene.cellIndexAt: Int32Array` (width × height; rock-layer cell index `y * cellsWide + x`, or -1), filled at the end of `layOut`; `Scene.cellAt(px, py) -> {x, y} | null`.
- Produces: `layerImage(answer, width, height, cellIndexAt, cellsWide, hits = null, ids = [])`. `cellPx` is replaced by the map. `COVER` is exported from `layers.js` for the test.
- Produces: `cellUnder(scene, px, py) -> {x, y} | null`.

- [ ] **Step 1: Write the failing tests** in `scene.test.mjs`:

```js
test("a_bed_pixel_maps_to_its_columns_top_sand_cell", () => {
  const s = sceneOf(kindsOf(block));
  // the bed's top just in front of the rock depth, column 5 (left of the block)
  for (let py = 0; py < s.height; py++) for (let px = 0; px < s.width; px++) {
    const p = py * s.width + px;
    if (s.face[p] !== FACE.bed || s.depth[p] === 1) continue;
    const c = s.cellAt(px, py);
    assert.equal(c.y, H - BED, `bed pixel (${px}, ${py}) maps to the top sand row`);
    assert.equal(c.x, Math.floor(s.litX[p] / CP));
  }
});
test("a_cut_pixel_maps_to_the_sand_cell_as_far_below_the_top", () => {
  const s = sceneOf(kindsOf());
  const px = 80, top = Math.ceil(s.bedTopAt(px) - 0.5);
  assert.deepEqual(s.cellAt(px, top), { x: 20, y: H - BED });
  assert.deepEqual(s.cellAt(px, top + CP), { x: 20, y: H - BED + 1 });
  assert.deepEqual(s.cellAt(px, s.height - 1), { x: 20, y: H - 1 });
});
test("a_rock_pixel_maps_as_unprojected_at_the_rocks_depth", () => {
  const s = sceneOf(kindsOf(block));
  for (let p = 0; p < s.face.length; p++) if (s.face[p] === FACE.rock) {
    const px = p % s.width, py = Math.floor(p / s.width);
    const [x, y] = unproject(s.width, px + 0.5, py + 0.5, DEPTH.rock);
    assert.deepEqual(s.cellAt(px, py), { x: Math.floor(x / CP), y: Math.floor(y / CP) });
  }
});
```

In `layers.test.mjs`, rewrite `a_layer_of_cells_veils_the_tank_and_colours_the_cells_where_the_rock_layer_is_drawn` to build a `Scene`, pass `scene.cellIndexAt`, and add:

```js
test("the_overlays_sand_lies_on_the_drawn_bed", () => {
  const s = new Scene(hello(), kindsOf(block), { grain: 0, shafts: 0 });
  const cells = Uint8Array.from(s.kinds, (k) => (k === 2 ? 254 : NONE));
  const img = layerImage({ cells, w: s.cellsWide, h: s.cellsHigh, lo: 0, hi: 1 }, s.width, s.height, s.cellIndexAt, s.cellsWide);
  for (let p = 0; p < s.face.length; p++) {
    const isBed = s.face[p] === FACE.bed || s.face[p] === FACE.cut;
    const coloured = img.rgba[4 * p + 3] === COVER;
    if (s.cellIndexAt[p] < 0) continue; // a bed column without sand
    assert.equal(coloured, isBed, `pixel ${p}: bed ${isBed}, coloured ${coloured}`);
  }
});
```

- [ ] **Step 2: Run to verify they fail**

Run: `cd crates/reef/client-tests && node --test scene.test.mjs layers.test.mjs`
Expected: FAIL, `s.cellAt is not a function`.

- [ ] **Step 3: Implement.** In `layOut`, after `seam()`, fill `cellIndexAt`:
  - bed pixels (`FACE.bed`, both the swept top and the box floor): column `floor(litX / cellPx)`, row `topSand[column]`, or -1 when the column has no sand;
  - cut pixels: column `floor(litX / cellPx)`, row `topSand[column] + floor((py + 0.5 - bedTopAt(px)) / cellPx)`, clamped to `cellsHigh - 1`;
  - all other pixels: unproject at `DEPTH.rock` as `cellUnder` does today, or -1 outside the grid.

  `layerImage` reads `answer.cells[cellIndexAt[p]]` for `cellIndexAt[p] >= 0` instead of unprojecting. `cellUnder(scene, px, py)` returns `scene.cellAt(px, py)`. Update both call sites in `main.js`. Add to the layers panel note (where `note` is set for a cell layer): "Sand at the front glass shows the rock layer's sand."

- [ ] **Step 4: Run to verify they pass**

Run: `cd crates/reef/client-tests && node --test scene.test.mjs layers.test.mjs`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef/client
git commit -m "The layer overlay, the hover and the inspector take the cell drawn at each picture pixel, so the overlay's sand lies on the drawn bed."
```

---

### Task 3: Comb repair in the display mask

**Files:**
- Create: `crates/reef/client/js/rockform.js`
- Modify: `crates/reef/client/js/scene.js` (`setKinds`: `rockMask` for the body)
- Test: `crates/reef/client-tests/rockform.test.mjs`

**Interfaces:**
- Produces: `repairComb(mask: Uint8Array, cw: number, ch: number) -> Uint8Array` (new array, 0/1).
- `Scene.rockMask` stays the real mask (used by `sampleCells` and layers); a new `Scene.drawMask` = `repairComb(rockMask, …)` is what `bodyOf` gets. `sampleCells` takes `drawMask` so repaired cells get light from their solid neighbours.

- [ ] **Step 1: Write the failing tests** in `rockform.test.mjs`:

```js
test("a_checkerboard_row_under_a_slab_becomes_straight", () => {
  // slab rows 10..19 solid over columns 5..24; row 20 alternates rock/water over the same columns
  const m = maskOf(30, 30, (x, y) => (x >= 5 && x < 25 && (y >= 10 && y < 20 || y === 20 && x % 2 === 0)));
  const r = repairComb(m, 30, 30);
  const row20 = [...Array(20)].map((_, i) => r[20 * 30 + 5 + i]);
  assert.ok(row20.every((v) => v === 1) || row20.every((v) => v === 0));
});
test("a_lone_one_cell_bridge_is_kept", () => {
  const m = maskOf(30, 30, (x, y) => (y >= 10 && y < 15 && (x < 10 || x >= 20)) || (y === 12 && x >= 10 && x < 20));
  assert.deepEqual(repairComb(m, 30, 30), m);
});
test("a_mask_without_combs_is_unchanged", () => {
  const m = maskOf(30, 30, (x, y) => (x - 15) ** 2 + (y - 15) ** 2 < 64);
  assert.deepEqual(repairComb(m, 30, 30), m);
});
```

- [ ] **Step 2: Run to verify they fail**

Run: `cd crates/reef/client-tests && node --test rockform.test.mjs`
Expected: FAIL, module not found.

- [ ] **Step 3: Implement `repairComb`.** A comb is a run of at least 4 cells along a row (or a column) alternating solid and empty, lying directly against a straight solid edge of at least that length on one side. Within such a run, the gaps are filled when solid cells of the run are a majority or a tie, and the teeth are cleared otherwise. Nothing else is touched.

- [ ] **Step 4: Run to verify they pass; run scene tests**

Run: `cd crates/reef/client-tests && node --test rockform.test.mjs scene.test.mjs`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef/client
git commit -m "The picture draws a comb of alternating cells along a rock edge as a straight edge; the cells stay as they are."
```

---

### Task 4: Rock form, shade and pixel-art finish

**Files:**
- Modify: `crates/reef/client/js/rockform.js`
- Modify: `crates/reef/client/js/scene.js` (`setKinds`: replace `shadeOf(...detail...)` with `formOf`; paint unchanged apart from the shade source)
- Modify: `crates/reef/client/js/palette.js` (new constants; remove `ROCK_DETAIL_CELLS` from scene use)
- Test: `crates/reef/client-tests/rockform.test.mjs`, `crates/reef/client-tests/scene.test.mjs`

**Interfaces:**
- Consumes: `bodyOf` (body.js), unchanged: `{ w, h, inside, ... }`.
- Produces: `formOf(body, { seed, pxPerCell, window, steps, strength }) -> { height: Float32Array, shade: Float32Array, key: [x, y, z] }` (w × h, 0 outside the body). `key` is the normalised key-light direction, reused by Task 5.
- Palette constants: `ROCK_SHADE_WINDOW = 3` (cells), `ROCK_STEPS = 6`, `ROCK_KEY = [-0.35, -0.8, 0.5]` (x right, y down, z to viewer; normalised in code), `ROCK_AO_RADIUS_CELLS = 1.5`, `ROCK_WRAP = 0.25`, `ROCK_PORES = 0.08` (share of area), `ROCK_DITHER = true`. All with "display choice".

- [ ] **Step 1: Write the failing tests** in `rockform.test.mjs`:

```js
test("the_shade_averages_one_over_every_window", () => {
  const { body, f } = formOfBlob(); // a 20×14-cell irregular blob, pxPerCell 3.44
  for (const [x0, y0] of windows(body, 3 * 3.44)) assert.ok(Math.abs(meanInside(f.shade, body, x0, y0, 3 * 3.44) - 1) < 0.08);
});
test("tops_are_lighter_than_undersides", () => {
  const { body, f } = formOfBlob();
  assert.ok(meanOfRows(f.shade, body, topQuarter) > meanOfRows(f.shade, body, bottomQuarter) * 1.15);
});
test("a_crevice_is_darker_than_the_faces_around_it", () => {
  // two lumps joined by a notch: the notch's mean shade is below 0.8 of the lumps' mean
});
test("the_shade_takes_at_most_steps_levels_before_dithering", () => {
  const f = formOf(body, { ...opts, steps: 6 });
  // with dithering on, every pixel's value is one of the 6 levels of its window, or a neighbour level
  assert.ok(levelsUsed(f.shade, body) <= 6 * windowsCount(body));
});
test("a_hole_casts_no_occlusion_on_the_back_wall", () => {
  // the shade is 0 outside `inside`, and pixels next to a hole are not darker than the same pixels with the hole filled by more than the rim
});
test("the_form_is_the_same_for_the_same_seed", () => { assert.deepEqual(formOf(b, o).shade, formOf(b, o).shade); });
test("forming_the_longest_tank_takes_under_half_a_second", () => {
  // a 417 × 90 cell mask of reference-like rock; formOf finishes in < 500 ms
});
```

In `scene.test.mjs`, add:

```js
test("the_rock_at_night_is_no_brighter_than_before", () => {
  // with the night lift at full weight and no light, no rock pixel's bytes exceed the flat-shaded (shading 0) picture's by more than 2
});
```

`the_rock_keeps_the_simulations_brightness`, `no_block_edge_shows` and `with_no_light_everything_is_black` must keep passing unchanged.

- [ ] **Step 2: Run to verify they fail**

Run: `cd crates/reef/client-tests && node --test rockform.test.mjs`
Expected: FAIL, `formOf` not exported.

- [ ] **Step 3: Implement `formOf`.** Do it in this order, all per pixel of `body`:
  1. Height: an exact Euclidean distance transform to the outside (two-pass), in cells, eased with `1 - (1 - min(d / 2.5, 1))²`, plus domain-warped value noise at ~3 cells (amplitude 0.35) and ~0.6 cells (0.12), plus pores: seeded pits 1–4 px wide, density `ROCK_PORES`, depth 0.15, kept off pixels within 1 px of the outline.
  2. Normals from the height with body.js's `RELIEF` (9) scale.
  3. Key: `ROCK_WRAP + (1 - ROCK_WRAP) * max(0, n·key)`.
  4. AO: 8 directions, horizon angle over `ROCK_AO_RADIUS_CELLS`, sampling the height only at pixels inside the body. Outside counts as height 0.
  5. Self-shadow: march toward the key's xy projection up to 2 cells. Shadowed when the height rises above the ray, softened by the margin.
  6. Rim: the last 1.5 px at the outline × 0.7, × 0.55 on the side facing away from the key.
  7. Product, then divide by the local mean over a box of `window × pxPerCell`, inside pixels only (box-blur of shade×inside over box-blur of inside).
  8. When `steps > 0`: quantise `log(shade)` into `steps` levels across the window's range, with Bayer 4×4 ordered dithering between neighbour levels. Then renormalise the window mean to 1 again.
  9. Apply `strength`: `1 + strength * (s - 1)`.

  In `scene.js` `setKinds`: `const form = formOf(this.rockBody, { seed, pxPerCell: this.rockPxPerCell, window: ROCK_SHADE_WINDOW, steps: ROCK_DITHER ? ROCK_STEPS : 0, strength: this.shading })`, `this.rockShade = form.shade`, `this.rockKey = form.key`, `this.rockHeight = form.height`. `seam()` uses `rockHeight` in place of `body.relief`.

- [ ] **Step 4: Run to verify they pass**

Run: `cd crates/reef/client-tests && node --test rockform.test.mjs scene.test.mjs body.test.mjs coralscene.test.mjs`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef/client
git commit -m "The rock has a form of its own: rounded lumps, crevices and pores, lit from above, occluded and self-shaded, its light spread within a few cells and drawn in a few dithered steps."
```

---

### Task 5: Shadows: no steps under overhangs, a cast shadow on the bed

**Files:**
- Modify: `crates/reef/client/js/scene.js` (bed column light in `update`; `seam`)
- Create: `crates/reef/client/js/sandform.js` (cast shadow part)
- Modify: `crates/reef/client/js/palette.js`: `CONTACT_PX` 10 → 4, `CONTACT_SHADOW` 0.45 → 0.35, new `OVERHANG_SMOOTH_CELLS = 1.5`, `CAST_SHADOW = 0.4`, `CAST_REACH_CELLS = 6`
- Test: `crates/reef/client-tests/scene.test.mjs`, `crates/reef/client-tests/sandform.test.mjs`

**Interfaces:**
- Consumes: `Scene.rockKey`, `Scene.rockHeight` (Task 4).
- Produces: `castShadow(scene) -> Float32Array` (width × height, factor ≤ 1 on bed pixels, 1 elsewhere), stored as `Scene.castOn` and multiplied into `factor` for bed pixels in `layOut`. Before it is applied it is normalised so the bed's mean factor per column window (`ROCK_SHADE_WINDOW` cells along x) is 1, except where the column's own top sand cell already has lower sim light than its neighbours.
- `sampleCells` for rock and the bed's column light use a vertically stretched kernel of `OVERHANG_SMOOTH_CELLS` where the light falls by more than half between vertical neighbours.

- [ ] **Step 1: Write the failing tests**

```js
// scene.test.mjs
test("the_light_under_an_overhang_fades_over_several_pixels", () => {
  // an overhang: rock rows 50..59 over columns 10..29, water below; light 200 above and in it, 20 below
  // the rock pixels in its lowest cell row show at least 3 distinct byte levels between top and bottom, and no jump between neighbouring rows exceeds 40 % of the range
});
test("the_contact_shadow_is_narrow", () => {
  // no bed pixel further than CONTACT_PX + 1 from the rock on the picture is darkened by the contact shadow
});
// sandform.test.mjs
test("the_cast_shadow_falls_away_from_the_key", () => {
  // key from upper left: the bed right of and behind a block is darker than the bed left of it
});
test("the_cast_shadow_keeps_the_beds_mean_light", () => {
  // mean of castOn over bed pixels in each window of ROCK_SHADE_WINDOW columns is 1 ± 0.05
});
test("the_cast_shadow_is_soft", () => {
  // along a row through the shadow's edge, the factor changes over at least 4 pixels
});
```

Update `the_sand_beside_the_rock_lies_in_its_shadow` to the new `CONTACT_PX`.

- [ ] **Step 2: Run to verify they fail**

Run: `cd crates/reef/client-tests && node --test scene.test.mjs sandform.test.mjs`
Expected: FAIL.

- [ ] **Step 3: Implement.** For the cast shadow: project each rock pixel's silhouette along the key's direction onto the bed's top at the bed's depths (`castShadow`). Blur it by a radius growing with the distance from the rock, up to `CAST_REACH_CELLS`, so the penumbra widens. Scale by `CAST_SHADOW`, then normalise as in the Interfaces block. For the overhang smoothing: in the sampling path (`sampleCells` gets an optional `vertical` stretch argument), where a cell's light differs from the cell below or above by more than half, sample with the vertical kernel half-width `OVERHANG_SMOOTH_CELLS`. The light read by layers and the inspector is untouched.

- [ ] **Step 4: Run to verify they pass; run all client tests**

Run: `cd crates/reef/client-tests && for f in *.test.mjs; do node --test "$f" || break; done`
Expected: all PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef/client
git commit -m "Shadows: the light under an overhang fades instead of stepping, the rock casts a soft shadow on the bed, and the dark ring around it is now a narrow line at the seam."
```

---

### Task 6: The bed's top: ripples, grains, the lip

**Files:**
- Modify: `crates/reef/client/js/sandform.js`
- Modify: `crates/reef/client/js/scene.js` (`layOut` factors for bed pixels; the lip rows)
- Modify: `crates/reef/client/js/palette.js`: `SAND_RIPPLE_MM = 18` (crest spacing), `SAND_RIPPLE = 0.18`, `SAND_TINTS = [0.86, 0.94, 1, 1, 1.06, 1.12]` (lightness factors), `SAND_DARK_GRAIN = 0.03` (share, factor 0.6), `SAND_FLECK = 0.004` (share, factor 1.3), `SAND_STEPS = 4`, `LIP_HIGHLIGHT = 1.25`, `LIP_SHADE = 0.8`
- Test: `crates/reef/client-tests/sandform.test.mjs`, `crates/reef/client-tests/scene.test.mjs`

**Interfaces:**
- Produces: `rippleShade(seed, x, z, depth) -> number` (x along the tank in art px, z the depth share; mean 1); `sandGrain(seed, px, py, depth) -> number` (lightness factor; contrast scales with `scaleAt(depth)`); both used in `layOut` for `FACE.bed` pixels in place of `this.grain[p]`.
- The lip: the first picture row of the cut in each column gets `LIP_HIGHLIGHT`, and the row of the bed's top right above it gets `LIP_SHADE`.

- [ ] **Step 1: Write the failing tests**

```js
test("ripples_get_closer_toward_the_back", () => {
  // crests counted along a picture column through the bed at depths 0.1..0.3 vs 0.7..0.9: spacing in picture px is smaller at the back
});
test("the_ripples_average_one", () => { /* mean of rippleShade over a 200×200 sample grid is 1 ± 0.02 */ });
test("sand_grains_change_lightness_only", () => {
  // the scene's bed pixels under white light: the ratios R:G:B equal the plain sand's within 1 byte, at every pixel
});
test("the_lip_shows_where_the_top_meets_the_glass", () => {
  // in each column, the first cut row is brighter than the row below it, and the bed row above it is darker than the cut's mean
});
```

`the_beds_top_shows_no_cell_edge_and_no_layer_border`, `the_beds_top_keeps_the_simulations_brightness_along_the_tank` and `the_beds_height_is_the_simulations` must keep passing (the brightness test compares window means).

- [ ] **Step 2: Run to verify they fail**

Run: `cd crates/reef/client-tests && node --test sandform.test.mjs scene.test.mjs`
Expected: FAIL.

- [ ] **Step 3: Implement.** Ripples are a height in tank coordinates (x, z in mm): crests across the tank, with spacing `SAND_RIPPLE_MM` warped by low noise, plus low mounds. They are shaded with the same key as the rock and normalised to mean 1. `sandGrain` picks among `SAND_TINTS` by hash, with dark grains and flecks at their shares, and contrast multiplied by `scaleAt(depth)²` so grains fade toward the back. Quantise the bed's shade into `SAND_STEPS` dithered levels as in Task 4, step 8.

- [ ] **Step 4: Run to verify they pass**

Run: `cd crates/reef/client-tests && node --test sandform.test.mjs scene.test.mjs`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef/client
git commit -m "The bed's top has ripples and grains that get finer toward the back, and a lip where it meets the glass."
```

---

### Task 7: The sand face at the glass

**Files:**
- Modify: `crates/reef/client/js/sandform.js` (`faceGrain`)
- Modify: `crates/reef/client/js/scene.js` (cut pixel factors)
- Modify: `crates/reef/client/js/coralscene.js` (`frontGrainOf`, `colourFront`: front-layer **sand** cells take the scene's own cut colour at that pixel instead of a flat cell colour; front rock unchanged)
- Modify: `crates/reef/client/js/palette.js`: `FACE_GRAIN_PX = 2` (grain size at the glass), `FACE_DARKEN = 0.25` (share lost from the lip to the bottom), `FACE_STREAK = 0.06`
- Test: `crates/reef/client-tests/sandform.test.mjs`, `crates/reef/client-tests/coralscene.test.mjs`

**Interfaces:**
- Produces: `faceGrain(seed, px, py, below, bedPx) -> number` (lightness factor; `below` = rows under the lip, `bedPx` = the face's height in that column); the mean over the face's rows is `1 - FACE_DARKEN / 2`, matching a linear fall from the lip to the bottom.
- Coralscene still clears hits under front-layer sand (corals' buried parts stay hidden). It copies the scene's RGB at those pixels, taken after the scene paints and before corals draw.

- [ ] **Step 1: Write the failing tests**

```js
test("the_face_darkens_toward_the_bottom", () => { /* mean of the top third of the cut > mean of the bottom third × 1.15 */ });
test("the_face_has_grains_of_two_pixels", () => { /* autocorrelation of faceGrain along x at lag 1 > lag 3 */ });
test("the_face_has_no_horizontal_layers", () => { /* row means of faceGrain, detrended, vary by < 3 % */ });
// coralscene.test.mjs
test("front_sand_shows_the_scenes_face_not_a_flat_cell", () => {
  // a front-layer sand cell's 4×4 pixels are not all one colour, and equal the scene's pixels there
});
```

- [ ] **Step 2: Run to verify they fail**

Run: `cd crates/reef/client-tests && node --test sandform.test.mjs coralscene.test.mjs`
Expected: FAIL.

- [ ] **Step 3: Implement** `faceGrain` (hashed grains on a `FACE_GRAIN_PX` lattice, sparse dark and light grains from `SAND_TINTS`, a faint vertical streak noise of `FACE_STREAK`, a linear darkening of `FACE_DARKEN`). Use it for `FACE.cut` pixels in `layOut`. Change `colourFront` for sand as in the Interfaces block. `the_cut_is_lit_evenly_by_the_front_share` now compares row means after removing the darkening.

- [ ] **Step 4: Run all client tests**

Run: `cd crates/reef/client-tests && for f in *.test.mjs; do node --test "$f" || break; done`
Expected: all PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/reef/client
git commit -m "The sand against the front glass shows grains and darkens toward the bottom instead of a flat face."
```

---

### Task 8: Screenshots, frame time, suites

**Files:**
- Create: `docs/art/review/2026-12-07-overhaul-{before,after}-{noon,dusk,night,layer-denitrifiers}.png`
- Modify: `crates/reef/client-tests/*-browser.mjs` only if a check fails for a reason the spec intends

- [ ] **Step 1: Before shots.** Check out the commit before Task 1 into a temporary worktree, build release, serve `worlds/reference-seed7-run-in-day22.reef`, and take the four shots with `browser.mjs` at 1920x1080@2. Remove the worktree.
- [ ] **Step 2: After shots** of the same world from this branch, same settings.
- [ ] **Step 3: Frame time.** In the browser, time `scene.update` + `coralScene` paint over 200 frames on the reference tank, before and after. Expected: after ≤ 1.25 × before. If not, profile and cut work out of `update`, then repeat.
- [ ] **Step 4: Browser checks.** Run the four browser tests (`browser.mjs`, `corals-browser.mjs`, `keeper-browser.mjs`, `full.mjs`) as their headers say. Expected: pass, including the one-flat-square-per-art-pixel check.
- [ ] **Step 5: Full suites.** Run `time cargo test -p reef-core --release` and `time cargo test -p reef --release`. Expected: all pass, total under 8 minutes.
- [ ] **Step 6: Commit and push**

```bash
git add docs/art/review
git commit -m "Before and after pictures of the visual overhaul on the reference tank."
git push -u origin claude/amazing-thompson-mzbyh7
```
