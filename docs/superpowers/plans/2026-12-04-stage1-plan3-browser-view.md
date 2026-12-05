# Stage 1, Plan 3: The Browser View — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Opening the server's address in a browser shows the tank, lit by the simulated light, with films, a fading menu, readouts, the lens, the strain inspector and (with the key) the controls. It replaces the diagnostic page.

**Architecture:** Plain ES modules embedded in the binary, no build step and no outside requests. The page holds the latest state the stream sent (hello, frame, films picture, light picture) and redraws from it; all colour is computed in the browser from the light spectrum the server sends, so the server's cost per viewer does not change. Logic that can be wrong without anyone noticing (colour, the lit picture, screen fitting, parsing the stream) lives in pure modules tested under Node; the page itself is tested in a real browser.

**Tech Stack:** HTML, CSS, JavaScript modules (no framework, no bundler, no dependencies), Canvas 2D, `WebSocket`, `DecompressionStream("deflate")`. Tests: Node's built-in runner (`node --test`), Playwright with Chromium for the browser test. Server side: the existing `axum` routes plus three small additions (Task 1).

**Spec:** `docs/superpowers/specs/2026-12-02-reef-rs-design.md`, sections 9, 10 and 12 (stage 1). Wire protocol: the module docs of `crates/reef/src/serve/wire.rs` and `frame.rs`. Known deviations of the tank itself: `docs/gates-stage1.md`.

**This is plan 3 of 4 for stage 1.** Plan 2 built the server and its routes. Plan 4 is the experiments and the stage 1 report.

## Global Constraints

- One executable. Every client file lives under `crates/reef/client/` and is embedded with `include_dir!`; the page requests nothing from another host (no fonts, no CDN, no analytics).
- The view consumes wire protocol 2 (plan 5, task 5: in the light picture a rock cell carries the light its surface receives; `/api/cell` of a rock cell has an `inside` object; `/api/lens` lists the surface's strains). Task 1 only added fields and routes. A client that meets another protocol number says so and stops.
- Blurry pixels are a failure: the tank is drawn with a whole-number scale and `image-rendering: pixelated`; no smoothing anywhere on the tank.
- One art pixel is 1.5 mm; one cell is 2 × 2 art pixels; the tank is 360 art pixels tall.
- Colour comes from the light: each pixel is the local spectrum times the surface's reflectance, converted to screen colour. No painted lighting, no gradients or glows that the simulation did not produce. Exposure is fixed (set for lit sand under the full lamp, `EXPOSURE` in `palette.js`; the eye's adaptation to the lamp is a fixed degree, `ADAPTATION`); there is no automatic exposure, so night is dark. The one declared exception to "no painted light" is the fill of the dark sand bed (`scene.js`, recorded under "Display" in the changelog).
- Instruments show true values. Units shown to people: µmol/L for nutrients, mmol/L for calcium and magnesium, meq/L for alkalinity, °C, pH.
- Viewing needs no key. Controls appear only after a key is entered; the key is kept in memory for the tab only (never in `localStorage`, never in a URL), and is sent only as `Authorization: Bearer`.
- Viewers must not slow the simulation down: the page asks the inspector routes at most 2 times per second in total (the server allows 4), and never polls `/api/state` while the socket is open.
- Every display constant (reflectances, the colour matching table, exposure) keeps value, unit and source in `palette.js`; they are display values, not simulation parameters, and changes to them are still logged in `docs/params-changelog.md` under a heading "Display".
- Species sheets are not part of stage 1 (there are no species yet); the menu has no entry for them.
- `cargo test -p reef-core --release` and `cargo test -p reef --release` stay green after every task. The Node tests run inside `cargo test -p reef --release` (Task 1 wires them in) and are skipped with a printed notice when `node` is not installed.

## Review Focus

1. The connection drops (server restart, sleeping laptop, proxy timeout): the page says so, keeps the last picture dimmed, reconnects with a growing delay, and continues without a reload. → Task 3
2. The server is full (on `/stream`, a `full` message, then close 1013) or speaks another protocol: a plain message, a retry for the first, no retry loop for the second. → Task 3
3. A screen whose height is not a multiple of 360, a phone held upright, a screen wider than the tank, a window being resized: whole-number scale always, nothing stretched, no scroll bars. → Task 4
4. A wrong or mistyped key, a key that stops working (429 throttle, key changed): the controls say what happened, forget the key on 401, and change nothing. → Task 7
5. Odd data: a frame with no strains (dead tank), a `storage_error`, a fast forward in progress, a picture that arrives before its frame or with an older step, readings of zero: the page keeps drawing and shows the state plainly. → Tasks 3, 5

