# Stage 2 report

Written 2026-12-07. Every number here comes from a file named next to it; the full tables are in
`docs/gates-stage2.md`, section "The closing runs". All closing runs were made once, on
2026-12-07, at commit 04030b3 (the merge of pull request 8 to `master`), on the production
server (2 cores, AMD EPYC-Genoa, 4 GiB) while it also served the live tank. Timings are for that
machine, loaded.

**The commit that was measured is not today's `master`.** Since 04030b3 `master` gained, among
other things, light on the rock's front face by traced rays, a new layout of the rock, larvae
that settle on either layer, and xenia stalks that start away from crowding. None of these was
in the runs below.

## 1. What stage 2 is and what was built

Stage 1's tank with corals in it: *Pocillopora damicornis* (stony, branching) and pulsing xenia
(soft, stalked), each a colony of patches whose behaviour is steered by a small network taken
from a hatched stock.

- **Core**: cells of 6 mm in three layers (front water, rock, back water) with a sand bed in
  front; the current computed once in three dimensions; light in caves and moonlight by the lunar
  day; corals that fix, feed, calcify, extend, pulse, grow, shrink and attack; plumes of what a
  colony takes from and gives to the water around it; file format 8.
- **Hatchery**: `reef hatch` breeds a species' starter networks in side worlds under a tank's
  logged water. The program carries the stocks of the first full hatch (2026-12-06).
- **Server and page**: a shop that sets frags where the server judges they fit, an inspector for
  a colony, layers over the tank (light, current, microbes by kind, coral reserve and stress), a
  lamp held by hand, a resting view, panels of labels and values.

## 2. Gates

| Gate | Result | Limit |
|---|---|---|
| Run-in | passed: run in on day 11.5; die-off peaks ammonia 0.65 µmol/L on day 1.8, nitrite 3.54 on day 2.5 | day 22 |
| Dose of 1 mg/L ammonia | passed: ammonia 2.17 µmol/L after 24 h, nitrite 0.79 after 36 h, nitrite's peak 8.22 | below 3; below 1; below a quarter of the dose |
| Conservation, 30 tank days | passed: largest drift 1.659e-13, 8 strains alive | 1e-9 |
| Repeatable | passed: 5 tank days give identical worlds, run twice and with 1 or 6 threads | identical |
| Plume of 50 colonies | 152 ms | 1,000 ms |
| Migration settled (reference tank, format 7 to 8) | passed: "the tank recovered under the current rules", exit 0 | the program's verdict |
| Normal suites | passed at 449e928, the branch's tip before the merge, with the four browser tests | |

The run-in day and the three dose figures are the same as on 2026-12-06 (commit df4b667), so
the nitrifiers' rates were not fitted again. The three stage gates took 3,139 s together.

The migration gate (`~/closing-run/migrate.txt`, 2,845 s):

| | before | after 14 settle days |
|---|---|---|
| Ammonia, µmol/L | 0.05 | 0.04 |
| Nitrite, µmol/L | 0.13 | 0.48 |
| Nitrate, µmol/L | 0.11 | 3.27 |
| Phosphate, µmol/L | 0.004 | 0.072 |
| pH | 8.01 | 8.00 |
| Living strains | 12 | 14 |

Nitrate and phosphate stand higher after the upgrade than before. The program judged the tank
settled; the 100 days that follow show where the water comes to rest.

## 3. The 100-day check

The reference tank carried to format 8 without settle days, four frags set on the top of the
right rock with `tools/place-frags`: one from the hatched stock and one with the naive network
of each species. Ten pieces of ten tank days (`reef run --days 10 --threads 2`), plumes on,
read with `tools/coral_readout.py`. About 34 minutes a piece, 23 to 24 ms a step.

**Deviation from the plan:** the plan names a feeding share of 0.3. The run used the tank's own
share, 0.02 of the living corals' tissue carbon a day, which is what a tank made by the program
is fed today.

