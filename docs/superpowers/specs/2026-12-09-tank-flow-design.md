# The tank's water flow, solved once a tank day (design, 2026-12-09)

## Intent

The owner sees particles gather in places a real tank would not put them. The water should
move as a real tank's water does, and what settles should settle where it would. Corals that
meet realistic water will be fed better as a side effect; that is welcome but not the aim. The
page's current layer should show the flow as vectors in three dimensions.

The owner's picture of a real tank: the return water comes in at the top and runs across the
upper part of the tank, down the far side to the bottom; a stream turbine there pushes the
water back the other way, so the water circles the rockscape. A detailed calculation once a
tank day is enough.

## What exists today

- `crates/reef-core/src/current.rs`: the current, in three dimensions on the environment grid
  (200 × 90 cells of 6 mm for the default tank) and 8 slabs through the depth (3 front, 3 rock,
  2 back). It is not a fluid solver: `u = k (f − grad p)`, a set push (the "wavemaker" pushes
  the top fifth of the water along the tank), a pressure solved so that no water is made or
  lost, and a factor `k` that lets narrow passages carry less. The return pump is a source and
  the overflow a sink in the last slab. Two motions are scaled to `physics.return_flow`
  (0.01 m/s) and `physics.mean_flow` (0.10 m/s) and added. No momentum: no wakes, no eddies, no
  real lee behind rock; it has closed loops the water only circles in (`motes.js` says so).
- It is computed once, when the tank is created (`World::create_with`), from rock and sand
  only, and saved in the tank file (`World.current`). Corals are not part of it: an
  environment cell where a coral takes 2 of its 4 fine cells counts as still for whoever reads
  it (`flow::Flow`, `coral::Occupancy::filled`). PR #24 added `coral.canopy_flow` (0.1) as a
  stopgap so coral cells deep in a colony do not meet flow 0.
- Readers: `flow::Flow::of_band` (a speed per cell of a layer for rock and sand exchange and
  settling), coral patches (`World::patch_envs`, fastest water at the cell or beside it), coral
  placement (`coral::place`), the page (`TAG_CURRENT`, 3 signed bytes per cell per slab, sent
  once since it never changes; `motes.js` carries motes with it; the "current" layer sends one
  speed byte per cell, `serve/inspect.rs`).
- Particles: the open water is one well-mixed box. Settling (`transport::landing_sites_open`):
  every upward-facing open rock or sand slot catches `v_settle / (1 + u / u_settle)` times its
  face area per step, `u` the speed above it (`organic.v_settle` 5e-5 m/s, `u_settle`
  0.05 m/s, both assumptions). Nothing is lifted again once settled. So deposits gather wherever
  the speed field is low, and today's field is low in unnatural places.

## Goals

1. A steady flow field from a real fluid solve (momentum, a turbulence closure, no-slip
   solids), computed once a tank day and whenever the tank is created or carried over, that
   shows what real tanks show: a jet along the surface, a downwelling on the far side, a
   return along the bottom driven by a turbine, wakes and eddies behind rock, true dead spots in
   corners and in the lee, slowed water inside coral colonies.
2. Corals take part: their cells slow the water (a porous drag), so a growing colony changes the
   flow around it from one day to the next. `coral.canopy_flow` and the "filled counts as still"
   rule go.
3. Particles settle and are lifted by the shear at the bed: they settle in the lee and in dead
   spots and are lifted where the water is strong. Settled particles can return to the water.
4. The page draws the flow as vectors in three dimensions in the current layer, and the motes
   follow the new field.
5. Every rate, speed and threshold has a source in `default.toml`, as everywhere.

## Non-goals

- Particles advected as a three-dimensional field in the open water. The open water stays one
  mixed box; where particles end up is decided at the bed by the shear (goal 3). (My call: the
  owner's complaint is where particles settle; a transported particle field would multiply the
  cost of every step.)
- A flow that changes within the day (pulsing wavemakers, night mode). One steady field a day.
- Dissolved substances carried by the field (plumes keep their own rule).
- The owner moving or buying pumps in the shop: a later step. The pumps are equipment with a
  place, a direction and a strength from the start, so it can come.

## Anti-goals

- A flow that looks plausible but leaves particles in the same odd places. The check (below)
  is about where particles settle, not only how the arrows look.
