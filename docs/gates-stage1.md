# Stage 1 gates: recorded results

The gates are the checks that must pass before stage 2 is built (design, section 13). They
live in `crates/reef-core/tests/gates.rs` and are run with:

```
cargo test -p reef-core --release --test gates -- --ignored --nocapture --test-threads 1
```

The `reef` crate's long tests (whole tank days, fast forwards, a real migration settle) are ignored in its normal suite; run them with `cargo test -p reef --release -- --ignored`, once after a change to the simulation is fully implemented, not per task (add `--skip two_cores` to leave out the two-core soak, which is ignored too and keeps its own command in `crates/reef/tests/serve.rs`). The `reef-core` crate's long tests (multi-hour and multi-day runs, the largest tanks) are ignored in its normal suite too, and each is named `long_…`; run them, without the gates and the run-in probe, with `cargo test -p reef-core --release -- --ignored long_`, on the same occasion.

## Status on 2026-12-03

All five gates pass. Machine: AMD Ryzen AI 7 350 (16 threads), the owner's machine.

| Gate | Result | Limit |
|---|---|---|
| Run-in (`gate_run_in`) | **passed**: below detection from day 6.3, run in on day 11.3; 24 h after a dose of 1 mg/L ammonia 0.86 µmol/L, nitrite 0.56 µmol/L after 36 h | ammonia below 3, nitrite below 1 µmol/L; within 8 weeks |
| Conservation over 30 tank days | **passed**: largest drift 4.286e-14, with a 20% water change on day 10; 8 strains alive | 1e-9 |
| Repeatable over 5 tank days | **passed**: byte-identical worlds (3,553,706 bytes), run twice and with 1 or 6 threads | identical |
| Speed, six-month warm-up, 6 threads | **passed**: 8.70 ms per step on day 30 with 8 strains, so 3.8 hours for six tank months | 24 hours |
| Speed, worst case, 2 threads | **passed**: mean 428 ms, worst 451 ms per step with 200 strains in every cell; real time needs 4.3% of the two threads | mean 0.5 s |

The run-in, conservation and repeatability gates ran while other work used the machine;
their results do not depend on timing. The timed parts of both speed gates ran on an
otherwise idle machine. The worst case was measured here, not on the two-core server the
design assumes; it is within 15% of its limit.

One change to the step was made after these runs (the open-water inputs of a strain's
network moved into one function shared with the inspector). A hash of the world after 400
steps is the same before and after, so the results carry over.

## Migration check on the reference tank

Run once on 2026-12-03 with the build of commit 4657287:

```
reef migrate worlds/reference-seed7-run-in-day22.reef --out <file> --threads 3
```

Verdict: **settled** (exit code 0). The tank was read from format 2, its parameters were
replaced by the current defaults (the same values it was made with), and it ran 14 settling
days with the weekly 10% water change.

| | Before (day 22) | After (day 36) | Limit for "settled" |
|---|---|---|---|
| Ammonia, µmol/L | 0.04 | 0.14 | below 3 over the last two days |
| Nitrite, µmol/L | 0.12 | 0.43 | below 1 over the last two days |
| Nitrate, µmol/L | 27.26 | 26.02 | |
| pH | 8.06 | 7.99 | |
| Living strains | 8 | 9 | at least 1 |

Ammonia and nitrite both stand higher after the 14 days than before, though well inside
the limits; why was not looked into. The run took about 54 minutes on 3 threads of a
4-core cloud machine (Intel Xeon, 2.30 GHz) that was also compiling; that time says nothing
about the owner's machine. The result does not depend on timing or on the thread count.

## What the run-in gate checks

The gate replaced the 60-day feeding gate (`gate_cycle_sequence`), which had failed. It
follows the way a reef tank is actually started: live rock and prepared seawater, nothing
fed and nothing dosed, the weekly 10% water change. Smallest tank, seed 11.

