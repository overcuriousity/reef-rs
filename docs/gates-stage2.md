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

## Plan B: hatchery and first colonies

All runs on 2026-12-05 in a cloud container with 4 cores and 15 GB, release build, each once.
The tank is `worlds/reference-seed7-stage2-day110.reef`. `reef run` does not feed.

**Cost of a corals-only day** (`cargo test -p reef-core --release long_cost_of_a_corals_only_day
-- --ignored --nocapture`): 2.63 s per frag and tank day for Pocillopora, 2.27 s for xenia. Both
alive after the day; drift of the books 3.1e-14 and 6.0e-15.

**Short coral diagnostics** (`long_daily_budget_of_a_frag`,
`long_scale_check_of_production_against_upkeep`, `long_cost_of_a_coral_body_step`, each with
`-- --ignored --nocapture`):

- Light under the lamp: 299 µmol photons/m²/s at the surface, 294 at 51 cm.
- Fixed 2.00 and burnt 0.91 µmol C per m² of tissue and second at that light.
- 8.78 µs per patch and coral step (250 colonies, 2,004 patches).
- Carbon fixed over carbon burnt across a day (noon light 206 to 220):

| | naive | polyps out |
|---|---|---|
| Pocillopora, rock layer | 1.12 | 1.18 |
| Pocillopora, front layer | 0.79 | 0.85 |
| Xenia, rock layer | 1.06 | 1.14 pulsing, 1.46 still |
| Xenia, front layer | 1.06 | 1.14 pulsing, 1.12 still |

**Hatchery.** Size chosen: 24 generations of 32 networks, 10 tank days each, seed 1. The plan's
default of 50 generations would have taken about 2.8 hours per species on this machine; the size
was cut because the container does not last. The stock is therefore from a shorter selection than
the plan intended.

    reef hatch --species <name> --generations 24 --population 32 --days 10 --seed 1 \
      --water worlds/reference-seed7-stage2-day110.reef --out <dir>

| | Pocillopora | Xenia |
|---|---|---|
| Best, generation 1 → 24, mol C | 3.808e-3 → 4.015e-3 | 6.362e-3 → 7.249e-3 |
| Median, generation 1 → 24, mol C | 3.762e-3 → 4.002e-3 | 6.279e-3 → 7.201e-3 |
| Alive in every generation | 32 of 32 | 32 of 32 |
| Wall time | 62 min on 4 threads | 117 min on 2 threads |

The first Pocillopora run (2 threads, beside xenia) was stopped by the container's time limit in
generation 23 and left no stock; the run was repeated alone on 4 threads. Its first 22
generations gave the same numbers as the stopped run. Logs: `docs/hatch/<species>/hatch-log.jsonl`.

**Colonies in the tank, 10 tank days** (`reef run <tank with frags> --days 10 --log <dir>`; 17 to
19 minutes each, about 12.5 ms per step). Three runs: naive frags of both species; a naive and a
stock 0 frag of each species; the same with the places of naive and stock swapped. Frags stand
on rock, noon light on their faces 126 to 135 on average and up to 298. Every colony stayed
alive in every run; none gained a cell; the books of C, N, P and Ca closed to 1e-12.

Reserve gained in 10 days, mmol C:

| Place (flow) | Pocillopora naive | Pocillopora stock 0 |
|---|---|---|
| (326,47), 0.334 m/s | +0.235 | +0.233 |
| (336,54), 0.276 m/s | +0.076 | +0.076 |

| Place (flow) | Xenia naive | Xenia stock 0 |
|---|---|---|
| (316,55), 0.259 m/s | +0.031 | +0.243 |
| (312,69), 0.172 m/s | +0.029 | +0.263 |

- Pocillopora's stock does no better than the naive network in the tank; the place decides.
- Xenia's stock gains about eight times the naive reserve at either place. It pulses half as
  strongly (0.06 against 0.12) and holds its polyps less far out.
- Skeleton of every Pocillopora colony: 35.08 → 35.88 mmol, the same to five digits whatever the
  network or place.
- Xenia's symbionts fell from 0.033 to 0.031 of the host's carbon in every colony.
- Whole tank with four colonies, per day: fixed 0.75 → 0.78, burnt 0.68, eaten 0.003 mmol C.
- Polyp extension of the stock colonies by tank hour on the last day: Pocillopora 0.25 in the
  dark, 0.34 under the lamp; xenia 0.24 and 0.38; xenia's pulsing 0.07 in the dark, 0.06 under
  the lamp. Naive colonies hold 0.50 (pulsing 0.12) at all hours.
- Water over the 10 days: pH 8.01 to 8.22, oxygen 207 to 233 µmol/L, alkalinity 2.51 to 2.54,
  calcium 10.48 to 10.55 mmol/L, ammonia and nitrite below 0.25 µmol/L, nitrate below 0.2 except
  1.6 after each weekly water change, temperature 24.8. Phosphate fell from 1.3 to 0.003 µmol/L;
  it was already falling before the corals came (5.7 on day 82). Particles' carbon 0.01 µmol/L.

**Normal suites** with the stock built in: 12 of 12 test binaries pass, 1 min 31 s for both.
One test (`a_stock_network_that_is_not_there_is_refused`) assumed an empty built-in stock and now
empties the stock itself.

Not run: the stage gates (`gate_conservation_30_days`, `gate_repeatable`) and the long
fast-forward tests; a run of fast forward across a day boundary with corals, which is where the
daily meal is set.
