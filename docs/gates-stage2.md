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

## Plan B2: the tank under the new lamp, fed

All runs on 2026-12-05 and the night to 2026-12-06 on one desktop machine: AMD Ryzen 5 7600 (6 cores,
12 threads), 30 GB, Fedora 44, release build, each run on 6 threads pinned to 3 cores and their
siblings, two runs side by side. **The machine was in power-saving mode until about 00:15**, so the
wall times and step times below are not this machine's speed; the results do not depend on speed or
threads. Each run once, except where a rule changed in between (said below). The rules are those of
`docs/params-changelog.md`, "Stage 2 Plan B2": the lamp gives 500 at the surface and thins with the
distance from it, symbionts are lost 1 % a day, the front layer moves with the fastest open water of
its row, and automatic feeding gives 2 % of the living corals' tissue carbon a day.

### The reference tank carried to format 6

**Settled**, 14 settling days, 13.9 minutes:

    reef migrate worlds/reference-seed7-stage2-day110.reef --out worlds/reference-seed7-stage2b.reef --threads 6

| | before | after |
|---|---|---|
| Ammonia, µmol/L | 0.04 | 0.05 |
| Nitrite, µmol/L | 0.05 | 0.13 |
| Nitrate, µmol/L | 0.06 | 0.11 |
| Phosphate, µmol/L (`reef info`) | 1.277 | 0.004 |
| pH | 8.09 | 8.01 |
| Living strains | 12 | 12 |
| Colonies | 0 | 0 |