1. Dead material on the rock gives a first rise of nitrite within the first week.
2. Ammonia and nitrite then stay below what a hobby test kit detects (3 and 1 µmol/L) for
   five days. That day is "run in"; it must come within 8 weeks.
3. On day 22 a dose of 1 mg/L ammonia (0.055 mol/m³) is added. Ammonia must be below
   detection after 24 hours and nitrite after 36 hours, nitrite must not pile up above a
   quarter of the dose, both must be clear after 48 hours, and nitrate must have risen.

Measured, µmol/L:

| Day | Ammonia | Nitrite | Nitrate |
|---|---|---|---|
| 0 | 0.00 | 0.00 | 16.00 |
| 2 | 0.46 | 2.46 | 31.03 |
| 6 | 0.38 | 1.05 | 58.54 |
| 10 | 0.16 | 0.48 | 63.44 |
| 14 | 0.07 | 0.22 | 60.47 |
| 20 | 0.05 | 0.15 | 38.53 |

| Hours after the dose | Ammonia | Nitrite | Nitrate |
|---|---|---|---|
| 0 | 55.07 | 0.20 | 25.33 |
| 6 | 33.35 | 5.69 | 40.62 |
| 12 | 12.34 | 7.04 | 57.03 |
| 24 | 0.86 | 2.17 | 68.13 |
| 30 | 0.24 | 1.04 | 70.64 |
| 36 | 0.10 | 0.56 | 69.36 |

## The reference tank

The reference tank (432 x 180 cells, 454.9 L gross, 338.6 L of open water, seed 7) was run
through the same run-in once with the probe (`runin_probe`, `REF=1 SEED=7 DAYS=22`):
ammonia peaked at 0.4 and nitrite at 2.6 µmol/L; on day 22 they stood at 0.1 and 0.2.
After the dose: ammonia 0.5 after 24 hours; nitrite 1.7 after 24, 0.7 after 30 and 0.4
after 36 hours. About 5% of the nitrifiers live in the sand.

`worlds/reference-seed7-run-in-day22.reef` is that tank after 22 days, made with
`reef new` and `reef run`, as the starting point for later stages: ammonia 0.04, nitrite
0.12, nitrate 27.3, phosphate 10.1 µmol/L, pH 8.06, 24.8 °C, all 8 seed strains alive.

## What made the run-in pass

The first attempts failed: a dose took far longer than a day, whatever the nitrifiers'
rates. Water met rock and sand only through flat cell faces, which capped the removal of
ammonia at about 2.9 per day. The fix is in the physics, not in the rates alone
(`docs/params-changelog.md` has every value and its source):

- Rock and sand surfaces are several times their outline (`surface_rock` 3.0,
  `surface_sand` 3.5), and water moves through the pores (`flush_rock` 3.0,
  `flush_sand` 3.5). The sand values and its porosity (0.42) are measured on reef sand
  (Rasheed et al. 2004).
- Nitrifier rates: ammonia oxidisers 24 per day, nitrite oxidisers 150 per day.
- Live rock starts with less film and with dead material (100 mol C per m³ of rock), and
  microbes die at 0.02 per day.

## After the rock got a surface and an inside (plan 5)

Everything in this section was run on 2026-12-04 and 2026-12-05 on the development container
(4 cores, Intel Xeon at 2.1 GHz, 15 GiB), with several long runs sharing the machine unless a
line says otherwise. Run times are therefore not measurements; all of it is to be confirmed
on the owner's machine. Code: commit 5ef6887 (file format 3, the insides' minute included),
unless a line names the older code.

### The five gates again

