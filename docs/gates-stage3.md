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
