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

## Patch 3: cause search (2026-12-13, run once)

The four runs of the handoff (`docs/handoff-stage3-patch4.md`, section 1), approved by the owner
on 2026-12-11 as a one-off exception to CLAUDE.md, each run once. Program at 8331f60 (3b with the
solved hiding rates of the amphipods and Tisbe). Default tank (`reef new --seed 7 --start-unix
0`), fed 0.18 g a day, lamp 1000. All four runs closed their books (drift under 5e-12).

Tanks, made with `make_variant` (rock POM at day 0 as printed, against the handoff's table):

| tank | `DEAD_C_SCALE` | worms and amphipods | rock POM at day 0 (mol C) | table | days |
|---|---|---|---|---|---|
| `now` | 1.0 | seeded | 0.2922 | 0.292 | 60 |
| `noeat-full` | 1.0 | none | 0.4344 | 0.434 | 30 |
| `noeat-reduced` | 0.6727 | none | 0.2912 | 0.291 | 30 |
| `eat-full` | 1.327 | seeded | 0.4352 | 0.435 | 30 |

```bash
for v in now:1.0:1 noeat-full:1.0:0 noeat-reduced:0.6727:0 eat-full:1.327:1; do IFS=: read n s e <<< "$v"; OUT=$R/$n.world DEAD_C_SCALE=$s WORMS=$e AMPHIPODS=$e cargo test -p reef-core --release --test detritus_probe -- --ignored --nocapture make_variant; done
# each tank, all four at once; d = 60 for now, 30 for the others
RAYON_NUM_THREADS=3 WORLD=$R/$n.world DAYS=$d FEED=0.18 LAMP=1000 nice -n 10 cargo test -p reef-core --release --test detritus_probe -- --ignored --nocapture detritus_probe > $R/$n.log 2>&1
```

Machine: the owner's desktop, AMD Ryzen 5 7600 (6 cores, 12 threads), 30 GB, Fedora. Four runs
at once, `RAYON_NUM_THREADS=3` each (12 threads in all), at `nice 10`; a game used about 5 cores
for at least the first hours, so the times are not a speed measure.

| tank | wall time | test time (harness) |
|---|---|---|
| `now` (60 days) | 19,195 s (5 h 20 min) | 15,372 s (4 h 16 min); the machine was suspended from 18:34 to about 19:38, the run went on after it |
| `noeat-full` | 9,350 s (2 h 36 min) | 9,350 s |
| `noeat-reduced` | 7,822 s (2 h 10 min) | 7,822 s |
| `eat-full` | 9,347 s (2 h 36 min) | 9,347 s |

Midnights (day x.00); carbon in mol, phosphate in µM. The tank before 3a is the "base fed" run
of the patch 3b check above.

| day | tank | Tisbe (% out) | worms (% out) | amphipods (% out) | grazer C, rock surface | film C, rock surface | POM C, rock | PO4 | drift |
|---|---|---|---|---|---|---|---|---|---|
| 0 | `now` | 9,723 | 1,945 | 1,250 | 2.97e-4 | 1.77e-2 | 0.292 | 0.50 | 0 |
| 0 | `noeat-full` | 9,723 | – | – | 2.97e-4 | 1.77e-2 | 0.434 | 0.50 | 0 |
| 0 | `noeat-reduced` | 9,723 | – | – | 2.97e-4 | 1.77e-2 | 0.291 | 0.50 | 0 |
| 0 | `eat-full` | 9,723 | 1,945 | 1,250 | 2.97e-4 | 1.77e-2 | 0.435 | 0.50 | 0 |
| 10 | `now` | 3,431 (24.0) | 954 (5.1) | 1,175 (3.1) | 1.70e-4 | 6.13e-2 | 0.125 | 4.33 | 4e-13 |
| 10 | `noeat-full` | 16,949 (11.5) | – | – | 1.70e-4 | 6.34e-2 | 0.179 | 5.05 | 4e-13 |
| 10 | `noeat-reduced` | 17,911 (12.1) | – | – | 1.70e-4 | 6.71e-2 | 0.125 | 3.25 | 1e-13 |
| 10 | `eat-full` | 3,178 (26.5) | 983 (4.7) | 1,187 (3.0) | 1.70e-4 | 6.08e-2 | 0.179 | 6.05 | 2e-13 |
| 20 | `now` | 9,592 (12.8) | 543 (3.1) | 1,398 (1.4) | 1.06e-4 | 1.32e-1 | 0.072 | 0.85 | 5e-13 |
| 20 | `noeat-full` | 84,610 (5.7) | – | – | 1.46e-4 | 1.39e-1 | 0.098 | 1.13 | 2e-13 |
| 20 | `noeat-reduced` | 11,957 (13.2) | – | – | 1.04e-4 | 1.27e-1 | 0.076 | 0.45 | 2e-13 |
| 20 | `eat-full` | 55,068 (4.8) | 659 (3.3) | 1,519 (2.1) | 1.12e-4 | 1.37e-1 | 0.094 | 1.85 | 1e-13 |
| 30 | `now` | 10,387 (25.9) | 14,241 (2.8) | 2,376 (5.8) | 4.57e-4 | 1.47e-1 | 0.062 | 0.009 | 6e-13 |
| 30 | `noeat-full` | 25,758 (25.2) | – | – | 2.72e-3 | 1.61e-1 | 0.084 | 0.008 | 1e-13 |
| 30 | `noeat-reduced` | 6,415 (24.5) | – | – | 2.58e-4 | 1.40e-1 | 0.067 | 0.005 | 1e-13 |
| 30 | `eat-full` | 18,429 (26.5) | 17,456 (2.9) | 3,003 (5.8) | 2.19e-3 | 1.64e-1 | 0.078 | 0.012 | 3e-13 |
| 40 | `now` | 9,438 (20.4) | 12,228 (4.7) | 2,717 (4.4) | 1.19e-3 | 1.46e-1 | 0.065 | 0.086 | 6e-13 |
| 50 | `now` | 5,644 (12.1) | 7,243 (4.3) | 3,146 (2.7) | 1.53e-3 | 1.46e-1 | 0.071 | 0.080 | 3e-12 |
| 60 | `now` | 5,429 (24.1) | 5,266 (4.2) | 3,839 (4.8) | 1.97e-3 | 1.48e-1 | 0.075 | 0.092 | 5e-12 |

Tisbe peaks (over all reports, noon and midnight): `noeat-full` 84,610 at day 20; `eat-full`
55,068 at day 20; `now` 24,614 at day 22; `noeat-reduced` 19,169 at day 10.5. Base fed (before
3a): 94,890 at day 20.

Mean share outside after day 0, noon against midnight (%):

| tank | Tisbe | worms | amphipods |
|---|---|---|---|
| `now` (60 days) | 19.8 / 20.0 | 4.2 / 3.9 | 0.93 / 4.25 |
| `noeat-full` | 16.6 / 16.7 | – | – |
| `noeat-reduced` | 18.7 / 18.7 | – | – |
| `eat-full` | 17.5 / 17.7 | 4.0 / 3.7 | 0.94 / 4.18 |

Findings, as evidence for the owner (no value was changed for them):

- **Tisbe boom with the code changes alone.** `noeat-full` (no worms or amphipods, the full
  store) goes from about 3 k at day 7 to 17 k at day 10, 85 k at day 20 and 26 k at day 30.
  Base fed: 4.2 k, 95 k, 28 k. The boom is the size of the tank before 3a; it starts about two
  days earlier (day 8 to 9) and has two steps (17 to 29 k over days 10 to 17, then 41 to 85 k
  over days 18 to 20). Neighbourhood mating and the other code changes of 3a and 3b do not stop
  the boom. Note: the hiding rates solved after the 3b check are among these code changes.
- **The smaller store holds Tisbe down.** `noeat-full` against `noeat-reduced`: peak 85 k at day 20
  against 19 k at day 10.5; 26 k against 6.4 k at day 30. With the eaters, `eat-full` against
  `now`: 55 k against 9.6 k at day 20 (`now` peaks at 25 k on day 22), 18 k against 10 k at day
  30. The smaller store also has less phosphate during the run-in (day 10: 3.25 against
  5.05 µM without eaters, 4.33 against 6.05 with them), and the grazers bloom less by day 30
  (2.6e-4 against 2.7e-3; 4.6e-4 against 2.2e-3).
- **The eaters at an equal store delay the Tisbe boom and lower it with the full store.**
  `noeat-full` against `eat-full`: Tisbe 17 k against 3.2 k at day 10, 85 k against 55 k at day
  20, 26 k against 18 k at day 30. Without eaters Tisbe jump from day 8 to 10; with them they rise
  slowly over days 10 to 14 (to about 11.6 k) and jump from day 17 to 18. `noeat-reduced` against
  `now`: the same delay (jump from day 8 to 10 against a slow rise to 11.6 k by day 14 and a jump
  from day 21 to 22). The peak is not lower (19 k against 25 k), and `now` has more Tisbe at day 30 (10 k against
  6.4 k). The rock POM is nearly the same with and without eaters (day 30: 0.078 against 0.084,
  0.062 against 0.067).
- **Most of the drop from about 85 k to about 10 k comes from the store.** The store alone
  (`noeat-full` to `noeat-reduced`) cuts the peak from 85 k to 19 k. The eaters alone
  (`noeat-full` to `eat-full`) cut it to 55 k and delay the jump by about 9 days. Caveat from the
  handoff: scaling `live_rock.dead_c` also scales the nitrogen and phosphorus the run-in starts
  with, so the store's effect includes that of the nutrients.
- **The worms do not settle by day 60 in `now`.** They fall to 543 at day 20, rise to a peak of
  17.6 k at day 33.5 and then fall every day: 12.2 k at day 40, 7.2 k at day 50, 5.3 k at day 60,
  still about −3 % a day at the end (5,430 to 5,266 over day 59 to 60). `eat-full` follows the
  same course to day 30 (low 603 at day 19, 17.5 k at day 30 and rising).
- **In `now` the amphipods are still rising at day 60** (1,250; low about 1,120 at day 13; 2,376
  at day 30; 3,839 at day 60, about +1.3 % a day at the end). Tisbe in `now` swing between
  5 k and 10 k after day 30 (9.4 k at day 40, 5.6 k at day 50, 5.4 k at day 60). Surface grazer
  carbon still rises at day 60 (1.97e-3); surface film carbon is flat at about 0.147 from day 30;
  phosphate is drawn to 0.009 µM by day 28 and is back to about 0.09 µM from day 40.
- **The hiding fix is seen for the amphipods and not for Tisbe.** Amphipods: 0.93 % out at noon,
  4.25 % at midnight (`now`); 0.94 and 4.18 % (`eat-full`), as solved (1 and 5 %). Tisbe: 17 to
  20 % out on average, the same at noon and midnight in all four tanks. That is more than the 2
  to 8 % of the 3b check with the former rates. The share goes with the population: 24 to 31 %
  while it falls (days 3 to 9, 33 to 36), 4 to 6 % at the peak of a boom.
- **The worms are still flat:** 4.2 against 3.9 % (`now`) and 4.0 against 3.7 % (`eat-full`), noon
  against midnight (their rates were not changed).
- **The glass.** Tisbe are on the front pane at noon from day 3.5 to 11.5 in the two `noeat`
  tanks (up to 45 and 64 at a time), and never in the two tanks with eaters. No amphipod or worm
  was seen on the glass in any report; a trochus now and then.

### Follow-up (2026-12-13)

**Why Tisbe do not hide.** A diagnostic of less than one tank day on the `now` tank (scratch test,
not kept) counted where the Tisbe outside stand. At noon of day 0.5, 570 of the 619 outside stood
on a **side pane** (the left and right glass, at every height, in the rock and front layers),
and 49 on a pooled rock surface. A side pane counts as a surface (`Spot::Surface` with slot
`usize::MAX`) but has no pool, and it is not the front glass (`on_glass` is false). The hiding step
(`World::pools_turn_with_o2`, step 3) needs a pool of the species at the animal's slot, so a
copepod on a side pane can never hide. At midnight all the Tisbe outside were off the surface
(rising in the water), as designed. The amphipods outside all stood on pooled surfaces. With the
former rates (emerging 17 times slower) fewer copepods came out to reach the panes, hence 2 to
8 % out in the 3b check. Owner, 2026-12-13: **panes are real** (copepods on aquarium glass are a
common sight); the 1 % by day target is dropped for Tisbe and nothing is changed. It stays for
the amphipods, which meet it.

**The store (owner, 2026-12-13: "the approach which best reflects reality").** A new tank's
animals now come on top of `live_rock.dead_c` instead of being paid from it (params changelog,
2026-12-13). The `eat-full` tank above is the preview of this rule.

## Patch 4: speed (2026-12-19)

Default tank (`reef new --seed 7 --start-unix 0`, made by each program), 2 threads
(`RAYON_NUM_THREADS=2`, `--threads 2`), `nice -n 10`, `reef bench`, one after another on this
session's machine (AMD Ryzen AI 7 350, 16 threads, 30 GB). Base is 98856fb (the stage before
patch 4's code: docs only after 8e68828); patch 4 is 5d06c73. The seeded tank has the 3 adult
polyps its live rock brings; the outbreak tank is that tank with `World::seed_rock_polyps(300,
false)` (303 polyps), made by a scratch test that was deleted afterwards. Machine load: another
project's Gradle build ran during the 780-step runs (load average 4 to 6.5, a Java process at
about 3.5 cores); the tank-day runs had a load average of about 2 to 3.5.

