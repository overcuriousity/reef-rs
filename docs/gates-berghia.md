# Checks of the nudibranch Berghia

Design: `docs/superpowers/specs/2026-12-30-berghia-design.md`.

## The learning test (part 2)

**Conditions, written on 2026-12-30 before the first run.** `crates/reef-core/tests/berghia_check.rs`, `learning_test`. The smallest tank (75 cells, 0.3 m), one slug of
12 mm, nine anemones on the rock: three small (3e-5 mol C of tissue), three middle (2e-4), three large (6.3e-4), all put in fresh every noon. Ten days from noon to
noon, seeds 13, 14 and 15, each with the memory and with a twin whose memory stays empty; the network learns in both.

Counted over days 4 to 10 together, in all three seeds:

1. harm by stings per carbon eaten at most 0.8 of the twin's;
2. carbon eaten at least 0.9 of the twin's.

A slug with the memory that dies fails its seed. A twin that dies counts with the days it completed, and the other slug with the same days; if these are fewer than three
from day 4 on, the seed is replaced by the next one (16, 17). Also recorded, without a condition: stings, size, reserve, hours outside, the memory.

**Result, 2026-12-30: passed in all three tanks**, first run, nothing changed in between. Days 4 to 10:

| seed | harm per carbon eaten, share of the twin's (at most 0.8) | carbon eaten, share of the twin's (at least 0.9) | eaten from small / middle / large, with memory | the twin |
|---|---|---|---|---|
| 13 | 0.25 | 1.00 | 91 / 9 / 0 % | 9 / 78 / 13 % |
| 14 | 0.30 | 1.04 | 92 / 8 / 0 % | 0 / 100 / 0 % |
| 15 | 0.25 | 1.01 | 91 / 9 / 0 % | 0 / 100 / 0 % |

The slugs with the memory turned to small anemones on day 3 or 4. All six lived and grew alike, from 1.3e-4 to 2.5e-4 mol C. They were out in lamp light for less than six minutes a day on average.

What it does not show:

- That learning pays: no slug without memory died or grew less. It was stung harder, no more.
- What happens when small anemones run out: here three new ones came every noon.
- How much hangs on the place: without memory a slug ate at whatever was nearest to its shelter, in all three tanks mostly a middle one.
- In a tank, slugs that leave the large anemones until they are hungry spare the ones that breed, so clearing it may take longer than the design's sum says.

Data and the script that judges them: `berghia/learning-test/` in the project's files.

## The first network again, with mating and laying (2027-01-01)

`reef seed-berghia`, 3 days, 6 slugs: 90.9 % of 3,988 samples of another tank (90 needed), 88.4 % of the 2,441 hard ones (80 needed). The learning test above was
run with the network before this one and was not repeated.

Fitted once more the same day, with light, pain and the smelled anemone's memory as it reads them now: 92.1 % of 3,988 samples, 90.3 % of the 2,468 hard ones.

## The whole slug in whole tanks (part 4)

**Conditions, written on 2027-01-01 before the first run**; they are the design's. `crates/reef/tests/slug_check.rs`, `the_whole_slug`.

- Tanks: the three saved half tanks of the gramma's 30-day check at day 30, with the fish (seeds 10, 11, 12), carried over to this format: crabs, a gramma,
  snails, Pocillopora, glass anemones, copepods, amphipods, bristle worms. Each runs 30 days with five slugs from the shop, spread over the rock, and 30 days
  without, fed as the page advises.
- In every tank, on day 30:
  1. less anemone tissue with the slugs than without;
  2. at least three of the five bought slugs alive, or fewer than three anemones left;
  3. at least two thirds of the way all slugs crawled outside their shelters was crawled without lamp light (at most 10 umol/m2/s; moonlight is no lamp light);
  4. no coral dead that lives on day 30 of the same tank without slugs.
- Reported beside it: stings, spirals, young that reach 3 mm, slugs lost to crabs and to the overflow. Thirty days are too short for an egg laid in them to
  become a slug of 3 mm (about 11 days in the egg, 2 adrift, 3 weeks of growth), so the last says nothing.
- A failed condition goes to the owner before anything is changed.

