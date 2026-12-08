# Coral placement: responsive snapping, a layer toggle, tilted Pocillopora, stony frags on sand

Date: 2026-12-08. Status: approved by the owner, 2026-12-08.

## Intent

Placing a frag from the shop (drag a card into the tank, design 6.1 of stage 2's completion) feels
laggy, and where the frag lands is a guess. The owner wants:

1. Dragging that follows the pointer at once, with the snapped place and its verdict shown without
   waiting for the server, and a drop that always sets the frag where it is shown.
2. A deterministic choice of the depth layer the frag goes into, made in the shop with a toggle.
3. The Pocillopora frag tilted to the surface it stands on, as the xenia frag already is.
4. One consistent rule for what a frag may stand on, in both layers: a coral that can live on
   reef-tank sand may be set on sand, and on rock.

## How it works today (what this changes)

- `shop.js` `DragFit` asks `GET /api/species/NAME/fit?layer&x&y` for the place under the pointer:
  one question at a time, at most one every 250 ms. The answer comes from the simulation thread
  between steps (`sim.rs`, `Request::Inspect`), and each one recomputes `world.speeds()` for the
  whole tank (`place::fit`). The coloured, snapped ghost always lags; a drop before the answer for
  that exact cell has come sets nothing ("not judged").
- The layer follows what is under the pointer (`placeUnder`): open water → rock layer, the rock's
  drawn face or the bed → front layer. The server snaps within `SNAP_CELLS` (10 fine cells, 3 cm)
  in that layer only. To set a frag on a rock's top the keeper must aim at the water above it.
- `frag::shop_frag` (stony) starts one tip straight up (angle 0) whatever the surface. The soft
  frag takes its angle from `soft::way_out` (up, left, right, down).
- A stony frag's footing (`shop_frag`, and `Corals::frag_shape` for recruits) counts sand as solid
  only in the front layer (`behind.is_some()`), so a Pocillopora in the rock layer is refused on
  sand. A soft shop frag needs rock in both layers.

## The layers

The tank's depth has three layers (`config.rs`): front 30 %, rock 50 %, back 20 %. Only the front
and rock layers hold cells (`Layer::{Front, Rock}`); the back is open water and can hold no coral.
In the interface the rock layer is called **Middle** (it stands for the middle of the depth, where
the rock and the rear part of the sand bed are), the front layer **Front**. There is no Back
choice.

## Goals

- The ghost moves with the pointer every frame; snapping and the verdict ("light good, current
  weak", "no room here") are computed in the browser, without a request per move.
- A toggle in the shop panel, **Front | Middle**, decides the layer for every drag. Middle snaps to
  the rock layer's places (rock tops, ledges, faces, and the sand the rock layer holds, for a
  species that may stand on sand); Front snaps to the front layer's places (the front sand bed, in
  front of the rock's face, front rock).
- Letting go over the tank with a snapped place shown always sends `AddCoral` for that place. The
  server still judges it; a refusal is shown in the label as today.
- A Pocillopora shop frag starts tilted along the surface it stands on.
- Stony shop frags may stand on sand in both layers; soft shop frags need rock in both layers.

## Non-goals

- No key or gesture to switch the layer during a drag (the owner: not necessary).
- No highlighting of all standable places in the tank while dragging (not asked; may come later).
- No change to recruits (`Frag::Small`, `Corals::frag_shape`): they keep their present footing
  and stay upright. Their settling is a separate biological question (larvae settle on hard
  substrate) and changes the simulation's dynamics; out of scope, noted for later.
- No lift for the drawn sand slope: the picture's bed rises toward the back (`BED_RISE_PX`,
  picture only), so a coral on the middle layer's sand is drawn slightly sunk into it (about 9 art
  pixels at `DEPTH.rock`). Accepted by the owner, 2026-12-08.
- The checks' and the hatchery's frags are not kept apart: `place::check_place`
  (`tools/place-frags`, `reef hatch --water`) and the hatchery's `sites()` set shop frags too, so
  from this change on they also lean with the surface, and the hatchery may choose rock-layer
  sand for a Pocillopora. A side-world check or hatch run after this change is a new baseline,
  not comparable one to one with runs before it (final review, 2026-12-08).
