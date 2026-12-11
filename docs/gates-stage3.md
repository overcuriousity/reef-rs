# Stage 3 gates and checks

## Patch 1: speed gate (2026-12-08)

Default tank (`reef new --seed 7`, 976 copepod representatives = 9,760 real), 2 threads,
`reef bench --steps 780`, each file twice: 5.22 ms a step with the animal list cleared, 5.70 ms
with the copepods: **1.09×** (gate 1.5×). Before the change (one network per real copepod) the
handoff measured 2.4× in another container. Both normal suites together: 75 s.

## Patch 1: the 30-day side-world check (2026-12-08, run once)

`crates/reef-core/tests/copepod_check.rs` (ignored; `cargo test -p reef-core --release --test
copepod_check -- --ignored --nocapture`): the reference tank (216 cells, 0.65 m, seed 7, start
1765000000) with one naive Pocillopora at the checks' place, unfed, 30 tank days, once with the
copepods its rock brought and once with them removed, 4 threads each, 24.6 min wall time. Code
of commit after `16662c4` with the review's two fixes (half-cap per head, breeding at the dial's
top).

| day | real copepods | grazer C in films, with / without (mol) | all film C, with / without (mol) | coral tissue C (mol) |
|---|---|---|---|---|
| 1 | 8,250 | 4.364e-4 / 4.364e-4 | 3.335e-2 / 3.334e-2 | 2.376e-2 |
| 5 | 8,880 | 3.515e-4 / 3.515e-4 | 7.139e-2 / 7.138e-2 | 2.463e-2 |
| 10 | 10,600 | 2.700e-4 / 2.701e-4 | 7.399e-2 / 7.403e-2 | 2.490e-2 |
| 15 | 10,530 | 2.086e-4 / 2.087e-4 | 6.799e-2 / 6.806e-2 | 2.415e-2 |
| 20 | 9,090 | 1.617e-4 / 1.618e-4 | 6.508e-2 / 6.525e-2 | 2.347e-2 |
| 25 | 8,690 | 1.256e-4 / 1.257e-4 | 7.593e-2 / 7.637e-2 | 2.291e-2 |
| 30 | 10,130 | 9.778e-5 / 9.788e-5 | 1.271e-1 / 1.283e-1 | 2.234e-2 |

Passed:

- **The books close:** largest drift 1.3e-11 with copepods (1.6e-13 without), gate 1e-9.
- **Copepods persist:** from 9,760, a die-off on days 1 to 3 to 5,860 (about 1,400 deaths a day),
  then breeding brings them back; from day 5 on, 8,600 to 11,200, births and deaths each about
  1,200 to 2,000 a day.
- **Pocillopora catches copepods:** 320 real copepods over the run, all in days 1 to 7, none after.
- **Films are not eaten bare:** film carbon with copepods is 99 % of that without.

Finding, for the owner: **the copepods do not regulate the grazer strains.** Grazer carbon in
water and films is the same with and without copepods to within 0.5 % every day; it falls by
three quarters in both tanks for reasons of their own. The copepods eat about 2.5e-4 mol C a
day, against 0.07 to 0.13 mol C in films, so they are too few, or eat too little, to matter:

- **Too few:** 280 per litre is the low end of the meiofauna densities recalled, chosen because
  shipped rock has lost much of its fauna.
- **Eating too little:** the population of about 2e-3 mol C eats about 12 % of its carbon a day.
  It breathes about 50 % a day (`resp_25` 0.5), at about 7 % of its full grazing rate. They are
  short of food they can reach. The high death rate (about 15 % a day, against a lifespan of 30
  days) is starvation. Whether that comes from the refuge rule (firm-holding strains spared),
  the night rise into open water (where clearance is tiny), or the rule's taste-following is
  not diagnosed.

No parameter was changed after seeing this (master spec 13); what to change, if anything, is
the owner's decision. The catch stopping after day 7 is also undiagnosed: the copepods may have
left the coral's surroundings, or its polyps may have stayed retracted.

