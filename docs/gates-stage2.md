# Stage 2 gates

## The run-in on the stage 2 tank (6 mm, three layers, front bed, light in caves, lunar moonlight)

**Passed** on 2026-12-05, one run, no calibration needed
(`taskset -c 2,3 cargo test -p reef-core --release --test gates -- --ignored gate_run_in --nocapture`,
827 s wall on a cloud container with 4 cores, the migration below running on the other two).
The nitrifiers' rates are those of stage 1.

| | stage 2 | stage 1 (latest, `docs/gates-stage1.md`) | limit |
|---|---|---|---|
| Die-off peak, ammonia | 0.74 µmol/L on day 1.7 | 0.82 on day 1.4 | |
| Die-off peak, nitrite | 3.74 µmol/L on day 2.4 | 4.11 on day 1.8 | first week |
| Below detection from | day 6.5 | day 5.8 | |
| Run in on | day 11.5 | day 10.8 | day 22; 8 weeks |
| Ammonia 24 h after the dose of 1 mg/L | 1.02 µmol/L | 0.08 | below 3 |
| Nitrite 36 h after the dose | 0.43 µmol/L | 0.12 | below 1 |
| Nitrite's peak after the dose | 9.72 µmol/L (sampled every 6 h) | | below a quarter of the dose |
| Strains alive at the end | 8 | | |

The stage 2 tank works off a dose more slowly than stage 1's (ammonia after 24 h about twelve
times higher), as expected with half the rock per litre; it stays inside the limits.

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

**Settled** on 2026-12-05, one run of 14 settling days, 28 minutes wall on 2 cores (the run-in
gate above running on the other two for the first half):

    taskset -c 0,1 reef migrate worlds/reference-seed7-migrated-day96.reef --out worlds/reference-seed7-stage2-day110.reef --threads 2

| | before | after |
|---|---|---|
| Ammonia, µmol/L | 0.04 | 0.04 |
| Nitrite, µmol/L | 0.07 | 0.05 |
| Nitrate, µmol/L | 0.75 | 0.06 |
| pH | 8.06 | 8.09 |
| Living strains | 12 | 12 |
| Colonies | 0 | 0 |

The program's verdict: "settled: the tank recovered under the current rules", exit code 0. Its
notes: format 3 upgraded to 4; the stage 2 rules; 14,027 rock and 5,559 sand cells of 3 mm
became 3,508 rock and 1,394 sand cells of 6 mm; rock and sand hold 0.5 of what they held, the
water gained 47.2 litres, the front layer got a bed of 1,394 sand cells; parameters replaced by
the defaults; clock moved back 14 days.

Not recorded: phosphate, which the plan asks for and `reef migrate` does not print. Noted, not
judged: nitrate fell to a twelfth; the verdict does not look at it.

The file was made a second time on 2026-12-05 by the same command after the coral calibration
(`docs/params-changelog.md`): the species record gained a field and the first file no longer
loaded. Same verdict and the same numbers before and after; 29 minutes on 2 cores.