| tank | program | 780 steps, ms a step | one tank day (8,640 steps), ms a step | wall time a tank day |
|---|---|---|---|---|
| default, no polyps | base 98856fb | 13.70, 13.82 | 16.83, 17.37 | 146 s, 150 s |
| default, 3 seeded polyps | patch 4 | 13.91, 17.11 (under the Gradle build) | 16.69, 16.64 | 144 s, 144 s |
| the same with 303 polyps | patch 4 | 16.01, 22.52 (under the Gradle build) | 15.73, 15.67 | 136 s, 136 s |

Cost per tank day on 2 threads: about **144 s with the seeded polyps against 148 s at the base
(0.98)**, and about **136 s with 303 polyps (0.92)**; gate 1.5×. The 780-step runs were taken
under the other build's load and spread too widely to read a cost from; the tank-day runs agree
within 3 % pairwise. That the outbreak tank steps a little faster was not looked into; its
polyps live and tear through the day (a one-day `coral_probe` on it: 303 adults and 96 fresh
pieces at day 1, books closed, drift 1e-13). For scale, patch 3b's head measured 16.57 ms a
step over 780 steps on the cloud machine (about 143 s a tank day there).

Both normal suites together after patch 4 (5d06c73 with the `coral_probe` options below): **3 min
57 s** wall time with builds (core 92 s, 1,006 tests; reef 145 s, 502 Rust tests), all pass; the
page's node tests (`client_unit_tests_pass`) pass, `rockform`'s timing test included.