## File Structure

```
crates/reef/src/serve/frame.rs       + Hello fields for the view
crates/reef/src/serve/inspect.rs     + Question::Region, Question::Equipment
crates/reef/src/serve/http.rs        + GET /api/lens, GET /api/equipment
crates/reef/src/serve/wire.rs        docs for the additions
crates/reef/tests/client.rs          runs the Node tests; the browser test (ignored)
crates/reef/client/index.html        the page: canvas, menu, panels
crates/reef/client/style.css
crates/reef/client/js/palette.js     display constants with sources
crates/reef/client/js/colour.js      spectrum to screen colour (pure)
crates/reef/client/js/scene.js       the lit picture of the tank in art pixels (pure)
crates/reef/client/js/fit.js         scale, margins, pan and drift (pure)
crates/reef/client/js/protocol.js    parsing stream messages, state of the tank (pure)
crates/reef/client/js/stream.js      websocket, inflate, reconnect
crates/reef/client/js/api.js         fetch wrappers, the shared request budget
crates/reef/client/js/view.js        canvas: tank, lamp, cabinet, room
crates/reef/client/js/menu.js        the fading menu and its panels
crates/reef/client/js/readouts.js    values, history charts, strain composition
crates/reef/client/js/lens.js        the lens
crates/reef/client/js/inspector.js   strain inspector, network drawing
crates/reef/client/js/controls.js    key-holder controls
crates/reef/client/js/main.js        wiring
crates/reef/client-tests/*.test.mjs  Node tests of the pure modules
crates/reef/client-tests/browser.mjs Playwright test of the page
```

`client-tests/` is not embedded. Pure modules must not touch `document`, `window` or `fetch`.

---

### Task 1: What the server must add for the view

**Files:**
- Modify: `crates/reef/src/serve/frame.rs`, `inspect.rs`, `http.rs`, `wire.rs`, `sim.rs` (only if a question needs it), `crates/reef/tests/serve.rs`
- Create: `crates/reef/tests/client.rs`, `crates/reef/client-tests/smoke.test.mjs`

**Interfaces:**
- Produces, in `Hello` (JSON names as written):
  - `band_full_umol: [f64; 16]`: photon flux per band at the water surface under the full lamp, µmol/m²/s; the value a light byte of 255 stands for.
  - `scatter: f64`, `scatter_reach: f64`: `params.light.scatter` and `scatter_reach`, which the view needs to light rock and sand the way `LightField::at_slot` does.
  - `utc_offset_minutes: i32`: the tank's time zone.
- Produces: `Question::Region { x, y, w, h }` → `GET /api/lens?x=&y=&w=&h=`, public, under the same per-client limit as the other inspector routes. `w` and `h` are 1 to 48; the rectangle is clipped to the tank; outside the tank entirely is 404; zero or oversized is 400. Answer: `{"x":..,"y":..,"w":..,"h":..,"cells":[...]}` with one entry per cell, row-major: `null` for water, otherwise `[[strain_id, mol_c], ...]` with the three densest living strains, densest first (an empty list where nothing lives).
- Produces: `Question::Equipment` → `GET /api/equipment`, public: `World::equip` as JSON (heater, skimmer, dosers, feeder, water changer, lamp caps, schedule) plus `"utc_offset_minutes"`. It is what the controls show as the current settings.
- Produces: `tests/client.rs` with `client_unit_tests_pass`, which runs `node --test crates/reef/client-tests/` and fails when a test fails; when `node` is not on the path it prints `skipped: node is not installed` and passes.

