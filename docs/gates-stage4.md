# Stage 4: gates

## The early learning test (part 2)

**Conditions, written 2026-12-28 before any run of it.** From the design
(`superpowers/specs/2026-12-27-stage4-royal-gramma-design.md`, Checks), with what it left open settled:

- Half tank (65 cm, 108 cells), seeds 10, 11 and 12, new, no crabs, corals, anemones or snails. One gramma of 5 cm, on
  its own network and learning, meals at 10:00 and 16:00, together 10 % of its carbon at the start a day.
  21 days, the last without food. Each seed once with the memory and once as a twin whose memory stays empty.
- Its hole: of those at least 25 cm along the tank from the middle of the feeding ring, the nearest to it.
  (First written as 25 cm in a straight line. A trial of three days on seed 7, which is no seed of the test,
  showed that this takes a hole right under the ring, inside "the spot", so that a fish in its bed counts as
  waiting for food. Changed the same day, before any seed of the test was run.)
- **At the spot**: within 10 cm of the ring's middle along the tank and in the upper half of the water.
- **Before a meal**: 9:30 to 10:00 and 15:30 to 16:00. **Other lit hours**: the lamp above 10 umol, two hours or
  more from both meals. Shares of all steps of days 15 to 21 together.
- **Passed** if in every seed the fish's share before meals is above 0, at least twice its own share at other
  lit hours, and at least twice its twin's share before meals. A fish that dies fails its seed.
- Reported beside it, not a condition: the twin's own share at other lit hours. The lamp starts at 8:00, so the
  other lit hours are 12:00 to 14:00 and 18:00 to about 19:00, all sooner after a meal than the half hours before one:
  hunger alone could move a fish without a memory too, and only the twin shows whether it does.
- A failed condition goes to the owner before anything is changed.

Run by `crates/reef-core/tests/gramma_check.rs`.

### Result, 2026-12-28: passed as written