- No touch support (the shop is desktop only, as today).
- No new field in the frozen species sheets.

## Anti-goals

- Snapping that is fast but shows a place the drop then does not use.
- The frag shape rule written twice (Rust and JavaScript): the exact shape stays the server's.
- A server request per pointer move again, under another name.
- Normal tests that grow: the suite stays under 8 minutes (CLAUDE.md); new tests are unit tests on
  tiny worlds.

## Approaches considered

**Snapping.**

- **A, chosen by the owner:** at drag start one request returns the standable places of the
  species in both layers, each with its light and current level. The browser snaps and judges on
  every frame from it. The exact frag shape at the snapped place is fetched in the background,
  one question at a time and without the 250 ms gap, and swapped in when it arrives; until then
  the ghost is coloured, at the right place, in the generic shape.
- B: the server also sends every place's frag shape up front. Thousands of places with tens of
  cells each: too heavy.
- C: port the frag shape to JavaScript. The same rule in two places, drifting apart: ruled out.

**Tilt.**

- **A, chosen by the owner:** estimate the surface's way out at the foot by averaging the
  directions from the nearby solid cells to the foot; the first tip starts along it, held to at
  most 90° from upright. Growth already steers toward light (`skeleton.rs`), so the colony bends
  upward as it grows.
- B: reuse `soft::way_out` (four directions). A frag on a 45° slope would stand upright or
  sideways: rejected.

**Footing on sand.** By body plan (stony: rock or sand; soft: rock), as the code already decides
footing by plan, rather than a new sheet field: with the two species the result is the same, and
the sheets are frozen. The owner's rule ("any coral which can live on typical reef-tank sand")
is met; a third species that breaks the plan rule would bring the sheet field.

## Design

### Simulation core (reef-core)

1. **Footing.** In `frag::shop_frag`, the stony branch counts sand as solid in both layers (drop
   the `behind.is_some()` condition for sand). The soft branch already needs rock
   (`soft::way_out`); unchanged. The error texts change accordingly ("needs rock or sand to stand
   on"). `Corals::frag_shape` (recruits) is not changed.
2. **Tilt.** In the stony branch of `frag::shop_frag`:
   - The way out: over the solid cells (rock, or sand) within `branch_radius_cells + 2` fine cells
     of the foot (x, y), sum the unit vectors from each such cell's centre to the foot's centre;
     its angle (0 = up, positive to the right, the convention of `dir`) is the start angle. With
     no solid cell near (a front frag held only by rock behind it) or a zero sum, the angle is 0.
     The angle is clamped to [-90°, +90°].
   - The first tip starts at the foot with that angle; forks split around it as today.
   - The piece is done when its cells span `SHOP_FRAG_M` (17 fine cells) measured along the start
     direction (the extent of the cells projected on it), not vertically: a tilted frag measured
     vertically would grow long. For an upright frag this is exactly today's rule, so the upright
     piece and its test (17 to 18 cells high, foot disc at y + 2) stay as they are; the frag stays
     5 cm and the simulation of a placed frag is unchanged. (Author's call, after the builder
     check: counting tip steps would make an upright frag about 6.5 cm.)
   - The same place still gives the same frag.
3. **The places' map.** `place::places` already walks every fine cell of both layers and calls
   `can_place_beside` (cached in `Known` in the server, renewed when stale). A new function
   alongside it returns, besides the counts, the places themselves: for each standable fine cell
   its layer, x, y and its light and current levels. `Known` keeps them per species (computed in
   the same walk, not a second one).

### Server (reef)

4. **`GET /api/species/{name}/places`**: the species' standable places from `Known`, compact:
   `{ "rock": [x, y, code, x, y, code, ...], "front": [...] }`, where `code` packs the light level
   (too little / ok / too much) and the current level (too little / ok). 404 for an unknown
   species. Answered like the other species questions (`inspect_reply`, `needs_known`).
5. **`fit`** stays as it is; the client uses it only for the exact shape at a snapped place (the
   nearest place to a standable cell is the cell itself). Cache the speeds in `Known` so a fit no
   longer recomputes `world.speeds()` (renewed with `Known`).

### Client

6. **Toggle.** In the shop panel (`index.html`, `data-shop="layer"`), two buttons **Front** and
   **Middle**, one pressed. Default Middle; the choice is kept for the page's life (also across
   opening and closing the shop). The ghost's label names the layer ("Middle · light good,
   current weak").
