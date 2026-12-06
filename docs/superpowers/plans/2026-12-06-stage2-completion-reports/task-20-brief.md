### Task 20: Placing by dragging the card

**Files:**
- Modify: `crates/reef/client/js/shop.js`, `sheets.js` (`fitPlace`), `main.js`, `view.js`, `index.html`, `style.css`, `shop.test.mjs`
- Consumes: `api.fit` (Task 12), `Scene.faceAt`, `unproject`, `CoralScene` for drawing the ghost

**Interfaces:**
- Produces:
  ```js
  // Which layer and fine cell a pointer place means (design 6.1): over the bed -> front, on the bed's top; over the rock's drawn face -> front, in front of the rock; else rock.
  export function placeUnder(scene, tankW, px, py);          // { layer: "rock" | "front", x, y }
  export function verdictWords(fit);                         // e.g. "light good, current weak"; "no room here" when nothing snaps
  class Shop { /* pointerdown anywhere on a .card (with the key) starts a drag after 4 px of movement; the panel gets .away; pointermove asks DragFit; pointerup places at fit.snapped or cancels; Escape cancels */ }
  ```
  The ghost is drawn in the tank picture by `CoralScene` from `fit.cells`/`stalks`/`tips` at the snapped place with the card's colour form, at 70 % opacity; grey (`NIGHT`-style desaturated) at the pointer's own place when `snapped` is null. The words sit in a small label beside the ghost. Without the key a card cannot be dragged and shows no drag cursor. "Take a frag", `.frag`, `.frag-ghost` and the tap-then-tap path are removed.

- [ ] **Step 1: Failing tests** (Node, with a fake DOM as the existing shop tests use): `dragging_a_card_starts_placing_and_hides_the_shop`; `a_click_without_movement_does_not_start_placing`; `the_ghost_is_the_frags_cells_at_the_snapped_place`; `where_nothing_fits_the_ghost_is_grey_and_a_drop_places_nothing` (no `AddCoral` sent, the label says "no room here"); `letting_go_places_at_the_snapped_place` (`AddCoral` with `snapped.layer/x/y`); `letting_go_outside_the_tank_cancels`; `escape_cancels`; `a_refused_placing_says_why` (422: the server's reason in the label, shop back); `without_the_key_cards_do_not_drag`; `placeUnder_bed_rockface_water`; `verdictWords` for good/weak/too strong light and current.
- [ ] **Step 2: Run, implement, run**; expect PASS. Commit.

