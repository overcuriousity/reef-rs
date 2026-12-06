# Stage 2 Plan C1: corals in the view (design)

Written 2026-12-06. **Approved by the owner on 2026-12-06**, with the eight author's calls listed at
its end. Nothing of it is built; the next step is the plan.

Plan C is three projects, in this order (the owner agreed to the split on 2026-12-06):

1. **C1, this document:** the two corals are seen in the browser, lit and moved by the simulation,
   and can be inspected and read about.
2. **C2, the keeper's app:** no-tank state, new tank, run-in, shop and stocking, equipment panel,
   fast forward, archive, export and import. Own design round; the owner's four open points belong
   to it.
3. **C3:** the stage 2 gates and report (master plan, Task 19).

## Intent

A viewer who opens the page sees the corals that live in the tank as the simulation has them:
their shape, their colour under the tank's light, polyps out or in, xenia pulsing, everything
leaning in the current. Today nothing about corals reaches the browser, and none of the stage 2
art is used. C1 comes first because the shop and stocking of C2 need corals that can be drawn.

## Goals

- Every colony is drawn where it stands, in both layers, from the simulation's cells.
- Colour comes from the light at each coral face and from the patch's symbionts; a bleached
  coral is white because its symbionts are gone.
- Polyp extension, pulsing, lean, flutter and motes follow the simulation (spec 10, "Motion").
- The green form of Pocillopora glows by the light its pigment absorbs.
- Clicking a coral opens the inspector for its patch and its colony.
- A species sheet per coral, generated from the species' definition, with each need checked
  against the tank now and, for a named place, against that place.
- The art of commit "Kimi: stage 2 art" is reviewed against the brief, in the running view.

## Non-goals

- Stocking, removing or disturbing corals from the browser, the shop, moonlight and schedule
  controls: C2. C1 puts corals into a tank by the existing command (`POST /api/command`,
  `AddCoral`) or by `tools/place-frags`.
- Fish, snails, copepods; history of coral values; the detail-size sprites in the tank view.
- Changing any rule or number of the simulation.

## Anti-goals

- Motion or colour the view invents (spec 10: not negotiable). No lean without current, no glow
  without absorbed light, no mote where the water holds nothing, no health flag that paints a
  coral.
- Viewers slowing the simulation (spec 9).
- A view that acts back on the simulation.

## Constraints

- Spec sections 9 and 10; master plan Tasks 15 to 18; the art brief's "How the program uses coral
  art". Where the master plan and the spec differ, the spec holds: the coral pictures come with
  **protocol 4** (protocol 3 is in use for the cell size).
- `CLAUDE.md`: normal tests are unit tests on tiny worlds, release builds, both suites under
  8 minutes. Browser tests stay `#[ignore]`d.
- The client has no build step: plain JS modules embedded with `include_dir`. It stays so.
- One art pixel is 1.5 mm: a coral cell is 2 × 2 px, an environment cell 4 × 4 px at base size.

## Approaches

1. **The server sends the corals' state, the browser draws them from sprites treated as
   material.** Chosen. It is what spec 9 and 10 and the master plan already decide: state not
   video, colour from the light, motion in the browser.
2. The server renders coral pixels and sends a picture. Dropped: it is video (spec 9), costs the
   server per screen shape, and cannot animate at the screen's frame rate.
3. Sprites as finished pixels, tinted by a brightness. Dropped: colour would not come from the
   spectrum, and fluorescence could not be worked out from absorbed light.

## Design

### Stream, protocol 4

- `hello` gains `species: [{name, latin, plan, forms: [{name, pigments}]}]` and the symbionts'
  full density (`sym_c_m2_max`) per species. A protocol 3 client is refused with the existing
  version message.
- **Coral shapes** (binary, tag 3), sent to a new viewer, at once after a colony's shape changes
  (growth, death, a frag added or removed) and when the step goes back (rollback). Per coral
  cell: `x, y: u16` (fine cells), `layer: u8`, colony index `u16`, flags `u8` (patch, soft, tip,
  dead). Per xenia stalk: `x, base_y, height, polyps`. Per tip its direction, for the 45° caps.