7. **Map at drag start.** `Shop.begin` fetches `api/species/NAME/places` once per drag. While it
   is on its way the ghost moves grey (as today with nothing snapped).
8. **Where the pointer points, and where the frag is drawn.** What is shown must be where the
   colony is drawn once set. `coralscene.js` `depthOf` draws a rock-layer colony at `DEPTH.rock`,
   and a front-layer colony at `DEPTH.rock` when any of its cells lies over rock of the rock
   layer (against the rock's face), else at `DEPTH.front`. The ghost and the snapping follow the
   same rule (author's call, after the builder check):
   - Middle: the art pixel is unprojected at `DEPTH.rock` to a fine cell; snapping searches the
     rock layer's places.
   - Front: the art pixel is unprojected at both depths. The front places are split by whether
     the shop frag there would lie over rock (the map's `code` carries a bit for it, computed from
     the frag's foot disc, or the client tests the snapped place's cells against the scene's
     kinds); places over rock are searched from the rock-depth cell, the others from the
     front-depth cell, and the one nearer the pointer in picture pixels wins.
   - The ghost is drawn at the depth `depthOf` will use for the frag (for the exact shape: from
     its cells; for the generic shape: from the place's bit).
   - Outside the picture there is no place (as `placeUnder` returns null today).
     `placeUnder`'s face-dependent choice of layer goes away.
9. **Snapping in the browser.** The nearest place of the chosen layer within `SNAP_CELLS` (10 fine
   cells, the same rule as `frag::nearest_place`: by straight distance, then the higher, then the
   further left) is the snapped place. A grid index (a `Map` or a typed array of the layer's fine
   size) makes the search a few hundred lookups. The verdict words come from the place's code.
10. **Ghost.** Snapped: the coloured ghost at the snapped place, in the exact shape if the fit for
    that place has come, else the last exact shape moved there (as `ghostShape` moves `last`), or
    the generic frag. Not snapped: grey at the pointer, as today. The ghost image is rebuilt only
    when the place or the shape changes, not on every pointer move within one fine cell.
11. **Exact shape.** A small queue asks `fit` for the snapped place: one question in flight, the
    newest snapped place wins, no time gap; an answer for a place the ghost has left is kept in a
    small cache (keyed by layer, x, y) for when it comes back, and otherwise ignored.
12. **Drop.** Over the tank (not under a panel) with a snapped place: `AddCoral` at the snapped
    place, regardless of whether its exact shape has come. Without a snapped place: "no room here".
    The map is not refreshed during the drag; if the tank changed meanwhile the server refuses and
    the label says why.
13. **Pointer handling.** Moves are coalesced to one update per animation frame
    (`requestAnimationFrame`), and `view.draw()` is called once per frame at most.

### Tests (normal suite, unit level)

- reef-core: a stony shop frag on rock-layer sand stands; a soft shop frag on sand in either layer
  is refused; a frag on a slope or a wall starts tilted (its first tip's angle points away from
  the solid cells, within ±90°); a frag on flat rock is upright; the frag is `SHOP_FRAG_M` long
  along its branches; the places' list equals the cells where `can_place_shop` is Ok (tiny world).
- reef server: `/places` returns the species' places in both layers with the right codes and 404
  for an unknown species.
- client (`client-tests/*.test.mjs`): snapping picks the nearest place of the chosen layer by the
  stated order; the toggle decides the layer; the verdict from a code; the drop sends the snapped
  place without waiting for the shape; the shape queue drops stale answers.
- No multi-day check: the change touches placement only, not the simulation of a placed frag
  (CLAUDE.md: long runs on demand only).

## Left to the builder

- The exact packing of `code`, and the toggle's styling within the shop panel's existing look.
- The generic frag drawn before an exact shape comes may stay upright.
- Where in `Known` the speeds and places are kept, and the names of the new functions.
- Whether the world format or protocol numbers change: none is expected (no stored state changes;
  a new endpoint); confirm and bump only if something stored changes.