| Gate | Result on the new rock model | Limit |
|---|---|---|
| Run-in (`gate_run_in`) | **passed**: die-off peaks ammonia 0.82 (day 1.4) and nitrite 4.11 µmol/L (day 1.8); below detection from day 5.8, run in on day 10.8; 24 h after the dose ammonia 0.08 and nitrite 0.23 µmol/L, nitrite 0.12 after 36 h; 8 strains | ammonia below 3, nitrite below 1 µmol/L; within 8 weeks |
| Conservation over 30 tank days | **passed**: largest drift 7.850e-14; 8 strains alive | 1e-9 |
| Repeatable over 5 tank days | **passed**: byte-identical worlds (4,649,174 bytes), run twice and with 1 or 6 threads | identical |
| Speed, six-month warm-up, 6 threads | **passed**: 24.50 ms per step on day 30 with 8 strains, machine otherwise idle, so 10.6 hours for six tank months (the old code, on the loaded machine: 41.18 ms) | 24 hours |
| Speed, worst case, 2 threads | **failed**: mean 895 ms, worst 1479 ms per step over 400 steps, machine otherwise idle (load 0.3). Before the insides' minute, on the loaded machine: mean 1451 ms, worst 1789 ms | mean 0.5 s |

The dose is cleared much faster than under the old model (nitrite 0.23 µmol/L after 24 hours
against 2.17). The old known deviation "nitrite after a dose takes about 32 hours" no longer
holds on the smallest tank; the gate's check at 36 hours was left as it is.

The worst-case gate fails and is recorded as a known deviation; the owner decided on
2026-12-04 not to optimise further for it. It is an artificial case (200 strains in every
slot). Ordinary running is far from the limit: the fresh reference tank takes 35 ms and the
migrated day-96 tank 57 ms per step on 2 threads (`reef bench`, 100 steps at noon, machine
idle). On the owner's machine the old model's worst case was 428 ms; this container ran the
old model's warm-up at 41 ms per step where the owner's machine took 8.7, so the two are not
comparable and the gate must be run there.

### Migration check on the day-22 tank

`reef migrate worlds/reference-seed7-run-in-day22.reef` with 14 settle days, 1 thread, commit
5ef6887: verdict **settled**, exit 0.

| | Before (day 22) | After 14 settle days |
|---|---|---|
| Ammonia, µmol/L | 0.04 | 0.05 |
| Nitrite, µmol/L | 0.12 | 0.12 |
| Nitrate, µmol/L | 27.26 | 4.14 |
| pH | 8.06 | 8.04 |
| Living strains | 8 | 8 |

Nitrate falls to a sixth during the settling. The settle days are not logged, so the cause
was not measured here; on the day-82 tank the same fall went with regrowth of the light users.

### Serving on two cores

`two_cores_three_hundred_viewers` (`crates/reef/tests/serve.rs`), server and the 300 viewers
together on 2 of the container's 4 cores, machine otherwise idle, 600 s, on a format 3 tank:
**passed**. No viewer dropped; longest gap between frames 10.0 s at any viewer; fewest frames
59 at one viewer (59 steps advanced); server memory 153 MiB at its peak; 7,795 bytes of text
and 248 bytes of pictures per viewer per minute. The soak ran in the tank's night (lamp off),
so no light picture was sent during it. The CPU use is not the server's alone and was not
separated.

### Long tests

`cargo test -p reef-core --release -- --ignored long_`: 4 passed (256 s).
`cargo test -p reef --release -- --ignored --skip two_cores`: 8 passed, among them the two
browser tests and the migration with settling.

### Cells of 6 mm against 3 mm (an experiment, nothing merged)

For the stage 2 design round. The 6 mm build is a patch on commit 5ef6887
(`experiments/stage1/plan5/cell6mm.patch`), never merged: the layout is made at 3 mm and
merged 2 by 2, the scatter reach and the grazers' reach are halved in cells, live rock's
starting film is spread to keep its amount. Not adjusted: the sand's flushed layer (one cell,
so 6 mm), the lit top sand cell (twice the volume), a mutant's starting carbon (4 times) and
every fitted rate. Same tank volume (454.9 L reference; living carbon at the start 0.8% lower).

