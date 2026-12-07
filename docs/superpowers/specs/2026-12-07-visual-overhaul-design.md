# Visual overhaul of rock, shadows, sand and layers: design

Date: 2026-12-07. Status: owner's answers in; for approval.

## 1. Why

The owner, looking at a run-in tank on day 3: "the visuals need an overhaul", for four things:

1. the rocks look unnatural, and "the rocks themselves dont have a beautiful 3D effect";
2. the shadows look weird;
3. the sand in the 3D view looks like a flat surface with a sprite at the front;
4. the layers overlay does not line up with the sand.

The target (owner): "similar like dave the diver, but more beautiful and detailed. in the end,
looking like a real tank represented as pixel art." That means detailed pixel art of a real reef
tank, not a cartoon and not a copy of any game's art.

## 2. What causes each problem today

- **Comb teeth under overhangs (1, 2).** `merge_fine` (`crates/reef-core/src/layout.rs`) turns
  the 3 mm layout into 6 mm cells. A cell that is exactly half solid becomes rock when
  `column + row` is even. A straight horizontal rock edge that lies on an odd fine row is
  exactly half solid along its whole length, so it becomes a checkerboard row. That is the row of
  `|||` teeth in the overlay and the dashed dark rows in the 3D view. The fault is in the
  simulated layout, not only in the picture.
- **Flat rock (1).** `scene.js` lights each rock pixel with the simulated light of its cells,
  sampled smoothly, times the body's shade with only its fine relief kept (`ROCK_DETAIL_CELLS`
  1.5). The header says "the body adds no tilt of its own". The height comes from a blurred mask
  plus value noise, so thick parts are one soft dome. There is no mid-scale form, no ambient
  occlusion in crevices, no self-shadow and no rim. The rock reads as a cut-out lit by its cells.
- **Shadows (2).** Under an overhang the sim's light drops by a whole cell from one row to the
  next, so the picture shows a hard band one cell high. There is also the contact shadow on the
  sand (`CONTACT_SHADOW` 0.45 within 10 px) around the rock. Neither looks like light occluded by
  a rounded body.
- **Sand (3).** The bed's top runs from the back wall to the glass, lit by smoothed column light,
  with grain only. At the glass it ends in the "cut", a plain vertical face of sand with grain
  (stage 2 spec 5.3). The top has no texture that shrinks with depth and no ripples. The step
  from top to cut has no edge. Together these read as a flat floor with a sprite in front.
- **Layer overlay (4).** `layerImage` (`client/js/layers.js`) puts every picture pixel on the
  rock layer's cell found by `unproject` at `DEPTH.rock`. The rock is drawn at that depth, so the
  rock lines up. The bed, though, is drawn from the back wall to the glass, and the cut at depth
  0, so the overlay's sand strip lands partway down the drawn bed. `cellUnder` (the hover and the
  inspector) has the same mismatch.

## 3. Goals, non-goals, anti-goals

Goals:

- Rock that reads as porous live rock with real form: rounded lumps, ridges, crevices, pits,
  overhangs that shade what is under them, and edges that turn away from the light.
- Shadows that read as light blocked by bodies: soft, deeper in crevices and under overhangs,
  with no cell steps and no checkerboards.
- A sand bed that reads as a bed seen through the front glass: a top that recedes, with ripples
  and grains that get finer toward the back, a visible lip where the top meets the glass, and a
  face against the glass that shows sand grains as a real tank does.
- The layer overlay, the hover readout and the inspector agree with what is drawn: a sand
  pixel shows a sand cell, a rock pixel a rock cell.
- Every new tank's rock comes without comb teeth.

Non-goals:

- WebGL or any GPU path (section 4, approach B, kept for later).
- Hand-made texture tiles for rock and sand (approach C, possible later on top of A).
- Changing the corals, the motes, the fish sprites, the box or the room, except where they sit
  on the new sand and rock (feet, seams).
- Rewriting saved tanks' layouts. Old tanks keep their comb in the simulation; the picture
  hides it (section 6.6).

Anti-goals: it would be a failure even if it ran, if:

- the picture shows light the simulation does not have: rock or sand brighter or more coloured
  overall than its cells' light and film give, or anything lit at night or with the lamp off;
- it invents life: no coralline, algae or colour patches the simulation does not hold;
- the sand face shows an ant farm: no burrows, tunnels or layers inside it (owner, stage 2 spec
  5.3);
- a cell edge, a tile repeat or a tiling seam shows;
- it looks like a recreation of a specific game's art;
- the page needs a build step or a dependency, or the frame rate falls noticeably.

## 4. Approaches

- **A. Rework the CPU pixel renderer (chosen by the owner).** Keep `scene.js`, `body.js`,
  `projection.js` and the art-pixel grid. Work out a richer shape once per change of the rock
  (height, normals, occlusion, self-shadow), give the sand a real surface and face, and draw the
  overlay per picture pixel at the depth of what is drawn there. Everything stays plain modules,
  pure where it is pure today, tested under Node. It costs per-pixel CPU work at `setKinds` and
  some per frame.