| Frag | Cells, day 0 → 100 | Tissue, mmol C | Reserve, mmol C | Skeleton, mmol | Open by day | Stress, highest |
|---|---|---|---|---|---|---|
| Pocillopora, hatched | 104 → 134 | 23.7 → 28.3 | 4.70 → 8.67 | 124.4 → 162.7 | 0.98 | 0.12 |
| Xenia, hatched | 39 → 42 | 21.6 → 26.1 | 4.30 → 8.02 | none | 0.82 | 0.13 |
| Pocillopora, naive | 104 → 124 | 23.6 → 18.7 | 4.27 → 0.49 | 124.4 → 149.5 | 0.50 | 0.07 |
| Xenia, naive | 39 → 30 | 21.6 → 11.8 | 4.02 → 0.05 | none | 0.50 | 0.15 |

Against the plan's conditions:

- **Both species alive and larger than set: met by the hatched frags.** The Pocillopora grew six
  times by five cells and laid about 0.38 mmol of skeleton a day throughout. The xenia grew
  once, by three cells on day 79; from the size of the step this is one new stalk, which was not
  checked in the tank file.
- **Books closed: met.** Carbon 1.5782716106 mol at the start and the end, the largest
  difference within a piece 1e-11 mol; nitrogen, phosphorus and calcium likewise.
- **Ammonia and nitrite: low, nitrite above 1 µmol/L for some days.** Ammonia at most
  0.14 µmol/L. Nitrite rose to 1.39 µmol/L in the first week after the frags were set (above 1 at
  its daily peak from the fifth day to the tenth, below 1 by the twentieth) and fell to 0.26 to 0.52 from day 70. The run-in gate's own bounds were
  not applied to this run by a test; the figures are given as read. Nitrate came to rest at 5 to 8 µmol/L, phosphate at 0.08 to 0.26, pH 7.96 to 8.01,
  13 strains.
- **Xenia holds less than half of the rock's free surface: met**, it holds 42 cells.
- **Creeping and letting go: not seen.** The hatched xenia gained one stalk in 100 days and was
  never short of reserve, so it had no cause for either. The naive xenia gave up stalks three
  times (three cells each), which is shrinking, not letting go.

What else the run shows:

- The hatched xenia lost reserve for the first ten days (4.30 to 3.70 mmol C), then gained. A
  frag of 15 mm pays for itself in this light; the first hatch's finding that a 5 cm frag could
  not is answered by the shorter frag.
- The hatched xenia pulses weakly: 0.09 at the start, 0.05 at the end. The naive one stays at
  0.12 to 0.15.
- The log holds 48 "coral attacked" events a tank day, every day. The four frags stand next to
  each other, so they sting each other steadily. Which colony attacks which was not read; part
  of the naive frags' decline may be this and not their networks.
- A naive network keeps its coral half open and spends its reserve within ten days; the naive
  Pocillopora still lays skeleton while its tissue shrinks.
- **Pocillopora's catch and the particles: not measured.** Particles in the open water range
  from 0.14 to 3.6 µmol C/L over a day with the corals and from 0.01 to 3.8 on the day they were
  set; no run without corals was made beside it, so nothing is said about the catch.

## 4. Pictures

- The tank after the 100 days, tank day 224, early afternoon:
  `docs/art/review/2026-12-07-closing-day100-tank.png`, and the four frags close up:
  `docs/art/review/2026-12-07-closing-day100-corals.png`. Both from a scratch copy on a local
  server at 04030b3. The reference tank still carries its own older lamp schedule, which is why
  it is dimmer and bluer than a tank made today.
- A tank made by the program on day 68: `docs/art/review/2026-12-07-day68-noon.png`,
  `2026-12-07-day68-xenia.png`.
- Noon, dusk, new moon, phone, the layers, the lamp by hand, the shop frags:
  `docs/art/review/2026-12-07-*.png`.

The owner accepted the picture on 2026-12-07 before the merge.

## 5. Assumptions without a source

`docs/params-changelog.md` marks each value as read from an opened publication or as an
assumption. Those that carry stage 2's results and have no source:

- the films' nitrate cycling on the rock;
- how a plume spreads from a colony and how fast it fades;
- most of xenia's physiology (tissue carbon per area, symbiont share, the costs of extending
  and pulsing); the length of its shop frag has a source (Halász et al. 2019);
- the phosphate fit;
- most of the corals' shared values (`host_c_m2`, `area_factor`, `ext_floor`, the extend and
  retract times); the changelog's entry of stage 2's first coral values lists them one by one.

## 6. The hatch

The stocks in the program are the first full hatch's (2026-12-06, logs in `docs/hatch/`), taken
in on the owner's decision of 2026-12-07 with their faults named.

- **Pulsing was bred down.** Xenia's seeded network pulsed at 0.063; the stock pulses at 0.020
  lit and 0.011 dark in the side worlds. In the 100-day check it pulses at 0.05 to 0.09. Why
  the hatch selects against pulsing was not traced.
- **The touch reflex** was not examined in the closing runs.
- **Under plumes the stocks hold up.** They were hatched without plumes; in the check, with
  plumes on, both hatched frags grew and filled their reserves.
- The first hatch's note that its Pocillopora "laid no skeleton" does not hold on the released
  code: the same stock lays 0.38 mmol a day.
- A tank keeps the stocks it was made with. `reef migrate` gives it the program's; a new tank
  has them.

## 7. Known faults and limits, not fixed in this release

From the review of the whole branch before the merge:

- A request that arrives while a tank is made, imported or restored can be dropped. No state is
  lost.
- A colony meets its own plume in cells it grew into since the day's end, and a colony split
  off meets its parent's, until the plumes are worked out again at the next day's end.
- The exchange with a plume has no floor on what a positive excess takes from the open water.
- Xenia is drawn below its simulated brightness (the stalk at about half, the crown at about
  0.6 in the mean). Scaling it to a mean of one made the stalk a flat slab and was undone.
- `physics.mean_flow` and `return_flow` act only when a tank is made.
- The hatchery and the placing check take a place's current as the largest of 3 × 3 cells; a
  patch in the tank meets its own cell and four neighbours.
- With no lamp channel on, the lamp's share is 0.
- Building the picture's index of the corals' shapes anew takes about 800 ms; the base picture
  still makes garbage every frame.
- `cargo clippy` gives warnings, no errors.

From the closing runs:

- Frags set side by side attack each other every day (section 3).
- The xenia grows slowly: one stalk in 100 days at a feeding share of 0.02.
- The plume's time was 18 ms on the development machine and is 152 ms here.

## 8. Open for stage 3

- The gates on today's `master`, which changed the light on the rock after these runs.
- A hatch on the released code, with pulsing looked at: the present stocks pulse weakly.
- What Pocillopora's catch does to the particles, with a run without corals beside it.
- The touch reflex.

### To do: why the xenia grows so slowly

Real pulsing xenia adds stalks within weeks. In the 100-day check the hatched frag added three
cells in 100 days (section 3). What the run shows:

- Energy was not the limit: its reserve went from 4.30 to 8.02 mmol C.
- Tissue was: a xenia grows once its tissue is above `1 + grow_margin` (0.2, an assumption)
  times what its cells hold, and its tissue grew 21 % in 100 days, about 0.2 % a day.
- Why the tissue grew so slowly while the reserve filled was not traced. Phosphate stood at
  0.08 to 0.26 µmol/L and the model slows growth when phosphate is short; this is a suspicion,
  not a finding.
- The setup was poor for it: mean noon light on its faces 75 µmol photons against the species'
  need of 125 (the reference tank's old lamp schedule), a feeding share of 0.02 instead of the
  plan's 0.3, and three other frags beside it that stung it every day.

To do:

1. Run one hatched xenia frag alone under today's lamp, in a place that meets its needs, for
   30 tank days or more (about 35 minutes per ten tank days on the server), once.
2. Read from the log which term holds the tissue's growth back (light, nitrogen, phosphate, a
   cap on the rate) on the same days.
3. If the frag still grows far slower than a real one, put the finding to the owner with a
   source for xenia's real growth. No value is changed to make the number come out.
