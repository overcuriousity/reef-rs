# Stage 2 gates

## The run-in on the stage 2 tank (6 mm, three layers, front bed, light in caves, lunar moonlight)

**Not run yet.** Plan A's Task 9 asks for the run-in gate and its dose test at this point.
`CLAUDE.md` forbids tank simulations over several days while a stage is still being built, so
the run was put off (author's ruling, 2026-12-05). It is owed once, after the stage is fully
implemented:

    cargo test -p reef-core --release --test gates -- --ignored gate_run_in --nocapture

Until then nothing is known about how the changes of Tasks 2 to 8 (cells of 6 mm, the depth
in three layers, the front bed, light in caves, the moonlight) move the run-in; the
nitrifiers' rates are those of stage 1 and are not calibrated for the new tank. If the gate
fails, `microbe.kin.amm_ox.vmax` and `microbe.kin.nit_ox.vmax` are calibrated as
`docs/handoff-run-in.md` describes, in at most three runs.

## Step time

| | stage 1, 3 mm | stage 1, 6 mm experiment | stage 2 after Task 8 |
|---|---|---|---|
| Step time, fresh reference tank at noon, 2 threads | 34.7 ms | 7.8 ms | 8.1 ms (8.2 and 8.0 in two runs) |

Measured 2026-12-05 with
`cargo test -p reef-core --release --test gates -- --ignored long_step_time --nocapture`
(600 steps, 9,804 slots, 8 strains) on a cloud container: 4 cores, Intel Xeon 2.30 GHz, load
average about 1.7 from the build just before. The stage 1 numbers come from another machine,
so the comparison is rough.

After Task 18 (all of Plan A, a tank without corals): 8.7 ms per step in one run of the same
test on the same kind of container. One run does not tell 8.1 from 8.7 apart from the
machine's load; no cost of the coral code on a tank without corals is shown or ruled out
beyond that.

Both normal suites together: 52 s wall after Task 8, 57 s after Task 18, builds included
(limit: 8 minutes).

## The stage 1 tank carried to format 4

**Not run yet.** Plan A's Task 18, Step 6 asks for one migration of
`worlds/reference-seed7-migrated-day96.reef` with 14 settling days:

    taskset -c 0,1 reef migrate worlds/reference-seed7-migrated-day96.reef --out worlds/reference-seed7-stage2-day110.reef --threads 2

It is a tank simulation over several days, which `CLAUDE.md` allows only on demand, once,
after the stage is fully implemented; stage 2 is not (Plans B and C are not built). So it was
put off with the run-in above (author's ruling, 2026-12-05). What is known without it: the
file loads, is upgraded to format 4 and saved (`migrating_a_format_3_tank_notes_the_new_rules`,
no settling day). Whether the tank settles with half the rock per litre is not known.