- **B. WebGL shaders (owner: "record B as an option in the spec for later").** Draw rock and sand
  from height and normal textures in fragment shaders: real-time key light, moving caustics, soft
  shadows, maybe a depth-of-field haze. It could look the best and frees the CPU. It means
  rewriting the scene's drawing, a second path for browsers without WebGL, and losing most of the
  scene's pure tests. The shape data A works out (height, normals, occlusion) is what B's
  textures would hold, so A's work carries over if B is taken up later.
- **C. Hand-made texture tiles**, applied through the rock mask and the bed. This gives the most
  authored detail, but it needs art, and it can look tiled on large rocks. It can be added on top
  of A later as a detail layer.

## 5. Constraints

- The stage 2 picture rules hold: one art pixel is 1.5 mm, the light on the wire and the
  converter (`colour.js`), the film tint, the fluorescence, the drawing order, depth and haze
  (`projection.js`), and nothing moves with the pointer.
- **The light rule, kept in this form:** every shape factor the picture applies to a surface
  averages 1 over a neighbourhood a few cells wide, so the simulated brightness and colour of
  rock and sand survive at the scale of cells. The form only spreads that light within a cell or
  two. Within that window the factor may be strongly directional: lit tops, dark undersides,
  dark crevices. This is the stage 2 spec 5.2 rule ("the factor averages 1 over a rock")
  narrowed to a local window, so that the sim's own large-scale shading (its face shares) is not
  counted twice. At night and with the lamp off everything stays as dark as today.
- Shape work happens in `setKinds` (when the rock changes), not per frame. Per frame, the paint
  may cost at most about 25 % more than today on the reference tank. Measure before and after.
- Plain ES modules, no build step, no new dependencies. Pure modules stay pure and get Node unit
  tests (`crates/reef/client-tests/*.test.mjs`). The browser tests are brought up to date.
- `CLAUDE.md`: release builds, both suites together under 8 minutes, only unit tests on tiny
  inputs. The layout change needs no multi-day run, since it changes no dynamics (section 6.6).
- Every changed or new display constant goes in `palette.js` with its source, "display choice"
  or "assumption", as today.

## 6. The design (approach A)

### 6.1 Rock shape (`body.js`)

- **Height.** Build the height from a distance transform of the smoothed mask (the distance to
  the outline in cells, eased so it rises steeply at the edge and flattens inside), not from a
  twice-blurred mask. Add multi-scale, domain-warped value noise for mid-scale lumps and ridges
  (a few cells) and fine relief (under a cell). Thin parts are thin, thick parts bulge, and a
  big rock has several lumps instead of one dome.
- **Pits.** Seeded pores: small depressions of 1 to 4 art pixels, denser on flatter areas. Live
  rock is porous.
- **Normals** from the height with the existing `RELIEF` scale (tunable).
- **Shape factors**, each a per-pixel array, computed once:
  - *Key light:* Lambert against a fixed key from above and a little from the front and left,
    plus a soft wrap so faces turned away are not black.
  - *Ambient occlusion:* horizon-based, from the height field over a few directions and a radius
    of about 1 to 2 cells, so crevices, pits and the root of every lump are darker.
  - *Self-shadow:* a short march over the height field toward the key, soft-edged, so a lump
    shades the face below it.
  - *Rim:* the last pixels at the outline fall off, more on the side away from the key.
- **Combining.** Shade = key × AO × self-shadow × rim, then divided by its local mean over a
  window of `ROCK_SHADE_WINDOW` cells (about 3, display choice), so it averages 1 locally
  (section 5). The scene's rock colour stays "the simulated colour of the cell times the shade".
  `ROCK_DETAIL_CELLS` is replaced by this window.
- **Pixel-art finish.** The shade factor (not the final lit colour) is quantised into a small
  number of steps (`ROCK_STEPS`, about 6) with ordered (Bayer 4×4) dithering at the step edges,
  once in `setKinds` *(author's call: on the final lightness the steps would crawl as the lamp
  ramps, band the smooth cell light into contours and cost per frame)*. The converter's hue and
  chroma, and so colour and film tint, stay the simulation's. The same finish, with fewer steps, applies to
  the sand top. It can be turned off with one constant, to compare.
- Works for every layout the generator makes and for skeleton that has become rock, as today.

### 6.2 Shadows