### The one multi-day check: prepared, not yet run

What it measures (design, section 8): Aiptasia's spread with and without feeding, its effect on
corals within reach, and its bleaching under the tank's lamp. Tool: `coral_probe`
(`crates/reef-core/tests/coral_probe.rs`, `#[ignore]`d), given options for this check:
`NEAR_FRAGS=species` sets before the run one frag (stock network 0) beside each polyp, as near as
a frag may stand, and `FAR_FRAGS=n` sets n more at least 60 fine cells (18 cm) from every polyp,
as the control. Each day it prints per species (Aiptasia's line: polyps alive, host and symbiont
carbon, symbionts per host carbon, pigment, light stress, share bleaching), the polyps by stage
(piece, young, adult, adrift), how many have a coral in reach, the span of their feet, each frag's
tissue, symbionts, stress and distance to the nearest polyp, and the drift of the books.

A frag cannot be set within reach at the start: a frag is refused within 2 fine cells of another
colony, and the polyp stings 1 cell beyond its crown. On the seed-7 tank the nearest legal frags
stand 5.0, 11.2 and 14.1 fine cells (1.5, 3.4 and 4.2 cm) from the three polyps; reach comes only
as a polyp creeps (about 1 cm a week fed) or a piece settles near, or as the coral grows. The
probe reports whether and when that happens.

Two tanks, both from the patch 4 program, run at once, 30 tank days each, lamp 1000 (the tank's
default), fed 0.18 g a day (two meals) and unfed:

```bash
R=/tmp/claude-1000/s/055960414217/scratchpad/check   # outside git
mkdir -p $R && ./target/release/reef new --seed 7 --start-unix 0 --out $R/tank.world
for f in 0.18 0; do
  RAYON_NUM_THREADS=2 WORLD=$R/tank.world NEAR_FRAGS=pocillopora_damicornis FAR_FRAGS=3 \
    LAMP=1000 FEED=$f DAYS=30 nice -n 10 cargo test -p reef-core --release --test coral_probe \
    -- --ignored --nocapture > $R/feed-$f.log 2>&1 &
done; wait
```

Expected wall time: 30 × about 144 s = about 1.2 h per tank at the cost of a new tank; a tank
gets costlier as its animals multiply (patch 3's 30-day runs took 2.2 to 2.6 h on 3 threads
beside a game), so **about 1.5 to 3 h** for both at once.

## Patch 4: the 30-day side-world check (2026-12-19, run once)

Approved by the owner (2026-12-19) as prepared above, without a placement override. Program at
b720faf (patch 4 with the `coral_probe` options). One tank from `reef new --seed 7 --start-unix
0` (3 adult polyps), copied into two runs at once, 30 tank days each, lamp 1000, fed 0.18 g a day
(two meals) and unfed, `NEAR_FRAGS=pocillopora_damicornis FAR_FRAGS=3`, `RAYON_NUM_THREADS=2`
each, `nice -n 10`. Logs and tank outside git (session scratch, not kept). Wall time: fed 5,237 s
(1 h 27 min), unfed 5,078 s (1 h 25 min), about 170 s a tank day; a normal test suite ran on the
machine for a few minutes in the middle. Both runs passed; the books' drift was at most 1.4e-13 (fed, day 7).