The program's verdict: "settled: the tank recovered under the current rules". Its notes: format 5
upgraded to 6 (the lamp's height, the symbionts' daily loss and the corals' feeding share added); the
stock replaced by the program's; parameters replaced by the defaults; **lamp replaced by the default
one: 500 µmol photons at the surface, was 300**; clock moved back 14 days. The file is tank day 124,
3,109,288 bytes.

- Made twice: the first file was made before the feeding share joined format 6 and no longer loaded.
  Same verdict and the same numbers both times.
- Noted, not judged: phosphate fell from 1.28 to 0.004 during the settling. The verdict looks at ammonia
  and nitrite only. The tank was not at rest in phosphate and dissolved organic carbon when it was
  saved; see "What the water does by itself" below.

### The stage gates

    cargo test -p reef-core --release --test gates -- --ignored gate_run_in gate_conservation_30_days gate_repeatable --nocapture

All three **passed**, 15.5 minutes for the three together (6 threads, the migration beside them).

| | Plan B2 | before (this file, top) | limit |
|---|---|---|---|
| Die-off peak, ammonia | 0.73 µmol/L on day 1.7 | 0.74 on day 1.7 | |
| Die-off peak, nitrite | 3.74 µmol/L on day 2.4 | 3.74 on day 2.4 | first week |
| Below detection from | day 6.5 | day 6.5 | |
| Run in on | day 11.5 | day 11.5 | day 22; 8 weeks |
| Ammonia 24 h after the dose | 0.96 µmol/L | 1.02 | below 3 |
| Nitrite 36 h after the dose | 0.39 µmol/L | 0.43 | below 1 |
| Nitrite's peak after the dose | 9.78 µmol/L (sampled every 6 h) | 9.72 | below a quarter of the dose |
| Strains alive at the end | 8 | 8 | |

- `gate_repeatable`: 5 tank days give identical worlds, run twice and with 1 or 6 threads (983,384
  bytes).
- `gate_conservation_30_days`: largest drift over 30 tank days 1.796e-13; 8 strains alive.

### Needs under the new lamp

`reef info worlds/reference-seed7-stage2b.reef`:

- Pocillopora: light from 104 µmol photons (stress above 314), current from 0.12 m/s, up to 30 °C,
  saturation above 1.0.
- Xenia: light from 124 µmol photons (stress above 628), current from 0.02 m/s, up to 30 °C.

These lines are the same as before the plan: they are worked out from the species and the lamp's
spectrum, not from the light at a depth.

Noon light on the faces of naive frags set by `place-frags … 0:naive 1:naive`:

| Colony | Place (fine cells), flow | Noon PAR on its faces, mean | max |
|---|---|---|---|
| Pocillopora | (326,47), 0.334 m/s | 135 | 302 |
| Xenia | (316,55), 0.259 m/s | 120 | 284 |

- **The frags get the light they got before the plan** (126 to 135 on average, up to 298): they stand
  about 14 cm down, where a lamp of 500 that thins with distance gives what a parallel lamp of 300 gave.
- The brightest face of the Pocillopora frag gets 302, under the species' stated stress light of 314.
  Rock higher up would exceed it. For the owner.

### Naive frags, fed, 10 tank days

    reef run <tank with the two naive frags> --days 10 --threads 6 --log <dir> --out <file>

Run twice, because the feeding rule changed between the runs by the owner's decision.

| | fed 2 % of tissue a day (the rule now) | fed the feeder's daily amount (first rule, dropped) | unfed, Plan B |
|---|---|---|---|
| Food a day | 5.4 mg | 2.27 g | none |
| Particles' carbon, µmol/L | 0.01 to 0.43 | 1.35 between meals, 177 at the meal | 0.01 |
| Phosphate, µmol/L | 0.004 → 0.07 to 0.20 | 0.004 → 3.5 | 1.3 → 0.003 |
| Nitrate, µmol/L, at the end | 2.1 to 4.2 | 58 | below 0.2 |
| Nitrite, µmol/L | up to 1.2; 0.5 to 1.1 at the end | up to 6.1; 1.7 to 2.2 at the end | below 0.25 |
| Ammonia, µmol/L | below 0.11 | up to 1.26 | below 0.25 |
| Eaten carbon, of what was burnt | 0.7 % | 9 % | 0.5 % |
| Fixed over burnt, whole tank | 1.04 → 1.15 | 1.05 → 1.35 | 1.07 to 1.18 |
| Symbionts per host carbon, Pocillopora | 0.066 → 0.067 | 0.069 → 0.167 | |
| Symbionts per host carbon, xenia | 0.033 → 0.035 | 0.035 → 0.075 | 0.033 → 0.031 |
| Reserve, Pocillopora, mmol C | 0.70 → 0.98 | 0.70 → 0.72 | |
| Reserve, xenia, mmol C | 1.33 → 1.25 | 1.33 → 1.68 | |
| Cells gained | none | none | none |

- Both colonies alive in both runs; the books of C, N, P and Ca closed. 10.6 minutes each, 7.3 ms per
  step (power-saving mode).
- **The first rule overfed.** 2.27 g a day for two frags that ate 0.035 mmol C of it filled the water
  with nitrate and phosphate within days. The owner decided on 2026-12-05 that automatic feeding is
  always scaled to what lives in the tank; the rule now is 2 % of the living corals' tissue carbon a day
  (changelog, "automatic feeding is scaled to the corals").
- Under the rule now the water stays where a reef keeper would want it, and the symbionts hold against
  their daily loss. The corals catch almost nothing of the meal: two frags clear a tiny part of 386 L.
- Other water values over the 10 days under the rule now: pH 7.92 to 8.01, oxygen 206 to 219 µmol/L,
  alkalinity 2.51 to 2.53, calcium 10.48 to 10.55 mmol/L, temperature 24.8.

### The hatchery, full size

    reef hatch --species <name> --generations 50 --population 32 --days 10 --seed 1 --threads 6 \
      --water <day-10 file of the fed run> --water-log <log of the fed run> --out <dir>

In the day-mean water of the fed run above (2 % rule): particles' carbon 0.12, phosphate 0.147, nitrate
3.77, nitrite 0.79, ammonia 0.07 µmol/L.

| | Pocillopora | Xenia |
|---|---|---|
| Best, generation 1 → 50, mol C | 3.755e-3 → 4.076e-3 | 6.537e-3 → 7.989e-3 |
| Median, generation 1 → 50, mol C | 3.707e-3 → 4.067e-3 | 6.477e-3 → 7.945e-3 |
| Alive in every generation | 32 of 32 | 32 of 32 |
| Wall time, 6 threads | 2 h 3 min | 1 h 51 min |

Both stocks are built in (`crates/reef-core/species/<name>/stock.bin`); logs in
`docs/hatch/<name>/hatch-log.jsonl`. A first Pocillopora run in the overfed water of the dropped rule
was stopped in generation 1 and left nothing.

### Stock against naive, fed, 10 tank days, places swapped

The tank got the new stock by `reef migrate worlds/reference-seed7-stage2b.reef --out <tmp>
--settle-days 0 --keep-params`; frags by `place-frags <tmp> <out> 0:naive 0:stock0 1:naive 1:stock0`
and `… 0:stock0 0:naive 1:stock0 1:naive`; then `reef run … --days 10 --log <dir>`. 8.2 minutes each.
Fed 10.8 mg on the first day (four frags). Every colony alive, none gained a cell, the books closed.

Reserve gained in 10 days, mmol C:

| Place (flow, noon PAR mean) | Pocillopora naive | Pocillopora stock 0 |
|---|---|---|
| (326,47), 0.334 m/s, 135 | +0.245 | +0.275 |
| (336,54), 0.276 m/s, 127 | +0.058 | +0.087 |

| Place (flow, noon PAR mean) | Xenia naive | Xenia stock 0 |
|---|---|---|
| (316,55), 0.259 m/s, 120 | −0.090 | +0.788 |
| (312,69), 0.172 m/s, 107 | −0.281 | +0.562 |

By tank hour on the last day (means over the dark hours and over the hours with the lamp above 200):

| | extension, dark | extension, lamp | pulsing, dark | pulsing, lamp |
|---|---|---|---|---|
| Pocillopora naive | 0.50 | 0.50 | | |
| Pocillopora stock 0 | 0.13 | 0.31 to 0.32 | | |
| Xenia naive | 0.50 | 0.50 | 0.12 | 0.12 |
| Xenia stock 0 | 0.15 to 0.16 | 0.46 to 0.48 | 0.04 | 0.05 |

Symbionts per host carbon ended between 0.066 and 0.067 (Pocillopora, from 0.067) and between 0.031
and 0.035 (xenia, from 0.033), stock and naive alike. Skeleton of every Pocillopora colony: 35.07 →
35.65 mmol, the same whatever the network.

The plan's three questions:

- **Does Pocillopora's stock now beat naive at both places?** Yes: by 0.03 mmol C at either place (12 %
  more at the better place, 50 % more at the poorer one). The place still decides more than the network.
- **Does xenia's stock pulse by day and rest at night?** No. It pulses weakly at all hours (0.05 under
  the lamp, 0.04 in the dark, against the naive 0.12) and gains by it: +0.56 to +0.79 where the naive
  frag loses reserve. It does hold its polyps out by day (0.47) and in at night (0.15).
- **Do polyps come out at night when there is food?** Not shown. Both stocks draw their polyps in at
  night. The one meal comes at noon and the water holds next to nothing at night, so the run does not
  test it.

### Nutrient starvation: naive frags, not fed, 60 tank days

    reef run <tank with the two naive frags> --no-feed --days 60 --threads 6 --log <dir> --out <file>

72 minutes. Both colonies alive throughout; the books closed.

