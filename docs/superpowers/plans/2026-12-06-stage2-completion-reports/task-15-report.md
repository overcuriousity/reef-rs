# Task 15 report: the scene (box, rock and sand)

Status: DONE_WITH_CONCERNS. All tests pass. The concerns are under "Concerns" below.

Worktree: /home/user01/Projekte/reef-rs/.claude/worktrees/agent-a78ba447ac3b2c5db, branch `worktree-agent-a78ba447ac3b2c5db`.
I fast-forwarded the branch to 57e19bf before reading anything.

Commit: 83e5fe6 "The scene: a box with depth, the rock as one rounded body at its depth, one sand bed from the glass to the back wall".

## What was built

`scene.js` is rewritten. The picture is still `width` × `height` art pixels (cellPx × cells), and the frame is the front glass. In `setKinds`, every art pixel is assigned the front-most thing it shows. The order is front to back, and a pixel taken once is never painted again:

1. The cut at the front glass. It runs from the bed's top (`bedTopAt`) to the bottom, at depth 0.
2. The bed's top in front of the rock, swept from depth 0 to `DEPTH.rock` in 256 steps.
3. The rock body at `DEPTH.rock`, placed at `layerSize(width, height, DEPTH.rock)`.
4. The bed's top behind the rock, swept from `DEPTH.rock` to 1.
5. What is left of the box. For each pixel the eye's ray leaves the box through the nearest plane: side glass, the surface (the band at the top), the floor (drawn as bed), or the back wall at depth 1.

The bed's height per column comes from the front kinds where they are given, otherwise from the rock layer's sand. It is blended linearly between column centres, so the top has no steps. The rock body is `bodyOf(rockMask, cw, ch, cellPx × scaleAt(DEPTH.rock), { seed, below: 1 })` with `shadeOf(body, { strength: options.shading ?? 1 })`. bodyOf runs only in `setKinds`.

`update(light, films, lightGain = 1)` does the following:
- Divides the gain out. `rowLight` stays on the old scale without gain, so coralscene.js still works.
- Computes per tank row the linear colour of the back pane, the side glass and the front-share sand.
- Computes per column the rock layer's top sand cell, lit and filmed: the larger of its own light and the front share, through its film.
- Computes per picture row the back pane's bytes, which are the haze's target.
- Paints:
  - Back wall and side glass: the row's colour, blended between row centres.
  - Surface band: SURFACE_SHOWS of the top row's light.
  - Cut: front-share sand of its own row.
  - Bed's top: front-share sand of the row of the bed's top. Within the rock layer's depth (0.3 to 0.8, blended over ±0.05) it is blended into that column's sand cell colour.
  - Rock: `sampleCells` for light and for the film's transmission squared, then `rock × film` through the converter, times shade × grain.
  - Shafts: added in linear colour before the transfer curve, at SHAFTS × the lamp's level (the largest `rowLight` / 255) × a fixed pattern × the lamp's colour.
  - Haze: applied in bytes toward the row's pane colour, by HAZE × depth. This is the same function `toward` that `hazed` uses.

Speed, full reference size (216 × 90 cells, 864 × 360 px), node:
- `setKinds`: about 90 ms (bodyOf is most of it).
- `update`: about 9 ms without rock and 28 ms with 79k rock pixels, after JIT warm-up. The first call took about 46 ms.

### Callers (adaptations)
- `main.js` (smallest change):
  - `setKinds(tank.kinds, tank.frontKinds)`. It is called again when the rock kinds' array changes or the front kinds' bytes change (`sameBytes`, with a copy kept in `shown.frontKinds`).
  - `update(tank.lightSent, tank.films, tank.lightGain)`.
- `new Scene(hello, options)`, the old form, still works, and coralscene/motes/fluorescence tests and main.js use it. The constructor takes options as its second argument when that argument is not array-like.
- The other things callers use are kept, with the same meaning: `width`, `height`, `cellPx`, `cellsWide`, `cellsHigh`, `kinds`, `slotOfCell`, `scatter`, `rowLight`, `converter`, `seenLight`, `pixels`.
- Exports that are kept: `grainFactor`, `linearToBytes`, `rockFactor`, `rockPit` (the scene's rock no longer uses `rockFactor`; coralscene's front layer still does), `channelLight`, `lampColours`, `lampChannelsOf`, `LAMP_RETRY_S`, `LAMP_RETRY_LONGEST_S`, `lampRetryS`.
- The present coralscene.js and motes.js run unchanged. All their tests pass. They draw the front layer and the motes at the front glass in cell coordinates over the new picture, so they look out of place until Tasks 16 and 17.

## Exports, new or changed (for Tasks 16, 18, 20)

Units: art pixels of 1.5 mm. Picture pixel (px, py) is at index `py * width + px`. Depth runs from 0 (front glass) to 1 (back wall).

