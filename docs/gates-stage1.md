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

## Known deviations from a real tank

These are recorded, not fixed. The owner decided on 2026-12-03 to stop tuning here.

- **Nitrite after a dose takes about 32 hours, not one day.** The gate checks nitrite at
  36 hours for that reason. On the reference tank it is 0.7 µmol/L after 30 hours.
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