| Tank day | Phosphate, µmol/L | Nitrate | Nitrite | Pocillopora: symbionts / host, reserve mmol C | Xenia: symbionts / host, reserve | Fixed over burnt |
|---|---|---|---|---|---|---|
| 0 | 0.004 | 0.1 | 0.10 to 0.13 | 0.066, 0.70 | 0.033, 1.33 | 1.04 |
| 10 | 0.07 to 0.19 | 2.1 to 4.2 | 0.5 to 1.1 | 0.067, 0.98 | 0.035, 1.25 | 1.16 |
| 20 | 0.05 to 0.15 | 3.9 to 4.9 | 0.4 to 0.8 | 0.072, 1.28 | 0.045, 1.48 | 1.26 |
| 30 | 0.05 to 0.14 | 4.5 to 5.5 | 0.3 to 0.7 | 0.076, 1.56 | 0.053, 2.00 | 1.31 |
| 40 | 0.05 to 0.16 | 5.3 to 6.5 | 0.3 to 0.6 | 0.079, 1.85 | 0.060, 2.63 | 1.37 |
| 50 | 0.05 to 0.14 | 5.2 to 6.3 | 0.25 to 0.5 | 0.081, 2.15 | 0.065, 3.43 | 1.39 |
| 60 | 0.06 to 0.17 | 5.8 to 7.1 | 0.2 to 0.5 | 0.084, 2.41 | 0.070, 4.28 | |

- **Expected by the rule: symbionts dwindle once phosphate is gone. Not seen, because phosphate did not
  go.** It rose from 0.004 to about 0.1 µmol/L within ten days without any food and stayed there. The
  symbionts grew faster than they were lost, and the surplus widened to the end.
- Neither colony gained a cell in 60 days. By the rules neither was due: a Pocillopora tip advances
  when the skeleton has grown by about 13.5 mmol and the frag laid down 3.5 (0.06 a day, so about 225
  days to the first advance); xenia adds a row above 7.8 mmol C of tissue and stood at 7.25. Real
  colonies grow several times faster. Calcification was not part of this plan. For the owner.

### What the water does by itself

Seen in every run on the migrated tank, fed or not, and not traced in the code:

- A weekly change of 10 % brings 0.05 µmol/L phosphate and 1.6 µmol/L nitrate (the salt mix's assumed
  0.5 and 16). Both steps show in the logs on days 2 and 9; nitrate's climb to 6 or 7 over 60 days is
  mostly this.
- The tank was saved with 125 µmol/L of labile dissolved organic carbon and phosphate at 0.004. After
  the first water change that carbon fell under 10 µmol/L within two days, and from then on phosphate
  swings daily between about 0.06 by day and 0.14 at night, nitrite between 0.5 and 1.1 (falling to 0.2
  to 0.5 by day 60). A reading, not a finding: the bacteria on that carbon were short of nutrients, the
  water change supplied some, they finished the carbon and stopped scavenging phosphate.
- So a migrated tank judged "settled" after 14 days is not at rest in phosphate and dissolved carbon.

### Fast forward's own feeding

    reef migrate <tank with the two naive frags> --out <file> --settle-days 10 --keep-params --threads 6

9.7 minutes. Fast forward feeds by the same rule as `reef run` now, and the tank ends where the fed run
above ended: nitrate 3.36, phosphate 0.099, nitrite 0.57, ammonia 0.06 µmol/L, both colonies alive. The
daily meal is not logged in a fast forward; by the rule it is 5.4 mg for these frags. The question of
Plan B (does "what the corals ate and lacked" feed nothing in empty water) is gone with that rule.

- **The verdict was "NOT SETTLED"**: nitrite reached 1.16 µmol/L in the last two days, over the limit
  of 1. That is the nightly peak described above, which the unfed tank shows too. A healthy stocked
  tank can fail the migration's test by it. For the owner: judge a daily mean, or settle longer.

### Normal suites

With the new stock built in: 10 of 10 test binaries pass, 748 tests, 25 ignored; 36 s for both with a
rebuild of `reef-core` (limit: 8 minutes).

### For the owner

1. Pocillopora's stated stress light (314) against a lamp that puts about 300 on the brightest face of
   a frag 14 cm down and more above it.
2. The frags get no more light than before the plan; a stronger lamp that thins with distance changes
   the upper tank, not the places the frags were set at.
3. Growth in size: no new cell in 60 days, by the rules as they are.
4. Xenia's stock barely pulses, at any hour, and does much better than the naive network that does.
   The owner kept the pulsing numbers on 2026-12-05 pending this re-test.
5. The symbionts' daily loss never bit: the tank's phosphate does not run out.
6. `reef migrate`'s limit of 1 µmol/L nitrite against the tank's nightly peak of 1.1 to 1.2.

## After Plan B2: the owner's decisions, and the runs that follow (2026-12-06 and the night after)

