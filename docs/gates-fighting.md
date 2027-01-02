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

**First try, 2027-01-02: broken off on day 1 of seed 13, for faults in the program.** In the run of six, fish attacked each other for 10,000 of 44,000 steps without end, and in
the others they threatened each other for hours. Nothing in the body ended a fight, a neighbour resting in its own hole counted as one that wants the fish's hole, and the learning overshot. Corrected
and tried for one day on seed 7, which is not in the test, the attacks are short again. Conditions, tanks and food are unchanged; all twelve runs start anew. The data of the
broken-off runs: `fighting/early-test/broken-off/` in the project's files.