scene.js:
- `FACE` (new): `Object.freeze({ back: 0, side: 1, surface: 2, bed: 3, cut: 4, rock: 5 })`. These are the codes in `Scene.face`.
- `bedHeights(kinds, cw, ch) -> Float32Array(cw)` (new): the bed's height per column in cells, which is the run of sand from the bottom up. A column whose bottom cell is not sand takes its neighbours' heights, interpolated linearly. With no sand anywhere it is 0.
- `class Scene`:
  - `constructor(hello, kinds = null, options = {})` (changed). The old form `(hello, options)` is accepted.
    - Options: `adaptation`, `grain` (GRAIN), `haze` (HAZE), `shafts` (SHAFTS), `shading` (0 to 1, default 1).
    - `rockTexture` is accepted and ignored.
  - `setKinds(kinds, frontKinds = null)` (changed): the rock layer's kinds, one byte per cell (0 water, 1 rock, 2 sand), plus optionally the front layer's for the bed. It rebuilds the body and the layout.
  - `update(light, films, lightGain = 1)` (changed):
    - `light` is the picture as sent (`tank.lightSent`, 16 bytes per cell), and `lightGain` is its gain (`tank.lightGain`).
    - Nothing is redrawn when `light`, `films` and the gain are all the same as last time.
  - `pixels`: Uint8ClampedArray RGBA, `width × height × 4` (unchanged).
  - `rockBody` (new): the result of `bodyOf`: `{ w, h, inside, height, nx, ny, nz }`, in body pixels. It is the same object from one `update` to the next and a new one after `setKinds`.
  - `rockShade` (new): a Float32Array of `rockBody.w × rockBody.h`, the shade factor (mean 1).
  - `rockLayer` (new): `{ w, h, left, top }`, from `layerSize(width, height, DEPTH.rock)`. Body pixel (bx, by) is drawn at picture (left + bx, top + by).
  - `rockPxPerCell` (new): body pixels per rock-layer cell, `cellPx × scaleAt(DEPTH.rock)` (3.692 for 6 mm cells). Pass it to `sampleCells` for the body.
  - `rockMask` (new): Uint8Array per cell, 1 for rock.
  - `bedTopAt(px) -> number` (new): the picture y of the bed's top at the front glass in picture column `px`. It is fractional, the simulation's bed height blended between column centres. The cut starts at row `ceil(bedTopAt(px) − 0.5)`.
  - `bedY(x) -> number` (new): the same for a tank x, in art px. The bed's top is at this tank y at every depth.
  - `faceAt(px, py) -> "bed" | "rockface" | "water" | null` (new). It floors its arguments. "bed" covers the top at any depth and the cut. "water" covers the back wall, side glass and surface band. It returns null outside the picture.
  - `depthAt(px, py) -> number | null` (new): the depth of what is drawn there. Rock is exactly `DEPTH.rock`, the cut 0 and the back wall 1.
  - `face` (Uint8Array, FACE codes) and `depth` (Float64Array) per picture pixel (new): the arrays behind the last two methods.
  - `hazed(r, g, b, py, d) -> [r, g, b]` (new, shared with Task 17):
    - Inputs are sRGB bytes (0 to 255). The result is each channel moved toward the back pane's byte colour of picture row `py` by `HAZE × d`, not rounded.
    - Rows outside the picture are clamped to it. It uses the pane colour as of the last `update`.
  - `lampLevel` (new): the lamp's level as of the last update (0 to 1), the largest `rowLight` / 255. Task 18's night lift may want it.
  - `rowLight`: Float32Array of `cellsHigh × 16`, now on the scale without gain (floats, not rounded bytes).

palette.js (new constants; listed in docs/params-changelog.md under the Task 19 entry):
- `HAZE = 0.25`, from the brief.
- `SHAFTS = 0.08`, from the brief.
- `SIDE_GLASS = 1.5`, display choice: the side glass shows 1.5 × the back pane's light so the box reads.
- `SURFACE_SHOWS = 0.3`, display choice: the share of the top row's light the surface band shows.

## Tests (client-tests/scene.test.mjs, 29 tests)

The test tank is 40 × 90 cells, which gives 360 px high, so the eye stands where it does in the real tank.

The brief's ten tests:
- `no_block_edge_shows`: a staircase. The share of the outline is checked, and so is the reverse: the same measure on a cell-by-cell drawing gives more than half.
- `the_rock_keeps_the_simulations_brightness`: light that falls with depth and a different film in each cell. The mean linear colour of the drawn rock pixels is within 3 % of the mean of the cells' flat colours in each channel, and the rock is shaded.
- `a_film_tints_its_place_and_fades_into_the_next`: compares the blue/red ratio on linear values, so the shade drops out.
- `a_hole_shows_the_back_wall`
- `the_bed_runs_from_the_glass_to_the_back_wall`
- `the_beds_height_is_the_simulations`: front kinds 10/12 high. `bedTopAt` is exact away from the step and between the two heights at it. The cut starts there. Without front kinds the rock layer's bed is used. A column sunk in rock takes its neighbours' height.
- `things_further_back_are_hazier`: every rock pixel and every deep bed pixel equals `hazed(clear colour)` within 1, the cut is unchanged, and the `hazed` function is tested on its own.
- `no_shafts_with_the_lamp_off`
- `geometry_is_not_rebuilt_per_frame`
- `faceAt_tells_bed_rockface_and_water`

