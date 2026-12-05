# Stage 1 report

Written 2026-12-05. Every number here comes from a file named next to it. All long runs were
made on the development container (4 cores, Intel Xeon at 2.1 GHz, 15 GiB), mostly several at
once; timings are named as idle or loaded and are **to be confirmed on the owner's machine**.
The full tables are in `docs/gates-stage1.md`.

## 1. What stage 1 is and what was built

A reef tank without animals: water chemistry, light in 16 bands, live rock and sand, and eight
seed strains of microbes whose behaviour is steered by small evolving networks.

- **Core** (`crates/reef-core`): cells of 3 mm, steps of 10 s; the open water is one mixed
  pool; rock cells have a lit surface and a hidden inside (plan 5); matter is conserved.
- **Warm-up and tools** (`crates/reef`): `new`, `run`, `info`, `bench`, `migrate`, `layouts`,
  and `experiment strata | swing | succession`.
- **Server**: `reef serve` runs one tank at real pace, saves daily copies, streams frames to
  viewers, answers inspector questions and takes commands from the key holder.
- **Browser view**: the tank drawn from the simulated light spectrum, with quick readings,
  a lens, an inspector and controls.

## 2. Gates

On the new rock model, commit 5ef6887 (`docs/gates-stage1.md`, "After the rock got a surface
and an inside").

| Gate | Result | Limit |
|---|---|---|
| Run-in | passed: run in on day 10.8; 24 h after the dose ammonia 0.08, nitrite 0.23 µmol/L | ammonia below 3, nitrite below 1 |
| Conservation, 30 tank days | passed: drift 7.9e-14 | 1e-9 |
| Repeatable, 5 tank days | passed: identical with 1 or 6 threads | identical |
| Speed, six-month warm-up | passed: 24.5 ms per step, 10.6 hours for six tank months, machine idle | 24 hours |
| Speed, worst case | **failed**: mean 895 ms per step, machine idle | 500 ms |
| Serving 300 viewers on two cores | passed: nobody dropped, longest gap 10.0 s, 153 MiB | none dropped |
| Migration check, day-22 tank | settled | ammonia below 3, nitrite below 1 |
| Long tests | 4 of 4 and 8 of 8 passed | |
| Finding gate of plan 5 | **not yet measurable** (films on 2.2% of rock surfaces) | films on a tenth |

## 3. Findings

### Sorting by depth

Under the old rock model (one slot per rock cell) the matured tank had no oxygen-poor place
at all: the lowest mean oxygen of any depth bin on day 82 was 0.172 mol/m³, about 80% of
saturation (`experiments/stage1/strata-day82-noon.json`). Nitrate breathers had nowhere to
work, and nitrate could only accumulate. This was the reason for plan 5.

With a surface and an inside, 14 days after migration
(`experiments/stage1/plan5/strata-migrated-day96-noon.json`):

| Place | Slots | Oxygen (mol/m³) | Nitrate (µmol/L) | Below 10% saturation |
|---|---|---|---|---|
| Rock surface | 14,027 | 0.228 | 0.2 | 0% |
| Rock inside, all | 14,027 | 0.189 | 2.2 | 8% |
| Rock inside behind films | 308 | 0.0007 | 0.1 | 100% |
| Sand, 2 to 9 cells down | 1,776 | 0.052 to 0.065 | 2.9 to 5.7 | 58 to 67% |
| Sand, 10 and more down | 3,439 | 0.153 | 10.9 | 18% |

What it shows: oxygen-poor places now exist, behind films and in the upper sand. What it does
not show: sorting of the microbes. The only nitrate-breathing strain also breathes oxygen and
keeps 54% of its attached carbon on rock surfaces, 30% inside. The oxygen-breathing eaters and the light users
sit 54 to 64% on surfaces, the nitrifiers 32 to 38%. Films had regrown on 2.2% of the surfaces only, so the plan's
gate counts as not yet measurable. The deep sand being richer in oxygen than the upper sand
is unexpected and was not looked into.

### Day and night

| | Day 75 to 81, old model | Day 89 to 95, migrated |
|---|---|---|
| Oxygen swing (mol/m³) | 0.0070, steady | 0.0051 rising to 0.0102 |
| pH swing | 0.047, steady | 0.031 rising to 0.070 |
| Oxygen maximum in light, minimum in dark | 0 of 7 days | 0 of 7 days |

(`experiments/stage1/swing-day75-81.json`, `plan5/swing-day89-95.json`.) The oxygen swing is
about 2 to 5% of saturation. The maximum falls in the light (tank hour 14.6 before, 17.2 after migration) but the minimum
falls at tank hour 8.1 to 8.2, in the light too, on every day. The small fresh tanks of the
6 mm comparison have their pH minimum at the same hour; the tool counts their oxygen as
rightly timed, but that minimum sits at the edge of the day's window on a rising trend and
proves nothing. The timing of the minimum is therefore not understood. For comparison with kept reefs no source could be read (the
hosts were not reachable from this session); from a search summary only, a reef chemist
reports about 0.08 pH units in his own tank and hobbyists 0.2 to 0.6. The simulated swing is
at or below the low end, which fits a tank without corals and with little algae, but this is
not a checked comparison.

### Succession and film colours

Old model, days 0 to 82 (`experiments/stage1/succession-day0-82.json`): brown-pigmented
carbon led from day 0, green from day 39, red never. Migrated, days 82 to 96
(`plan5/succession-day82-96.json`): green leads throughout; after migration the grazers
fall to 45% (0.0109 to 0.0049 mol C), the light users dip until day 86 and then grow by 44% from
day 90 to 96, and nitrate falls from 19.2 to 0.75 µmol/L. Bik et al. 2019 could not be read
(host not reachable); from the abstract only: two tanks, three months, water and sediment,
succession replicable between tanks, several stable states. No comparison of groups or
timing was made. That is an open item.

### The twin test

Not carried out, by the owner's decision.

## 4. What failed or could not be shown

- **The worst-case speed gate fails** (895 ms against 500 ms), also after the insides were
  moved to a one-minute step (1451 ms before, measured on the loaded machine).
- **The finding gate of plan 5 could not be measured**, and criterion (c), nitrate breathers
  mostly inside, does not hold on the day it was read.
- **Evolution did nothing visible.** Four mutants in 96 days; non-seed strains hold 1 to 4% of
  the carbon; no strain died out.
- **The tank is not at rest when the runs end.** The migrated tank is in a bloom on day 96.
- **The day-night timing on the reference tank is not understood** (above).
- **No literature comparison was made** for succession or the daily swing.
- **Not run:** the dose test on the reference tank under plan 5; the migrated tank past day
  96; the twin test; any second seed.

## 5. Known deviations from a real tank

The full list is in `docs/gates-stage1.md`. In short: the run-in is short and its first rise
weak (run in on day 11, where real tanks take two to eight weeks); a sudden full feeding
ration leaves nitrite detectable and nitrate accumulates under feeding (measured on the old
model, not repeated); phosphate is high (4 to 12 µmol/L); pH runs low early; two rates are
fitted, not measured; the worst-case speed gate fails; the migrated tank strips its nitrate;
rock insides are computed once a minute, which may lower denitrification there by up to
about 13% (a reviewer's estimate, not measured).

What the view shows that the simulation does not compute (all in `docs/params-changelog.md`
under "Display"): the screen adapts half-way to the lamp's colour and brightens the picture
(exposure 2.2); colours outside the screen's range get white added; the cut face of rock and
the sand are lit like a front face; caves show the back pane lit by scattered light, while
the simulation gives sealed caves no light at all; rock carries a drawn texture; the
reflectances of rock, sand and back pane are assumed, not measured.

## 6. Cells of 6 mm against 3 mm

An experiment in a throwaway copy, nothing merged (`experiments/stage1/plan5/cell6mm.patch`;
setup and caveats in `docs/gates-stage1.md`).

| | 3 mm | 6 mm |
|---|---|---|
| Run-in gate: run in on | day 10.8 | day 11.2 |
| Dose test, 24 h: ammonia, nitrite (µmol/L) | 0.08, 0.23 | 0.08, 0.17 |
| Small tank, day 22.5: nitrate (µmol/L) | 104.2 | 81.7 |
| living carbon (mol) | 0.0181 | 0.0199 |
| rock insides below 10% oxygen saturation | 20% | 26% |
| daily oxygen swing (mol/m³) | 0.0032 | 0.0039 |
| daily pH swing | 0.017 | 0.022 |
| Step time, fresh reference tank, 2 threads, idle | 34.7 ms | 7.8 ms |
| Worst case gate, idle | 895 ms, failed | 223 ms, passed |
| Six-month warm-up gate, 6 threads on 4 cores, idle | 24.5 ms per step, 10.6 hours | 6.5 ms per step, 2.8 hours |

The run-in behaves the same. The step is 4.0 to 4.4 times faster and the worst-case gate
passes. The coarser tank keeps a fifth less nitrate, a tenth more living carbon and swings a
fifth to a third more over the day. With one seed, one small tank and rates fitted at 3 mm
this says that 6 mm is workable, not that it is equivalent.

## 7. Limits of the evidence

One reference tank, one seed, one layout; one small tank for the gates. 96 tank days at most,
14 of them on the current rules. The matured tank lived 82 days under the old rock model and
was carried over, not run again. No animals, no feeding in the long runs. All timing from one
shared cloud machine. The page code of the view's later tasks is largely untested, by the
owner's decision. The numbers in this report were checked against their files by a second
agent; the runs themselves were made once.

## 8. What stage 2 should take from this

- **Nutrients:** the unfed migrated tank goes to nitrate 0.75 µmol/L with phosphate at 4.3;
  fed tanks under the old model went the other way (nitrate to 440). Corals will meet one
  extreme or the other until feeding, export and the nitrate breathers are in balance.
- **pH:** daily readings 7.98 to 8.06, with a daily swing of at most 0.07. Low for calcification; stage 2 needs
  the saturation state, not pH alone.
- **Light:** sealed caves get none in the simulation; the owner left this for stage 2's
  design round, with the depth of the picture.
- **Cell size:** the 6 mm numbers above go into the design round's question on one grid or
  two (environment at 6 mm, corals and animals at 3 mm, the owner's leaning).
- **Speed:** ordinary running is 35 to 57 ms per step on two threads here; only the
  artificial worst case is over its limit.
- **The tank to start from** is `worlds/reference-seed7-migrated-day96.reef`, and it is not
  at rest.