Six Pocillopora frags (stock network 0) were set before day 0: frags 4, 5 and 16 beside the
polyps (11.2, 5.0 and 14.1 fine cells from them, the nearest legal spots), frags 17, 18 and 19 as
controls 69 to 147 fine cells from every polyp. The same frags stood in both runs.

**Spread** (polyps standing, by stage; none adrift in any report):

| day | fed: all (piece, young, adult) | unfed: all (piece, young, adult) |
|---|---|---|
| 0 | 3 (0, 0, 3) | 3 (0, 0, 3) |
| 5 | 9 (6, 0, 3) | 9 (6, 0, 3) |
| 10 | 13 (4, 6, 3) | 14 (5, 6, 3) |
| 15 | 19 (7, 9, 3) | 16 (3, 10, 3) |
| 20 | 21 (4, 14, 3) | 20 (4, 13, 3) |
| 25 | 22 (2, 17, 3) | 24 (4, 17, 3) |
| 30 | 25 (4, 18, 3) | 26 (4, 19, 3) |

Aiptasia's carbon in all polyps (host + symbionts; mol C): day 0 1.89e-3 in both; day 30 3.40e-3
fed (+80 %) and 2.92e-3 unfed (+55 %); reserve 2.7e-3 fed against 1.5e-3 unfed at day 30 (unfed
6e-5 to 7e-5 over days 5 to 10, fed about 4e-4).

- The three adults tore 22 (fed) and 23 (unfed) pieces in 30 days: about 1.7 and 1.8 a week
  per adult. The design's rule gives 1.63 fed and 2.53 starved.
- The polyp count never fell in a daily report: no polyp died, or none that was seen.
- Pieces became young polyps after about 7 days, as set (`young_at_days`). **No young became an
  adult in 30 days**: the adults stay the three of day 0. (An adult holds 6.3e-4 mol C,
  `adult_at_c`; all young together hold at most about 1.5e-3 fed if the adults kept their own.)
- The clones stay at their parents: the feet span x 134 to 271 fine cells at day 30 against 134
  to 265 at day 0.