Days 15 to 21 together, share of the time at the spot (data: the project's `gramma/learning-test/`):

| seed | fish, before meals | fish, other lit hours | twin, before meals | twin, other lit hours |
|---|---|---|---|---|
| 10 | 1.00 | 0.022 | 0.079 | 0.002 |
| 11 | 0.24 | 0.024 | 0.001 | 0.003 |
| 12 | 0.21 | 0.013 | 0.001 | 0.000 |

All six fish lived without harm, held their weight, and kept their hole; books within 4e-13.

**What the condition does not say.** The time is learned in every tank: before meals the fish was at "wait" for
nearly all of the half hour. The place is learned well in seed 10 only. In seeds 11 and 12 the fish mostly waited at another
place at the surface, because drifting food is seen there too and its memory expects almost the same at
three or four surface places (0.045 to 0.057), so that small differences decide from day to day. In seed 12
the ring's own place even stands behind its neighbours. In seed 10 the fish waited in the place next to the ring's, which
is within 10 cm of it. Nothing was changed after the run.

Before the run a first start of it was stopped with no data written, to put right what the code's review had found.

## The early learning test, second time

**Conditions, written 2026-12-28 before any run of it.** The fish now remembers only where food was when it came into
sight (`params-changelog.md`). Everything is as in the first test, but for the tanks: **seeds 13, 14 and 15**, which no
fish has been in. Reported beside it, not a condition: in how many of the 14 half hours before meals of days
15 to 21 the fish was at the spot for most of the time.

**A tank exchanged, written 2026-12-28 23:45 UTC, before the verdict on seeds 13 and 14 was computed (single days of
theirs had been looked at to follow the run) and before any run of the new tank.** Seed 15 could not be
started: the test puts the fish into a hole at least 25 cm to the side of the feeding ring, and that tank's farthest is 22.5 cm
away. No step of it was simulated. The distance stays; the third tank is the next seed that has such a hole, **seed 16**
(32.1 cm). Nothing else changes.

### Result, 2026-12-29: passed as written, with seed 16 for seed 15

Days 15 to 21 together, share of the time at the spot (data: the project's `gramma/learning-test-2/`):

| seed | fish, before meals | fish, other lit hours | twin, before meals | twin, other lit hours | most of the half hour at the spot |
|---|---|---|---|---|---|
| 13 | 0.98 | 0.062 | 0.067 | 0.001 | before 14 of 14 meals |
| 14 | 1.00 | 0.071 | 0.104 | 0.045 | before 14 of 14 meals |
| 16 | 1.00 | 0.072 | 0.195 | 0.030 | before 14 of 14 meals |

All six fish lived without harm, held their weight and kept their hole; books within 1e-12. The place is now
learned in every tank, from the second day on, and the ring's own place is the strongest in the memory at 9:30 on each of
these days.

**What it does not say.** The fish of this test neither hunted nor startled, and had the network of part 2. The whole fish (part 3: a new
network, prey, startling) has run for some hundred steps only, not for days. Its cost: 1.6 and 2.9 % more time a step in two
short measurements at noon.

## The gramma among the other animals, ten days (part 3)

**Written 2026-12-29 before any run of it.** The owner approved a run over several days with prey and asked how the fish
interacts with the other species. This is a look, not the 30-day check of the design, which stays for part 4.

- Tanks: the saved half tanks of the crab's third 30-day check at day 20 (seeds 10, 11 and 12, learning crabs), carried over to
  format 29: grown in, with 4 crabs, 3 Pocillopora, 12 to 20 anemones, copepods, amphipods and bristle worms. Three snails are
  added to each. Each runs 10 days with a gramma as the shop sells it and 10 days without, fed as the page advises (with the
  fish more food, in two meals). A smoke run of 30 steps came before, to try the program.
- Reported for each species: its number and carbon at the start and on day 10 with and without the fish, and what the fish, the
  crabs, and the corals and anemones caught. For the fish: alive, carbon, share of the dark hours in its hole, share of the half
  hours before meals at the ring. The water's ammonia, nitrite, nitrate and phosphate.
- Marked as in the design's check: the fish has not lost carbon; in its hole at least 90 % of the dark hours; no prey species below a
  tenth of its number in the tank without the fish. Missing one goes to the owner before anything is changed.
- **How to read it.** Two runs of one tank drift apart by chance once anything in them differs. A species is said to be changed by the
  fish only if all three tanks agree in direction, and by luck alone they would one time in four.

Run by `crates/reef/tests/fish_check.rs`.

### Result, 2026-12-29: every mark met; the fish changed hardly anything in ten days

Data: the project's `gramma/among-others/`. Six runs, books within 2e-13. Day 10, seeds 10 / 11 / 12:

| species | with the fish | without | caught by the fish | by crabs, with the fish | by corals and anemones, with the fish |
|---|---|---|---|---|---|
| copepods | 28,213 / 36,217 / 32,107 | 26,488 / 35,039 / 32,066 | 2,303 / 4,012 / 4,086 | 7,674 / 6,374 / 7,001 | 55,177 / 63,632 / 76,331 |
| amphipods | 201 / 220 / 296 | 245 / 225 / 250 | 17 / 28 / 17 | 238 / 214 / 145 | none |
| bristle worms | 2,186 / 2,491 / 1,626 | 2,155 / 2,512 / 1,617 | 18 / 105 / 27 | 153 / 271 / 69 | none |
| crabs | 4 / 4 / 4 | 4 / 4 / 4 | none | | |
| snails | 3 / 3 / 3 | 3 / 3 / 3 | none | | |
| anemones | 18 / 20 / 24 | 18 / 20 / 24 | none | | |
| Pocillopora | 3 / 3 / 3 | 3 / 3 / 3 | none | | |

- **The fish:** alive and unharmed in all three, 5.7 / 6.7 / 5.7 % more carbon; in its hole for all but 0 to 2 of about 7,210 dark
  steps; at the ring for 92 / 90 / 87 % of the half hours before meals, nearly always from the second day on. Prey was
  8 / 16 / 12 % of the carbon it ate, the rest was keeper food.
- **No prey species is lowered by the fish** in all three tanks. Amphipods fell by a fifth to two fifths with and without it: the crabs take
  8 to 14 times as many as the fish.
- **Crabs' weight** with the fish against without: +1.7, +0.7 and -10 %. The tanks do not agree, so nothing can be said.
- **All three agree** in: more nitrate (5.4 to 6.3 against 3.2 to 4.1 umol/L) and phosphate with the fish. The tank gets 39 to 47 % more food then,
  so this is the fish and its food together. Crabs caught fewer worms with the fish, by 13 to 27 %.
- **What it does not say.** Ten days, three tanks, a small fish. A grown one needs about four times the food. The 30-day check of part 4 stands.

## Does hunting move how readily copepods hide? The small run (part 4)

**Written 2026-12-29 before the runs.** Seen before: a trial of two days on seed 9, to check the program and the strength of the hunter.

- Smallest tank (75 cells, 0.3 m), newly set up, no corals or anemones, fed twice a day, 20 days, seeds 1, 2, 3. Without a fish, and with a
  gramma made to never miss and never be full. That is far stronger than the real one.
- **Moved** means, for a dial of a species on day 20 (mean of its logarithm over all animals): with the hunter it is further toward hiding
  (comes out less, goes in sooner) than without in all three seeds, and the mean difference is at least twice the spread (standard deviation)
  between the three tanks without a hunter. The size is reported too: a change of a few per cent cannot show in the
  design's proof with 500 copepods. A species that dies out in a tank gives no answer there.
- **Cost of hiding:** two tanks without a fish (seeds 1, 2) whose copepods and amphipods all start three times as shy, coming out a third as
  readily and going in three times as fast. Their numbers, births and reserves against the same tanks with the usual start.
- If nothing moves, the same tanks run once more with `animal.mutation_sigma` = 0.2, to tell too little variation from the averaging
  in hiding places. That is for the owner's decision and changes no number of the tank.
- **Changed 2026-12-29, 12:19 UTC,** with the first four tanks done or nearly so and no dial in them more than 2 % from its start: in place of the runs with
  more mutation, a trial of the likely remedy, since it says more. In it hiding places keep the differences between their animals (a mean and a
  variance), the bolder come out more often, and the first animals differ from one another by 30 % (spread of the logarithm; author's
  guess: a water flea population in the wild held much heritable difference in how it avoids fish, heritability 0.2 to 0.6, Cousyn et al. 2001,
  PNAS, but that gives no number for this spread). Seeds 1, 2, 3 with and without the same hunter, judged as above.
  The first tank of this trial was stopped on day 12 and all six run anew: those coming out of a hiding place with less than one whole animal, as most
  are, were not the bolder ones as meant.
- **Expected:** little. Only a mutation of 5 % sets apart those that come out of one hiding place, so even if every
  death were the fish's, a generation of about ten days could shift a dial by some 0.3 %.

Run by `crates/reef-core/tests/hiding_check.rs`.

### Result, 2026-12-29: nothing moves; with differences kept, amphipods answer to the hunter and copepods do not

Data: the project's `gramma/hiding-run/`. Books within 3e-13. Change of the mean dial from its start on day 20, in %, seeds 1 / 2 / 3:

| run | dial | copepods, no fish | copepods, hunter | amphipods, no fish | amphipods, hunter |
|---|---|---|---|---|---|
| as built | comes out | 0.5 / 0.1 / 0.4 | 1.6 / 0.4 / 0.0 | 0.1 / 0.7 / 0.9 | 0.3 / 1.8 / 0.1 |
| as built | goes in | 0.5 / -0.3 / -0.8 | 0.7 / 1.5 / 0.2 | 1.0 / 2.1 / 1.7 | 1.3 / 1.5 / 0.1 |
| differences kept | comes out | -16 / -19 / -21 | -18 / -13 / -16 | -0.2 / 9.0 / 4.4 | -5.7 / -4.0 / -6.4 |
| differences kept | goes in | 1.9 / -0.6 / -1.6 | 4.2 / 5.9 / -1.1 | 1.1 / 3.6 / -2.1 | 3.9 / 5.5 / 5.1 |

(Hundredths of the logarithm, so nearly per cent.)

- **As built: not moved,** for no dial of either species.
- **Differences kept:** by the condition, how readily amphipods come out moved (mean difference -9.7, twice the spread 9.1: just met), and how
  quickly they go in did not (4.0 against 5.7). Copepods come out less in every tank, with the hunter no more than without.
- **Hiding costs copepods nothing here, it pays.** Started three times as shy, they were 19,700 / 17,000 on day 20 against 8,600 / 9,200. Those
  outside starve: over the first three days of seed 1 their reserve was 0.1 to 0.8 % of their carbon, of the hidden ones 5 % on day 3. Shy amphipods were
  323 / 448 against 469 / 430: no clear direction.
- **For the proofs:** by these numbers the design's second proof would show copepods that hide more in both groups.
- **What it does not say.** Young tanks whose copepods were still multiplying, so the crowded, hungry hiding place of the design was not seen; no
  corals; a hunter much stronger than a gramma; a guessed 30 % of first differences.

### Again, with the faults outside put right

**Written 2026-12-29 before the runs.** The copepods outside starved by a fault, not by nature (`docs/params-changelog.md`, same day). Seen before: eight hours
of two grown-in tanks, in which copepods on surfaces outside now gain as much as hidden ones. Same tanks, seeds and hunter, places that keep the
differences, 30 % of first differences, 20 days, judged as above; and the two tanks without a fish started three times as shy, against the
same seeds without a fish and with the usual start.

#### Result, 2026-12-29: moved, in both species, and only where the hunter was

Data: the project's `gramma/hiding-run/` (`d_*`, `e_*`). Change of the mean dial on day 20, hundredths of the logarithm (nearly %), seeds 1 / 2 / 3:

| dial | copepods, no fish | copepods, hunter | amphipods, no fish | amphipods, hunter |
|---|---|---|---|---|
| comes out | 4.6 / -0.7 / -2.3 | -7.2 / -9.9 / -9.2 | -0.7 / 4.3 / 2.9 | -2.0 / -15.8 / -2.0 |
| goes in | 0.6 / -1.6 / 0.7 | 3.5 / 1.8 / 3.3 | 4.3 / 1.5 / 2.5 | -4.5 / 5.5 / 9.0 |

- **Copepods moved in both dials:** they come out less (mean difference -9.3, twice the spread 7.1) and go in sooner (3.0 against 2.6).
- **Amphipods moved in one:** they come out less (-8.7 against 5.1, most of it from seed 2); going in did not move.
- **Hiding is no longer clearly rewarded without a fish:** started three times as shy, copepods were 10,400 / 8,100 on day 20 against 6,500 / 7,500 with the
  usual start (before the correction 19,700 / 17,000 against 8,600 / 9,200), amphipods 370 / 550 against 590 / 450. Shyness did not rise there.
- Without a fish 24 to 45 copepods died in 20 days, where it had been 2,300 to 3,000. More than a thousand were caught by each hunter.
- **What it does not say.** The hunter never misses and is never full; a real gramma's effect will be smaller, and with 30 % of first differences, a
  guess, the change scales with their square. The ten days among other animals (above) were run before the correction: its numbers of prey no longer hold as they are.

## The whole fish among the others, 30 days (part 4)

**Written 2026-12-29 before any run of it.** The design's check, with what it left open settled. Seen before: 60 steps of each tank, to try the program.

- Tanks: the three saved half tanks of the ten-day look (seeds 10, 11, 12, crab check day 20: crabs, Pocillopora, anemones, copepods, amphipods, bristle
  worms), carried over to format 29, three snails added. Each for 30 days: with a gramma, without one, and with a twin whose memory
  stays empty, which the learning condition needs. So nine runs. Fed as the page advises for what lives there; day 30 without food.
- The fish starts in the hole the learning test would give it: the nearest to the feeding ring of those at least 25 cm from it along the tank.
- **Learning**, days 22 to 30 together, in every seed: the share of the half hours before 10:00 and 16:00 at the spot (within 10 cm of the ring along the
  tank, upper half of the water) is above 0, at least twice its own at other lit hours (lamp above 10 umol, two hours or more from both
  meals), and at least twice its twin's before meals.
- **The fish** is alive on day 30 and has no less carbon than at the start; in its hole for at least 90 % of the dark steps of the 30 days. In every seed.
- **Prey:** on day 30 no species it hunts (copepods, amphipods, bristle worms) is below a tenth of its number in the same tank without the fish, in any seed.
- Reported beside it, no condition: each species' number, carbon and causes of death; the mean hiding dials of copepods and amphipods; the water.
  A species is said to be changed only if all three tanks agree in direction, which luck alone does one time in four.
- A failed condition goes to the owner before anything is changed.

Run by `the_whole_fish` in `crates/reef/tests/fish_check.rs`.

### Result, 2026-12-29: every condition met, in every tank

Data: the project's `gramma/whole-fish/`. Nine runs, books within 4e-13. Days 22 to 30 together, share of the time at the spot:

| seed | fish, before meals | fish, other lit hours | twin, before meals | carbon of the fish over 30 days | in its hole, dark steps |
|---|---|---|---|---|---|
| 10 | 1.000 | 0.054 | 0.004 | +19 % | 1.0000 |
| 11 | 1.000 | 0.079 | 0.000 | +22 % | 0.9999 |
| 12 | 1.000 | 0.082 | 0.000 | +18 % | 1.0000 |

The fish were at the ring before meals from the second day on, day 30 without food included, unharmed, in the same hole on all 30 days. Day 30:

| species | seeds 10 / 11 / 12, with the fish | without | with the twin |
|---|---|---|---|
| copepods | 28,556 / 37,927 / 25,141 | 14,773 / 26,964 / 17,917 | 34,074 / 41,979 / 27,075 |
| amphipods | 182 / 144 / 306 | 309 / 218 / 300 | 99 / 128 / 223 |
| bristle worms | 826 / 657 / 1,435 | 793 / 646 / 1,381 | 810 / 631 / 1,415 |

- **All three tanks agree:** more copepods with the fish (its tank got 42 to 48 % more food), and more nitrate and phosphate. Its prey, 13 to 17 % of its food.
- **Amphipods** fell in all tanks but not alike: 41 and 34 % fewer with the fish in seeds 10 and 11, as many in seed 12. The crabs take 6 to 9 times as many
  as the fish. With the twin they are fewer in all three (by 26 to 68 %): a fish that does not wait at the ring gets 27 to 36 % of its food from prey.
- **Crabs, snails, Pocillopora:** none lost with the fish; anemones multiplied in every tank. **Cost of the fish:** 3 % more time (seed 12, run side by side). In seed 11 one crab died in the tank with the twin.
- **Hiding:** copepods come out 25 to 27 % less often on day 30 with and without the fish (mean dials -0.32 / -0.32 / -0.31 against -0.29 / -0.30 / -0.31):
  corals, anemones and crabs hunt them too, and take far more of them than the fish does. The share of the fish in it cannot be told apart here.
- **What it does not say.** A small fish; a grown one eats about four times as much. The tanks were grown in under the faults of the
  copepods outside (above), so their first days are a recovery: copepods rose to 80,000 to 127,000 and fell again.

## Do copepods adapt to a real gramma? 60 days (part 4)

**Written 2026-12-30 before any run of it.** The owner chose on 2026-12-30 to judge the design's copepod proof by the inherited hiding itself, in place of the
survival of 500 copepods facing a new fish: in the 30-day check the difference a gramma made was at most about 3 %. Seen before: 800 steps of seed 1, to try the program.

- Smallest tank (75 cells, 0.3 m), newly set up, no corals, anemones or crabs, 60 days, seeds 1, 2 and 3, each with a gramma as the shop sells it, on its own
  network and learning, and without. First differences of 30 %, as in every new tank. Two meals of 0.02 g a day in all; with the fish 10 % of
  its carbon a day on top, as the page advises.
- **Hiding** of an animal: its logarithm of "goes in" minus that of "comes out", which sets the share of time it is hidden. Taken over all copepods on day 60.
- **Adapted**, if in all three seeds the copepods hide more with the fish than without, and the mean difference is at least twice the
  spread (standard deviation) between the three tanks without a fish. A tank whose copepods or fish die out gives no answer, and then neither does the test.
- Reported beside it: both dials alone, the same for amphipods, numbers, and the course over time. Three seeds are weak evidence: luck alone makes all three
  agree one time in eight.
- **Expected:** a difference of a few per cent, so it may well fail. The strong hunter of the small run made 12 in 20 days. A failed
  condition goes to the owner before anything is changed.

- **Added 2026-12-30, 09:15 UTC,** with the six tanks on day 24 to 27 and the difference on day 24 seen to be 12.8 against 5.7 needed: three more tanks, the same seeds without a
  fish but with the fish's food (0.0415 g a meal), 60 days. The tanks with the fish hold two to three times the copepods, and without these runs a shift
  made by the food could not be told from one made by the hunting. The condition above stands as it is. The shift is put down to the hunting only
  if these tanks too hide less than those with the fish in all three seeds, by at least twice their own spread.

Run by `crates/reef-core/tests/hiding_check.rs` (`HUNT=1 RATION=1 SPREAD=0.3 DAYS=60`).

### Started anew, 2026-12-30: the differences grew by a fault

**Written before the new runs.** The first six tanks were stopped on days 47 to 54 (data kept in the project's `gramma/copepods-60/runaway/`; no control had started). In all of them the spread
of "comes out" grew faster and faster, from 0.09 (variance) to between 0.3 and 4, and in one tank without a fish the amphipods' had no value left on day 50.
Cause: the bolder animals come out, and those left behind were made shyer for it but not less different. So coming out and going in again made differences
from nothing, and the faster the larger they were. A larger spread also makes selection faster, so the difference seen until then (26 against 5.8 needed on day 42) is not to be used.
Corrected, with a test in which nobody is born or dies and the differences must stay (`coming_out_and_going_in_keeps_the_differences`).

The six tanks and the three controls run again from the start. Tanks, seeds and conditions as above. Reported beside them: the spread over time.

**What this does to the runs before.** All that kept differences had the fault. In the small run (20 days) the spread had grown by a tenth to four fifths by day 20 (more without the hunter), so its shifts are uncertain by about as much; in
the 30-day check the hiding dials, reported only, too. None of the conditions of the 30-day check depends on them.

#### Result, 2026-12-30: adapted, and by the hunting

Data: the project's `gramma/copepods-60/`. Nine runs, books within 4e-13; no fish and no species died out. Hiding on day 60, hundredths of the logarithm (nearly %), seeds 1 / 2 / 3:

| animals | no fish | the fish's food, no fish | gramma | gramma against no fish (needed) | gramma against the food alone (needed) |
|---|---|---|---|---|---|
| copepods | 5.7 / 1.8 / -5.3 | 8.4 / 5.6 / 6.5 | 25.8 / 19.0 / 24.0 | 22.2 (11.2) | 16.1 (2.9) |
| amphipods | -10.1 / -9.1 / -2.6 | -9.2 / 11.6 / -1.3 | 13.4 / 16.5 / 24.6 | 25.5 (8.1) | 17.8 (21.0) |

- **Copepods adapted:** condition met, and the control too, so the hunting did it. They come out 13 to 16 % less and go in 5 to 9 % sooner than at the start. The difference to the tanks without
  a fish grew steadily: 8 on day 20, 15 on day 40, 22 on day 60. About a quarter of it comes with the food alone.
- **Amphipods** (reported only) hide more with the fish in all three seeds too, but that is not clearly told from the food's effect.
- The spread stayed where it began: 0.08 to 0.11 for copepods (0.09 at the start).
- The fish took 4,500 to 6,300 copepods and 1,000 to 1,300 amphipods in each tank, and grew by 61 to 69 %.
- **The expectation written before, a few per cent, was wrong** for this tank: it was taken from the 30-day check, whose corals, anemones and crabs hunt copepods with and without the fish.
- **What it does not say.** Three seeds: all three agree by luck one time in eight. How fast they adapt hangs on the 30 % of first differences, a guess. Whether the shyer
  copepods survive a new fish better was not tested (owner's choice).

## Does xenia build tissue now? (owed from stage 3)

**Written 2026-12-30 while the runs were under way, before any of their numbers were read** (seen before: 60 steps of each tank, to try the program).

- Tanks: the three saved half tanks of the whole-fish check, day 30, with the gramma (seeds 10, 11, 12; crabs, copepods, amphipods, bristle worms,
  anemones, three snails, Pocillopora). Into each, three shop frags of xenia at the checks' places: stock network 0, stock network 1, untrained. Ten days, fed as
  the page advises.
- **Xenia builds tissue** if in every tank the two stock frags together gain at least 1 % of host carbon a day on the mean of days 5 to 10. That is the author's
  call: five times the 0.2 % a day the roadmap named as the fault, and still a doubling in 70 days, slow for an aquarium. Two studies of *X. umbellata*
  (Klinke et al. 2022, doi 10.1038/s41598-022-26325-5; PMC9537297) count new polyps, not carbon, so they give no number to hold this to.
- Reported beside it: phosphate (0.005 umol/L when xenia did not grow), reserve, cells and stalks, the untrained frag.

Run by `frags_in_a_full_tank` in `crates/reef/tests/coral_check.rs`. Data: the project's `corals/xenia/`.

### Result after ten days, 2026-12-30: not met

Data: `corals/xenia/r10.jsonl`, `r11`, `r12`; judged by `judge.py` there. Books within 5e-13. No frag lost.

| seed | phosphate, umol/L, day 1 to 10 | stock frags' host carbon, % a day, days 5 to 10 | reserve per tissue on day 10 (0.20 at the start) | untrained frag: host over ten days, reserve |
|---|---|---|---|---|
| 10 | 0.50 to 0.76 | 0.00 | 0.21, 0.24 | -0.1 %, 0.10 |
| 11 | 0.70 to 0.86 | 0.36 (0.72 on day 10) | 0.30, 0.18 | 0.0 %, 0.06 |
| 12 | 0.37 to 0.64 | 0.57 (1.38 on day 10) | 0.30, 0.30 | 0.0 %, 0.12 |

**Phosphate no longer holds xenia back:** it is about a hundred times what it was when the fault was found (0.005 umol/L), so the microbes' fixed quota needs no
change for it. No frag bleached. The untrained frags fed on their reserve throughout; the trained ones filled theirs.

**Why the ten days say little.** A frag comes with a reserve of 0.20 of its tissue (`reserve_start`) and builds host tissue only from what is above 0.30 (`reserve_keep`).
All six stock frags spent the ten days growing symbionts and filling that reserve; tissue started to grow only where it reached 0.30, on days 7 to 9. The
condition was set without looking at this, so it judged the start of a frag, not its growth.

**Second look, written before it was run:** the same three tanks go on for ten more days (days 11 to 20), nothing changed. Same condition, on the mean of
days 15 to 20: at least 1 % of host carbon a day for the two stock frags together, in every tank. If it fails again, that is the result.

### Result after twenty days, 2026-12-30: every tank grows, one of three fast enough, so not met

Data: `r10b.jsonl`, `r11b`, `r12b`; judged by `judge2.py`. Books within 3e-13. Phosphate 0.6 to 1.4 umol/L.

| seed | stock frags' host carbon, % a day, days 15 to 20 | each frag over days 11 to 20 | untrained frag: host, reserve on day 20 |
|---|---|---|---|
| 10 | 0.36 | 0.0 %, +4.3 % | -0.3 %, 0.00 |
| 11 | 0.56 | +12.7 %, 0.0 % | -2.2 %, 0.00 |
| 12 | 1.11 | +16.4 %, +10.3 % | 0.0 %, 0.06 |

**Why: the current.** Frags from day 10 of these tanks, each alone in held water for eight days, host carbon in % a day over the last three:

| frag (current it stands in) | as it is | current x 2 | current x 4 | lamp x 1.5 | without pulsing |
|---|---|---|---|---|---|
| seed 10, stock 0 (0.044 m/s) | 0.00 | 0.64 | 1.62 | 0.00 | 0.00, reserve falling |
| seed 11, stock 1 (0.037 m/s) | 0.00 | 0.00 | 0.86 | 0.00 | 0.00, reserve falling |
| seed 12, stock 0 (0.173 m/s) | 1.28 | 1.35 | 1.62 | 1.48 | 0.00 |

- In slow water the oxygen the algae make cannot leave the crown fast enough, and that caps what they fix (about 3.6 % of host carbon a day at 0.044 m/s, 5.9 % at
  0.173), against 3 to 3.5 % burnt. More light then changes nothing. Pulsing is what keeps such a frag from starving, as in real xeniids (Kremien et al. 2013).
- The checks' places take the highest rock, and in these half tanks that lies in weak current for most of them. The page asks 0.02 m/s for xenia: enough to
  live, not to grow. By these runs it takes about 0.06 to 0.1 m/s. The page now names a second current, from which a coral grows 2 % a day in full light
  (`Needs::flow_grow`; xenia 0.12 m/s), and says "slow growth" where a place stays below it. Frags in a tank reach about half of that.
- Neither phosphate nor the network is the cause: mucus takes 0.1 to 0.2 % a day, and the half-bred new network of generation 27 gains no more than the earlier one.
  (A first reading here blamed mucus; it had counted the tank's anemones in.)
- So the microbes' rules stay, and no value of xenia is changed: nothing measured says which one would be wrong.

## The corals hatched again, with copepods, the crab's nip and the gramma (owed from stage 3)

**Written 2026-12-30 before any of it was run**, apart from single generations of two networks to time the program.

- Water: the seed 10 tank above with the gramma, carried over to the current rules, run five more days (`corals/hatch/base.reef`, `log-01`): on its last
  two days nitrate 11.84 and 11.67, phosphate 0.571 and 0.561 umol/L, level. The food and the prey follow that tank's last day.
- **Copepods as prey:** the log gives the carbon of the catchable animals beside the corals (`World::coral_prey_c_m3`), hour by hour; the side world's corals
  catch from it by the tank's own rule. 0.2 to 0.4 umol C/L at night, none by day.
- **The crab's nip:** one crab beside the frag (patch 5c). It had nothing to eat there and bit 7 to 20 times a day, against once a day for a colony in the
  tank above; it is now taken as fed within the hour, as 11 of 12 crabs in the three tanks were. Then 0 to 5 times a day.
- **The gramma** is there through what it does to corals in the model: its food in the water and fewer copepods. It touches no coral.
- Xenia is not expected to pass its 1 % with the new stock: its current is the same (known after generation 27, see above).
- 50 generations of 32 networks, ten days each, seed 1, as before: xenia, then Pocillopora, then Montipora.
- **Check in the tank, 20 days, seeds 10, 11, 12:** of each species three frags, with the new stock's best network, the earlier stock's best, and an untrained one, in
  three orders so that each has each place once. What counts is the carbon each gained (tissue, symbionts, reserve, skeleton).
  - Each new stock gains more than the untrained network in every tank. This is also Montipora's outstanding check.
  - A new stock replaces the earlier one only if it gains more in at least two of three tanks.
  - Xenia with the new stock gains at least 1 % of host carbon a day on the mean of days 15 to 20, in every tank.

**Changed 2026-12-31 before it was run:** nine frags in one tank would stand in currents from 0.013 to 0.089 m/s (seen while setting them), and by the finding
above the current decides growth, so that check would compare places, not networks. Instead each tank is run three times from the same state, with one frag of
each species at the same three places, once with the new stock's best, once with the earlier stock's best, once untrained; ten days, as in the hatchery. The
first two conditions stay. Xenia's 1 % a day is then read on days 5 to 10.

The places: not the check's own rule, which puts frags on the highest rock and there, in these tanks, in 0.04 to 0.09 m/s, below what Pocillopora (0.06) and
Montipora (0.10) need to live, but where a keeper who follows the page would set them: of the places the page marks as good in light and current, the one in the
fastest current (0.30 to 0.50 m/s; half or more of all places are good for every species). So xenia is also seen where the page says it grows.

**Added 2026-12-31 after the first four of the nine runs, for xenia only:** at those places it starved with every network (seed 10: reserve from 0.20 to 0.02 of
its tissue in ten days). The page calls their light good because the brightest single cell the frag takes gets 395 to 410 PAR (it needs 230); but the frag lies
against the rock's face and stands in its own shade, and the mean on its tissue is 47 to 96. No place in the three tanks gives a xenia frag 230 PAR in the mean and
more than 0.06 m/s. So its networks are compared once more at the check's own places on top of the rock (about 250 PAR, 0.06 to 0.09 m/s), alone in the tank,
again ten days, the same start and place for each network. The conditions stay.

### Result (2026-12-31)

Hatch, best score of generation 1 and 50, mol C: xenia 0.0269, 0.0287; Pocillopora 0.0690, 0.0766; Montipora 0.0475, 0.0528.

Carbon gained in ten days in the tank, 1e-3 mol (Pocillopora and Montipora where the page advises, xenia on top of the rock):

| species, network | seed 10 | seed 11 | seed 12 |
|---|---|---|---|
| Pocillopora, new | 32.4 | 33.4 | 34.0 |
| Pocillopora, earlier | 32.2 | 33.1 | 33.6 |
| Pocillopora, untrained | 11.9 | 11.6 | 13.2 |
| Montipora, new | 6.01 | 6.28 | 5.29 |
| Montipora, earlier | 5.99 | 6.25 | 5.21 |
| Montipora, untrained | 2.12 | 2.47 | -2.92 |
| xenia, new | 1.27 | 4.30 | 4.92 |
| xenia, earlier | 1.26 | 4.13 | 4.92 |
| xenia, untrained | -1.27 | 0.60 | 1.74 |

- **New against untrained: met** for all three species in every tank, Montipora's outstanding check included. At the first places, where xenia starved, its three networks
  did not differ in seed 10 and hardly in seed 12.
- **New against earlier: met** (Pocillopora and Montipora 3 of 3, xenia 2 of 3, in seed 12 behind by 0.1 %), so the new stocks go in. The gain is small, 0 to 4 %: the earlier
  networks already did nearly as well with copepods and crabs about.
- **Xenia 1 % a day: not met** in any tank: 0.00, 0.86 and 0.89 % on days 5 to 10 (earlier stock 0.00, 0.71, 0.90). The cause is the place, as above.
- The books close within 4e-13. Data: `corals/compare` in the project's files.

### Where the page lets a coral stand (2027-01-02)

A place is now judged by what a day there leaves the whole frag: each cell's light in the frag's own shade, the current, and the food in the water, less what it
burns (`coral/day.rs`). Against the ten-day runs above, 1e-3 mol C in ten days, new networks:

| species, place | seed 10 reckoned / grown | seed 11 | seed 12 |
|---|---|---|---|
| xenia, in front of the rock | -3.2 / -3.2 | -0.4 / 0.2 | -3.0 / -3.0 |
| xenia, on top of the rock | 0.9 / 1.3 | 2.6 / 4.3 | 2.1 / 4.9 |
| Pocillopora, in front | 10 / 23 | 11 / 24 | 9.5 / 25 |
| Montipora, in front | 4.4 / 4.8 | 5.4 / 5.0 | 1.8 / 2.4 |

(Grown without the skeleton, which the reckoning leaves out.) The verdict is right at eleven places of twelve; the twelfth is at break-even. Good places for xenia
fall from about 4,000 to about 1,900 in each tank; Pocillopora and Montipora have a few more than before (seed 12: 5,261 to 6,026 and 3,863 to 4,056). These are the runs the rule was tried on, not new ones.
