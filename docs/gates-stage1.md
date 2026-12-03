# Stage 1 gates: recorded results

The gates are the checks that must pass before stage 2 is built (design, section 13). They
live in `crates/reef-core/tests/gates.rs` and are run with:

```
cargo test -p reef-core --release --test gates -- --ignored --nocapture --test-threads 1
```

## Status on 2026-12-03 (after the long runs)

| Gate | Status |
|---|---|
| Conservation over 30 tank days | **passed** (2026-12-03, cloud machine: largest drift 2.992e-13 against a limit of 1e-9, including a 20% water change on day 10; 7 strains alive at the end) |
| Ammonia, then nitrite, then nitrate over 60 tank days | **failed** (2026-12-03): ammonia rises without limit, see below |
| Repeatable (same seed twice; 1 and 6 threads) over 5 tank days | **passed** (2026-12-03, cloud machine: three runs gave byte-identical worlds of 3,404,582 bytes) |
| Speed, worst case (200 strains in every cell, 2 threads, at most 0.5 s per step) | **not settled**: mean 537 ms, worst 571 ms on a 4-core 2.3 GHz Xeon cloud machine, which is over the limit there; must be re-run on the reference machine |
| Speed, six-month warm-up within 24 hours on 6 threads | **passed on a slower machine** (2026-12-03, 4-core 2.3 GHz Xeon cloud machine, 6 threads requested: 15.70 ms per step on day 30 with 8 strains, so 6.8 hours for six months). The tank it timed does not cycle, so the figure will change once that is fixed |

Stage 1 has therefore **not** passed its gates: the cycle gate fails, and the worst-case
speed gate still has to be measured on the reference machine.

## The 60-day cycle run (failed)

Smallest tank, seed 11, default equipment. Concentrations in µmol/L:

| Day | Ammonia | Nitrite | Nitrate |
|---|---|---|---|
| 5 | 4.96 | 0.01 | 0.00 |
| 10 | 89.15 | 0.04 | 0.00 |
| 20 | 296.90 | 0.38 | 0.00 |
| 30 | 549.18 | 1.12 | 0.00 |
| 40 | 813.46 | 1.24 | 0.00 |
| 50 | 1080.06 | 1.23 | 0.00 |
| 59 | 1323.38 | 1.23 | 0.00 |

Ammonia climbs by about 27 µmol/L per day for the whole run and never peaks. Nitrite
levels off at 1.2 µmol/L around day 35. Nitrate stays at zero. Six of the seven seed
strains are alive at the end. So ammonia oxidation is far too weak to keep up with the
feed, and nitrite oxidation does not happen at all. The cause has not been investigated.

## What the shorter tests already show

These run in the normal test suite (148 tests, all passing):

- Matter is conserved over 1,000 steps on the smallest tank, to better than 1e-12 of the
  matter in and through the tank.
- 800 steps give byte-identical worlds on 1, 3 and 4 threads; a world saved and reloaded
  half-way continues identically.
- Every one of the 15 reactions balances carbon, nitrogen, phosphorus and oxygen, and
  3,000 random strain budgets do too.
- The carbonate chemistry matches PyCO2SYS on 36 reference cases.
- Three tank days after feeding, the seed strains have settled on rock and sand and
  ammonia has appeared in the water.

## Measurements so far

Machine: AMD Ryzen 5 7600 (6 cores). Reference tank (432 x 180 cells, 454.9 L), 7 seed strains.

| World | 1 thread | 2 threads | 6 threads |
|---|---|---|---|
| Step 0 (nothing settled yet) | 10.8 ms | 8.0 ms | 5.7 ms per step |
| After 2 tank days | 35.1 ms | 22.0 ms | 10.9 ms per step |

One step covers 10 s of tank time, so real time needs well under 1% of one core at this
stage. Two tank days took 176 s on 6 threads; at that rate six months would take about
4.5 hours, but the rate will change as strains multiply, which the warm-up gate measures.
Creating the reference tank takes about 14 s, almost all of it the flow field.
