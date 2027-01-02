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

**Result, 2027-01-02: missed.** All twelve runs went the full five days. Attacks by each condition:

| | seed 13 | seed 14 | seed 15 | |
|---|---|---|---|---|
| 1. on a fish as heavy or lighter, of all | 679 of 791 (86 %) | 724 of 843 (86 %) | 497 of 921 (54 %) | missed in all |
| 2. middling, day 1 and day 5 | 41, 31 | 45, 14 | 51, 34 | held in 14 only, where one of the three fish was dead by then |
| 3. scarce, middling, plenty | 177, 156, 143 | 169, 162, 155 | 203, 183, 187 | missed in all |
| 4. per fish and day, middling and six | 10.4, 11.7 | 11.3, 12.2 | 12.2, 11.7 | held in 15 only |

Recorded: 0 to 5 bites a day, no quarrel without end. One fish died in all four runs of seed 14, in the same step, and one in the run of six of seeds 13 and 15 each. None was starving; each carried 3 to 7 %
harm a day, which here only bites leave (the fish on top carries none).

What the data show:

- A first lucky win lasts. In seed 15 the second fish, 30 % lighter, ruled over the heaviest in all three runs of three, because what is remembered of a rival (up to 2) outweighs the
  difference in weight (0.35 there). Wild grammas keep a strict order of size. In the runs of six the lighter attackers weighed 61 to 90 % of their targets.
- The loser comes back. It makes off when attacked, but where it goes next does not depend on where it was beaten.
- The meals did not make food scarce. The fish live on the tank's small animals as well, and their reserves were alike in all runs. In a look at seed 13 until 16:40 of day 1, 42 of 63
  attacks were (also) about a hole.
- That six fish fight less each was a guess of the design, from keepers' advice; no source gives a number. There were 4 or 5 holes for the
  six, and the design itself says that fish fight more where holes run short.

### The repeat

**What changed after the miss, 2027-01-02** (reasons in `docs/params-changelog.md`):

- How a difference in weight reads, and how much remembered fights can shift that, now follow contests of swordtails (Beaugrand et al. 1996). No rule says who wins: a lighter fish may still attack, and
  a fish that lost may still try.
- A fish remembers where it was beaten or bitten, and goes there less, until it has been there in peace or has forgotten it.
- A bite injures 25 times less (`bite_injury` 0.5 to 0.02). Before, harm and healing together made one bite of an equal in 20 deadly, which no group could live with for long; now it is one in 500. This number
  is an assumption and was set before the repeat, from how groups last, not from its deaths.

**Conditions, written before the repeat.** Same tanks, seeds, days and fish. Middling and six as before, with the tank's small animals. Scarce, middling and plenty are run without small animals as well (`PREY=0`), so that
only the meals feed the fish. All three, in all three seeds:

1. as before, of the five runs together;
2. as before, in the middling run with small animals;
3. in the runs without small animals, in the two hours after the meals (10 and 16), over the five days more attacks in the middling run than in the scarce and than in the plentiful one.

The old condition 4 (six fight less each than three) no longer decides: it rested on no source, and six fish for 4 or 5 holes lack holes, where the design expects more fights. It is counted as first written all the same. Deaths
are recorded on their own.

**Result of the repeat, 2027-01-02: one condition held, two missed.** Fifteen runs, all five days long:

| | seed 13 | seed 14 | seed 15 | |
|---|---|---|---|---|
| 1. on a fish as heavy or lighter, of all | 656 of 672 (98 %) | 639 of 649 (98 %) | 711 of 715 (99 %) | held in all |
| 2. middling, day 1 and day 5 | 47, 34 | 36, 39 | 39, 32 | missed in all |
| 3. scarce, middling, plenty, hours after meals | 5, 16, 43 | 5, 12, 36 | 10, 10, 44 | missed in all: the more food, the more attacks |
| old 4. per fish and day, middling and six | 11.9, 11.0 | 12.2, 10.8 | 12.3, 11.4 | as first written it would have held in all |

**Deaths: none in 15 runs** (before: 6 in 12), and no fish carried more than 0.5 % harm a day. That follows from the lower `bite_injury`, which is an assumption, so it is no evidence for it. Three fish gave each other 0 to 9 bites in the five days, about as
many as before.

What the data show:

- The order of size stands from the first day, so there is little left to settle, and the chasing goes on: about 12 attacks per fish and day where there are small animals to eat, 2 to 6 where there are none.
- Attacks follow the food in sight. Even the plentiful meal drifts by in portions, so at any moment there is seldom enough in sight for two. The falling side of the curve was not reached.
- Conditions 2 and 3 were taken from other fish (damselfish, cichlids). For grammas only the order of size and the chasing over feeding places are reported, and both are seen here.

The owner accepted the fighting as it is on 2027-01-02, with these two conditions recorded as missed.

## A group of grammas among the others, 30 days (step 2)

**Written 2027-01-02 before any run of it.** `a_group_of_grammas` in `crates/reef/tests/fish_check.rs`.

- Tanks: the three half tanks of the gramma's 30-day check as they stood on day 30 without a fish (seeds 10, 11, 12: crabs, corals, anemones, copepods, amphipods, bristle worms, snails). Each for 30 days twice: with three grammas and
  with six, as a keeper buys them: all of one size, set in together. Fed as the page advises.
- **Living together:** on day 30 at least two of three and four of six are alive, in every tank.
- **No quarrel without end:** on no day a fish spends more than one step in twenty threatening or attacking.
- **Prey:** on day 30 no species they hunt (copepods, amphipods, bristle worms) is below a tenth of its number at the start.
- Recorded without a condition: deaths and the state before them, attacks by pair and day, bites, who is without a hole, growth, water.
- A failed condition goes to the owner before anything is changed. The shop's advice is written from the result.
