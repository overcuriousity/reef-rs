# Task 13 report: projection, zoom and moving

Status: DONE_WITH_CONCERNS (the concerns are below; they are about later tasks' files, not about this task's code)

Worktree: /home/user01/Projekte/reef-rs/.claude/worktrees/agent-a893b7971105486a2, branch `worktree-agent-a893b7971105486a2`.
The worktree had been made at e361680 (master). I moved my own clean branch to fb06b6c (`git reset --hard fb06b6c`) before I read or edited anything. The coordinator fast-forwarded it as well.
(This report is in the worktree because the worktree isolation refused writes to the main checkout's `.superpowers/`.)

Commit: 283dcc6 "The tank has depth: projection.js maps between the tank and the picture both ways ...", on fb06b6c.

## What was implemented

- `crates/reef/client/js/projection.js` (new, pure): the depth mapping. The front glass is the frame. Everything behind it shrinks toward the eye's point, which is at (tankW/2, EYE_Y). Nothing follows the pointer: there is no parallax.
- `fit.js`: `fit` takes a zoom. At zoom 1 it returns exactly what it returned before, plus the new fields. `Pan` now has a y offset, a zoom and `zoomAt`. The drift runs only at zoom 1. A zoom starts the 20 s pause, the same as a drag.
- `view.js`: the wheel zooms by whole steps about the pointer. A drag pans in x, and also in y when zoomed. The picture is drawn from (`pan.offset`, `pan.offsetY`) over `viewW` × `viewH`. `artAt` returns picture art pixels without rounding. `place()` uses `viewH`. The canvas gains the data attributes `zoom`, `panY` and `viewH`. Lamp and cabinet are drawn only when fit gives them room, and fit gives them none while zoomed.

## Exports, new or changed (for later tasks)

projection.js (all new). Units are art pixels of 1.5 mm. Depth `d` is a share: 0 is the front glass, 1 the back glass.
- `BACK_SCALE = 0.86`: the back wall's size against the frame.
- `EYE_Y = 120`: art px from the tank's top.
- `DEPTH = Object.freeze({ front: 0.15, rock: 0.55, back: 1 })`
- `scaleAt(d) -> number`: 1 − 0.14·d.
- `project(tankW, x, y, d) -> [px, py]`: tank art px at depth d to picture art px, not rounded.
- `unproject(tankW, px, py, d) -> [x, y]`: the exact inverse, not rounded.
- `layerSize(tankW, tankH, d) -> { w, h, left, top }`: whole picture art px. w = round(tankW·k) and h = round(tankH·k). left and top are the rounded projection of the corner (0, 0). Example: 864×360 at d=1 gives {743, 310, 60, 17}.

fit.js:
- `ZOOM_MAX = 6` (new).
- `WHEEL_STEP_PX = 60` (new): CSS px of wheel `deltaY` per zoom step, the value from the mock-up.
- `wholeZoom(zoom) -> 1..6` (new): rounds to the nearest whole number and clamps. Anything that is not a finite number gives 1.
- `wheelSteps(rest, deltaY, deltaMode) -> [steps, rest]` (new): steps is +1 (in, for deltaY < 0), −1 or 0. Line and page modes give one step per event.
- `fit(screenW, screenH, tankW, dpr, tankH = TANK_H, zoom = 1)` (changed). It returns `{ base, zoom, scale, tankTop, above, below, lampH, viewW, viewH, maxPan, maxPanY, tankLeft }`.
  - New fields are `base`, `zoom`, `viewH` and `maxPanY`.
  - `base` is device px per art px at zoom 1, and `scale = base × zoom`.
  - `viewW`, `viewH`, `maxPan` and `maxPanY` are in art px.
  - At zoom 1: `viewH` = tankH and `maxPanY` = 0, and everything else is unchanged. A tiny screen still gets a negative `tankTop`.
  - Zoomed: `viewH` = floor(h/scale), `maxPanY` = tankH − viewH, and `above`, `below` and `lampH` are 0. `tankTop` splits the leftover device px.
  - Every value is whole.
- `class Pan` (changed):
  - `new Pan(maxPan, maxPanY = 0)`.
  - New fields: `zoom`, `y`, `offsetY` (whole art px from the top) and `maxPanY`.
  - `drag(dxArtPx, dyArtPx = 0)`.
  - `zoomAt(zoom, artX, artY, fromLeft, fromTop, maxPan = this.maxPan, maxPanY = this.maxPanY)`. The arguments are: the picture art px under the pointer; the pointer's distance in art px of the NEW zoom from the new view's left and top edges; fit's new ranges. It places the view at (artX − fromLeft, artY − fromTop) and clamps, then sets the 20 s pause.
  - `resize(maxPan, maxPanY = 0)`. The "middle when under 16 px" rule now applies only at zoom 1.
  - `tick` does nothing while `zoom !== 1`.
  - `place(at, y)`.
  - Deviation from the brief's sketch `zoomAt(zoom, artX, artY)`: it needs to know where the pointer lies in the new view. Otherwise a tank centred in the room (a wide screen at zoom 1) would jump by `tankLeft` when zoomed. Only view.js calls it.

view.js (`class View`):
- `zoomTo(zoom, clientX, clientY)` (new): zooms about a window point in CSS px. A point outside the tank zooms about the middle of what is shown.
- `artAt(clientX, clientY) -> { x, y } | null` (changed): picture art px, fractional (it used to be floored), with `y` including `pan.offsetY`. Existing callers (corals `cellAt`, `fitPlace`, `view.cellAt`) all floor, so they behave as before.
- `cellAt` is unchanged. It is the cell at the front glass, which is an identity mapping, until later tasks use `unproject`.
- `place()` is unchanged in form. Its height is now `viewH × scale / dpr`.
- `placed()` (new, internal).
- Zoom state is `view.pan.zoom`. `view.layout` carries the new fit fields.

## Tests

New in `client-tests/projection.test.mjs`:
- `the_constants_are_the_specs`
- `project_and_unproject_are_inverse` (within 1e-9 for d in {0, 0.15, 0.55, 1}, both ways)
- `the_front_glass_is_the_frame`
- `the_back_wall_is_0_86_of_the_frame_about_the_eye` (corners 60.48/16.8 and 803.52/326.4; the eye's point fixed)
- `a_layer_is_whole_pixels_and_lies_where_its_corners_are_projected`

New in `client-tests/fit.test.mjs`:
- `zoom_keeps_the_pixel_under_the_pointer`: on 1600×900 and on 3840×1080 with a centred tank, through zooms 2, 3, 6, 4, 1. The pixel stays within 0.5 art px, and at the tank's end the view stops at the end.
- `zoom_is_whole_and_between_1_and_6`: also covers the wheel steps.
- `the_drift_stops_while_zoomed`
- `a_small_screen_still_fits_the_tank_at_zoom_1`

The existing fit tests are unchanged and pass.

### TDD evidence

RED: `cargo test -p reef --release --test client`
```
test client_unit_tests_pass ... FAILED
the client tests in .../client-tests/fit.test.mjs failed:
SyntaxError: The requested module '../client/js/fit.js' does not provide an export named 'WHEEL_STEP_PX'
test result: FAILED. 1 passed; 1 failed; 4 ignored
```
The failure was expected because neither the exports nor projection.js existed yet. node gave `ERR_MODULE_NOT_FOUND` for projection.js.

During GREEN, one test assertion of mine was wrong. On 3840×1080 at zoom 1 the tank is centred, and the pointer at x=700 lies near the tank's left end, so at zoom 2 the view has to stop at offset 0. The test now zooms about points near the screen's middle. The end case is tested separately.

GREEN: `cargo test -p reef --release --test client`
```
test client_unit_tests_pass ... ok
test result: ok. 2 passed; 0 failed; 4 ignored; ... finished in 2.72s
```

Both normal suites (`cargo test -p reef-core --release; cargo test -p reef --release`) took 80 s in all. Every result line was ok: 488, 294, 2, 2, 8, 1 and 45 passed, 0 failed. No ignored or multi-day test was run.

## Files changed
- crates/reef/client/js/projection.js (new)
- crates/reef/client/js/fit.js
- crates/reef/client/js/view.js
- crates/reef/client-tests/projection.test.mjs (new)
- crates/reef/client-tests/fit.test.mjs

## Concerns
1. lens.js, which is not mine, sizes its glass from `view.layout.scale` (`cellPx × scale × LENS_MAGNIFIED`). It will grow with the zoom, up to 6 times larger. It should use `view.layout.base`. I did not touch lens.js. I suggest whoever takes the Lens or the page next changes that one line.
2. While zoomed, fit gives no room for the lamp bar or the cabinet (`lampH`, `above` and `below` are all 0), so at pan y = 0 the top of the tank meets the screen edge. The lamp and cabinet task may want a different rule.
3. `zoomAt`'s signature is longer than the brief's sketch, for the reason given above.
4. The browser tests (`#[ignore]`d) were not run. The wheel and the y drag have not been tried in a real browser, only through the pure fit and Pan tests and `node --check`.
5. The commit's attribution line is "Claude Opus 5.5", from the session's system attribution, rather than the "Claude Fable 5.2" written in implementer-rules.md.