**Corals within reach.** Frag 5 came within 1 fine cell of a polyp (the sting's reach) on day 13
(fed) and day 10 (unfed) and stayed there to day 30; at most 2 polyps had a coral in reach at a
time. Frags 4 and 16 never came within reach (11 to 14 cells). Host carbon, day 0 to day 30:

| frag | where | fed | unfed |
|---|---|---|---|
| 5 | in reach from day 13 fed, day 10 unfed | −9.3 % | −17.3 % |
| 4 | 11 cells, never in reach | −9.3 % | −18.3 % |
| 16 | 12 to 14 cells, never in reach | −0.5 % | −6.1 % |
| 17, 18, 19 | controls, far | +12.5, +14.0, +5.1 % | +5.4, 0.0, −3.1 % |

While in reach, frag 5 lost 4.8 % (days 13 to 30, fed: 2.8406e-2 to 2.7050e-2 mol C) and 11.8 %
(days 10 to 30, unfed); frag 4, never in reach, lost 3.8 % (2.5780e-2 to 2.4798e-2) and 12.2 %
over the same days. Fed, frag 5 lost one point more than frag 4; unfed, a little less. **No sting
damage can be told apart from what frag 4 lost beside it** (one frag in reach, a one-point
difference of either sign). Frag 5's mean light stress was higher than the other frags' (0.005 or
less) before any contact: 0.014 on day 1, 0.024 on day 2 and about 0.03 from day 3. No frag died; none bleached (share bleaching 0 %
in every report).

**Bleaching under the lamp.** None: Aiptasia's share bleaching stayed 0 %, its light stress p90
at most 0.07 and max at most 0.11. Its symbionts per host carbon **rose** from 0.28 to 0.69 (fed) and
0.72 (unfed) by day 10; fed it then eased to 0.60 by day 30, unfed it peaked at 0.739 on day 20 and
read 0.735 on day 30; its symbionts' mean pigment share fell
from 1.0 to 0.41 (fed) and 0.38 (unfed) by day 30, as Pocillopora's fell from 1.0 to 0.30.

### For the owner

- **Fed and unfed spread alike** (25 against 26 polyps; 1.7 against 1.8 pieces a week per
  adult). The unfed polyps were hungry early (reserve a sixth of the fed ones' over days 5 to 10)
  but their symbionts, about four times Pocillopora's per host carbon (0.74 against 0.19 at day 30), may feed them enough that hunger
  hardly raises the tearing. Is this the intended Aiptasia, or should feeding show more?
- **No young reaches adult in 30 days**, so all the spread comes from the three first adults and
  grows linearly, not as an outbreak. Is that a sound pace for a month in a new tank?
- **The sting shows no effect on the frag beside it** at 0.1 of the reached tissue a day; frag 5
  lost no more than frag 4 at 11 cells. Keepers report damage and sometimes death (`docs/tasks/2026-12-13-aiptasia-sources.md`, section 4, item 7: the rate is an author's call). Keep, or raise?
- **Symbionts double per host carbon in both runs** and the pigment share falls by more than half.
  Wanted as Aiptasia's acclimation to a 1000 lamp, or a sign to look at?

## Patch 5a: speed (2026-12-24)

Default tank (`reef new --seed 7 --start-unix 0`) as made, and the same tank with two crabs put on
its rock (`add_crabs` in `crates/reef-core/tests/crab_probe.rs`); program 03de042, 2 threads
(`RAYON_NUM_THREADS=2`, `--threads 2`), `reef bench --steps 8640`, on the machine of patch 4's
measurement. The two tanks ran side by side, so that both met the same load; another project's
build ran during the first pair.

| pair | no crab, ms a step | 2 crabs, ms a step | ratio | wall time a tank day, no crab / 2 crabs |
|---|---|---|---|---|
| 1 | 19.38 | 19.72 | 1.02 | 167 s / 170 s |
| 2 | 19.93 | 20.07 | 1.01 | 172 s / 173 s |

**Two crabs cost 1 to 2 % of a step.** The times themselves are above patch 4's 144 s a tank day
with and without crabs; patch 4's runs went one at a time and these two at once on a loaded
machine, so whether the program itself became slower since patch 4 cannot be read from them.
Runs of 780 steps spread too widely to use (14.6 to 24.4 ms).

Normal suites, `reef-core` and `reef` in two lanes at once, then the page's client tests: all
passed, 178 s together (limit 8 minutes).

## Patch 5a: the first network, and a first look at crabs (2026-12-24)

`reef seed-crab` with its defaults: 8 crabs in each of two small tanks with 8 coral frags, 6 days
of run-in, 3 days watched, 1,000 epochs. The network is fitted to the crabs of one tank and
checked on 3,840 samples of the other.

| samples | agree with the written behaviour | gate |
|---|---|---|
| all 3,840 | **94.9 %** | 90 % |
| hard ones, 1,226 | **90.2 %** | 80 % |
| within an hour of the lamp going on, 321 | 83.2 % | none |
| within an hour of the lamp going off, 318 | 91.5 % | none |
| prey near, 36 | 97.2 % | none |
| coral near, 681 | 92.4 % | none |

This is the second full fit. The first passed too (94.8 % and 82.7 %, but 73 % around the lamp
going on), and was replaced because the review found the crab's hunger sense always at zero: any
nibble counted as a meal, so the written behaviour never nipped. The sense was corrected, the
tanks got 8 frags instead of 2, and the fit was made again; the gate stayed. A short trial before
both (1 day of run-in, 1 day watched, 300 epochs) reached 88.0 % and 80.6 % and was refused.

What the gate does not show: of the watched choices 0.5 % were hunting, 0.8 % nipping and none
mating. Only 36 of the samples have prey near, and mating is untested until crabs mate (5b).

Two tank days of six crabs on this network, learning, in a new small tank (`reef new --seed 12
--length-cells 75`, `watch_crabs` in `crab_probe.rs`): hidden 98 to 100 % of the time from 8 to
18 h, 88 % in the hour to 19 h, 37 % in the first dark hour, 12 to 35 % from 20 to 6 h, 75 % and
94 % in the two hours before the lamp; by night they graze and explore, and hunt 2 to 10 %. No
coral was in this tank. The books closed (drift 2.5e-13). All six lived. This is a look, not the patch's 30-day
check, and says nothing about whether learning helps.

Normal suites after the review's fixes: all passed, 168 s.

## Patch 5b: the first network, refitted with mates (2026-12-24)

`reef seed-crab` with its defaults, as in 5a. New in the recording: every second crab is a
female, every second female moults at a drawn time within the watch, and one in five varied
samples of a grown crab has a mate near. The gate is the same, and this was the first fit.

| samples | agree with the written behaviour | gate |
|---|---|---|
| all 3,840 | **93.1 %** | 90 % |
| hard ones, 1,146 (now also: a mate near) | **87.1 %** | 80 % |
| within an hour of the lamp going on, 321 | 83.5 % | none |
| within an hour of the lamp going off, 318 | 88.7 % | none |
| prey near, 86 | 90.7 % | none |
| coral near, 535 | 84.5 % | none |
| mate near, 5 | 80.0 % (4 of 5) | none |

Overall and on the hard ones it agrees somewhat less than 5a's network (94.9 % and 90.2 %).
Five samples with a mate near are too few to judge mating by. The unit test
`the_shipped_network_seeks_a_mate` covers nine more made-up night situations; 5a's network failed
it and this one passes.

## Patch 5b: speed (2026-12-24)

Default tank (`reef new --seed 7 --start-unix 0`), the same with 2 crabs, and the same with 40
grown crabs, 20 larvae about to settle and 1,300 drifting (`add_crabs` with `CRABS=40 BROOD=20`);
program 197436b, `reef bench --steps 8640 --threads 2`, one run each, the three side by side.

| tank | ms a step, mean | ratio | worst step, ms | wall time |
|---|---|---|---|---|
| no crab | 16.86 | 1 | 97 | 146 s |
| 2 crabs | 17.01 | 1.01 | 111 | 147 s |
| 40 crabs and larvae | 17.24 | 1.02 | 159 | 149 s |

Expected was under 1.5 times the tank without crabs.

The third tank held its 20 young crabs for part of the day only: in the review's probe of the same
tank the grown crabs had eaten all of them within five tank hours. The row stands for about 40
crabs, not 60.

Normal suites, `reef-core` and `reef` in two lanes, then the page's client tests: all passed,
128 s together (limit 8 minutes).

## Patch 5c: the first network fitted again, with young crabs (2026-12-24)

`reef seed-crab` with its defaults (3 days watched after 6 days of run-in, 8 crabs, every fourth
young, 1,000 epochs), 8 threads. The written behaviour now keeps a young crab with more than 0.4 of
its fullest reserve in its shelter by night too (`SEED_YOUNG_FED`). First of at most three fits.
The tanks' own pair of crabs is taken out before the run-in.

Agreement with the written behaviour on 3,808 samples of the other tank: **94.4 % of all (gate 90),
90.0 % of the 1,550 hard ones (gate 80).** By kind: lamp going on 81.6 % of 321, lamp going off
90.7 % of 313, prey near 97.4 % of 234, coral near 91.1 % of 719, mate near 80.0 % of 5, young at
night 90.9 % of 519. (Plan 5b's network: 93.1 and 87.1 %, without the last kind.)

**Young caught** (`watch_young` in `crab_probe.rs`): the smallest tank, 20 settlers at drawn shelters
beside 2 grown crabs, 20:00 to 01:00; animals of their own kind caught, seeds 7, 8, 9:

| network | reserve 0 | mean | reserve 0.7 | mean |
|---|---|---|---|---|
| 5b's | 11, 10, 8 | 9.7 | 11, 12, 11 | 11.3 |
| new | 6, 5, 9 | 6.7 | 5, 4, 7 | 5.3 |

The new network lowers the count, by more than half with a reserve. It does not hide them well: on
average only 2 to 3 of the 20 were in a shelter at a time (1.9 to 2.9 at reserve 0.7, 5b's network
1.9 to 2.9 too). Why was not looked into; nothing was tuned. This is a hard case, 22 crabs in the
smallest tank; the 30-day check counts the young caught in the default tank.

## Patch 5c: speed and suites (2026-12-24)

Default tank (`reef new --seed 7 --start-unix 0`) with the pair its live rock now brings, and the
same without crabs (patch 5b's speed tank); `reef bench --steps 4320 --threads 2`, half a tank day,
side by side, while the food measurement ran on 4 other threads: **17.96 ms a step with the pair,
17.94 without (1.00).** Worst steps 132 and 113 ms.

Both normal suites and the page's client tests: all passed in 182 s (limit 8 minutes), with the same
measurement running beside them. On the finished program (d9d222a), with nothing beside: 162 s.

## Patch 5c: the food of larvae in a tank of three weeks (2026-12-24)

Default tank of seed 7 without crabs, kept as in patch 4's check (lamp 1,000, 0.18 g a day in two
meals), 20 tank days on 4 threads (`watch_food` in `crab_probe.rs`). Food is the drifting cells and
the particles (`PomC`) of the open water, mol C per m³. **F, the mean of days 11 to 20, is
1.83e-2.** The books' drift was at most 2.6e-13.

| day | cells | particles | together | lowest hour | highest hour |
|---|---|---|---|---|---|
| 1 | 1.298e-4 | 5.242e-3 | 5.371e-3 | 7.906e-5 | 1.220e-2 |
| 2 | 4.147e-4 | 9.983e-3 | 1.040e-2 | 6.697e-3 | 1.527e-2 |
| 3 | 6.660e-4 | 1.108e-2 | 1.175e-2 | 8.165e-3 | 1.628e-2 |
| 4 | 8.507e-4 | 1.147e-2 | 1.232e-2 | 8.808e-3 | 1.667e-2 |
| 5 | 9.870e-4 | 1.158e-2 | 1.257e-2 | 9.072e-3 | 1.687e-2 |
| 6 | 1.089e-3 | 1.163e-2 | 1.272e-2 | 9.220e-3 | 1.703e-2 |
| 7 | 1.169e-3 | 1.175e-2 | 1.292e-2 | 9.345e-3 | 1.728e-2 |
| 8 | 1.225e-3 | 1.122e-2 | 1.244e-2 | 8.857e-3 | 1.689e-2 |
| 9 | 1.307e-3 | 1.247e-2 | 1.377e-2 | 1.015e-2 | 1.848e-2 |
| 10 | 1.392e-3 | 1.381e-2 | 1.520e-2 | 1.152e-2 | 1.987e-2 |
| 11 | 1.511e-3 | 1.484e-2 | 1.635e-2 | 1.303e-2 | 2.069e-2 |
| 12 | 1.685e-3 | 1.476e-2 | 1.645e-2 | 1.316e-2 | 2.062e-2 |
| 13 | 1.948e-3 | 1.435e-2 | 1.629e-2 | 1.277e-2 | 2.072e-2 |
| 14 | 2.282e-3 | 1.425e-2 | 1.653e-2 | 1.306e-2 | 2.097e-2 |
| 15 | 2.609e-3 | 1.323e-2 | 1.583e-2 | 1.220e-2 | 2.061e-2 |
| 16 | 3.029e-3 | 1.346e-2 | 1.649e-2 | 1.271e-2 | 2.135e-2 |
| 17 | 3.482e-3 | 1.378e-2 | 1.726e-2 | 1.307e-2 | 2.253e-2 |
| 18 | 4.062e-3 | 1.538e-2 | 1.944e-2 | 1.436e-2 | 2.563e-2 |
| 19 | 4.728e-3 | 1.841e-2 | 2.314e-2 | 1.853e-2 | 2.877e-2 |
| 20 | 5.298e-3 | 1.942e-2 | 2.472e-2 | 2.067e-2 | 2.958e-2 |

## Patch 5c: the 30-day check (2026-12-24, run once): learning does not pay

`crab_check` at 803fe26: default tank, 8 crabs, 6 Pocillopora frags, seeds 7, 8 and 9, each with
learning crabs and with the same crabs not learning; six runs at once on 2 threads each, 3.2 h.
Books' drift at most 2e-12. The conditions are the design's section 9, coded before any result.

**1. Learning crabs gain more in every seed and by a tenth pooled: FAILED.** Gain over 30 days, mol C:

| seed | learning | not learning | difference |
|---|---|---|---|
| 7 | -3.43e-3 | -2.65e-3 | -7.8e-4 |
| 8 | -6.82e-3 | -7.06e-3 | +2.4e-4 |
| 9 | -3.35e-3 | -3.68e-3 | +3.3e-4 |
| together | -1.361e-2 | -1.339e-2 | -1.6 % |

**2. Outside by day at most a fifth of the night, days 1 to 3: passed** (by day 0.4 to 5 %, by night
59 to 66 %; ratio 0.01 to 0.08). In the last five days they were also out for 20 to 47 % of the hours around noon.

**3. No prey below a tenth of patch 3's day 30: passed by head count** (copepods 272 to 699 %,
worms 37 to 46 %, amphipods 33 to 74 %). The count hides that the grown amphipods in the open fell
from 47 to 69 on day 1 to 9 to 22 on day 30; most of the rest are small or in the pools.

What the records show about the cause (read from the lines, not tested by a run):

- Learning crabs caught more prey carbon (25, 47 and 44 % in seeds 7, 8 and 9; 38 % together) and
  did not gain by it.
- What all crabs caught fell from 2.1e-3 to 6.4e-3 mol C a day (days 1 to 5) to 0.6e-3 to 1.5e-3
  (days 26 to 30); upkeep needs about 2.3e-3 of prey a day for eight. In days 1 to 15 crabs caught 476 to 918
  amphipods of about 1,200. The mean amphipod caught shrank from about 7e-5 to 2e-5 to 3e-5 mol C.
- A crab with a full reserve goes on hunting, and what its body cannot hold leaves as dissolved
  matter (`body.rs`, "a reserve beyond what the body holds"). Up to 5 of 8 crabs were near full in
  days 2 to 15. The learning crabs' budget lacks 6e-3 to 18e-3 mol C, as this would explain; the
  overflow itself was not recorded.
- The check holds 8 crabs; live rock brings 2.

| run | prey caught, mol C | crabs alive | matings | broods | hatched | settled |
|---|---|---|---|---|---|---|
| 7 learning | 8.51e-2 | 8 | 3 | 0 | 0 | 0 |
| 7 not | 6.81e-2 | 8 | 3 | 2 | 1 | 0 |
| 8 learning | 7.84e-2 | 7 | 2 | 2 | 0 | 0 |
| 8 not | 5.32e-2 | 7 | 2 | 1 | 1 | 0 |
| 9 learning | 6.89e-2 | 8 | 2 | 1 | 0 | 0 |
| 9 not | 4.77e-2 | 8 | 2 | 0 | 0 | 0 |

Larvae: both hatched broods (1,300 each) grew (2.5e-7 to 4.7e-7 and 5.1e-7 mol C each in two days),
so they found food, but about 99 % were lost each day and none was left on the third. Corals and
anemones caught 1,005 and 1,096 of them (the crab species' `caught` less `by_crabs`).

Nothing was changed after the result. The lines, the judge and the tanks of days 3 and 30 are kept
in `.superpowers/check5c` (not in git).

## Patch 5c: causes, measured on the check's saved tanks (2026-12-24)

A scratch test, not kept in the code, on copies of the tanks; at most 3 tank hours each, from midnight.

**Full crabs waste their catch.** Tanks of day 3, every crab's reserve set, 3 night hours:

| tank | reserve, of the fullest | caught, mol C | bodies gained, mol C |
|---|---|---|---|
| 7 learning | 1.0 | 1.64e-3 | -9.1e-5 |
| 7 learning | 0.3 | 1.47e-3 | +8.8e-4 |
| 9 learning | 1.0 | 4.13e-4 | -1.7e-4 |
| 9 learning | 0.3 | 8.47e-4 | +4.2e-4 |

**Pocillopora eat the larvae.** 1,300 larvae put into the tanks of day 30 (6 Pocillopora; 28
Aiptasia in seed 7), one hour, as a loss rate a day:

| tank | all corals | without Aiptasia | without Pocillopora |
|---|---|---|---|
| 7 not learning | 4.9 | 4.7 | 0.45 |
| 8 not learning | 4.5 | 4.4 | 0.39 |

A rate of 4.7 a day leaves 1 in 100 after a day, as in the check; 0.4 leaves two thirds.

## Patch 5d: do full crabs still waste their catch? (2026-12-24)

The measurement of the section above again: tanks of day 3 of the first check, learning crabs, every
crab's reserve set full, 3 night hours. "Given off" is the new count `over_c`.

| tank | program | caught, mol C | given off, mol C | fullness after |
|---|---|---|---|---|
| 7 | 5c | 1.64e-3 | not counted | |
| 7 | falling appetite only | 6.80e-4 | 3.43e-4 | |
| 7 | and only what it has room for | 1.03e-4 | 0 | 0.977 |
| 9 | 5c | 4.13e-4 | not counted | |
| 9 | falling appetite only | 5.37e-4 | 2.22e-4 | |
| 9 | and only what it has room for | 1.48e-4 | 0 | 0.981 |

The plan asked for a catch at least 80 % lower and less than a tenth given off. The second is met.
The first is met in tank 7 (94 %) and **missed in tank 9 (64 %)**: there the crabs' catch, about
1.0e-4 mol C once digested, is less than half of the 2.3e-4 or so that eight active crabs burn in
three hours. The bar had left out that a full crab must replace what it burns.

Trial hour of the six half tanks of the second check: books closed to 3e-14, 4 crabs and 3 frags
in each, same start for both runs of a seed.

## Patch 5d: the second 30-day check (2026-12-24, run once): learning does not pay, and crabs get stuck

`crab_check` at edc083d with `HALF=1`: half tanks (108 cells, 4 crabs, 3 Pocillopora frags, 0.09 g of
food a day), seeds 10, 11 and 12, each learning and not; six runs at once on 2 threads each, 70 min.
Books' drift at most 5e-13. Same conditions as the first check, prey reference halved.

**1. Learning crabs gain more in every seed and by a tenth pooled: FAILED, in all three seeds.**
Gain over 30 days, mol C (four crabs start with about 1.8e-2):

| seed | learning | not learning | difference |
|---|---|---|---|
| 10 | +8.26e-4 | +1.218e-3 | -3.9e-4 |
| 11 | -1.64e-4 | -1.0e-5 | -1.5e-4 |
| 12 | +1.044e-3 | +1.384e-3 | -3.4e-4 |
| together | +1.706e-3 | +2.592e-3 | -8.9e-4 (-34 %) |

The percentage is large because the gains are small: the difference is about 1.6 % of the crabs'
starting carbon. The pooled difference changed sign many times during the run (-2.3e-3 on day 2,
+1.1e-3 on day 25, -8.9e-4 on day 30). So the check shows no benefit; it does not prove harm.

**2. Outside by day at most a fifth of the night, days 1 to 3: FAILED, narrowly, in seed 11** (0.26
learning, 0.23 not; limit 0.20). The other four runs gave 0.01 to 0.13. It fails with and without
learning, so learning is not the cause; see "stuck" below.

**3. No prey below a tenth of the reference on day 30: passed** (copepods 506 to 670 %, worms 23 to
41 %, amphipods 17 to 28 %). Mid-run the worms fell to 160 to 292, 2 to 4 % of the reference, and
recovered. Grown amphipods in the open fell to 3 to 35 by day 30.

Findings:

- **5d's change works**: given off at most 1.1e-4 mol C a run, of 2.4e-2 to 3.5e-2 caught. The
  crabs gained this time in four of six runs; all 24 lived.
- **Learning crabs hunt much more and catch little more.** Together against their twins: 82 % more
  time at hunting, 9 % less at grazing, 11 % more time outside; 4.6 % more prey carbon, 3.0 % more
  food in all, 4.2 % more burnt.
- **Learning did not teach full crabs to hide.** Above 0.8 of the fullest reserve, learning crabs
  were outside 66 to 74 % of the time (twins 64 to 67 %).
- Broods 3, 3, 4, 4 in seeds 11 and 12, none in seed 10; 11,700 larvae hatched, none settled; corals caught
  9,768 of them.

### Crabs that want to hide get stuck outside

In lit hours crabs were often outside while they had chosen to shelter. Least share of all lit
crab-minutes (outside, less those with any other choice):

| run | days 1-3 | days 4-15 | days 16-30 |
|---|---|---|---|
| 10 learning / not | 0.1 / 8.4 % | 10 / 19 % | 11 / 11 % |
| 11 learning / not | 16 / 16.5 % | 46 / 51 % | 16 / 4.7 % |
| 12 learning / not | 0.1 / 8.4 % | 13 / 4.6 % | 11 / 11 % |
| first check, all six | 0 to 4.2 % | 1.8 to 5.6 % | 1.3 to 4.5 % |

Copies of five saved tanks were run on for 13 tank hours with a scratch probe (kept in
`.superpowers/check5d/stuck`, not in the code). In four of them crabs stood in one place for hours
trying to reach a shelter: in seed 11 without learning, day 11, three crabs stood at the same spot
in the rock layer from about 09:00 until the probe ended at 13:00, all heading for the same shelter.

**Cause** (`animal/crab.rs`, `to_shelter`, `nearest_shelter`): the nearest shelter is chosen in a
straight line, whether or not a way leads there. Rock in between holds the crab back. After 10
minutes it forgets that shelter, then picks the same one again, as it is still the nearest. Crabs also
hunted for hours at the same spots, perhaps for the same reason (`Walker::go` is used for prey
too); that was not tested.

What this means for the result: condition 2 fails by it in seed 11 (at least 16 of the 17 % outside).
The stuck crabs burn energy for nothing and learn from rewards that do not come from their choice, in learning runs
and twins alike, so the comparison is noisier. **Whether learning would pay without it is not known.**
The first check had the fault too, less often; its result stands as recorded.

Later in the run (days 16 to 30) crabs are out by day mostly by choice, 39 to 53 % of the time;
that is the written behaviour of a starving crab and not this fault.

Nothing was changed after the result.

## Patch 5: crabs find their way (2026-12-27)

**The cause was found to be narrower than written above.** It is not rock in between: a crawler that
heads straight cannot turn round the edge of a step of a single cell (6 mm) in sand or rock. New tanks have
such steps too. Measured with a scratch test, not kept in the code, in new half tanks of seeds 10, 11 and
12, still water, crabs put on random places (300 a kind of place) and told to shelter for an hour:

| share that had chosen a shelter and was not in it after an hour | before | after |
|---|---|---|
| from the rock's outline and the sand of its layer | 10, 5, 9 % | 0, 0, 0 % |
| from the front sand | 20, 14, 22 % | 0, 0, 0 % |
| from the front pane | 46, 46, 40 % | 0, 0, 0 % |
| from the rock's face | 0, 0, 0 % | 0, 0, 0 % |

**Males had the same fault on the way to a female**: from random places on the rock layer's outline,
at most 90 cells away, 63, 54 and 70 % came to her within half an hour before, and all after.

**Hunting did not have it**: eight crabs a tank that only hunted for two night hours stood still for
five minutes with prey in sight but out of reach in 0 % of the time. Exploring and
grazing crabs roam. These are left as they were.

### The third 30-day check: written before it is run

As the second check in everything (`HALF=1`, seeds 10, 11 and 12, learning and not, 30 days, the same
three conditions), but with crabs that find their way, so that the two can be compared. Asked for by
the owner on 2026-12-27.

## Patch 5: the third 30-day check (2026-12-27, run once): learning ahead in two of three seeds, so failed

`crab_check` with the code of 69b1389, as written above; six runs at once on 1 thread each of 4 cores,
2.4 to 2.8 h. Books' drift at most 5e-13. All 24 crabs lived.

**1. Learning crabs gain more in every seed and by a tenth pooled: FAILED, in seed 11.** The pooled
half is met. Gain over 30 days, mol C:

| seed | learning | not learning | difference |
|---|---|---|---|
| 10 | +9.07e-4 | -6.96e-4 | +1.60e-3 |
| 11 | +8.65e-4 | +1.275e-3 | -4.1e-4 |
| 12 | +2.229e-3 | +5.42e-4 | +1.69e-3 |
| together | +4.001e-3 | +1.122e-3 | +2.88e-3 (+257 %) |

The percentage is large because the gains are small: the difference is about 5 % of the crabs' starting
carbon (1.6 % the other way in the second check). Three seeds do not prove a gain: the differences
scatter as widely as their mean.

**2. Outside by day at most a fifth of the night, days 1 to 3: passed** (ratio 0.01 to 0.02 in all six;
0.01 to 0.26 in the second check).

**3. No prey below a tenth of the reference on day 30: passed** (copepods 489 to 611 %, worms 21 to 39 %,
amphipods 18 to 31 %). As before the worms fell in between, to 2.3 to 4.1 %, and recovered.

Findings:

- **Crabs no longer get stuck.** The least share of lit crab-minutes spent outside while sheltering was
  chosen is 0 to 0.2 % on days 1 to 3, 0.1 to 0.3 % on days 4 to 15 and 0.5 to 0.6 % after (second check: up to 51 %).
- **Seed 11 turned on its last day.** Until day 29 its learning crabs led by 2.3e-3. On day 30 the twins
  caught 119 amphipods (4.2e-3 mol C); the grown ones in the open, 67 for days, fell to 1. The learning
  crabs' tank had 2 or 3 left from about day 26. The condition is judged on day 30 and counts as written.
- From day 6 to 30 the learning crabs were ahead on 21, 24 and 20 of 25 days (seeds 10, 11, 12). Days
  of one tank are not independent.
- Together, learning crabs caught 27 % more prey carbon than their twins and ate 7 % more in all.
- Matings 2 and hatched broods 3 a run in seeds 11 and 12, none in seed 10. 15,600 larvae hatched, none settled.

Nothing was changed after the result. **The owner accepted patch 5 with learning on (2026-12-27), knowing
that the first condition failed in seed 11.** The condition itself stands as written.