- **Coral state** (binary, tag 4), in the order of the shapes' patches: `ext: u8`, `pulse: u8`,
  `sym: u8` (255 = full density), the host's carbon per area as a byte (the pigments' absorption
  depends on it), and the 16 bands of the light on the patch's face (`World::face_light`, scaled
  as the light picture). Sent with every live frame in which any byte changed, so a polyp that
  draws in is seen within a step; during a fast forward at the pictures' rhythm.
  **(author's call: a picture only every 60 steps would show a withdrawal up to ten minutes late)**
- **Frame text** gains `colonies: [{id, species, form, layer, cells, alive, flow: [vx, vy]}]` (the
  current at the colony's place) and, in `readings`, the water's particle and drifting-cell
  carbon, `omega_arag` and `moon_lit`.
- **Flow picture** (binary, tag 5), sent after each flow refresh (once a tank day) and to a new
  viewer: the current of the rock layer's open water per environment cell, two signed bytes.
- **The current's direction.** The simulation keeps only the speed today; the flow solver's
  vectors are thrown away. C1 keeps them in the world beside the speed: filled at every flow
  refresh and after loading, not saved (the file format does not change), read by nothing in the
  simulation. The front layer has no flow field: its corals and motes lean and drift with the
  rock layer's fastest open water of their row, speed and direction, as the simulation's rule
  for the front layer says. **(author's call)**
- **The ground can change.** Dead skeleton becomes rock at a day's end, and a rollback can undo
  it, but `hello` carries the cell kinds once. C1 sends the kinds as a picture of their own
  (tag 6) to a new viewer and whenever they change, before the films that are numbered by them;
  it carries the front layer's kinds too (front bed and front rock), on which front corals
  stand. The films of the front layer are not streamed in C1. **(author's call)**
- Each picture is built once per sending and shared by all viewers.

### Drawing

- Order (decided, D1): back of the tank, rock layer with its corals, front layer with its sand
  bed and corals. Within a layer: skeleton and tissue, then tips, then polyps and xenia crowns,
  which reach over neighbouring cells.
- The sprites of `assets/sprites/` at base size are embedded with the client. Each sprite's RGB is
  turned once into a reflectance over the 16 bands (a smooth spectrum that returns the sprite's
  own RGB under white light to 2 of 255) and lit by the face's light through the existing
  converter.
- Tissue: the form's tissue tile, repeated over the colony's cells without a visible grid.
  Its colour by `sym`: at full density the symbiont swatch's brown lies over the host colour; with
  fewer symbionts the brown thins and the bare skeleton tile shows through the tissue. Dead cells
  are the bare skeleton tile. The blend's constants are display constants, listed under "Display"
  in `docs/params-changelog.md`. **(author's call on the blend)**
- Xenia has no skeleton: where its symbionts are gone, plain white shows through the stalk tile.
  No new art.
- Polyps: per patch one polyp, its strip frame chosen by the eased `ext`. Xenia: stalk tile with
  base and top piece, a crown of `polyps` per stalk from the pulse strip; the bud strip when the
  polyps are in.
- **Xenia's beat.** The simulation holds how strongly a stalk pulses (0 to 1), not how often. The
  view beats at a rate proportional to it: full pulsing is 36 beats a minute (assumption: real
  pulsing xenia beat about 30 to 45 times a minute; recalled, no source opened), none is still.
  A display constant. **(author's call)**

### Motion

- Values from the stream are eased from the last state to the new one; sprite animation runs on
  the browser's clock at the screen's frame rate.
- Lean: from the current at the colony; the upright, slight or strong strip (mirrored for a
  current to the left); xenia stalks lean by shifting pixel rows sideways, more towards the top.
  Skeleton never moves.
- Flutter: a small share of the lean, quicker in faster water, none in still water, different
  for each polyp and stalk (a fixed pseudo-random phase per cell).
- Motes: their number per place by a fixed scale from the water's particles and drifting cells,
  with no floor; carried along the flow picture's current. The scale and the flutter's share are
  display constants.

### Fluorescence

Per patch the browser computes, with the species' pigments, what the simulation computes: the
light each pigment absorbs per band; emitted photons are absorbed photons times the quantum
yield, spread over the emission band and added to the reflected spectrum before the converter.
The glow layers are masks only.

- A pigment without a glow mask glows over the whole tissue tile. The species file gives the pink
  form a red fluorescent protein (yield 0.1) besides its non-glowing pocilloporin, and no pink
  mask was drawn (the brief told the artist the pink form has no glow, which was wrong). The view
  shows what the simulation holds. **(author's call)**
- A pigment's absorption is not taken out of the reflected light a second time: the sprite's
  colour already is the tissue with its pigments. **(author's call)**

### Inspector and species sheets

- `GET /api/colony/{id}`: species, form, stores (tissue, reserve, skeleton), symbionts, age,
  parent, cells, and the colony's mean inputs and outputs.
- `GET /api/cell` for a coral cell: the patch (light, extension, symbionts, stress, what the
  network senses and answers, `World::patch_view`) and its colony's id.
- `GET /api/species` and `GET /api/species/{name}`: the definition, the prose and origin, `needs`,
  and per need "met now" or "not met now" for the tank as a whole. Temperature, saturation and
  food are the tank's values. Light and current belong to a place: the need is met when at least
  one place where a frag can stand has enough of it (light: between the need and the stress
  light at the tank's own lamp at the brightest step of its day), and the sheet says how many
  such places there are. Space, tank length and companions (spec 10) have nothing to check
  against before animals exist and are left out. **(author's call)**
- The sheet's prose lives in `species/<name>/sheet.toml` beside the definition (the master plan's
  name for it). The builder writes it, each statement with its source or marked as recalled;
  the owner reads it before it ships.
- `GET /api/species/{name}/fit?layer&x&y`: whether a frag can stand there (`can_place`, with its
  reason) and how the place's noon light and current compare with the species' needs and stress
  light. This is the owner's decision of 2026-12-06 on the stress light: the sheet's figure keeps
  its stated conditions, and the fit is judged at the place. C1 shows it in the sheet when a
  place is clicked; C2's shop uses the same answer while a frag is dragged.
- All four are public and under the existing limit of questions per client.
- The menu gains "Species". The sheet shows the portrait and origin picture of `assets/shop/`.

### The art review

Before the drawing code: a check of the delivered files against the brief (sizes, seamless
repeat, anchor pixels, frame counts, neutral light). After the view draws corals: the brief's
Task 4, under the default lamp and under moonlight. Findings go to `docs/art/review/` as a list
for Kimi. The view must work with the art as it is.

### Tests

- Rust unit tests: the coral picture's bytes for a hand-made colony; the frame's colony rows;
  the fit at a place that is too dark, too bright, and not placeable; protocol 3 refused.
- Node unit tests: parsing, tiling, the reflectance conversion, frame choice by extension, lean
  and pulse, the mote count (none in clear water), fluorescence (never more emitted than
  absorbed; no blue light, no green glow).
- One ignored browser test: a tank with one frag of each species shows coral pixels at their
  cells.

## Left to the builder

- The exact byte layout and the split of the work into tasks.
- How the reflectance is derived from RGB, within the stated accuracy.
- Easing times, the flutter's share and pace, the mote scale, the tissue blend (all listed as
  display constants).
- Whether the pictures are sent whole or as differences.
- The look of the inspector and the sheet, within the style guide of `docs/art/ui/`.

## Calls made after the builder's check (2026-12-06), approved with the design

A reviewer read this document as a builder would. What it found, and what was settled here
without the owner (each marked "author's call" above):

1. The current's direction is kept beside the speed, unsaved.
2. Cell kinds are streamed as a picture, because dead skeleton becomes rock; the front layer's
   kinds are streamed, its films are not.
3. The pink form glows red over its whole tissue, as the species file has it.
4. "Met now" for light and current means: at least one standable place has it.
5. The builder writes the sheets' prose; the owner reads it.
6. Xenia beats up to 36 times a minute, in proportion to its pulsing.
7. Bleached xenia shows white.
8. Per-patch state travels with every live frame in which it changed.