## Patch 1: the 30-day side-world check again, fed (2026-12-09, run once)

The same check after `stage3` was rebased on master's rock-face films and solved water
(commit 8da4637, before patch 2a), with one change the owner asked for: **both tanks are fed**,
as a kept tank is. The meal is the program's feeder rule (`serve::maintenance::suggested_feed_g`)
applied once to the tank with copepods at the start: the coral's `feed_share_per_day` of its
tissue plus the copepods' `feed_share` of theirs, **0.0255 g at noon every day**, the same for
both tanks for all 30 days (`daily_meal_g` in `tests/copepod_check.rs`). 4 threads each, 52 min
wall time (the machine was building beside it). The coral starts with more tissue than in the
first run (3.9e-2 against 2.4e-2 mol C) because master's corals changed since.

| day | real copepods | eaten (mol C/day) | grazer C in films, with / without (mol) | all film C, with / without (mol) | coral tissue C (mol) |
|---|---|---|---|---|---|
| 1 | 8,360 | 2.10e-4 | 4.207e-4 / 4.207e-4 | 3.876e-2 / 3.875e-2 | 3.913e-2 |
| 5 | 12,170 | 5.09e-4 | 3.387e-4 / 3.387e-4 | 8.477e-2 / 8.482e-2 | 4.044e-2 |
| 10 | 16,240 | 8.02e-4 | 2.600e-4 / 2.601e-4 | 1.331e-1 / 1.339e-1 | 4.052e-2 |
| 15 | 30,750 | 1.29e-3 | 2.360e-4 / 2.377e-4 | 2.441e-1 / 2.463e-1 | 3.900e-2 |
| 20 | 50,640 | 2.15e-3 | 1.213e-3 / 1.268e-3 | 3.439e-1 / 3.428e-1 | 3.773e-2 |
| 25 | 71,960 | 2.77e-3 | 8.352e-3 / 8.789e-3 | 3.945e-1 / 3.910e-1 | 3.667e-2 |
| 30 | 89,920 | 2.43e-3 | 1.163e-2 / 1.118e-2 | 4.099e-1 / 4.046e-1 | 3.584e-2 |

Passed, as before: the books close (largest drift 8.5e-12 with copepods, 1.0e-13 without);
copepods live at the end; the coral caught 180 real copepods (160 on day 1, 20 on day 2, none
after); film carbon with copepods is 101 % of that without.

Findings, against the unfed run:

- **The copepods no longer starve.** After a die-off on days 1 and 2 (9,760 to 6,990), they
  breed every day and grow ninefold, to 83,000 to 91,000 real animals by days 27 to 30, where
  births and deaths meet (about 11,000 to 19,000 born, 9,000 to 12,000 dead a day). Over the run
  217,200 were born and 136,820 died. They eat 8 to 11 times what they ate unfed (2.4e-3 to
  2.8e-3 mol C a day at the end).
- **They touch the grazer strains, but do not regulate them.** Grazer carbon in films is the
  same with and without copepods to within 1 % until day 15. In both tanks the grazers then
  bloom (about fifty-fold from day 15 to day 30); with copepods the bloom is slower: grazer
  film carbon is 3 to 4 % lower on days 18 to 20, 9 to 13 % lower on days 21 to 24, and 5 %
  lower on day 25. From day 26 on it is **higher** with copepods (1 to 4.5 % on days 26 to 30).
  So the copepods delay the bloom by about a day and do not cap it. Why the gap turns over is not
  diagnosed: the copepods eat bacteria first (`AerobicHet` weight 1.0, grazers 0.8), which are
  the grazers' food too, and their excretion and faeces feed the films.
- **The coral's catch still stops after day 2.** Undiagnosed, as in the first run (the copepods
  may stay away from the coral's place, or its polyps stay drawn in by day).

No parameter was changed after seeing this (master spec 13). What to change, if anything, is the
owner's decision.

## Patch 2a: speed (2026-12-09)

