# Handoff 2026-12-08: the diatom film, the run-in rule, the nitrifiers

Branch `rock-face-films`, merged to master. Save format **11** since the algae's own upkeep
(stage 3 must renumber its own format to 12 when it rebases).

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

1. ~~The first nitrite rise of the run-in is gone~~ Fixed: `live_rock.c[1]` 0.05 → 0.002.
   `gate_run_in` passes (rise 3.79 µmol/L on day 1.4; dose 2.53 / 0.43); the ghost-fed steady
   state and its dose test are unchanged. Probe table in `docs/params-changelog.md`.
2. ~~`gate_speed_worst_case` crashes~~ Fixed: the test's `crowd` sized the strains for the rock
   layer only (`w.grid.n_slots()`), not for both layers (`w.n_slots()`). It passes: 210 ms mean,
   271 ms worst per step over 400 steps.
3. ~~The diatom in culture grows 0.90 a day~~ Algae pay their own upkeep (`microbe.maint_photo`
   1.0, Geider et al. 1996; format 11): 1.05 a day against the measured 1.18; the rest is
   unexplained. **Unchecked:** `amm_ox.vmax` 36 is a best guess without a run (owner: no more
   simulation). Expected: the ghost-fed dose test passes narrowly; `gate_run_in`, which runs the
   tank unfed, still fails on ammonia 24 h after the dose (4.7 with vmax 30). To settle: run
   `gate_run_in` and `runin_probe GHOST=0.25 DAYS=30` once, and decide whether the gate should
   ghost-feed as the program's run-in does. Changelog: 2026-12-08, the algae's own upkeep.
4. The conservation and repeatability gates pass; nothing else of the gates was rerun.
