# Completing stage 2: design

Date: 2026-12-06. Brainstormed with the owner after Plan C2. It is one design and becomes one
plan, built as one piece. It starts from `docs/handoff-2026-12-06-after-c2.md`. The master
spec is `docs/superpowers/specs/2026-12-02-reef-rs-design.md` ("the spec" below); where this
document differs from it, this document is newer and the spec is brought into line as part of
the work.

Marks: **(owner)** was said or chosen by the owner in this round. **(author's call)** was
filled in by the author and the owner has not ruled on it.

## 1. Why

The owner used the deployed app and found that "especially visually and in user experience"
it "does not yet even remotely meet my expectations". What fell short, in the owner's words
and choices:

- The picture is "way too pixelated": rock and sand are drawn as 6 mm blocks (12 screen
  pixels each on the owner's screen). The simulation's cell size is fine; the picture must
  not show it.
- The tank has no depth, and the rock must "look like it has a shape", not like "a 2D-standee
  in a 3D-room".
- Placing a coral failed: the owner expected plain drag and drop, did not find how to place,
  and the frag was too small. A bought frag is about 5 cm.
- At midnight the picture is black; something should be visible, "although dark".
- The coloured bar above the tank (the lamp) was not recognisable as anything.

Besides the look, stage 2 still had open decisions and runs. The owner settled the decisions
in this round and wants everything finished together.

## 2. Goals, non-goals, anti-goals

**Goals**

1. A tank picture at 1.5 mm grain in which rock, sand and corals are rounded, shaded bodies in
   a tank with depth, lit by the simulated light as today.
2. Placing a coral by dragging its shop card into the tank; removing a coral and cutting a
   xenia stalk in the browser.
3. A three-dimensional current. A xenia that behaves and looks like the real animal. Shop
   frags of 5 cm. The open parameter decisions applied.
4. The closing of stage 2: run-in gate re-passed, both species hatched in full and their
   stocks installed, one long check, the stage 2 gates and report, a first release.

**Non-goals**

- Placing on a phone (owner). The page must still load and show the tank on a phone.
- Drawing the pumps (owner).
- A real fluid computation; stalk cells that move in the simulation (owner chose against both).
- A view into the sand (owner: "i dont need the ant-farm effect"). Sand-dwelling animals
  come in a later stage; nothing is prepared for them beyond the one sand bed.
- Moving all dissolved matter along the current cell by cell. The open water stays one mixed
  pool (owner: "everything stays like it is"), with the corals' plumes of 4.5 laid over it.
- Changing the six menu buttons (owner: "the buttons were okay as they are").

**Anti-goals** (it has failed if any of these is true, even if everything works)

- The simulated colours are altered by day, or "improved". The owner: "they are fully
  simulated"; the only display change allowed is the night lift of section 5.6.
- A 6 mm block edge is visible anywhere in the tank picture.
- Anything in the picture moves with the pointer.
- Panels explain themselves in sentences (the owner's standing rule: no prose in menus).
- A normal test runs a tank day or more, or the normal suites exceed 8 minutes (`CLAUDE.md`).

## 3. Approaches

**How the picture is drawn.** The owner left this to the author ("whatever is most efficient
for your implementation process").

- *A. Keep the drawing pipeline, replace what it draws (chosen).* The page already computes
  each art pixel from the simulated light through the colour converter. That part stays. The
  stage before it changes: shapes come from the cells as rounded, shaded bodies. Cost per
  frame about as today; the colour modules and their tests carry over.
- *B. Shaders on the graphics card.* Faster and open to finer effects, but the colour
  pipeline is rewritten, its tests run only in a real browser, and its colours have to be
  matched to today's by eye. Rejected: the owner asked for other shapes, not other colours.
- *C. Drawing on the server.* Rejected: video to every viewer.

**The order of the work.**

- *A. Simulation first, picture after, closing runs last (chosen).* Xenia and the motes are
  drawn once, for their final form.
- *B. Picture first.* The owner would see the look earlier, but xenia and the motes would be
  drawn twice. Rejected on the owner's instruction to take the most efficient order.

The order is in section 8.

## 4. Simulation

### 4.1 A three-dimensional current

Decided by the owner on 2026-12-06 (spec 6.3); its open points were settled in this round.

- **Depth (owner).** About 8 coarse layers (chosen when the current was still to be computed
  daily; computing it once only makes this cheaper). They are slabs of the existing three layers
  **(author's call on the split)**: the front layer (30 % of the depth) is 3 slabs, the rock
  layer (50 %) 3 slabs, the back layer (20 %) 2 slabs. Length and height stay on the 6 mm
  environment grid. The reference tank is then 216 × 90 × 8 cells. Corals and films keep
  living in the three layers.
- **What is solid.** In the rock layer's slabs: the slice's rock and sand, the same in all
  three slabs. In the front layer's slabs: the front grid's solids. (As built: corals are
  not solid in the solve, which is made from rock and sand alone; cells corals fill count as
  still where the field is read.) The back layer's slabs hold water only. The glass
  and the floor are walls; the surface is a lid.
- **Detail (owner).** A smooth, steady pattern with direction, as today, in three
  dimensions. Not a fluid solver.
- **Method (author's call; the builder may replace it by another that has the properties
  below).** One scalar solve: the water moves as `u = f − ∇p` with `∇·u = 0`, where `f` is a
  set push and `p` is solved for (`∇²p = ∇·f`, no flow through solids). The wavemaker is a
  push along the tank's length in the upper fifth of the water, the same in all slabs, so the
  water runs along the surface, down the far side and back along the bottom and through and
  around the rock (today's roll). The return pump is a source and the overflow a sink, both
  in the back layer at today's length and height. The two parts are scaled to `return_flow`
  and `mean_flow` over all water cells as today, and summed.
- **Properties any method must have.** No water is created or lost in any cell. Nothing
  passes solids, glass or lid. A hole through the rock carries water, and water also goes
  round the rock through the front and back layers. A closed pocket is nearly still. The
  field is the same on every run and thread count.
- **When: once per aquarium (owner, 2026-12-06: "it would be enough if the current is
  calculated exactly once, for each cell"; this replaces "once a tank day").** The field is
  computed when the aquarium is created, from rock and sand alone (the slice's and the front
  bed's), and never again. Corals are not part of it. It is saved with the tank.
  - A cell a coral fills is still for as long as it is filled; when the coral goes, the cell
    has its computed current again. Skeleton that has become rock stays still.
  - Of the four rockscapes offered for a new aquarium only the chosen one gets a field.
  - `reef migrate` computes it once for a format 7 tank. The hatchery computes its side
    world's field once per hatch, not per network or generation.
  - The day's-end refresh, its event and the stale mark go.
- **Time.** No tight limit, since it runs once: at most 2 minutes for the reference tank in
  release on the desktop **(author's call)**, shown as part of creating the aquarium. Today's
  flat computation takes 1.0 s (measured on 2026-12-06 with
  `long_flow_of_the_reference_tank_is_timed`). The slabs are 6 mm by several centimetres,
  which plain point-by-point relaxation handles badly; the solver is the builder's choice.
  Tests on tiny worlds must stay in milliseconds.
- **Who uses it, and how** (replacing spec 6.3's rules for the flat field):
  - A rock or sand face inside the slice: the mean speed of its open neighbours, averaged
    over the rock layer's slabs.
  - A rock cell's front and back face: the speed of the water in the nearest front slab and
    the nearest back slab at that place. This replaces the one set boundary layer
    (`bl_front`).
  - The front layer's sand tops and corals: the speed in the front slabs at their place
    (mean of the three). This replaces "the fastest of the row". (As built: a sand top takes
    the mean of its open neighbours, and a front coral patch the largest among its cell and
    the four neighbours, as in the rock layer; master spec 6.3.)
  - A rock-layer coral patch: the largest speed among its cell and the four neighbours, over
    the rock slabs (filled cells count as still). Placement fit, the brain's flow input and the colony's current follow the
    same places.
  - Particles land by the speed at the landing place, as today.
  - A drifting xenia piece (4.2) and the view's motes (5.5) follow the vectors.
- **The open water stays one mixed pool (owner).** What corals give off and take up is laid
  over it as plumes (4.5).
- **Re-fit.** The field changes what every surface meets, so the run-in gate and the dose
  test are run once after it (the spec's re-fit rule: if they fail, the two nitrifier rates
  are calibrated, at most three runs, with a changelog entry).

### 4.2 Xenia like the real animal

Decided by the owner; noted in the spec's section 6.5 on 2026-12-06.

- **Attachment (owner).** Any rock surface: tops, walls, overhangs. In the front layer also
  in front of rock, as today. Not on sand **(author's call: the real animal holds on hard
  ground)**.
- **Stalks (owner: the grown shape is real, the swaying is in the view).** A stalk is a path
  of fine cells, three wide as today, from a foot on the rock. It grows at its far end: the
  first steps go straight out of the surface it stands on, then it turns toward the brighter
  side, as a stony tip steers, by at most a set angle per step **(author's call; the stony
  steering code is the model)**. It shrinks from the far end. Its cells do not move. The
  crown of polyps sits at the far end; polyps, pulsing and stirring stay as they are.
- **Creeping (owner).** A well-fed colony puts out a new stalk at the nearest free foot along
  the rock surface, in every direction, round corners and onto walls and overhangs, within
  `spread_cells` measured along the surface. A colony whose stalks are no longer joined
  splits (the existing split rule, by distance along the surface).
- **Letting pieces go (owner).** Rule **(author's call)**: when a well-fed colony wants a new
  stalk and finds no free foot within reach, then with a set chance per day one of its outer
  stalks lets go. The piece becomes a colony of its own that holds no cells: it keeps its
  tissue, symbionts and reserve, is carried by the current as one point, with its polyps in
  (no pulsing, no catching). It may pass through all eight slabs. In the rock
  layer's slabs it can attach to rock of the slice; in the front layer's slabs to front rock
  or in front of rock; in the back layer's slabs nowhere. While it touches such rock with
  room for its foot it attaches with a set chance per tank hour, as a stalk of its size; the
  chance is fitted so that a piece usually drifts for hours, not seconds. A piece that
  reaches the overflow leaves the tank, booked as exported like a removed coral. A piece not
  attached after two tank days dies, and its matter goes to the water as on any coral death. Growth and letting go are
  physiology, not outputs of the network (spec 6.5).
- **Dissolved organic carbon (owner).** Xenia takes up the water's labile dissolved organic
  matter (`DomLC`, with its `DomLN` and `DomLP`) through its tissue and crown, as a reaction
  whose books close: the carbon into the reserve, nitrogen and phosphorus toward its needs.
  The rate is set so that in the tank's usual water the carbon taken up dissolved is about
  15 times the carbon caught as particles (Bednarz et al. 2012). The builder opens the paper
  and uses its measured rate if it gives one; the value and source go into the species file
  and `docs/params-changelog.md`. Pocillopora takes none **(author's call, for want of a
  source)**. Xenia's feeding and upkeep numbers are re-fitted where its budget no longer
  closes sensibly, each change recorded.
- **Cutting a stalk.** A new key holder command takes one stalk out of a colony; its matter
  leaves the tank as with `RemoveCoral`. Cutting the last stalk removes the colony.
- **Books.** `World::inventory` must stay closed through creeping, letting go, drifting,
  attaching, dying adrift, cutting and the new uptake (the 30-day conservation gate).

### 4.3 Shop frags of 5 cm

- **(owner)** A frag from the shop is a small grown coral, about 5 cm, set directly on the
  rock, no plug. Pocillopora: a piece about 5 cm high with a few branches. Xenia: a cluster
  of several stalks of 4 to 5 cm. Recruits the corals produce themselves stay as small as
  today.
- **Shape (author's call).** Pocillopora: the frag's branches are laid out by the species'
  own growth geometry (branch radius, forking angle and distance), without steering, from one
  upright tip until the highest tip is 5 cm above the foot; its tips are live. Xenia: three
  stalks on neighbouring feet, the tallest 5 cm. The shape is the same for the same place.
  Every cell must be open water and the frag must stand, else the place is refused.
- **Matter.** As a frag is filled today, cell by cell (tissue, symbionts, the starting
  reserve, the skeleton that fills its cells), booked as imported.
- **Who uses it.** `AddCoral`, the fit and the count of suitable places, the hatchery's
  placing and `tools/place-frags` use the shop frag **(author's call: the stock is hatched
  as it is sold)**. `breed::settle` keeps the small shape.

### 4.4 Parameters (owner, unless marked)

- Pocillopora's `maint_host` stays 0.045. The spec and changelog record the confirmation.
- The feeding share is 0.3: the default of `equipment.feed_share_per_day` changes, and the
  migration sets it in tanks that still hold 0.02 **(author's call on the migration)**.
- Phosphate: the corals' need is lowered so that growth is close to full at 0.3 µmol/L, the
  tank's water stays as it is. Marked as the author's call until Godinot et al. 2009 is
  read. Found while preparing this: lowering the half-saturation `k_po4` (0.1 µmol/L) alone
  gains at most about 1.7 times, because uptake is nearly proportional to the concentration
  at these levels. The builder therefore fits whichever of `k_po4`, the reach of the
  uptake, and the phosphorus a coral needs per carbon it grows is best supported by an
  opened source, to this target **(author's call)**: at 0.3 µmol/L phosphate, with light and
  food ample, growth is at least 80 % of growth at 2 µmol/L. Each change goes into the
  changelog with its source or "assumption".
- The films' nitrate cycling (a third of the tank's nitrate a day, nitrite 0.5 to 0.7
  µmol/L) stays, and the stage 2 report names it as an assumption without a source.

### 4.5 Plumes from corals

**(owner, 2026-12-06: "coral would indeed be a plume which affects other organisms. This is
needed, but computing it once a day when corals exist would be enough.")**

- **What it is.** Water that has passed a coral differs from the tank's mixed water: it holds
  more of what the coral gives off and less of what it takes up. Organisms downstream meet
  that water. The pool and its books stay as they are; the plume is a difference laid over
  the pool's value at each place.
- **When.** At the end of every tank day in which living corals exist, once. The result
  holds for the next day. Without corals nothing is computed and nothing changes.
- **How it is worked out (author's call; the method is the builder's).** From the aquarium's
  fixed current and a set small spreading, the footprint of each colony is found: how much
  of what it releases passes each other place, compared with the same amount mixed evenly
  into the tank. Following seeded tracer points from each colony through the field, as the
  view's motes go, is one way. Each colony's footprint is weighted by what that colony gave
  off and took up on average over the day just ended, per substance, and the footprints are
  added up to one difference per substance and place.
- **Which substances (author's call).** Everything dissolved that a coral exchanges with the
  water: oxygen, inorganic carbon and alkalinity (so pH), calcium, ammonia, nitrate,
  phosphate, and the dissolved organic matter (mucus; and xenia's uptake of it).
- **Who meets it (author's call).** Other corals' patches and the films on rock and sand
  surfaces, at their place: each sees the pool's value plus the difference there, never
  below zero. A colony does not meet its own plume (its boundary layer already stands for
  its own nearness). Later animals are to use the same field.
- **Books.** Everything taken up or given off is still booked against the pool, so the
  inventory closes as before.
- **Not in the hatchery (owner: "also in the hatchery its not needed").** The hatchery's side
  world runs without plumes: its corals meet the pool's values only. A world carries a switch
  for it, on for aquariums and off for side worlds.
- **Time (author's call).** At most 1 s for the reference tank with 50 colonies, in release on
  the desktop. The same result on every run and thread count.
- **The picture** shows nothing of it.
- The run-in gate is not touched by it (no corals). The hatch runs without it, the long check
  with it; the report says whether the hatched stocks hold up under plumes.

### 4.6 Save format and migration

Format 8. `reef migrate` takes a format 7 tank to it: each xenia stalk becomes a straight
upright path with the same cells; the saved flat speeds are dropped and the field is computed;
the feeding share as in 4.4; the plume differences start at zero. The migrated reference tank passes the "migration settled" gate.

## 5. The picture

One art pixel stays 1.5 mm; the tank's height stays 360 art pixels. The picture keeps the
drawing order, the light on the wire, the converter, the film tint and the fluorescence. All
that follows changes shapes and surroundings only.

### 5.1 The tank has depth

- The front glass is the picture's frame. Behind it the tank is a box seen from the front
  with the eye at about a third of the height from the top: the back wall is drawn smaller
  (about 0.86 of the frame), with side glass, the water surface seen from below as a light
  band at the top, and the floor running back. **(owner: "tank with depth looks pretty ok")**
- Each thing is drawn at the size of its depth: the rock layer at the middle of its 30 to
  80 % of the depth, the front layer in front of it. One module owns this mapping in both
  directions; everything that turns a pointer place into a cell (placing, the Lens, the
  inspector, the hover readout) goes through it.
- Toward the back, things take on a little of the colour of the water behind them
  **(author's call: a haze made from the back pane's simulated colour, not a set colour)**.
- Nothing moves with the pointer. **(owner)**
- Faint light shafts from the lamp, their strength following the lamp's level, none when it
  is off **(author's call; they were in the mock-up the owner accepted, and they are picture
  only)**.

### 5.2 Rock

**(owner: "rounded, with shape is right"; "the simulation keeps its 6 mm cells, and the view
draws a rounded outline and a surface texture from them at 1.5 mm grain - exactly")**

- The outline is the cell mask smoothed, so the drawn edge differs from the true cell edge
  by at most half a cell (3 mm). No stair of cells remains.
- The rock is shaded as one body: a height is worked out from the mask (thick parts bulge
  toward the viewer, edges fall away, holes are open and show what is behind), a seeded
  roughness is added, and each art pixel is lit by the light the simulation gives its cell,
  times a factor from the way its surface faces the lamp. Light and film tint are taken
  smoothly between neighbouring cells so no cell border shows. The factor averages 1 over a
  rock, so the rock's brightness and colour stay the simulation's.
- It is worked out when the rock changes, not every frame.
- It works for any rockscape the generator makes and for skeleton that has become rock.

### 5.3 Sand

**(owner: "yes, pretty much that, although i dont need the ant-farm effect")**

- One bed. Its height in each column is the simulation's (the front bed's height equals the
  slice's sand height, spec section 5). Its top is seen from slightly above and runs from the
  front glass back to the back wall, with the bed's ups and downs through the whole depth; at
  the front glass it is cut and shows a plain face of sand, a few centimetres high, with
  grain and nothing inside.
- The rock stands sunk into the bed at its depth; front corals stand on the top in front of
  it.
- The sand is lit as today (the front bed's light for the cut and the front of the top, the
  slice's sand cells with their films for the strip at the rock's depth).
- The back layer's floor is bare in the simulation; the picture draws sand to the back wall
  all the same **(author's call, told to the owner and not objected to)**.

### 5.4 Corals

**(owner, of stony corals drawn from cells with a foot: "yes, that way is right")**

- A stony coral is drawn from its 3 mm cells as the rock is: outline smoothed, shaded as
  branches by the same light. Its colour comes from its patches as today (host pigment over
  skeleton, symbiont cover), taken smoothly along the colony; a dead colony is bare skeleton.
- A thin crust of tissue colour is drawn over the rock around where the colony touches it, so
  the coral joins the rock (picture only).
- Polyps stay small sprites on the patches, moved by the simulation as today. Fluorescence
  stays, on living tissue **(author's call: the glow masks of the removed tissue tiles are
  replaced by the tissue itself, patterned like corallites)**.
- Xenia: its stalks are drawn from their cells in the same style. The view leans each stalk
  with the simulated current at its colony and lets it droop while its polyps are in; the
  crowns stay pulsing sprites driven by the simulated pulse. A piece adrift is drawn as a
  small closed xenia at its place and depth. **(author's call on the details)**
- Sprites no longer used (the Pocillopora tissue, tip and skeleton tiles and their glow
  masks) are removed from `assets/` and the client, and the count the server asserts is
  updated.

### 5.5 Motes

**(owner: follow the 3D current)** Each mote follows the day's field through all eight slabs:
it passes in front of and behind the rock, is drawn smaller and hazier toward the back, and
is carried out of holes. A small random wobble, growing with the speed, keeps none on a
closed loop. No limited life. The wire carries the field's three components per cell and
slab, sent once to each viewer, and which cells corals fill as today's shapes show.

### 5.6 Light

**(owner: colours stay simulated; "the extent of what i would change is to lighten up the
browser picture to see something at night"; "the lifted night is right")**

- By day and at dusk the picture is as simulated, as today.
- As the lamp's light falls below a set level, the view adds an even, faint, blue-grey light
  of its own and takes most of the strength out of the colours. At new moon this floor alone
  shows the tank: shapes readable, lit sand at about a tenth of full brightness, nothing
  bright. Moonlight adds to the floor, so a full moon is visibly lighter than a new moon.
  The change with falling light is gradual.
- The lift is picture only. The spec's "no automatic exposure, so night is dark" (section 10)
  is replaced by this.
- Moonlight arrives as light bytes of at most about 5 of 255, which shows as bands. The light
  picture gets a gain per picture so a dim picture uses the whole byte range **(author's
  call)**.

### 5.7 Lamp, cabinet, room

**(owner: yes to a drawn fixture with one mixed glow)**

- The lamp is a fixture hanging a little above the water: a dark housing seen from the front
  whose underside glows in the mixed colour of the channels at their levels, dark when off.
- The single channel colours leave the tank picture; in the Controls panel each lamp
  channel's row shows its colour.
- The tank has a glass rim and stands on a plainly drawn cabinet in a dark room.

### 5.8 Zoom and moving

- The mouse wheel zooms in whole steps, 1 to 6 times the fitted size, about the pointer.
  Dragging moves the view along and, when zoomed, up and down.
- The slow drift along a tank wider than the screen stays at the fitted size and is held
  while zoomed, placing or looking through the Lens **(author's call: the owner did not ask
  to change it)**.

## 6. Using the page

### 6.1 Placing a coral (owner: "your proposal sounds solid")

1. With the key, pressing anywhere on a species card and dragging starts placing.
2. The shop slides away. The frag hangs on the pointer at its true size.
3. Over the tank the frag snaps to the nearest place where it can stand, within about 3 cm,
   and is shown there as it would look placed. Where it cannot stand it is grey.
4. A short line beside it gives the verdict in a few words (for example "light good, current
   weak"), from the server's fit.
5. Letting go places it. Letting go outside the tank, or pressing Escape, cancels.

Which layer **(author's call)**: the frag goes where it is seen. With the pointer over the
sand bed's top it stands on the front bed; over the rock's drawn face it stands in the front
layer in front of the rock; over open water or at the rock's outline it stands in the rock
layer on the rock. The snap looks only in that layer. Clicking to select, remove or cut
(6.2) picks what is drawn on top at the pointer.

The fit answer gains the snapped place and the frag's cells there, so the page draws exactly
what the simulation would set. "Take a frag", the tap-then-tap way and the text ghost go.
Desktop only.

### 6.2 Removing and cutting (owner: "Remove, and cut xenia back")

Clicking a coral in the tank selects it and, with the key, offers "Remove" at once; clicking
a xenia stalk offers "Cut stalk" as well. Each asks once for confirmation. The existing
colony view in the inspector stays.

### 6.3 Panels

- The six buttons stay as they are (owner).
- The explanatory sentences still in Controls, Readouts, Lens and Species go: labels and
  values only (the owner's standing rule; the newer panels were already cut down).
  Confirmations before destructive actions may say what happens.

### 6.4 Server behaviour

- Restoring an archived aquarium keeps its equipment exactly as saved, feeder times and
  automatic water changes included (owner). Loading an uploaded file stays as it is
  **(author's call: the owner was asked about restoring only)**.
- A new aquarium asked for during a fast forward is refused like other commands (409)
  **(author's call)**.
- The wire protocol becomes version 6 (the field in three dimensions, stalk paths, pieces
  adrift, the light gain, the fit's new fields, the cut command).

## 7. Constraints

- `CLAUDE.md`: release builds only; the two normal suites together under 8 minutes; normal
  tests are unit tests on tiny worlds for a few steps; nothing over a tank day in the normal
  suite; long runs once, at the end, only where needed.
- Same world from the same seed on any thread count (`gate_repeatable`).
- The books close (`gate_conservation_30_days`).
- Step time stays about 8 ms on the reference tank; the current is paid once, at creation.
- The page stays plain modules without a build step; the pure ones are tested under Node as
  today; the four browser tests are brought up to the new markup.
- Every changed parameter gets a `docs/params-changelog.md` entry with its source or
  "assumption".

## 8. Order of the work

1. Parameters and small server changes (4.4, 6.4).
2. The current (4.1).
3. Xenia (4.2), the shop frags (4.3) and the plumes (4.5); format 8 and migration (4.6).
4. The wire, version 6.
5. The picture (section 5).
6. Placing, removing, cutting, panels (section 6).
7. The closing runs, each once, in this order. Until here nothing longer than a tank day is
   run (`CLAUDE.md`): the fits of 4.2 and 4.4 are first made by calculation and by unit tests
   on tiny worlds. **(author's call for all of the following)** Once everything is built, a
   fit that can only be judged over days is judged in these runs. A run that shows a fault
   (below) is fixed and repeated, at most twice per run; if it still fails, the builder stops
   and reports to the owner before the release.
   - the run-in gate and the dose test (re-fit if needed);
   - the full hatch of both species (50 generations, 32 networks, 10 days) and the stocks
     into the program;
   - one long check of 100 tank days with both species stocked (`docs/gates-stage2.md`, "The
     check: a grown xenia"), which also shows what a Pocillopora that catches ten times as
     much does to the tank's particles and drifting cells, and whether xenia overgrows. It
     passes when: both species are alive and larger than they were set (Pocillopora has
     advanced tips, xenia has gained stalks); the books close; ammonia and nitrite stay
     within the run-in gate's bounds; xenia holds less than half of the rock's free
     surface. Xenia spreading and letting pieces go must have happened at least once, or
     the report says why not;
   - the stage 2 gates and the report (`docs/stage2-report.md`), naming every assumption
     without a source.
8. The release (owner: "Release, then you update the server"). The owner's live aquarium is
   format 7 and is migrated in place **(author's call)**: the commands given to the owner
   copy the data directory aside first, run `reef migrate`, and say how to go back. Corals
   already in a migrated tank keep their size. Tag `v0.2.0`; check that the
   release workflow and `install.sh`'s download work; if the static build's step time is
   more than a tenth slower than the normal one, build against an old glibc. The owner gets
   the commands for the server, where `sudo` needs their password.

## 9. Left to the builder

- The solver for the current, and the method itself within the properties of 4.1.
- The chance per hour at which a drifting piece attaches (4.2).
- The numbers marked as set in 4.2 (steering angle, chance of letting go) and the fits of
  4.2 and 4.4, each recorded.
- How the height of rock and coral bodies is worked out from their masks, the roughness, and
  the exact strength of shading, haze, shafts and night floor, within section 5 and the
  mock-ups the owner accepted (`docs/art/ui/mockups-2026-12-06/`, each a page to open in a
  browser: `corals-grown-v2.html` for rock, sand, depth and corals; `night-light.html` for the
  night).
  The mock-ups' colours are placeholders and their coral shapes are crude; only grain,
  shaping, depth, sand and the night's darkness are to be taken from them.
- The drawing of the lamp fixture, the rim and the cabinet.
- The wire's byte layouts.

## 10. Not decided here

- The hatch's finding that half pulsing scored above full pulsing, and that the touch reflex
  weakens while a touch costs nothing (until stage 3): the full hatch will show more; the
  report states what it finds.
- The points known and left from C2's review (handoff after C2) stay as they are, except the
  two taken up in 6.4.
