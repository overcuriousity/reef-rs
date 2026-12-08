# Handoff 2026-12-08: the diatom film, the run-in rule, the nitrifiers

Branch `rock-face-films`, merged to master. Save format 10 (stage 3 must renumber its own
format to 11 when it rebases).

## Done

- Algae build their photosynthate cheaply (`microbe.cost_photo` 144 kJ) and absorb as measured
  (`light.pigment_peak` 12; corals keep 5 as `light.symbiont_peak`). Only an alga's saturated
  rate follows the temperature. The diatom film on the reference tank peaks at about 660 mg C/m²
  on day 18 and fades; green and red films follow.
- The run-in ends only once the brown film has fallen to half its peak (`Rule::bloom_fall`),
  about day 31. The run-in panel shows the film. The run-in ghost-feeds a quarter of the feeder's
  daily amount.
- Nitrite oxidisers have a natural community's affinity (0.4 µM), ammonia oxidisers vmax 30.
  Ammonia and nitrite stay unmeasurable under feeding; the dose test passes (2.5 and 0.4 µmol/L).
- Details and every probe table: `docs/params-changelog.md`, the two sections of 2026-12-08.

## Open

1. **The first nitrite rise of the run-in is gone** (0.5 µmol/L on day 2, was 3.4).
   `gate_run_in` fails on "dead material must give a first rise of nitrite". Try fewer nitrite
   oxidisers on the shipped rock (`live_rock.c[1]`, now 0.05; the probe switch `NOB`), checking
   in one run the first rise, the clear days, the dose test, and the ghost-fed steady state.
2. ~~`gate_speed_worst_case` crashes~~ Fixed: the test's `crowd` sized the strains for the rock
   layer only (`w.grid.n_slots()`), not for both layers (`w.n_slots()`). It passes: 210 ms mean,
   271 ms worst per step over 400 steps.
3. The diatom in culture grows 0.90 a day against a measured 1.18 (Mikhail & Gergis 2008); the
   rest is probably its upkeep (`microbe.maint`). No checked figure found.
4. The conservation and repeatability gates pass; nothing else of the gates was rerun.