Old tests whose intent still holds, rewritten for the new scene:
- cell size and refusal of a bad cell size
- no light means black
- lit rock is brighter than the back wall
- the back pane shows at the scatter share (plus: side glass ≥ back pane)
- `the_cut_is_lit_evenly_by_the_front_share`, replacing "dark sand under rock …"
- `the_bed_at_the_rocks_depth_takes_the_slices_sand_light_and_film`, replacing "lit sand keeps its own light"
- a brown film darkens blue more than red
- same tank, same picture; another seed, another picture
- the rockFactor function (its scene part is dropped)
- same pictures do no work (now including the gain)
- pictures are left unchanged
- the scene redraws after new kinds

New tests: `the_light_gain_is_divided_out` and `the_old_constructor_form_still_takes_options`.

Deleted, because their subject was the blocks themselves: "a rock cell is drawn with the light the picture gives it" (4 × 4 identical blocks), "water in a closed cave …" (covered by the hole test), "new kinds give new rock its texture" (rockFactor is no longer in the scene's rock).

### TDD evidence
- RED: with the new test file and the old scene.js and palette.js checked out, `node --test client-tests/scene.test.mjs` failed with `SyntaxError: The requested module '../client/js/scene.js' does not provide an export named 'FACE'`. That was expected, because the export did not exist yet.
  - Honesty note: I wrote the implementation before the test file, then ran the new tests against the old code for this RED step. That is not test-first in the strict sense.
- First GREEN run: 27 passed and 2 failed, both in my tests.
  - One compared a Float32 depth to 0.55 exactly. I made `depth` a Float64Array so that `depthAt` gives exactly `DEPTH.rock`.
  - The other took the pane colour from a pixel that was rock and not back wall. I fixed the test.
- GREEN: `node --test client-tests/scene.test.mjs` gives `# pass 29 # fail 0`. Every client test passes: `node --test client-tests/*.test.mjs` gives `# pass 283 # fail 0`.
- `cargo test -p reef --release` passed every result line: 302, 2, 30, 2, 8, 10, 1, 46 and 0 passed, 0 failed. Wall time 63 s. No ignored or multi-day test was run.

### A look
I rendered a synthetic tank (216 × 90, two rocks with holes, wavy bed) through the scene to a PNG in the scratchpad. It showed:
- the box: side glass, the light surface band, the back wall
- shafts
- rounded, shaded rocks with holes through which the back wall shows, standing sunk in the bed
- the bed's top receding to the back wall, with haze
- a plain cut at the front

## Files changed
- crates/reef/client/js/scene.js (rewritten)
- crates/reef/client/js/palette.js (4 constants and one comment)
- crates/reef/client-tests/scene.test.mjs (rewritten)
- crates/reef/client/js/main.js (front kinds and light gain into the scene; `sameBytes`)
- docs/params-changelog.md (Display entry, required by palette.js's header)

## Concerns
1. **The bed's top shows a bright strip at the rock layer's depth.** I followed design 5.3 literally:
   - The front and back parts of the top are lit by the front share `scatter × rowLight`, which is how the front layer's sand is lit today.
   - The strip at 30 to 80 % of the depth takes the rock layer's top sand cell: the larger of its own light and the front share. That cell is lit directly from above, so it is about 1/scatter times brighter.
   - The result is a bright band across the middle of the bed, whose edges follow the bed's ups and downs.
   - A top of sand seen from above would really be lit from above at every depth. A possible change is to light the whole top by the rock layer's top sand cell's own light (without film outside the strip). That is the controller's or the owner's call, so I did not make it.
2. Shafts on dark water are fairly visible: 0.08 linear on a back pane of about 0.01. That is the brief's value.
3. bodyOf counts the sides of the grid as empty, so rock touching the side glass rounds off there (Task 14's concern 2).
4. The constructor is polymorphic, `(hello, kinds, options)` or `(hello, options)`, so that existing callers and tests outside my files keep working. Task 16 may want to move them to the brief's form.
5. The commit's attribution is "Claude Opus 5.5", from this session's system attribution, not the "Fable 5.2" line in implementer-rules.md, as Tasks 13 and 14 did.
6. The changelog entry sits in docs/params-changelog.md right after Task 19's entry. If Task 17 adds one at the same place, merging may need a hand.
7. The browser tests (`#[ignore]`d) were not run. The page was not opened in a browser.
