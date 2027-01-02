# Parameter changelog

Every value in `crates/reef-core/params/default.toml` was frozen on 2026-12-02, in the
commit that added this file, before any simulation outcome had been seen. Any later change
to a value is listed here with its date and reason, written down before the change is made.

## 2026-12-02: initial freeze

**Checked against the source**

- `light.water_abs`: the full Pope & Fry 1997 table was fetched from
  https://omlc.org/spectra/water/data/pope97.txt and is stored in
  `crates/reef-core/params/pope_fry_1997.txt`. The 16 values are trapezoid means over each
  20 nm band; a test recomputes them from the table.
- `microbe.kin.amm_ox.k0` = 1.3e-4 mol/m³ (133 nM total ammonium, Martens-Habbena et al.
  2009): confirmed.

**Cited but not checked**

The sources could not be opened on this date, so these values are from memory and must be
verified in the later review:

- `microbe.maint` = 4.5 kJ per C-mol per h at 25 °C (Tijhuis, van Loosdrecht & Heijnen 1993).
- `microbe.cost_auto` = 3500 kJ per C-mol (Heijnen & van Dijken 1992, autotrophs with
  reversed electron transport).
- `microbe.cost_het` = 432 kJ per C-mol (Heijnen & van Dijken 1992). This is the paper's
  dissipation correlation, as recalled, evaluated for a 2-carbon substrate of degree of
  reduction 4. The implementation plan listed 450; 432 was chosen before the freeze because
  it follows from the cited correlation instead of being a round number.
- `light.cdom_slope` = 0.014 per nm (Bricaud, Morel & Prieur 1981).

**Assumptions**

Everything marked `assumption` in the file has no literature value behind it yet. That
includes all maximum rates of the abilities, the cost of carrying and running an ability
(`carry_frac`, `run_frac`), the mutation settings, and all equipment rates.

## Changes after the freeze

- 2026-12-03: `microbe.k_attach`: unit label corrected from "1/day" to "m/day". The value
  (1.0) is unchanged. Reason: the rule that uses it multiplies by surface area over pool
  volume, so the number is a settling velocity; the first label was wrong. No simulation
  outcome had been seen.
- 2026-12-03: `physics.return_flow` added (0.01 m/s) and `physics.mean_flow` (0.10 m/s)
  now means the mean speed of the roll a wavemaker drives, no longer the mean of the
  pump-to-drain current. Reason: with only a pump and a drain the water stood still at
  more than half of the rock and sand surface, oxygen could not reach the films, and the
  60-day cycle gate failed (docs/gates-stage1.md).
- 2026-12-03: `microbe.cost_no2` (300 kJ per mol N) and `microbe.k_no2_assim`
  (1e-3 mol/m3) added: any strain can build biomass from nitrite. Reason: nitrite
  oxidisers could only build from ammonia or nitrate. Ammonia is held near zero by the
  ammonia oxidisers and nitrate does not exist until nitrite oxidisers make it, so they
  could not grow and the cycle gate failed.
- 2026-12-03: `[live_rock]` added (`depth` 3 cells, `c` per seed strain). The tank starts
  with films already in the rock. Reason: owner's decision; seeds of 1e-6 mol C per m3
  drifting in the water needed weeks to reach a working population, and nitrite oxidisers
  died out before nitrite appeared.
- 2026-12-03: seed strains run their abilities at 0.9 instead of 0.5 (a constant in
  `strain.rs`, not a parameter). Reason: at 0.5 they paid full upkeep for half the
  turnover and ammonia oxidisers grew at under 0.4 per day.
- 2026-12-03: `microbe.graze_refuge` added (50 mol prey C per m3 pore water; 10 was tried and was too little): in rock and
  sand, grazers reach only the prey above this density. Reason: on live rock grazers grew
  tenfold in three days and ate about 70% of all films, nitrifiers included.
- 2026-12-03: `microbe.kin.nit_ox.k0`: value unchanged (0.01 mol/m3), source changed from
  "assumption" to a measured value it is close to (8.7 uM, marine Nitrospinae).