**First run, 2027-01-01, broken off.** In the tank of seed 12 crabs ate four of the five slugs on the first day, so condition 2 could not be met there. Cause: a crab that a slug had
stung let go and struck again within seconds (19 stings and 4 slugs eaten in 40 minutes). It was changed (`docs/params-changelog.md`) and the three runs with slugs start again under the same
conditions. The runs without slugs are not touched by the change and go on.

**Second run, 2027-01-01, broken off.** It used a fixed time for which a stung crab left slugs alone. The owner wants no hard coded behaviour, so that and the slug's own forced rules were replaced
(`docs/params-changelog.md`, "nothing of its behaviour or the crab's is forced"). Third run with slugs under the same conditions; the runs without slugs go on, unchanged by it.

**Third run, broken off on day 3 to 4.** No slug was lost, but the stings killed crabs: one of four in two of the three tanks, none in the tanks without slugs. No condition covers that; it was a fault
(a sting's pain was booked as injury; `docs/params-changelog.md`). Fourth run with slugs under the same conditions.

**Fourth run, stopped on day 3 to 4** with all slugs and all crabs alive in every tank: crabs and slugs now hide in the rock's holes, which changes where they meet. Fifth run: all six tanks, with
and without slugs, from the same saved tanks (whose crabs and fish look for a hole first) and under the same conditions.

**The measure of condition 3 corrected on day 5 to 8 of the fifth run.** It took more than 10 umol/m2/s for lamp light, but the full moon of this tank is 13, so the nights around full moon counted as day.
The condition itself says that moonlight is no lamp light. The limit is now 50 (the lamp reaches 1,050), for days 6 to 30; days 1 to 5 are left out of condition 3. By the hour, in the tank of seed 10, 19 % of the way
was crawled while the lamp was on on day 1, and 5 % on day 6. Nothing in the animals was changed; the runs go on from day 5.

The holes got another shape and other places while the fifth run was under way (PR 55). The runs go on with the earlier holes: the rules by which slugs and crabs find and use them are the same.

**Result of the fifth run, 2027-01-01 (first whole check): missed.** Condition 2 failed in the tank of seed 10.

| seed | slugs alive, of 5 (at least 3) | taken by crabs / died | crawled without lamp light, days 6 to 30 (at least 2/3) | anemones, day 0 to 30 | their tissue, mol C |
|---|---|---|---|---|---|
| 10 | **2** | 1 / 2 | 0.83 | 24 to 10 | 0.0053 to 0.0050 |
| 11 | 3 | 1 / 1 | 0.92 | 25 to 11 | 0.0075 to 0.0065 |
| 12 | 3 | 1 / 1 | 0.95 | 26 to 5 (day 29) | 0.0044 to 0.0021 (day 29) |

The four that died on their own died of the harm of stings: the sum of their daily harm predicts 3.7. So a sting's harm is set from the lifespan now (`docs/params-changelog.md`). By the coordinator's
decision the three tanks with slugs run again (sixth run), under unchanged conditions, with the holes' final shape; the tanks without slugs are those of the fifth run.

**Result of the sixth run, 2027-01-01 (repeat after the sting change): passed**, all four conditions in all three tanks. Two tanks end on the lowest number of slugs allowed.

| seed | slugs alive, of 5 (at least 3) | taken by crabs / died | crawled without lamp light, days 1 to 30 (at least 2/3) | anemones, day 0 to 30 (without slugs) | their tissue, mol C (without slugs) | corals dead that live without slugs |
|---|---|---|---|---|---|---|
| 10 | 3 | 2 / 0 | 0.86 | 24 to 9 (39) | 0.0053 to 0.0039 (0.0109) | none |
| 11 | 4 | 1 / 0 | 0.86 | 25 to 11 (43) | 0.0075 to 0.0056 (0.0110) | none |
| 12 | 3 | 2 / 0 | 0.88 | 26 to 6 (39) | 0.0044 to 0.0026 (0.0078) | none |

What it does not show:
- Crabs took 5 of 15 slugs in a month (3 of 15 in the fifth run). No count of how often crabs take a live Berghia was found, so that rate is unchecked.
- No young slug had settled by day 30, so whether the slugs replace themselves is open.
- Nothing was cleared: the anemones left are fewer, but hold half to three quarters of the tissue of day 0.
- The tanks without slugs ran with the holes' earlier shape.

## The same tanks to day 90 (2027-01-01)

Goes on from day 30 of the sixth run: three tanks with slugs, none without, nothing changed. It is a measurement, not a gate. Written before the start, it answers, for each tank:
1. Is it cleared (no anemone alive), and on which day? The design expects 2 to 3 months, with five slugs alive; only 3, 4 and 3 are left on day 30.
2. Does a young slug settle and grow up, so that more slugs are born than lost?
3. How many of the first slugs are alive on day 90, and what did the others die of? After clearing, they should starve.
4. Which corals die? Without tanks to compare with, a dead coral can't be put down to the slugs.

A tank is stopped early only when it has neither slugs, eggs nor young left.

**First start, stopped on day 35.** No young had settled, and none could: corals, anemones and the gramma take practically every larva within the day before it can settle. Real spirals also hatch crawling
young, which the model lacked (`docs/params-changelog.md`, "some hatch as crawling young"). Started again from day 30 with them, with the same questions.

**Result.** From the slugs alive on day 30 (3, 4 and 3):

| seed | cleared | last slug gone | anemones at the end | crawling and settled young, all | of these grown up | corals dead | crabs, day 30 to the end |
|---|---|---|---|---|---|---|---|
| 10 | day 73 | day 78 | 0 | 10,043 | 0 | 0 of 3 | 4 to 4 |
| 11 | no | day 84 | 3, then 5 (day 86) | 12,805 | 0 | 0 of 3 | 4 to 1 |
| 12 | day 44 | day 49 | 0 | 825 | 0 | 0 of 3 | 4 to 3 |

1. Two of three tanks were cleared, after 1.5 and 2.5 months (design: 2 to 3). In the third, one slug was left from day 68 on; three large anemones grew back as fast as it ate.
2. No young slug grew up, so the slugs do not replace themselves. The young eat only small anemones within 3 cm, which the grown slugs had mostly eaten, and starved. In the model they stay where they first
   come to rest; whether real ones search on was not looked up. Keepers do find grown-up offspring in their tanks, so the model is probably too hard on the young.
3. No first slug was alive at the end. Before the clearing, crabs took one in the tank of seed 10 and three in that of seed 11. After it, the slugs were gone within 5 days: without anemones they have no
   stinging cells, and crabs took most before they starved. The last slug of seed 11 starved on day 84 although it ate every day.
4. No coral died, and all grew. Crabs starved in the tank of seed 11; without a tank to compare with, that can't be put down to the slugs.

The tank of seed 11 was stopped on day 86 and that of seed 12 on day 50, with no slug, egg or young left; seed 10 ran to day 90, with only starving young and no anemone.

**Repeat from day 30 with young that search for food** (`docs/params-changelog.md`, "the young search for food"): the same three tanks and the same four questions, written before the start.

**Result of the repeat, 2027-01-02.**

| seed | cleared | last grown slug gone | anemones at the end | crawling and settled young, all | of these grown up | corals dead | crabs, day 30 to the end |
|---|---|---|---|---|---|---|---|
| 10 | day 68 (before: 73) | day 71 | 0 | 8,513 | 0 | 0 of 3 | 4 to 3 |
| 11 | no (before: no) | day 89 | 3 | 7,435 | 0 | 0 of 3 | 4 to 4 |
| 12 | day 47 (before: 44) | day 50 | 0 | 1,360 | 0 | 0 of 3 | 4 to 4 |

1. The same two tanks are cleared, about as fast. In the third, one slug was left from day 61 on, did not keep up with the growth of three large anemones and starved on day 89.
2. Still no young slug grew up. They do find food now: up to 885 of those alive at a time had eaten, and the oldest lived 26 days instead of a few. But hundreds share one small anemone, which is gone
   within days, and none was ever more than 4 % heavier than an egg; they become slugs of their own at 78 times an egg. Two things in the model speak against them: a group shares its food equally, where in culture
   larger ones take most of it and outgrow the others; and five grown slugs have eaten nearly all small anemones by day 30.
3. The slugs went as before: most to crabs, above all once hungry.

The tanks of seed 10 (day 74) and 12 (day 52) were stopped earlier than announced, with eggs and young left but neither a grown slug nor an anemone: nothing could grow up there any more. Seed 11 was stopped on day 89,
empty of slugs. The cloud machine restarted once; the runs went on from their saves.