- A daily solve that stalls the live service or the page, or makes the simulation depend on
  the machine's timing (runs must stay reproducible bit for bit).
- A normal test suite over 8 minutes (CLAUDE.md).

## Constraints

- The production machine has 2 cores and runs the live tank, often beside a probe. The solve
  must run in well under a minute of one core for the default tank, or be spread over steps.
- Reproducible: the same tank gives the same field, whatever machine and timing. The solve is
  single-threaded and deterministic, or parallel only in ways that do not change the floats.
- The tank file format changes (the field is saved, or the pumps gain fields). Stage 3 has
  claimed format 13 when it rebases; this takes the next free number when it merges, with an
  upgrade from the previous format that computes the field anew. No legacy readers beyond
  that upgrade chain.
- Release builds only; normal tests are unit tests on tiny grids; the full solve on a real tank
  is an `#[ignore]`d probe, run once when the work is done.

## Approaches considered

- **A. A fluid solver run to a steady state once a day (chosen by the owner).** Incompressible
  Navier-Stokes on a staggered grid, with a mixing-length eddy viscosity for turbulence; rock,
  sand and glass as no-slip solids, corals as porous drag (Brinkman), pumps as momentum
  sources. Gives wakes, eddies and dead spots. Cost: tens of seconds to a few minutes of one
  core per solve, estimated.
- B. Keep `u = k (f − grad p)`, add a turbine push and the corals, recompute daily. Cheap, but
  without momentum there are no wakes and the dead spots stay unnatural: it would not fix the
  complaint.
- C. A lattice-Boltzmann solver. Handles awkward solids well, but needs far more iterations to
  reach a steady state for the same answer as A, at more memory.

## Design

### Grid

The solve uses its own grid, built from the world each time:

