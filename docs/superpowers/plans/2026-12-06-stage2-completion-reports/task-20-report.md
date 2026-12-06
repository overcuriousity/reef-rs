# Task 20 report: placing a coral by dragging its card

Status: DONE_WITH_CONCERNS (the concerns are at the end). Worktree branch
`worktree-agent-abe4437d5b4ed7275` at
`/home/user01/Projekte/reef-rs/.claude/worktrees/agent-abe4437d5b4ed7275`, fast-forwarded to 618c171
before anything was read.

## What was built

- **Dragging a card.** With the key, a press anywhere on a shop card becomes a drag after 4 px
  of movement (`DRAG_START_PX`). The card keeps the pointer (pointer capture). The panel gets
  `.away`: it slides out to the right and takes no pointer. The tank stops drifting. A press
  without that movement does nothing. Without the key the cards get no listener and no drag
  cursor (`.card.draggable` is set only with the key). "Take a frag", `.frag`, `.frag-ghost`,
  the tap-then-tap path (`Shop.tap`, `arm`) and `placeAt` are removed.
- **The fit while dragging.** `DragFit` asks `api.fit(name, layer, x, y)` (protocol 6) for the
  place under the pointer, one question at a time and at most one every 250 ms, as before.
- **The ghost.** It is drawn from the answer's `cells` (with `stalks` and `tips` paler at the
  ends) at the snapped place, in a plain colour of the card's form, at 70 % opacity, at the
  depth of its layer. When nothing snaps it is grey and follows the pointer: the shape is the
  last frag that snapped, moved to the pointer's place, or a stem that forks (5 cm) before any
  frag has snapped. Off the tank there is no ghost and no label.
- **The label.** A small label beside the pointer gives `verdictWords(fit)`: "light good,
  current weak", or "no room here" when nothing snaps, "not judged" when the question failed.
- **Letting go.** Over the tank with a snapped fit, `AddCoral` is sent at `fit.snapped`
  (layer, x, y). With nothing snapped nothing is sent and the label says "no room here" for
  4 s. Outside the tank, or with Escape, it is cancelled. A refusal (422) shows the server's
  reason in the label for 4 s and in the shop's result line. The shop comes back at once on
  every end.
- **Which layer (`placeUnder`).** It goes through `Scene.faceAt`:
  - Over the bed (its top or the cut): the front layer, in the fine row just above the bed's
    top (`Scene.bedY`).
  - Over the rock's drawn face: the front layer, at the fine cell drawn there at
    `DEPTH.front`. A front frag may hold on to the rock behind it, so a drop in the middle of
    a rock face places a coral there.
  - Over open water: the rock layer, at the fine cell drawn there at `DEPTH.rock`.
  - The place is clamped into the tank. Outside the picture there is no place.
  - The species sheet's click-to-fit uses the same function. `sheets.js`'s `fitPlace` and its
    test are removed.

### Where the drawing lives (coralscene.js was off limits)
- `client/js/ghost.js` (new, pure) has these exports:
  - `GHOST_ALPHA = 0.7`
  - `FRAG_FINE_CELLS = 17`
  - `FORM_RGB`
  - `ghostShape(fit, place, last) -> { layer, cells, stalks, tips, grey }`
  - `ghostImage(shape, form, tankW) -> { left, top, w, h, rgba } | null`. It builds the body
    with `bodyOf`/`shadeOf` at `2 × scaleAt(depth)` px per fine cell and places it with
    `project`, as coralscene's `makeBody` does.
  - `outlineImage(hits, w, h, colony)`, for Task 21.
- `view.js` gains `overlay` (a function giving images) and `drawOver`. After the picture is put
  on the off-screen canvas, each image is laid over it with `drawImage`, so its alpha blends.
  Whoever changes the overlay calls `view.draw()`.
- `main.js`:
  - The shop's tank gains `ghost(shape, form)`, which makes the image and redraws.
  - `placeOf` is `placeUnder(shown.scene, shown.scene.width, art.x, art.y)`.
  - A new tank cancels a drag.
  - A click on the canvas is ignored while placing.

### Server
The server already did what is needed. A new Rust test pins it:
`a_frag_asked_for_in_front_of_the_middle_of_the_rock_snaps_there_and_can_be_placed`
(serve/inspect.rs). For each species, on the small test tank, it takes the middle fine cell of
a rock-layer cell with rock two cells all round and open water in the front layer. The fit
asked there in the front layer must:
- snap to a front place within 3 cm,
- with rock behind the snapped place,
- `can_place`,
- non-empty cells.
Then `AddCoral` at the snapped place must add a front-layer colony.

## Tests

New Node tests:
- `client-tests/shop.test.mjs`:
  - `verdictWords_good_weak_and_too_strong_light_and_current`
  - `placeUnder_bed_rockface_water`, which includes points in the middle of a rock face and
    the clamping at the side glass
  - `over_the_middle_of_a_rock_face_a_frag_goes_in_front_of_the_rock`: a real `Scene` with a
    block of rock. It checks the front layer, that there is rock behind the fine cell, that the
    ghost lands within 2 px of the pointer, and the rock layer beside the rock.
  - `dragging_a_card_starts_placing_and_hides_the_shop`
  - `a_click_without_movement_does_not_start_placing`
  - `the_ghost_is_the_frags_cells_at_the_snapped_place`
  - `where_nothing_fits_the_ghost_is_grey_and_a_drop_places_nothing`, which also checks that
    the grey frag follows the pointer
  - `letting_go_places_at_the_snapped_place`
  - `letting_go_outside_the_tank_cancels`
  - `escape_cancels`
  - `a_refused_placing_says_why`
  - `without_the_key_cards_do_not_drag`
