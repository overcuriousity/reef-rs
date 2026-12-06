# Task 21 report: selecting, removing, cutting

Status: DONE_WITH_CONCERNS (minor; listed at the end). Worktree branch
`worktree-agent-abe4437d5b4ed7275` at
`/home/user01/Projekte/reef-rs/.claude/worktrees/agent-abe4437d5b4ed7275`, on top of Task 20's
commit.

## What was built

- **Selecting.** A click on the tank selects the coral drawn on top there, through
  `CoralScene.colonyAt(px, py)` as it is. Clicks in Lens mode, while a frag is being placed,
  and while a species sheet is open (which keeps its click-to-fit) do not select. A click on
  water, rock or sand deselects.
- **The selected coral's outline.** It is one picture pixel round what is drawn of the colony,
  in a pale colour, laid over the picture through the view's overlay.
  - It is made by `ghost.js`'s `outlineImage(hits, w, h, colony)` from the coral scene's
    existing hit maps `CoralScene.hitColony`, read only. The front layer hides the rock layer
    there, as in `colonyAt`.
  - It is made anew each time the picture is put, so it follows leaning and moving stalks.
  - No accessor was added to coralscene.js. The read-only field `hitColony` (and `width`,
    `height`) is used as it exists. If the fix pass renames or drops `hitColony`, main.js's
    `selectionOutline` must follow.
- **The bar.** `#selection` in index.html sits at the tank's top left corner. The quick
  readings move down under it while something is selected. The bar holds:
  - the name ("Xenia sp., cream", from hello's species and the row's form), which opens the
    inspector's colony view (`Inspector.showColony`)
  - with the key, `Remove`
  - with the key and on a xenia stalk, `Cut stalk`
  - a note in red for a refusal, in the server's words
- **Removing and cutting.** Each asks once with `confirm`: "Remove this coral from the
  aquarium?" or "Cut this stalk off?".
  - `Remove` sends `{"RemoveCoral":{"id"}}` through `api.post("api/command", ...)`; the Api
    has no `command` method, so the existing post is used.
  - `Cut stalk` sends `api.cutStalk(id, stalk, key)`, with the stalk's index among the
    colony's own stalks (`pickOf` counts the shapes' earlier stalks of the same colony). That
    is what `Corals::cut_stalk` takes; `colonyAt` gives the index into all shapes' stalks.
  - After success the selection is cleared. A refusal stays in the bar.
  - A colony that leaves the frame's rows (removed elsewhere, or by the last stalk cut) is
    deselected on the next frame. A new tank or no tank deselects too.
- **Code.**
  - `inspector.js` gains `pickOf(hit, rows, hello, stalks) -> { id, stalk, name } | null` and
    `class Selection` (`click`, `select`, `colonyIndex`, `frame`, `keyChanged`, `remove`,
    `cut`, `onChange`).
  - `main.js` wires them: the canvas click, the overlay, the corner's placing, the key, and the
    frame. corals.js's `cellAt` is no longer used by the page.
  - The inspector's own "Take out" in the colony view is left as it was.

## Tests

`client-tests/inspector.test.mjs` (new, with the fake DOM from Task 20), nine tests:
- `a_pick_names_the_colony_its_species_and_its_stalk_among_its_own`
- `clicking_a_coral_selects_it`: the name, that the outline index follows the id when the rows
  change, and that the name opens the colony view
- `with_the_key_remove_is_offered_and_sends_RemoveCoral_after_confirm`
- `a_xenia_stalk_offers_cut_and_sends_CutStalk_with_its_index`: the shapes' stalk 3 is the
  colony's third, so index 2 is sent
- `declining_the_confirmation_sends_nothing`
- `without_the_key_neither_is_shown`
- `clicking_water_deselects`
- `a_colony_gone_from_the_tank_is_no_longer_selected`
- `a_refusal_is_shown_in_the_bar`

### TDD evidence
- RED: `node --test client-tests/inspector.test.mjs`
  ```
  # SyntaxError: The requested module '../client/js/inspector.js' does not provide an export named 'Selection'
  not ok 1 - client-tests/inspector.test.mjs
  ```
  This was expected: `Selection` and `pickOf` did not exist.
- GREEN:
  - `node --test client-tests/inspector.test.mjs`: 9 pass.
  - `node --test client-tests/*.test.mjs`: `# pass 294 # fail 0`.
  - `cargo test -p reef --release`: every result line ok (303, 2, 30, 2, 8, 10, 1, 46, 0
    passed, 0 failed). No ignored or multi-day test was run.
- The outline function's test (`the_outline_rings_the_colony_one_pixel_out_and_the_front_layer_hides_what_is_behind`
  in ghost.test.mjs) was written with Task 20's tests, before ghost.js existed.

### Tried in a real browser: yes
The same local server and Chromium as in Task 20, with the tank of Task 20's drags. The script
is `/tmp/claude-1000/s/132581151559/scratchpad/t20/sel.cjs` (scratchpad); it finds the points
through `colonyAt` on the page.
- **A xenia stalk** (colony id 2):
  - Clicked: the bar showed "Xenia sp., cream", Remove and Cut stalk, and the colony was
    outlined (`docs/art/ui/screens-2026-12-06/task21-selected-stalk.png`).
  - Cut stalk: the dialog asked "Cut this stalk off?", and the colony went from 135 to 93
    cells.
- **A Pocillopora** (id 1):
  - Clicked: "Pocillopora damicornis, pink" with Remove, and Cut stalk hidden.
  - Remove: the dialog asked "Remove this coral from the aquarium?", and the colony was gone
    from `api/state`.
- **A click on water** hid the bar.
- There were no page errors.

## Files changed
- crates/reef/client/js/inspector.js (pickOf, Selection)
- crates/reef/client/js/main.js
- crates/reef/client/index.html (`#selection`)
- crates/reef/client/style.css (`#selection`)
- crates/reef/client-tests/inspector.test.mjs (new)
- docs/art/ui/screens-2026-12-06/task21-selected-stalk.png

## Concerns
1. The outline rings the whole colony, also when a stalk was clicked. Which stalk `Cut stalk`
   cuts is the one clicked, but it is not marked on its own. A stalk outline could use the
   coral scene's `hitStalk` the same way; the brief asks for the body's outline only.
2. The outline reads `CoralScene.hitColony` directly. It is an existing public field, not a
   new accessor, but the coralscene fix pass must keep it, or a small `hitMaps()` accessor
   would be needed.
3. The browser test `client-tests/keeper-browser.mjs` (`#[ignore]`d, not run) still opens the
   inspector by clicking a coral and uses its "Take out". A click now selects. Task 22 should
   move that part to the bar's `Remove`.
4. The confirmation texts are the brief's. The old inspector "Take out" keeps its longer text,
   which Task 22 may cut down.