| | 3 mm | 6 mm |
|---|---|---|
| Reference tank: rock and sand cells, slots | 19,586; 33,613 | 4,902; 8,410 |
| Run-in gate, smallest tank: below detection from | day 5.8 | day 6.2 |
| run in on | day 10.8 | day 11.2 |
| 24 h after the dose: ammonia, nitrite (µmol/L) | 0.08, 0.23 | 0.08, 0.17 |
| nitrite 36 h after the dose | 0.12 | 0.12 |
| die-off peaks: ammonia, nitrite | 0.82, 4.11 | 0.78, 4.43 |
| Small tank (45 cm, seed 11), day 22.5 at noon: nitrate (µmol/L) | 104.2 | 81.7 |
| phosphate (µmol/L) | 11.9 | 11.4 |
| living carbon (mol) | 0.0181 | 0.0199 |
| rock insides below 10% oxygen saturation | 20% | 26% |
| rock surfaces with films | 55 of 4,857 (1.1%) | 5 of 1,216 (0.4%) |
| nitrate breathers' carbon on surface, inside | 67%, 32% | 60%, 39% |
| daily oxygen swing, days 15 to 21 (mol/m³) | 0.0032 | 0.0039 |
| daily pH swing, days 15 to 21 | 0.017 | 0.022 |
| Step time, fresh reference tank at noon, 2 threads, idle | 34.7 ms | 7.8 ms |
| Worst case gate, 2 threads, idle | 895 ms, failed | 223 ms, passed |
| Six-month warm-up gate, 6 threads on 4 cores, idle | 24.5 ms per step, 10.6 hours | 6.5 ms per step, 2.8 hours |

What it shows: the run-in and the dose test come out nearly the same; the step is 4.0 to 4.4
times faster. What differs: 6 mm ends with about a fifth less nitrate, a tenth more living
carbon, more oxygen-poor rock and a day-night swing a fifth to a third larger. One seed, one
small tank, 22.5 days, fitted values not re-fitted for 6 mm: enough to say the coarser grid
is not obviously wrong, not enough to say it is equivalent.

### The reference tank, migrated

`worlds/reference-seed7-matured-day82.reef` (82 days under the old rock model) was carried
over with `reef migrate`, no settle days, and then run 14 days with the log on (weekly 10%
water change, no feeding). The result is `worlds/reference-seed7-migrated-day96.reef`. The
old tanks stay where they are.

- **Migration verdict:** readings before and after identical (ammonia 0.18, nitrite 0.51,
  nitrate 15.89 µmol/L, 11 strains). The tool prints "NOT SETTLED", as it must with no settle
  days. On day 0 all rock biomass sits inside and the surfaces are clean.
- **Recovery** (limit: ammonia at most 0.36 and nitrite at most 1.02 µmol/L on the last day):
  recovered, no extension needed.

| Tank day | Ammonia | Nitrite | Nitrate (µmol/L) | pH |
|---|---|---|---|---|
| 82 (before) | 0.18 | 0.51 | 15.89 | 8.01 |
| 83 | 0.24 | 1.05 | 16.28 | 7.99 |
| 84 | 0.14 | 1.90 | 16.74 | 7.98 |
| 86 | 0.10 | 1.35 | 18.47 | 7.98 |
| 88 | 0.08 | 0.66 | 19.22 | 7.99 |
| 90 | 0.07 | 0.38 | 17.88 | 8.00 |
| 92 | 0.06 | 0.24 | 14.14 | 8.01 |
| 94 | 0.05 | 0.16 | 7.78 | 8.04 |
| 96 | 0.04 | 0.07 | 0.75 | 8.06 |

- **The tank is not at rest on day 96.** From day 90 the light users regrow on the rock
  surfaces (their carbon rises from 0.073 to 0.105 mol in six days), nitrate falls by 1.5 to 3.8
  µmol/L a day and reaches 0.75, the daily pH swing grows from 0.035 to 0.070 and the oxygen
  swing by 1.8 times. Phosphate stays at 4.3 µmol/L, so nitrogen runs out first. What the tank
  does once nitrate is used up has not been run.