All runs in a cloud container with 4 cores (release build; a tank step takes 28 ms on one thread and
10.7 ms on four). Each run once. Rules: `docs/params-changelog.md`, "after Plan B2" (`skel_fill` 0.17;
`reef migrate` judges a day's mean and brings species values).

### A higher feeding share: naive frags, 10 tank days, four shares

The reference tank with the program's species values (`reef migrate worlds/reference-seed7-stage2b.reef
--out <base> --settle-days 0`), two naive frags (`place-frags <base> <tank> 0:naive 1:naive`), then four
runs side by side, one thread each, 47 minutes:

    reef run <tank> --days 10 --threads 1 --feed-share <share> --log <dir> --out <file>

| Share of tissue carbon a day | 2 % (the rule) | 10 % | 30 % | 100 % |
|---|---|---|---|---|
| Food on the first day | 5.4 mg | 27 mg | 81 mg | 271 mg |
| Symbiont carbon gained in 10 days, Pocillopora | +0.6 % | +1.9 % | +5.6 % | +21 % |
| Symbiont carbon gained in 10 days, xenia | +5.4 % | +8.1 % | +15.5 % | +48 % |
| Reserve, Pocillopora, mmol C | 0.69 → 0.98 | 0.98 | 0.97 | 0.95 |
| Reserve, xenia, mmol C | 1.34 → 1.25 | 1.25 | 1.27 | 1.32 |
| Eaten carbon on the last day, mmol | 0.0026 | 0.0029 | 0.0037 | 0.0065 |
| Fixed over burnt on the last day | 1.15 | 1.15 | 1.17 | 1.24 |
| Last day's mean: phosphate, µmol/L | 0.147 | 0.156 | 0.181 | 0.282 |
| Last day's mean: nitrate | 3.77 | 3.98 | 4.52 | 6.53 |
| Last day's mean: nitrite (peak) | 0.79 (1.07) | 0.83 (1.13) | 0.92 (1.25) | 1.15 (1.56) |
| Last day's mean: ammonia | 0.07 | 0.08 | 0.10 | 0.15 |
| Particles' carbon, µmol/L, lowest to highest | 0.01 to 0.43 | 0.03 to 2.1 | 0.05 to 6.3 | 0.16 to 21 |

- No colony gained a cell; every colony alive; host carbon unchanged in all four (it grows only with new
  cells), so "tissue growth" in ten days is the symbionts' growth.
- **Between 2 % and 30 % very little changes.** The frags catch next to nothing of a meal in 386 L; the
  food acts through the nutrients it leaves in the water, and those come mostly from the films' own
  turnover (Plan B2, "What the water does by itself").
- At 100 % the symbionts gain clearly, and the day's mean nitrite (1.15) is over `reef migrate`'s limit
  of 1. Phosphate at 0.28 µmol/L is 0.027 mg/L, still under what reef keepers aim for (0.03 to 0.1).
- The frags' skeleton: 11.92 → 12.50 mmol in 10 days whatever the share (0.058 a day, as before; the
  frag now starts with 11.9, not 35.1).
- **Author's call for the night's runs, to be confirmed by the owner:** 30 %, the highest share tried
  that keeps the day's mean nitrite under the limit. The parameter `feed_share_per_day` is **not
  changed** (still 0.02); the runs below use `--feed-share 0.3` and the 30 % run's water. The rule
  scales with tissue, so the load per litre grows as the tank fills; whether 30 % holds in a fuller tank
  is not shown by two frags.

### The hatchery again, Pocillopora, under `skel_fill` 0.17

    reef hatch --species pocillopora_damicornis --generations 50 --population 32 --days 10 --seed 1 \
      --threads 3 --water <day-10 file of the 30 % run> --water-log <log of the 30 % run> --out <dir>

In the day-mean water of the 30 % run above. 3 threads beside the check below, 2 h 59 min (about 212 s
a generation).

| | this run | Plan B2's (fill 0.5, water of the 2 % run) |
|---|---|---|
| Best, generation 1 → 50, mol C | 3.753e-3 → 4.075e-3 | 3.755e-3 → 4.076e-3 |
| Median, generation 1 → 50, mol C | 3.704e-3 → 4.067e-3 | 3.707e-3 → 4.067e-3 |
| Alive in every generation | 32 of 32 | 32 of 32 |

- The same to three figures: the hatchery scores tissue and reserve, and neither the skeleton's fill nor
  the little more food changes them over 10 days. The best stopped improving at generation 33.
- The stock is built in (`crates/reef-core/species/pocillopora_damicornis/stock.bin`); log in
  `docs/hatch/pocillopora_damicornis/hatch-log.jsonl` (it names the cloud session's scratch directory as
  the water's source). Not yet compared with naive in a tank.
- Normal suites with it: 750 tests pass.

### The check: a grown xenia

A stocked tank for 100 tank days, to see what the 10-day runs cannot: growth, and what follows it.

    reef migrate worlds/reference-seed7-stage2b.reef --out base.reef --settle-days 0
    cargo run --release --manifest-path tools/place-frags/Cargo.toml -- base.reef check.reef 0:stock0 1:stock0 1:naive
    reef run check.reef --days 10 --threads 4 --feed-share 0.3 --log log-01 --out c01.reef
    reef run c01.reef  --days 10 --threads 4 --feed-share 0.3 --log log-02 --out c02.reef      (and so on)
    python3 tools/coral_readout.py log-07

One Pocillopora with the hatched stock, one xenia with it, one naive xenia. In pieces of 10 tank days
(about 20 minutes each at 13 ms a step), each saved: the first attempt, in one piece, was lost at tank
day 60 when the cloud container was suspended.

**The fault (pieces 1 to 7, program before commit 5845bdc).** Until tank day 62 the tank fixed about
0.80 mmol C a day against 0.58 burnt. Both xenia added a row of cells on tank day 62.3 and 62.8
(12 → 15 cells), and the tank's fixed carbon fell to 0.31 mmol C a day and stayed there to day 75,
under what the corals burn. The new cells had no symbionts and no way to get any (symbionts only
multiply), and they took the crown and with it the light. A grown xenia starved: the handoff's open
fault. Fix: a new cell takes half the symbionts of the nearest cell that has some
(`docs/params-changelog.md`, "new coral cells take symbionts from the tissue beside them").

**The rerun from tank day 60 with the fix** (file of piece 6, program of commit 5845bdc):

| Tank day | Fixed, mmol C a day | Burnt | Fixed / burnt |
|---|---|---|---|
| 60 | 0.800 | 0.581 | 1.38 |
| 62 (both xenia grow) | 0.677 | 0.581 | 1.17 |
| 63 | 0.640 | 0.585 | 1.09 |
| 68 | 0.748 | 0.605 | 1.24 |
| 80 | 0.834 | 0.657 | 1.27 |
| 90 | 0.836 | 0.679 | 1.23 |

- The dip after growth lasts about ten days and stays above what is burnt; reserves rise throughout.
- **Pocillopora extends:** the first tip advance on tank day 77.5 (13 → 18 cells), the first in any
  run, under `skel_fill` 0.17.
- The xenia stay at 15 cells from day 62 to day 90. Fixed carbon stands still from day 80 while the
  burning rises with the tissue: the margin narrows (1.27 → 1.23).
- Water, day means, day 60 → 90: nitrite 0.45 → 0.48, nitrate 6.6 → 7.8, ammonia 0.11 → 0.15 µmol/L,
  pH 8.01. Books closed to 11 figures in every piece.
- Run on the cloud session; the files were not kept. The commands above rebuild it from the repository.
- Not shown by it: whether the stock beats naive over growth (one colony each), and anything about
  the body changes still to be decided from the literature.

**To tank day 100** (last piece, read after the section above was written): fixed 0.852, burnt 0.707
(1.21); Pocillopora 18 cells, skeleton 17.9 mmol; nitrite's day mean 0.50, nitrate 7.9 µmol/L.

### After the changes of "coral physiology against the sources": two tank days, and two investigations

The day-100 tank carried to format 7 (`reef migrate <day 100> --out <file> --settle-days 0`), then
`reef run … --days 2 --feed-share 0.3`, then `tools/probe-frags run <tank> <tank> 1 1.0 <own|out>`
(the corals alone in the held water for one day). Short runs for calibration, not a gate.

| | Fixed, mmol C a day | Burnt | Pocillopora's reserve in the day |
|---|---|---|---|
| Old values, day 100 | 0.852 | 0.707 | rising |
| New values with `maint_host` 0.08, own behaviour | 0.862 | 0.898 | 1.39 → 1.29 |
| The same, polyps fully out (probe) | 1.400 | 0.997 | 1.29 → 1.26 |
| `maint_host` 0.045, own behaviour (probe) | 0.896 | 0.747 | 1.29 → 1.32 |
| `maint_host` 0.045, polyps fully out (probe) | 1.400 | 0.869 | 1.29 → 1.38 |

- Noon light on the colonies' faces: Pocillopora mean 194 (most 304), the xenia 134 and 148 µmol photons.
- With the stocks' own behaviour the higher ceiling brings 5 % more; with polyps out 64 % more. The
  stocks hold their polyps in because under the old ceiling more light was worth nothing. They are stale.

**Why xenia grows slowly (the "stall" after day 62).** The row rule is sound: a row is added when the
tissue exceeds 1.2 times the cells' worth, which is what happened on day 62 (7.78 mmol C for 12 cells).
After that the tissue grows 0.5 % a day while the reserve stands at about as much as the tissue: carbon
is not short. Probe, one day, the stock xenia's tissue gain in mmol C:

| Water | Gain | Against the tank's water |
|---|---|---|
| The tank's (phosphate 0.19, nitrate 7.9, ammonia 0.16 µmol/L at midnight) | 0.022 | 1 |
| Nitrogen × 4 | 0.022 | 1.0 |
| Phosphate × 4 | 0.075 | 3.4 |
| Both × 4 | 0.138 | 6.3 |

Phosphate limits it, nitrogen next. Uptake is what diffuses through the boundary layer times
c / (c + k) (`body.rs`, rule 5), so at these concentrations it follows the concentration almost
linearly. Measured corals are healthy at 0.3 µmol/L phosphate (Rosset et al. 2017); reef keepers hold
0.2 to 1. The tank's 0.15 to 0.45 is at the lower edge of that. Not changed: the half-saturation
constants are assumptions, and the paper that would give them (Godinot et al. 2009) did not open.

**The nightly nitrite peak.** One tank day, hour by hour (day 100, 30 % feeding share, fed at noon,
lamp on from about hour 13 to 23 of the log's day), µmol/L:

| | Lowest (evening, lit) | Highest (end of night) |
|---|---|---|
| Ammonia | 0.13 | 0.23 |
| Nitrite | 0.46 | 0.71 |
| Nitrate | 7.7 | 11.7 |
| Phosphate | 0.17 | 0.45 |
| Labile dissolved organic carbon | 0.7 (end of night) | 15.9 (evening) |

- The nitrite is not a fault of the nitrifiers. All of the tank's nutrients cycle once a day: in the
  dark about 4 µmol/L of nitrogen is set free and nitrified, in the light the films take it up again.
  Nitrite is the step in between and stays near 6 % of the nitrate throughout.
- Of the 4 µmol/L, about 1.5 is the day's food at the 30 % share (particle nitrogen 1.55 after the
  meal, 0.03 a day later); the rest is the films' own turnover. With the parameter's 2 % share the
  food's part is a fifteenth of that.
- Whether a real tank cycles a third of its nitrate every day is not known: no measurement of day and
  night nutrient swings in a tank was found, nor one of how fast the films on live rock turn over.
  Hobby test kits resolve 0.4 to 1.1 µmol/L nitrite, so 0.5 to 0.7 reads as nothing or a trace.
- Open: the films' turnover (stage 1 values) is the number behind it, and it has no source.

## At the completion of stage 2 (2026-12-06)

Measured on 2026-12-06 at commit df4b667 (branch `stage2-completion-design`), after the current
in three dimensions, xenia's stalks as paths, the shop frags, the plumes and format 8 were built.
Each run once. The machine was not recorded.

### The run-in gate with the dose test

**Passed**, no calibration needed
(`cargo test -p reef-core --release --test gates -- --ignored gate_run_in --nocapture`, 260 s
wall). The current is now computed once in three dimensions, so every surface meets other water
than before; the spec's re-fit rule asked for this run.

| | completion of stage 2 | Plan B2 (above) | stage 2, 2026-12-05 (top) | limit |
|---|---|---|---|---|
| Die-off peak, ammonia | not recorded | 0.73 µmol/L on day 1.7 | 0.74 on day 1.7 | |
| Die-off peak, nitrite | not recorded | 3.74 µmol/L on day 2.4 | 3.74 on day 2.4 | first week |
| Run in on | day 11.5 | day 11.5 | day 11.5 | day 22; 8 weeks |
| Ammonia 24 h after the dose of 1 mg/L | 2.17 µmol/L | 0.96 | 1.02 | below 3 |
| Nitrite 36 h after the dose | 0.79 µmol/L | 0.39 | 0.43 | below 1 |
| Nitrite's peak after the dose | 8.22 µmol/L | 9.78 | 9.72 | below a quarter of the dose |
| Strains alive at the end | 8 | 8 | 8 | |
| Wall time | 260 s | 15.5 min, three gates together | 827 s | |

The tank still runs in on the same day, but it works off the dose more slowly than before:
ammonia after 24 h is about twice the earlier value and nitrite after 36 h about twice, both
inside their limits, nitrite at 0.79 against 1.

### The plume's time

The plume of 50 colonies on the reference tank: 18 ms (budget 1 s, the design's section 4.5).

### What moved out of stage 2, and what is still to run

- The full hatch of both species is no longer part of stage 2 (the owner's decision of
  2026-12-06). It runs from the branch `stage2-hatch`; taking its stocks into the program is
  stage 3. Stage 2 is finished and released with the present stocks.
- The 100-day check ("The check: a grown xenia" above) is still to be run, with the present
  stocks.
- The "migration settled" gate on the reference tank (next section) has not yet been run.

## The completion of stage 2: the reference tank carried to format 8

Format 8 (`docs/superpowers/specs/2026-12-06-stage2-completion-design.md`, section 4.6): the
current in three dimensions, computed once, by `reef migrate` for a format 7 tank; a xenia's
stalks as straight upright paths over the same cells; the corals' feeding share 0.02 becomes 0.3
(a tank that holds another share keeps it); the plumes start at nothing and are worked out at
the end of the first tank day with living corals. The hatchery's side worlds have plumes off.

What the normal suites show (no run of a tank day):

- `reef_core::save`: a format 7 tank with a Pocillopora and a xenia of two stalks keeps every
  colony's cells and stalks, its inventory to 1e-12, passes `Corals::check` and steps 5 times with
  closed books; the feeding share 0.02 becomes 0.3, 0.1 and 0.3 stay; a migrated tank has a current
  and no plume.
- `crates/reef/tests/migrate.rs`: `reef migrate` through the program on a format 7 file written by
  the previous release (`crates/reef/tests/fixtures/tiny-v7.reef`, master at e361680), with its own
  parameters and no settle days: the notes name the upgrade and the feeding share, exit code 2
  ("not settled", as no day was run), and the output is format 8.

The "migration settled" gate on the reference tank, run once by the controller when stage 2's
simulation is complete (not run while it is built):

    reef migrate worlds/reference-seed7-stage2b.reef --out worlds/reference-seed7-format8.reef --threads 6

Record the table (ammonia, nitrite, nitrate, pH, strains, colonies before and after), phosphate
from `reef info` before and after, the program's verdict and exit code, its notes and the wall
time. The plume's bench (`cargo test -p reef-core --release long_plume_of_the_reference_tank_is_timed
-- --ignored --nocapture`, under 1,000 ms) is recorded with it.

**Run on 2026-12-07** at commit 04030b3, with `--threads 2` on the production server (2 cores):
verdict "settled: the tank recovered under the current rules", exit code 0, 2,845 s. Notes: file
format 7 upgraded to 8; stock of starter networks replaced by the program's (both species);
parameters replaced by the current defaults; 14 settle days run under the fast-forward rules,
not logged. The output was written to `~/closing-run/reference-seed7-format8.reef` on the
server, not into `worlds/`.

| | before | after |
|---|---|---|
| Ammonia, µmol/L | 0.05 | 0.04 |
| Nitrite, µmol/L | 0.13 | 0.48 |
| Nitrate, µmol/L | 0.11 | 3.27 |
| Phosphate, µmol/L (`reef info`) | 0.004 | 0.072 |
| pH | 8.01 | 8.00 |
| Living strains | 12 | 14 |
| Colonies | 0 | 0 |

The plume's bench on the same machine: 152 ms (budget 1,000 ms).

## The full hatch at the completion of stage 2

Run on 2026-12-06 and the night after on the branch `stage2-hatch` (the commit of
`docs/closing-hatch.md`), on a cloud machine with 4 threads, as that file says:

    tools/closing/hatch.sh        # 4 threads; everything it makes is in closing-run/

    reef migrate worlds/reference-seed7-stage2b.reef --out base.reef --settle-days 0
    place-frags base.reef check.reef 0:stock0 1:stock0 0:naive 1:naive
    reef run check.reef --days 10 --threads 4 --feed-share 0.3 --log log-01 --out c01.reef
    reef hatch --species <name> --generations 50 --population 32 --days 10 --seed 1 --threads 4 \
      --water c01.reef --water-log log-01 --out hatch-<name>

Both normal suites passed before the hatch and again with the new stocks built in: 910 tests (509 in
`reef-core`, 401 in `reef`), 2 min 23 s with the build. No constant had to be pinned again.

The water: the reference tank with four frags (the stocks of before this hatch and two naive ones), fed
2,274 mg a day, 10 tank days in 17 minutes (11 to 12 ms a step). At the end of day 134: ammonia 1.17,
nitrite 1.84, nitrate 58.88 µmol/L, pH 7.88, 13 strains. Nitrite was highest on day 128 (5.04) and
nitrate rose every day (0.18 on day 125). The hatchery took the mean of the last full day: ammonia 0.85,
nitrite 1.83, nitrate 54.8, phosphate 3.29 µmol/L (the hatch log's `conc`).

| | Pocillopora | Xenia |
|---|---|---|
| The hatchery's place: flow, noon light | 0.123 m/s, 294 | 0.051 m/s, 256 |
| Best, generation 1 → 50, mol C | 3.592e-2 → 4.387e-2 | 1.5542e-1 → 1.5980e-1 |
| Median, generation 1 → 50, mol C | 3.206e-2 → 4.380e-2 | 1.5382e-1 → 1.5963e-1 |
| The seeded network alone, mol C | 3.453e-2 | 1.5327e-1 |
| Alive in every generation | 32 of 32 | 32 of 32 |
| Polyps out, lit / dark: seeded | 0.94 / 0.95 | 0.94 / 0.95 |
| Polyps out, lit / dark: stock's best | 0.97 / 0.98 | 0.81 / 0.81 |
| Pulsing, lit / dark: seeded | | 0.063 / 0.063 |
| Pulsing, lit / dark: stock's best | | 0.020 / 0.011 |
| The log's verdict | kept all four | kept polyps out, left pulsing |
| Wall time, 4 threads | 3 h 6 min | 2 h 35 min |

- The best score rose in every generation of both species and was still rising at the end:
  Pocillopora by 22 %, xenia by 2.8 %.
- Xenia's best of the first generation (polyps out 0.51, the naive network's value) scored above the
  seeded network. Its polyps then came out further generation by generation (0.71 at 10, 0.80 at 30),
  and its pulsing fell from 0.028 to 0.020 lit and 0.011 dark. Why pulsing does not pay in this side
  world is not traced.
- The hatch ran once through and was not taken up from a stop. A first start was lost in the water's
  fifth day when the cloud machine was stopped; the water was made again from nothing and gave the same
  numbers day by day.
- Both stocks are built in (`crates/reef-core/species/<name>/stock.bin`); logs in
  `docs/hatch/<name>/hatch-log.jsonl`.

### The new stock against naive, fed, 10 tank days

    reef migrate worlds/reference-seed7-stage2b.reef --out base-newstock.reef --settle-days 0
    place-frags base-newstock.reef readout.reef 0:stock0 1:stock0 0:naive 1:naive
    reef run readout.reef --days 10 --threads 4 --feed-share 0.3 --log log-readout --out readout-end.reef
    python3 tools/coral_readout.py log-readout

The tank was carried over again with the program that holds the new stocks: `place-frags` takes a stock
from the tank's file, and the `base.reef` of the hatch script still held the stocks of before. (A first
run on `base.reef` gave the water's run again, figure for figure.) 16 minutes. Every colony alive, none
gained a cell, the books closed. Extension and pulsing are means over the last day's lit and dark hours;
the score is tissue plus reserve, from the placing to the end of day 10.

| | Place: flow, noon PAR mean | Polyps out, lit / dark | Pulsing, lit / dark | Score, mmol C | Reserve, mmol C | Skeleton, mmol |
|---|---|---|---|---|---|---|
| Pocillopora stock 0 | (326,47), 0.228 m/s, 67 | 0.98 / 0.98 | | 28.30 → 47.67 | 4.72 → 22.06 | 124.01 → 124.52 |
| Pocillopora naive | (309,78), 0.035 m/s, 26 | 0.50 / 0.50 | | 24.26 → 22.33 | 4.04 → 0.48 | 124.01 → 126.62 |
| Xenia stock 0 | (317,56), 0.142 m/s, 83 | 0.82 / 0.81 | 0.021 / 0.011 | 187.48 → 177.99 | 31.25 → 19.70 | |
| Xenia naive | (334,57), 0.116 m/s, 48 | 0.50 / 0.50 | 0.033 / 0.033 | 150.46 → 139.05 | 25.08 → 11.66 | |

- Both stocks behave in the tank as their best frag did in the hatchery.
- Pocillopora's stock gained 19.4 mmol C where the naive frag lost 1.9. Its skeleton grew by 0.51 mmol
  against the naive frag's 2.61: the score counts tissue and reserve, not skeleton.
- Both xenia frags lost reserve, the stock 11.6 and the naive 13.4 mmol C; the stock's frag is the
  larger from the placing (156 against 125 mmol C of tissue).
- The stock frags stand at the better places (more current and more light), and the places were not
  swapped, so the table does not separate the network from the place.
- The corals ate 3.3 to 3.5 mmol C a day (1.2 to 1.3 with the stocks of before) and fixed 4.2 to 5.5
  against 7.5 to 8.3 burnt. The water at the end of day 134: ammonia 1.39, nitrite 1.86, nitrate 62.60
  µmol/L, phosphate 3.1 to 3.8 µmol/L over the last day, pH 7.89, 13 strains.

## The closing runs (2026-12-07)

All at commit 04030b3 (the merge of pull request 8 to `master`), each once, on the production
server (2 cores, AMD EPYC-Genoa, 4 GiB) beside the live tank. Script and all output:
`~/closing-run` on the server. `master` has changed the simulation since (light on the rock's
front face, the rock's layout, larvae, xenia's spreading); these runs do not cover that.

### The stage gates

`cargo test -p reef-core --release --test gates -- --ignored --nocapture`, 3,139 s together.

| | 2026-12-07 | 2026-12-06 (df4b667) | limit |
|---|---|---|---|
| Die-off peak, ammonia | 0.65 µmol/L on day 1.8 | not recorded | |
| Die-off peak, nitrite | 3.54 µmol/L on day 2.5 | not recorded | first week |
| Ammonia and nitrite below detection from | day 6.5 | | |
| Run in on | day 11.5 | day 11.5 | day 22 |
| Ammonia 24 h after the dose of 1 mg/L | 2.17 µmol/L | 2.17 | below 3 |
| Nitrite 36 h after the dose | 0.79 µmol/L | 0.79 | below 1 |
| Nitrite's peak after the dose | 8.22 µmol/L, at 12 h | 8.22 | below a quarter of the dose |
| Strains alive at the end | 8 | 8 | |

- `gate_conservation_30_days`: passed, largest drift 1.659e-13, 8 strains alive.
- `gate_repeatable`: passed, 5 tank days give identical worlds, run twice and with 1 or 6 threads
  (1,604,521 bytes).

No rate was fitted.

### The 100-day check

`reef migrate worlds/reference-seed7-stage2b.reef --settle-days 0`, then
`place-frags place base.reef check.reef 0:stock0 1:stock0 0:naive 1:naive`, then ten times
`reef run --days 10 --threads 2 --log`. Plumes on. Fed the tank's own share, 0.02 of the living
corals' tissue carbon a day (the plan named 0.3). About 2,050 s a piece, 23 to 24 ms a step.

Where the frags stand (fine cells of 432 × 180):

| Colony | Frag | At | Current, m/s | Noon PAR on its faces, mean (max) |
|---|---|---|---|---|
| 1 | Pocillopora, stock 0 | (326, 47) | 0.228 | 67 (337) |
| 2 | Xenia, stock 0 | (334, 55) | 0.159 | 75 (289) |
| 3 | Pocillopora, naive | (315, 56) | 0.142 | 58 (310) |
| 4 | Xenia, naive | (336, 69) | 0.048 | 45 (256) |

Cells, and reserve in mmol C, at the end of every tenth day:

| Day | 1 cells | 1 reserve | 2 cells | 2 reserve | 3 cells | 3 reserve | 4 cells | 4 reserve |
|---|---|---|---|---|---|---|---|---|
| 1 | 104 | 4.70 | 39 | 4.30 | 104 | 4.27 | 39 | 4.02 |
| 10 | 104 | 4.64 | 39 | 3.70 | 104 | 0.23 | 39 | 1.10 |
| 20 | 109 | 4.18 | 39 | 3.80 | 109 | 0.26 | 39 | 0.02 |
| 30 | 109 | 4.03 | 39 | 4.94 | 109 | 0.27 | 39 | 0.06 |
| 40 | 114 | 4.50 | 39 | 6.53 | 109 | 0.32 | 39 | 0.10 |
| 50 | 119 | 5.28 | 39 | 7.33 | 114 | 0.39 | 39 | 0.11 |
| 60 | 119 | 5.70 | 39 | 7.60 | 114 | 0.40 | 39 | 0.11 |
| 70 | 124 | 6.77 | 39 | 7.87 | 119 | 0.42 | 39 | 0.11 |
| 80 | 129 | 8.05 | 42 | 8.00 | 119 | 0.46 | 36 | 0.07 |
| 90 | 129 | 8.30 | 42 | 7.87 | 119 | 0.47 | 33 | 0.08 |
| 100 | 134 | 8.67 | 42 | 8.02 | 124 | 0.49 | 30 | 0.05 |

At day 100: tissue 28.3, 26.1, 18.7 and 11.8 mmol C (from 23.7, 21.6, 23.6, 21.6); skeleton
162.7 mmol (colony 1) and 149.5 (colony 3) from 124.4; open by day 0.98, 0.82, 0.50, 0.50;
pulse 0.05 (colony 2, from 0.09) and 0.15 (colony 4, from 0.12); highest stress 0.12, 0.13,
0.07, 0.15. All four alive.

The water, least to largest over the tenth day of each piece, µmol/L:

| Day | Ammonia | Nitrite | Nitrate | Phosphate | pH |
|---|---|---|---|---|---|
| 10 | 0.06..0.10 | 0.60..1.21 | 2.64..4.81 | 0.095..0.232 | 7.96..8.00 |
| 20 | 0.04..0.10 | 0.41..0.91 | 4.52..5.82 | 0.073..0.196 | 7.97..8.01 |
| 30 | 0.04..0.10 | 0.34..0.75 | 4.87..6.31 | 0.072..0.196 | 7.96..8.01 |
| 40 | 0.04..0.10 | 0.29..0.65 | 5.49..7.20 | 0.079..0.217 | 7.97..8.01 |
| 50 | 0.03..0.10 | 0.28..0.59 | 5.28..6.93 | 0.071..0.202 | 7.96..8.01 |
| 60 | 0.04..0.10 | 0.26..0.57 | 5.82..7.75 | 0.089..0.237 | 7.96..8.01 |
| 70 | 0.04..0.10 | 0.26..0.55 | 5.40..7.24 | 0.075..0.215 | 7.96..8.01 |
| 80 | 0.04..0.10 | 0.25..0.52 | 5.34..8.02 | 0.085..0.256 | 7.96..8.01 |
| 90 | 0.03..0.11 | 0.26..0.53 | 5.40..7.41 | 0.081..0.232 | 7.96..8.01 |
| 100 | 0.03..0.11 | 0.26..0.52 | 5.04..7.01 | 0.078..0.226 | 7.96..8.01 |

In the first piece ammonia reached 0.14 µmol/L (fourth day) and nitrite 1.39 (seventh day). Saturation 3.05 to
3.39, alkalinity 2.497 to 2.512 eq/m³, 13 strains from day 1.

Events in the 100 days: 480 "coral attacked" in every piece (48 a tank day); "coral grew" six
times for colony 1 and four times for colony 3, five cells each; once for colony 2, three cells
(day 79); "coral shrank" three times for colony 4, three cells each; one strain born. No
creeping and no letting go.

Books, first and last of the 100 days, mol: carbon 1.5782716105786 and 1.5782716105744;
nitrogen 0.42331097232 and 0.42331097235; phosphorus 0.0078987305415 and 0.0078987305416;
calcium 3.98403529290 and 3.98403529289.

The whole tank's corals on the last days: fixed 4.12, burnt 4.07, eaten 0.63 mmol C a day.

What it means is in `docs/stage2-report.md`, section 3.
