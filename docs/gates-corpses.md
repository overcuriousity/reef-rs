# Corpses and decay: gates

## The early check

**Conditions, written 2027-01-02 before any run of it** (design: `superpowers/specs/2027-01-02-corpses-and-decay-design.md`). Before this
only trials of one tank hour were made on seed 10, to test the program; they showed a fault in the books, which is fixed.

- Half tanks, seeds 10, 11 and 12: the tanks of the gramma's 30-day check as saved on day 30, each with its one living gramma, crabs, snails
  and small animals. Ten tank days, fed as the page advises.
- Each tank four times: **none**; **few**, one gramma of 5 cm and one grown crab; **many**, six grown grammas; **removed**, the same six taken out after
  six hours. The dead are put in at evenly spread places over the rock and die at once.
- **Passed** if in all three tanks:
  1. with few, at most 10 % of the soft tissue of both together is left after day 10;
  2. with few, no species feels ammonia or want of oxygen in the open water in any step (`tan_stress` and `o2_stress` are 0);
  3. with few, the mean ammonia of day 10 is within 20 % of the mean of day 10 with none;
  4. with few, the bacteria that eat dead matter under each of the two corpses are at some hour at least twice as many as at the same place and
     hour with none;
  5. with many, ammonia rises above 50 umol/L at some step, and its peak is lower when they are removed.
- Reported beside it: how fast the tissue went, the hour of the peaks, the scavengers' numbers, nitrite and phosphate.
- A failed condition goes to the owner before anything is changed.

Run by `crates/reef/tests/corpse_check.rs`.

**Bacteria on the surfaces of the three tanks before it**, tenths of the slots, mol C per m³ of the film's water: median 12.6, 13.3 and 12.7; the
highest tenth starts at 24.3, 23.7 and 21.8.