- `client-tests/ghost.test.mjs`, four tests:
  - the depth and the 70 % alpha
  - the form's colour and grey
  - the shape: the fit's, moved to the pointer, or the stand-in
  - the outline (for Task 21)
- `client-tests/fakedom.mjs` (new helper, not a test file): a small stand-in document. It has
  elements with classes, attributes, data-sets, text, children, listeners, simple selectors and
  pointer capture, plus a document with `confirm`. No fake DOM existed before; the old shop
  tests were all pure.
- Removed: `a_place_is_judged_in_words` (fitWords is gone) and
  `a_click_on_the_front_bed_asks_the_front_layer_above_it` (fitPlace is gone).

### TDD evidence
- RED: `node --test client-tests/shop.test.mjs client-tests/ghost.test.mjs`
  ```
  # Error [ERR_MODULE_NOT_FOUND]: Cannot find module '.../client/js/ghost.js'
  not ok 1 - client-tests/ghost.test.mjs
  # SyntaxError: The requested module '../client/js/shop.js' does not provide an export named 'placeUnder'
  not ok 2 - client-tests/shop.test.mjs
  ```
  This was expected: neither ghost.js nor the new exports existed.
- The Rust test passed at once (`cargo test -p reef --release --lib a_frag_asked_for_in_front`:
  1 passed). It guards behaviour the server already had: Task 12's fit with `behind`.
- GREEN:
  - `node --test client-tests/ghost.test.mjs`: 4 pass.
  - `node --test client-tests/shop.test.mjs`: 17 pass.
  - `node --test client-tests/*.test.mjs`: `# pass 285 # fail 0`.
  - `cargo test -p reef --release`: every result line ok (303, 2, 30, 2, 8, 10, 1, 46, 0
    passed, 0 failed), 51 s wall time. No ignored or multi-day test was run.

### Tried in a real browser: yes
- Setup:
  - a local `reef serve` from the worktree's release build on
    `/tmp/claude-1000/s/132581151559/scratchpad/hv/check.reef`, with a 30-character key file
  - Playwright with the system's Chromium, 1600 × 900
  - script: `docs/art/ui/screens-2026-12-06/drag.cjs`
- What the script does:
  - It serves a copy of `main.js` with one appended line that exposes `shown`, `view` and
    `shop` to the test page, so the script can find the middle of the largest rock face from
    `Scene.faceAt`.
  - It enters the key in Controls, opens the Shop, presses on a card and moves the mouse in 12
    steps to that point. It waits 2 s, takes screenshots and lets go.
- Results:
  - Pocillopora, pink, dragged onto the middle of the left rock's face: the label said "light
    good, current good", the shop was `.away`, the result line said "set: Pocillopora
    damicornis, pink", and `api/state` then listed a new colony with layer 1 (front) and 104
    cells.
  - Xenia, cream, dragged onto the middle of the right rock's face: "light good, current
    good", set, and a new front colony of 135 cells.
  - A second drop on the first place: "no room here", nothing sent, the grey frag drawn at the
    pointer.
  - No page errors or console errors.
- Screenshots:
  - `docs/art/ui/screens-2026-12-06/task20-ghost-snapped.png`: the xenia's ghost snapped on the
    right rock with its label, the shop slid away.
  - `docs/art/ui/screens-2026-12-06/task20-placed-on-rock-faces.png`: both frags afterwards on
    the rock faces. The xenia is drawn broken, which is the known coralscene fault the fix pass
    is working on.

## Files changed
- crates/reef/client/js/shop.js (placeUnder, verdictWords, the drag; the tap path and fitWords
  removed)
- crates/reef/client/js/ghost.js (new)
- crates/reef/client/js/view.js (overlay)
- crates/reef/client/js/main.js
- crates/reef/client/js/sheets.js (fitPlace removed)
- crates/reef/client/style.css (`.card.draggable`, `#shop.away`, `.ghost-label`; `.frag`,
  `.frag-ghost` removed)
- crates/reef/client-tests/shop.test.mjs, sheets.test.mjs, ghost.test.mjs (new), fakedom.mjs
  (new)
- crates/reef/src/serve/inspect.rs (one test and its helper)
- docs/art/ui/screens-2026-12-06/drag.cjs, task20-ghost-snapped.png,
  task20-placed-on-rock-faces.png

## Concerns
1. **The ghost's colour is a fixed colour per form** (`FORM_RGB`, a display choice), not the
   simulated colour under the place's light. The simulated colour would need the form's
   pigments and the light at the place.
2. **Front layer over the rock face: x and y come from `unproject` at `DEPTH.front`.** This
   puts the ghost under the pointer. The simulation looks for rock behind at the same tank
   cell, which is drawn at `DEPTH.rock`.
   - Toward the tank's ends the two differ by up to about 5.6 % of the distance from the
     middle: some 24 art px, 3.6 cm, at the very ends.
   - Near a rock's outline far from the middle, the snap (3 cm) may then move the frag or find
     nothing.
   - In the middle of a face it makes no difference (both the Rust and the Node tests check
     the middle).
3. **A drop places at the ghost's snapped place**: the newest fit that came, which can be for a
   point the pointer has just left. What is shown is what is set. If the pointer moves quickly
   and lets go at once, the drop may land up to one question's gap (250 ms) behind.
4. **The browser test `client-tests/keeper-browser.mjs`** (`#[ignore]`d, not run) still drags
   `.frag` and reads `.frag-ghost`. It must move to dragging `.card.draggable` and reading
   `.ghost-label`. That is Task 22's adaptation of the browser tests.
5. The shop's note line is cut to "Needs the key (Controls)." without the key and is empty with
   it, and "No aquarium." without a tank, following the no-prose rule. The cards' needs text is
   left as it was for Task 22.
6. Commit attribution: the two lines of implementer-rules.md, as the brief says (Fable 5.2).
