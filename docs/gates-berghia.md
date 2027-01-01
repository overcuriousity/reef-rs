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