Default tank (`reef new --seed 7`, made by each program), 2 threads, `reef bench --steps 780`,
each file twice: **10.05 ms a step** before the glass (commit 8da4637), **10.76 to 10.77 ms**
with it (commit f39003b): **+7 %** for 1,242 glass tiles on about 11,700 slots. (The step is
slower than the 5.2 ms of patch 1's gate since master's solved water came in; both numbers
here were measured side by side.) Both normal suites together: 103 s, 1,131 tests.

What was checked in a served tank (a 150-cell scratch tank run one day, then `reef serve`):
after one day 800 of its 874 open tiles carry a phototroph film; `POST /api/command
{"WipeGlass":{}}` took a cell's glass film from 5.9e-8 mol C to 0, and the day's log holds the
command. The haze was **not looked at in a browser**: the browser extension was not connected
and this machine has no Chromium for `tools/screenshots`. The owner's look at it is open.

## Tisbe's behaviour: speed (2026-12-09)

Search by staying, the night height and the escape jump (plan
`2026-12-09-tisbe-behaviour.md`). Default tank (`reef new --seed 7`, made by each program), 2
threads, `reef bench --steps 780`, each twice: **10.85 and 10.74 ms a step** at the plan's base
(ee0e2b5), **10.57 and 10.54 ms** at its head (a890d7a): about **2 % faster**. The rule tastes one
cell where it tasted five; the height scan runs for every copepod each step and costs less than
that saving. After the review's fixes (crawlers slide along the surface and turn when held
back), alternating base and head three times: base 10.75, 10.82, 10.68 ms; head 10.55, 10.60,
11.39 ms: **the same within the noise** (a served tank ran beside the bench). Both normal suites
together: 182 s, 1,149 tests.

## Patch 2b: the trochus seed (2026-12-09)

`reef new --seed 7`, then `reef seed-forager trochus --tank seed.reef --snails 40 --steps 2000`
(2,000 tries of the evolution strategy per net), run once on demand: 80,000 samples of 40 snails
recorded in 2,000 steps; 3 min 24 s on the desktop. The 8 nets, best first, are the stock
(`animals/trochus/stock.bin`, 141 kB):

| fit seed | MSE | agreement |
|---|---|---|
| 4 | 0.012184 | 0.1139 |
| 6 | 0.012651 | 0.0987 |
| 1 | 0.013074 | 0.1337 |
| 2 | 0.013793 | 0.0825 |
| 8 | 0.014261 | 0.0441 |
| 3 | 0.014295 | 0.1087 |
| 7 | 0.014814 | 0.0760 |
| 5 | 0.014840 | 0.1065 |

Agreement is the share of samples where all seven outputs lie within 0.1 of the rule's. The mean
error per output is small (about 0.11, the square root of the MSE), but the nets copy the whole
rule in only 4 to 13 % of the samples. The rule switches sharply: the direction flips when the
taste gradient passes 0.05, and crossing jumps between 0, 0.5 and 1. A smooth net gets near such
a rule nearly everywhere but rarely within 0.1 on all seven outputs at once. This is a record,
not a gate (plan, Task 8). Whether the stock keeps the seeded behaviour is for 2c's hatchery to
find (framework design, section 12). Whether a fit this loose is good enough as a starting brain
is open for the owner.

## Patch 2b: speed (2026-12-09)

Default tank (`reef new --seed 7 --start-unix 0`, made by each program), 2 threads, `reef bench
--steps 780`, each file twice, run one after another on the desktop:

| tank | program | ms a step |
|---|---|---|
| default, no snails | `stage3` at fa50f6e (Tisbe's behaviour, before 2b) | 8.28, 8.41 |
| default, the one young trochus its live rock brings (seed 7 draws one) | 2b (e38c4d2) | 8.40, 8.38 |
| the same with 20 simulated trochus (60 real) bought through `AddAnimal`, 10 on rock and 10 on the glass | 2b | 8.44, 8.44 |

The snails cost about 1 % a step (21 of them against 9,800 copepods), inside the spread of two
runs; well under the 5 % that would go to the owner. Both normal suites together: 93 s (core 33 s,
reef 60 s, test runs only), 1,193 tests; the page's node tests 493.

## Patch 2c: speed (2026-12-09)

Default tank (`reef new --seed 7 --start-unix 0`, made by each program), 2 threads, `reef bench
--steps 780`, each file twice, one after another on the desktop:

| tank | program | ms a step |
|---|---|---|
| default (its one rock trochus; no spawning, since the stock never asks to) | `stage3` at 3decc23 (before 2c) | 8.44, 8.43 |
| the same | 2c at 6217bcc (before its rebase on 34fb643, whose motion changes it does not measure) | 8.42, 8.39 |

No measurable cost: sexes, a stage check and a spawning check per snail per body step; the
water's cohorts are a short list stepped once a body step (one per spawning female). A tank full
of settled young would cost as foragers do (2b: about 1 % for 21 snails), bounded by
`animal.max_foragers`. Both normal suites together: 2 min 54 s wall time with builds, 1,256 tests.


## Copepod pools: speed (2026-12-10)

Default tank (`reef new --seed 7 --start-unix 0`, made by each program), 2 threads, `reef bench
--steps 780`, each file twice, one after another, on the cloud machine of this session (about
2.4 times slower than the desktop the earlier rows were measured on, and noisier):

| tank | program | ms a step |
|---|---|---|
| default (972 representatives of 10 = 9,720 copepods, all running the rule) | `stage3` at 465c1eb (before the pools) | 19.92, 21.97 |
| default (9,723 copepods all hidden in 627 pools; empty pools added at every site on the first body step) | pools at 4179b18 | 20.45, 21.64 |
| the same with 1 % of them (97) brought out as single animals (`pool::bring_out`) | pools | 20.97, 21.43 |
| the same with every pool emptied (no copepods; empty pools at every site) | pools | 20.40, 20.78 |

With against without copepods: 1.03 at most (gate 1.5×), inside the spread of two runs. The
pools do not save measurable time against the old representatives either: on this tank the
copepods were already a small share of a step (patch 1: about 9 %). Measured over 780 steps from
a new tank, so the singles outside are those brought out, not a steady state; the multi-day probe
reports the share outside.

Both normal suites together after the pools: 5 min 31 s wall time with builds (core 142 s, reef
189 s), 1,288 Rust tests; the page's node tests all pass but `rockform`'s timing test (0.64 s
against 0.5 s on this machine, failing before the pools as well).

## Patch 2: trochus rule migration and acceptance (2026-12-10)

The trochus network, lifetime learning, stock and forager hatchery were replaced by the frozen
species rule, six inherited dials and explicit blocked-step state. Save format 18 migrates every
format-17 snail and cohort to starting dials/default state without changing place, sex, body,
counts or matter. The supplied day-45 file loaded through the real migration path and remained
unchanged on disk.

The 600-step live-world acceptance passed:

| snail | start | end | distance | end place | blocked steps | final reserve |
|---|---|---|---|---:|---:|---:|
| 13434 | (207.9, 167.8) | (202.8, 167.8) | 5.1 fine cells | front layer | 1 | 2.304268e-5 mol C |
| 13435 | (26.0, 127.0) | (37.6, 113.2) | 18.0 fine cells | rock face | 0 | 1.924911e-5 mol C |

The single one-day `face_probe` (lamp 1000, feed 0.18) also passed. Five snails survived. Added
snails 24930/24931 spent 44.7 %/99.9 % of minutes on a face and finished with 11 %/6 % reserve.
Face film was 1.728e-2 → 1.745e-2 mol C and back film 1.204e-1 → 1.226e-1 mol C; animals ate
1.720e-3 mol C. Both normal release suites passed together in 2 min 44 s. No parameter was changed
after seeing either outcome. No deploy or live post-deploy check was performed.


## Coral networks against rules: fixed comparison (2026-12-10, run once)

The format-17 day-45 aquarium was loaded to format 19 in memory and run for 10 tank days with
seeds 1 and 2, two threads, once on existing networks and once on frozen starting-dial rules per
seed. The command was `experiment coral-rule`; the unchanged side-world `run_frag`/`score` path
supplied the scores. Full output: `target/tmp/coral-rule/comparison.json`. Input SHA-256 stayed
`8832edb3d7d5e210b6de3b21ef87d653f9eecbdffe43df7a8a00c187e43a5ccd`.

All 21 colonies survived all four runs. Values below are seed 1 / seed 2; tissue change is total
for the species, stress is mean of colony means with the worst cell maximum in parentheses, and
extension is the whole-tank lit mean.

| measure | network | rule |
|---|---|---|
| Pocillopora tissue change | −1.831 % / −1.842 % | −5.628 % / −5.622 % |
| Pocillopora skeleton gain (mol) | 0.055755053 / 0.055683117 | 0.048108952 / 0.048167516 |
| Pocillopora end symbionts/host | 0.181042201 / 0.181062753 | 0.187365304 / 0.187308447 |
| Pocillopora stress mean (max) | 0.023045896 (0.566608906) / 0.023046166 (0.566608965) | 0.010452012 (0.482311815) / 0.010389917 (0.482311904) |
| Pocillopora lit extension | 0.981048 / 0.981048 | 0.624378 / 0.624764 |
| Pocillopora side-world score | 0.061707868 / 0.060446179 | 0.055903056 / 0.055512287 |
| Xenia tissue change | −1.277 % / −1.278 % | −2.616 % / −2.707 % |
| Xenia end symbionts/host | 0.065261406 / 0.065261602 | 0.065801656 / 0.065871476 |
| Xenia stress mean (max) | 0.000131783 (0.033551801) / 0.000131784 (0.033552047) | 0.000060049 (0.025039652) / 0.000060049 (0.025039652) |
| Xenia lit extension | 0.980827 / 0.980827 | 0.648422 / 0.649074 |
| Xenia side-world score | 0.027667122 / 0.029329557 | 0.024413653 / 0.027399481 |

Xenia whole-tank pulse (lit) was 0.207497/0.207497 on networks and 0.207871/0.207835 on rules.
Dark extension and pulse were close to their lit values in every arm. In the side worlds, rule
extension was 0.619994/0.610692 for Pocillopora and 0.050000/0.108572 for Xenia, against about
0.974 for networks; Xenia pulse was about 0.219 for both. The complete per-colony lit/dark and
side-world tables are in `docs/params-changelog.md` and the JSON.

Evidence, not a verdict: Pocillopora networks' advantages in tissue, skeleton and score exceed the
observed seed spreads; rules instead reduce stress and end with more symbionts/host. Xenia networks
retain more tissue. The Xenia mean score gap (0.002591772) is larger than the network seed spread
(0.001662435) but smaller than the rule seed spread (0.002985829), so it is not beyond every
between-seed-variation comparison. Xenia rules also reduce stress and end with more symbionts/host.

Matter drift for network seeds 1/2 was 1.497985495e-12 / 1.456399461e-12 and for rules
4.895076143e-13 / 5.203598792e-13. **The plan's 1e-12 check therefore fails for both network
runs and passes for both rule runs.** The network values remain far below the project's 30-day
1e-9 conservation gate. Controller dispatch preserved the old network evaluation and no physiology
or bookkeeping changed, but this JSON cannot isolate the residual by element; no root-cause fix or
rerun is claimed. All other JSON checks passed: fixed metadata, finite metrics, all original ids
paired with equal starting tissue/species, survivor counts and recomputed means.

Final `cargo test -p reef-core --release && cargo test -p reef --release`: PASS, 2 min 59.338 s
wall time, under 8 minutes. Core: 801 passed, 12 ignored. Reef: 375 unit + 4 + 32 + 2 + 7 + 10 +
1 + 45 integration tests passed, with the documented ignored tests and empty doc tests. No rule,
dial, protocol, production default, network stock or hatchery changed after outcomes were seen.
The owner's keep-versus-adopt decision remains open; nothing was pushed or deployed.

## Patch 3a: bristle worms, stand-in removed: speed (2026-12-11)

Default tank (`reef new --seed 7 --start-unix 0`, made by each program), 2 threads, `reef bench
--steps 780`, each file twice, one after another, on the cloud machine of this session:

| tank | program | ms a step |
|---|---|---|
| default (copepods in pools, no worms) | base cbfd135 | 17.38, 17.42 |
| default (copepods and about 1,950 worms in pools at every burrow site) | patch 3a | 19.80, 19.89 |

Ratio 1.14 (gate 1.5×): the cost of stepping a pool at each of the default tank's 11,780 burrow
sites on the body steps.

Both normal suites together after 3a: 5 min 8 s wall time with builds (core 906 tests, reef 490
Rust tests); the page's node tests all pass but `rockform`'s timing test (0.51 to 0.56 s against
0.5 s on this machine, failing at the base cbfd135 as well).

## Patch 3b: amphipods, neighbourhood release, swarms on the glass: speed (2026-12-11)

Default tank (`reef new --seed 7 --start-unix 0`, made by each program), 2 threads, `reef bench
--steps 780`, each file twice, one after another, on the cloud machine of this session:

| tank | program | ms a step |
|---|---|---|
| default (copepods and worms in pools) | base master 0ed2aaa (before 3b) | 15.91, 15.98 (start of 3b); 15.62, 15.56 (again, end of 3b) |
| default (copepods, worms and about 1,250 amphipods in pools) | patch 3b | 16.57, 16.62 |

Ratio 1.06 against the base measured beside it (gate 1.5×): the amphipods share Tisbe's 627
surface sites, so the pools added are one per site, and the neighbourhood release and mating
add a look at a pool's neighbours when it breeds or lets an animal out.

Both normal suites together after 3b: 4 min 35 s wall time with builds (core 940 tests, reef 393
lib + 99 integration Rust tests). The page's node tests pass but two files that fail on master
0ed2aaa as well: `sheets` ("the_sheet_says_met_and_not_met": the sheet's wording) and `shop`
("animalSurfaceNearby_detects_glass_and_nearby_solid_cells"). `rockform`'s timing test passed
this time.

## Patch 3b: the 30-day side-world check (2026-12-11, run once)

The probe `crates/reef-core/tests/detritus_probe.rs` (`#[ignore]`d), run once on four default
tanks (`reef new --seed 7 --start-unix 0`, made by each program), 30 tank days at 1000 lamp,
fed 0.18 a day or unfed. Base is cbfd135 (master before 3a: no worms, no amphipods), so the
comparison shows 3a and 3b together. Reports at tank midnight (day x.00) and noon (x.50); the
table gives midnights. Carbon in mol; phosphate in µM. All four runs closed their books (drift
under 6e-13).

| day | run | Tisbe (% out) | worms (% out) | amphipods (% out) | grazer C, rock surface | film C, rock surface | POM C, rock | PO4 |
|---|---|---|---|---|---|---|---|---|
| 0 | 3b, both | 9,723 | 1,945 | 1,250 | 2.97e-4 | 1.77e-2 | 0.292 | 0.50 |
| 0 | base, both | 9,723 | – | – | 2.97e-4 | 1.77e-2 | 0.434 | 0.50 |
| 10 | 3b fed | 3,716 (7.8) | 945 (4.9) | 1,076 (4.9) | 1.70e-4 | 6.14e-2 | 0.125 | 4.34 |
| 10 | 3b unfed | 3,715 (7.8) | 948 (5.0) | 1,073 (4.9) | 1.70e-4 | 6.27e-2 | 0.116 | 3.88 |
| 10 | base fed | 4,177 (2.3) | – | – | 1.60e-4 | 6.34e-2 | 0.179 | 5.05 |
| 10 | base unfed | 4,159 (2.4) | – | – | 1.60e-4 | 6.29e-2 | 0.170 | 4.63 |
| 20 | 3b fed | 5,682 (4.3) | 662 (3.5) | 1,150 (3.5) | 1.04e-4 | 1.32e-1 | 0.070 | 0.86 |
| 20 | 3b unfed | 3,898 (5.2) | 528 (3.8) | 1,070 (3.8) | 9.98e-5 | 1.22e-1 | 0.056 | 0.69 |
| 20 | base fed | 94,890 (2.8) | – | – | 1.25e-4 | 1.38e-1 | 0.097 | 1.15 |
| 20 | base unfed | 26,023 (5.8) | – | – | 1.03e-4 | 1.29e-1 | 0.083 | 0.90 |
| 30 | 3b fed | 10,351 (7.3) | 14,518 (2.7) | 2,194 (4.3) | 3.47e-4 | 1.46e-1 | 0.060 | 0.009 |
| 30 | 3b unfed | 2,898 (7.6) | 12,864 (2.7) | 1,870 (4.8) | 9.63e-5 | 1.24e-1 | 0.040 | 0.006 |
| 30 | base fed | 28,155 (7.8) | – | – | 2.58e-3 | 1.60e-1 | 0.084 | 0.008 |
| 30 | base unfed | 27,351 (8.0) | – | – | 5.25e-4 | 1.38e-1 | 0.062 | 0.004 |

Findings (raw data in the session's scratch files, not kept):

- **The 3a finding is gone.** Worms and amphipods come out: worms 0.8 to 6.3 % of heads
  outside, amphipods 1.9 to 6.5 %, Tisbe 1.3 to 8 % (reports after day 0).
- **The amphipods are not out mostly at night.** Mean share outside, noon against midnight: 4.8
  against 4.2 % (fed), 4.8 against 4.3 % (unfed); the worms 3.6 to 3.9 against 3.3 to 3.5 %.
  The owner's settled figure is about 1 % by day; the check shows about 5 % by day and no night
  rise. Cause: the rates were set for a world without nights, and hiding for about a day cannot
  clear a night's emergers by noon. Rates solved again for the amphipods and Tisbe (owner,
  2026-12-11: about 1 % at noon, 5 % at midnight; params changelog); not yet seen in a run.
- **Fewer Tisbe.** Base Tisbe boom from day 11 (4 k to 95 k fed, 75 k unfed) and fall back to
  about 28 k by day 30. In 3b they stay near 4 k until day 21; the fed tank then booms to 24 k
  and falls to 10 k, the unfed tank never booms (2.9 k at day 30). Not isolated; the candidates
  are the smaller dead-material store left after paying the worm and amphipod seeds (rock POM
  0.29 against 0.43 mol at day 0), the two new eaters of the same POM, and neighbourhood mating.
- **Worms boom late.** They fall from 1,945 to about 530 by day 20, then grow from day 22 and are
  still growing at day 30 (13 to 15 k, about +40 % in two days). The tank has not settled.
- **Amphipods hold and grow slowly:** 1,250, a low of about 980 at day 16, 1,870 to 2,190 at
  day 30.
- **Films are not eaten bare.** Surface film carbon rises in every run (0.12 to 0.15 mol at day
  30 against 0.14 to 0.16 in base). Grazers bloom less than in base (fed surface grazer carbon
  3.5e-4 against 2.6e-3).
- **Phosphate** rises to about 4 µM by day 8 to 10 and is drawn to under 0.01 µM by day 28 in
  all four runs alike; 3b peaks a little lower than base.
- **The glass.** Tisbe are on the pane at noon from day 4 to day 15 (4 to 11 at a time) and not
  after; amphipods were seen once (2, midnight of day 7, unfed). Two looks a day are a thin
  sample of a night-time animal.
