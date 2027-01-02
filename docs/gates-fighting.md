# Checks of fighting between animals

Design: `docs/superpowers/specs/2027-01-02-fighting-design.md`.

## The gramma's early test (step 1)

**Conditions, written on 2027-01-02 before the first run.** `crates/reef-core/tests/fighting_check.rs`, `rivals`. Half tanks (65 cm) of seeds 13, 14 and 15, five days
each, two meals a day at 10:00 and 16:00, no crabs. Each tank four times:

| run | grammas, in weights of the bought one | food in a meal, in what all their guts hold |
|---|---|---|
| scarce | 1, 0.7, 0.45 | 0.03 |
| middling | the same | 0.5 |
| plenty | the same | 3 |
| six | 1, 0.9, 0.8, 0.7, 0.55, 0.45 | 3 |

An attack is counted when a fish begins one; going on with it in the next steps is the same attack. All four, in all three seeds:

1. at least nine of ten attacks of the four runs together go to a fish as heavy or lighter;
2. in the middling run fewer than half as many attacks on day 5 as on day 1;
3. over the five days more attacks in the middling run than in the scarce and than in the plentiful one;
4. fewer attacks per fish and day in the run of six than in the middling run.

Recorded without a condition: deaths, bites, harm, what each fish knows of the others, hours without a hole. A failed condition goes to the owner before anything is changed.