- 2026-12-03: run-in as a reef keeper does it (owner's decision). `[start]` added
  (`water_po4`, `water_no3`, `rock_po4`, `sand_po4`); `equipment.change_every_days` (7)
  and `equipment.change_fraction` (0.10) added for an automatic water change; the feeder
  starts without meal times. Reason: the earlier test scenario fed an empty tank a full
  ration with no water changes, which no real tank is put through.
- 2026-12-03: `microbe.graze_crowding` added (0.1 m3 per mol C per day). Reason: nothing
  eats grazers in stage 1; without a brake they outgrow their prey.
- 2026-12-03: silicate (owner's decision). `microbe.k_si`, `microbe.si_per_c`,
  `microbe.shell_saving`, `organic.k_opal`, `start.water_si`, `start.rock_si`,
  `start.sand_si` added; `live_rock.c` has an eighth entry for green algae. Reason: the
  diatom bloom of a new tank is fed by silicate and ends with it; without silicate the
  model had no reason for a bloom that comes and goes.
- 2026-12-03: `live_rock.dead_c` added (20 mol C per m3 pore water). Reason: real live
  rock brings dead material; its breakdown gives the first rise of ammonia and nitrite.
- 2026-12-03: rule change, no new parameter: the share of its upkeep a cell cannot pay
  costs it only `microbe.dormant_maint` of that share. Reason: starved seed strains lost
  about 30% a day and died out within weeks (grazers, nitrite oxidisers); real cells
  shut down and last for months.
- 2026-12-03: rock and sand surfaces (owner's decision). `physics.surface_rock` and
  `physics.surface_sand` added (3 and 3: exchanging surface per unit of cell face) and
  `physics.flush_rock` and `physics.flush_sand` (3 and 10: mixing of pore water as a multiple
  of molecular diffusion). Reason: water reached rock and sand only through flat 3 mm cell
  faces, which caps ammonia removal at about 2.9 per day in any tank; a run-in tank cleared
  1 mg/L of ammonia in 36 hours instead of 24 whatever the nitrifier rates. Real rock and
  sand are rough far below cell size and water moves through them. The values are fitted to
  the dose test, not taken from a source. The surface exchange now uses the exact approach
  to the open-water value over a step, so that it cannot overshoot when it is fast.
- 2026-12-03: `microbe.kin.amm_ox.vmax` 12 to 24 and `microbe.kin.nit_ox.vmax` 30 to 150
  (both assumptions before and after). Reason: fitted to the dose test on day 20 of a live
  rock tank, as agreed in docs/handoff-run-in.md. With them, and the surfaces above, the
  smallest tank shows ammonia 0.7 and nitrite 1.8 umol/L 24 hours after 1 mg/L of ammonia,
  and nitrite 0.7 after 30 hours. The nitrite factor is large and probably also stands for
  nitrite being used up inside the film where it is made.
- 2026-12-03: `live_rock.c` from [0.5, 0.25, 5, 5, 0.5, 0.2, 0.2, 0.2] to
  [0.1, 0.05, 2, 2, 0.2, 0.1, 0.1, 0.1] and `live_rock.dead_c` from 20 to 100. Reason:
  shipped rock carries weakened films and more dead material; with the old values the tank
  showed no rise of ammonia or nitrite at the start and the nitrifiers only shrank.
- 2026-12-03: `microbe.mortality` from 0.05 to 0.02 per day. Reason: close to the loss
  measured for starving nitrifiers (1.7% and 2.9% a day; abstract only).
- 2026-12-03: sand values taken from a measurement (Rasheed, Wild, Franke & Huettel 2004,
  Estuar. Coast. Shelf Sci. 59:139, reef sand at Heron Island; paper read).
  `physics.porosity_sand` 0.45 to 0.42 (measured 41.3 to 42.7%); `physics.surface_sand` 3
  to 3.5 and `physics.flush_sand` 10 to 3.5 (a tracer crossed the bed surface 3 to 4 times
  faster with water moving over the sand than without). The same paper found oxygen only 1
  to 2 mm deep in the sand, so a thicker bed adds no nitrification. `physics.surface_rock`
  and `physics.flush_rock` keep their values; their sources now name Yuen et al. 2009 and
  Li et al. 2017 (both read), which support the size of the first and suggest the second
  may be too high. The dose test on day 20 was unchanged by this: ammonia 0.6 and nitrite
  1.8 umol/L after 24 hours, nitrite 0.7 after 30 hours.
- 2026-12-04: rule change, no new parameter (owner's decision): a strain with a silica
  shell weighs the nitrogen and phosphorus its food and prey bring, and the nitrogen it may
  fix, against the growth it can make with the shell, no longer against the dearer growth it
  would make without one. Reason: the shell makes building cheaper (`microbe.shell_saving`),
  so the same energy builds more; the limits from nitrogen and phosphorus were worked out
  for the smaller, unshelled growth, and the rest of the larger growth was taken from the
  water, even from ammonia, nitrite, nitrate or phosphate that were not there. Matter was
  conserved but an amount could go below zero. Only strains that carry the shell and also
  take organic matter, eat prey, or fix N2 were affected; a shelled fixer could also fix
  more N2 than its capacity allows. The format of a saved world is unchanged, so
  `save::VERSION` stays. Tanks saved before this change (among them
  `worlds/reference-seed7-run-in-day22.reef` and
  `worlds/reference-seed7-matured-day82.reef`) were run before it. The only shelled strain
  alive in them was the seed diatom, a pure phototroph (no organic food, no prey, no
  fixation): its food brings no nitrogen or phosphorus and it fixes none, so its limits
  never depended on the growth estimate that changed, and both rules give bit-identical
  results for it. Those tanks are therefore exactly what the new rule would have produced
  and stay valid as references. A small tank run 400 steps by night and 100 by day is
  byte-identical before and after.
  Measured as well (2026-12-04, cloud Xeon): the reference tank run from day 22 to day 27
  with the corrected rule is byte for byte the file the old rule produced (10,310,972 bytes).
- 2026-12-04: the rock's surface and inside (owner's decision; plan 5 of stage 1, design
  numbers from the oxygen diagnosis of the day-82 reference tank). Every rock cell gets a
  hidden inside slot besides its lit surface. Five parameters added. In the change that adds
  them only `rock_surface_share` is used (to split the pore water); the rules that use the
  other four follow:
  - `physics.rock_sigma` = 150 m2 of outline of the real rock pieces per m3 of rock cell.
    Yuen et al. 2009 (read) give 1 to 2.4 cm2 of outline per gram of live rock; at an assumed
    bulk density of 1.4 g/cm3 that is 140 to 340 m2/m3. 150 lies near the low end. With it the
    inside exchanges with its surface at about 3.4 per day (molecular diffusion through the
    rock over 1/(2 sigma) = 3.3 mm, Boudreau's tortuosity).
  - `physics.rock_surface_share` = 0.20 of a rock cell's pore water is its surface slot, the
    rest its inside. Oxygen reaches only 1 to 2 mm into reef sand (Rasheed et al. 2004, read);
    at sigma 150 a 1.33 mm skin is 0.20 of the volume. Crowding and the densities strains sense
    still count the whole cell's pore water for a surface.
  - `physics.bl_front` = 7.6e-4 m, the boundary layer over the front and back faces of a rock
    surface: the median boundary layer of the reference tank's in-plane contacts, measured
    2026-12-04, so a front face is swept like a typical exposed face. An assumption: those
    boundary layers rest on `physics.bl_delta0`. With 5 mm (`bl_max`) a dense film's own
    surface would turn anoxic.
  - `organic.k_trap` = 0.02 per day, particles moving from a rock surface into its inside. An
    assumption, fitted on paper: about 0.18 of a lit film's particle turnover against
    hydrolysis, which keeps the inside behind it below 10% oxygen saturation at sigma 150.
  - `organic.d_mix_sand` = 1.0e-10 m2/s, mixing of particles between sand cells, about 9 mm
    (3 cells) deep against hydrolysis. Bioturbation coefficients in shallow sediments are
    1e-11 to 3e-10 m2/s (Boudreau 1994, recalled, not checked); Rusch & Huettel 2000 found
    particles carried at least 1.5 cm into permeable sand by water flow.

  The saved world's format becomes 3 (`save::VERSION`). A format 2 tank is upgraded on load:
  dissolved matter of each rock cell is split between surface and inside by their water, and
  all particles and all biomass go to the inside, so the rock surfaces start clean. `reef
  migrate` says so in its verdict.

  Format 3 also saves the light's row profile (`World::light_profile`, the unshadowed light of
  each row that rock surfaces receive from the water in front of and behind them; Task 3 of
  plan 5), so a world reloaded in daylight continues exactly as an unbroken run. The format
  number stays 3: format 3 exists only since Task 1 of plan 5, no format-3 tank has been saved
  or published, and the tasks of plan 5 together define format 3. A format 2 tank gets a
  profile on upgrade: zero if its saved light is dark, otherwise computed from the lamp at the
  last step that computed the light and the open water as saved.
- 2026-12-04: rule change of the step, no new parameter (Task 8 of plan 5, the speed task
  that plan made conditional on a failing speed gate): the films inside the rock run their
  metabolism once a minute, in one step of a minute.
  - What: a constant `INSIDE_EVERY` = 6 (steps) in `world.rs`, beside `LIGHT_EVERY`. On the
    steps with `step % 6 == 5` every rock inside works out uptake, growth, upkeep and death
    for 60 s at once; on the other five steps nothing of the films inside changes. Films on
    rock surfaces, in sand and in the open water run every 10 s as before. Diffusion between
    an inside and its surface, the trap of particles, the mixing in sand, hydrolysis and
    everything else run every step as before; films creep every 60 steps and strains mutate
    every 360, both on steps where the insides run.
  - The rule that no more than half of anything in a place is taken in one step is applied to
    the step of a minute as it stands. A dense film that would take more than half of
    something within a minute is therefore held to that half, where six steps of ten seconds
    could have taken up to 98%; the surface refills the inside during the minute.
  - A strain's best place of growth (where its mutant appears) compares growth per ten
    seconds: an inside's minute counts as a sixth.
  - Why it is allowed: an inside exchanges matter only with its own surface, at about 3.4 per
    day (`physics.rock_sigma`), a time of about 7 hours; a minute is far below it. On one
    inside taken alone, six steps of 10 s and one of 60 s give the same change of each
    strain's carbon and of the dissolved food within 1%.
  - Why it was done: the worst-case speed gate (reference tank, 200 strains in every slot,
    lamp at noon, 2 threads) measured a mean of 1451 ms per step on 2026-12-04 (4-core cloud
    machine) against the limit of 500 ms; before plan 5 it stood at 428 ms, and plan 5 added
    0.72 slots per slot.
  - The format of a saved world is unchanged (`save::VERSION` stays 3): the phase follows
    from the step counter alone, and a world saved at any step continues byte for byte as an
    unbroken run. Tanks run before this change were stepped under the old rule; a small tank
    run 400 steps by night and 100 by day is no longer byte-identical (the pinned checksums
    were replaced).

- 2026-12-04, accepted consequence of the insides' minute (found in review, by reading and
  estimate, not measured): where the "at most half of anything per step" rule binds, an
  oxygen-limited inside under a dense film, oxygen is now halved once a minute after six refills
  by diffusion instead of every 10 s. The oxygen such an inside holds rises from about 1.6e-4 to
  about 9e-4 mol/m³ (still under 1% of saturation); the oxygen it uses per day is unchanged
  (supply-limited). Nitrate breathing there is held back a little more by oxygen (the block
  falls from about 0.97 to about 0.84, so up to about 13% less than under the 10 s rule). Saves
  at day boundaries fall right after an insides step, the low point of the minute's sawtooth
  (about 0.25% of saturation in amplitude). Accepted by the controller before the stage 1
  runs; the runs recorded in `docs/gates-stage1.md` for plan 5 are all made with it.

## Display

Values in `crates/reef/client/js/palette.js` that turn the simulated light into screen colour.
They are not simulation parameters; changes to them are listed here all the same.

- 2026-12-04: first values.
  - `CMF`: CIE 1931 2° colour matching functions, trapezoid means of the 5 nm table over each
    20 nm band. The table was read in two transcriptions of the CVRL data (colour-science
    0.4.7 and luxpy, which agree at every 5 nm row from 380 to 700 nm); the CIE's own file
    could not be fetched. A test recomputes the means from the 65 rows.
  - `XYZ_TO_SRGB`: the IEC 61966-2-1 matrix, read as given in colour-science 0.4.7 (the
    standard itself was not opened); a test checks that it maps D65 white to 1, 1, 1.
  - `REFLECTANCE.rock` (0.25 at 400 nm to 0.45 at 700 nm, linear), `REFLECTANCE.sand` (0.35 to
    0.60) and `REFLECTANCE.backWall` (0.06): assumptions from the implementation plan. Measured
    reef substrate spectra (Hochberg, Atkinson & Andréfouët 2003) were found but could not be
    opened; to be replaced by measured values.
  - `EXPOSURE` = 1.0 (a white surface under the full lamp at the water surface has the
    luminance of screen white) and `GRAIN` = 0.12: display choices from the plan.
- 2026-12-04: `EXPOSURE` keeps its value (1.0) but changes meaning: it is now the largest
  linear sRGB channel of a white surface under the full lamp, no longer its luminance Y.
  Reason: the reef lamp is mostly blue; with Y = 1 its light on white was 7.9 times full
  scale in blue, so everything near the surface was divided down to almost one colour
  (white, sand and rock gave 100,55,255 / 112,70,255 / 113,71,255). Now they give
  100,55,255 / 71,43,168 / 61,36,145. No simulation outcome is involved.
- 2026-12-04: the eye's adaptation to the lamp, and the back pane lit like other faces.
  - New `ADAPTATION` = 0.7 (share, 0 to 1): the degree to which the eye adapts to the full
    lamp's white, applied as a von Kries gain per cone in Bradford cone space toward D65 and
    fixed to the full lamp (dawn, dusk and moonlight still shift colour). Assumption, for an
    observer adapted to a strongly coloured lamp: CIECAM02's degree of adaptation for an
    average surround lies around 0.8 to 0.9, set lower because adaptation to nearly
    monochromatic blue light is incomplete. `EXPOSURE` keeps its rule, now computed after the
    adaptation.
  - New `BRADFORD`: the Bradford cone matrix (Lam 1985, as used in CIECAM97s and the ICC
    specification). New `D65_WHITE`: the D65 white point (IEC 61966-2-1). New
    `ADAPTATION_GAIN_CAP` = 8: the largest gain one cone may get, a guard for lamps of one
    narrow channel (a display choice).
  - Under the full reef lamp, white, rock, sand and the back pane were 100,55,255 /
    61,36,145 / 71,43,168 / 21,8,69 and are now 155,139,255 / 93,91,144 / 108,105,167 /
    38,33,69. The back pane is now also drawn at the light's `scatter` share (0.30), which
    gives 18,15,36 for open water under the full lamp (8,2,36 without adaptation).
  - No simulation outcome is involved.
- 2026-12-04: exposed for the sand, a stronger blue cast, the bed's fill smoothed. Set
  against the owner's photograph of a real reef tank under blue-heavy lamps (strong blue cast,
  pale blue-white sand the brightest thing, back nearly black); the picture was too neutral
  and too dim.
  - `ADAPTATION` 0.7 → 0.5 (share). Source: display choice, set against a photograph of a
    real tank under blue-heavy lamps, which keeps a strong blue cast.
  - `EXPOSURE` 1.0 → 2.2 (dimensionless): still the largest linear channel of a perfect white
    under the full lamp, after the adaptation, but now chosen so that lit sand at the bed's
    surface in the open under the full lamp at noon is at 0.85 of full scale in its largest
    channel. That sand's light in the reference tank (seed 7) is 254 in the blue bands down
    to 196 at 690 nm; at exposure 1 and D 0.5 its largest channel (blue) is 0.3887, and
    0.85 / 0.3887 = 2.19, rounded to 2.2. Source: display choice: exposed for lit sand, the
    brightest surface in the tank; a perfect white under the full lamp would clip (it is
    divided down keeping its hue). Fixed: no exposure follows the light, so night is black.
  - New `BED_FILL_HALF_WIDTH` = 8 (cells), for the bed's fill. Source: display choice:
    softens the column-by-column fill. The fill is the only light in the view that the
    simulation did not compute; it is for the picture only (the lens and the inspector read
    the light picture, not pixels). The rule (`scene.js`): a sand cell whose 16 light bytes
    are all 0 (the simulation lights no sand without water beside or above it) is drawn with
    a filled-in light. Each column has a source for its dark sand: going up from the cell
    through dark sand, the first cell that is lit (any kind) or not sand; if that cell is lit
    it is the source, d cells above, and if it is dark rock or water the column has no
    source. The cell's light is the mean, over the columns within 8 either side (those inside
    the tank), of each column's source light times exp(−d / scatter_reach), d that column's
    distance from its source; a column with no source counts as dark in the mean. Lit sand,
    rock and water are never filled in.
  - Under the full lamp (every band 255, the reference tank's lamp), computed by the
    converter: rock, sand and the back pane (reflectance 0.06 then, at the scatter share
    0.30) were 115,102,206 / 132,117,238 / 24,17,56; a perfect white is clipped to
    131,107,255 (its hue, divided down to full scale).
  - No simulation outcome is involved.
- 2026-12-04: `REFLECTANCE.backWall` 0.06 → 0.03 in every band (unit: reflectance, 0 to 1).
  Source: assumption, as before (a black back pane; no measured value). Reason: with the
  exposure set for the sand the back showed as dark navy (23,17,56, measured on the noon
  screenshot of the reference tank at mid-depth, where the water's light is a little below
  the full lamp; the converter gives 24,17,56 under the full lamp), where a real tank's back
  is nearly black. The back pane as the view now shows it under the full lamp, with the
  scatter share 0.30, adaptation 0.5 and exposure 2.2, is 14,10,38 (computed by the
  converter, and independently in `the_reef_lamp_at_half_adaptation_gives_these_colours`).
  Without the scatter share, adaptation and the new exposure (the plain reflectance, exposure
  1, no adaptation) it is 12,4,48. No simulation outcome is involved.
- 2026-12-04: the cabinet and the lamp around the tank (the view now fills any screen).
  - New `CABINET_FRONT` = 12, 12, 13 (sRGB bytes R, G, B, 0 to 255): the flat front of the
    cabinet drawn below the tank where the screen is higher than the tank at its whole-number
    scale. Source: display choice. With the room's black it is the only colour on the page
    that the simulation's light does not give.
  - The lamp drawn above the tank has no constant of its own: each channel's segment is what
    the tank's own converter (same adaptation and exposure) gives a perfect white
    (reflectance 1) under that channel's light alone at its current level, the channel's
    light being its flux per band (`max_umol × spectrum`, from `/api/equipment`) over
    `band_full_umol`. It is black when the channel is off.
  - No simulation outcome is involved.
- 2026-12-04: colours the screen cannot show take white, not darkness (`colour.js`, step 7).
  - Before: a colour with a linear sRGB channel below 0 was moved toward the grey of its own
    luminance Y until its lowest channel was 0. That scales the colour with Y, so deep blue
    and violet light, whose Y is near 0 (and after the eye's adaptation can be below 0), came
    out nearly or wholly black: under the reef lamp, the violet and the royal blue channel
    alone on white were both 0,0,0.
  - Now: white is added until the lowest channel is 0 (r, g, b each minus the lowest of
    them); then, as before, a colour above full scale is divided by its largest channel, and
    the transfer curve. Source: John Walker, "Colour Rendering of Spectra" (fourmilab.ch),
    `constrain_rgb`: "add white to the colour to bring it into gamut". The hue stays, some
    saturation is given up, the luminance rises a little.
  - Colours inside the gamut do not change: rock, sand, the back pane and a perfect white
    under the full reef lamp are as before (the test
    `the_reef_lamp_at_half_adaptation_gives_these_colours` still holds unchanged).
    The lamp's channels alone on white, at full level, adaptation 0.5, exposure 2.2: violet
    0,0,0 → 96,0,130; royal blue 0,0,0 → 150,0,255; blue 0,66,112 → 0,107,177; white
    144,193,167 (in gamut, unchanged).
  - No simulation outcome is involved.
- 2026-12-04: two display constants in `crates/reef/client/js/fit.js`.
  - New `LAMP_BAR_ART_PX` = 6 (art pixels): the most the lamp's bar above the tank is high;
    it lies directly on the tank and the rest of the height above stays room black (it took
    the whole height above before). Source: display choice.
  - New `MIN_DRIFT_ART_PX` = 16 (art pixels): a view with less than this to pan over stands
    in the middle and does not drift (it can still be dragged). Source: display choice: at
    3440 × 1440 the tank is cut by 4 art pixels and the drift turned round every second.
- 2026-12-04: the view's other display constants, written down (no value changed).
  - `DRIFT_ART_PX_PER_S` = 4 (art pixels per second, `fit.js`): how fast the view drifts
    along a tank longer than the screen. Source: the implementation plan, a display choice.
  - `DRAG_PAUSE_S` = 20 (seconds, `fit.js`): how long the drift stands still after the tank
    was dragged, counted from letting go. Source: the implementation plan, a display choice.
  - `LONGEST_TICK_S` = 1 (seconds, `view.js`): the longest time one animation frame counts
    for, so a tab that was hidden does not jump along the tank. Source: display choice.
  - `LAMP_RETRY_S` = 5 and `LAMP_RETRY_LONGEST_S` = 60 (seconds, `scene.js`): the wait
    before the lamp's channels are asked for again after a failure, doubling from the first
    to the second value. Source: display choice (the server allows a client 4 questions a
    second).
- 2026-12-04: bare rock gets a texture. New `ROCK_TEXTURE` = 0.25 (largest relative change of
  the rock's reflectance from a variation coherent over several art pixels: two value noises
  about 6 and 20 art pixels wide, seeded by the tank's seed like the grain), `ROCK_PIT` = 0.35
  (the further drop of reflectance in pits) and `ROCK_PIT_BELOW` = 0.35 (the pits are where the
  coarse noise, 0 to 1, is below it: about a quarter of the rock's area, so lit rock is on
  average 9% darker than before). Reason: bare carbonate rock is not a homogeneous surface;
  the simulation holds one rock material and the rock looked flat. Display only: the factors
  scale reflectance (dark at night, films still tint it); sand keeps its grain only. No
  simulation outcome is involved.
- 2026-12-04: the back pane seen through caves; the sand bed lit like a front face. Two
  observations of the owner's on the picture, both about what one sees through the front
  glass of a real tank: "pitch black holes in the rock look odd; in a real tank you would see
  the back of the tank", and "it makes no sense that the sand below the rocks is darker; it
  would be in front of the rock".
  - New in `scene.js`: `rowLight[y]`, the unshadowed light of row y, per band the largest
    value any water cell of the row has in the light picture (a directly lit cell carries the
    unshadowed beam). A row with no lit water (inside the bed, or fully shadowed) takes the
    value of the row above, with no further fall-off.
  - The back pane. Before: a water cell showed the back pane under that cell's own light
    times `scatter`, so water the rock shadows (caves, under overhangs) was black. Now: every
    water cell of row y shows `REFLECTANCE.backWall × scatter × rowLight[y]`. The pane is
    behind everything and is lit by its own share of the lamp, not through the rock of this
    slice; a cave shows the same dim back as open water at that depth.
  - The sand bed. Before: the bed's fill (a dark sand cell took the mean, over the columns
    within `BED_FILL_HALF_WIDTH` = 8 either side, of each column's source light times
    exp(−d / scatter_reach)), which left the bed darker under rocks and caves and fading
    downward. Now: a sand cell's light is, per band, the larger of its own light in the light
    picture and the front share `scatter × rowLight[y]`, the per-band maximum the simulation
    takes for rock faces. Sand the light picture leaves dark is lit evenly along the bed;
    lit sand at the bed's surface is never dimmed. `BED_FILL_HALF_WIDTH` and the fall-off
    with `scatter_reach` are removed from the view.
  - Rock is drawn from the light picture as before; grain, rock texture, adaptation and
    exposure are unchanged; night is black (`rowLight` is 0).
  - Picture only: the simulation gives deep sand no light, and its light in caves is
    unchanged (films do not grow by what is drawn; the lens and the inspector read the light
    picture). The simulation's light in caves is a stage 2 item. No simulation outcome is
    involved.
- 2026-12-05: stage 2 design round, decisions. No value is used yet; nothing in the code or in
  `default.toml` changes. Decided by the owner: three real layers of the tank's depth, fixed,
  front 30%, rock 50%, back 20%; light in caves (B2): every water cell gets at least `scatter`
  times the unshadowed light of its row; the front layer holds water, a sand bed and corals,
  and its water is part of the mixed pool with no field of its own; depth in the picture by
  drawing order only; two grids, water, rock and sand at 6 mm and corals (later animals) at
  3 mm; corals: skeleton a new cell kind and a dead skeleton becomes rock, tissue a layer,
  branches from tips and forks, xenia a stalk of cells, cells opaque and crowns casting no
  shade, no volume taken from the pool; growth rate and direction are physiology, not brain
  outputs; both corals may go in at once (H2, no stocking age); the stock is embedded in the
  species package; `calc_n` is 1.0; the moon's epoch is Meeus' mean new moon, with
  `SYNODIC_DAYS` 29.530588861 and `NEW_MOON_UNIX_S` 947_168_374 (2000-01-06 14:19:34 UTC, read
  through PyMeeus, not the book; no published moon table could be opened). Author's calls that
  follow are listed in the spec (sections 5, 6.2, 6.3, 6.5, 10 and 12) as "(author's call)".
  Sources: Appendix A of `docs/superpowers/plans/2026-12-04-stage2-corals.md` now marks only
  Cunning et al. 2017 (through the authors' code, not the paper) and the Meeus values as read;
  every other recalled source is an assumption, not opened on 2026-12-05. The parameter values
  of Appendix A are unchanged except those two constants and `calc_n`.
- 2026-12-05: stage 2 Task 2, rule change (owner's decision E4): the environment (water, rock,
  sand, the slots) is on cells of 6 mm. `CELL_M` 0.003 → 0.006 m; `HEIGHT_CELLS` 180 → 90;
  a tank's length is counted in 6 mm cells (75 to 417, reference 216: the same 45 to 250.2 cm
  and 130 cm). New constants `FINE` = 2 and `FINE_M` = 0.003 m for the fine grid corals will
  use. The layout is still made at 3 mm from the same seed and merged 2 × 2 (sand by mean
  thickness, ties alternating every 8 columns; a cell is rock when it holds fine rock and more
  than half its fine cells are solid, with exactly half when column + row is even; rock cut
  loose is turned to water). Taken from the stage 1 experiment
  (`experiments/stage1/plan5/cell6mm.patch`, `docs/gates-stage1.md`).
  - Lengths that keep their physical size: `light.scatter_reach` 10 → 5 cells (30 mm);
    `live_rock.depth` stays 3 fine cells (9 mm), now 1.5 cells: the cell at the water in full,
    the cell behind it at half density, so the tank starts with the same amounts.
  - Lengths that cannot keep it exactly: the wavemaker's `REACH_CELLS` 3 → 1 (9 mm → 6 mm; a
    passage must now be 18 mm wide to be driven, where it was 21 mm; 2 cells would ask for
    30 mm); the overflow from row 2 to row 1 (centre 7.5 mm → 9 mm below the surface).
  - Left as they are, each decided here (author's calls): the sand's flushed layer is one cell,
    so it is now 6 mm thick where it was 3 mm (Rasheed et al. 2004 found oxygen 1 to 2 mm deep,
    so both are coarser than the truth and the coarser grid cannot do better); the lit top sand
    cell has twice the pore water under the same light, so a film there is half as dense for
    the same carbon; `microbe.mutant_share` stays a share of the parent's biomass in its cell,
    so a mutant starts with about 4 times the carbon in a cell 4 times as large (the density it
    starts at is unchanged).
  - What it does, from the experiment (one seed, one small tank, 22.5 days, rates fitted at
    3 mm): run in on day 11.2 against 10.8; about a fifth less nitrate, a tenth more living
    carbon, a daily swing a fifth to a third larger; the step about 4.4 times faster. Checked
    again in Task 9.
  - Saved tanks of formats 2 and 3 (3 mm) are refused by their length until file format 4
    merges them (Task 3). The pinned step tests are re-pinned.
- 2026-12-05 (stage 2 Task 4): a cell of the stream is 6 mm and is drawn as 4 × 4 art pixels
  (it was 3 mm and 2 × 2). The size of a cell comes from hello's new `cell_mm` (wire protocol
  3); an art pixel stays 1.5 mm, so the tank is as large on the screen as before. Grain and
  rock texture stay per art pixel. The lens stays 72 mm across: `LENS_CELLS` 24 → 12. The
  films and light pictures now hold one value per 6 mm cell, so they are coarser on the
  screen than before. No simulation outcome is involved.
- 2026-12-05: stage 2 Task 5, rule change (owner's decision A2): the tank's depth is three real
  layers of fixed shares, no setting: front water 30% (`FRONT_SHARE`), the rock layer 50%
  (`ROCK_SHARE`), back water 20% (`BACK_SHARE`). Until now rock and sand were as deep as the
  whole tank.
  - Rock and sand cells, their pore water, faces and films stand for a column as deep as the
    rock layer only. A tank holds half the rock and sand it held.
  - The open water is the slice's water cells at the rock layer's depth plus every cell of the
    front and back layers. The reference tank (seed 7) had its open water in the slice's water
    cells over the full depth; it now holds more open water for the same glass. The exact
    figures are printed by `reef info` (new line: the layers and the litres of open water).
  - The open water's mean light weighs the three layers by volume; the front and back layers
    take the unshadowed light of each row.
  - Unchanged: the tank's gross litres, the gas exchange surface, the lamp, the equipment's
    sizing by gross litres. The doser's daily limit follows the open water and so grows.
  - A saved tank is carried over by `reef migrate`: every amount in rock and sand is halved and
    the other half booked as exported; the open water's amounts (free cells of the strains
    included) are scaled to keep the saved concentrations in the larger volume and the
    difference booked as imported. This replaces Task 3's rule that the open water kept its
    amounts.
  - What this does to results: the ratio of rock surface to water is about half of what the
    run-in values (`live_rock.*`, nitrifier `vmax`, mortality) were fitted on. They are not
    changed here; the run-in gate and the dose test are rerun once in Task 9 and the values
    are revisited there if the gate fails.
- 2026-12-05: stage 2 Task 6, rule change (owner's decision): the front layer holds a simulated
  sand bed. No parameter value changes.
  - The bed is as high in every column as the slice's sand is thick there (its count of sand
    cells), with open water above; no rock stands in the front layer. Its cells are 6 mm and
    as deep as the front layer (30% of the tank). It takes its room from the open water.
  - Its sand is the slice's sand: the same porosity, diffusion, flushing of the top cells,
    mixing of particles, boundary layer, settling of particles and of drifting cells, films
    and their creep, with faces as deep as the front layer. It starts like the slice's sand:
    seawater in the pores with `start.sand_po4` and `start.sand_si`, no films.
  - The front layer has no flow field. Its bed meets water moving with the mean current of
    the slice's water cells in the same row; a row where the slice has no water takes the
    nearest row above that has (author's call; the owner decided "well mixed, no own flow
    field").
  - Light: the lamp's beam in the front layer stops at the bed; nothing else shades it. The
    open water's mean light takes the front layer's water from this field.
  - Nothing is exchanged directly between the front bed and the slice's rock or sand: both
    meet the open water only.
  - `reef migrate`: the bed comes into a saved tank as new sand in the tank's own water,
    booked as imported; the open water keeps its concentrations in the room the bed leaves.
  - What this does to results: more sand surface per litre than Task 5's tank (the front bed
    adds about as many sand top cells as the slice has), so more room for films and more
    oxygen demand of the bed; less open water by the bed's volume. Checked with the run-in
    gate in Task 9.
- 2026-12-05: stage 2 Task 7, rule change (owner's decision B2), no new parameter: light is
  computed on the fine grid (cells of 3 mm), and water in shadow is lit from the front.
  - The beam goes down fine column by fine column and loses per 3 mm what it lost per 3 mm
    before (two fine rows weaken it as one 6 mm row did). The row profile has 180 fine rows.
  - Water in shadow (in a cave, under an overhang, later under a coral) holds the share
    `light.scatter` (0.30) of the unshadowed light of its row, at any distance from lit water.
    Before, it held `scatter × exp(−(d + 1) / scatter_reach)` of the lit water of its row, so
    less the deeper it lay in the shadow and nothing where its row had no lit water.
  - `light.scatter_reach` is no longer read by the simulation (author's ruling: the plan asked
    for a third pass on top of the old fall-off, but the front share is never less than the
    old shadow value, so the old pass could not change any cell). The parameter stays in the
    file and in the stream's hello; its unit text says so. It is a candidate for removal.
  - Rock and sand take their films' light from the fine field averaged onto their 6 mm
    neighbour cells (the mean over a cell's fine cells that hold water), by the rules they
    had: the water above, else `scatter ×` the water beside or below; a rock surface at
    least `scatter ×` its row's unshadowed light.
  - What this does to results: rock is unchanged where it was lit by the front share already.
    Sand under an overhang with shaded water above it now gets `scatter ×` its row's light
    (before: the faded shadow value); sand that only has shaded water beside it gets
    `scatter² ×` its row's light. Deep caves are no longer black for sand and for the open
    water's mean light. Checked with the run-in gate in Task 9.
  - The world file no longer holds the light fields: they follow from the saved row profile
    and the shapes and are rebuilt on loading. (Format 4 is still open; no version change.)
- 2026-12-05: stage 2 Task 8, rule change of the lamp's programme (owner's decision): the
  moonlight follows the moon.
  - The moonlight left the schedule. The default schedule ends in darkness at 19 h (before:
    2% on the three blue channels from 19 h to 23 h). The lamp has a moonlight of its own:
    a level per channel at full moon (default 0.02 on the three blue channels, the white
    channel off) and a window of the local day (default 19 h to 6 h, so the moonlit night is
    11 h long, before 4 h). A channel's level is the larger of the programme's and the
    moonlight's, then its cap. Command `SetMoonlight` (levels 0 to 0.2).
  - The moonlight's level is the full-moon level times the moon's lit share,
    `(1 − cos(2π × age / 29.530588861 d)) / 2`, with the age counted from the mean new moon of
    2000-01-06 14:19:34 UTC (Unix second 947,168,374). Both constants are Meeus' mean
    lunation (Astronomical Algorithms, ch. 49, k = 0), read through the PyMeeus library on
    2026-12-05. This is the mean cycle: a true new or full moon may fall up to about 14 hours
    off it. A check against a published table of moon phases could not be made (no table
    could be opened that day) and is open for the owner.
  - Author's ruling: a moon lit less than a thousandth (about eight hours either side of new
    moon) gives no light at all, so the lamp is exactly off and the step skips the light as
    in any dark night. Without it the lamp would be off for one second per month only.
  - The full-moon level, 2% of the blue channels, is about 4 µmol photons/m²/s at the
    surface: the moonlight of a reef lamp, about a thousand times a real full moon.
  - `reef migrate`: a tank that ran the old default schedule gets the new default and the
    default moonlight. Any other schedule is kept as it is and the lunar moonlight is off
    (levels zero) until it is set; a note says so.
  - The log's `chem` row gains `moon_lit`.
  - What this does to results: dim blue light now for up to 11 h a night instead of 4 h, at
    full strength only around full moon, none around new moon. Over a month the night's
    photon dose is about 1.4 times the old one (11 h × ½ against 4 h), still about a
    thousandth of the day's.
- 2026-12-05: stage 2 Task 10: coral parameters frozen. Written before any coral was simulated.
  No value below was read from a paper that was opened: each is an assumption, an author's
  call, a figure from the sprite brief or the owner's decision, as marked. The full source
  text of every value is in its file. Lengths in cells are fine cells of 3 mm.
  - `[coral]` in `params/default.toml` (for every coral):
    `max_patches` 20000 patches (author's call); `uptake_share` 0.25 share of an open-water field per coral step (assumption); `touch_fade_s` 300.0 s (assumption); `light_memory_h` 24.0 h (assumption); `disturb_loss` 0.02 share of the tissue of a fully extended patch (assumption).
  - `[body]`, the same in both species files except `area_factor` (Pocillopora 3.0, xenia 1.5):
    - `host_c_m2` 1.5 mol C per m2 tissue: assumption
    - `sym_c_m2` 0.1 mol C per m2 tissue: assumption (recalled, not opened)
    - `sym_c_m2_max` 0.25 mol C per m2 tissue: assumption
    - `area_factor` 3.0 m2 tissue per m2 of face: assumption
    - `depth_min_m` 0.03 m: author's call
    - `ext_floor` 0.3 share: assumption
    - `extend_s` 600.0 s: assumption
    - `retract_s` 20.0 s: assumption
    - `ext_cost` 2e-07 mol C per m2 per s at full extension: assumption
    - `pmax` 2.5 mol C per mol symbiont C per day: assumption (form after code that was read; value not adopted)
    - `o2_excess_max` 0.5 mol O2 per m3 above the water: assumption (recalled, not opened)
    - `maint_sym` 0.1 per day: assumption (form after code that was read; value not adopted)
    - `sym_growth_max` 0.3 per day: assumption (form after code that was read; value not adopted)
    - `k_tan` 0.001 mol per m3: assumption (form after code that was read; value not adopted)
    - `k_no3` 0.002 mol per m3: assumption (form after code that was read; value not adopted)
    - `k_po4` 0.0001 mol per m3: assumption
    - `ros_k` 1.0 -: assumption (form after code that was read; value not adopted)
    - `repair` 0.5 per day: assumption (form after code that was read; value not adopted)
    - `bleach_at` 0.5 stress, 0 to 1: assumption (form after code that was read; value not adopted)
    - `bleach_rate` 0.2 per day: assumption (form after code that was read; value not adopted)
    - `temp_max` 30.0 degrees C: assumption (recalled, not opened)
    - `heat_k` 0.3 per K per day: assumption
    - `expel_max` 0.1 per day: assumption
    - `maint_host` 0.08 per day at 25 degrees C: assumption (recalled, not opened)
    - `clearance` 1e-05 m3 water per m2 tissue per s: assumption (recalled, not opened)
    - `assim` 0.7 share: assumption
    - `feed_cost` 1e-07 mol C per m2 per s: assumption
    - `mucus_max` 0.4 share of fixed carbon: assumption (recalled, not opened)
    - `reserve_start` 0.2 mol C per mol tissue C: assumption
    - `reserve_keep` 0.3 mol C per mol tissue C: assumption
    - `cost_tissue_kj` 100.0 kJ per mol C built: assumption
    - `starve_rate` 0.02 per day: assumption
    - `dead_below` 0.05 share: assumption
    - `reach_cells` 3.0 fine cells of 3 mm: assumption
  - `[stony]` of `species/pocillopora_damicornis/species.toml`:
    - `calc_k` 0.024 mol CaCO3 per m2 tissue per day at omega - 1 = 1, saturating light: assumption (recalled, not opened)
    - `calc_n` 1.0 -: owner's decision
    - `calc_dark` 0.33 share of the rate in saturating light: assumption (recalled, not opened)
    - `calc_light_half` 100.0 umol photons per m2 per s: assumption
    - `cost_calc_kj` 50.0 kJ per mol CaCO3: assumption
    - `skel_density` 2000000.0 g per m3: assumption (recalled, not opened)
    - `skel_fill` 0.5 share of a cell's volume: author's call
    - `branch_radius_cells` 2.0 fine cells of 3 mm: sprite brief
    - `fork_every_cells` 8.0 fine cells of 3 mm: assumption
    - `fork_half_angle_deg` 35.0 degrees: assumption
    - `phototropism_deg` 10.0 degrees per cell: assumption (recalled, not opened)
  - `[soft]` of `species/pulsing_xenia/species.toml`:
    - `c_per_m3` 2000.0 mol C per m3 of stalk: assumption
    - `stalk_width_cells` 3.0 fine cells of 3 mm: sprite brief
    - `stalk_max_cells` 20.0 fine cells of 3 mm: assumption
    - `polyps_max` 12.0 polyps per stalk: assumption
    - `polyp_area_m2` 0.0002 m2: assumption
    - `grow_margin` 0.2 share: assumption
    - `shrink_at` 0.7 share: assumption
    - `spread_cells` 8.0 fine cells of 3 mm: assumption
    - `pulse_gain` 4.0 - (the boundary layer is divided by 1 + gain): assumption (recalled, not opened)
    - `pulse_cost` 5e-07 mol C per m2 crown per s: assumption
  - Pigments (absorbs at, width; emits at, width; yield; peak absorption 20 m2 per mol host C each), all assumptions:
    - Pocillopora pink: absorbs 560 nm, 30 nm; does not glow
    - Pocillopora pink: absorbs 560 nm, 25 nm; emits 590 nm, 25 nm, yield 0.1
    - Pocillopora green: absorbs 490 nm, 25 nm; emits 515 nm, 20 nm, yield 0.5
    - Xenia cream: no pigment and no glow simulated (no source found).
  - The world file (format 4, still open) gains the corals (species, colonies, the fine cells
    they stand in, per layer) as its last field, and the parameters gain `[coral]`. A tank
    from format 2 or 3 gets the two built-in species, no colony and the default `[coral]`.
  - What this does to results: nothing. No coral exists yet, and the two pinned step tests
    keep their constants on the saved bytes without the corals' part.
- 2026-12-05: stage 2 Task 11, correction of a frozen coral value before any coral was
  simulated: `peak_m2_per_mol_c` of the three Pocillopora pigments 20 -> 0.2 m2 per mol host C.
  Reason: its stated basis is "a strongly coloured coral absorbs about a quarter of the light
  in its pigment's band". With `host_c_m2` 1.5 mol C per m2 the light passes an optical depth
  of peak x 1.5: at 20 that is 30 (everything absorbed), at 0.2 it is 0.3 (26% absorbed). The
  value 20 was a slip of a factor of 100 against its own basis. Still an assumption.
- 2026-12-05: stage 2 Task 11, new rules, no new parameter: coral cells stop light, coral
  faces are lit, host pigments screen the light.
  - A fine cell taken by a coral (skeleton, stalk, dead skeleton) stops the beam like rock
    (owner's decision S1: crowns cast no shade). Water under it holds the front share
    `light.scatter` of its row's unshadowed light, as under any overhang.
  - The tissue of a coral cell is lit like a rock surface: none if no neighbouring fine cell
    is open water; otherwise per band the larger of the water directly above (or `scatter x`
    the mean of its water neighbours) and `scatter x` its row's unshadowed light.
  - A host pigment absorbs along a bell around its peak; the light that reaches the
    symbionts is the face's light times `exp(-absorption x host carbon per m2)` per band.
    What a pigment glows is not put back into the simulated light (the view shows it).
  - The open water's mean light counts open water cells only.
  - What this does to results: nothing while no coral exists (the pinned step tests keep
    their constants).
- 2026-12-05: stage 2 Task 12, new rules, no new parameter: the current and the exchange
  follow the corals' shapes.
  - An environment cell of water counts as filled when corals take at least 2 of its 4 fine
    cells. A filled cell is no water to flow through, to exchange with, to settle from or to
    land from: rock and sand beside it lose that face (a rock surface keeps its exchange with
    the water in front of and behind it), sand under it is no longer flushed, and nothing
    lands on what lies under it. One fine cell of coral in a cell changes none of this.
  - When a coral's shape changes, the water stands still at once in cells of the slice that
    became filled; the current of the whole slice is computed anew on the last step of that
    tank day (once, and only after a change; the log gets `FlowRefreshed`). The front layer
    has no flow field: its water takes the slice's row means, and stands still in its own
    filled cells.
  - Measured once: `compute_flow` for the reference tank (216 x 90 cells) takes 1.2 s, so
    the solver is not warm-started from the previous flow (the plan's limit for that was 2 s).
  - What this does to results: nothing while no coral exists (the pinned step tests keep
    their constants).
- 2026-12-05: stage 2 Task 13, new rules, no new value: the coral's body, once a minute, with
  closed books (`coral/body.rs`; eight new reactions in `reactions.rs`).
  - A patch is a coral fine cell that touches open water; its tissue area is 3 mm x the
    colony's depth x `area_factor`. A colony is as deep as it is wide, at least
    `depth_min_m`, at most its layer. All patches of a colony share one reserve.
  - Per patch: the polyps move towards the level asked for (out over `extend_s`, in over
    `retract_s`); light passes the host's pigments, the symbionts absorb it (the brown
    pigment of the microbes, `light.pigment_peak`); carbon is fixed at the least of the light
    (`light.quantum_yield`), the symbionts' capacity (`pmax`, less the stressed share) and
    the oxygen that can leave through the boundary layer (`o2_excess_max`). Unused photons
    and heat above `temp_max` raise the stress, `repair` lowers it; above `bleach_at`
    symbionts are shed.
  - Per colony: symbionts grow on what they fixed beyond their upkeep, as far as nitrogen
    and phosphorus allow (from digested food first, then ammonia, then nitrate at
    `microbe.cost_no3`); the rest goes to the reserve. Feeding clears water of particles and
    drifting microbes (`clearance`, `assim`). Upkeep, extension and feeding are paid by
    burning the reserve; what cannot be paid costs host tissue at `starve_rate`. Mucus takes
    `mucus_max x` the asked level of the carbon that reached the reserve. A reserve above
    `reserve_keep` rebuilds thin host tissue (`cost_tissue_kj`). Below `dead_below` of its
    full host tissue a colony dies: tissue to particles, reserve to dissolved organic
    carbon; a stony skeleton stays as dead skeleton, a soft coral's cells become water.
  - All colonies together take at most `coral.uptake_share` of any field of the open water
    and of the drifting microbes per coral step.
  - A frag: a stony disc of `branch_radius_cells` (13 fine cells) or one stalk 3 by 4 fine
    cells, on rock or sand; its tissue, a reserve of `reserve_start` and its skeleton come
    in through the ledger as imported.
  - Until Task 15 every patch asks for the naive levels (extend 0.5, feed 0.5, mucus 0.1,
    pulse 0.5, the rest 0).
  - Unit text corrected: `ros_k` is used as stress per day while every absorbed photon goes
    unused (its unit read "-").
  - Measured once: 2.7 microseconds per patch and coral step (1,391 patches, 180 colonies).
  - Scale check by hand, no value changed (`long_scale_check_of_production_against_upkeep`):
    under the lamp at full power (PAR 295 to 299 at any depth of the clean tank) a directly
    lit patch fixes 1.95 and burns 1.69 micromol C per m2 of tissue per second. The lamp is
    at full power 7 of 24 hours and ramps for 2, so over a day a lit patch fixes roughly 0.7
    and burns 1.69 on average: about 40% of its upkeep. Patches lit from the side get 30% of
    that light. Feeding adds about 0.02 at 0.01 mol particle carbon per m3. With the frozen
    values a frag therefore lives off its reserve (about 4 days of upkeep) and then starves
    at 2% of its tissue a day. This is not corrected here: which of the assumptions is off
    (light per tissue area through `area_factor`, the symbionts' absorption, `maint_host`,
    `sym_c_m2`, `pmax`) is a calibration against measured coral production and respiration,
    which no opened source supports yet. Open for the owner.
- 2026-12-06: the corals' motion in `palette.js` (Stage 2 Plan C1, Task 8), all display choices:
  `EASE_MS = 10000` (a value from the stream eases to the next over one step of tank time on live
  pace), `LEAN_SLIGHT_M_S = 0.05` and `LEAN_STRONG_M_S = 0.2` (the colony current from which a coral
  leans slightly and strongly), `FLUTTER_SHARE = 0.25` (share of the time a polyp shows the next
  weaker lean strip), `FLUTTER_HZ_PER_M_S = 4` (flutter cycles a second per m/s of current) and
  `XENIA_BEATS_PER_MIN = 36` (a fully pulsing xenia; an assumption, real ones beat about 30 to 45 a
  minute, recalled, no source opened).
- 2026-12-06: the tissue blend in `palette.js` (Stage 2 Plan C1, Task 9), display choices:
  `HOST_OVER_SKELETON = 0.35` and `SYMBIONT_COVER = 0.6`; see the section "Display: corals in the view"
  at the end.
- 2026-12-06: the lamp's fixture, the glass rim, the cabinet and the room (`surround.js`; stage 2
  completion, Task 19), all display choices. The bar of one segment per channel and
  `LAMP_BAR_ART_PX` (fit.js) go; `CABINET_FRONT` (palette.js) is no longer drawn.
  - The room `ROOM` = #05090A (it was black), as in the mock-ups the owner accepted.
  - The fixture: a housing `LAMP_HOUSING_ART_PX` = 10 art pixels high in `LAMP_HOUSING` = #15191b,
    `LAMP_LENGTH_SHARE` = 0.8 of the tank's length, hanging `LAMP_GAP_ART_PX` = 8 art pixels above
    the tank's rim, with a glow strip `LAMP_GLOW_ART_PX` = 2 art pixels high under it. It is drawn
    only with `LAMP_ROOM_ART_PX` = 20 art pixels or more above the tank. The glow's colour is the
    channels' screen colours at full level (as before: the tank's converter on a perfect white under
    the channel's light alone) times their levels, added and clipped; black when all are off.
  - The glass rim: `RIM_ART_PX` = 2 art pixels in `RIM` = #3b4548.
  - The cabinet: a top edge `CABINET_TOP_ART_PX` = 4 in `CABINET_TOP` = #2b3033, two doors in
    `CABINET_DOOR` = #1c2022 parted by a seam `CABINET_SEAM_ART_PX` = 1, and a plinth
    `CABINET_PLINTH_ART_PX` = 8 in `CABINET_PLINTH` = #101315.
  - No simulation outcome is involved.
- 2026-12-06: the scene as a box with depth, the rock as one rounded body and one sand bed
  (`scene.js`; stage 2 completion, Task 15), display choices, picture only. New in `palette.js`:
  - `HAZE` = 0.25: a thing at depth d is drawn mixed toward the back pane's colour of its picture
    row by HAZE × d. Source: the brief of Task 15.
  - `SHAFTS` = 0.08: the light shafts' strength in linear screen colour at the full lamp, times the
    lamp's level, none when it is off. Source: the brief of Task 15.
  - `SIDE_GLASS` = 1.5: the side glass shows 1.5 times the back pane's light, so the box reads.
    Source: display choice.
  - `SURFACE_SHOWS` = 0.3: the underside of the water surface shows 0.3 of the top row's
    unshadowed light per band. Source: display choice.
  - `ROCK_TEXTURE`, `ROCK_PIT` and `ROCK_PIT_BELOW` no longer touch the scene's rock, whose surface
    is now its body's (body.js); the front layer's rock in the coral scene keeps them for now.
  - No simulation outcome is involved.

## 2026-12-05: Stage 2 Plan A, Task 14: calcification and growing branches

No parameter value changed. New rules that read the frozen values:

- Calcification (`coral::skeleton::calcify_rate`): none at aragonite saturation 1 or below, otherwise
  `calc_k × (omega − 1)^calc_n × (calc_dark + (1 − calc_dark) × par / (par + calc_light_half))`, per m² of
  tissue per day, under living tissue only (in proportion to the tissue left, up to full cover).
  It takes one calcium, one carbon and two of alkalinity from the open water per mol, within the colony's
  share of calcium and carbon, and burns `cost_calc_kj` per mol from the reserve. It is paid after upkeep
  and tissue: a colony that cannot pay its upkeep, or that dies in the step, lays nothing down.
- Growth (`coral::skeleton::grow`, once an hour): a tip advances one 3 mm cell when the skeleton laid down
  fills all cells the colony would then have (`skel_fill`, `skel_density`, the colony's depth).
- The molar mass of CaCO3 is 100.0869 g/mol (was written 100.09).

Rulings where the plan was open:

- "The brightest tip first" is judged by the light three fine cells ahead of the tip, not at its place:
  the tip's own cell is inside the coral and dark.
- The tip's disc may not touch the bottom row either (the plan names the edge and row 0).

## 2026-12-05: Stage 2 Plan A, Task 15: the colony's network

No parameter value changed. New rules that read the frozen values:

- Every patch runs its colony's network every step (`Corals::sense`) on twelve inputs
  (`coral::brain::patch_inputs`): light now, remembered light, flow, food, touch, another colony within
  `body.reach_cells`, extension, symbionts per host tissue, stress, reserve per tissue, warmth, 1.
  The references of the scaled inputs (10 and 100 µmol photons/m²/s, 0.05 m/s, 0.05 mol C/m³, 0.05, 0.1,
  5 degrees) are fixed in the code, as the microbes' are; they are scales, not measured values.
- Polyps now move every step (10 s) instead of once a minute, by `body.extend_s` and `body.retract_s`;
  touch fades with `coral.touch_fade_s`; the remembered light follows with `coral.light_memory_h`.
- A disturbance (`Corals::disturb`) costs a patch `coral.disturb_loss` × its extension of its tissue.
- A frag's network answers the naive levels. Where the naive level is 0 (attack, expulsion, spawning) the
  network answers 0.0001, as `Net::flat` does for the seed strains: a naive coral expels symbionts at one
  ten-thousandth of `expel_max`. Before this task the body was fed exact zeros.
- Strains mutate as before (`mutating_strains_is_unchanged`); `perturb_net` now takes the network alone.

## 2026-12-05: Stage 2 Plan A, Task 16: pulsing xenia

No parameter value changed. New rules that read the frozen values:

- A soft coral's stalk is tissue throughout: every fine cell of it holds `soft.c_per_m3` × its volume of
  host tissue (0.54 mmol C per cell at 3 cm depth), inner cells included, and a frag comes so. Inner cells
  cost upkeep and can starve and be rebuilt; they take nothing in. For a soft coral `body.host_c_m2` is
  no longer read.
- Shape, once an hour (`coral::soft::reshape`): tissue for more than `1 + grow_margin` times its cells adds
  a row to the lowest stalk (up to `stalk_max_cells`), else a new stalk of two rows on the nearest free
  foot within `spread_cells`; tissue for fewer than `shrink_at` times its cells gives up the top row of
  the tallest stalk.
- Polyps: `2 + height / 2` per stalk up to `polyps_max`, each adding `polyp_area_m2` of tissue area to the
  stalk's top row. Pulsing (output 6) divides the boundary layer over the crown by `1 + pulse_gain × pulse`
  and costs `pulse_cost × pulse` per m² of crown.

Rulings where the plan was open:

- For the colony to reach the growth threshold, a soft cell's tissue may thicken to
  `1 + 2 × grow_margin` times what fills it (1.4 times with the frozen margin). The factor 2 is a choice
  of this implementation, not a sourced value.
- A new stalk is also started when no stalk can gain a row because something stands above it, not only
  when all are at full height.
- A colony never gives up its last row; it dies of too little tissue instead.
- The tissue is measured against the depth the colony would have after the change.

Finding, by hand, not corrected: stalk tissue by volume is about 3.6 times the tissue the frag had by
area before this task (12 cells of 0.54 mmol against 9 surface cells of 0.20 mmol), on the same lit area.
Its upkeep rises alike: about 3.7 micromol C per m² of surface tissue per second for the host alone at
`maint_host` 0.08 per day, against a fixation of about 2 at full lamp. A xenia frag therefore lives off
its reserve and then wastes faster than Pocillopora does (see Task 13's finding). `c_per_m3`,
`maint_host` and the light per tissue area are all assumptions; the calibration is open for the owner.

## 2026-12-05: Stage 2 Plan A, Task 17: dead skeleton becomes rock

Rule (owner's decision, 2026-12-05): a dead colony's skeleton becomes rock. No parameter value changed.

- At the last step of every tank day, each 6 mm cell that holds at least 2 of its 4 fine cells as dead
  skeleton, and no living coral, becomes rock (`coral::reef_rock::ready`, `World::skeleton_to_rock`).
  The threshold of 2 of 4 is the author's call (the same half that makes a cell stop the current).
- The new rock has a surface and an inside like any rock. Their pore water is taken from the open water
  at its concentrations (amounts moved, none made). It starts without films, particles, bound phosphate
  or silicate; films settle on it from the water.
- The skeleton of the fine cells that became rock is booked as exported: rock is not in the books.
  Lone dead cells stay dead skeleton and stay their colony's.
- The open water shrinks by the new rock cells; its amounts stay but for what filled the pores, so its
  concentrations rise by the share of water displaced (the level is not raised).
- The front layer may now hold rock (only where skeleton died there); its rock has insides that run
  with the slice's. Before this task the front layer was sand and water only.

## 2026-12-05: Stage 2 Plan A, Task 18: corals by command

No parameter value changed. Rules added:

- A frag stands on rock (rock layer: a stony frag touches rock, a stalk has rock under its foot); in the
  front layer on the bed, on front rock, or in front of rock (a cell of it has rock behind it). The
  slice's sand alone holds no frag. Before this task sand in the rock layer counted as a footing.
- No frag within 2 fine cells of another colony, living or dead, nor in the surface row; the tank's
  patch limit (`coral.max_patches`) is checked before anything is placed.
- A colony taken out by command leaves the tank with all it is made of (booked as exported).
- A disturbance by command reaches the patches of one layer within 1 to 20 fine cells.

## 2026-12-05: Stage 2, coral energy calibrated against measurements

Reason: as frozen, a naive Pocillopora frag fixed a third of what it burned in a day and a xenia frag a
seventh (`long_daily_budget_of_a_frag`: one day of the default lamp, a frag as stocked on the small
tank's rock; before: 0.33 and 0.14). Both starved. The frozen values were assumptions; these are
calibrated against papers that were opened on 2026-12-05, and remain assumptions where marked.

Read:

- Lyndby et al. 2020, Mar. Ecol. Prog. Ser. 652:49, *Pocillopora damicornis* kept at 25 degrees C and
  250 µmol photons for 12 h a day: dark respiration of fed corals 0.6 ± 0.04 µmol O2 per cm² per h;
  carbon fixed at 200 µmol photons 11.05 µg C per cm² per h (fed) and 3.36 (unfed); net production
  only above 100 (fed) to 200 (unfed) µmol photons; respiratory quotient taken as 0.8.
- Moberg et al. 1997, Mar. Ecol. Prog. Ser. 157:53: gross production over respiration on 24 h was 0.9
  for *P. damicornis*; the normal range they cite for Pocillopora is 0.8 to 3.5.
- Kremien et al. 2013, PNAS 110:8978, *Heteroxenia fuscescens*: pulsing raises respiration 2.06 times
  and gross photosynthesis 7.11 times (closed chamber); production over respiration 8.3 while pulsing,
  1.17 to 5.08 in nine corals that do not pulse.
- Not read: Enríquez, Méndez and Iglesias-Prieto 2005, on scattering in coral skeletons. Only a search
  result's summary of it was seen: symbionts in a coral absorb 2 to 5 times the light of isolated
  ones, through scattering in the skeleton.

Changed:

| | was | is | basis |
|---|---|---|---|
| `[stony] light_gain` (new) | 1 (none) | 4.0 | Enríquez's range; with it a frag in the reference tank's current fixes 2.5 to 3 µmol C per m² tissue per s at noon, Lyndby's fed corals 2.56 at 200 µmol photons |
| `[body] pmax`, both species | 2.5 | 6.0 per day | the capacity no longer caps a lit patch under the default lamp (Lyndby: about 2.2 per day at 200 µmol photons, still rising); assumption |
| `[body] maint_host`, Pocillopora | 0.08 | 0.035 per day | upkeep about 1.0 µmol C per m² per s, three quarters of Lyndby's respiration in carbon (1.33); the share is an assumption |
| `[body] maint_host`, xenia | 0.08 | 0.01 per day | a stalk is tissue by volume; a resting frag fixes about 3 times what it burns at noon, inside Kremien's 1.17 to 5.08; assumption |
| `[soft] pulse_gain` | 4.0 | 6.1 | Kremien's 7.11 times, taken as still water |
| `[soft] pulse_cost` | 5.0e-7 | 2.0e-6 mol C per m² crown per s | a fully pulsing frag burns twice a resting one (Kremien: 2.06) |

Rule changed: a soft frag is stocked with symbionts on its polyps too (`sym_c_m2` on the crown's area,
not only on the stalk's faces); before, the crown caught light with almost no symbionts on it.

Format: `Stony` gained a field, so a format 4 file written before this does not load. Format 4 is
still open (stage 2 is not finished); the only such file in the repository,
`worlds/reference-seed7-stage2-day110.reef`, was made again by the same migration.

After (same probe; fixed over burnt in a day, noon rates in µmol C per m² tissue per s):

| | noon fixes / burns | a day |
|---|---|---|
| Pocillopora, naive | 2.55 / 0.99 | 1.12 |
| Pocillopora, polyps fully out | 2.83 / 1.06 | 1.18 |
| Xenia, naive (half out, half pulsing day and night) | 2.73 / 1.06 | 1.06 |
| Xenia, out and resting | 2.52 / 0.75 | 1.46 |
| Xenia, out and pulsing day and night | 4.20 / 1.50 | 1.14 |

What this means and does not mean:

- Pocillopora lives a little above break-even on light, as the measured corals do (0.9 to about 1 on
  24 h); real corals make up the rest by feeding, which in this tank gives about 0.02 µmol C per m² per
  s. Growth will be slow. Under the default lamp the oxygen leaving the tissue caps its fixation, not
  the light: at 13 sites across the reference tank it fixed 2.4 to 3.1 with polyps out where the
  current is 0.18 to 0.37 m/s, and 1.45 at 0.05 m/s. A frag in slow water still starves, and so does
  one in the front layer, where the water moves slowly (0.79 naive, 0.85 with polyps out).
- Pulsing pays for xenia by day and costs by night; a network that pulses only in light would reach
  about 1.6. The naive network cannot.
- Not checked: any colony over more than one coral step in a tank. The probe holds the frag's state
  as stocked; stress from unused light, the symbionts' growth and the shape's growth are not in it.
- `o2_excess_max` (0.5 mol O2 per m³) now decides Pocillopora's production and is still an unsourced
  assumption; so are the boundary layer's values from stage 1.
- The scale check of Task 13 (`long_scale_check_of_production_against_upkeep`) and the finding of
  Task 16 describe the values before this entry.

## 2026-12-05: Stage 2 Plan B, Task 1: needs

No parameter value changed. `SpeciesDef::needs` (`coral::needs`) works out what a species needs from
the numbers that run its body; `reef info` prints them. These are results, not parameters:

| | light from | stress above | current from | up to | saturation above |
|---|---|---|---|---|---|
| Pocillopora damicornis | 104 µmol photons | 314 | 0.12 m/s | 30 °C | 1.0 |
| Pulsing xenia | 124 µmol photons | 628 | 0.02 m/s | 30 °C | none stated |

How: the smallest piece that lives as stocked (a stony coral: one patch; xenia: one column of a frag's
stalk, four cells with the polyps on the top one), polyps fully out, otherwise the naive answers, its
state held as stocked, over the 144 ten-minute steps of the default schedule in reef water at 25 °C
(the values of the body's tests, aragonite saturation 1, so nothing is laid down). "Light from" is the
PAR on the face at full power, with the default lamp's spectrum, at which the day's fixed carbon equals
the day's burnt carbon; "current from" is the same at the default lamp's full 300 µmol photons;
"stress above" is the PAR at which `ros_k` times the day's mean unused share of absorbed light equals
`repair × bleach_at`.

Ruling (the plan said 0.1 m/s): the light is searched at 0.18 m/s, the slower end of the reference
tank's current over its rock. At 0.1 m/s the oxygen that can leave the tissue (`o2_excess_max`) caps
Pocillopora's fixation at 0.91 to 0.94 of its upkeep in any light up to 2,000 µmol photons, so no
light could be stated. The need for current (0.12 m/s) says the same thing where it belongs.

Found, not acted on: Pocillopora's "stress above" (314) lies just over the default lamp's 300 at the
surface. A frag near the surface in the reference tank is close to slow bleaching by the model's own
numbers. It rests on `ros_k`, `repair`, `bleach_at` and `o2_excess_max`, all assumptions.

## 2026-12-05: Stage 2 Plan B, Task 2: values frozen

Frozen before any colony has bred or attacked, and before any hatchery run:

| Parameter | Value | Unit | Source |
|---|---|---|---|
| `[stony] mature_cells` | 60 | fine cells of 3 mm | assumption (a bush about 2.5 cm across; *P. damicornis* broods at a few cm, recalled, not opened) |
| `[body] attack_rate` | 0.2 | share of the tissue in reach per day at full attack | assumption |
| `[body] attack_cost` | 2.0e-7 | mol C per m² per s at full attack | assumption (as `ext_cost`) |

Format: the world file is format 5. A species record carries its stock of starter networks
(`SpeciesDef::stock`, compiled in from `species/<name>/stock.bin`; both files hold an empty stock until
the hatchery has run), and the corals carry the day's totals of carbon fixed, burnt and eaten. A
format 4 file is carried over by `reef migrate`: its colonies stay as they are, each species is
replaced by the program's species of the same name (one the program does not know keeps its values
and gets the three values above and an empty stock), and the totals start at zero.

## 2026-12-05: Stage 2 Plan B, Task 6: Hatchery settings

`reef hatch` raises a species' starter networks offline, by selection with mutation, no gradients.
Written before the first real run (which is Task 11 and has not happened). Every setting is the
author's call:

| Setting | Default | Meaning |
|---|---|---|
| `--generations` | 50 | generations |
| `--population` | 32 | networks per generation, one frag each in its own side world |
| `--days` | 10 | tank days a frag lives |
| `--seed` | 1 | seed of the side world, the mutations and the disturbances |
| kept | a quarter of the population, at least 1 | networks that go on unchanged, best first |
| stock | the best 16, at most the population | networks of the last generation written to `stock.bin` |
| disturbances | 3 per tank day, at steps hashed from seed and day | a touch within 6 fine cells of the frag's place (`Command::Disturb`) |
| `--water` | a new small tank's water | a world file whose open water (concentrations, drifting cells, temperature) is held |

Rules:

- The side world is the smallest tank (75 cells, 0.3 m deep) of the seed from midnight of its first
  day, stepped with the corals alone (`World::step_corals_only`): no microbe eats or grows, nothing is
  transported, the water is put back to the held values before every step of the corals' bodies, and
  the drifting cells the frag catches are booked as imported.
- The frag stands on the first fine cell of the rock layer, row by row from the top, that takes one.
- Fitness is the tissue carbon plus reserve of everything alive in the side world after the run: the
  frag and, once corals breed, whatever it bred. Nothing else is scored.
- The first generation is the naive network and mutants of it; each next one is the kept networks and
  mutants of them in turn (`dynamics::perturb_net`, the microbes' `mut_frac` and `mut_sigma`).
- The same arguments give the same `stock.bin` on any number of threads.

## 2026-12-05: Stage 2 Plan B, Task 7: larvae

No parameter value changed; `[stony] mature_cells` (frozen in Task 2) is now read. Rules
(`coral::breed`):

- Once an hour, after growth, in colony order, a living stony colony releases a larva if it has at
  least `mature_cells` cells, the mean of its patches' spawn output is above 0.5, every patch holds at
  least 90% of its full host tissue, and its reserve is above `reserve_keep` × its tissue plus the most
  a recruit starts with. A colony releases at most one larva per turn. A colony that gained cells in
  the same turn waits for the next one (its patches' answers no longer fit its cells).
- The larva settles at once as a recruit: a colony of a frag's shape on a fine cell of the parent's
  layer where a frag may be placed and the light reaches (PAR above 0 in the last light field), chosen
  among all such cells by the seed, the step and the parent's id. With no such cell, or with the
  tank's limit on patches reached, no larva is released and nothing leaves the parent.
- The recruit has the parent's species and colour form, the parent's network mutated
  (`dynamics::perturb_net`, the microbes' `mut_frac` and `mut_sigma`), no skeleton, full tissue on its
  patches and a reserve of `reserve_start` × its tissue. All of it is taken from the parent: every
  patch of the parent gives the same share of its host tissue and of its symbionts, and the reserve
  comes out of the parent's reserve. Nothing is made.
- A recruit lays down the skeleton of its own 13 cells before a tip can advance (`skeleton::grow`
  asks for the skeleton of all cells). A recruit that dies leaves its disc as dead skeleton, which
  becomes rock at the day's end with whatever skeleton it holds, none included.
- The naive network answers 1e-4 for spawning: a naive colony never spawns.

Numbers that are rules, not parameters, each the author's call: the spawn output above 0.5; every
patch at 90% of full tissue; one larva per colony and turn; and, added while building, a parent gives
at most half of its host tissue and of its symbionts to one larva (a colony of 60 cells gives about a
third; without the limit a small colony could hand over nearly all of itself).

## 2026-12-05: Stage 2 Plan B, Task 8: xenia splits

No parameter value changed; `[soft] spread_cells` is read by one more rule (`coral::breed::split`):

- When a soft colony starts a new stalk (`coral::soft::reshape`) and that stalk stands more than half
  of `spread_cells` fine columns from the nearest other stalk of its colony, the stalk becomes a colony
  of its own: its cells, the parent's species and colour form, the parent's network mutated, and a
  share of the parent's reserve equal to its share of the tissue. Half of `spread_cells` is the master
  plan's rule. With the default 8 a stalk must start 5 or more columns away; a stalk starts at the
  nearest free foot, usually right beside its colony (3 columns), so a split needs the near feet taken.
- With the tank's limit on patches reached the stalk stays part of its colony.
- Ruling while building: a stalk that has just started holds no tissue (the body builds it later), so a
  colony made of it alone would hold nothing and die at its first coral step. The leaving stalk
  therefore takes its share of the colony's host tissue and symbionts by cells with it: what its cells
  lack of that share, the parent's cells give, each the same share of its own. Nothing is made.

## 2026-12-05: Stage 2 Plan B, Task 9: attack

No parameter value changed; `body.reach_cells`, `body.attack_rate` (0.2 per day) and
`body.attack_cost` (2e-7 mol C per m² per s) are now read by rules:

- A patch that touches water and has a patch of another living colony of its layer within
  `reach_cells` (`Corals::contacts`) pays `attack_cost` × its attack output × its area per second, as
  upkeep. Without a victim in reach attacking costs nothing.
- In every coral step, after all budgets, each such patch takes `attack_rate` × its attack output ×
  the step's share of a day off the host tissue and the symbionts of every patch in its reach. The
  tissue becomes particles in the open water; the attacker gains nothing.
- Known: the naive network answers 1e-4 for attack (`Net::flat`'s floor), so a naive colony damages a
  neighbour in reach by a ten-thousandth of the rate (0.002% of the tissue per day and attacking patch)
  and pays a ten-thousandth of the cost.
- Rulings while building: patches inside a colony (no water at them) neither attack nor pay; several
  attackers on one patch take their shares one after the other, in the contacts' order; a colony that
  died in the step neither attacks nor is attacked in it. `CoralAttacked` is raised for a pair of
  colonies in the first coral step of a tank hour only, and its `lost_c` is that one step's loss, not
  the hour's (the attack itself runs in all 60).

## 2026-12-05: Stage 2 Plan B, Task 10: the day's totals, feeding in fast forward

No parameter value changed; `equipment.feed_g_per_100l_day` (0.5 g) and `equipment.food_c` are read by
one more rule (`serve::maintenance`):

- The corals' bodies add up, per tank day, the carbon all colonies together fixed, burnt and ate
  (drifting cells caught plus particles' carbon taken in): `Corals::today`. At the day's last step it
  becomes `Corals::yesterday`; the `corals` log row carries yesterday's as `"day"`.
- Fast forward, and the settling days of `reef migrate`, feed the corals once a tank day, at 12:00:
  the carbon they ate the day before plus the carbon they burnt beyond what their symbionts fixed,
  as grams of food (`food_c` mol C per g). The limit is the existing `feed_g_per_100l_day` for the
  tank's gross litres (the litres the feeder is sized by). No living colony, no food. The key holder's
  feeder comes back afterwards; the dosers are not touched.
- Rulings while building: the meal is set at the start of the fast forward and again at the first
  step of every tank day (a step number divisible by 8,640); it is set directly, not by command, so
  no action the key holder never took is recorded. A tank's first day with corals has no "yesterday":
  it is fed nothing that day.

## 2026-12-05: Stage 2 Plan B2: values frozen

Frozen in Task 1's commit, before any outcome under them was seen. World files are format 6.

| Name | Value | Unit | Source |
|---|---|---|---|
| `equipment.lamp_height_m` (new) | 0.21 | m above the water | Red Sea's PAR map of the ReefLED 90 is taken with the fixture 21 cm above the water. Read 2026-12-05 as a search result's summary of Red Sea's product page; the page itself was not opened |
| `equipment.surface_par` | 500.0 (was 300.0) | µmol photons/m²/s at full power | Red Sea lists the ReefLED 90 at about 500 at the surface and 150 at 50 cm (same reading: a search result's summary, page not opened). Decided by the owner 2026-12-05: the default lamp is as strong as a high-end fixture |
| `body.sym_loss` (new, both species) | 0.01 | share of the symbionts per day | assumption. Cunning et al. 2017's coRal has a symbiont turnover of 0.03 per day with 90 % recycled (0.003 net); taken higher so that water without nutrients shows within weeks |

- No rule reads `lamp_height_m` or `sym_loss` in this commit: Task 2 (the lamp's light thins with the
  distance from it) and Task 3 (symbionts are lost a little every day) do.
- A tank saved before (format 5 or older) loads and keeps running: the upgrade adds the lamp's height
  (0.21 m) and gives every species the built-in species' `sym_loss` of the same name (0.01 for a species
  the program does not know). It keeps the tank's own `surface_par` and its lamp: loading never changes
  a tank's light.
- Ruling while building: the lamp is equipment, sized from `surface_par` when a tank is made, so
  replacing the parameters alone would leave an old tank at 300. `reef migrate` without `--keep-params`
  therefore also replaces the lamp by the default one of the new parameters, if the tank's lamp is still
  the default one of its own parameters; caps, schedule and moonlight stay. A lamp that is not the
  default one is kept, with a note. `reef migrate --keep-params` keeps both.

## 2026-12-05: Stage 2 Plan B2, Task 2: the lamp's light thins with the distance from it

No parameter value changed; `equipment.lamp_height_m` (0.21 m, frozen in Task 1) is now read by a rule
(`light::row_profile`):

- The unshadowed light of the fine row whose lower edge lies `d` m under the surface is
  `top · through^rows · H / (H + d)`, with `H = lamp_height_m`. Before, the lamp's light was parallel
  and only the water took its share (2 % over 51 cm). In water that takes nothing, a lamp 0.21 m above
  the water leaves 0.21 / 0.708 = 30 % at 0.498 m: the 500 at the surface become about 150 at 50 cm,
  as the fixture's map says.
- The form is an assumption: the thinning of a strip of light over a long tank (one over the
  distance), not of a point (one over its square). With several fixtures side by side the fall is
  gentler than this.
- The moonlight is the lamp's own blue channels at a low level and reaches the water through the same
  rule, so it thins by the same factor.
- Everything lit from the row profile follows: shadowed water, rock surfaces, the front layer, corals.

## 2026-12-05: Stage 2 Plan B2, Task 3: symbionts are lost a little every day

No parameter value changed; `body.sym_loss` (0.01 per day, both species, frozen in Task 1) is now read
by a rule (`coral::body::budget`):

- Every patch loses `sym_loss` × its symbionts per day, on top of bleaching and expulsion and capped
  at what it has. The lost symbionts become particles in the open water, as shed ones do.
- They come back only by growing (rule 5), which takes nitrogen and phosphorus: in water without
  nutrients a coral now pales, by about 1 % a day.

## 2026-12-05: Stage 2 Plan B2, Task 4: the front layer moves with the fastest open water of its row

No parameter value changed. The rule of spec 6.3 as changed on 2026-12-05 (`flow::row_speed_open`):

- The front layer's water in row y moves with the **fastest** speed among the rock layer's open-water
  cells of that row, instead of their mean. A row without open water takes the nearest row above that
  has some, as before (0 if there is none).
- Front coral patches and the front bed's sand tops take their boundary layer from that speed.
- The short diagnostic, run once after the change on 2026-12-05
  (`cargo test -p reef-core --release long_daily_budget_of_a_frag -- --ignored --nocapture`, 14 s on a
  Ryzen 5 7600), under the new lamp with its thinning and with the symbionts' daily loss. Before this
  plan Pocillopora's daily ratio of fixed to burnt carbon in the front layer was 0.79 naive, against
  1.12 on rock; it is now 1.16 against 1.14. The test prints twelve lines:

```
pocillopora_damicornis Rock naive        : noon PAR on faces  236, fixes 2.58, burns 0.99 umol C per m2 tissue per s; a day: fixes 0.094, burns 0.082 mol C per m2 tissue, ratio 1.14
pocillopora_damicornis Rock out, pulsing : noon PAR on faces  236, fixes 2.87, burns 1.06 umol C per m2 tissue per s; a day: fixes 0.106, burns 0.088 mol C per m2 tissue, ratio 1.20
pocillopora_damicornis Rock out, still   : noon PAR on faces  236, fixes 2.87, burns 1.06 umol C per m2 tissue per s; a day: fixes 0.106, burns 0.088 mol C per m2 tissue, ratio 1.20
pocillopora_damicornis Front naive        : noon PAR on faces  234, fixes 2.65, burns 0.99 umol C per m2 tissue per s; a day: fixes 0.096, burns 0.082 mol C per m2 tissue, ratio 1.16
pocillopora_damicornis Front out, pulsing : noon PAR on faces  234, fixes 2.93, burns 1.06 umol C per m2 tissue per s; a day: fixes 0.108, burns 0.088 mol C per m2 tissue, ratio 1.22
pocillopora_damicornis Front out, still   : noon PAR on faces  234, fixes 2.93, burns 1.06 umol C per m2 tissue per s; a day: fixes 0.108, burns 0.088 mol C per m2 tissue, ratio 1.22
pulsing_xenia Rock naive        : noon PAR on faces  222, fixes 2.94, burns 1.06 umol C per m2 tissue per s; a day: fixes 0.102, burns 0.090 mol C per m2 tissue, ratio 1.14
pulsing_xenia Rock out, pulsing : noon PAR on faces  222, fixes 4.52, burns 1.50 umol C per m2 tissue per s; a day: fixes 0.157, burns 0.128 mol C per m2 tissue, ratio 1.23
pulsing_xenia Rock out, still   : noon PAR on faces  222, fixes 2.56, burns 0.75 umol C per m2 tissue per s; a day: fixes 0.094, burns 0.063 mol C per m2 tissue, ratio 1.48
pulsing_xenia Front naive        : noon PAR on faces  220, fixes 2.91, burns 1.06 umol C per m2 tissue per s; a day: fixes 0.101, burns 0.090 mol C per m2 tissue, ratio 1.13
pulsing_xenia Front out, pulsing : noon PAR on faces  220, fixes 4.47, burns 1.50 umol C per m2 tissue per s; a day: fixes 0.156, burns 0.128 mol C per m2 tissue, ratio 1.22
pulsing_xenia Front out, still   : noon PAR on faces  220, fixes 2.63, burns 0.75 umol C per m2 tissue per s; a day: fixes 0.096, burns 0.063 mol C per m2 tissue, ratio 1.52
```

## 2026-12-05: Stage 2 Plan B2, Task 5: `reef run` feeds a tank that holds living coral

No parameter value changed; `equipment.feed_g_per_100l_day` (0.5 g) is read by one more rule
(`serve::maintenance::evaluation_meal`):

- `reef run` gives a tank that holds at least one living colony, and whose feeder has no meal times,
  one meal a day at 12:00 of `feed_g_per_100l_day` for the tank's gross litres (2.27 g for the
  reference tank's 455 L). It is set before the first step and looked at again at the first step of
  every tank day. `reef run --no-feed` leaves it out.
- A feeder that has meal times is the key holder's setting and is left alone; a tank without living
  coral is not fed. With feeding on, the run says at its start which of the three holds.
- Fast forward and the settling days of `reef migrate` keep Plan B's rule (what the corals ate and
  lacked the day before).
- Ruling while building: the meal is the run's, not the tank's. The feeder is set directly (no
  command is recorded) and comes back as the tank had it before the result is saved, as after a fast
  forward; otherwise a later `reef run --no-feed` on that result would still feed.

## 2026-12-05: Stage 2 Plan B2: automatic feeding is scaled to the corals

Decided by the owner on 2026-12-05 after Task 7's first fed run (naive frags, 10 tank days,
`reef run` feeding the feeder's full daily amount of 2.27 g): two frags ate 0.035 mmol C of an 85 mmol C
meal a day, nitrate rose from 0.1 to 58 µmol/L, phosphate from 0.004 to 3.5, nitrite stood at about 2.
"Feeding should always be scaled to what actually lives in the tank, so that overfeeding is practically
not possible."

| Name | Value | Unit | Source |
|---|---|---|---|
| `equipment.feed_share_per_day` (new) | 0.02 | mol food C per mol C of living coral tissue per day | assumption. Not frozen blind: chosen with the overfed run seen, in which the frags burnt about 3.6 % of their tissue carbon a day |

- One rule for all automatic feeding (`serve::maintenance::coral_feed_g`): the day's food is
  `feed_share_per_day` × the carbon in the tissue (host and symbionts) of all living colonies, as grams of
  food of `food_c`; at most `feed_g_per_100l_day` for the tank's gross litres; none without a living
  colony. One meal at 12:00, set anew at the first step of every tank day.
- It replaces Task 5's amount for `reef run` (the feeder's full daily amount) and Plan B Task 10's rule for
  fast forward and the settling days of `reef migrate` (what the corals ate and lacked the day before).
  The day's totals are still added up and logged; feeding no longer reads them.
- `reef run` still leaves a feeder with the key holder's own meal times alone, still hands the feeder back
  before it saves, and `--no-feed` still leaves the meal out. Live running is unchanged: the key holder
  feeds.
- Format 6 gains the value without a new number: no format 6 tank had been published. The upgrade from
  format 5 adds 0.02. The first `worlds/reference-seed7-stage2b.reef` (never committed) was made again.
- Known: two frags' ration is a few milligrams in 386 L of open water. It changes the water little, and
  the corals catch a small part of it.

## 2026-12-06: after Plan B2: the owner's decisions on its findings

Decided by the owner on 2026-12-06 on the proposals of `docs/handoff-2026-12-06.md`.

| Name | Value | Unit | Source |
|---|---|---|---|
| `stony.skel_fill` (Pocillopora) | 0.17, was 0.5 | share of a cell's volume | assumption with a derivation: a round branch of 12 mm fills 0.31 of its cells' cross-section of 12 × 30 mm, and the skeleton is about half solid |

- **`skel_fill`.** With 0.5 a tip's advance had to fill 4 to 5 cells with about 1.1 g, where 3 mm of a
  real branch weigh 0.4 to 0.5 g: about 6 mm a year against a real 1 to 3 cm. With 0.17 a cell of a
  colony 3 cm deep holds 0.92 mmol (was 2.70), a frag of 13 cells starts with 11.9 mmol of skeleton
  (was 35.1). The calcification rate is unchanged. The stock is hatched again.
- **`reef migrate` brings the program's species values.** A tank keeps the species values it was made
  with, so a changed value did not reach an existing tank. Without `--keep-params` a migration now gives
  every species the program knows by name the program's values (with a note), as it gives the tank the
  current parameters; with `--keep-params` only the stock, as before. Colonies keep what they hold: a
  Pocillopora colony carried over `skel_fill` holds about three times the skeleton its cells now need
  and grows out quickly. The reference tank holds no coral.
- **`reef migrate` judges a tank day by its mean.** Ammonia and nitrite must stay under their limits
  (3 and 1 µmol/L, unchanged) in the mean of each of the last two settling days, where before the
  highest single reading counted. A stocked tank's nitrite swings between about 0.5 by day and 1.1 at
  night (the microbes' loop) around a mean of about 0.8; a keeper's kit reads once a day.
- **Pocillopora's stress light** stays as the sheet states it (314, for a fully extended patch in even
  light at 0.18 m/s); no body number changes. Plan C states the fit at the place a frag is to stand.
- **Xenia's stock** is hatched longer (200 generations); if it still does not pulse by day, the
  hatchery's first generation gets a day-pulsing network beside the naive one.
- **Feeding.** The owner wants a higher share than 2 % tried. `reef run --feed-share <share>` feeds a
  run by another share than the tank's; the result keeps the tank's own. The number is not changed
  yet.
- **`reef run` and its feeding (two minors deferred from the Plan B2 review).** `--no-feed` now rests the
  tank's own meal times for the run as well (before, a tank with meal times was still fed, without a
  line); the feeder comes back before the result is saved, as always. The line the run prints about its
  feeding is also written to the measurement log as a note.
- **The hatchery can be taken up again.** `reef hatch … --resume` goes on from what a stopped run left in
  `--out` (`hatch-log.jsonl` and `stock-so-far.bin`, written after every generation), with the same
  settings; more generations may be asked for. A generation passes on only its best `keep` networks,
  so the result is that of a run that never stopped (unit test). Reason: a cloud session's container
  is suspended when the session idles, which killed a hatch at generation 35 of 200 on 2026-12-06.

## Display: corals in the view

Stage 2 Plan C1, Task 9, 2026-12-06: the view draws coral skeleton, tissue and tips, lit by the light
on each patch's face, and the front layer's sand and rock over the rock layer. Two constants in
`crates/reef/client/js/palette.js`, both display only: no simulation value or outcome is involved.

| Name | Value | Unit | What it does | Source |
|---|---|---|---|---|
| `HOST_OVER_SKELETON` | 0.35 | share | how much of the host's colour a patch without symbionts shows over its skeleton tile | display choice |
| `SYMBIONT_COVER` | 0.6 | share | how far a patch at full symbiont density takes on its symbiont swatch's colour | display choice |

- **The tissue blend.** Per art pixel, with s = sym / 255: reflectance = lerp(skeleton, host,
  `HOST_OVER_SKELETON` + (1 − `HOST_OVER_SKELETON`) × s), then times lerp(1, swatch, `SYMBIONT_COVER` × s)
  band by band. Full density is brownish over the host's colour, a pale patch shows the host colour, a
  bleached one is mostly the skeleton seen through the tissue. A dead cell is the skeleton tile alone.
- **Light, picture only.** A patch is lit by its face's light from the coral state picture; a cell inside a
  branch (no patch flag) by its colony's mean; a tip by its colony's nearest patch. A dead cell has no face
  light: in the rock layer it takes the light picture's value of its cell, in the front layer the front
  face's light of its row (`scatter` × the row's unshadowed light), as the front layer's sand and rock do.
  The front layer's films are not streamed, so its sand and rock show none.

Stage 2 Plan C1, Task 10, 2026-12-06: polyps come out and go in, xenia's crowns pulse, and polyps and
stalks lean and flutter with the colony's current. Three more constants in `palette.js`, display only.

| Name | Value | Unit | What it does | Source |
|---|---|---|---|---|
| `BUD_BELOW` | 0.3 | share | a xenia crown shows closed buds while the mean `ext` of its stalk's top row of patches is below this | display choice |
| `STALK_LEAN_SLIGHT` | 0.1 | px per px | how far a xenia stalk's top moves sideways per pixel of its height where the polyps show the slight lean | display choice, not yet checked in a browser |
| `STALK_LEAN_STRONG` | 0.25 | px per px | the same where they show the strong lean | display choice, not yet checked in a browser |

- **Polyps.** One per stony patch, the 3 × 3 frame's centre on the cell's lower right pixel (it reaches one
  pixel over the right and lower neighbours). Its frame by the eased `ext` (`polypFrame`), its strip by
  `leanOf` of the colony's current, mirrored for a current to the left. Flutter: while `flutter` of the
  cell's phase is above cos(π × `FLUTTER_SHARE`), which is `FLUTTER_SHARE` of each swing, the polyp shows the
  next weaker strip. It is tissue over the skeleton tile at the cell's lower right pixel.
- **Xenia.** Per stalk the stalk tile repeated from the foot up, the base piece on the lowest 4 pixel rows
  and the top piece on the highest 4 (the top piece wins on a stalk of fewer than 8 rows); each pixel by the
  patch of its cell, over plain white. Rows shift sideways by `rowShift` towards a top shift of the stalk's
  lean (`STALK_LEAN_*` × its height in pixels; the next weaker lean while its flutter is up, by the same
  rule as polyps). The crown: `polyps` polyps anchored (the frame's bottom centre pixel on the stalk's top
  pixel row, shifted with it) at even spacing over the stalk's 6 pixels and 3 either side, drawn back to
  front in a fixed order per stalk, from the pulse strip of the lean at `beatFrame` of the top row's mean
  beat time and the polyp's phase, or from the bud strip at `polypFrame` of the top row's mean `ext` below
  `BUD_BELOW`; coloured by the top row's mean `sym` and light.
- Skeleton, tissue, tips and dead cells never move. No current: upright, no flutter; no pulse: no beat.

Stage 2 Plan C1, Task 11, 2026-12-06: motes, small things drifting in the water. Three more constants in
`palette.js`, display only.

| Name | Value | Unit | What it does | Source |
|---|---|---|---|---|
| `MOTES_PER_MOL_C_M3` | 4000 | motes per mol C/m3 | motes of each kind per mol C per m3 of open water: `floor(reading × this)`, snow from `pom_c`, cells from `drift_c`; no floor above zero, so clear water has none (0.01 mol C/m3 shows 40 flakes in the whole tank) | display choice |
| `MOTES_MOST` | 400 | motes | the most motes of each kind | display choice |
| `MOTE_PX_PER_M` | 1 / 0.0015 | art px per m | how far a mote moves per metre the water moves (one art pixel is 1.5 mm) | display choice |

- A mote has a place in art pixels and one of the four sprites of its kind (`mote_snow1..4`, `mote_cell1..4`,
  1 to 3 px). It moves only with the flow picture's vector of its cell times `MOTE_PX_PER_M` and the real time
  since the last draw (at most 1 s, so a hidden tab does not make it jump): no motion of its own, none in still
  water. A mote that leaves the water or the tank is put at a random open water cell (a generator with a fixed
  seed). When the count falls the newest motes go; when it rises new ones appear at random open water cells.
  A frame without the readings, or a tank without open water, has none. A step back or another tank drops them.
- Drawn after the rock layer's corals and before the front layer, each sprite pixel lit by the light picture's
  bytes of the mote's cell as a reflectance (black in the dark). The front layer has no motes.

Stage 2 Plan C1, Task 12, 2026-12-06: the corals glow by the light their host pigments absorb. No new
constant: the numbers are the species' pigments (hello) and the simulation's bands.

- Per patch the view computes what the simulation computes (`coral::pigment_bands`, `coral::screen`): each
  pigment's absorption bell over the 16 bands, the light absorbed per band (1 − exp(−depth), the depth all
  pigments' absorption times the host carbon per m² from the `host` byte), shared among the pigments by
  their share of the depth. A pigment gives back its absorbed photons times its `quantum_yield`, spread by
  its emission bell, counted in photons (light bytes × `band_full_umol` / 255) and turned back into each
  band's light bytes; a band whose full value is 0 can show nothing and gets none. The emitted light is
  added to the reflected light before the colour conversion. The absorption is not taken out of the
  reflected light: the sprite's colour already is the tissue with its pigments.
- Only where the form's glow mask covers the pixel (alpha above 0): the green Pocillopora's tissue, tip
  and polyp masks. A form without masks glows over all its tissue, tips and polyps (the pink form's red
  protein); xenia has no pigment and does not glow. A dead cell does not glow.
- A crate test (`the_pages_pigment_bands_are_the_simulations`) and a client test
  (`pigment_bands_match_the_simulation`) hold the same 32 numbers, so the two sides cannot drift apart.

## 2026-12-06: new coral cells take symbionts from the tissue beside them

A fault, found by the long check of a stocked tank (`docs/gates-stage2.md`, "The check: a grown xenia").
No number changes.

- **The fault.** A colony's new cells were made without host tissue and without symbionts
  (`soft::reshape`, `skeleton::grow`). The body's tissue rule fills in the host, but symbionts multiply
  only where there are some (`sym_growth_max` × the cell's own symbionts), so a new cell stayed without
  for ever. For xenia the new top row takes over the crown and the light and shades the old one: on the
  day both xenia colonies of the check gained a row, the tank's fixed carbon fell from 0.80 to 0.31 mmol
  a day and stayed there, and both colonies lost reserve from then on. Pocillopora's new surface cells
  had the same fault wherever no buried tissue moved into them.
- **The rule now** (`Colony::seed_symbionts`): a new cell without symbionts takes half the symbionts of
  the nearest cell of its colony that has some (the lower index among equals); for a stony coral only
  new cells that touch water, since inner cells hold no tissue. Symbionts move, none are made. Reason:
  new tissue is grown by the tissue beside it and carries its symbionts along. **(author's call on the
  rule; the alternative, symbionts spreading into empty tissue at a rate, needs a new number)**
- **Checked in the tank:** the same run from tank day 60 with the rule. After the new rows the tank's
  fixed carbon dipped to 0.64 for two days and was back above 0.80 ten days later; both xenia colonies
  kept gaining reserve.
- Not changed: a patch that sheds symbionts under stress never reaches none (the loss is a share of what
  is there), so it can recover; after a very long bleaching the remnant is tiny and recovery takes
  months. The owner wants bleaching recoverable (2026-12-06); whether a guaranteed remnant is needed is
  part of the review of the corals' numbers against opened sources.

## 2026-12-06: coral physiology against the sources

The corals' numbers that rested on memory were checked against opened papers (five searches; what
opened and what did not is in `docs/handoff-2026-12-06-desktop.md`). The owner approved changes 1 to
5 and 7 on 2026-12-06. Every source is in the species files.

- **File format 7.** A species' body gains `reserve_max` and `sym_remnant`. A format 6 tank is carried
  over by `reef migrate` (or on loading by the tools): known species get the program's values, unknown
  ones 1.0 and 0.02.
- **1. Pocillopora's ceiling of fixation:** `o2_excess_max` 0.5 → 0.86. The most a patch fixes is then
  about 4.4 µmol C per m² tissue per s instead of 2.56. Reason: 2.56 was a rate measured at 200 µmol
  photons, mid-curve; measured maxima are about 4.4, reached at 200 to 400.
- **2. Pocillopora's upkeep:** `maint_host` 0.035 → **0.045**. **Not the approved number.** The owner
  approved 0.08 on the author's comparison of the host's upkeep alone (52 mmol C per m² a day) with the
  measured whole respiration (95 to 145). That comparison was wrong: with the symbionts' upkeep,
  extension and feeding the frag already burnt about 1.1 µmol C per m² per s, and with 0.08 it burns
  1.9, above the 1.33 measured on fed corals (Lyndby et al. 2020). In the stocked tank 0.08 put the
  Pocillopora into deficit even with polyps fully out. 0.045 gives 1.3. To be confirmed by the owner.
- **3. The reserve has a limit:** `reserve_max` 1.0 mol C per mol tissue C, both species. What is beyond
  it leaves as labile dissolved organic carbon (as mucus does). The limit's number is weakly sourced.
- **4. Skeleton and saturation:** `calc_n` 1.0 → 0.3, `calc_k` 0.024 → 0.042, so that the rate at the
  reference tank's saturation (3.2) is unchanged. This replaces the owner's first-order law of
  2026-12-05.
- **5. `sym_loss` stays 0.01**; its source text now names the opened papers.
- **7. A remnant of symbionts:** `sym_remnant` 0.02 of `sym_c_m2`, both species. Bleaching, expelling
  and the daily loss do not take a patch below it; a patch at or under it loses none. A colony that dies
  still loses all.
- **Not changed, and why:** xenia's `o2_excess_max` and `maint_host` (no measurement of xenia's rates
  was read); `calc_dark`, `calc_light_half`, `cost_calc_kj`, `skel_density` (within what was read, or
  unknown in the literature); `sym_growth_max`.
- **What follows from it:** the Pocillopora stock in the program was hatched under the old ceiling and
  holds its polyps mostly in (extension 0.15 to 0.3). Under the new values that costs it about a third
  of what it could fix. Both stocks must be hatched again; the hatchery's score (tissue plus reserve)
  now stops rising at the reserve's limit, which the hatchery's rework has to take into account.
- `tools/probe-frags`: `PROBE_N` and `PROBE_P` multiply the held water's nitrogen and phosphate.

## 2026-12-06: the hatchery takes no tissue at a touch; Pocillopora catches ten times as much

Decided by the owner on 2026-12-06, after a short seeded hatch of both species left the seeded
behaviour (`docs/handoff-2026-12-06-desktop.md`) and the cause was traced: 5 days at the hatchery's
place, seed against stock against fixed behaviours, with and without touches.

- **The hatchery's side world has `coral.disturb_loss` 0** (the tank's value stays 0.02). With it the
  seeded xenia lost 1.60 mmol C to 15 touches and fixed 1.17; without touches the seed scored 8.24
  against the stock's 8.14. Pocillopora the same: 0.82 lost by the seed, 0.39 by the stock.
- **Pocillopora's `clearance` 1.0e-5 → 1.0e-4** m³ water per m² tissue per s. Before, a frag ate
  0.010 mmol C in 5 days and fixed 1.2, and feeding cost more than it caught, so nothing paid for
  polyps out at night. Measured (read 2026-12-06): 188 ± 16 Artemia nauplii per cm² per h from about
  1000 per litre, which met 159 ± 39 % of respiration, the most of five species (Hoogenboom et al.
  2015, J. Exp. Biol. 218:3866); that is 5.2e-4 for large prey. A fifth of it for the tank's fine
  particles and drifting cells is the author's guess, an assumption. With it the frag eats 0.10 mmol C
  in 5 days at half feeding strength, about a quarter of its burning at full strength.
- **Xenia's `clearance` stays 1.0e-5.** Checked on the owner's question. Measured (results read
  2026-12-06): Xenia without added food took up 0.315 ± 0.161 mg particulate carbon per m² per h and
  4.8 ± 2.1 mg dissolved organic carbon, 15 times as much (Bednarz et al. 2012, J. Exp. Biol.
  215:3672). The particle uptake is 7.3e-9 mol C per m² per s; the model's xenia, feeding fully in the
  fed tank's water, takes about 2.5e-8. So xenia does take particles, little, and the value is not too
  low; the particle concentration of the measurement was not read, so no clearance follows from it.
  **Not simulated: xenia's uptake of dissolved organic carbon** (1.1e-7 mol C per m² per s, about a
  seventh of the model xenia's resting burn). Did not open: Schlichter 1982 and 1983 (Heteroxenia,
  dissolved matter before particles), the 2023 and 2024 studies of Xenia umbellata fed particles
  (search results: particles raised its carbon and nitrogen content; it is called mixotrophic).
- **Not changed: pulsing.** Full pulsing at 0.33 m/s adds little fixation over half pulsing and doubles
  the burning, and in the dark it only costs. The model has no gain from pulsing at night and the
  source names none; a stock that leaves night pulsing is reported as that.
- Two tests of the body no longer assume that a fed patch loses symbionts (`body.rs`: the one on
  shedding runs without food, the one on expulsion compares with a run without expulsion).
- Did not open: Houlbrèque and Ferrier-Pagès 2009 (Biol. Rev. 84:1), whose figure of 15 to 35 % of the
  daily need met by feeding is known from search results only.
- **Not yet checked in the tank:** a Pocillopora that catches ten times as much takes ten times as
  many particles and drifting cells from the water. The long check has to show what that does.

## 2026-12-07: the oxygen a coral asks for; the hatchery's score counts skeleton

After the full hatch of 2026-12-06 on `stage2-hatch` (`docs/gates-stage2.md` there, "The full hatch at
the completion of stage 2"): the hatched Pocillopora laid down no skeleton in the tank from the second
day on. No parameter's value changed.

- **Body, rule 7b (new): a colony asks for the oxygen it could burn in the step and no more.** The
  oxygen demand (`coral::body::prepare`, `bound.fields[O2]`) was upkeep + the cost of filling *all* the
  room for host tissue + skeleton + nitrate. It is now upkeep + the cost of the tissue that could be
  built in the step + skeleton + nitrate, where the tissue that could be built is the least of the
  room, the nitrogen in reach (ammonia, nitrate, food) over the tissue's N:C, the phosphorus in reach
  (phosphate, food) over its P:C, and the reserve with all carbon that could come in, above
  `reserve_keep`, over 1 + the building's burning per carbon. Source: none needed, it is bookkeeping:
  the demand is defined as the most the colony could take (`body.rs`, module text), and the old term
  was not that. Measured in the unit test: a xenia cell with room and no nitrogen in the water asked
  for 1,680 times the oxygen it burnt.
- **Why it mattered.** All colonies together take at most `coral.uptake_share` (0.25) of the open
  water's oxygen in a coral step, shared out by what each asks. A 5 cm xenia frag has room for 40 % more
  tissue (`grow_margin` 0.2), about 60 mmol C, which asked for about 12 mmol of oxygen a step; two of
  them asked for more than a quarter of the reference tank's oxygen (about 14 mmol). Every colony's
  oxygen was cut to 0.85 of what it asked. The hatched Pocillopora (polyps out 0.98) had upkeep of
  1.180e-6 mol a step against 1.177e-6 granted: nothing was left for the skeleton, and the 0.2 % of
  upkeep not paid was charged to host tissue as starvation beside a full reserve. The naive frag
  (polyps 0.50, upkeep 0.92e-6 against 1.02e-6) calcified. With one frag alone in the hatchery's side
  world the share is 1, so the hatchery never met the cut.
- **Rule 8 stays, and is now said in the spec (author's call):** upkeep that cannot be paid costs host
  tissue whether the reserve or the oxygen is short. With rule 7b that needs water whose oxygen is
  itself short.
- **The order of the budget is unchanged:** upkeep, then tissue, then skeleton.
- **The hatchery's score (the owner's ruling, 2026-12-07):** tissue + reserve + the skeleton laid down
  since the frag was set, in mol C, one carbon per CaCO3 (`hatch::side_world::score`). The weight of
  one is the carbon the skeleton holds; it is the author's choice of unit, not a fitted number. Laying
  down a mol of skeleton burns `cost_calc_kj` / 479 = 0.104 mol C of reserve, so calcifying always
  raises the score. The hatch log's generation lines carry `skeleton_gained` (mol CaCO3, the best
  frag's), the last line `seeded_skeleton_gained`.
- **The hatchery's place:** `hatch::Tank::of` and `tools/place-frags` now find the place by one
  function, `coral::place::check_place`, in the tank without its corals. Before, `Tank::of` looked for a
  free place in the tank the water was made in, which held the checks' four frags: the hatch log's
  `tank_flow_m_s` was 0.122 (Pocillopora) and 0.054 (xenia) where the frags stood in 0.228 and 0.142.
- **Both stocks must be hatched again** under the new score, the new place and rule 7b. The built-in
  `stock.bin` files were not touched.
- **`equipment.feed_share_per_day` 0.3 → 0.02** (the owner, 2026-12-07). The 0.3 of 2026-12-06 was
  chosen with small frags. With four 5 cm frags it was 2,274 mg a day (about 105 mmol C and 21 mmol N),
  of which the corals ate about 3.4 mmol C; nitrate rose from 0.18 to 59 µmol/L in 10 days and was
  still rising 8 a day. At 0.02 the same frags get about 150 mg a day. An assumption, as before. The
  upgrade from format 7 no longer sets the share (it set 0.02 to 0.3): a tank keeps the share it
  holds, and a tank migrated without `--keep-params` gets 0.02. Two pinned world hashes changed with
  the parameter's bytes (`world.rs`, both without corals; the files' lengths are unchanged).
- **The hatchery's water (the owner, 2026-12-07):** that of a tank that is not filling up. `reef hatch
  --water-log` refuses a log whose mean nitrate or phosphate of the last full day is above the day
  before's by more than 2 % of it or 0.05 µmol/L (`hatch::side_world::LEVEL_SHARE`, `LEVEL_FLOOR`:
  the author's tolerances, not measured); `--rising-water` overrides it. `tools/closing/hatch.sh` runs
  the water's tank on, 5 days at a time, until it is level, and no longer passes `--feed-share`.
- **The hatchery's food follows the tank's day (the owner, 2026-12-07):** with `--water-log` the
  particles (carbon, nitrogen, phosphorus) and the drifting cells of the side world take the course
  of the log's last full day in 144 parts of ten minutes, by the tank's time of day; every other
  field stays at that day's mean. The drifting cells are the held water's times the strains rows'
  pooled carbon over that of the day's last row. Before: the mean at all hours (particles 23.6 µmol
  C/L day and night, against 176 at noon and 0.3 by morning in the tank).
- **Not run:** no hatch, no 10-day run. One day of the corals alone from a 2-day run of the hatch's
  check tank (`tools/probe-frags`, colonies 1 and 3): the hatched Pocillopora's skeleton 124.402 →
  124.402 mmol with the old demand, 124.402 → 124.767 with rule 7b; the naive frag 124.378 → 124.664
  with either.

## 2026-12-06: the completion of stage 2 (design `docs/superpowers/specs/2026-12-06-stage2-completion-design.md`)

- **`equipment.feed_share_per_day` 0.02 → 0.3** (the owner, 2026-12-06). All coral runs since the
  parameter exists used `--feed-share 0.3`; the day's food is then about a third of the tank's daily
  nitrogen cycle. The corals were hatched and checked at this value. An assumption, as before.
- **Pocillopora's `maint_host` stays 0.045** (confirmed by the owner, 2026-12-06). The comparison
  behind the 0.08 approved earlier was wrong (point 2 of the entry that set 0.045).
- **The films' nitrate cycling stays** (the owner, 2026-12-06): a third of the tank's nitrate a day,
  with nitrite at 0.5 to 0.7 µmol/L as its by-product. No source for the films' turnover was found;
  the stage 2 report names it as an assumption.
- **Xenia's stalks are paths** (the owner, 2026-12-06: any rock surface; the grown shape is real). Two
  new numbers of the species, both assumptions: `soft.straight_steps` 3 (a stalk grows straight out
  of the surface it stands on for about a centimetre before it turns) and `soft.steer_deg_per_step`
  10 (it then turns towards the brighter side by up to 10° a step, as Pocillopora's tips do by
  `phototropism_deg`). A stalk holds on rock only; in the front layer also in front of rock. New
  stalks start at the nearest free foot along the rock surface within `spread_cells`.
- **Xenia lets pieces go** (the owner, 2026-12-06). Three new numbers of the species, all
  assumptions: `soft.let_go_per_day` 0.1 (a well-fed colony that can neither lengthen a stalk nor
  find a free foot within reach lets its outer stalk go about once in ten days),
  `soft.attach_per_hour` 0.5 (a piece adrift that touches rock with room holds on with this chance
  per tank hour), `soft.adrift_max_days` 2 (after that it dies; its tissue goes to particles and its
  reserve to dissolved organic carbon, as any coral's). A piece adrift is dormant: it neither
  fixes nor burns nor catches. One that comes to the overflow leaves the tank and is booked as
  exported. No measured rate of release or settlement was found.
- **Xenia takes up dissolved organic carbon** (the owner, 2026-12-06): `body.dom_uptake_m_per_day`
  0.13 for xenia, 0 for Pocillopora. The measured uptake is 4.8 ± 2.1 mg C per m² per h, 15 times
  the particulate uptake (Bednarz et al. 2012, J. Exp. Biol. 215:3672, results read 2026-12-06), which
  is 1.1e-7 mol C per m² per s. The model takes up what a piston of this speed passes of the water's
  labile dissolved organic matter, through polyps that are out; the speed is the measured uptake over
  an assumed 75 µmol/L of dissolved organic carbon (the measurement's concentration was not read: an
  assumption). The carbon goes to the reserve; the nitrogen and phosphorus that come with it are
  given off as ammonia and phosphate at the tissue. In the reference tank's water (30 to 125 µmol/L
  labile dissolved organic carbon) that is 0.5e-7 to 1.8e-7 mol C per m² per s, a tenth to a quarter
  of the model xenia's resting burn (about 8e-7): the budget stays as it is, and neither `clearance`
  nor `maint_host` was changed. The ratio of 15 to the particle catch does not hold in the model,
  whose xenia catches more particles and drifting cells (about 2.5e-8) than the measured animal.
  Pocillopora takes none for want of a measurement.
- **A frag from the shop is a small grown coral of about 5 cm** (the owner, 2026-12-06). Pocillopora: a
  piece laid out by the species' own growth geometry (`branch_radius_cells`, `fork_half_angle_deg`),
  forking after 0.7 of `fork_every_cells` (the shortest way a growing branch goes before it forks),
  until it stands 5 cm high: 17 or 18 fine cells, four live tips. Xenia: a stalk of 17 steps straight
  out of the rock and up to two more of 14 steps on the nearest free feet. Filled cell by cell as the
  small frag was. `AddCoral`, the fit and the count of places, the hatchery and `tools/place-frags`
  set this frag; a recruit stays the small one. A xenia frag holds on rock only (in the front layer
  also in front of rock), no longer on the front bed's sand. In the smallest tank one whole frag's
  ration at the feeding share of 0.3 can come up against the feeder's daily limit.
- **The corals reach three times as far for phosphate** (the owner, 2026-12-06: growth close to
  full at 0.3 µmol/L phosphate, the tank's water as it is). New number of both species,
  `body.po4_reach` 3.0: the tissue takes up phosphate as if the boundary layer brought three times
  what molecular diffusion through it brings. **Author's call until Godinot et al. 2009 is read; an
  assumption.** It is the smallest round value at which a patch in bright, moving water with food
  and nitrogen to spare gains at 0.3 µmol/L at least 0.8 of the tissue it gains at 2 µmol/L
  (`body.rs`, `growth_at_0_3_umol_phosphate_is_at_least_four_fifths_of_full`): Pocillopora 0.96
  (0.67 before), xenia 0.87 (0.30 before). At 2 µmol/L neither grows faster with it: there growth
  was not limited by phosphate before either. Why the reach and not the other two levers:
  `k_po4` (0.1 µmol/L) stays, because at these levels the uptake is nearly the diffusion's reach
  times the concentration, and even a half-saturation of zero gained only 1.07 (Pocillopora) and
  1.3 (xenia) times; the phosphorus per carbon grown stays Redfield's 1/106, because coral tissue
  is booked at that ratio throughout the books (`inventory::biomass_elements`), and no opened
  source gave a coral ratio. What was read on 2026-12-06: the phosphate uptake of *Stylophora
  pistillata* saturates in the Michaelis-Menten form and is greatest at 3 µmol/L, tested from 0 to
  4; its half-saturation for phosphate is twice that for ammonium, its greatest rate half
  (Godinot et al. 2011, J. Exp. Biol. 214:2749, results text; the table of the constants did not
  open); 3 µmol/L "corresponded to the plateau" of Godinot et al. 2009 (Godinot et al. 2011, PLoS
  One 6:e25024); corals of five species, *P. damicornis* and the xeniid *Heteroxenia* among them,
  were kept for weeks at under 0.1 µmol/L phosphate, and *P. damicornis* took up nitrogen and
  phosphorus in a ratio of about 9 (Ezzat et al. 2016, Sci. Rep. 6:31768). Did not open: Godinot et
  al. 2009 (Limnol. Oceanogr. 54:1627; the publisher refused), Ferrier-Pagès et al. 2016 (Ecol.
  Monogr. 86:262). Note: the sources' uptake keeps rising to 3 µmol/L; the model's now meets the
  need of full growth below 1 µmol/L. A format 7 tank takes the program's value for a known
  species, 1.0 (diffusion alone) for an unknown one.

- **Plumes from corals** (the owner, 2026-12-06: "computing it once a day when corals exist would be
  enough"). New section `[plume]` with one number: `plume.spread_m2_s` 1e-4 m²/s, the random
  spreading of the water that has passed a coral while it is followed through the current (an
  assumption: well above molecular diffusion, about 1e-9, as small eddies stir; no measured value for
  a reef tank was found). The footprint of each colony is followed by 128 tracer points for one tank
  length, or at most the time to cross the tank at 1 cm/s, or until they leave through the overflow
  (both assumptions, in the code). A tank of format 7 gets 1e-4 when it is carried to format 8.
  In the smallest tank with three naive frags at night the plume's largest oxygen excess is about
  0.02 % of the pool's oxygen. Everything taken up or given off is still booked against the pool.
- **The feeding share in migrated tanks** (spec 4.4; the author's call that the migration does it): a
  format 7 tank whose `equipment.feed_share_per_day` is still the old default 0.02 gets 0.3 when it is
  carried to format 8, and the upgrade says so in its notes. A tank that holds any other share keeps it.

## 2026-12-07: the night's picture (display constants)

Display choices, in `crates/reef/client/js/night.js`; nothing in the simulation reads them.

- `NIGHT_FLOOR` = 0.10, `NIGHT_DESATURATE` = 0.55, `NIGHT_TINT` = [0.62, 0.78, 1.0]: the look of
  `docs/art/ui/mockups-2026-12-06/night-light.html`, which the owner accepted. `NIGHT_FLOOR` is lit
  sand's brightness on the screen at no light (about 26 of 255), not a linear multiplier.
- `NIGHT_BELOW` = 0.3 (the brief had 0.05; the author's call, for the owner to confirm on the
  screenshots in `docs/art/ui/screens-2026-12-07/`). With 0.05 the picture got darker at dusk and
  lighter again at night: in the tank as drawn, lit sand under the full lamp is about 70 of 255, so
  at 5 % of the lamp it is about 10, below the floor's 26. With 0.3 the floor fades in slowly enough
  that more lamp light is never a darker picture.
- The coral state picture carries a gain for its light bytes (one byte after the last cell, the
  gain's power of two, at most 64), as the light picture has had; without it moonlight on the corals
  was 0 to 5 of 255 and showed as bands. The page takes the light picture without rounding it back
  to bytes.

## 2026-12-07: xenia's shop frag is a short stalk

- `coral::frag::SOFT_FRAG_M` = 0.015 m, new (the owner, 2026-12-07: the frag as the animal is; a
  frag that runs at a loss is not realistic). A xenia shop frag's first stalk stood 5 cm
  (`SHOP_FRAG_M`, which Pocillopora keeps); it is 15 mm now, the others four fifths of that. Source:
  Halász, McFadden, Toonen and Benayahu 2019, Zootaxa 4652:201 (read 2026-12-07), the neotype and
  further colonies of Xenia umbellata: 15 to 22 mm high in all, the stalk 5 mm long and 8 mm wide or
  branches of 7 to 15 mm, polyps of 4 mm with tentacles of 3.5 to 5 mm (preserved, so contracted).
  15 mm is the longest branch measured. No other value was changed: a stalk still carries two
  polyps and one more for every two steps (four on the first stalk now, ten before).
- Looked at with `tools/probe-frags` (the corals alone in the live tank's water of day 38, three
  days): a 5 cm frag lost 1.2 to 1.4 mmol C of reserve a day out of 24 to 30. The 15 mm frag with
  the stock network gains 0.06 mmol a day on 4.4 and its tissue and symbionts grow; with the naive
  network and its polyps half out it loses 0.24 a day, fully out 0.08 a day, less each day as its
  symbionts grow (0.028 to 0.034 per host carbon in three days). Not looked at over more days.

## 2026-12-07: the Pocillopora shop frag, checked against measurements (no value changed)

- The owner asked whether the Pocillopora shop frag (one stem that forks once in 5 cm) should
  become a clump of more branches, if a source says so. Read 2026-12-07: Paz-García,
  Aldana-Moreno, Cabral-Tena, García-De-León, Hellberg and Balart 2015, Oecologia, DOI
  10.1007/s00442-014-3199-9, Fig. 2 (means of 14 and 16 colonies of the P. damicornis
  morphospecies at a high-flow and a low-flow site in the Gulf of California, read off the bars):
  branch diameter about 11.7 to 12.6 mm, distance among branches about 8.9 to 10.7 mm, the
  distal portion of a branch about 5.3 to 7.0 mm.
- The simulation's branch is a disc of `branch_radius_cells` = 2 fine cells, about 12 to 15 mm
  across, and a frag's two arms stand about 19 mm apart from centre to centre at its top (5.6
  cells each at 35 degrees to either side), a gap of about 7 mm. A piece 5 cm high and wide has
  room for two to three such branches. The frag agrees with the measurements; it was left as it is.
  That it draws as a vase is the picture's matter, not the shape's.

## 2026-12-07: a coral's calcification meets its neighbours' plumes (no parameter changed)

- The whole-branch review found that a plume's inorganic carbon, alkalinity and calcium reached
  the films but not the corals: every patch calcified at the open water's aragonite saturation
  (design 4.5 says a patch meets them). The owner, 2026-12-07: it should be in if it is what
  happens in a real tank. It is: a calcifying colony takes alkalinity and calcium out of the water
  that passes it, and what stands downstream meets water of a lower saturation.
- Now each patch's saturation is the open water's plus the slope of the saturation in the three
  quantities times the plume's excess at the patch's cell (never the colony's own plume). The
  slope is found once a step by one more solve of the carbonate system for each of the three;
  for a plume that took 2 % of the alkalinity it is within 2 % of the full solve's change
  (`a_patch_in_a_calcifying_neighbours_plume_meets_a_lower_saturation`). No new parameter.
- Not measured: how large the effect is in a stocked tank over days (no long run was made for it).

## 2026-12-07: the keeper's advice (new file `crates/reef/params/advice.toml`)

New parameters for the server's advice (keeper panels design), in their own file: the
simulation never reads them, and `default.toml`'s parameters are saved inside every tank, so a
new section there would have needed a new save format. Entered before any advice was seen.

- `limits.no3` 0.16 mol/m³ (10 mg/L NO₃⁻), `limits.po4` 0.00105 (0.1 mg/L PO₄³⁻),
  `limits.tan` 0.0118 (0.2 mg/L as NH₃), `limits.no2` 0.0043 (0.2 mg/L NO₂⁻): from hobby
  guidance (LiveAquaria, Reef Builders, a reef parameter table, Borneman as quoted), read on
  2026-12-07 as search-result summaries; the pages were not opened. Cited but not checked.
- `change.target_share` 0.8, `change.min` 0.05, `change.max` 0.25, `trend.days` 3: the
  design's own choices.

## 2026-12-07: the eye adapts in the physiological cone space (display only)

- `BRADFORD` is replaced by `CONES`, the Hunt-Pointer-Estevez cone matrix normalised to the
  equal-energy white (CIECAM02; quoted from memory, not opened). Reason: Bradford's sharpened
  middle cone answers deep blue light with a strongly negative response, so adapted to the blue
  reef lamp it raised green almost twice as much as red (gains 1.96 against 1.19 at full
  adaptation), and daylight on grey showed green (0.37, 1.00, 0.30 relative R, G, B). With the
  physiological cones the gains are 0.93 and 1.14, and daylight shows warm (1.00, 0.64, 0.35),
  as white light looks to an eye adapted to a blue lamp; unadapted it is grey.
- Under the full reef lamp a white surface is unchanged (131,107,255); sand and rock turn a
  little warmer (sand 132,117,238 to 141,110,238; rock 115,102,206 to 123,95,207). Dusk, the
  blue channels alone, loses its faint violet.
- No simulation outcome is involved.

## 2026-12-07: xenia spreads away from crowding

- No value changes. `soft.spread_cells` gains a second use: half of it (4 fine cells, 12 mm)
  is the distance within which a colony counts fine cells held by anything not its own.
  A new stalk now starts at the least crowded free foot in reach, then the nearest (before:
  the nearest); a starving colony gives up the stalk whose foot is most crowded, then the
  longest (before: the longest). A colony with nothing else near it behaves as before.
- Reason: Benayahu & Loya 1985 (Bull. Mar. Sci. 36:177, abstract only, seen through search
  excerpts) report that *Xenia macrospiculata* colonies move from densely populated patches
  towards vacant space nearby. The paper's mechanism and speed were not read; here the colony
  moves only as fast as it grows and shrinks, which likely understates the real movement.

## 2026-12-07: the layout's merge breaks exact ties without comb teeth

- No value changes. Rule change in the 2 × 2 merge of the 3 mm layout onto 6 mm cells (see
  2026-12-05, stage 2 Task 2): a cell holding fine rock with exactly half its fine cells solid
  was rock when column + row is even. That parity turned every straight rock edge on an odd fine
  row or column into a comb of alternating cells. Now such a tie is decided by the solid share
  of the cell with a border of one fine cell around it; if that ties too and the solid fine
  cells make a straight vertical (horizontal) edge, the cell is rock in even columns (rows) and
  water in odd ones, so an edge stays straight and edges move left and right equally often; a
  diagonal tie goes as the cell to its left.
- Every seed's layout changes slightly; the rock's amount stays the same within about 1 %.
  Saved tanks keep their layout: nothing is migrated (owner, 2026-12-07).
- Reason: the visual overhaul (`docs/superpowers/specs/2026-12-07-visual-overhaul-design.md`,
  6.6).

## 2026-12-08: films on the rock's drawn face (save format 9)

- New `physics.face_relief` = 2.0 (assumption): the area of a rock cell's drawn face per m² of
  its projected area. Every rock cell gets a third slot, its face, with the oxic skin on that
  area (`φ · A_face · rock_surface_share / rock_sigma` of water); today's surface slot becomes
  the hidden back and keeps the rest of the skin.
- New `light.back_share` = 0.1 (assumption): the share of the face light the back gets; most
  of the outline lies between the pieces, in shade.
- Rule changes: the face exchanges with its inside (dissolved matter, creep of films, trapped
  particles) over its area and with the water in front of the rock; the back keeps the outline
  less the face. Every face is live rock in full, wherever it lies; back and inside as before.
  Creep between a skin slot and its inside now runs over each pair's own area.
- A tank of format 8 is upgraded with faces that take their share of their back's water and
  films: nothing is created (`save/v8.rs`).
- Reason: the brown film never showed during the run-in, because the surface slot stood for
  the 5.2 m² outline while only 0.107 m² is drawn
  (`docs/superpowers/specs/2026-12-08-rock-face-films-design.md`, owner 2026-12-08).

## 2026-12-08: the lamp at 1000 at the surface, its strength set by the key holder

- `equipment.surface_par` 500 → 1000 µmol photons/m²/s at full power (owner, 2026-12-08). The
  500 came from one Red Sea ReefLED 90 (about 500 at the surface, 150 at 50 cm), a fixture for
  a tank of about 60 cm; this one is 120 cm long, and reef tanks of that length carry two to
  four fixtures. The lamp stays one source spanning the whole water top, so its light per cm
  of tank length is the same in a tank of any length.
- Evidence (live tank, day 57, lamp at noon, `crates/reef-core/tests/light_probe.rs`):

  | surface PAR | Pocillopora tissue, median | its brightest tips | Xenia, median | rock faces, median | sand, median |
  |---|---|---|---|---|---|
  | 500 | 83–116 | ≤ 397 | 73–87 | 109 | 182 |
  | 1000 | 166–231 | ≤ 794 | 168–174 | 219 | 364 |

  At 500 every colony's median was below its species' minimum (149 for Pocillopora, 162 for
  Xenia); at 1000 every one is above it, and only the highest Pocillopora tips reach its
  stress level (770), at noon.
- New command `SetLampStrength { surface_par }`, 100 to 2000 (`light::LAMP_STRENGTH_MIN`,
  `LAMP_STRENGTH_MAX`): every channel scaled alike. The Lamp panel has a slider for it. No
  file format change: the channels' strengths were stored already.

## 2026-12-08: a brown Pocillopora (a new colour form, no value changed)

- `species/pocillopora_damicornis/species.toml`: a third form, `brown`, with no host pigment,
  added after `pink` and `green` (their indices are unchanged). Its colour is that of its
  symbionts alone. Source, read 2026-12-08: Dove, Takabayashi and Hoegh-Guldberg 1995
  (Biol. Bull. 189:288): P. damicornis at One Tree Island "shows a range of colony colors
  from pink to brown", and the protein of the pink pigment (pocilloporin) is absent in the
  brown morph.
- Read in the same paper, for a later look at the `pink` form (not changed here):
  pocilloporin absorbs at 560 nm and at 390 nm, and "is not fluorescent for excitation at
  either of its λmax"; the pigments of the pink morphs of Seriatopora hystrix and
  Stylophora pistillata also absorb at 560 nm, those of blue and purple Acropora at 590 and
  580 nm. The `pink` form's red fluorescent protein still has no source.
- No source for a pigment of xenia was found on 2026-12-08 (searches of the literature on
  Xeniidae and coral fluorescent proteins), so xenia keeps its one form.
- A tank made before this takes the form in with `reef migrate` (the species values are
  replaced by the program's).

## 2026-12-08: the algae against their culture (format 10)

Plan `2026-12-08-rock-face-films.md`, Task 7. The run-in's brown film came late and faint
(rock faces at 450 nm: ≤ 0.85 only from day 14, at most 0.82) with every lever of the spec
inside its sourced range. The cause was the algae's own growth, not the levers.

- Evidence 1, the films' budget (`crates/reef-core/tests/film_budget_probe.rs`, `film_budget`,
  fresh reference tank, seed 7, day 3): the diatoms on the rock faces grew +1.34 per day under
  the lamp at full and lost 0.05 per day at night, +0.45 per day over the day by their own
  budget; detachment and grazers took 0.12, leaving the +0.33 per day every run showed.
- Evidence 2, the culture the growth rate was sourced from (`diatom_in_culture` in the same
  file). Mikhail & Gergis 2008 (Egypt. J. Aquat. Biol. Fish. 12(4):185; abstract read
  2026-12-08) grew *Achnanthes longipes* at 70 to 80 µmol photons/m²/s, 20 °C: 1.18 per day in
  continuous light, 1.6 per day in 12 h light and 12 h dark. Their 1.6 is a day's growth in
  dim light; it had been read as the rate under saturating light (`VMAX=4.8`). The model's
  diatom of a new tank in that culture:

  | | continuous 75 | 12:12 at 75 | lit at 275, 25 °C |
  |---|---|---|---|
  | before | 0.20 | 0.08 | 0.90 |
  | `cost_photo` 144 and `pigment_peak` 12 | 0.73 | 0.34 | 1.63 |
  | measured | 1.18 | 1.6 | |

  Two things kept it slow: carbon fixed by light paid `cost_het` (432 kJ, the dissipation of
  growth on a two-carbon food) and `cost_no3` as if it were food, so that about 0.76 mol C was
  burnt per mol C built; and a pigment peak of 5 m² per mol C, the low end of what free algae
  absorb.
- New `microbe.cost_photo` = 144 kJ per C-mol: carbon fixed by light is built in at the cost of
  growth respiration, about 0.3 mol C per mol C (Geider & Osborne 1989, New Phytol. 112:327;
  recalled, unverified), and the nitrogen reduced for it costs nothing more (the light
  reactions supply the reductant). N₂ fixation keeps `cost_nfix`. Mixed carbon pays in
  proportion (`metabolism::budget_from`).
- `light.pigment_peak` 5 → 12 m² per mol C, from absorption per chlorophyll and the diatoms'
  C:Chl (sources in `default.toml`).
- New `light.symbiont_peak` = 5: the corals' symbionts keep the absorption they were tuned
  with (packed in tissue, they absorb less per carbon than free cells). The corals are
  unchanged by this entry.
- `live_rock.c` of the diatoms 0.2 → 1.56 mol C/m³ pore water: a rock face starts at 10 mg C/m²,
  the top of the spec's 3 to 10.
- `microbe.kin.photo.vmax` stays 3.0. With 4.8 (runs A and B below) the bloom came on days 11
  to 13 and took the nitrate by day 13.
- No value: only the saturated rate of photosynthesis follows the temperature (`q10`), not the
  initial slope of the light curve, which is set by photochemistry (Davison 1991, J. Phycol.
  27:2, review; recalled, unverified). Until now the warmth factor scaled the light-limited
  rate too. At the tank's 25 °C nothing changes; in the culture at 20 °C the diatom grows 0.90
  per day in continuous light (0.73 before this; measured 1.18). What is left of the gap is the
  upkeep: the diatom pays the heterotrophs' maintenance (`microbe.maint`, Tijhuis et al.) and
  its abilities' costs, about 0.35 mol C per mol C a day while lit at 25 °C. Real algae may
  respire less; no checked figure was found (Geider & Osborne 1989's tables were not
  reachable), so it stays.
- Format 10 holds the two new parameters; a format 9 tank is carried over by `save/v9.rs` with
  `cost_photo` 144 and its symbionts at its old `pigment_peak`.

The run-in with these values (`runin_probe`, `REF=1 SEED=7 DAYS=30 FILMS=1`, lamp 1000,
unfed): median transmission at 450 nm of the drawn rock faces and of sand touching water;
brown / green / red carbon in mg C/m²; open water in µmol/L.

| day | faces | sand | faces B / G / R | sand B / G / R | NO3 | PO4 | Si |
|---|---|---|---|---|---|---|---|
| 0 | 0.99 | 1.00 | 10 / 1 / 1 | 0 / 0 / 0 | 16.0 | 0.50 | 10.0 |
| 4 | 0.94 | 1.00 | 51 / 3 / 3 | 2 / 0 / 0 | 39.0 | 3.34 | 15.1 |
| 7 | 0.82 | 0.99 | 155 / 10 / 9 | 14 / 1 / 1 | 55.8 | 4.73 | 14.5 |
| 10 | 0.61 | 0.94 | 345 / 27 / 24 | 63 / 6 / 5 | 60.4 | 5.24 | 11.5 |
| 12 | 0.50 | 0.86 | 464 / 52 / 46 | 149 / 16 / 13 | 60.1 | 5.48 | 8.4 |
| 14 | 0.43 | 0.75 | 543 / 88 / 77 | 262 / 45 / 34 | 53.8 | 5.35 | 3.8 |
| 17 | 0.39 | 0.56 | 562 / 119 / 108 | 338 / 183 / 136 | 33.1 | 4.12 | 0.6 |
| 19 | 0.40 | 0.41 | 549 / 124 / 120 | 353 / 311 / 269 | 18.7 | 3.34 | 0.3 |
| 21 | 0.41 | 0.35 | 507 / 118 / 126 | 356 / 330 / 386 | 5.6 | 2.50 | 0.3 |
| 24 | 0.45 | 0.32 | 414 / 98 / 160 | 313 / 287 / 562 | 0.1 | 1.60 | 1.2 |
| 27 | 0.47 | 0.29 | 338 / 82 / 224 | 247 / 223 / 743 | 0.0 | 1.07 | 2.2 |
| 30 | 0.50 | 0.33 | 278 / 69 / 258 | 187 / 163 / 789 | 0.2 | 0.44 | 3.5 |

Against the spec's targets:

| target | before (`VMAX=4.8 DIATOM=1.56`) | now |
|---|---|---|
| ≤ 0.85 on days 7 to 10, faces and sand | faces from day 14, sand from day 16 | faces from day 7; sand from day 13 |
| ≤ 0.65 at the strongest, days 14 to 21, brown the largest | 0.82 on day 19 | 0.39 on days 17 to 18, brown 562 against 119 and 108 |
| day 30: ≥ 0.85, or brown no longer the largest | faces 0.87 | sand: red 789 against brown 187; faces: brown 278 against red 258, red ahead a day later |
| silicate below 2 µmol/L by day 30 | 1.3 on day 22 | below 2 from day 15 to day 26, 3.5 on day 30 as the shells dissolve |

Other runs of the same day (30 days, the same tank): `VMAX` 4.8, diatoms 1.56: faces ≤ 0.85 on
day 4, strongest 0.50 on day 11, nitrate gone on day 14. `VMAX` 4.8, diatoms 0.2: faces ≤ 0.85
on day 7, strongest 0.39 on day 13, green and red close behind brown throughout. In none did the
algae drifting in the open water bloom.

What follows the peak: nitrate runs out on day 22 while phosphate is still high, and red
nitrogen fixers take the sand, then the faces: the spec's "red cyanobacteria with excess
nutrients", the excess here phosphate from the rock. The film thins (faces 790 → 605 mg C/m²
from day 17 to 30) but does not clear: nothing in this tank grazes films but microbes. The
copepods of stage 3 graze films; their 30-day check of 2026-12-08 found them starving on the
old, thin films and is to be run again on this model.

The run-in rule (`serve::runin`, owner 2026-12-08): besides five clear days and day 30 at the
earliest, the run-in now waits until the diatoms' brown film on the rock faces has fallen to
half its peak or less (`Rule::bloom_fall` 0.5); in the run above, 562 mg C/m² on day 17 halves
on day 30. Day 56 without that is still a failed run-in.

## 2026-12-08: the nitrifiers against the algae, and a ghost-fed run-in (format 10)

With the diatoms fixed above, the dose test of `gate_run_in` (1 mg/L of ammonia on day 22 of
the small tank, seed 11) failed: ammonia 3.2 µmol/L 24 hours after the dose (below 3 asked),
nitrite 1.5 at 36 hours (below 1 asked); on master 2.3 and 0.8. The oxygen where the ammonia
oxidisers live did not fall (130 to 240 µmol/L): the films take their ammonia, and they had less
of it to grow on. On day 36 the unfed tank did worse still (ammonia 6.9, nitrite 3.6): an
unfed tank's nitrifiers shrink once the rock's die-off is spent.

Keepers do not leave a cycled tank unfed: they dose ammonia or ghost-feed until it is stocked.
The run-in now ghost-feeds (`serve::maintenance::GHOST_SHARE`, a quarter of the feeder's daily
amount, 0.125 g per 100 L in two meals). Fed so, the nitrite oxidisers could not keep up even
with a steady load: nitrite stayed at 1.1 to 1.4 µmol/L every day, which a cycled tank does not
show. Their affinity was a culture's.

- `microbe.kin.nit_ox.k0` 0.01 → 4e-4 mol/m³: a natural marine community in situ, 134 to 403 nM
  (Mdutyana et al. 2022, Biogeosciences 19:3425); cultures 9 to 27 µM (Nowka et al. 2015).
  1e-3 did as well.
- `microbe.kin.amm_ox.vmax` 24 → 30: fitted on 2026-12-03 to this test without competing algae;
  their affinity is already the measured one (133 nM, Martens-Habbena et al. 2009), so what
  they lacked was capacity.

| run (small tank, seed 11) | NH₄ 24 h | NO₂ 36 h | days before: NH₄ / NO₂ |
|---|---|---|---|
| model before, unfed, dose day 22 | 3.2 | 1.5 | 0.1 / 0.2 |
| ghost-fed ¼, dose day 30 | 2.9 | 1.6 | 0.5 / 1.1 |
| ghost-fed ½, dose day 30 | 2.8 | 1.6 | 0.9 / 1.4 |
| `nit_ox.k0` 4e-4, unfed, day 22 | 3.4 | 0.5 | 0.1 / 0.1 |
| both, unfed, day 22 (the gate) | 2.5 | 0.4 | 0.1 / 0.1 |
| both, ghost-fed ¼, day 30 | 2.5 | 0.7 | 0.5 / 0.4 |
| `amm_ox.vmax` 27 (+12.5%) instead, unfed / ghost-fed | 2.9 / 2.8 | 0.4 / 0.7 | |
| for comparison: `vmax` +30%, `nit_ox.vmax` +60%, old `k0` | 2.2 | 0.9 | |

The 27 passed by 0.1 to 0.2 µmol/L, too close for another seed; 30 leaves a margin. Raising
the nitrite oxidisers' rate instead would have needed +60%.

Saved tanks keep their own values (the upgrade from format 9 sets only the two new
parameters).

Ghost-fed, the bloom fades as before: the reference tank (seed 7) peaks at 660 mg C/m² of brown
film on the faces on day 18 and halves on about day 31 (unfed: 562 on day 17, day 30); by day 48
red and green films are larger than the brown.

Known loss: the first rise of nitrite from the rock's die-off no longer shows. With the culture
affinity it reached 3.4 µmol/L on day 2 (seed 11, small tank); now 0.5, below detection, and
`gate_run_in` fails on that check. The real cause of the rise is that nitrite oxidisers are few
on shipped rock and recover more slowly than ammonia oxidisers; the next step is fewer of them
in `live_rock.c` (strain 1, now 0.05), untested.

## 2026-12-08: fewer nitrite oxidisers on shipped rock (format 10)

The first rise of nitrite from the rock's die-off had gone (0.5 µmol/L on day 2), and
`gate_run_in` failed on it. `live_rock.c[1]` (nitrite oxidisers) 0.05 → **0.002** mol C/m³ pore
water; assumption, fitted to the rise. Ammonia oxidisers keep 0.1.

Probe (`runin_probe`, small tank, seed 11, unfed, `DAYS=6 NODOSE=1`, new switch): highest hourly
nitrite of each day, µmol/L (detection 1).

| `NOB` | day 0 | day 1 | day 2 | day 3 | nitrite oxidisers on day 6, mol C |
|---|---|---|---|---|---|
| 0.05 (before) | 0.39 | 0.53 | 0.52 | 0.39 | 6.0e-5 |
| 0.02 | 0.45 | 0.61 | 0.60 | 0.42 | |
| 0.01 | 0.77 | 0.77 | 0.64 | 0.42 | |
| 0.005 | 1.68 | 1.70 | 0.77 | 0.42 | 3.6e-5 |
| **0.002** | 3.03 | **3.79** | 1.79 | 0.43 | 3.5e-5 |
| 0.001 | 3.67 | 5.47 | 4.35 | 0.53 | 3.5e-5 |

From day 3 every run is clear; from day 6 the oxidisers grow alike, held by the nitrite they get.
0.005 cleared detection by too little; 0.002 gives the rise of the culture-affinity model (3.4).

Checked once with 0.002:

- `gate_run_in` (small tank, seed 11, unfed, dose on day 22): passes. First rise 3.79 µmol/L on
  day 1.4, below detection from day 2.3; 24 h after the dose ammonia 2.53 (below 3), 36 h nitrite
  0.43 (below 1). Before: 2.5 and 0.4.
- Ghost-fed ¼ (`GHOST=0.25 DAYS=30`, dose on day 30): days 24 to 29 ammonia 0.33 to 0.53, nitrite
  0.32 to 0.44 µmol/L (hourly peaks); 24 h after the dose ammonia 2.5, 36 h nitrite 0.7. The same
  as before (2.5, 0.7; 0.5 / 0.4 the days before).
- The small world's two fingerprints re-pinned.

## 2026-12-08: the algae's own upkeep (format 11)

Algae paid the heterotrophs' upkeep (`microbe.maint` 4.5 kJ per C-mol per h at 25 °C, Tijhuis et
al. 1993, still unverified), about 0.23 of their carbon a day. Microalgae need far less (owner:
bacteria and algae are different organisms):

- Geider, MacIntyre & Kana 1996, Limnol. Oceanogr. 41:1, Table 1 (full text read): maintenance
  respiration 0.05 per day for *Thalassiosira pseudonana* and *Phaeodactylum tricornutum*.
- Geider & Osborne 1989, New Phytol. 112:327 (abstract read): minimum maintenance of microalgae
  about 0.01 per day; respiration 20 to 30 % of growth under optimal conditions (so the 0.3 of
  `cost_photo` is a ratio of respiration to growth, not a stated cost per carbon built).
- López-Sandoval et al. 2014, J. Exp. Mar. Biol. Ecol. 457:151, Table 3 (full text read): total
  dark respiration of growing diatoms 0.003 per hour (0.072 per day) at 18 °C, an upper bound.
- Not reached (bot protection or paywall): Geider & Osborne's full text, Geider et al. 1997 (MEPS
  148:187), Laws & Bannister 1980. Tijhuis et al. give an activation energy of 69 kJ/mol (Q10
  about 2.5, the model uses 2); not changed.

- New `microbe.maint_photo` = **1.0** kJ per C-mol per h at 25 °C (0.05 × 479 / 24) for every
  strain that carries photosynthesis (diatoms, green algae, cyanobacteria, and mixotrophs while
  they carry it); `maint` stays for the rest. Format 11; a format 10 tank is carried over by
  `save/v10.rs` with `maint_photo` = its `maint`, so that it goes on as it did (format 9 goes
  through 10).
- The diatom in culture (`diatom_in_culture`, continuous 75 µmol, 20 °C): 0.90 → **1.05** per
  day, measured 1.18. What is left is unexplained; at `maint_photo` 0.2 it would be 1.09.

Run-in, small tank, seed 11, ghost-fed ¼ (`runin_probe GHOST=0.25 DAYS=30 FILMS=1`), old upkeep
(`MAINTPHOTO=4.5`) against new: faces ≤ 0.85 at 450 nm from about day 11 → day 8 (the spec asks
days 7 to 10); brown film peak 484 mg C/m² on day 21 → 557 on day 18; nitrate gone by day 24 → 20;
red films take the sand afterwards as before.

The dose test failed with the new upkeep (`amm_ox.vmax` 30): the algae take the nitrogen sooner and
the ammonia oxidisers are fewer when the dose comes (3.6e-4 against 4.2e-4 mol C on day 30,
ghost-fed); the diatoms, short of silicate (0.3 µmol/L), do not take the dose.

| dose test | NH₄ 24 h | NO₂ 36 h |
|---|---|---|
| unfed, day 22 (`gate_run_in`), old upkeep | 2.53 | 0.43 |
| unfed, day 22, new upkeep | 4.71 | 1.04 |
| ghost-fed ¼, day 30, old upkeep | 2.5 | 0.7 |
| ghost-fed ¼, day 30, new upkeep | 3.3 | 0.8 |

- `microbe.kin.amm_ox.vmax` 30 → **36**, **not simulated** (owner: no more runs; best guess).
  From 27 to 30 (+11 %) the ammonia left after 24 h fell 2.9 → 2.5, about half the change of the
  rate in log terms (the oxidisers' biomass is held by their supply). Bringing the ghost-fed 3.3
  back to about 2.5 needs a 10 % faster decay, so +20 %. The unfed gate would need about +50 %;
  not fitted, as an unfed tank stripped of nitrogen by the algae is not the run-in the program
  runs. Expected, unchecked: the ghost-fed dose test passes narrowly, with nitrite at 36 h near
  1; `gate_run_in` (unfed) still fails on ammonia at 24 h.

## 2026-12-08: Pocillopora's branches thinner, forking closer to the base

Decided by the owner on 2026-12-08, after being shown that the shop frag was a thick stem
forking once halfway up ("implement thinner branches that fork closer to the base").

- `stony.branch_radius_cells` (pocillopora_damicornis): 2.0 → 1.0. The disc of radius 2 made
  branches 5 fine cells (15 mm) across; radius 1 makes them 3 cells (9 mm), the thinnest the
  3 mm grid draws. P. damicornis branches are about 5 to 10 mm thick, thinning to the tips
  (author's reading of the species, no measurement opened; assumption).
- `stony.fork_every_cells`: 8.0 → 5.0. A growing tip forks after 0.7 to 1.3 of it (10 to 20
  mm), and a shop frag first forks after 0.7 of it, about 1 cm above its foot instead of 2.5
  cm: P. damicornis branches close to its base in short internodes (assumption from the
  species' form, no measurement opened).
- `stony.skel_fill` stays 0.17. Its derivation took a round branch of 12 mm; at 9 mm the
  skeleton per length of branch is (9/12)² = 0.56 of that, and the model's cells per row of
  branch fall from 5 to 3 (0.6): the same fill keeps the skeleton per length within 10 % of
  the real ratio. Tissue per length is unchanged in the model (a branch's two edge cells per
  row touch the water at either radius).

Not run: no multi-day check (CLAUDE.md: on demand only). The stocks were bred for the thick
branches; the next hatch (to come after the fixes of tissue growth and light adaptation)
breeds for these. A saved tank holds its species' values and keeps the thick branches until
`reef migrate` replaces them with the program's (as for every species value); colonies already
grown keep their cells, and only what grows after takes the new values.

## 2026-12-08: the eye adapts more to the lamp (display only)

Decided by the owner on 2026-12-08 ("color value 0.7 it is now"), after comparing the live
tank at `?adapt=0.5`, `0.7`, `0.85` and `1`: at 0.5 rock, sand and corals shared one lilac
cast and the corals did not stand out against the rock.

- `ADAPTATION` (client `palette.js`) 0.5 → 0.7 (share). Display choice: the water keeps a clear
  blue cast, while sand, rock and the corals show more of their own colour. Red and green cone
  gains rise and the blue gain falls, so the picture is a little warmer.
- `EXPOSURE` stays 8.0: its rule is a display choice judged on screenshots, not tied to one
  degree of adaptation.
- No simulation outcome is involved.

## 2026-12-09: the corals adapt to light; their nutrient uptake follows the boundary layer (format 12)

Asked by the owner on 2026-12-08 after the fed 10-day runs of the live tank's copy (lamp 500:
Pocillopora's host +8.9 %, symbionts per host steady; lamp 1000: host +1.3 %, symbionts per host
-35 %, 42 % of its patches at or above the bleaching stress; xenia at lamp 1000 lost 78 % of its
symbionts). The owner holds lamp 1000 as realistic for a reef tank: "the only real way forward
is to implement light adaption". Xenia's phosphate intake "is unambiguous".

- New `coral.acclim_days` = 1.5 days of light (first 13 calendar days; see below), `coral.pigment_min` = 0.23, `coral.excess_set` = 0.1 (`coral.npq_max` below), and a
  `pigment` share for every coral cell (body rule 4b): while a patch is lit its pigment changes
  by the factor exp((excess_set − unused share of absorbed photons) · dt / acclim_days), between
  pigment_min and 1; the pigment scales the symbionts' absorption. Sources in `default.toml`:
  Titlyanov et al. 2001 (chlorophyll per symbiont and symbionts per area doubled within 40 days
  of a move from 95 % to 30 % of surface light; read in a review), Falkowski & Dubinsky 1981
  (12.97 against 2.98 pg chlorophyll a per symbiont, shade against light; from the abstract as
  quoted), the excitation-pressure form after Falkowski & LaRoche 1991 (recalled). New cells take
  the pigment of the cell their symbionts come from. A format 11 tank is carried over at full
  pigment with the three parameters from the defaults.
- The page's coral state byte `sym` is the symbionts' carbon times their pigment share, so an
  adapted coral shows less of its symbionts' brown (display; wire protocol unchanged in form).
- Coral uptake of ammonia, nitrate and phosphate: `reach · c` instead of `reach · c · c/(c+k)`.
  The old form counted the uptake limit twice: at low concentrations the corals' share went as
  c² against the microbes' c. On a copy of the live tank (format 10, day 72, fed 0.18 g a day,
  lamp 1000) the open water's phosphate fell from 0.236 to 0.037 µmol/L in one day; the water
  lost 1.4e-4 mol P, the microbes gained 1.45e-4 mol (one strain 1.1e-4), the corals none, and
  xenia, which catches little food, built no tissue at all for want of phosphorus. Transport
  through the boundary layer limits uptake by reef communities (Atkinson & Bilger 1992, Limnol.
  Oceanogr. 37:273, recalled, not opened); the demand cap (`n_need`, `p_need`) still bounds it.
  `k_tan`, `k_no3` and `k_po4` of both species are no longer used and say so.
- `acclim_days` 13 → 1.5 (days of light) on 2026-12-09, before any commit reached master: the
  fed lamp-1000 check with 13 lowered the pigment by about 3.5 % a day while 42 % (Pocillopora)
  and 63 % (xenia) of the patches stayed at or above the bleaching stress and the symbionts fell
  on (xenia 0.064 → 0.024 per host carbon in 7 days). Anthony & Hoegh-Guldberg 2003 (Oecologia
  134:23, abstract as summarised): Ik settles within about 5 to 10 days of a change of light, up
  or down; 13 had been read off a doubling within 40 days that includes the symbionts' density.
- New `coral.npq_max` = 0.8 (2026-12-09, asked by the owner after the 20-day fed lamp-1000 check
  left about 20 % of Pocillopora's patches, the brightest tips, at or above the bleaching stress
  at the least pigment): the symbionts dissipate excess light as heat (non-photochemical
  quenching). Only the share of absorbed photons unused beyond `npq_max` raises the stress,
  rescaled to `(unused − npq_max) / (1 − npq_max)` so that every photon unused still raises it by
  the full `ros_k`. The pigment rule (4b) still reads all of `unused`: excitation pressure drives
  acclimation whether or not the excess is quenched. Source: Hoogenboom, Anthony & Connolly 2006
  (Mar. Ecol. Prog. Ser. 313:1, read): Turbinaria mesenterina kept its gross photosynthesis under
  midday peaks of 1200 µmol photons m⁻² s⁻¹, 2 to 10 times its acclimation light, for up to three
  days; at their Ek of 190 to 260 (Fig. 2B) 0.78 to 0.84 of absorbed photons went unused at the
  peak. A format 11 tank takes `npq_max` from the defaults (still format 12: it never reached
  master without it). The `(1 − stress)` factor on the symbionts' capacity (rule 3) is kept: with
  quenching the stress stays low under the lamp. But the harm is now measured against what
  unstressed symbionts could fix: with `(1 − stress)` in the capacity, a patch at stress 1 used
  no photon, so all were "unused", and it stayed at 1 for as long as it was lit (the first fed
  lamp-1000 check with `npq_max` kept about 4 % of Pocillopora's patches there). Photoinactivated
  reaction centres dissipate the light they absorb (Matsubara & Chow 2004, recalled, not
  opened), so a patch's own damage is no new excess. The pigment still reads the unused share
  of the stressed patch.
- New `coral.canopy_flow` = 0.1 (2026-12-09): a coral cell meets at least this share of the
  current's speed at its cell (the current knows only rock and sand). An environment cell counts
  as still where a coral takes 2 of its 4 fine cells, so inside a dense Pocillopora colony a
  patch whose fine cell still touched water met flow 0: its tissue could shed no oxygen,
  fixation stopped (`by_oxygen`), every photon went unused, and about 3 % of Pocillopora's
  patches stayed at full stress at lamp 1000 and 5 % at lamp 1500, slowly rising as the colonies
  grew (fed checks with `npq_max`, days 1 to 6). Measured interior flow of densely branched
  colonies: down by up to 90 % (source in `default.toml`).
- Simulated before the change (the runs above). After: see the commit that records the checks.

## 2026-12-09: the tank's flow (format 13)

The current is a fluid solve (`crate::hydro`, spec `docs/superpowers/specs/2026-12-09-tank-flow-design.md`):
a staggered grid over the tank's three layers, incompressible, with a mixing-length eddy
viscosity, corals as porous drag (Brinkman), the pumps as jets, solved to rest by SIMPLEC with
a local pseudo time step and a MIC(0)-preconditioned conjugate-gradient pressure. It is
solved when the tank is made or carried over and again from a snapshot at the end of every
tank day, with the corals as they stood then; the new field applies `hydro.apply_after_steps`
later. Particles settle and lift by the shear the water exerts on the bed.

**New parameters** (`[hydro]`, sources as in `default.toml`):

- `nu` = 9.4e-7 m²/s: seawater of 35 g/kg at 25 °C (Sharqawy, Lienhard & Zubair 2010).
- `kappa` = 0.41: von Kármán's constant (textbook).
- `mix_len_max_m` = 0.02 m: mixing length of free shear layers about 0.07–0.09 of their width
  (Wilcox 2006); the cap of the wall-distance mixing length.
- `return_turnover_per_h` = 5 and `turbine_turnover_per_h` = 30 tank volumes an hour: reef
  husbandry rules of thumb (3–10 and 20–50).
- `nozzle_m` = 0.025 m and `turbine_m` = 0.05 m: assumptions (a 3/4–1 inch return line; a
  compact propeller pump's outlet).
- `coral_cd` = 1.0: branches as cylinders in cross flow (Lowe, Koseff & Monismith 2005).
- `coral_frontal_per_m` = 300 1/m: assumption from geometry. The plan's 100 slowed a jet
  through a cell full of coral by only 7 %; 300 slows it clearly and lets it through
  (`a_porous_cell_slows_but_does_not_stop`).
- `z0_m` = 1e-4 m: roughness length k_s/30 of a bed rough at about 3 mm (Nikuradse).
- `tau_settle_pa` = 0.01 Pa: deposition of organic flocs, 0.01–0.06 Pa (Krone 1962).
- `tau_lift_pa` = 0.05 Pa: erosion of a fluff layer, 0.02–0.1 Pa (Thomsen & Gust 2000).
- `lift_rate` = 50 a day at twice `tau_lift_pa`: Partheniades-Krone erosion with the rate of
  fluff layers (Thomsen & Gust 2000) over a slot's particle load.
- `depth_cells` = [8, 12, 5], `cell_merge` = 2, `tol` = 1e-4, `max_iter` = 4000,
  `apply_after_steps` = 360: assumptions of the solve (grid, convergence, cap, one tank hour).

**Removed**: `physics.return_flow`, `physics.mean_flow` (the push-and-pressure model),
`coral.canopy_flow` (the share of the current between branches: the corals are now in the
field as drag), `organic.u_settle` (settling slowed by speed: now by bed shear).

**Settling rule**: a slot open to the water above clears `v_settle · max(0, 1 − tau /
tau_settle_pa)` of water a step over its face; where `tau > tau_lift_pa` the water lifts
`lift_rate · (tau / tau_lift_pa − 1)` of its particles a day back to the open water (a rock
cell's drawn face with it). `tau` is the wall law from the speed of the water cell above at
3 mm: `rho · (kappa · u / ln(h / z0))²`.

**Format 13**: the pumps are jets (kind, place, depth, direction, rate); the parameters hold
`[hydro]`; a day's solve pending when the tank was saved is saved settled (the step it applies
at, its field, its report). A tank of format 12 gets the program's three pumps, the `hydro`
defaults, and its water solved anew with its corals in it.

**The reference tank** (seed 7, 216 × 90 cells, no corals): 247 pseudo steps, 38 s of CPU on
this server; mean speeds front 0.085, rock 0.043, back 0.062 m/s.

### The checks (plan Task 11), run once on 2026-12-09

**Where particles settle.** `tests/settle_probe.rs` (an `#[ignore]`d probe), 7 fed days (lamp
1000, `FEED` 0.18) on the same format-12 copy of the live tank (`~/tank.reef` on the production
server), once with the program before the flow solve (08b3b5b) and once with the flow solve
(5b9940d). Share of the particle carbon gained in those days, by place:

| place | slots | before | flow solve | the plan expected |
|---|---|---|---|---|
| rock tops | 159 | 36.7 % | 59.3 % | less |
| sand at the rock's foot | 9 | 0.8 % | 0.8 % | more |
| sand in the corners | 8 | 0.7 % | 0.0 % | more |
| open sand | 8 | 0.9 % | 0.3 % | |
| front sand under the jet | 35 | 1.8 % | 0.0 % | less |
| front sand elsewhere | 68 | 4.3 % | 2.4 % | |
| elsewhere (sides, faces, insides, deeper sand) | 9245 | 54.9 % | 37.3 % | |

Gained in rock and sand: 1.44e-2 mol C before, 1.69e-2 mol C with the flow solve. The jet keeps
the sand under it clean, as planned. Against the plan, the particles gather on the rock tops,
and the corners lose particles (their stock fell from 1.1 % to 0.6 % of all particles in rock and
sand): the water at the bed lifts them there. In a real tank detritus collects in calm places,
behind rock and in corners, and exposed rock tops in strong flow stay clean. Not yet explained;
an open fault (roadmap, section 5).

**Rock insides' oxygen**: mean 61.6 % of the open water's before, 64.3 % with the flow solve; 316
and 299 of 2,706 insides below 10 %. It hardly moved, so `k_trap` is not refitted.

**The corals fed.** `tests/coral_probe.rs`, 30 fed days (lamp 1000, `FEED` 0.18) on the day-72
copy of the live tank (`~/tank-live.reef`), against PR #24's run of the same tank before the flow
solve (`~/coral-run/npq-1000.txt`; output now `~/flow-run/coral-1000.txt`). At day 30:

| | before | flow solve |
|---|---|---|
| Pocillopora host carbon, mol | 0.2519 | 0.2522 |
| Pocillopora cells | 1181 | 1191 |
| Pocillopora skeleton, mol | 1.460 | 1.459 |
| Pocillopora bleaching | 2.4 % | 7.1 % |
| Pocillopora stress mean / p90 / max | 0.032 / 0.009 / 0.647 | 0.070 / 0.423 / 0.892 |
| xenia host carbon, mol (0.171 at day 0) | 0.1756 | 0.1786 |
| xenia cells | 312 | 315 |
| particles in the water, mol C/m³ | 2.9e-3 | 4.1e-3 |
| phosphate, µmol/L | 0.093 | 0.071 |

Pocillopora grows as before, but about a tenth of its patches now carry real stress and its
bleaching tripled; why is not yet known (an open fault, roadmap section 5). Xenia gains a little
more and adds its first cells; it stays short of phosphorus (phosphate under 0.04 µmol/L for the
first three weeks in both runs), as the roadmap expects until stage 3. About 40 % more particles
stay in the water, which fits the scoured bed.

## 2026-12-07: stage 3: copepod parameters frozen

The copepod *Tisbe* sp. (`crates/reef-core/animals/tisbe/species.toml`) and the animals'
shared section `[animal]` of `crates/reef-core/params/default.toml` are frozen today, before
any simulation with animals has been run. Every later change is listed here.

- Sources opened on 2026-12-07: Bergmans 1981 (*T. furcata*, 18 °C), Johnson & Olson 1948
  (their *T. furcata*, probably *T. johnsoni*, 17–21 °C), Zhang & Uhlig 1993
  (*T. holothuriae*: dry mass, carbon and nitrogen), Rieper & Flotow 1981 (*T. holothuriae*
  feeding), Herman & Heip 1983 (harpacticoid respiration, abstract), Ribeiro & Souza-Santos
  2011 (*T. biminiensis* culture, abstract), Ribeiro 2014 (thesis), WoRMS (the genus name).
  Nothing on *T. battagliai* could be opened.
- No Tisbe value at 25 °C was found. Development, brood and life times measured at 17 to
  21 °C are scaled to 25 °C with the assumed q10 of 2 (an assumption, stated at each value).
- Assumptions without a source (none was found on 2026-12-07): q10, assimilation, clearance
  of the open water, swimming and crawling speeds, ammonia, nitrite, oxygen and temperature
  tolerances, starvation time, the reserve's size, the young's size at moulting, harm and
  healing rates. The diet's weights, the scent, the group size of 50, the feeding share and
  every value of `[animal]` are the author's calls.
- Animals have the model's one biomass composition (Redfield, `inventory::biomass_elements`),
  their reserve included; *T. holothuriae*'s measured C:N of 4.1 to 4.3 (Zhang & Uhlig 1993)
  is not represented.

## 2026-12-07: copepods are individuals (decided by the owner)

- `tisbe` `group_target` (50) and `[animal] split_factor` (2.0) are removed, before any
  simulation with animals was run. The owner decided that there are no groups: every copepod is
  an individual with its own place, body and brain, because real *Tisbe* do not move as
  cohesive groups. (An earlier entry of the same day set the target to 1; it is superseded.)
- `tisbe` `anoxia_hours` = 4 h is added (assumption, before any outcome): an animal that
  cannot breathe dies with a mean time of `anoxia_hours`. Without it a copepod without oxygen
  would neither breathe nor starve and so never die.

## 2026-12-07: corals catch copepods (stage 3, before any simulation with animals)

- `pocillopora_damicornis` `catch_copepods` = 1.0e-4 m³ per m² tissue per s at full extension
  is added: a fifth of the clearance of Artemia nauplii measured by Hoogenboom et al. 2015
  (5.2e-4), the fifth the author's guess for copepods that are larger and escape. A copepod in a
  fine cell touching a patch is caught with the hazard `catch_copepods × tissue area ×
  extension / volume of that fine cell` per second (`coral::body::catch_hazard`).
- `pulsing_xenia` `catch_copepods` = 0 (assumption: xeniids catch no zooplankton).

## 2026-12-07: the grazers' stand-in death lifted where copepods graze (stage 3)

- `microbe.graze_crowding` now applies only where no animal grazes yet: rock insides and sand
  below its top (`CellEnv::stand_in`). In the open water, on every rock surface and in the
  sand slots that touch water, grazer strains no longer die faster the denser they are; the
  copepods that eat them take that part (design section 11, cast design section 3b). The value
  itself is unchanged. A tank without animals (one carried over from format 8) has no grazer
  control in those places.

## 2026-12-07: live rock brings copepods (stage 3, before any simulation with animals)

- `[animal] copepods_per_m2_rock` = 5000 per m² of the rock layer's rock surface is added
  (assumption: harpacticoid copepods live on hard substrates at some thousands to some hundred
  thousands per m², recalled, not opened; shipped rock has lost much of its fauna, so the low
  end, the author's call). A new tank's rock brings them, young and adults by chance; their
  carbon, nitrogen and phosphorus are taken from the rock's dead material (`live_rock.dead_c`),
  so the organic load is unchanged. The plan named this `live_rock.copepods_per_m2_rock`; it is
  kept in `[animal]`, the last section of the parameters, so that the pinned step tests of a
  tank without animals (which hash the file without that section) hold.
- The small test tank (`testutil::small_world`) and the corals' hatchery side worlds are made
  without copepods (`copepods_per_m2_rock` = 0): unit tests look at one thing at a time, and the
  corals' hatchery holds no animals until the corals' re-hatch with the cast.

## 2026-12-08: copepods get a starter network fitted to their known behaviour (stage 3)

- `animals/tisbe/stock.bin` holds one network fitted offline to the scripted copepod rule
  (`animal::seed::scripted_tisbe`: graze surfaces by day up the taste of food, swim down to
  settle by day, leave the surfaces into the water at night, swim away from a touched coral,
  breed at half reserve), made with `reef hatch --species tisbe --seed-only --seed 1`: a (1+16)
  evolution strategy over the hidden layer with the output layer solved by least squares, 2000
  rounds, mean squared difference 0.0015 per output over the senses of a new small tank's
  copepods, widened to nights, days, coral touches and reserves. It is the stock until a hatch
  replaces it. The tank's copepods were standing still on the flat fallback network before.
- The rule's night threshold (PAR about 5 µmol/m²/s), taste step (0.01), breeding reserve
  (0.5) and the hatchery's verdict threshold (`KEPT_BELOW` = 0.02) are author's calls; the
  night rise is cited from memory (Alldredge & King 1977), not checked.

## 2026-12-08: copepods in the view (display only)

- `REFLECTANCE.copepod` in `crates/reef/client/js/palette.js`: linear from 0.45 at 400 nm to
  0.80 at 700 nm (assumption, to be checked against photographs of *Tisbe*: pale and
  translucent with an orange tinge). A first try at 0.20 to 0.65 made a copepod the rock's own
  colour, so one pixel did not show on it. Each animal is one art pixel at its place
  (`animals.js`), lit by the light of its environment cell and hazed by its depth as the motes
  are; the back layer's open water is drawn halfway between the rock layer and the back glass
  (`ANIMAL_DEPTH`), and a click within 2 art pixels (`PICK_PX`) picks one. Display choices.

## 2026-12-08: copepods are representatives of ten, run by a rule with inherited dials (stage 3)

Design `docs/superpowers/specs/2026-12-08-stage3-swarm-rules-design.md` (owner's decisions of
2026-12-08). Written before any simulation with the change.

- `animals/tisbe/species.toml` gains `represents` = 10 (owner's call): one simulated copepod
  stands for ten real ones. When the file is read, the body numbers that are amounts or rates
  per head are multiplied by it: `c_adult`, `c_egg`, `graze_rate`, `clearance`. Shares
  (`reserve_max`, `assim`, `brood_reserve`, `feed_share`), per-carbon rates (`resp_25`),
  concentrations (tolerances, `o2_min`), speeds, times and `brood_size` (young per adult: N
  adults release N × `brood_size` young, `brood_size` representatives of N) need no factor. A
  representative so books exactly what its ten animals would.
- `rule = "Tisbe"` and five dials, each inherited with mutation (× exp(`mutation_sigma` ×
  gauss), once per brood) and kept in its range: `night_light` start 0.05, range 0.005 to 0.5;
  `taste_step` 0.01, 0.001 to 0.1; `follow_gain` 10, 1 to 100 (the former speed rule
  gradient / (10 × taste_step)); `rise_speed` 0.3, 0.05 to 1; `breed_reserve` 0.35, 0.35 to 0.6
  (share of structural carbon). Starts are the former constants of `scripted_tisbe`, except
  `breed_reserve`: the former 0.5 of the full reserve was 0.3 of the body, below the body's own
  `brood_reserve` of 0.35, so the body alone decided; the dial starts at the body's value and
  cannot go below it, so behaviour is as before and every value it takes has an effect. Ranges
  are author's calls. Fleeing a touched coral stays at full speed (not a dial).
- A new tank seeds `copepods_per_m2_rock × area / represents` representatives (rounded), so the
  real count and the dead material paid are as before.

## 2026-12-08: a new tank's copepods are counted per litre of rock (stage 3)

- `[animal] copepods_per_m2_rock` = 5000 becomes `copepods_per_l_rock` = 280 real copepods per
  litre of rock in the rock layer (owner, 2026-12-08: the keeper's rock may be many small or few
  large pieces, which changes the surface but not the volume). Converted on the default tank
  (`reef new --seed 7`): 1006 rock faces to water, 1.962 m² of rock surface, 2980 rock cells,
  34.87 L of rock; 5000 × 1.962 = 9808 copepods, 281 per litre, rounded to 280 (9762 on that
  tank, 976 representatives). Still an assumption, as before. A format 9 tank's value is carried
  in the proportion 280 / 5000.
- `[animal] mutation_sigma` keeps its value 0.05; its unit now says it is the spread of the
  log-normal draw per dial (about 5 % per dial and brood), as the dials replaced the network.

## 2026-12-09: stage 3 rebased on the tank's flow (save format 14)

- Stage 3 now stands on master's format 13 (the water solved as a fluid). All of stage 3's
  changes to the file (the tank's animals, the parameters' `[animal]` section, a coral body's
  `catch_copepods`) are the one save format 14. The formats 8 to 10 and 13 that stage 3 used
  before were its own and never published; none of them exists any more.
- Master's format 13 is frozen in `save/v13.rs`; a tank of formats 9 to 13 is carried to 14
  through the chain `v9` → `v10` → `v11` → `v12` → `v13`. A tank carried over holds no animals
  (copepods are seeded only when a tank is made), its `[animal]` section is the program's
  defaults, and each coral species catches copepods as the program's species of the same name
  does (0 for a species the program does not know). No value changed.
- The wire protocol is 8: master's protocol 7 is the front layer's sand, stage 3's additions
  (the animals' picture, `animal_species`, `api/animal`, the animals layer, the feeding groups)
  are protocol 8.
- The animals' export at the overflow finds it by its kind (`PumpKind::Overflow`), as the pumps
  are jets now; it is still in the back layer.

## 2026-12-09: films on the front glass (stage 3, patch 2a)

No value in `default.toml` changed. The front pane's inside became a microbe place
(framework design section 4; plan `2026-12-09-stage3-patch2a-glass-films.md`). Its numbers are
author's calls, fixed before any outcome was seen:

- **Tile edge** `glass::GLASS_TILE` = 4 environment cells (24 mm), one slot per tile: one slot
  per 6 mm cell would have added about 18,000 slots to the default tank's 11,700 (about 2.5×
  the step); tiles add 1,242. 24 mm is about a trochus's foot.
- **Water and crowding** of a tile: a rock face's per area (`porosity_rock / rock_sigma` per m²,
  `rock_surface_share` of it as pore water), of the tile's open part, without `face_relief`
  (glass is smooth).
- **Light**: the front layer's light at the tile's open cells times `faces::vertical_share`,
  the share an open vertical face receives against a level surface under the same beam and
  sky as the rock faces (0.27 at the default `scatter` 0.3; 0.18 for the beam alone, 0.50 for the even sky). The film takes the rays before the
  glass turns them back.
- **Exchange**: through the boundary layer of the current in the front layer's slab at the
  pane, over the tile's open area, capped as the faces are.
- **No plume** reaches the glass; the glass starts **bare** (and comes bare out of every older
  format, its water taken from the open water); the **wipe** takes all of the pane's film into
  the open water as particles.

## 2026-12-09: Tisbe searches by staying, rises to a height, escapes by a jump (stage 3)

Design `docs/superpowers/specs/2026-12-09-tisbe-behaviour-design.md`, plan
`docs/superpowers/plans/2026-12-09-tisbe-behaviour.md`. Written before the values are used.
The rule's dials, in this order: `night_light`, `food_half`, `turn_most`, `rise_speed`,
`rise_height`, `breed_reserve`.

- **Removed:** the dials `taste_step` and `follow_gain` (the rule no longer climbs the taste
  gradient, and no longer reads the four tastes around it).
- **`food_half`** (dial): the food sensed where it stands (`ln(1 + food / 0.05)`) at which it
  crawls at half speed and turns half its most. Start **9.2e-3**, range **9.2e-4 to 9.2e-2**.
  Author's call: the typical food on the surfaces of a tank one day old, the median sensed by
  the 820 copepods on surfaces in the reference tank (`reef new --seed 7` run one day,
  2026-12-09; 10th and 90th percentiles 9.2e-3 and 2.2e-2). A new tank's even films (1.2e-4
  everywhere) were not taken: they would make every later film a feast. This measures the
  tank, not an outcome of the new behaviour.
- **`turn_most`** (dial): the largest turn per 10 s step in rich food, radians. Start **π/2**,
  range **0.2 to π**. Author's call, after area-restricted search as shorter moves and larger
  turns inside a patch (Leising 2000, as cited by Bochdansky & Bollens 2004, Limnol. Oceanogr.
  49:625, full text read by a search agent 2026-12-09); no harpacticoid source was found.
- **`rise_height`** (dial): the height above the surface below up to which it swims at night,
  metres. Start **0.15 m**, range **0.05 to 1.0 m**. Alldredge & King 1985, Mar. Biol. 84:253
  (full text, supplied by the owner, read 2026-12-09): at least 85 % of emerging demersal
  copepods stayed within 30 cm of the bottom in every moon phase, a larger share reached 63 cm
  or more at full and first-quarter moon (cyclopoid and calanoid copepods, not harpacticoids).
- **`body.jump_mm`** = **8.0 mm** per escape jump. Kiørboe et al. 2010, J. R. Soc. Interface
  7:1591 (full text, supplied by the owner, read 2026-12-09), Table 2: one beat cycle carries
  a copepod 2.16 to 2.63 body lengths, a jump is one to nine cycles; four cycles of 2.4 body
  lengths of a 0.85 mm Tisbe (author's call; pelagic species, an extrapolation).
- `night_light`, `rise_speed` and `breed_reserve` keep their values. The rule's citation of
  Alldredge & King 1977 (Mar. Biol. 41:317) was checked (abstract, 2026-12-09) and is correct.

## 2026-12-09: the trochus forager (stage 3, patch 2b)

No value in `default.toml` changed; one was added (`animal.max_foragers`, below). The trochus snail became the first forager species
(`animals/trochus/species.toml`, plan `2026-12-09-stage3-patch2b-trochus-forager.md`). Its body
numbers are frozen in its file with their sources (read 2026-12-09) or marked "assumption" or
"author's call", before any simulation outcome was seen. The values that rest on no measurement
of a trochid and change behaviour most: `graze_rate` (derived from juvenile growth and a
temperate trochoid's growth efficiency, since no ingestion rate could be opened), `tan_tol` and
`no2_tol` (from an abalone), `o2_min`, `reserve_max`, `anoxia_hours` (assumptions), and
`sink_speed` (derived from shell density and drag). `c_adult` and `resp_25` extrapolate juvenile
relations (1 to 10 mm) to a trade snail of 25 mm; one abstract suggests three times more tissue.

The plan's author's calls, fixed here before any outcome was seen:

- **Network:** `F_IN` = 32 senses, `F_HID` = 16 hidden units fed back into themselves at the
  next step, 7 outputs in the swarm's order (`SOUT_*`).
- **Learned weights** bounded at `W_LEARN_MAX` = 4.0.
- **Modulating signal** `m = tanh(k_gain·gain + k_harm·harm_gained + k_bias)`, the three weights
  inherited (`ForagerNet::modw`); gain is `ln(1 + assimilated carbon / body carbon per day)`,
  harm the harm gained per day.
- **Hebbian trace** summed every step (10 s) and applied, averaged, on body steps (every
  `COR_EVERY` steps).
- **Starting plasticity** drawn from a normal of spread 0.01 per number, `eta` = 0.05, `modw` =
  [1, −1, 0].
- **Seed rule and fit** (Task 8): the rule's form (hold and eat always; crawl fast where food is
  little, slowly where it is rich; turn up the taste gradient above 0.05, turn right when
  blocked; cross frontwards or backwards where the taste there is better by 0.1), fitted by ridge
  regression (λ = 1e-3) on the output layer, then a (1+1) evolution strategy of 2,000 tries over
  all inherited weights.
- **Stock size** 8 nets.
- **Representation:** one simulated trochus stands for 3 real snails (owner, 2026-12-09), its
  per-head numbers times 3 through `AnimalBody::per_representative`. A face cell's film runs
  through its layer's whole depth, so the films are the full tank's; a keeper's real stocking is
  then grazed as in a real tank while a third as many snails are drawn. On the glass a 24 mm tile
  under one simulated snail is grazed as by three: the total stays right, the tracks are fewer.
- **Shop suggestion** `round(tank litres / (stocking_l_per_head × represents))` simulated snails,
  with `stocking_l_per_head` = 30 L per real snail (keepers' 19 to 38 L).
- **Rock trochus:** a new tank's live rock brings one young simulated trochus (3 real) with
  chance `rock_chance` = 1/3 (owner, 2026-12-09: a small number by chance), paid from the rock's
  dead material as the copepods are. No source names *Trochus* or *Tectus* arriving on rock;
  keepers report other small trochids (*Stomatella*) among the commonest hitchhikers.
- `max_foragers` = 200 per tank.
- The shop places a snail on the nearest surface within 4 fine cells.
- The glass's grazers lose their stand-in death while at least one living animal of a species
  with `walks_glass` is in the tank.
- A crawler that lets go of the glass or a surface sinks at its species' `sink_speed`.
- **Life stages:** a "young" stage up to a snail of about 5 mm (90 days) and an "adult" stage
  that grows to the trade size in 300 days. Real trochus mature at about 6 cm and two years; the
  brood numbers are read from patch 2c on, which revisits this.

### Added in Task 10 (2026-12-09)

- `animal.max_foragers` = 200 (new): the most simulated foragers a tank holds; buying more is
  refused. Author's call: a bound on the work of a step and on the save's size, far above any
  stocking (600 real snails at 3 each; the trochus's 30 L a head suggests 15 simulated snails
  in the default tank). It changes nothing a tank does unless a keeper buys that many.

### The predator sense (owner, 2026-12-09)

- A species file may name the animals its species eats (`eats_animals`, names, empty by
  default; neither Tisbe nor trochus eats an animal). A swarm animal senses the nearest animal
  of a species that eats it within `PREDATOR_REACH_FINE` = 2 fine cells (6 mm, in code,
  `animal/senses.rs`), and Tisbe's rule jumps away from it as from a coral. Assumption: a few
  copepod body lengths, the order at which copepods sense a predator's water disturbance; no
  distance for Tisbe was found. It changes nothing a tank does until a species eats copepods.
  A forager gets no new input: what it smells (its scent inputs) is where its network would
  learn to flee (owner: coded into a swarm's rule, learnt by a network).

## 2026-12-09: trochus spawning and larvae (stage 3, patch 2c)

No value in `default.toml` or in a species file changed. The trochus file gained a `[spawn]`
table (plan `2026-12-09-stage3-patch2c-trochus-spawning.md`), each number with its source read
2026-12-09 or marked "assumption", frozen before any simulation outcome was seen. Sourced: the sex
ratio, the egg's size with its jelly, and the larvae's days to settle (FAO hatchery manuals).
Assumptions, the weakest first: `fert_efficiency`, `sperm_hours`, `egg_hours`, `c_sperm`,
`sperm_speed`, `larva_days_max`, `settle_per_day`. The adult stage's `breeds = true` was kept:
the source text now records keepers' reports of trade trochus spawning in reef tanks, where real
*Rochia nilotica* mature only at about 6 cm (owner's ruling of 2026-12-09: trade-size snails spawn
if a source supports it).

The plan's author's calls, fixed here before any outcome was seen:

- Each simulated forager is one sex, standing for `represents` real animals of that sex, drawn
  with chance `female_share` from the tank's seed and its id.
- A female's eggs per real head and spawning are `brood_size / female_share`: `brood_size`
  (25,000) is the source's 50,000 halved for the sex ratio, so a female spawns the 50,000. A male
  spawns the same carbon as sperm (equal investment, assumption). Both pay from the reserve, as
  many as it pays for.
- A forager spawns when its breeding output is above 0.5, its stage breeds, its reserve is at
  least `brood_reserve` of its structure, and `brood_days` have passed since it last spawned.
- Sperm carbon becomes particles at once; what stays is a count of active sperm per species,
  fading with mean life `sperm_hours`.
- Eggs are fertilised at `beta × S / V` per egg (a well-mixed collision rule after Vogel et al.
  1982), `beta = π (d_jelly / 2)² × sperm_speed × fert_efficiency`, `S` the species' active sperm
  and `V` the pool's volume. Unfertilised eggs die with mean life `egg_hours`, as particles.
- Larvae burn their own carbon at `resp_25` by `q10`, are competent from `larva_days`, settle with
  hazard `settle_per_day`, and die adrift at `larva_days_max`, as particles.
- Larvae leave as drifting cells do: skimmed at `equipment.skim_cells`, taken by a water change
  in its fraction, and caught by each colony at the share of drifting cells its budget takes.
- Every `represents` settled real larvae become one young simulated forager with the cohort's
  net, on a standable surface drawn over the fine cells (up to 64 draws); settling stops at
  `animal.max_foragers`, and those larvae stay adrift.
- A cohort's net is the mother's, mutated once by `animal.mutation_sigma × gauss` on every weight,
  plasticity number, learning rate and modulating weight. The father's net is not passed on.
- Foragers now pass through their life stages as swarm animals do.
- The forager hatchery: the coral hatchery's small side world with its dissolved water held,
  four snails per candidate (two of each sex), 25 days, scored by the carbon of the species'
  snails and larvae at the end.

## 2026-12-09: the flow's two open faults looked into; jets keep their outlet's momentum

No value in `default.toml` changed. The flow check of format 13 left two faults (particles
gather on the rock tops; fed Pocillopora more stressed). Probes added to
`tests/settle_probe.rs` (`shear_probe`, `height_probe`, `coral_flow_probe`; with `RESOLVE=1`
the tank's water is solved anew first) measured them on the reference tank with corals
(`c01.reef` of the hatchery run at 53bd9a9, seed 7, 216 × 90) and the format-12 test tank. The
live tank was not available to this look.

**One fault in the solve: a jet pushed with too little momentum.** A jet was a fixed speed
`Q / A_patch` over the solve cells within half its outlet's width of its axis. On the reference
tank's solve grid (12 mm cells, about 24 mm through the front layer) the turbine's patch is 5 × 3
cells, 4.4e-3 m², against its 0.05 × 0.05 m outlet, 2.5e-3 m²: the jet ran at 0.85 m/s instead
of 1.5 m/s and pushed with 57 % of the outlet's momentum flux (the return with about 67 %). A
turbulent jet away from its outlet depends on that flux alone, so the whole roll was too weak.
The jet now runs at `Q / sqrt(A_outlet · A_patch)`, which gives the patch the outlet's flux
`rho Q² / A_outlet`; the return still brings only its own water `Q`. Outlets are taken as
`width × width`, as `turbine_m`'s source note does. On the reference tank, solved anew: mean
speed of the rock layer 0.043 → 0.057 m/s, of the front layer 0.085 → 0.113 m/s (the expected
`sqrt(4.4 / 2.5)` = 1.33). The small world's two fingerprints were re-pinned.

**Where particles settle: the rule does what it says; the calm water lies over the rock.**
Settling needs less than 2.6 cm/s above a slot (`tau_settle_pa`), lifting more than 5.8 cm/s
(`tau_lift_pa`). Measured on the stored solve (before the jet fix), speed above the slot:

| place (reference tank) | slots | median speed | mean share of `v_settle` |
|---|---|---|---|
| rock tops in a valley or under an overhang | 140 | 0.012 m/s | 0.62 |
| exposed rock tops | 175 | 0.020 m/s | 0.40 |
| sand at the rock's foot | 32 | 0.006 m/s | 0.76 |
| sand in the corners | 8 | 0.047 m/s | 0 |
| open sand | 42 | 0.033 m/s | 0.27 |
| front sand under the jet | 72 | 0.128 m/s | 0.07 |

So the check's "rock tops" mixed valley and cave floors, where detritus does gather, with
exposed tops; the probe now counts them apart. What is left is the layout the design chose: the
turbine low in the front layer blowing along the front sand, the return weak (5 turnovers an
hour), and the rock solid through the whole rock layer (design: "as today"), so a rock top is a
shelf as deep as the rock layer that no jet crosses. In the format-12 tank the rock layer's
water 1 to 14 cm above the rock moves at 0.2 to 1.5 cm/s, and the turbine's roll comes up at the
end glass and keeps the corners above 2.6 cm/s. Exposed tops are calmer than a real tank's as
long as nothing blows across the rock; with the jet fix their median is 2.7 cm/s, just above the
settling threshold, the sheltered tops' 1.6 cm/s.

**Pocillopora's stress: slow water, not a new term.** The flow reaches a coral's stress only
through the oxygen its tissue can shed: fixation is capped at `reach × o2_excess_max`, `reach`
falls as the boundary layer thickens (`bl_delta0 · sqrt(0.1 / u)`), and light the symbionts
cannot use for want of that raises the stress (`ros_k`). Pocillopora's own minimum current is
6.1 cm/s (`SpeciesDef::needs`, at the full lamp; its numbers were fitted at 0.18 m/s). The old
current was a roll of `mean_flow` 0.10 m/s; in the solved tank every Pocillopora patch of
`c01.reef` met 1 to 5 cm/s, and only the patches at 1 to 2 cm/s carried stress. The colony's
drag is not the cause: the patches meet 0.5 to 0.9 of the fastest water within 3 cells, none
below the old `canopy_flow` floor of 0.1. With the jet fix, 14 % of the patches meet more than
5 cm/s (none before) and none is left below 2 cm/s; the rest stay below the species' minimum.
Low flow raising bleaching under strong light is what corals show (flow carries off the oxygen
that drives photodamage; Nakamura & van Woesik 2001, Mar. Ecol. Prog. Ser. 212:301, recalled,
not re-opened); the response is kept. Whether the stress falls far enough is for the
fed coral check, run again on the live tank.

## 2026-12-09: a second turbine across the rock, and rock that narrows upward (format 15)

The owner's ruling on the flow's open faults (2026-12-09, by question): both a jet across the
rock and rock that is not solid through the rock layer's whole depth, for every tank. Written
down before any outcome was seen:

- New `hydro.upper_turnover_per_h` = 30 tank volumes an hour: a second stream turbine, high on
  the left wall in the middle of the rock layer's depth, blowing right, its outlet's lower edge
  two cells above the rockscape's highest row (author's call on the place). Same outlet width
  as the first (`turbine_m`). The owner (2026-12-09): two fairly strong turbines as in typical
  reef tanks, 30 each by default, each set by the keeper in the care panel. Together 60 volumes
  an hour, above the 20 to 50 of `turbine_turnover_per_h`'s source for mixed reefs.
- New `hydro.rock_top_share` = 0.25 (assumption): in the water's solve, the rock layer's rock
  fills its whole depth at the bed and a quarter of it at the rockscape's highest row, evenly
  between, centred at the depth the page draws the rock layer (0.55). The bed is a column's
  first sand row from the top; a rock cell at or below it fills the whole depth. Sand stays
  solid through the layer's whole depth. Rock and sand everywhere else (their cells, pore
  water, light, films) are as before; only the solve lets water past the rock's narrow top.
- Format 15 carries both to every tank: the parameters from the program's defaults, the second
  turbine added where the program places it, the water solved anew.

Outcome in one solve of the closing run's tank (`c01.reef` loaded through the upgrade, the
probes `shear_probe` and `coral_flow_probe` in `tests/settle_probe.rs`; no days run). The
figures are the median speed and the share of particles over the place that settle there,
before → after:

| place | n | median speed | settle share |
|---|---|---|---|
| rock tops, sheltered | 140 | 1.2 → 4.1 cm/s | 0.62 → 0.13 |
| rock tops, exposed | 175 | 2.0 → 6.5 cm/s | 0.40 → 0.01 |
| sand at the rock's foot | 32 | 0.6 → 2.3 cm/s | 0.76 → 0.37 |
| front sand elsewhere | 144 | 2.8 → 4.2 cm/s | 0.26 → 0.12 |

So particles now settle mostly at the rock's foot and on sheltered tops, as in a real tank.
All 231 Pocillopora patches meet more than 5 cm/s (all of them between 2 and 5 before), with a
mean stress of 0.023 and none at their bleaching mark. Xenia's 78 patches meet 2 to 5 cm/s or
more, with no stress. Not yet checked: a multi-day run (settling over days, the fed coral check
at lamp 1000).

## 2026-12-09: the rock as one surface for animals (save format 16, protocol 11)

- The owner, 2026-12-09: "the rock can be imagined as a continuous round surface, where any
  organism could move from the top (mid layer) to the front face". An animal of the rock
  layer can now stand on the rock's front face (`Animal::on_face`, a flag like the forager's
  `on_glass`): it crawls from the rock's top and sides onto the face and back, lets go of the
  face into the front layer's water, lands on it crossing back from the front water, senses
  and grazes the face slot's film under the face's light. A face is standable where the rock
  layer's cell is rock, the front layer's fine cell before it is water and no coral fills it.
- No parameter changes. The save format goes 15 to 16 (`save/v15.rs` freezes format 15, whose
  animals are format 14's copies in `save/v14.rs`; the upgrade puts no animal on a face;
  fixture `tests/data/format14.reef` checks the chain from 14). A tank of format 14 (the stage 3
  tank deployed on 2026-12-09) needs `reef migrate` or a new tank. The wire
  protocol goes 10 to 11 (the animals picture's `layer` 4, `/api/animal`'s `"face"`).
- On the page (display only): animals are drawn spread in depth through their layer
  (`palette.js` ANIMAL_BANDS, ANIMAL_RIM_IN_PX) and move between two pictures by their
  species' gait (ANIMAL_GAIT: copepods dart and pause, snails glide); the trochus's sprite
  turns its foot toward what it stands on and shows its shell on the rock's face.
- The face check (`tests/face_probe.rs`, one fed day, lamp 1000, feed 0.18 g a day, on a copy of
  the live tank at day 37.08, two trochus added). First run: the front layer's share of the
  copepods grew from 0 to 34 % in the day, by day as well (a copepod let go of the face into
  the front water and, never asking to cross, settled on the front glass for good). Owner,
  2026-12-09: a drifter of the swarm letting go of the face drops into the rock layer's water
  nearest; one in the front water before a standable face that holds settles on the face; one
  swimming free in the front layer with the rock layer's water behind it goes back. Second run,
  with these: the front layer holds 0.2 % of the copepods' minutes (at most 0.4 % at any
  4-hour mark); the copepods spend 11.9 % of their minutes on the face, 44.2 % on the rock
  layer's outline, 27.4 % on sand, 13.1 % on the glass, 3.3 % in open water; the copepods grew
  from 4233 to 6745; the face film still grew (1.06e-2 to 1.38e-2 mol C); the snails spent
  23 % of their minutes on a face (3 % in the first run).
- The trochus's starter brains fitted anew (owner, 2026-12-09: "trochus brain should of course
  be recreated"): `reef seed-forager trochus` on the copy of the live tank at day 37.08 (40
  snails, 2,000 steps, 2,000 tries a net; 437 s), with the rock's face in the moves. MSE 0.0116
  to 0.0138 and agreement 17 to 27 % (the first stock, on the default tank before the face:
  0.012 to 0.015 and 4 to 13 %). In the face check two snails of the new stock spent 1.7 and
  11 % of their minutes on a face and kept 40 and 43 % of their reserve; the live tank's two
  snails, on their own older brains, starved (one on the right side pane all day).


## 2026-12-09: animals sense depth and cross between the front and the rock layer when it is better there

- The owner, 2026-12-09: "any animal could reach any layer, by its respective means of
  movement", crossing because it is beneficial, never by chance; "every animal then has a sense
  of the x, y, and z axis". Design `2026-12-09-depth-crossing-design.md`.
- The swarm senses depth (`brain.rs`, 32 to 37 inputs): the food and light of the place it
  could cross to frontwards and backwards (`senses::depth_place`), and the depth part of the
  way away from an animal that eats it.
- Tisbe, on a surface by day, crosses where the food is better by more than
  `rule::TISBE_CROSS_GAIN` = 0.1 of its saturation (author's call, 2026-12-09); it crosses away
  from an eater in the next layer.
- An asked crossing is instant where a landing exists; the sand bed, the face and the face's
  foot on the front sand are crossed holding. Removed: fixes (a) and (b) above; landing on the
  face by holding alone. Letting go of the face puts any animal into the front water.
- The back layer stays water only and is closed to animals from the rock layer (owner,
  2026-12-09); the overflow therefore exports no animals.
- No save format or protocol change. Not yet checked: the on-demand side-world check (the front
  layer's share of copepods and snails, the copepods' growth).
- The trochus's starter brains fitted anew on the depth-crossing movement (owner, 2026-12-10):
  `reef seed-forager trochus` on a copy of the owner's live tank at day 45 (40 snails, 2,000
  steps, 2,000 tries a net; 4 min 49 s, 4 threads), the rule's moves now crossing through
  `motion::move_animal`. MSE 0.0081 to 0.0110, agreement 24 to 32 % (the stock of 34fb643:
  0.0116 to 0.0138, 17 to 27 %). Not checked in behaviour (no side-world run).

## 2026-12-10: copepods hidden in the rock as pools (stage 3, before any simulation with pools)

Design `docs/superpowers/specs/2026-12-10-copepod-pools-design.md` (owner, 2026-12-10: approach
B, "hide 99 %"); plan `docs/superpowers/plans/2026-12-10-copepod-pools.md`.

- `tisbe` `represents` = 1 (was 10, owner's call): a copepod outside the rock is one real
  copepod; the hidden ones are numbers in a pool per rock or sand surface slot.
- `[pool]` in the Tisbe file, author's calls fixed before any run:
  - `hide_per_day` = 1.2: a copepod is out for about a day. In the face check (2026-12-09) a
    copepod spent 83 % of its minutes on a surface that has a pool (outline 44.2, face 11.9,
    sand 27.4 %), so 1.2 × 0.83 = 1 per day.
  - `emerge_per_day` = 0.0101 = 1.2 × 0.83 / 99: about 1 % outside by day.
  - `night_emerge` = 3 (accepted by the owner as a first try; an assumption): three times the
    release at night, and nothing hides at night. Night for a pool is the rule's light sense at
    its release cell below the pool's mean `night_light` dial.
  - `diffuse_per_day` = 300: D = ½ × `speed_crawl`² × 10 s × 0.1 (active a tenth of the time)
    = 1.25e-7 m²/s, over (6 mm)² = 3.5e-3 per s, about 300 per day to each neighbouring pool. A
    pool moves the share 1 − exp(−k × n × dt) of its heads per coral step, split equally among
    its n neighbours.
- A pool's body (author's calls): its young and adults are each stepped as one body of their
  heads (`AnimalBody::scaled`). Deaths are the expected share, n × the step's chance of death.
  Adults also die of old age at 1 / 24 per day (the adult stage's days), young never. The young
  mature at 1 / 6.2 per day (the young stage's days). Adults whose reserve is at least the pool's
  mean `breed_reserve` dial times their carbon give `brood_size` / `brood_days` young per head
  per day, paid at `c_egg` from the reserve above that threshold. A pool grazes as its heads
  with each stage taking at most half of what its slot's film offers in a step, and breathes
  the open water at its release cell, as a single copepod standing there.
- A released copepod gets its stage drawn by the stages' heads, that stage's mean carbon,
  reserve and harm per head, the pool's dials mutated once (`animal.mutation_sigma`), an age
  uniform over its stage, a brood timer of 0, and the species scent with individual noise. A
  copepod that hides adds its carbon, reserve and harm to its stage and its dials to the pool's
  carbon-weighted mean. A pool with fewer than 1e-6 heads is dropped, its carbon to its slot's
  particles.
- A new tank seeds `copepods_per_l_rock` × rock litres real copepods in equal shares into the
  pools of the rock layer's rock surface slots, half young and half adults by heads, at their
  stage's size with a quarter of `reserve_max`, paid from the rock's dead material as before. No
  copepod is outside at the start.
- Format 17 → 18: every copepod goes, as its ten heads, into the pool of the nearest pool slot of
  its layer. A tank without pool slots keeps each as ten single copepods.
- Display only: copepods drawn at opacity 0.35; drifting trochus eggs and larvae drawn as motes,
  2e-4 motes per larva per m³, at most 200, pale cream.

## 2026-12-10: copepod pools as built, and the one check

Corrections to the entry above, as the code was built (plan `2026-12-10-copepod-pools.md`,
Task 5 and 7 rulings), written after the first check:

- A pool's young and adults graze their slot's film together, as all their heads, at most half
  of what the film offers in a step (not half for each stage: two calls would each see the
  untouched film). A pool breathes and gives off to the open water, so its dead become
  particles of the open water, not of its slot.
- A new tank seeds only adults (design section 4), not half young and half adults.
- Only a pool with fewer than 1e-6 heads whose slot no longer has a cell to stand on is dropped;
  its carbon goes to the open water's particles. Every slot with a cell holds a pool, empty or
  not.
- **Release made whole by chance (fix found by the check).** As first built, each pool kept the
  heads due to come out (`waiting`) until a whole one was due. Crawling spreads a tank's
  copepods over about 2,000 pools of a few heads each, so no pool ever reached one: in the first
  two-day run no copepod came out. Now each step's due heads, `heads × (1 − exp(−rate × dt))`,
  are rounded to a whole number by chance, so the expected release is kept however thin the
  pools are (test `pools_release_their_share_while_they_crawl`). Heads born and died are counted
  the same way.

The check (`tests/pool_probe.rs`, run once, 2026-12-10): no copy of the live tank was in the
session, so it ran on the default tank (`reef new --seed 7 --start-unix 0`) made by the program
before the pools (format 17, migrated on load into 475 pools), lamp 1000, feed 0.18 g a day, two
days. Books closed (drift under 1e-13). The share of copepods outside rose from 0.4 % after 4
hours to 0.8 to 1.1 % by day on day 1 and 2.3 to 2.5 % by day on day 2, still rising: singles off
a pooled surface (open water, glass, the back layer) do not hide, and three times as many come
out at night. The copepods fell from 9,720 to 6,793 in the two days; the program before the
pools, on the same tank and settings, fell from 9,720 to 7,480: a new tank's films are too thin
for them in both, the pools a little more so. No re-fit of `emerge_per_day`: the share had not
settled and a new tank is not the live one; the live tank's export decides (handoff).

## 2026-12-10: shared rule dials and the trochus's detailed rule

Frozen before any new-rule acceptance result was seen:

- The trochus is a rule species with six inherited dials, in order: `food_half` 0.5 (0.05 to
  5.0), `least_speed` 0.2 (0.05 to 1.0), `gradient_min` 0.05 (0.005 to 0.5), `cross_gain` 0.1
  (0.01 to 1.0), `blocked_escape_steps` 12 (1 to 120), and `day_speed` 0.65 (0.1 to 1.0). All
  are author's calls; their units and sources are in `animals/trochus/species.toml`. Mutation is
  the existing bounded multiplicative dial rule.
- Night is below log-light 0.05. Food halves the crawl at `food_half`, never below
  `least_speed`; day multiplies that speed by `day_speed`. A sufficient four-way taste gradient
  sets the heading, otherwise one blocked step turns right. Front/back taste advantages over
  `cross_gain` request a crossing.
- After `blocked_escape_steps` consecutive blocked inputs, the snail drops by setting hold and
  speed to 0 and resets the streak. On bare glass with no food taste, it leaves backwards after
  `ln(1 + 24)` on the since-meal scale. At water row 0 it crawls down. Harm at least 0.1 makes
  it hold still.
- Spawning is requested on a dark step with `moon_lit <= 0.05` when the existing adult and
  reserve conditions hold; `spawn` continues to enforce brood rest and the other body checks.
- Physiology, movement, diet, body and spawn parameters are unchanged. The acceptance results below
  were seen only after these additions were frozen and implemented.

Measured on the read-only day-45 aquarium copy (SHA-256
`8832edb3d7d5e210b6de3b21ef87d653f9eecbdffe43df7a8a00c187e43a5ccd` before and after):

- The real 600-step `World::step` check moved snail 13434 from (207.9, 167.8) to (202.8, 167.8),
  5.1 fine cells, ending in the front layer with 1 blocked step and reserve 2.304268e-5 mol C.
  Snail 13435 moved from (26.0, 127.0) to (37.6, 113.2), 18.0 fine cells, ending on the rock face
  with 0 blocked steps and reserve 1.924911e-5 mol C. Both pass the fewer-than-300-blocked-steps
  acceptance floor.
- The single one-day `face_probe` (lamp 1000, feed 0.18) ended with all five snails alive. Added
  snails 24930 and 24931 spent 44.7 % and 99.9 % of their minutes on a face, respectively, and 0 %
  on glass; they finished in the front and rock layers with 11 % and 6 % of their greatest reserve.
  Face film changed from 1.728e-2 to 1.745e-2 mol C, back film from 1.204e-1 to 1.226e-1 mol C,
  and the animals ate 1.720e-3 mol C that day. No dial or fixed branch changed after either result.

## 2026-12-10: persisted coral network/rule controllers

Frozen before the fixed 10-day, two-seed comparison; no rule, dial, day, seed or scoring setting
changed after its outcomes were seen:

- Every colony and drifting piece carries `CoralBehaviour::Network(Net)` or `Rule(Dials)` in save
  format 19. Every older controller upgrades as `Network` with exactly its old weights. Shop frags
  and existing stocks remain networks; networks, stock files and the resumable coral hatchery stay.
- Pocillopora dials are `ext_lit` 0.95 (0.05 to 1), `ext_dark` 0.95 (0.05 to 1), `touch_ext`
  0.05 (0.001 to 0.5), and `feed_gain` 0.5 (0.05 to 1). Xenia has those four, then `pulse_lit`
  and `pulse_dark`, each 0.95 (0.05 to 1). All are author's calls; units and sources are in the
  species files. Rule children use the shared bounded multiplicative mutation with
  `microbe.mut_sigma`; network children keep `perturb_net`. Attachment does not mutate again.
- Extension is `ext_lit` at log-light at least 0.05, else `ext_dark`, multiplied by
  `0.5 + 0.5 × (1 - exp(-flow))`. Touch above 0 or stress at least 0.5 overrides it with
  `touch_ext`. Feeding is `feed_gain × extension × (1 - exp(-food))`.
- Pocillopora alone attacks at 0.5 when foreign contact is above 0.5. Mucus is
  `max(0.1, stress)`; expulsion is stress clamped to 0–1. Pocillopora requests spawning at
  `reserve >= ln(1 + reserve_keep / 0.1)`, with the existing body/maturity checks unchanged;
  Xenia does not spawn. Xenia pulses at `pulse_lit`/`pulse_dark` by the same light threshold.
  Unused outputs are 0. Growth, feeding physics, stress, bleaching and matter books are common.

### Fixed comparison outcome (run once)

`target/tmp/coral-rule/comparison.json` is the complete report. It used the read-only format-17
day-45 aquarium, format 19 in memory, 10 tank days, seeds 1 and 2, two threads, and the unchanged
side-world score. The four runs took 1 h 56 min 57 s. All 21 original colonies were represented
once in each run with identical paired starting tissue/species; every metric was finite and the
reported means were independently recomputed. The aquarium SHA-256 remained
`8832edb3d7d5e210b6de3b21ef87d653f9eecbdffe43df7a8a00c187e43a5ccd`.

All 21 colonies survived in all four runs. Tissue is mol C, skeleton gain is mol CaCO3, symbionts
are per host, and stress/extension/pulse are the report's hourly cell averages (stress max is the
worst hourly cell value). Lit/dark extension and pulse are in the same two columns.

| species | seed | arm | tissue start → end (change) | skeleton gain | sym/host start → end | stress mean / max | ext lit / dark | pulse lit / dark |
|---|---:|---|---|---:|---|---|---|---|
| Pocillopora | 1 | network | 0.514668739 → 0.505246338 (−1.831 %) | 0.055755053 | 0.168230093 → 0.181042201 | 0.023045896 / 0.566608906 | 0.981048 / 0.979646 | 0 / 0 |
| Pocillopora | 2 | network | 0.514668739 → 0.505189251 (−1.842 %) | 0.055683117 | 0.168230093 → 0.181062753 | 0.023046166 / 0.566608965 | 0.981048 / 0.979645 | 0 / 0 |
| Pocillopora | 1 | rule | 0.514668739 → 0.485701248 (−5.628 %) | 0.048108952 | 0.168230093 → 0.187365304 | 0.010452012 / 0.482311815 | 0.624378 / 0.621281 | 0 / 0 |
| Pocillopora | 2 | rule | 0.514668739 → 0.485732406 (−5.622 %) | 0.048167516 | 0.168230093 → 0.187308447 | 0.010389917 / 0.482311904 | 0.624764 / 0.621705 | 0 / 0 |
| Xenia | 1 | network | 0.251469599 → 0.248257514 (−1.277 %) | 0 | 0.063713961 → 0.065261406 | 0.000131783 / 0.033551801 | 0.980827 / 0.979814 | 0.207497 / 0.207159 |
| Xenia | 2 | network | 0.251469599 → 0.248257063 (−1.278 %) | 0 | 0.063713961 → 0.065261602 | 0.000131784 / 0.033552047 | 0.980827 / 0.979814 | 0.207497 / 0.207159 |
| Xenia | 1 | rule | 0.251469599 → 0.244891248 (−2.616 %) | 0 | 0.063713961 → 0.065801656 | 0.000060049 / 0.025039652 | 0.648422 / 0.645428 | 0.207871 / 0.207967 |
| Xenia | 2 | rule | 0.251469599 → 0.244662808 (−2.707 %) | 0 | 0.063713961 → 0.065871476 | 0.000060049 / 0.025039652 | 0.649074 / 0.646141 | 0.207835 / 0.207967 |

The unchanged side worlds gave:

| species | seed | score network / rule | extension lit/dark, network | extension lit/dark, rule | pulse lit/dark, network / rule |
|---|---:|---|---|---|---|
| Pocillopora | 1 | 0.061707868 / 0.055903056 | 0.974341 / 0.975615 | 0.619994 / 0.619994 | 0 / 0 |
| Pocillopora | 2 | 0.060446179 / 0.055512287 | 0.974823 / 0.974822 | 0.610692 / 0.610692 | 0 / 0 |
| Xenia | 1 | 0.027667122 / 0.024413653 | 0.972760 / 0.974703 | 0.050000 / 0.050000 | 0.219645 / 0.218713 and 0.219231 / 0.219231 |
| Xenia | 2 | 0.029329557 / 0.027399481 | 0.974212 / 0.972434 | 0.108572 / 0.108572 | 0.219707 / 0.218797 and 0.219231 / 0.219231 |

Between-seed reading, without an automatic winner:

- Survival is tied. For Pocillopora, networks retained more tissue and laid more skeleton, and
  their two-seed mean side-world score was 0.061077023 against the rule's 0.055707671. These arm
  differences exceed both arms' observed seed spreads. Rules instead had lower mean and worst
  stress and higher ending symbionts/host, also beyond the seed spreads.
- Xenia networks retained more tissue (−1.277/−1.278 % against −2.616/−2.707 %). Their mean score
  was 0.028498339 against 0.025906567, a gap of 0.002591772: larger than the network arm's
  seed-to-seed spread (0.001662435), but smaller than the rule arm's (0.002985829). Seed 1 favours
  the network by 0.003253469 and seed 2 by 0.001930076, so this does not clear every within-spread
  reading. Rules again had lower stress and higher ending symbionts/host.
- Networks kept both species about 98 % extended. Rules averaged about 62 % for Pocillopora and
  65 % for Xenia in the whole tank; rule Xenia extension in the side world was 5.0 % and 10.9 %.
  Xenia pulsing stayed close in absolute terms (whole-tank means about 0.2075 network and 0.2079
  rule; side worlds about 0.219 for both). Lit and dark values were close within every arm.
- Matter drift was 1.497985495e-12/1.456399461e-12 for network seeds 1/2 and
  4.895076143e-13/5.203598792e-13 for rule seeds 1/2. Thus the plan's strict 1e-12 check passed
  for both rule runs but **not** for either network run. These residuals are far below the existing
  30-day conservation gate of 1e-9, and the network controller dispatch did not change physiology
  or bookkeeping, but the report has no per-element inventory with which to isolate their source.
  This is a failed strict validation to retain, not a result to hide or use to choose an arm.

Both normal release suites passed after the run in 2 min 59.338 s (reef-core: 801 passed, 12
ignored; all reef unit, integration and doc tests passed). No second comparison, parameter tuning,
network removal, hatchery removal, push or deploy followed the outcomes. The owner still decides
whether to keep coral networks or adopt rules.

## 2026-12-10: one simulated trochus is one real snail

- `trochus` `represents` = 1 (was 3, owner's call): one simulated and rendered snail is one real
  snail. The sourced per-head body numbers are unchanged. Loading no longer triples `c_adult`,
  `c_egg`, `graze_rate` or `clearance`, so each snail has 2.0e-3 mol C of adult structure, grazes
  at most 2.8e-9 mol C/s and clears 1.0e-12 m³/s. `resp_25` remains 0.027 mol O₂ per mol C/day;
  oxygen demand falls with the smaller structure and reserve. Reserve share, assimilation, stress,
  movement and behaviour values are unchanged.
- The shop's existing stocking formula now suggests 15 simulated snails in the default tank (was
  5), still 30 L per real snail. `animal.max_foragers` remains 200, now 200 rather than 600 real
  snails at most.
- Save format 20 → 21 splits every old Trochus representative into three one-snail foragers at its
  original valid place. The original keeps its id and the two clones receive fresh ids; structure
  and reserve are divided equally, while age, stage, sex, harm, dials, rule state and surface flags
  are preserved. Total population and matter stay unchanged. Cohorts already count real eggs and
  larvae and store carbon per real egg/larva, so their counts and `c_each` stay unchanged; every
  settled larva now makes one young forager.

## Appendix: the rock design numbers of 2026-12-04 (stage 1, plan 5)

Moved here from the plan when the plan was removed; `default.toml` cites it for `k_trap` and
the other rock parameters of that day. The figures are of the 3 mm grid of stage 1.

From the oxygen diagnosis, measured on the plan-4 day-82 reference tank (19:39 tank time) and derived. W = pore water of one rock cell = 0.40 × 5.85e-6 m³ = 2.34e-6 m³. Open water 0.3386 m³. Saturation ≈ 0.21 mol/m³ O2.

**Why the inside is oxic today** (measured; per m³ of pore water):

| depth bin (cells from water) | 0 | 1 | 2 | 3-4 | 5-9 | 10+ |
|---|---|---|---|---|---|---|
| O2 (mol/m³) | 0.202 | 0.190 | 0.190 | 0.189 | 0.185 | 0.171 |
| O2 use (mol/m³/day) | 7.2 | 0.50 | 0.099 | 0.015 | 0.0008 | 0.00016 |
| living C (mol C/m³) | 41 | 7.2 | 1.5 | 0.21 | 0.0096 | 0.0016 |
| particles (mol C/m³) | 30 | 3.1 | 0.69 | 0.10 | 0.005 | 0.001 |
| labile DOC (mol C/m³) | 1.3e-3 | 1.3e-4 | 1.1e-4 | 8.5e-5 | 9.1e-5 | 1.6e-4 |

The cause is that oxygen use is missing, not that supply is too fast. Pore diffusion is 3.4× molecular (`flush`). Even without it, frozen demand leaves the deep bins at 45% saturation.

**Two-box rock cell** (derived):

| σ (m²/m³) | L = 1/(2σ) | k_i (f_s 0.2) | inside use for < 10% sat. | per cell | trap share needed | k_trap |
|---|---|---|---|---|---|---|
| 75 | 6.7 mm | 0.86 /d | 0.15 mol/m³/d | 2.9e-7 mol C/d | 0.044 | 0.005 /d |
| **150** | **3.3 mm** | **3.4 /d** | **0.61** | **1.15e-6** | **0.18** | **0.02 /d** |
| 300 | 1.7 mm | 13.7 /d | 2.5 | 4.6e-6 | 0.71 | 0.24 /d |

- The trap share is relative to a lit rock cell's particle turnover: 27.9 mol C/m³ × 0.1/d × W = 6.5e-6 mol C/day.
- The condition per cell is 0.36·D_s·σ²·W, independent of f_s.
- Dissolved organic matter alone can burn at most DOC/O2 = 0.6% of the oxygen diffusing in.
- Deposition from the water in the unfed tank is about 2e-5 mol C/day for the whole tank, against 9.1e-3 of particle turnover in the pores. Hence the trap acts on particles formed on the surface.

**Surface O2 of a film like today's lit rock** (6.7 mol/m³/d on W), front contact only:

| σ | δ 0.5 mm | 0.76 mm | 1.0 mm | 5 mm |
|---|---|---|---|---|
| 150 | 0.16 | 0.13 | 0.11 | anoxic |

**Nitrate and ammonia, reference tank** (σ 150, anoxic nitrate-limited insides):

| case | nitrate removal | NH4 released inside (relocated) |
|---|---|---|
| all 14,027 rock insides | 4.4 µmol/L/day | 8.9 µmol/L/day |
| insides behind today's 977 water-touching rock cells | 0.31 | 0.62 |

Anoxic insides hold about 33 µmol/L of ammonium. The surface nitrifiers see about 2% of their capacity from it.

**Cost** (measured, loaded 4-core machine, 2 threads): 134 ms per step on the day-82 tank, of which transport is 2.7 ms. 11 strains are present in all 19,586 slots. Metabolism scales with slots: 33,613 slots means about 1.7× the step time.

### Appendix B: Every place that assumed "slot = one porous cell"

| place | file:line (before this plan) | what this plan does | task |
|---|---|---|---|
| numbering, `slot_xy`, `n_porous` | grid.rs:74, 83, 90 | `n_slots`, `cell_of`, `is_inside`; `slot_xy` refuses insides | 1 |
| `porous_pairs` | grid.rs:105 | unchanged (porous only); `inside_pairs` added | 1 |
| `water_faces`, `open_above` | grid.rs:122, 128 | 0 / false for insides | 1 |
| grid check | grid.rs:44 | also checks `inside_cells` | 1 |
| pore volumes | fields.rs:128 | surface/inside split, `crowd_m3` | 1 |
| `PoreFields::new` | fields.rs:108 | `n_slots` | 1 |
| world creation | world.rs:221-262 | sizes; insides get seawater, phosphate and silicate as rock | 1 |
| `check_shape` | world.rs:407 | `n_slots`, blocks from `n_slots` | 1 |
| cache sizes, block count | world.rs:472, 541, 697, 732 | `n_slots` | 1 |
| `seed_registry` | strain.rs:207 | `n_slots` | 1 |
| save / migrate | save.rs:14, 85, 97; migrate.rs | VERSION 3, upgrade, verdict note | 1 |
| `pore_pairs` | transport.rs:23 | kind porosity, sand flush at top, inside pairs | 2 |
| `surface_contacts` | transport.rs:65; flow.rs:200 `exposure` | front term for rock surfaces; insides none (`exposure` 0) | 2 |
| `landing_sites` | transport.rs:119 | unchanged (`open_above` false for insides) | 2 |
| `hydrolyse` | transport.rs:159 | unchanged | 2 |
| trap, sand mixing | new | `trap_with`, `mix_particles_with` | 2 |
| `at_slot`, `derive_light`, `strain_outputs` | light.rs:227; world.rs:493, 607 | `at_surface`; insides dark | 3 |
| densities in `block_sense`, `block` | world.rs:555-680 | `crowd_m3` | 4 |
| `surface_slots`, `attach_detach_with`, attach cache | dynamics.rs:46, 56; world.rs:697 | area weights; insides excluded | 4 |
| `spread` | dynamics.rs:86 | plus surface–inside creep | 4 |
| `place_live_rock` | strain.rs:256 | films both, dead material inside | 4 |
| `mutate`, `bury`, `split_strain` | dynamics.rs:139, 224; strain.rs:157 | unchanged (work per slot) | — |
| films | reef/src/serve/frame.rs:246 | `pore_c[..n_porous]` | 5 |
| light picture | frame.rs:269 | `surface_light` in porous cells | 5 |
| `/api/cell`, lens | reef/src/serve/inspect.rs:93, 59 | surface + inside; lens surface | 5 |
| strata | reef/src/experiment/strata.rs:72-220 | places | 5 |
| CLI count | reef/src/main.rs:402 | prints cells and slots | 5 |
| tests that assume slot = cell | transport.rs, dynamics.rs, light.rs, strain.rs, frame.rs:323, 444 | updated where they size by `n_porous` | 1–5 |


## 2026-12-10: Species audit fixes (save format 21 -> 22)

Recorded from `docs/species-review-2026-12-10.md` and `docs/superpowers/specs/2026-12-10-species-audit-fixes-design.md`:

- **Animals (shared physiology)**:
  - `animal.body.stress_floor = 0.05` (both `tisbe` and `trochus`): prevents trace ambient TAN/NO2 (`< 5%` of `tan_tol`/`no2_tol`) from blocking healing and accumulating fatal `harm` in healthy tanks; healing is now smooth `heal_per_day * harm * (1 - stress) * dt_d`.
  - Allometric scaling of intake (`M^0.75`) and locomotion (`M^(1/3)`), growth respiration (`GROW_RESP_SHARE = 0.25`, conserving C/N/P/O), Q10-scaled life-stage durations, and zero-mean `Animal::signature`.
- **Trochus (`animals/trochus/species.toml`)**:
  - `body.shell_mol_per_c = 10.5`: aragonite CaCO3 shell calcification (`CALCIFY` reaction) on structural growth, capped by Alk/Ca/Dic; dead snails drop an `EmptyShell` that dissolves only when aragonite `omega < 1.0`.
  - `body.brood_reserve = 0.22` (above female spawn cost `0.18`), juvenile stage `365 d` (`c_share = 0.7`), adult `5114 d`, size maturity gate (`c >= 0.5 * c_adult`).
  - `spawn.larva_mort_per_day = 1.5`, `spawn.larva_resp_mult = 15.0`; joint O2 budgeting across swarm, pools, foragers, and drifting larvae; `water.today.settled` booked only when a settler is placed.
  - `senses.rs` face taste (`Front -> Depth::Face`), `Layer3::Front` water on `on_face`, depth-crossing no longer sets `blocked`, glass axis-aligned edge sliding, and earlier departure from bare glass (`6 h`).
- **Tisbe (`animals/tisbe/species.toml`)**:
  - Sexual reproduction: `Animal::{female, mated_broods}`, `body.female_share = 0.5`, `SPERMATOPHORE_BROODS = 4`, spatial mating in `swarm_turn`, and `female_share * adult.n / (adult.n + 1.0)` scaling in pools.
  - `body.brood_size = 45.0`, `body.reserve_max = 0.65`, `body.brood_reserve = 0.55`, `breed_reserve` dial `0.55..0.65`, determinate `stage 0 c_share = 1.0`.
  - Per-sub-step current resampling (`<= 0.5` fine cell) and wall-sliding for swimmers in `animal/motion.rs` (resolving front-left glass copepod pileup); gradual young starvation and size-scaled grazing in pools; release age clamped `<= lifespan_days`; 3x3 coral-touch sensing and `on_face` coral capture in `Layer::Front`.
- **Corals (`species/pocillopora_damicornis/species.toml`, `species/pulsing_xenia/species.toml`, `params/default.toml`)**:
  - Added `Field::Alk` (`2 * calc_max`) to coral `Demand` and calcification cap.
  - Scaled Xenia pulsing `stir` and `pulse_cost` by extension `e`; capped Xenia crown light interception at `2.0 * FINE_M * colony.depth_m`; summed overlapping stalk crowns in `soft.rs::crown_areas`.
  - Added `body.temp_min = 18.0` cold stress and Q10 scaling on symbiont `maint_sym`/`pmax`/`sym_growth_max`; capped `screen` host density at `host_c_m2`; removed dead `k_tan`, `k_no3`, `k_po4`, and `light.scatter_reach`.
  - Eliminated hostless symbiont cells via `Colony::seed_host` + capped buried-cell tissue transfer; made `pulsing_xenia` non-aggressive (`reach_cells = 0.0`, `attack_rate = 0.0`, `attack_cost = 0.0`, `pulse_dark.start = 0.05`); gated coral attacks on `host_c > 0 && ext > 0.05` with additive daily cap and `sym_remnant` floor; fixed larval predation via `catch_copepods` independent of drifting microbes; fixed `CoralRule` and `coral::needs::feeds_on`.
  - Pocillopora recruits now settle as 1-cell (`3 mm`, `depth_m = FINE_M`) juveniles that deepen proportionally with `skeleton_mol` before branching; added `stony.brood_cooldown_days = 29.5` and lunar brooding window (`moon_lit <= 0.15`).
- **Microbes**:
  - Diatom frustule silica is stored in living biomass (`Strain::{pool_si, pore_si}`, `Budget::d_biomass_si`) and released to particulate `Field::Opal` on lysis, grazing (micro-grazer, animal, coral drift), and culling; exported proportionally by skimmer and water change; `World::drift_since` verifies all 6 elements including `Si`.
- **Save format `v21 -> v22`**:
  - Added `save::v21` migration healing legacy doubled scent signatures, accumulated bogus harm, hostless coral symbiont cells (shed into detritus conserving all 6 elements), Trochus shells, Tisbe sex/mating, and Xenia attack parameters.

## 2026-12-11: swimmers carried by the water (format 23)

Plan `docs/superpowers/plans/2026-12-11-swimmers-carried-by-water.md`.

- **Save format `v22 -> v23`**: `Current` gains `nu_t`, the turbulent part of the fluid solve's
  mixing-length eddy viscosity (`hydro::ns::viscosity` less `hydro.nu`), m²/s, per slab cell.
  A format-22 tank's water is solved anew on load (`save::v22`), its pending solve dropped.
  No parameter value changes.
- **Re-pinned hashes**: `world::tests::the_step_is_unchanged_by_the_review_fixes` and
  `the_daytime_step_is_unchanged` are re-pinned only because the file is longer by `nu_t`;
  written without it (as format 22) the 400-step and 100-step worlds give the earlier pins'
  bytes exactly.
- **New constant `animal::drift::SC_T` = 0.7** (turbulent Schmidt number; the plan's
  recommended option D1, taken by the plan's executor because the plan was asked to be
  implemented; D2 likewise; not yet confirmed by the owner): eddy diffusivity `K = nu_t / SC_T` for the turbulent step of
  free swimmers and their turbulent exchange between the front and the rock layer. Source:
  Tominaga & Stathopoulos 2007, Atmos. Environ. 41:8091, a review of turbulent Schmidt numbers
  of 0.2 to 1.3 in CFD of dispersion, 0.7 the common default. Recalled, not opened on this date:
  to be checked when the species file's entry is written.
- **Free swimmers carried by the water** (`animal::drift`, `animal::motion::move_animal`): a
  turbulent random step per axis `dK/dx dt + N(0, 2 K(x + dK/dx dt / 2) dt)` (Visser 1997,
  Mar. Ecol. Prog. Ser. 158:275: without the drift term a walk gathers where K is low; the plan
  wrote `N(0, 2 K dt)`), and a crossing front/rock with chance `1 - exp(-rate dt)`,
  `rate = max(0, ±w_b) / h + K / (h d)`, `d` the distance between the layers' middles (the plan
  wrote `K / h²`, which leaves the front layer at `h_front / h_rock` = 0.6 of the rock layer's
  concentration in still depth). Both changes came from the branch's final review. No species
  rule changed.
- **Probe before and after (Task 1 and Task 5): not run.** The copy of the live tank of
  2026-12-10 (`live-ring.reef`) is on the server and was not reachable from the session that
  built this; the inference that the water leaves the converging plane in depth is not yet
  confirmed by the probe (`tests/drift_probe.rs`), and the acceptance numbers are open.

## 2026-12-11: bristle worm parameters frozen

Design `docs/superpowers/specs/2026-12-11-stage3-patch3-detritus-loop-design.md`, plan
`docs/superpowers/plans/2026-12-11-stage3-patch3a-worms.md` (Task 4). New species file
`crates/reef-core/animals/capitella/species.toml` and sheet, written from the literature search of
2026-12-11 (`docs/tasks/2026-12-11-capitella-sources.md`) before any simulation with the species.
Every number's source, derivation or "assumption" is in the file; the main ones:

- `c_adult` 2.5e-5 mol C (a 5 mg wet worm; carbon share 0.40 of dry mass is an assumption),
  `c_egg` 2.2e-8 (derived from egg size, an assumption), `brood_size` 150 (30 to 400 sourced),
  `brood_reserve` and the `breed_reserve` dial 0.16, `reserve_max` 0.4 (assumption).
- `resp_25` 0.076 mol O2 per mol C per day (Gamenick et al. 1998 and Linke-Gamenick et al. 2000 at
  about 16 C, scaled with `q10` 2.0, an assumption); `graze_rate` 1.2e-10 mol C per s (Selck et
  al. 1998 egestion, sediment carbon an author's call, feeding q10 2.49); `assim` 0.3 (assumption).
- `o2_min` 0.042 (half the critical 8.42 kPa of Gamenick et al. 1998), `anoxia_hours` 100 (4.2 d,
  ibid.), `temp_max` 30 (Rakocinski & Gillam 2017), `lifespan_days` 94, young stage 28 days
  (author's call between Meyer et al. 2015 and Linton & Taghon 2000), `brood_days` 5.9.
- `speed_swim` 0 (it does not swim), `sink_speed` 0.01 (assumption), `feed_share` 0 (author's
  call), `tan_tol` 2.0 (assumption), `deposit = true`.
- `[pool]` `reach = "Burrow"`; `hide_per_day` 1.0; `emerge_per_day` 0.030, derived for 1 % outside
  by day (owner, 2026-12-11) from the share of worm pool sites that meet water in the default tank
  (`reef new --seed 7`): 3,897 of 11,780 sites, 0.33, counted from the tank's geometry before
  any run; `night_emerge` 3 (assumption, as Tisbe); `diffuse_per_day` 300 (as Tisbe).
- Dials: `night_light` (read by the pool), `food_half`, `turn_most` as Tisbe's starts;
  `light_shun` 0.18 (about 20 umol photons/m2/s, author's call).
- The tank's worm is *Capitella* sp.: nearly every number is from the temperate *C. teleta*
  (*Capitella* sp. I) at 15 to 22 C, scaled to 25 C.

## 2026-12-11: live rock brings bristle worms (format 24)

- `animal.worms_per_l_rock` 56 (new): author's call, before any run with worms. 1000 worms per
  m2 of rock surface, converted as the copepods were (the default tank has 1.962 m2 of rock
  surface and 34.87 L of rock: 1000 × 1.962 / 34.87 = 56). *Capitella* lives at under 100 per m2
  in remnant patches and at 10^4 to 10^5 per m2 in enriched sediment
  (`docs/tasks/2026-12-11-capitella-sources.md`, section 7); no count on shipped live rock was
  found, so the low end, as for the copepods. They go into the rock layer's rock insides and sand,
  paid from the rock's dead material together with the copepods, never more than half of it.
- A tank carried over from format 23 gets the program's density and a hundredth of the worms a
  new tank's rock brings (`MIGRATED_WORM_SHARE` 0.01, author's call for the owner's "a small
  amount", 2026-12-11), paid from the dead material in its pores.
- `microbe.graze_crowding` removed (owner, 2026-12-11): the grazer strains no longer die of
  their own crowding anywhere, glass included, with or without worms in the tank. Tanks of older
  formats drop it on upgrade.

## 2026-12-11: pools release and mate over their neighbourhood (owner's ruling on the 3a finding)

Written before any run on it (plan 3b, Task 1). Applies to every species with pools (Tisbe, the
bristle worm, the amphipod).

- **The reach.** The sites a hidden adult crawls over between two broods: with
  n = mean neighbours of its species' pools × `diffuse_per_day` × `brood_days` (its crawling
  steps), 1 + π n / ln(e + n), the distinct sites a walk of n steps on a square lattice visits
  (Dvoretzky and Erdős's asymptotic π n / ln n, made 1 at n = 0; author's call), at most the
  species' pools. Tisbe (4 × 300 × 1.65): about 820 sites; the worm (4 × 300 × 5.9): about 2,510.
- **Mating.** A pool's breeding is scaled by m / (m + 1) as before, m now its own adults plus
  the mean adults of its neighbouring pools standing for each other site of its reach (0 for a
  pool without neighbours). Was its own adults alone, so that thinly spread worms (0.1 to 0.2 a
  site, 0.002 in a migrated tank) barely bred.
- **Release.** The heads due to come out of a pool stay its own heads × (1 − exp(−rate × dt)),
  made whole by chance. A pool whose drawn stage holds less than one whole head takes one from
  itself and its neighbours, ring by ring, up to its reach (the same share of that stage from
  each pool visited, so carbon, reserve and harm go with it); if they hold less than one in all,
  nothing comes out. Was nothing from a stage under one whole head, so that no worm came out.
- A released adult female is mated with the chance m / (m + 1) (certainly where the pool's own
  adults hold a whole head, as before).

## 2026-12-11: swarm animals climb the front glass (format 25)

Written before any run on it (plan 3b, Task 2). Source: the owner's decision of 2026-12-11
("snails, tisbe and amphipods all should be able to climb the front glass"); keepers report
copepods and amphipods on aquarium glass, mostly at night: context only, the behaviour an
assumption.

- **Who.** A swarm species climbs the glass with the species file's top-level key
  `walks_glass = true` (default false); a forager says so in its `[forager]` table as before.
  Tisbe gets it, the amphipod will (plan 3b, Task 3), the bristle worm does not.
- **How.** As the snail: from the front layer before an open glass tile, holding on and asked
  frontwards, it steps onto the pane; there it crawls at its crawl speed, untouched by the
  current, and grazes the tile's film; asked backwards it steps back into the front layer, and
  letting go (Tisbe does at night, to rise) puts it into the front layer's water. On the pane it
  cannot hide: there is no pool there. Its senses there are the snail's: the glass's light and
  film, the front layer's water behind it.
- **Tisbe's rule** is unchanged: it crosses onto the pane and back by its food comparison
  (`TISBE_CROSS_GAIN`), now with the pane as the place before the front layer.
- **Save.** The glass flag moves from the forager to every animal (`Animal::on_glass`); a format
  24 tank keeps its snails on the glass, its copepods off it. No parameter changes.

## 2026-12-11: amphipod parameters frozen

Written before any run on it (plan 3b, Task 3). The species file
`crates/reef-core/animals/elasmopus/species.toml` holds every number with its derivation; the
sources, how each was read and what was not found are in
`docs/tasks/2026-12-11-amphipod-sources.md`.

- **The species.** *Elasmopus pectenicrus* (Vargas-Abúndez et al. 2021, PeerJ 9:e10840) gives
  the size (8.4 mg wet), the brood (6.5 young), the sex ratio (1.34 females per male) and the
  absence of mate guarding. Its rates were never measured, so they are borrowed from *Parhyale
  hawaiensis* (tropical, same size and habitat, found in the same tanks), each marked so in the
  file: the newborn's carbon, respiration, brood interval, time to maturity, temperature range.
- **Body.** c_adult 6.6e-5 mol C (the low end, consistent with the paper's water content: its
  dry masses contradict it), c_egg 1.2e-7, resp_25 0.014, q10 2, assim 0.55, graze_rate 3.7e-10
  mol C per s (Gammarus at 13 °C, a temperate fallback, to 25 °C), brood_size 6.5, brood_days 15,
  broods_per_mating 1 (new file key, default 4 as Tisbe's spermatophores), female_share 0.57,
  young 48 d, adult 102 d, temperature 18 to 31 °C, o2_min 0.077 mol/m³.
- **Pools.** reach Surface, emerge 0.0101 and hide 1.2 per day as Tisbe's (1 % outside by day,
  owner's call, to be revisited when predators come), night_emerge 5, diffuse_per_day 600.
- **Diet.** Particles 1.0, Photo 0.8, KeeperFood 0.8, AerobicHet 0.6, Graze 0.5,
  DriftingCells 0.2 (author's calls).
- **Rule.** `Amphipod`, dials night_light, food_half, turn_most, light_shun, swim_share,
  swim_height. It breeds at its body's brood_reserve (0.1), not by a dial: the saved dials hold
  six (`behaviour::N_DIALS`), and a seventh would be dropped on the way into an animal (the
  plan's seventh dial, breed_reserve, was taken out on 2026-12-11 before any run; plan 3b,
  Task 4). Its rule: by day it hides from the light and leaves the glass, in dim light it
  searches by staying as Tisbe; at night it swims in bouts of about ten minutes, a share
  swim_share of the night, level at swim_height (plan 3b, Task 4).
- **Deviation from the plan's table:** graze_rate is 3.7e-10, not 4.4e-10. The plan's own
  derivation (0.21 per day × 2^1.2 × c_adult) gives 3.7e-10.
- No tank holds an amphipod yet: the live rock brings them from the next entry on.

## 2026-12-11: live rock brings amphipods (format 25)

Written before any run on it (plan 3b, Task 5).

- **`animal.amphipods_per_l_rock` = 36** real amphipods per litre of rock in the rock layer,
  paid from the rock's dead material with the copepods and worms. Author's call: 5 % of the
  0.73 amphipods per ml of reef rubble at Lizard Island (Kramer, Bellwood & Bellwood 2014,
  Mar. Ecol. Prog. Ser. 511:105, full text). Shipped live rock has lost much of its fauna (the
  copepods were seeded near 1 % of field counts, the worms at the low end). In the default
  tank (34.7 L of rock, 0.44 mol C of dead material) 10 % would ask about 0.2 mol C and cut
  every species; 5 % (about 1,250 amphipods, 0.1 mol C with their reserve) does not. Smaller
  tanks with less dead material per litre of rock (the small test tanks) are cut, every species
  alike, as the seeding rule says.
- They hide on the rock's surfaces as Tisbe (its slots, else the sand's).
- A tank of format 24 gets the program's density, but no amphipods: they come with new live
  rock (owner, 2026-12-11). *Reversed the same day: see "migrated tanks get a few amphipods".*
- Feeding: the amphipods' share (feed_share 0.05) joins the automatic feeder's day.

## 2026-12-11: the amphipod's bout lasts; corals do not catch worms or amphipods (review of plan 3b)

Written before any run on it (final review of plan 3b; the multi-day check was stopped and run
again after these).

- **An animal's own draw (`SIN_CHANCE`) holds for a minute** (`senses::CHANCE_WINDOW_STEPS` 6
  steps, offset by the animal's id; its salt is now its own, 0xA41B_0012, where it shared the
  value of the motion's turn salt). Drawn anew every step, the amphipod's return down lasted one
  step: from its swim height it needed two such steps in a row, so a bout begun at night lasted
  until day and `swim_share` did nothing. Now a return lasts the window (two steps of 0.2 m bring
  it down from its swim height of 0.3 m, five from the dial's 1 m).
- **`AMP_P_BACK` = 0.1 a window** (was 1/60 a step): a bout of about ten minutes as before
  (assumption). It lets go on a surface with `AMP_P_BACK` × `swim_share` / (1 − `swim_share`) a
  window, in the range of draws just above the return's, so that one touching down in its
  return window stays.
- **Species key `coral_prey`** (true unless the file says otherwise): corals that catch
  zooplankton catch a species' animals in the water only if it is prey. The worm and the
  amphipod say false: both are larger than the zooplankton a Pocillopora polyp takes (detritus
  loop design, non-goals). Since 3a the corals had caught worms outside the rock as copepods.

## 2026-12-11: migrated tanks get a few amphipods (format 25)

Written before any run on it (owner, 2026-12-11: "as with the worms, the migration should have
added some amphipods").

- **`MIGRATED_AMPHIPOD_SHARE` = 0.01** (`world.rs`): a tank upgraded from format 24 or older gets
  a hundredth of the amphipods a new tank's rock brings (`animal.amphipods_per_l_rock` × litres
  of rock), hidden in its rock's surface pools and paid from the pores' dead material, as the
  worms of format 23 (`MIGRATED_WORM_SHARE`, the hundredth the author's call there and here).
  They then multiply. Replaces "no amphipods on migration" of the entry "live rock brings
  amphipods".

## 2026-12-11: amphipods and Tisbe out about 1 % at noon, 5 % at midnight

After the patch 3b 30-day check (`docs/gates-stage3.md`), which showed about 5 % of amphipods
outside at noon and at midnight alike (Tisbe about 3 to 4 %), against the about 1 % by day
settled for both. Cause: `emerge_per_day` was set for 1 % out in a world without nights, and
hiding for about a day (`hide_per_day` 1.2) cannot clear a night's emergers by noon; the share
out peaked at dawn and was lowest at dusk. Owner, 2026-12-11: option 1 (hide within the hour by
day), 5 % out at midnight for both species.

Solved against the measured dark hours of the default tank's hiding sites (light sense below
`night_light` from about 19:00 to 08:20; 0.7 % of sites dark all day, whose released animals
crawl off and hide on lit rock by day). The model gives 1.0 % out at noon, 0.7 % in the
afternoon, 5.0 % at midnight and about 11 % at dawn, the same for both species (they share the
sites). Not yet seen in a run.

| species | key | was | now |
|---|---|---|---|
| elasmopus | `pool.emerge_per_day` | 0.0101 | 0.169 |
| elasmopus | `pool.hide_per_day` | 1.2 | 24 |
| elasmopus | `pool.night_emerge` | 5.0 | 1.22 |
| tisbe | `pool.emerge_per_day` | 0.0101 | 0.169 |
| tisbe | `pool.hide_per_day` | 1.2 | 29 (24 / 0.83, the share of a copepod's minutes on a pooled surface) |
| tisbe | `pool.night_emerge` | 3.0 | 1.22 |

`night_emerge` is now near 1: a little more come out at night than by day; the rise at night is
mostly that none go back in the dark. The worm's rates are unchanged (not asked; its pools that
meet water are fewer). No save format changes: the rates come from the species files.

## 2026-12-10: Coral colour fidelity (wire protocol 12)

- Coral state now carries symbiont carbon density (`sym`) and chlorophyll share (`pigment`) in separate bytes. Host-versus-skeleton coverage uses density alone; symbiont brownness uses their product. This corrects the previous conflation of healthy bright-light photoacclimation with bleaching without changing the biological rules or save format.
- Green Pocillopora `peak_m2_per_mol_c` 0.2 -> 1.5 m² per mol host C. This is an assumption calibrated against the green reference portrait and the actual day-79 patches at a fixed noon, not a measured concentration. At `host_c_m2 = 1.5`, peak-band absorption is 89% rather than 26%; it was the smallest tested value that kept green above red and blue under the reef lamp (mean RGB about 142,179,174 rather than 140,135,211). This value also screens symbionts from the 490 nm band in the body model and therefore is not display-only. Pink absorption was not changed: increasing it removed red/green light and made the pink form bluer.

## 2026-12-12: continuous coral fluorescence and symbiont optical depth

After the owner inspected protocol 12 in the web component: green Pocillopora had red-purple bodies with green polyps, and pink and brown remained pale. A fixed-noon trace of the real day-79 patches reproduced all three. No biological rule or save value changes in this entry.

- **Fluorescence is evaluated on every living stony body pixel**, not only where `(x × 3 + y × 5) mod 7 = 0`. The old pattern omitted six-sevenths of the body's emission while every polyp received it, producing the red-body/green-polyp mismatch. The emitted spectrum still comes from `fluorescence.js` and the patch's actual light, host carbon and pigments; dead tissue emits nothing.
- **`SYMBIONT_OPTICAL_DEPTH = 2.0` replaces `SYMBIONT_COVER = 0.6`** in `palette.js`. The band multiplier is now `swatch^(2 × density × chlorophyll)` instead of `1 + 0.6 × density × chlorophyll × (swatch - 1)`. At photoacclimated chlorophyll 0.23 the old linear operation moved about 86% of the way back toward white; attenuation retains the symbiont swatch's spectral identity while still becoming lighter as chlorophyll falls. This is a display-only calibration against the existing brown portrait and the real tank's noon spectra.
- The client xenia fixture now uses its defined light `CREAM` swatch rather than Pocillopora's dark `BROWN` swatch, matching the actual xenia asset. The existing shaded-body "never black" check passes without relaxing it.
- No unsupported red fluorescent protein was added to pink Pocillopora. Its measured CP-560 is non-fluorescent; under the tank's blue-heavy illumination the healthy pink form can therefore remain violet rather than becoming neutral-light pink. The owner chose this physical result after inspecting the actual Chromium render. The full-size day-79 check (`target/client-screenshots/day79-colours.png`) had no console errors and confirmed green colony bodies and visibly brown colonies; the pink morph remains violet.

## 2026-12-12: a third coral, the plating Montipora (format 26)

Written before any run on it. Design: `docs/superpowers/specs/2026-12-12-montipora-design.md`.
No value in `params/default.toml` changes.

- **New `Stony` numbers** `level_deg` and `plate_rise_deg` (default 0). Pocillopora keeps 0 for
  both and grows as before; a format 25 tank's stony species get 0 on upgrade.
- **`species/montipora_capricornis/species.toml`.** Sourced: symbiont density (`sym_c_m2` 0.375,
  Brown et al. 2023, PNAS, 4 to 5e6 cells/cm²), `temp_max` 30 (Coles 2018; Brown et al. 2023),
  calcification in the dark as a share of light (`calc_dark` 0.2, Jokiel 2014, *M. capitata*),
  the purple form's chromoprotein Rtms5 (Pettikiriarachchi et al. 2012). Assumptions, marked in
  the file: the body numbers taken over from Pocillopora (no Montipora value was read), the
  feeding (`catch_copepods` 5e-5), the orange and green forms' pigments, and the plate numbers
  `level_deg` 8, `plate_rise_deg` 15, `fork_every_cells` 20, chosen by drawing the plate.
- **`CoralRule::Montipora`**: no attack, no brooding; stressed (stress ≥ 0.5) it stays out and
  feeds at full gain, after *M. capitata* raising its feeding when bleached (Grottoli et al. 2006,
  as cited by Levas et al. 2013).

## 2026-12-13: the tank's picture against photographs; coral colours

Written before the change. The owner compared the live tank at noon with photographs of reef
tanks: the picture looked like night, and most coral forms did not look like their real colour.
A copy of the live tank was measured colony by colony; no hatch is redone (the stocks keep their
networks; only species values below change).

Simulation values:

- **Pink Pocillopora's pocilloporin `peak_m2_per_mol_c` 0.2 -> 0.23**, now derived: its measured
  molar extinction at 560 nm (34,059 per M per cm, Dove, Takabayashi and Hoegh-Guldberg 1995,
  read), up to 14% of the soluble protein (Leutenegger et al. 2007, from a summary), protein
  half the host's carbon (assumption). The old guess lay inside the derived range (0.12 at 7%,
  0.23 at 14%); the pink morph is the strongly pigmented one, so the upper end.
- **Orange Montipora's meffRFP** from Alieva et al. 2008 (PMC2481297; FPbase): `emit_nm` 590 ->
  576, `quantum_yield` 0.3 -> 0.56, `peak_m2_per_mol_c` 0.8 -> 1.37 (extinction 99,600 per M per
  cm, 26.5 kDa, at 14% of the soluble protein as pocilloporin).
- **Purple Montipora's Rtms5 `peak_m2_per_mol_c` 0.6 -> 1.1** (extinction 80,000 per M per cm,
  Pettikiriarachchi et al. 2012, at 14% of the soluble protein, 26.5 kDa assumed).

Display (picture only, `palette.js`, `colour.js`, `scene.js`, `coralscene.js`):

- Highlight shoulder in place of dividing by the largest channel (`HIGHLIGHT_KNEE` 0.6);
  `EXPOSURE` 8 -> 12.
- The water's own light (`WATER_VEIL` 0.04, coloured by `light.water_abs`); the haze mixes it in.
- The sand at the front glass lit by `CUT_SHOWS` 0.7 of its row (was the scatter share 0.3).
- Corals: the host's pigments are seen over `HOST_PASSES` 2 passes (in and out of the tissue;
  the simulation counts one, the light reaching the symbionts), and the symbiont swatch's
  optical depth stops at `SYMBIONT_DEPTH_MAX` 1 (the brown portrait), so shaded colonies full of
  chlorophyll are no longer drawn near black. `SYMBIONT_OPTICAL_DEPTH` 2.0 and the owner's
  ruling that the pink form stays violet under the reef lamp are kept.

## 2026-12-13: a new tank's animals come on top of the rock's dead material

Rule change, no value changed. Until now a new tank's swarm animals (Tisbe, the worms, the
amphipods) were paid from `live_rock.dead_c`, cut together when they asked more than half of
it: in the default tank they took 0.14 of its 0.43 mol C, leaving 0.29. The cause search of
patch 3's findings (`docs/gates-stage3.md`, "Patch 3: cause search") shows the smaller store as
the main cause of the lost Tisbe boom (peak 85 k with the full store, 19 k with the reduced one,
no worms or amphipods; 55 k against 25 k with them).

Owner, 2026-12-13: take the approach that best reflects reality. `live_rock.dead_c` stands for
the die-off of shipping that feeds the nitrifiers; the few animals that survive (seeded at the
low end, about 1 to 5 % of field counts) are not part of it, so paying a third of the die-off for
them understated it. A new tank now gets its animals in full on top of the dead material, as the
`eat-full` tank of the cause search had them (rock POM 0.435 mol C at day 0). A migrated tank
still pays from its pores, its books running. The units of `animal.copepods_per_l_rock`,
`worms_per_l_rock` and `amphipods_per_l_rock` say so. Existing tanks do not change.

## 2026-12-13: Tisbe's 1 % by day target dropped

No value changed. The cause search showed Tisbe 17 to 20 % outside at noon and midnight alike,
most of them on the side panes, which have no pool to hide in (`docs/gates-stage3.md`, "Patch 3:
cause search", follow-up). Owner, 2026-12-13: panes are real; copepods on aquarium glass are a
common sight. The target of about 1 % out at noon and 5 % at midnight (2026-12-11) now holds for
the amphipods only. Tisbe's `pool.emerge_per_day`, `hide_per_day` and `night_emerge` stay as
solved.

## 2026-12-18: Aiptasia's numbers (stage 3, patch 4)

Written and frozen before any simulation with Aiptasia was run and before any outcome was seen.
Design: `docs/superpowers/specs/2026-12-13-stage3-patch4-aiptasia-design.md`; sources, how each
was read, and the derivations: `docs/tasks/2026-12-13-aiptasia-sources.md`. No value in an
existing species file or in the default parameters changes. Tasks 2 to 5 copy these values into
`species/exaiptasia_diaphana/species.toml` and `animals/aiptasia/species.toml` unchanged.

- **Read in full** (2026-12-18): Bedgood et al. 2020 (Mar. Biol. 167; until now a snippet),
  Clayton 1985 (Mar. Ecol. Prog. Ser. 21:75), Strumpen et al. 2022 (Symbiosis 86:293; until now
  a snippet); through WebFetch: Presnell et al. 2022 (PeerJ 10:e12770), Kishimoto et al. 2023
  (Sci. Rep. 13:17857), Lam et al. 2017 (PeerJ 5:e2996), Xiang et al. 2020 (Nat. Commun.
  11:108), Bolzan and Roark 2023, Allen-Waller et al. 2024. Keepers' pages: TFH Magazine
  (Fatherree), reefbuilders.com (Ehlers 2016).
- **`[body]`, sourced or derived:** `retract_s` 3 s (closes to a ball within 2 to 3 s of
  touch, Lam et al. 2017); `sym_c_m2` 0.085 mol C per m² (about 3000 symbionts per µg host
  protein, Xiang et al. 2020, with 100 pg C a cell and protein half the host's carbon assumed);
  `host_c_m2` 0.3 mol C per m² (an assumed 100 µm of thin tissue, checked against Clayton's
  lacerate mass); `temp_max` 32 °C (between a photosynthesis optimum of 26.4 °C and 34 °C used
  to strip the symbionts). Author's calls: `extend_s` 1800 s (reopens over tens of minutes, no
  time read), `area_factor` 1.0, `depth_min_m` 0.003, `reach_cells` 1 (no sweepers; the crown
  cells are the tentacles), `attack_rate` 0.1 per day (half of Pocillopora's). `sym_c_m2_max`
  0.21 keeps Pocillopora's ratio. Every other `[body]` value is Pocillopora's, marked as an
  assumption, `catch_copepods` 1e-4 among them (no measurement of its prey capture opened).
  One colour form, "brown", without host pigment.
- **`[anemone]`:** `foot_cells` 1 (pedal disc 3 to 5 mm, Strumpen et al. 2022),
  `column_cells` 6 and `crown_cells` 5 (8 rows, 24 mm tall, crown 15 mm; author's call on the
  shape), `crown_m2_per_cell` 2.2e-4 m² (about 50 tentacles of 10 × 0.7 mm, assumed),
  `adult_at_c` 6.3e-4 mol C (the full shape's tissue), `piece_share` 0.0056 (a lacerate
  0.106 mg dry, Clayton 1985), `young_at_c` 4.2e-6 mol C (1.2 lacerates; author's call),
  `move_cells_fed` 5.25 and `move_cells_starved` 13.15 (15.75 and 39.46 mm a move, Bedgood et
  al. 2020), `creep_cells_per_h` 2 (6 mm an hour, between 2 and 17 mm an hour read; author's
  call), `blue_move_gain` 1.0 and `light_move_cut` 1.0 (author's calls between Kishimoto et al.
  2023, Strumpen et al. 2022 and Bedgood et al. 2020), `tear_most` 0.78 (1.63 lacerates a week
  over 4.88 moves, Bedgood et al. 2020, at an assumed fed reserve share of 0.6),
  `let_go_per_day` 0.0015 (fed 1.04 % a week, Bedgood et al. 2020), `regrow_chance` 0.3 and
  `rock_brings` 3 (author's calls). If anemone pieces adrift need them: `attach_per_hour` 0.7
  (reattached after minutes to hours, Bedgood et al. 2020) and `adrift_max_days` 2 (as xenia's).
- **The polyp's dials** (start, min, max): `ext_lit` 0.95 (0.05, 1.0), `ext_dark` 0.5 (0.05,
  1.0), `touch_ext` 0.05 (0.001, 0.5), `move_per_h` 0.029 per h (0.0029, 0.29; 4.88 moves a
  week fed, Bedgood et al. 2020, as fast in the dark as under their lamp), `hunger_move` 2.33
  (0, 10; 16.25 starved against 4.88 fed), `tear_reserve` 0.3 (0.05, 0.95; author's call:
  reserve_keep over reserve_max). `represents` 1; `scent` [0.2, -0.4, 0.5, 0.3] (author's call).
- **Open for the owner** (sources file, "For the owner"): whether Bedgood's move counts are per
  anemone or per aquarium of eight (the per-aquarium reading fits the paper's own distance per
  anemone better and would make `move_per_h` 0.0036); Strumpen's strong suppression of moving
  by light against Bedgood's none; both full texts find more laceration when starved, against
  the design's rule that only a well-fed polyp tears; tentacles come in about 7 days without
  growth, while the plan sets the stage by tissue carbon; letting go 20 times more often when
  starved, while the field has one value; the thin tissue (`host_c_m2` a fifth of the corals').

## 2026-12-18: Aiptasia's numbers revised by the owner's answers (stage 3, patch 4)

Written before any simulation with Aiptasia was run and before any outcome was seen. The owner
answered four of the questions in `docs/tasks/2026-12-13-aiptasia-sources.md` ("For the owner")
on 2026-12-18. The entry above stays as first frozen; these values replace it where named.

- **Moves are counted per aquarium of eight** (owner). Bedgood et al. 2020 counted movements
  "within a replicate (aquarium)"; per anemone they would give 25 times the paper's own distance
  per anemone. Dial `move_per_h` **0.029 → 0.00363** per h (4.88 / 8 / 168), range
  **0.0029–0.29 → 0.000363–0.0363**. `hunger_move` 2.33 unchanged (16.25 / 4.88 − 1 either way).
- **Starved polyps tear more** (owner; Clayton 1985, "Pedal laceration was inversely related to
  feeding frequency"; Bedgood et al. 2020). This reverses the design's "well fed tears more".
  The rule is now per hour, independent of moves: chance `tear_per_h × (1 + tear_hunger ×
  hunger)` once an hour, the piece set beside the foot (the cell the foot left while creeping);
  nothing is torn where no cell can hold it. Dial `tear_reserve` 0.3 (0.05–0.95) **removed**,
  replaced by dial **`tear_per_h` 0.0097** per h (0.00097–0.097; 1.63 lacerates per anemone per
  week, Bedgood et al. 2020, / 168). `[anemone].tear_most` 0.78 **removed**, replaced by
  **`tear_hunger` 0.55** (2.53 / 1.63 − 1, starved with low symbionts against the rest, per
  anemone). Per move was rejected: under the per-aquarium count a fed anemone lacerates 2.7
  times per move, and starved anemones with full symbionts moved three times as often as fed
  ones but lacerated no more. A per-move option is kept for the owner in the sources file.
- **A piece gets its tentacles by age** (owner). `[anemone].young_at_c` 4.2e-6 mol C
  **removed**, replaced by **`young_at_days` 7.0** (Clayton 1985: 7.07 ± 0.40 d to a juvenile,
  no weight gained; Presnell et al. 2022: 5 to 6 d). The adult stage stays by tissue carbon
  (`adult_at_c` 6.3e-4 mol C).
- **The derived thin tissue is kept** (owner): `host_c_m2` 0.3 and `sym_c_m2` 0.085 unchanged,
  their sources now say "owner's decision 2026-12-18".
- Wording only: `attach_per_hour` 0.7 gives a mean of 0.83 h adrift, since `coral/drift.rs`
  spreads it over an hour's steps (1.4 h if drawn once an hour). The adult's 12 body cells
  include the 5 crown cells.

Still open for the owner: how light changes creeping, and letting go when starved.

## 2026-12-19: the anemone's depth described as the code has it (stage 3, patch 4)

Wording only, no value changes: the source of `[body].depth_min_m` (0.003 m) of
`exaiptasia_diaphana` and section 3 of `docs/tasks/2026-12-13-aiptasia-sources.md` now say that
the anemone's colony is as deep as its adult crown is wide, 15 mm at every stage and
orientation (`anemone::depth_m`), so `depth_min_m` is a lower bound that does not bind;
`adult_at_c` is unchanged.

## 2026-12-19: a touch ends at a threshold (stage 3, patch 4)

- **New `coral.touch_close_at` 0.05** (touch, 0 to 1; a fresh touch is 1). Source: author's
  call, chosen with the owner 2026-12-19: one touch closed a polyp or coral for 8-9 h because
  the exponential fade (`touch_fade_s` 300 s) only reaches 0 after that long; 0.05 ends it after
  about 15 min (ln(20) × 300 s ≈ 900 s), after which the cells reopen at `extend_s`.
- A coral's rule (`CoralRule::decide`) and an anemone's polyp's rule (`animal::polyp::decide`)
  now stay drawn in while the touch is **above** this threshold (one helper,
  `coral::rule::touched`), no longer while it is above 0. This changes the corals' behaviour as
  well as Aiptasia's: a touched Pocillopora, xenia or Montipora run by its rule reopens after
  about 15 min instead of 8-9 h. Corals run by a network read the touch as before.

## 2026-12-19: only adult Aiptasia tear (stage 3, patch 4)

- The owner decided that only adult polyps tear pieces off their foot; pieces and young polyps never tear, because Bedgood et al. 2020's 1.63 lacerates a week were measured on adults, and so that pieces do not split into ever smaller pieces. No number changes.

## 2026-12-24: the crab (stage 3, patch 5a)

New species file `crates/reef-core/animals/crab/species.toml` (*Chlorodiella nigra*, design
`2026-12-19-stage3-patch5-crab-design.md`, sources `docs/tasks/2026-12-19-crab-sources.md`),
frozen before any simulation with a crab was run.

- **From sources (some only an abstract or a search snippet; the note says which):** `resp_25`
  and `q10` (*Pachygrapsus*), `o2_min`, `tan_tol`, `no2_tol`, `temp_max`, `lifespan_days`, both
  stages, `brood_size`, `brood_days`, the wet, dry and ash shares behind `c_adult`.
- **Assumptions:** the 45 % carbon of organic matter, `reserve_max`, `assim`, `clearance`,
  `graze_rate`, `speed_crawl`, `stress_floor`, `temp_min`, `starve_days`, `anoxia_hours`,
  `harm_per_day`, `heal_per_day`, `shell_mol_per_c`, `female_share`, `stocking_l_per_head`,
  `active_resp_mult`.
- **Author's calls:** the 12 mm width, the four prey species (trochus only while young), the food
  weights, `feed_share`, `brood_reserve`, `option_max_s` 600 s, `strike_reach_fine` 4,
  `strike_per_s` 0.05, `pool_take_per_day` 2, `crack_per_s` 0.005, `nip_c` 3.4e-6 mol C,
  `bite_delay_s` 10 to 30 s (span of the framework design), and the learning numbers of
  `[crab.seed]`: `lr_policy` 0.01, `lr_value` 0.05, `discount_per_day` 0.37, `trace_decay` 0.9,
  `temperature` 1, `w_harm` 5, `w_stress` 1, `w_mate` 2.
- **New `scent`** (three numbers) in each coral species' file, author's calls: only the crab
  reads it, to tell corals apart. No coral's behaviour changes.
- **The written behaviour the first network is fitted to** (`crab::seed_rule`), author's calls:
  day above 0.05 of the light sense (about 5 µmol photons per m² per s), starving at a fifth of the reserve, home in
  the hour before the lamp (8 h), hunting above 0.3 of the prey sense, nipping only after half a
  day without a meal and below 0.4 of the reserve, food worth grazing above 0.2. The fit leaves
  5 % of the chances to the other choices, so that a crab can find out what pays.
- **The crab's hunger clock** (`crab::unfed_s`): the time since its last meal runs up to a day and
  runs back by as long as its body lives on what it took in. Before, any nibble set it to zero.
  Changed before any run that judges the crab; other animals keep theirs.

## 2026-12-24: the crab's life cycle (stage 3, patch 5b)

Entered before any simulation that uses it. In `animals/crab/species.toml`:

- **Moults** (`[crab]`): `moult_days_adult` 60 days at 12 mm, in proportion to the width
  (assumption); `moult_growth` 1.64 times the carbon a moult (*Menippe* juveniles, 18 % in width,
  a snippet, cubed); `soft_days` 1.5, `moult_organic` 0.05, `moult_reclaim` 0.5 (assumptions).
- **Mating**: `mate_scent_fine` 100 fine cells, 30 cm (author's call: the usual scent reach of
  12 mm would let a tank's one pair almost never meet); `broods_per_mating` 2 in `[body]`
  (assumption: one carried, one stored).
- **Larvae** (new `[larva]`): able to settle after 15 days (*Xantho poressa*), dead after 30
  (assumption), settling 0.5 a day (author's call), deaths 0.1 a day (assumption), breathing 11
  times an adult's per carbon (derived from the exponent 0.754 of the breathing model already in
  the file); they feed: clearance 2.3e-10 m³ per s, at most 1.0 of their carbon a day, able to
  settle from 1.2e-6 mol C (assumptions). The trochus's larvae keep their numbers.
- **Sexes**: `female_share` 0.5 is now read; until now every crab was female.
- **Tastes**: the weights of `[[food]]` are now each crab's own, inherited with mutation as its
  learning numbers are; the first crabs have the file's.
- **Crabs among crabs**: young crabs are prey of grown ones (`[[prey]]`, caught at `crack_per_s`);
  the crab with more structural carbon wins a shelter, its holder at a tie (design, section 5).
- **A small crab does small things** (author's call, no new number): `strike_reach_fine` is a
  12 mm crab's own width and shrinks with the width, `nip_c` with the claw's area, the take from
  the pools with the body as any animal's intake; no crab takes an animal heavier than itself.
  Grown crabs are as before.

## 2026-12-24: the crab arrives (stage 3, patch 5c)

- **Live rock always brings one female and one male crab** (owner, 2026-12-20): adults at
  `c_adult`, half the greatest reserve, start of the adult stage, a drawn time of the moult cycle
  (author's calls). Their bodies are paid from the pores' dead material, at most half of it; the
  rest, and the shells, are booked as imported.
- **Young crabs hide more** (author's call, frozen with plan 5c): in the written behaviour a crab that
  is not grown and has more than `SEED_YOUNG_FED` = 0.4 of its fullest reserve stays in its shelter by
  night too. The first network (`stock.bin`, `samples.bin`) is fitted again with every fourth crab
  watched young; a young crab's night counts as a hard case. The gate stays at 90 and 80 %.
- **Larvae clear more water as they grow** (author's call, frozen with plan 5c before the food was
  known): a zoea clears `clearance_m3_s × c_each / c_egg`, the old value at an egg's carbon. The rule
  was to change it if the mean food F of days 11 to 20 of a tank kept as in patch 4's check was below
  2.75e-2 mol C per m³; F was 1.83e-2 (`docs/gates-stage3.md`). F is above the 6.7e-3 at which larvae
  are expected to settle within 30 days with the change. Nothing else is tuned.
- **The crab in the corals' hatchery** (author's call): one grown male in the shelter nearest the frag,
  put back before every step to half its fullest reserve and to no harm.
- **`APPETITE_FROM` 0.8 of the fullest reserve** (author's call, plan 5d, 2026-12-24): above it all
  a crab eats (strikes, pools at its shelter, bites, grazing) falls evenly, to nothing when full.
  Before, a full crab went on catching and gave off what it could not hold (`docs/gates-stage3.md`).
  No satiation curve of a xanthid was looked for.
- **A crab above `APPETITE_FROM` strikes only at prey it has room for** (author's call, plan 5d, 2026-12-24,
  before any run of tank days): `assim` × the prey's carbon must fit into what its reserve lacks. The
  falling appetite alone did not do: a hunt goes on for up to ten minutes, so a nearly full crab
  still caught, and gave off half of it (`docs/gates-stage3.md`). No new number.

## 2026-12-27: crabs find their way (stage 3, patch 5)

Entered before the third 30-day check. A fault put right, no number of the species changed.

- **A crab goes to its shelter, and a male to a female, over the surfaces** (`animal/route.rs`),
  not in a straight line. A crawler that heads straight cannot turn round the edge of a step of one
  cell in sand or rock, so it stayed before it.
- `SHELTER_WITHIN` (12 cm) and `HOME_FAR` (30 cm) keep their values. `HOME_FAR` is now the length of
  the way, also to a new shelter; a shelter no way leads to is not chosen.
- **`MATE_WAY` 200 fine cells** (author's call): the longest way a male goes to a female, twice as far
  as he smells her.
- A crab that has nothing to hold on to takes hold of the rock behind it, or sinks.

## 2026-12-28: food falls at a place (stage 4, part 1)

Entered before any tank ran with it. No parameter of the file changed; these are constants of `food.rs`.

- **A meal floats in a feeding ring, sinks and crumbles**: one morsel a milligram of dry food, 1 to 200
  (design); afloat for an exponential time of mean 120 s, at most 600 s (assumption: food soaks first);
  sinking at 1 cm/s (assumption, small soaked pellets); half crumbled in 600 s (design). One fifth of a meal
  still dissolves at once.
- **The ring** (author's call): 6 cm wide, over the calmest front surface water, 10 cm from both walls and a
  fifth of the tank's length from the overflow. Without it the current carries loose food round a half
  tank in about 20 s, and no place would be a feeding place.

## 2026-12-28: a simple royal gramma (stage 4, part 2)

Entered before any tank ran with it. The body's numbers and their sources are in
`animals/gramma/species.toml`; hardly anything was measured on this species. Constants of the code:

- **Memory** (`animal/food_memory.rs`): places about 10 cm long and three heights, 24 hours that overlap by
  a spread of 0.6 h, a rate of 0.2 per ten minutes of looking (all from the toy test); food seen counts as
  1 - exp(-c / 2.5e-4 mol C), half a day's need of a 5 cm fish (author's call).
- **Reading the memory**: an expectation `v` is read as v / (v + 0.05), because a meal is in sight for some minutes
  of an hour only (author's call). The written behaviour waits from 0.3 on, with a gut at most 0.6 full.
- **Written behaviour** (author's calls): food in sight with a gut at most 0.9 full: forage; after a quarter of
  a day unfed, every second choice is to explore; else hover.
- **It grows only from more than half of its fullest reserve** (author's call), so that growing does not starve it.
- **Dark** is the crab's `SEED_DAY_LIGHT`, read in the front layer before its place, not in its hole.
- It holds its place against the current, and swims the shortest open way (author's calls).

## 2026-12-28: the gramma remembers where food came from (stage 4, part 2)

Entered after the first learning test passed with a weak sense of place, and before any run with the change (owner:
"Sharpen its sense of place first").

- **Cause, measured** on five half tanks: a meal lies at the ring for about two minutes, then drifts for more
  than half an hour. Averaged over all that time the ring's place held 12 to 23 % of the food in sight, three or four
  other places at the surface as much.
- **Only new food is remembered** (author's calls): food is new after ten minutes without any in sight; its
  first 30 s count as ten minutes of looking; then the memory rests until there has been none for ten minutes. No other
  number is changed, and the first network is the same.

## 2026-12-28: the gramma hunts and startles (stage 4, part 3)

Entered before any simulation with them; the numbers and their sources stand in `animals/gramma/species.toml` and
in the plan `superpowers/plans/2026-12-28-stage4-part3-whole-fish.md`.

- **Prey**: copepods, amphipods and worms outside the rock, seen from 20 cm, struck at from 6 cm, one strike in five
  seconds; chances 0.5, 0.5 and 0.9 (assumptions). One copepod in sight is worth going for, five count as much (author's calls).
- **Startling**: by a change of the lamp's light by a fifth of its scale in a step, sharp new harm, or the keeper's hand
  within its sight; it darts at five times its cruising speed and hides for 180 s (assumptions).
- **A better hole**: one that has only a place on the rock's face takes a free crevice after exploring (author's call).
- **Its first network is fitted again**, to the written behaviour with prey in it, under the same gate: it agrees in
  97.6 % of 3,988 samples of another tank and in 97.6 % of the 3,160 hard ones (90 and 80 % needed).

## 2026-12-29: how readily copepods and amphipods hide is inherited (stage 4, part 4)

Written before any run that uses it.

- `[pool] evolves = true` for `tisbe` and `elasmopus`: each line carries two multiples, of `emerge_per_day` and of
  `hide_per_day`. Both start at 1, so the rates stay as they were. The bristle worm's stay fixed.
- They mutate at each brood and at each coming out like the other dials, with `animal.mutation_sigma` = 0.05, and stay within 0.1 to
  10 (author's call: a tenth to ten times the start). A hiding place holds the mean of its animals, by carbon.
- Same day, after the small run (`docs/gates-stage4.md`): a hiding place holds the mean and the variance of its animals' logarithms. They
  mutate at birth only, inside and outside; one that comes out is drawn from the place's animals. New tanks started without differences until the evening of that day (below).

## 2026-12-29: copepods and amphipods outside feed as real ones do (two faults, one new number)

Written before any multi-day run with it. The owner's rule, 2026-12-29: choose what follows the species' real behaviour most accurately.
In the three grown-in tanks of the crab's third check 98 % of the copepods outside stood on the bare side panes, where nothing grows, and lost
half their carbon a day while the hidden ones gained; under moonlight they never left. Most amphipods outside were stuck beside one coral.

- An animal on a bare side pane goes on down it to the sand or rock at its foot (`senses::sense_rule`).
- An escape jump is made at once, not against ten seconds of current (`motion::move_animal`).
- `rule::TISBE_P_TURN` = 1/60 a minute: a copepod swims at night in bouts of about an hour and grazes between them, instead of drifting all
  night. Copepods leaving a seagrass bed at night, *Tisbe furcata* among them, mostly stay in the water for less than two hours (Walters & Bell, full text
  read 2026-12-29); the hour is the author's call.
- Not changed: hidden animals still eat as well as those outside. Real amphipods eat clearly less in shelter near a fish (Beermann et al. 2018, Oecologia,
  *Echinogammarus marinus*, read 2026-12-29), but the text gives no number, and nothing was found for *Tisbe*.
- `[pool] first_spread` = 0.3 for `tisbe` and `elasmopus`, in place of `evolves`: the first animals of a new tank, those added later from outside, and
  those of a tank carried over from format 28 differ by it (author's call: a guess, see the species files). The dials are now saved (format 29).
- Correction, 2026-12-30, no number changed: animals that come out of a hiding place now take their part of the differences with them; before, coming out and going in
  made the differences in `first_spread` grow without limit within about 50 days.

## 2026-12-29: measured values for the corals' pigments

Not set against the gates. The owner asked for real values in place of the assumed ones. Sources are
in the two `species.toml` files.

| Form | Value | Was | Is |
|---|---|---|---|
| Pocillopora green | absorbs at / sigma, nm | 490 / 25 | 486 / 15 |
| | gives back at / sigma, nm | 515 / 20 | 516 / 15 |
| | quantum yield | 0.5 | 0.58 |
| | peak, m2 per mol host C | 1.5 | 1.29 |
| Montipora green | absorbs at / sigma, nm | 490 / 25 | 492 / 15 |
| | gives back at / sigma, nm | 515 / 20 | 506 / 15 |
| | quantum yield | 0.5 | 0.58 |
| | peak | 1.5 | 1.29 |
| Montipora purple | sigma, nm | 30 | 23 |
| | peak | 1.1 | 1.17 |
| Pocillopora pink | sigma, nm | 30 | 34 |
| | red fluorescent protein | yes | none |

- The peak of the greens was calibrated by eye. It is now derived from the measured extinction of
  meffGFP, as the purple's and the pink's already were. The share of the protein that is pigment (14 %,
  the upper end for a strongly coloured coral) stays an assumption for all of them.
- The pink form's red protein is dropped: no source has one in this species.
- Still assumed: the widths of Montipora's orange protein. Pulsing xenia has no pigment, for want of a
  source.
- **More light reaches the algae of the green forms.** Under the default lamp at full power, with full
  tissue and full pigment, the pigment lets through 76 % (Pocillopora) and 82 % (Montipora) of the
  photons, where it was 58 % for both. Pink goes from 95 to 96 %, purple from 90 to 92 %. The green
  forms may grow faster for it; that was not simulated.
- The stocks' networks were not made anew. A tank takes the new values at `reef migrate`.

## 2026-12-30: the nudibranch Berghia, parts 1 and 2

Written before any run that uses it. Design: `docs/superpowers/specs/2026-12-30-berghia-design.md`. Not in any release.

- The numbers of `animals/berghia/species.toml`, each with its source; most are assumptions.
- The sting memory (`animal::sting_memory`), author's calls: small anemones hold under 1e-4 mol C of tissue, large ones 4e-4 or more; harm and carbon
  remembered halve in 3 days (after *Pleurobranchaea*, which still knew after one to three days); what it expects is `r / (r + 0.003)`, `r` the harm per
  day's upkeep eaten, with one day's upkeep added to the meal. (First 0.2 days; changed the same day, before any tank run: in a unit test one sting at the first bites of a
  middle anemone was enough to leave it, while *Pleurobranchaea* took about five tries.)
- It leaves an anemone when that is above 0.3 + 0.7 x hunger, hunger being the empty share of its reserve: a starved slug attacks any.
- An anemone at or below a torn piece's size (3.5e-6 mol C) is too small to be found. One eaten down to that size stays with the chance `regrow_chance` of its species (0.3), else it is eaten up.

## 2027-01-01: Berghia, part 3: eggs, larvae, young, enemies

Written before any run that uses it. Not in any release.

- `animals/berghia/species.toml`: the egg's carbon (1.0e-9 before, a placeholder; now 2.7e-8), spirals, mating, larvae and young, each with its source.
- The young until 3 mm are groups. They eat as much of their body a day as a grown slug can (`gut_share` and `gut_hours`, 0.6), only anemones under 1e-4 mol C
  within 3 cm, the smallest first, torn pieces too, and are stung by the grown slug's rule, an anemone counting for at most 13 times their own weight. (Without that bound a sum gives under one in
  10,000 alive at 3 mm on a small anemone, yet they are raised on those in numbers; with it about a third of the well fed. So their losses to stings are in effect set,
  from no measured rate. Those to hunger, drift and enemies follow from the tank.) Changed the same day, before any run.
- A slug finds anemones heavier than a torn piece or than a tenth of itself, whichever is less (before: than a piece). Slugs above 8 mm see no difference.
- The crab has slugs as prey, and eats spirals and groups its claws reach. A slug that ate within three days drives it off four times in five.
- The gramma takes the slug's larvae. Those of the snail and the crab it still does not, though it might: tanks with them were checked without.
- Author's call: eggs in a spiral do not breathe (as the crab's under their mother).

## 2027-01-01: Berghia: a stung crab stays away

- New: `wary_h` 12. A crab that a slug has stung leaves slugs alone for 12 hours, the rest of the night. An assumption: no duration was found. Before, it let go but
  struck again within seconds, up to ten times in five minutes, until the slug was eaten, so the four times in five counted for nothing. **Changed after an outcome was seen:** in the
  first run of the 30-day check crabs ate four of five slugs on day 1 in the tank of seed 12 (`docs/gates-berghia.md`).

## 2027-01-01: Berghia: nothing of its behaviour or the crab's is forced

Written before any run that uses it. It replaces the section above: the owner wants no hard coded behaviour of animals. `wary_h`, `drives_off`, `armed_days`, `retreat_s`,
`bold_after_days` and the hunger term of `retreat_harm` are gone.

- **Stinging cells are a store.** What a slug eats of anemones fills it (`store_c` 0.3 of its carbon), they wear out by half in `store_days` 3, and when an animal seizes it a quarter
  (`discharge`) goes off. It hurts by `crab_harm` 1.0 x store x (slug's / crab's carbon)^(2/3). All assumptions.
- **The crab lets go by the reflex it has for any harm** (above 0.05 at once); less harm and it eats the slug. So a slug of 12 mm with a full store holds a grown crab off about three times in a row,
  a small or starved one not at all.
- **The crab learns of each kind of prey** (`animal::prey_memory`): half of the surprise between the meal it saw and what came of it, forgotten by half in 3 days (assumptions). It goes for
  what it expects something good of. Harm counts by its own inherited `w_harm`. It holds for all its prey; only slugs hurt so far, so tanks without slugs are unchanged.
- **The slug's network decides in light and when stung.** Before, it was made to rest in light unless starved for two days and to leave all anemones for ten minutes after a hard sting. Now
  light outside its shelter is unpleasant (`light_dislike` 30 days of upkeep a day in full light, author's call: about what eating brings), and it reads how much a sting still hurts
  (`pain_s` 600). A sting above `flinch_harm` 0.005 makes it turn and choose anew, the same for all.
- **Which anemone:** before, it was blind to those its memory called not worth it. Now it smells all and reads what it remembers of the one that draws it most (nearness x (1 - hurt)).
- The old rules stay in `seed_rule` only, to which its first network is fitted: what it is born with, which it may leave and unlearn. That network is fitted anew.
- **Changed the same day after an outcome was seen:** the discharge counted as harm to the crab's body, and harm is also its chance to die (`animal::body`), so one sting of 0.1 killed
  a crab one time in five. In the first three to four days of the third run a crab died in two of three tanks, none without slugs. No source says such slugs kill crabs. Now a sting
  hurts (the crab lets go and learns as before) but does no lasting harm: `crab_pain` in place of `crab_harm`, the same number.

## 2027-01-01: the keeper can always overstock

No value changed. `animal.max_foragers` (200) no longer stops the keeper from buying; it still stops
young from settling and live rock from bringing crabs. A second gramma, and a gramma in water with
ammonia or nitrite, are sold too. The stocking numbers of the species files are advice only.

## 2027-01-01: Berghia in the rock's holes

Written before any run that uses it. The slug rests and lays only in the rock's holes (`rock_holes`), as the crab: in one it fits into, as wide and high as 0.3 of its length (author's call, by the
drawn body). It is nearly blind and feels a hole from 2 cm (author's call; before, it knew every crevice within 12 cm), remembers the one it used, and crawls about while it has none. Its larvae
still settle in any crevice. As for the other animals, foul water no longer stops the keeper from buying one.

## 2027-01-01: Berghia: what a sting hurts and what it harms

**Changed after an outcome was seen:** the first whole 30-day check missed "three of five alive" in one of three tanks (`docs/gates-berghia.md`). Four of fifteen slugs died by chance of the harm
of stings, as the sum of their harm predicts (3.7). At that rate hardly any would live the 6 to 18 months they do in culture on anemones. The size below comes from that lifespan, not from the check.

- `sting_harm` is now `sting_pain` (0.002, unchanged): what it feels, flinches at, remembers and learns from.
- New: `sting_injury` 0.02, the share of it that harms the body; the rest is kept out by slime and the hard bodies in its skin. The harm heals as before and can still kill. With the pain of the first
  check it takes about one grown slug in ten in a year. That one in ten is an assumption; no measured death rate by stings was found.
- `young_sting_most` (13) is gone. It was a bound set so that a third of the well fed young grow up. The young now have the same protection and no bound; an anemone is as much heavier than they are as it is.
  More of the well fed will grow up than a third. How many do in reality was not found.

## 2027-01-01: Berghia: some hatch as crawling young

**Changed after an outcome was seen:** by day 36 no young slug had settled in any tank. Of 1,900 larvae put in by hand 1 % were adrift after a day without the gramma (corals and anemones catch them) and, with it,
fewer than one; they can settle only after a day. Keepers find young slugs in tanks with corals and say that the offspring clear the tank.

Source 8 of the design (Carroll and Kempf 1990), read again, says what was left out: from a spiral left undisturbed some hatch as larvae and others change inside the egg and hatch as crawling young. Only from
spirals shaken by air did all hatch as larvae. Here the spirals lie in the rock's holes, so they count as undisturbed.

- New: `hatch_crawling` 0.5, the mean share that hatches crawling. Each spiral draws its own, from none to all, since the source says the share differs considerably and gives no number. The half is an assumption.
- New: `young_crawl_fine` 100 (30 cm), how far they spread over the crevices before their first meal (assumption).
- Nothing else is changed: they eat, starve, are stung and are caught by crabs as the settled larvae are. How fast corals and the gramma take larvae stays as it was; both are assumptions too.

## 2027-01-01: Berghia: the young search for food

**Changed after an outcome was seen:** in the 90-day run none of 23,000 young grew up (`docs/gates-berghia.md`); they starved where they first came to rest. Real ones do not stay: within a day of changing they gather at the
feet of anemones, crawl about at random, and come back to eat at 3 to 4 days (8).

- The young crawl from crevice to crevice until they smell, within 3 cm as before (`settle_near_fine`), an anemone small enough to eat, and stay there. When it is eaten they crawl on.
- New: `young_speed` 0.2 mm/s and `young_turn_m` 1 cm, both assumptions. They replace `young_crawl_fine`: crawling young start at their spiral instead of being spread over 30 cm.
- Unchanged: they eat only small anemones. Keepers say the same: the young draw back from large ones (wetwebmedia.com/aiptasiaantoine.htm).
- **Stays a fixed rule:** random crawling, and stopping at the smell of food. Until 3 mm the young are counted in groups and have no network of their own, since a spiral gives up to 2,000; each gets its own, a mix of its parents',
  at 3 mm. A group moves as one, so it finds food or starves as one. Light and stings do not turn them away.

## 2026-12-30: the gramma and the person at the glass

Written before any multi-day run; none was made. The numbers stand in `animal/keeper.rs`. Read 2026-12-30.

- `LEARN` = 0.06 of the way to certainty per visit with food, so six visits make a hungry fish wait before the person. Cod needed five to eight pairings of a light
  with food (Nilsson et al. 2008, Animal Cognition).
- `TRACE_S` = 60 s: food counts for a visit up to a minute after the sight. The same cod learned it over 60 s; over 120 s one of two groups did.
- `UNLEARN` = 0.02 per visit without food (author's call: slower than learning). Without visits nothing is forgotten: the cod still knew after 70 to 88 days.
- `CALMS` = 0.9: what is left of its shyness after each visit it sees, and again after one with food (author's call). Owners report a
  new gramma hiding from who walks by for some days to three weeks, and not from who feeds it later (forum reports, no measurement was found).
- `HAND` = 0.5: how shy a hand in the water leaves it at least. `STAYS_STEPS` = 6: a person counts as there for a minute after the last word of them (author's calls).
- The fish goes to the person, not to the feeding ring: cod swam to the light first, too (Nilsson et al. 2008, second paper, as cited by the study on halibut in Behav. Processes 83:257).
- The person is one more place where food is expected, and the stronger of the two expectations is read.

### 2027-01-02: whether it hides from them is its network's choice

The owner wants no hard coded behaviour. Before, the sight sent it to its hole with a chance equal to its shyness. Now the network reads the shyness while
somebody is there (`GIN_SHY`), and hides for it or not; what comes of that it learns from like from anything else.

- `SEED_SHY` = 0.3: from there on the written behaviour hides, to which the first network is fitted (author's call). About a dozen visits without food, or half as many with it, bring it below.
- Only the network's 16 weights for this sense were fitted (`reef seed-gramma --person-only --days 1`); with nobody there it chooses as the network of the 30-day check did, to the bit.
  It agrees with the written behaviour in 94.6 % of the 555 samples of another tank with a person there.
- Seen on the way: on the rock with holes (PR 55) the network, old or new, agrees in 89 % of new samples without a person, where the gate for a new fit is 90 %. Most misses are in the
  dark, where the fish hides anyway. It passes on the samples it was shipped with. Not changed here.
- Still fixed: that it chooses anew when somebody comes or goes, that it darts the faster the shyer it is, and the reflex to a hand in the water (as before).

## 2027-01-02: grammas fight

Written before any run of a tank day that uses it. Design: `docs/superpowers/specs/2027-01-02-fighting-design.md`. Not in any release.

- New table `[fighter]` in `animals/gramma/species.toml`; only the two breathing numbers lean on a source, and that gives no amount. The rest are assumptions.
- `animal/contest.rs`, author's calls or assumptions: the inborn leaning (`LEANING`), food at stake that reads as half (0.03 days of upkeep), how a difference in weight tells (2), the share of a
  surprise learned of a rival (0.5) and of itself (0.2), forgotten by half in 5 days and in 1 day.
- A bite of an equal hurts as 0.05 of harm would and does half of that as harm. It is no fright: a bitten gramma chooses what to do.
- Of two grammas at one hole the heavier no longer simply has it: the one that holds it keeps it until it gives way. One without a hole tries for a held one unless it expects to lose.
- A gramma alone lives exactly as before (test `alone_a_fish_lives_as_if_it_could_not_fight`).

**Changed the same day after an outcome was seen** (the broken-off first try in `docs/gates-fighting.md`):

- New: `spent_threat_s` 900, `spent_chase_s` 120, `rest_half_s` 1800. Threats, attacks and flights tire a fish; spent, it swims half as fast, its bite does not land, and it is inclined to stop or give way. Assumptions.
- A rival that rests in its own hole is a neighbour and does not count as one that wants the fish's.
- Learning: a step is cut that would overshoot its own surprise (as the crab's network does), `lr` is 0.1, and a reward an hour away counts 0.37 (before: a day away).

**Changed the same day after the early test missed** (`docs/gates-fighting.md`), before its repeat:

- `WEIGHT_TELLS` 2 to 3.3, and new `MEMORY_TELLS` 0.35, the most that remembered fights shift a fish's judgement of its strength (before: 2 for a rival and 1 for itself). In swordtails with less than 10 %
  difference in side area old fights decided, at 10 to 20 % they and size about evened out, and at 20 to 30 % size alone told 77 % of the winners (Beaugrand et al. 1996). 77 % right is an expectation
  of 0.54 at a weight difference over sum of 0.165. An earlier study of the same group (1991) found that a former loser had to be 40 % larger.
- New: a fish remembers where it was beaten or bitten (`PLACE_RATE` 0.5), halved by an hour there in peace (`PLACE_HALF_S`) and by 5 days away. It draws places to hover, explore and wait less often there, and food there
  counts as 83 fine cells farther (`DREAD_FINE`). How a fish weighs this memory is fixed; what is in it is learned. Author's calls.
- `bite_injury` 0.5 to 0.02, an assumption: see the gates document.

## 2027-01-02: corpses, bones and how shells wear away

Written before any multi-day run. The numbers stand in `animal/corpse.rs`, those of a species in its `species.toml`.

- Soft tissue rots at 0.05 a day by its own enzymes and up to 0.2 more by bacteria, half of that at 40 mol C per m³ of film (three times the median of
  three saved tanks), at 25 degrees with a Q10 of 2.5; without oxygen bacteria keep 30 % of their speed. Derived from one lamprey in a stream
  of unstated temperature (assumed 15 degrees): an assumption for a reef fish.
- 70 % of what rots dissolves (half of its nitrogen as ammonia), 30 % crumbles onto the surface below (assumptions).
- Animals of less than 1 mg carbon leave no corpse.
- New: `carrion`, 1 for the amphipod, the worm, the copepod and the crab: they eat corpses as readily as their best food.
- New: `bone_mol_per_c`, 0.0057 mol apatite per mol C for the gramma: 65 % of a fish's phosphorus (46 to 81 %, Hendrixson et al. 2006).
- The crab smells a corpse from 30 cm and goes at most 60 cm to it (assumptions).
- Changed: shells now wear away in any water. Half is gone after 120 days of bones, 180 days of crab shell and 3 years of snail shell (assumptions; most
  crab shell was gone within two years in the Bahamas). Acidic water adds to that as before.

## 2027-01-02: corpses get bacteria of their own

**Changed after an outcome was seen** (the early check, `docs/gates-corpses.md`): the bacteria of the rock under a corpse hardly answered to it. Real bodies carry their own. Written before any multi-day run of it.

- Gone: the speed of decay by the bacteria of the rock (0.2 a day, half at 40 mol C per m³). The rock's film only says how much oxygen there is.
- New: `GERMS_FIRST` 1e-7 of its carbon at death. By the growth below they are 1e7 to 1e8 per g after a day at 25 degrees, as on stored fish (fao.org/4/v7180e, section 5.3; 30 fg C a cell, 0.11 g C per g wet: assumptions).
- New: they take 10 mol C per mol C a day and build themselves of half of it (`GERMS_TAKE`, `GERMS_BUILD`) and burn 0.225 a day of themselves (`GERMS_UPKEEP`): the numbers of the tank's own bacteria. The rest they burn, which takes oxygen and
  gives ammonia; without oxygen they take 30 % as much and what they do not build of dissolves.
- New: `GERMS_MOST`, room for 2 % of the carbon of a fish of 5 cm, on others by their surface (power two thirds), from a film of 0.1 mm (assumption). What grows beyond is shed as crumbs. So a small body rots faster than a large one.
- Unchanged: its own enzymes at 0.05 a day, Q10 2.5, who eats it. Who eats it eats its bacteria along with it.