- **Sim light without steps.** Where the rock layer's cell light falls by more than a set share
  between vertically neighbouring water or sand cells under rock (an overhang's edge), the
  picture takes that cell light with a wider, vertically stretched smoothing (about 1.5 cells),
  so the shadow under an overhang fades over a few art pixels instead of stepping. The light read
  by layers and the inspector is unchanged.
- **Cast shadow on the sand.** From the key direction (6.1) the rock's silhouette, pushed down
  and back onto the bed's top at the bed's depth, darkens the sand top softly (penumbra growing
  with distance from the rock). It replaces the ring-shaped contact shadow, which stays only as a
  narrow occlusion line right at the seam (`CONTACT_PX` about 4). It averages into the sand's
  shape factor so the sand's mean light stays the sim's (section 5). Where the sim already
  shades a bed column (rock above it), the picture adds no second darkening there.
- **Seam.** The existing sand-in-the-rock's-low-places blend (`sandOn`) stays, working on the new
  height.

### 6.3 Sand (`scene.js`)

- **Top.** The bed's top keeps the sim's heights per column and its light (stage 2 spec 5.3). It
  gains a surface: a seeded height of gentle ripples (crests mostly across the tank, slightly
  wavy) plus low mounds, laid out in tank coordinates and projected, so ripples and grains get
  smaller and closer toward the back. The surface is shaded with the same key light, normalised
  locally (section 5). The bed's slopes between columns are shaded too.
- **Grains.** Per art pixel, a seeded choice among a few sand tints, all variations of
  `REFLECTANCE.sand` (lighter and darker aragonite, an occasional darker grain and a rare shell
  fleck, a lightness change only, no new hues). Grain density and contrast fall off with depth
  through the projection (finer toward the back), and the haze does the rest.
- **The lip.** Where the top meets the front glass: one or two art pixels of highlight (light
  catching the grains at the glass edge) above a slightly darker line, and the top's front edge
  follows the bed's heights with the ripples, not a straight cut.
- **The face against the glass.** It stays without burrows or layers (owner: no ant farm). It
  shows sand pressed against glass: larger grains than the top (the glass is the closest thing
  to the eye), sparse darker and lighter grains, a slight darkening toward the bottom (less light
  reaches the lower bed), and a soft vertical variation so it is not a flat fill. It is lit by
  its row's front share as today.

### 6.4 Overlay, hover and inspector alignment (`layers.js`, `scene.js`)

- The scene exposes, per picture pixel, which tank cell of which layer it drew there
  (`Scene.cellAt(px, py)`, or arrays filled in `setKinds` and layout): the rock layer's cell for
  rock and water seen at the rock's depth; for the bed's top, the rock layer's top sand cell of
  the column found by unprojecting at that pixel's depth; for the face at the glass, the rock
  layer's sand cell of that column as many cells below the top as the pixel lies below the lip.
- `layerImage`, `cellUnder` (hover) and the inspector use that map instead of unprojecting at
  `DEPTH.rock`. Water pixels behind the rock and the box keep the veil without a colour, as now
  for empty cells.
- The face at the glass shows the rock layer's sand values, because the layers are the rock
  layer's. That is stated in the overlay's note, so it is not mistaken for the front layer.

### 6.5 Layout without comb teeth (`crates/reef-core/src/layout.rs`)

- In `merge_fine`, an exactly half-solid cell is no longer decided by `column + row` parity.
  Builder's call how, within these rules: deterministic, the same at both sizes
  (`the_same_seed_gives_the_same_rock_at_both_sizes`), no alternating pattern along a straight
  edge. For example, decide by the solid share of the cell with a one-fine-cell border around it,
  and break any remaining tie the same way along a whole run.
- New unit test: a straight horizontal rock edge on an odd fine row merges to a straight edge of
  cells, with no alternation. All existing layout tests still pass.

### 6.6 Saved tanks and seeds

- Layouts are saved with the tank, so existing tanks keep their comb teeth in the simulation. A
  migration that re-merges old layouts is not part of this work (it would move rock under living
  films and corals).
- **The picture hides them (owner: "yes hide them").** Before the rock body is built, a
  display-only repair fills checkerboard rows in the mask `body.js` draws from: a run of cells
  alternating rock and water along a straight edge is drawn as a straight edge. The cell light
  is taken smoothly across the repaired cells (6.2). The simulation, the overlay, the hover and
  the inspector keep the real cells.
- **Every seed's new layout changes (owner: "accept and update tests").** Tests whose
  expectations depend on a seed's exact layout are updated to the new layouts. The docs that
  record results from fixed seeds (gates, experiments, stage reports) get a note that those
  results belong to layouts made before this change. There is one merge, not a versioned one.

## 7. Order of the work

1. 6.5, the layout fix and its test, plus updating seed-dependent tests and the notes in the
   docs (6.6).
2. 6.4, alignment, with tests on the cell map. This also makes the overlay a check for the rest.
3. The display-only comb repair (6.6), then 6.1 and 6.2, rock shape and shadows, with tests that the shade averages 1 per window, and that
   the picture is black with no light.
4. 6.3, sand.
5. Before and after screenshots of the same seed (noon, dusk, night, and the layer view) through
   the browser tests, added to `docs/art/review/`, for the owner.
6. Frame-time measurement before and after (section 5 budget).

## 8. Left to the builder

- The exact noise functions, octaves, radii, step counts and constants, as display choices in
  `palette.js`, tuned by screenshot.
- How the cast shadow is computed (projected silhouette, or a march over the bed), within 6.2.
- The tie rule in 6.5, within its rules.
- Whether `Scene.cellAt` is a function or precomputed arrays.

## 9. Not decided here

- Approach B (WebGL) and approach C (texture tiles), for later.
- Moving caustics or animated light, which would be per-frame work; consider them with B.