- **Run time:** 84 to 108 ms per step on 2 threads on the loaded machine (about 12 to 16
  minutes per tank day); the old model took 134 ms per step on this tank.

### The finding gate: not yet measurable

Measured by `strata` at tank noon of day 96 (`experiments/stage1/plan5/strata-migrated-day96-noon.json`).
Films (at least 20 mol C per m³ of the cell's pore water) are back on 308 of 14,027 rock
surfaces, 2.2%. The rule set before the run: below a tenth, the gate is "not yet measurable"
and is not called passed. The single criteria, for the record:

| | Criterion | Measured | |
|---|---|---|---|
| (a) | insides behind films below 10% oxygen saturation: at least 0.70 | 1.00 (308 slots) | holds |
| (b) | rock surface mean oxygen at least 0.10 mol/m³ | 0.228 | holds |
| (c) | at least half of the nitrate breathers' attached carbon in rock insides plus sand 3 cells or deeper | 30% inside, under 1% in deep sand; 54% on rock surfaces | does not hold |
| (d) | nitrate behind films below half the open water's | 0.1 against 0.64 µmol/L at that moment | holds |
| (e) | open-water nitrate below 15.9 µmol/L | 0.64 | holds |

Besides: 8% of all rock insides are below 10% saturation (expected 0.2 to 0.5); in the sand
2 to 9 cells down it is 58 to 67%. On (c): the one strain that breathes nitrate also breathes
oxygen and lives mostly where oxygen is, so the criterion asks more than this strain shows.
On (e): nitrate fell because the light users took it up, not because of denitrification
shown; (e) holding says little about the finding. Recorded as a known deviation below.

### Before and after

Day 82 under the old model against day 96 migrated; strata at tank noon, the other readings as marked.

| | Day 82, old model | Day 96, migrated |
|---|---|---|
| Ammonia, nitrite, nitrate (µmol/L) | 0.14, 0.74, 17.41 | 0.04, 0.07, 0.75 (day 96.0) |
| Phosphate (µmol/L) | 5.8 | 4.3 |
| Living carbon (mol) | 0.132 | 0.172 (day 96.0) |
| Oxygen in rock and sand, lowest mean of any depth bin (mol/m³) | 0.172 | 0.0007 behind films; 0.052 in sand 3 to 4 down |
| Slots below 10% oxygen saturation | not reported; no bin mean below 0.17 | 8% of rock insides, 58 to 67% of sand 2 to 9 down |
| Daily oxygen swing, mean of 7 days (mol/m³) | 0.0070, steady | 0.0074, rising from 0.0051 to 0.0102 |
| Daily pH swing, mean of 7 days | 0.047, steady | 0.048, rising from 0.031 to 0.070 |
| Oxygen maximum in the light and minimum in the dark | 0 of 7 days | 0 of 7 days (the minimum falls in the light, at tank hour 8.2; before at 8.1) |
| Non-seed strains | 3 of 11 | 4 of 12 (1 born on day 94), 1% of the carbon |

## Known deviations from a real tank

These are recorded, not fixed. The owner decided on 2026-12-03 to stop tuning here.

- **Nitrite after a dose takes about 32 hours, not one day.** The gate checks nitrite at
  36 hours for that reason. On the reference tank it is 0.7 µmol/L after 30 hours.
  (Old rock model. Under plan 5 the smallest tank clears the dose within 24 hours; the
  reference tank's dose test was not repeated.)
- **The first rise is weak and the run-in is short.** Ammonia is never detectable and
  nitrite reaches 2.7 µmol/L; the tank counts as run in on day 11, where real tanks with
  live rock take two to eight weeks.
- **A sudden full feeding ration leaves nitrite detectable.** Fed twice a day from day 20,
  the smallest tank holds ammonia at 2.3 and nitrite at 3.1 to 3.2 µmol/L (about
  0.15 mg/L) for 30 days. Toonen and Wee (2005) found both undetectable under a comparable
  load. Nitrifiers grow slowly here, by 1 to 2% a day.
- **Nitrate accumulates under feeding.** About three quarters of the nitrogen fed ends up
  as nitrate (to 440 µmol/L in 30 days), where Toonen and Wee found it level. Carbon
  dosing and a refugium are deferred.
- **Phosphate is high after the run-in:** 10 µmol/L (about 1 mg/L) on the reference tank,
  against less than 0.1 mg/L in a kept reef. Not investigated.
- **Two values are fitted or assumed, not measured:** the nitrite oxidisers' rate (150 per
  day) and the flushing of rock (3.0). Li et al. (2017) suggest the inside of live rock is
  poorly flushed.
- **pH runs low early:** 7.9 to 8.0 in the first two weeks of the reference tank, 8.06 on
  day 22, against 8.1 to 8.4 in a kept reef.
- **Film density at the grazing refuge** is still an open point from before.
- **The worst-case speed gate fails under plan 5:** mean 895 ms per step against 500 ms
  on the development container, 200 strains in every slot. Not optimised further by the
  owner's decision; to be measured on the owner's machine.
- **The finding gate of plan 5 is not yet measurable:** 14 days after migration films cover
  2.2% of the rock surfaces. Behind those the inside is without oxygen and nearly without
  nitrate, as intended; but the nitrate breathers, which also breathe oxygen, sit mostly on
  the surfaces (54%), and only 8% of all rock insides are oxygen-poor (expected 20 to 50%).
- **The migrated tank blooms and strips nitrate:** from 19 to 0.75 µmol/L in a week while
  phosphate stays at 4.3 µmol/L. Whether it then stays nitrogen-limited was not run.
- **Rock insides are computed once a minute** (`INSIDE_EVERY`), which leaves more residual
  oxygen in dense insides and may lower denitrification there by up to about 13% (estimated
  by a reviewer, not measured).
- **The evidence is thin:** one seed per tank, two layouts, no animals.

## What the shorter tests already show

These run in the normal test suite:

- Matter is conserved over 1,000 steps on the smallest tank, to better than 1e-12 of the
  matter in and through the tank.
- 800 steps give byte-identical worlds on 1, 3 and 4 threads; a world saved and reloaded
  half-way continues identically.
- Every one of the 15 reactions balances carbon, nitrogen, phosphorus and oxygen, and
  20,000 random strain budgets do too.
- The carbonate chemistry matches PyCO2SYS on 36 reference cases.

## The view

Measured on 2026-12-04 in the browser test (`cargo test -p reef --release --test client --
--ignored --nocapture`, the lines starting `measured`), headless Chromium on the development
container (4 cores, Intel Xeon at 2.1 GHz, no graphics card), the page and the server on the
same machine, the reference tank a few steps old at the tank's noon. **To be confirmed on the
owner's machine.**

| Window | First picture after opening the page | Scene rebuilt after a new light picture | One redraw |
|---|---|---|---|
| 1920 × 1080 at device pixel ratio 2 | 229 ms | 55 ms | under 0.1 ms |
| 3840 × 2160 at device pixel ratio 1 | 246 ms | 72 ms | under 0.1 ms |

- "First picture": from opening the page until the status line is empty (hello, a frame, films
  and light have come and the tank is drawn). Over a real network the download of the pictures
  comes on top.
- "Scene rebuilt": `Scene.update` for the whole tank (864 × 360 art pixels); it does not
  depend on the window. It runs once per light or films picture, not per frame of the screen.
- "One redraw": the time of the canvas calls of one repaint (`View.paint`). The browser does
  the copying to the screen after the call returns, so this is a lower bound, not the cost per
  frame of the screen.
- Not measured: bytes received per minute in live mode. The test's clock stands still, so no
  live stream of frames runs in it; this needs a tank on live pace.
