# Task 16b report: corals and the sand bed

Branch `worktree-agent-a4aa77b540db11ca8`, fast-forwarded to 618c171 first.

## Tests

- Client node tests: 284 pass, 0 fail (coralscene 26, scene 31).
- `cargo test -p reef --release`: all pass (302 + 2 + 30 + 2 + 8 + 10 + 1 + 46), in 56 s.
- No Rust code changed, so the reef-core suite was not run again.
- Every new fault test was seen failing on the old code first, for the reason seen on screen.
  `every_cell_of_a_stony_colony_is_drawn` and `the_beds_top_keeps_the_simulations_brightness_along_the_tank`
  are guards; they pass on the old code too.

## The faults: cause and fix

1. **The xenia stalks were broken.** There were two causes:
   - The simulation gives the cells inside and under a stalk no light, because the stalk shades
     itself. These cells were drawn black.
   - Each pixel was moved on its own by `round(lean·t)` and `round(droop·t²)`. This tore the body
     into stripes.

   The fix:
   - Each stalk is now lit by its lit face, with one colour per step along it.
   - It is drawn as one tube (xenia.js `drawTube`) swept along its grown path. The path is
     smoothed and resampled every 0.5 px. The tube is shaded as a cylinder, with a fleshy grain.
   - The sway bends the path (`bendOf`/`bent`): each segment turns by a share of the bend, from 0
     at the foot to the most at the far end. Arc length is kept, so the tube cannot tear.
   - The feet of neighbouring stalks are joined by short tubes into one clump.
   - Pinholes where two tube edges meet are closed after drawing (`closePinholes`).

   Tests:
   - `a_sideways_stalk_is_one_body_and_never_black`
   - `a_stalks_sway_bends_it_without_tearing`
   - `neighbouring_stalks_merge_into_one_clump_at_their_feet`

2. **The xenia crowns were blobs.** The crown is now drawn from geometry, not from sprites:
   - The number of polyps comes from `polypCount`. They sit on a dome over the stalk's end
     (`crownLayout`).
   - Each polyp has a stem, a dark cup and mouth, and eight tentacles with alternating pinnules
     (`drawPolyp`).
   - Polyps open and close with their own phase of the pulse, so they do not move together.
   - Tentacles are outlined where they lie over a polyp behind them.

   Tests:
   - `a_xenia_polyp_opens_eight_feathered_arms_and_closes_to_a_fist`
   - `a_crown_holds_its_polyps_as_distinct_bodies_not_in_unison`

3. **The Pocillopora was a smooth Y.** The new stony.js `stonyBody` builds the body when the
   shape changes:
   - Each growing tip gets a blunt branch end. Tips close together are turned apart, so a fork
     shows two ends.
   - Verrucae sit on a jittered grid and push the outline out, so it is knobbly. Each one is lit
     from the upper left.
   - Corallites are dark points in the gaps beside the verrucae. They are also where the polyp
     specks go.
   - Each branch is shaded as a cylinder, using the distance to the outline and the local half
     width.
   - Tissue within about 3–5 px of a tip end is paler, with its colour taken toward grey.
   - A 3 px margin means every cell is drawn.

   Tests:
   - `a_stony_colony_has_a_knobbly_outline`
   - `a_stony_colony_is_dotted_with_corallites`
   - `every_growing_tip_shows_as_a_blunt_paler_branch_end`
   - `every_cell_of_a_stony_colony_is_drawn`

4. **A coral floated.**
   - Cause: the frag's one foot cell sits on a one-cell rock knob. The rounded outline narrowed
     into a neck 2 px wide, which looked like water under the coral.
   - Fix: feet are found from cells whose ground neighbour is not their own. Each foot walks to
     the rock's drawn outline (up to 8 px) and gets a spreading crust foot there.
   - A front-layer colony with any cell over rock is now drawn at the rock's depth, in front of
     the rock face, where its cells are.

   Tests:
   - `a_coral_on_the_rock_stands_on_the_drawn_rock_with_a_foot`
   - `a_front_coral_holding_the_rock_is_drawn_on_the_rock_face`

5. **The bed's top was blocky and banded.**
   - Cause: a depth blend band of ±0.05 was squeezed into 2–3 rows. Also, columns without their
     own light fell back to the dim front share.
   - Fix: the top now takes each column's top sand cell's own light. Columns with no sand are
     filled from their neighbours.
   - The light is smoothed along the tank with Gaussian kernels: a wide one at the front glass
     and a narrow one at the rock's depth. It is blended by a smoothstep in depth, from the front
     glass to the back wall.
   - Tests: `the_beds_top_shows_no_cell_edge_and_no_layer_border` (the old code failed with a
     step of 60) and `the_beds_top_keeps_the_simulations_brightness_along_the_tank`.

Tests changed:
- The stair test now allows a level run of `pxPerCell + 2`, because two verrucae side by side on
  the outline give a run of 4.
- The droop test allows 2 px more, because a closed crown folds in by the length of its
  tentacles.

## Colour

- The simulated colour of the lit xenia and Pocillopora is already at the top of the screen's
  range: blue is 1 in linear light. Structure above it would clip flat.
- Polyps and verrucae are therefore told apart mostly by shade below the colour.
- `rolled()` in coralscene.js rolls highlights off above 0.8 of the brightest channel instead of
  clipping them. This darkens a fully saturated colour by up to about 7%.
- This is the one place where mean brightness moves a little. Hue is never shifted.

## Frame cost

- `cs.draw` in the page takes 1.3 ms median, 1.5 ms p90 and 2.2 ms max, over 60 frames.
- The page's own `paintMs` readout shows 0.00.
- Geometry, verrucae, corallites, feet and the crown layout are all built when shapes change.

## The screenshots, honestly

Files in docs/art/ui/screens-2026-12-06: `after-task16b-full.png`, `-zoom.png`,
`-pocillopora.png`, `-xenia.png` and `-bed.png`.

- **Xenia stalks** read as continuous, round, fleshy tubes, lit from above. They have no black
  regions or gaps. The three stalks of a colony meet in a clump at the rock.
- **Xenia crowns** still read as a fluffy, feathered tuft at each stalk's end, with dark cup
  specks. They do not read as separate eight-armed stars.
  - At 1.5 mm per pixel, ten polyps half extended (ext about 0.5 in this tank) overlap in an
    area about 12 px across.
  - In the saturated lamp colour there is little range left for contrast.
  - This is the part that looks least like the real animal.
- **Pocillopora** reads as a Y frag with four blunt, paler, knobbly tips and a mottled, dotted
  surface. It is better than the smooth blob before, but it is not yet the crisp, regular
  verrucae texture of a photograph. At this size the frag is only about 10 px wide, and the
  verrucae read as mottling.
  - The lower Pocillopora is drawn over the rock face. It is dark and its texture is noisy.
- **The bed's top** is one smooth surface from the front glass to the back wall, with the rocks'
  soft shadows and fine grain. The front cut of the bed still shows the cells' height steps as
  trapezoid bumps. That edge is the bed's cut, not its top, and it was not part of this task.