- Length and height: the environment grid (6 mm), or every second cell (12 mm) if the cost
  needs it (builder's call after measuring; the field is then sampled back to 6 mm).
- Depth: refined from 8 slabs to about 24 cells (about 22 mm each in the default tank; front
  layer 7 or 8, rock layer 12, back layer 5), so that water can turn around the rock in depth.
  The rock layer's solids are the slice's rock and sand through all its depth cells, as today;
  the front layer's are the front grid's.
- The result is written back onto the 8 slabs (volume means), the form every reader uses
  today, so readers outside the flow code do not change. The finer field is not kept.

### Solver

- Staggered (MAC) grid, finite volumes. Steady state reached by pseudo-time stepping with a
  projection (Chorin) or SIMPLE-type pressure correction; the pressure equation solved with
  conjugate gradients or multigrid. Builder's choice of scheme, with these requirements: mass
  conserved to solver tolerance in every cell; converged when the field changes by less than a
  set share per pseudo-step; a cap on iterations that, if reached, keeps the last field and
  says so (an event).
- Turbulence: a mixing-length (Prandtl) eddy viscosity, mixing length limited by the distance
  to the nearest wall, with a source for the von Kármán constant and the wall damping. Upwind or
  bounded advection, so the solve is stable at the tank's Reynolds numbers.
- Solids: glass, floor, rock and sand are no-slip. The surface is a free-slip lid.
- Corals: each environment cell's coral share (fine cells taken out of 4, per layer) is a
  porous drag over the colony's own depth only: `Colony.depth_m` (its width, at least the
  species' `depth_min_m`), centred on the depth at which the page draws its layer
  (`projection.js` `DEPTH`: front 0.15, rock 0.55 of the tank's depth), so a 3 cm frag is a
  3 cm obstacle and water passes in front of and behind it. No new saved field (my call: it is
  where the page already shows the corals). A cell's drag is `−(c_d · a · |u|) u` with frontal area per volume `a` from that share; `c_d` and
  the frontal-area rule from the coral canopy literature (e.g. Lowe et al. 2005, Reidenbach et
  al. 2006; to be read and cited). A fully taken cell is very slow, not solid, so water still
  runs between branches.
- Pumps: each pump is a momentum source over a small patch of cells, with a place (x, y and a
  depth share), a direction (unit vector) and a flow rate in m³/s; the return pump also adds
  water and the overflow takes it out (a matched source and sink, as today). Default
  arrangement, after the owner's picture (my call on the exact places, owner to correct):
  - the return nozzle near the surface on the left wall, behind the rock layer's top, pointing
    right along the surface;
  - the overflow near the surface on the right wall, as today;
  - a stream turbine low on the right wall, pointing left along the bottom, so the water comes
    in along the top, goes down the right side and is driven back along the bottom.
  Flow rates from sources for reef tanks (turnover of the return pump and of the turbines per
  tank volume per hour, as manufacturers and husbandry texts give them), replacing
  `physics.return_flow` and `physics.mean_flow`.

### When it runs

- At creation, after `reef migrate`'s upgrade, and once a tank day at the day turn.
- Deterministic in the live service without stalling it: the day turn takes a snapshot of what
  the solve needs (grids, coral shares, pumps) and starts the solve on a background thread; the
  new field is put into the world at a fixed step later (for example 360 steps, one tank hour),
  waiting there if the solve is not done. `reef run`, `reef migrate` and tests solve at once,
  then apply at the same fixed step, so every path gives the same tank bit for bit.
- Saving while a solve is pending: the save waits for the solve to finish (well under a
  minute) and writes the pending field and the step it applies at beside the current one; a
  loaded tank with a pending field applies it at that step. So a stop, save and restart at any
  moment continues bit for bit as an uninterrupted run (my call; the tank file holds an
  optional second field).
- The page gets the new `TAG_CURRENT` picture when the field changes (the server already resends
  it only when it changed).

### Particles at the bed

- Bed shear stress at each upward-facing open slot from the near-bed velocity of the solve
  (wall law), replacing the speed `u` in settling.
- Settling: `v_settle` times the share by which the shear is below a critical shear for
  deposition; above it nothing settles. Lifting: where the shear is above a critical shear for
  erosion, the slot's surface particles return to the open water at a rate proportional to the
  excess (Partheniades-Krone form). Thresholds and rates for organic detritus from sediment
  literature, with sources; `u_settle` goes.
- What can be lifted: all particles in the pore water of an upward-facing open slot (rock
  back, rock face, sand top), whether they settled there or were made there by dying film
  cells; particles trapped into a rock's inside (`k_trap`) and in sand below the top stay. (My
  call: on a real rock top, detritus is detritus whatever made it; no new saved store.) Because
  strong water now strips lit rock tops, the `k_trap` fit (rock insides below 10 % oxygen
  saturation) is checked again in the probe and refitted with its source note if it moved.

### Page

- The current layer draws arrows: a sample of cells (spaced so arrows do not crowd), in each of
  the three depth layers (front, rock, back), each arrow projected at its depth like the motes
  (`projection.js`), length and colour by speed, pointing along x, y and the depth. The panel
  lets the viewer show all three depth layers or one (builder's call on the control).
- The inspector's click on the current layer reads speed and direction at the place.
- Motes keep following `TAG_CURRENT`; the wobble that kept them out of closed loops may become
  smaller or go (builder to judge once the field has no false loops).

### What goes

- `compute_current`'s push-and-pressure model, `physics.return_flow`, `physics.mean_flow`,
  `coral.canopy_flow` (with its format-12 parameter, through the upgrade), the "a filled cell
  is still" rule in `Flow` and `World::patch_envs` (corals are in the field now),
  `organic.u_settle`.

## Checks (once, on demand, when the work is done)

- Unit tests on tiny grids: mass conserved; a jet in a closed box makes one roll; flow past a
  block leaves a slower lee; a porous cell slows but does not stop the water; the same input
  gives the same field bit for bit; settling and lifting balance as the shear says.
- A probe on the default reference tank and on a copy of the live tank: time of one solve on
  this server; mean speed and its spread per layer against reef-tank figures; a picture of the
  vectors; where particles settle over 7 fed tank days compared with today's rule (they should
  move from open rock tops and sand under the jet to corners, the lee of rock and the base of
  the rockscape).
- The fed coral check at lamp 1000 (30 days, `FEED=0.18`) against PR #24's run, to see the
  feeding side effect.

## Where it starts

From master after PR #24 (coral light, format 12) is merged; the format number is the next
free one at merge time (stage 3 has claimed 13).

## Left to the builder

The scheme details (projection or SIMPLE, CG or multigrid), the grid coarsening if needed,
the arrow spacing and the layer control, the fixed delay before a new field applies, the event
names.