- [ ] **Step 1: Write the failing tests.** In `frame.rs`: `hello_tells_the_view_what_full_light_is` (`band_full_umol` equals `lamp.output` at all levels 1; `scatter` equals the parameter). In `inspect.rs`: `a_region_lists_the_densest_strains_per_cell` (a region over a rock edge: water cells `null`, porous cells sorted, at most 3); `a_region_is_clipped_to_the_tank`; `a_region_outside_the_tank_is_not_found`; `an_oversized_region_is_a_bad_request` (w 49); `equipment_reports_the_water_changer` (after `SetWaterChanger { every_days: 3.0, fraction: 0.2 }` the answer holds 3.0 and 0.2). In `tests/serve.rs`: `the_lens_route_answers`, `the_equipment_route_answers`, `asking_the_lens_does_not_change_the_tank` (bytes equal to a twin's), `scripts_and_styles_have_their_content_types` (`/js/main.js` → `text/javascript`, `/style.css` → `text/css`; create both files with a comment line for now). `smoke.test.mjs`: one test that 1 + 1 is 2, so the runner has something to run.
- [ ] **Step 2:** Run `cargo test -p reef --release`; expect the new tests to fail.
- [ ] **Step 3:** Implement. Document the new hello fields and both routes in the module docs of `wire.rs`, with the rule: "fields and routes may be added under the same protocol number; the number rises when a field changes meaning or goes away; clients ignore fields they do not know".
- [ ] **Step 4:** Run `cargo test -p reef-core --release && cargo test -p reef --release`; expect green.
- [ ] **Step 5:** Commit: `serve: what the view needs: full-lamp spectrum, lens regions, equipment`.

### Task 2: Spectrum to screen colour

**Files:**
- Create: `crates/reef/client/js/palette.js`, `crates/reef/client/js/colour.js`, `crates/reef/client-tests/colour.test.mjs`

**Interfaces:**
- Produces in `palette.js` (data only, each with value, unit and source in a comment):
  - `CMF`: the CIE 1931 2° colour matching functions x̄, ȳ, z̄ averaged over the 16 bands of 20 nm from 380 to 700 nm (three arrays of 16). Source: CIE 1931 standard observer, tabulated at 5 nm; average the table over each band.
  - `XYZ_TO_SRGB`: the 3 × 3 matrix for linear sRGB with D65 white (IEC 61966-2-1).
  - `REFLECTANCE = { rock, sand, backWall }`: three arrays of 16, reflectance 0 to 1 per band. Rock: bare carbonate rock, rising from about 0.25 at 400 nm to 0.45 at 700 nm. Sand: carbonate sand, rising from about 0.35 to 0.60. Back wall: 0.06 in every band (a black back pane). Search the literature for measured reef substrate reflectance (for example Hochberg, Atkinson and Andréfouët 2003, Remote Sens. Environ. 85:159) and use measured values where found; say in the source comment whether a value was read from the paper or is an assumption.
  - `EXPOSURE = 1.0`: screen white is a perfect white surface under `band_full_umol`.
  - `GRAIN = 0.12`: largest relative change of reflectance between art pixels of one cell.
- Produces in `colour.js`:
  - `makeConverter(bandNm: number[16], bandFullUmol: number[16]) -> { toRgb(spectrum: ArrayLike<number>, reflectance: ArrayLike<number>, out: Uint8ClampedArray, at: number): void }`. `spectrum` is in the wire's units (0 to 255 per band, 255 = full lamp at the surface). Photon flux becomes energy by dividing by the band's wavelength; XYZ by the matching functions; the scale is such that all bands at 255 and reflectance 1 give Y = 1 times `EXPOSURE`; then linear sRGB, values below 0 are moved to 0 by adding white of equal luminance (desaturate, do not clip per channel), values above 1 are clipped keeping hue (divide by the largest), then the sRGB transfer curve, then bytes.
  - `srgbByte(linear: number) -> number` (exported for tests).

- [ ] **Step 1: Write the failing tests** (`colour.test.mjs`): `darkness_is_black` (spectrum of zeros → 0,0,0); `full_lamp_on_white_is_as_bright_as_it_gets` (all 255, reflectance 1 → the largest channel is 255); `a_blue_lamp_gives_a_blue_pixel` (only the 450 nm band lit → blue channel largest, red smallest); `red_light_gives_a_red_pixel` (only 650 nm); `half_the_light_is_darker_but_the_same_hue` (ratio of channels within 2%, in linear values); `a_dark_surface_is_darker` (reflectance 0.1 against 1.0); `no_channel_is_ever_negative_or_above_255` (1,000 random spectra and reflectances); `the_transfer_curve_matches_srgb` (`srgbByte(0.5)` is 188, `srgbByte(0.0031308)` is 10 ± 1); `the_matching_functions_look_right` (ȳ peaks in the band centred at 550 nm; the sum of ȳ over bands times 20 nm is 106.9 ± 2, the integral of the CIE table).
- [ ] **Step 2:** Run `node --test crates/reef/client-tests/`; expect failures (module missing).
- [ ] **Step 3:** Implement. Add the heading "Display" to `docs/params-changelog.md` with the constants and their sources.
- [ ] **Step 4:** Run `cargo test -p reef --release client_unit`; expect green.
- [ ] **Step 5:** Commit: `view: spectrum to screen colour`.

### Task 3: The tank on the screen

After this task the tank can be seen. It is the first picture.

**Files:**
- Create: `client/js/protocol.js`, `scene.js`, `stream.js`, `view.js`, `main.js`, `client/style.css`, `client-tests/protocol.test.mjs`, `client-tests/scene.test.mjs`, `client-tests/browser.mjs`
- Modify: `client/index.html` (replaced), `crates/reef/tests/client.rs`, `crates/reef/tests/serve.rs` (tests of the diagnostic page's text, if any)

**Interfaces:**
- Consumes: `makeConverter`, `REFLECTANCE`, `GRAIN`; the hello fields of Task 1.
- Produces in `protocol.js`:
  - `class Tank { hello; frame; films: Uint8Array|null; light: Uint8Array|null; slotOfCell: Int32Array; }` with `onText(json: string): "hello"|"frame"|"other"`, `onPicture(tag: number, step: bigint, bytes: Uint8Array): boolean` (false and ignored when the length does not fit the tank; a picture with an older step than the frame is kept), and `ready: boolean` (hello, a frame, films and light all present). `onText` throws `ProtocolMismatch` when hello's protocol is not 2.
  - `parsePictureHeader(buf: ArrayBuffer) -> { tag, step, body: Uint8Array }` (tag byte, step as u64 little-endian, the rest still compressed).
- Produces in `scene.js`:
  - `class Scene { constructor(hello); width: number; height: number; pixels: Uint8ClampedArray; update(light: Uint8Array, films: Uint8Array): void }`. `width` is `2 * hello.width`, `height` 360; `pixels` is RGBA.
  - Rules for a cell's incoming light: the light picture's own value for that cell, for water, rock and sand alike. The simulation lights every rock face from the water in front of and behind it (plan 5), so the view computes no light of its own for rock. One exception, for the picture only and listed as such in the stage 1 report: a sand cell below the bed's surface, which the simulation leaves dark, is drawn with the light of the nearest lit sand cell above it in its column times `exp(-d / scatter_reach)`, `d` in cells (computed once from `kinds`), so the bed seen through the glass is not a black band.
  - Rules for a pixel: water shows the back wall (`REFLECTANCE.backWall`) under the cell's light. Rock and sand show their reflectance times the film's transmission squared (light passes the film twice), times a grain factor per art pixel, `1 + GRAIN * (hash(seed, px, py) - 0.5) * 2`, with `hash` a fixed integer hash of the tank's seed and the pixel so the same tank always looks the same.
  - `update` recomputes only when given a picture it has not seen (compare by reference).
- Produces in `stream.js`: `connect(url, tank, { onState, onStatus })`; inflates binary messages with `DecompressionStream("deflate")`; statuses `"connecting" | "live" | "lost" | "full" | "mismatch"`; reconnects after 1, 2, 4, ... up to 30 s; on `full` (a `full` message, then close 1013) waits the `retry_after_s` the server names (30 s); on `mismatch` never.
- Produces in `view.js`: `class View { constructor(canvas); setScene(scene); draw(); }` drawing the scene at the largest whole-number scale that fits the window height, centred, on a black page. (Task 4 replaces the fitting.)
- Produces: `index.html` with one `<canvas id="tank">`, a status line `#status` that is empty when live, and `<script type="module" src="js/main.js">`.

- [ ] **Step 1: Write the failing Node tests.** `protocol.test.mjs`: `hello_then_frame_then_pictures_make_it_ready`; `another_protocol_is_refused`; `a_picture_of_the_wrong_size_is_ignored`; `an_older_picture_is_kept`; `the_header_is_read_little_endian`; `slots_count_the_cells_that_are_not_water` (kinds `[0,1,0,2]` → slots `[-1,0,-1,1]`). `scene.test.mjs`, on a hand-made tank 4 cells wide and 180 tall with water above a rock ledge and sand at the bottom: `the_picture_is_two_art_pixels_per_cell`; `with_no_light_everything_is_black`; `lit_rock_is_brighter_than_the_back_wall`; `rock_under_an_overhang_is_darker_than_rock_in_the_open`; `the_cut_face_fades_with_depth_into_the_rock`; `a_brown_film_darkens_blue_more_than_red` (films bytes low in the 440 nm bands on one slot: that cell's blue falls more than its red, the neighbour is unchanged); `the_same_tank_gives_the_same_grain`; `updating_with_the_same_pictures_does_no_work` (pixels array untouched: write a marker and find it again).
- [ ] **Step 2:** Run `cargo test -p reef --release client_unit`; expect failures.
- [ ] **Step 3:** Implement the modules and the page.
- [ ] **Step 4: Write the browser test.** `browser.mjs <url> <outdir>` (Playwright, Chromium, viewport 1920 × 1080): opens the page, waits until `#status` is empty, and checks through `page.evaluate`: the canvas backing size is a whole multiple of the scene size (864 × 360 for the reference tank, 3 at this viewport); `getComputedStyle(canvas).imageRendering` is `pixelated`; the mean brightness of the canvas is above 20 of 255; no request went to another host; the console has no errors. Saves `tank-1920x1080.png`. In `tests/client.rs` add `the_view_in_a_browser` (`#[ignore]`): starts `start_for_test` with the saved reference tank and a `TestClock` set so the tank's time is noon, runs `node crates/reef/client-tests/browser.mjs`, asserts exit code 0. A second run with the clock at 02:00 asserts the mean brightness is below a fifth of the noon value (`tank-night.png`).
- [ ] **Step 5:** Run `cargo test -p reef --release` and `cargo test -p reef --release --test client -- --ignored --nocapture`; expect green. Look at the two screenshots and describe in the report what they show.
- [ ] **Step 6:** Commit: `view: the tank, lit by the simulation`.

### Task 4: Fitting any screen

**Files:**
- Create: `client/js/fit.js`, `client-tests/fit.test.mjs`
- Modify: `client/js/view.js`, `main.js`, `style.css`, `client-tests/browser.mjs`

**Interfaces:**
- Produces in `fit.js`:
  - `fit(screenW, screenH, tankW /* art px */, dpr) -> { scale, tankTop, above, below, viewW, maxPan }`, all in device pixels. `scale` is the largest whole number with `360 * scale <= screenH * dpr`, at least 1. The leftover height is split one third above the tank (the lamp) and two thirds below (the cabinet), both whole pixels. `viewW` is how many art pixels of the tank are visible; `maxPan` is `tankW - viewW` or 0.
  - `class Pan { constructor(maxPan); drag(dxArtPx); tick(dtSeconds); offset: number }`: without input the view drifts along the tank at 4 art pixels per second and turns round at the ends; a drag sets the offset and pauses the drift for 20 s; the offset is always a whole art pixel.
- `view.js` draws, in this order: the room (black); the lamp above the tank: a bar the width of the tank with one segment per lamp channel, each segment's colour computed by `makeConverter` from that channel's share of `band_full_umol` at its current level from `frame.lamp` (so it darkens at night); the tank; the cabinet below as a flat dark front (it carries nothing: see Task 5). A tank shorter than the screen is centred in the room. On a device pixel ratio that is not whole, the canvas backing store uses device pixels so that one art pixel is still a whole number of device pixels.

- [ ] **Step 1: Write the failing tests** (`fit.test.mjs`): `the_common_heights_divide_evenly` (720 → 2, 1080 → 3, 1440 → 4, 2160 → 6, `above` and `below` 0); `a_leftover_is_split_one_third_above` (900 high → scale 2, leftover 180 → 60 above, 120 below); `a_tiny_screen_still_gets_scale_one` (300 high); `a_narrow_screen_can_pan` (390 × 844 at dpr 3: scale 7, `maxPan` above 0); `a_wide_screen_cannot` (3840 × 1080: `maxPan` 0); `the_drift_turns_round_at_the_ends`; `a_drag_pauses_the_drift_for_twenty_seconds`; `the_offset_is_always_whole`.
- [ ] **Step 2:** Run the Node tests; expect failures.
- [ ] **Step 3:** Implement; pointer drag and touch drag both pan; the window's `resize` refits.
- [ ] **Step 4:** Extend `browser.mjs` to viewports 1280 × 720, 1366 × 768, 390 × 844 (device scale factor 3), 3440 × 1440 and 3840 × 2160: at each, the canvas has no scroll bars, the scale is whole, and a screenshot is saved. At 390 × 844 a drag of 100 px moves the picture.
- [ ] **Step 5:** Run both test commands of Task 3 Step 5; expect green. Commit: `view: whole-number scale on any screen, lamp, cabinet, drift and pan`.

### Task 5: Menu and readouts

**Files:**
- Create: `client/js/menu.js`, `readouts.js`, `api.js`, `client-tests/readouts.test.mjs`
- Modify: `index.html`, `style.css`, `main.js`, `view.js`, `client-tests/browser.mjs`

**Interfaces:**
- Consumes: `GET /api/history?field=&from_day=&to_day=` → `{"field","points":[[step,value],...]}`; fields are the dissolved fields' names plus `ph`, `omega_arag`, `temp_c`, `par_surface`.
- Produces in `api.js`: `class Api { constructor(base); get(path): Promise<object>; post(path, body, key): Promise<object> }`. `get` goes through one budget of 2 requests per second for the whole page (later calls wait); errors carry `status` and the server's text.
- Produces in `readouts.js` (pure parts): `forPeople(readings) -> [{ name, value, unit, text }]` with the units of the Global Constraints (mol/m³ × 1000 = µmol/L and so on) and three significant figures; `composition(strains) -> [{ group, carbon, share }]` grouping living strains by their abilities (the names of `wire.rs`'s bit list; a strain with several is named by all of them) sorted by carbon; `chartPath(points, w, h) -> string` (an SVG path, steps on x, value on y, flat lines kept visible); `tankDay(step) -> number`.
- Produces in `menu.js`: a menu that is invisible until the pointer moves or the screen is touched, fades in within 200 ms, and fades out 3 s after the last movement unless a panel is open or the pointer is over it; entries: Readouts, Lens, Controls. Keyboard: Tab reaches it and shows it; Escape closes the open panel.
- The readouts panel: the current values; a chart of any one field over the last 1, 7 or 30 tank days (one `history` request per choice, not per frame; the newest point is appended from frames); the strain composition as a stacked bar with a legend; the tank's day and local time; the mode (live, or fast forward with steps done of steps asked, shown as days: steps / 8640); the last 20 events in plain words ("a new strain appeared", "strain 12 died out", "the key holder: Feed { grams: 1.0 }"). A `storage_error` is shown as a red line at the top of the page whether or not the menu is open.
- Owner's decision (2026-12-04): the cabinet carries no figures (at the common screen heights it is not visible, and that is wanted). Temperature, pH, ammonia, nitrite and nitrate are shown as hover text on the tank itself: small figures in the tank's top left corner, in the page's text layer over the canvas, invisible at rest, appearing with the menu when the pointer moves over the tank or the screen is touched and fading out with it. They are text over the picture, never drawn into the scene.

- [ ] **Step 1: Write the failing tests** (`readouts.test.mjs`): `nutrients_are_shown_in_micromoles_per_litre` (tan 0.000140 mol/m³ → "0.140 µmol/L"); `alkalinity_is_in_meq_per_litre`; `zero_is_shown_as_zero_not_as_nan`; `strains_are_grouped_by_what_they_can_do`; `a_dead_tank_has_an_empty_composition`; `the_chart_of_a_flat_line_is_a_line` (no NaN in the path); `the_chart_of_no_points_is_empty`; `a_tank_day_is_8640_steps`.
- [ ] **Step 2:** Run the Node tests; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Extend `browser.mjs`: the menu is not visible at rest (`opacity` 0) and is visible after a mouse move; opening Readouts shows a value for pH between 7 and 9; choosing "7 days" draws a path with points; Escape closes it; the page made at most 2 inspector requests in any one second (count `page.on("request")`). Screenshot `readouts.png`.
- [ ] **Step 5:** Run both test commands; expect green. Commit: `view: menu and readouts`.

### Task 6: Lens and strain inspector

**Files:**
- Create: `client/js/lens.js`, `inspector.js`, `client-tests/lens.test.mjs`
- Modify: `index.html`, `style.css`, `main.js`, `view.js`, `client-tests/browser.mjs`

**Interfaces:**
- Consumes: `GET /api/lens` (Task 1), `GET /api/cell?x=&y=`, `GET /api/strain/{id}` (plan 2: abilities, pigment, born step, descent, total carbon, open water share, inputs, outputs, weights), `Api`.
- Produces in `lens.js`: `strainColour(id) -> [r, g, b]` (a fixed, well separated colour per strain id: hue from the id by the golden angle, so a strain keeps its colour for life and across reloads); `regionFor(cellX, cellY, tankW) -> { x, y, w, h }` (24 × 24 cells centred on the pointer, clipped); `paintRegion(answer, out: Uint8ClampedArray)` (each porous cell gets the colour of its densest strain, with brightness by the logarithm of its carbon; water cells are transparent; empty porous cells dark grey).
- The lens: chosen from the menu, a round window of 24 cells follows the pointer, drawn magnified 4 times at whole-number scale beside the pointer; it asks for its region when the pointer has rested 150 ms and then once per second while it rests; a legend lists the strains in view with colour and group name. Clicking a cell in the lens opens the inspector for its densest strain; clicking a legend entry opens that strain.
- The inspector panel for a strain: id, group name, pigment, age in tank days, total carbon and share in open water; its line of descent as a list back to the seed; what it senses now (the network's inputs, named) and the network drawn as nodes and weighted lines with the current outputs, refreshed once per second while the panel is open ("its network firing live"); a strain that dies out while open is said to be extinct, the panel stays.
- For a water cell the lens click shows the cell sheet instead: the light per band as a small spectrum and its PAR.

- [ ] **Step 1: Write the failing tests** (`lens.test.mjs`): `a_strain_keeps_its_colour`; `neighbouring_ids_get_clearly_different_colours` (ids 1 to 20: every pair differs by more than 30 in some channel); `the_region_is_clipped_at_the_edges`; `water_is_transparent_and_empty_rock_is_grey`; `the_densest_strain_colours_the_cell`.
- [ ] **Step 2:** Run the Node tests; expect failures.
- [ ] **Step 3:** Implement. The names of the network's inputs and outputs come from the server if `GET /api/strain/{id}` carries them; if it does not, add `input_names` and `output_names` to that answer in `inspect.rs` (from the core's own lists, not typed again) with a test `a_strain_names_its_inputs_and_outputs`.
- [ ] **Step 4:** Extend `browser.mjs`: choose Lens, move the pointer onto rock (find a rock cell from hello's `kinds`), wait for the lens to fill, check the legend has at least one strain, click, check the inspector shows a line of descent and a network drawing with one node per input, and that its outputs refresh (two different request times). At most 2 inspector requests per second throughout. Screenshots `lens.png`, `inspector.png`.
- [ ] **Step 5:** Run both test commands; expect green. Commit: `view: lens and strain inspector`.

### Task 7: Key-holder controls

**Files:**
- Create: `client/js/controls.js`, `client-tests/controls.test.mjs`
- Modify: `index.html`, `style.css`, `main.js`, `client-tests/browser.mjs`, `crates/reef/tests/client.rs`

**Interfaces:**
- Consumes: `POST /api/command` (a `Command` as JSON, externally tagged: `{"Feed":{"grams":1.0}}`), `POST /api/fast-forward` (`{"days":n}` → 202), `POST /api/rollback` (`{"day":n}`), `GET /api/copies`, `GET /api/equipment` (Task 1); statuses 401, 409, 413, 422, 429, 503 as plan 2 defines them.
- Produces in `controls.js` (pure parts): `commandFor(form: string, values: object) -> object` building each `Command` variant's JSON (`Feed`, `SetLampLevelCap`, `SetAlkTarget`, `SetCaTarget`, `SetTempTarget`, `SetFeeder`, `SetSkimmer`, `SetWaterChanger`, `WaterChange`, `SetUtcOffset`); `explain(status, text) -> string` (401 "that key was not accepted", 409 "a fast forward is already running", 422 the server's reason, 429 "too many wrong keys; controls are paused for a minute", 503 "the tank is busy; try again").
- The controls panel: a field for the key (type password, never stored beyond the tab's memory; a 401 forgets it and says so). With a key: feed now (grams); lamp cap per channel (0 to 100%); temperature, alkalinity and calcium targets; skimmer on or off; feeder times and grams; automatic water change (every so many days, share); a water change now (share); time zone; fast forward (days, with a confirmation that names the consequences: automatic water changes, no undo except a rollback); the list of daily copies with a rollback button each (confirmation that names the day and that everything since is lost). Current values come from `GET /api/equipment` and are read again after every accepted command. Every result, accepted or refused, is shown in words; nothing is assumed to have worked. `SetSchedule` is not offered in stage 1 (the lamp's daily curve is edited later); say so in the panel.
- While a fast forward runs, the panel shows its progress from the frames and disables everything else.

- [ ] **Step 1: Write the failing tests** (`controls.test.mjs`): `feeding_builds_the_feed_command` (`{"Feed":{"grams":1.5}}`); `every_form_builds_its_command` (one case per variant, compared with JSON the Rust side accepts, taken from the core's `command_round_trips_through_json` test values); `percent_becomes_a_share` (25% → `fraction: 0.25`); `a_refusal_is_explained` (one case per status).
- [ ] **Step 2:** Run the Node tests; expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Extend the browser test with a server started with a key (`TestOptions`): without a key the panel shows only the key field; a wrong key says it was not accepted and the tank's bytes do not change; with the right key, feeding 1 g shows "accepted at step N" and an event line appears in the readouts; a water changer setting is read back from the equipment route; a fast forward of 1 day is confirmed, shown as running, and ends in live mode; the key is not in `localStorage`, `sessionStorage`, the URL or any request's URL. Screenshot `controls.png`.
- [ ] **Step 5:** Run both test commands; expect green. Commit: `view: key-holder controls`.

### Task 8: Staying up, and the record

**Files:**
- Modify: `client/js/stream.js`, `main.js`, `view.js`, `style.css`, `client-tests/browser.mjs`, `crates/reef/tests/client.rs`, `docs/deploy.md`, `docs/gates-stage1.md`

**Interfaces:** none new.

- [ ] **Step 1: Write the failing browser tests** in `browser.mjs`, each against its own server: `it_reconnects_after_the_server_restarts` (stop the server, the page says the connection is lost and dims the picture; start it on the same port and data directory; the page is live again without a reload and steps continue); `a_full_server_is_explained` (`max_viewers` 1, second page says the tank has all the viewers it can take and tries again); `another_protocol_is_explained` (serve a hello with protocol 2 through Playwright's websocket routing: message, no reconnect loop); `a_storage_error_is_shown` (make the live file a directory as the simulation's own test does); `a_dead_tank_still_draws` (a world with every strain removed); `a_hidden_tab_catches_up` (the page hidden for 60 s of test clock shows the current step afterwards, having drawn nothing meanwhile).
- [ ] **Step 2:** Run the ignored browser test; expect failures where behaviour is missing.
- [ ] **Step 3:** Implement what is missing. Drawing happens only when something changed and the tab is visible (`requestAnimationFrame`; the drift counts as a change).
- [ ] **Step 4: Measure** with the reference tank at 1920 × 1080 and 3840 × 2160 in the browser test: time to first picture after the page opens; time to rebuild the scene after a new light picture; time per redraw; bytes received per minute in live mode at noon. Print them. Record them in `docs/gates-stage1.md` under "The view", with the machine named and marked "to be confirmed on the owner's machine".
- [ ] **Step 5:** Update `docs/deploy.md`: what the page needs from the fronting web server (websocket upgrade on `/stream`, no caching of `/`, compression may be left to the proxy for `.js` and `.css`), and that the diagnostic page is gone. Every command in it run once.
- [ ] **Step 6:** Run `cargo test -p reef-core --release && cargo test -p reef --release` and the ignored browser test; expect green. Commit: `view: reconnects, says what is wrong, measured`.

---

## Not in this plan

- Species sheets, creature sprites, glowing coral pigments: nothing in stage 1 has them.
- Editing the lamp's daily schedule in the page.
- Zoom and level of detail (last on the roadmap).
- Drawn textures for rock and sand; stage 1 uses a grain computed from the tank's seed.
- Sound, accounts, more than one key.

## Spec points this plan settles (author's calls)

- **Rock is drawn from the simulation's light.** Since plan 5 the tank is a front view: every rock cell seen is the rock's lit surface, and the light picture carries what that surface receives. The earlier picture-only lighting of a "cut face" is dropped. Only the sand bed below its surface, seen through the glass, keeps a picture-only fall-off.
- **Open water** is drawn as a black back pane under the local light, so the water itself is nearly dark and what is in it stands out.
- **Fixed exposure.** The picture is not brightened at dusk or under moonlight.
- **The lens** asks the server for a small region instead of the whole tank, which keeps the spec's rule that inspector details are sent only for what a viewer is inspecting.
