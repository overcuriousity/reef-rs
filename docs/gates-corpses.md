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

### Result, 2027-01-02: missed, two of five conditions

Data: the project's `corpses/early-check/`. Program: the commit before the merge of the fighting branch. Two of the twelve runs (seed 12, many and removed) were
cut off by a time limit at hours 170 and 203, long after their peaks, and not repeated.

| condition | seed 10 | seed 11 | seed 12 | |
|---|---|---|---|---|
| 1. soft tissue left after day 10, few | 0 % | 0 % | 0 % | met |
| 2. stress by ammonia or want of oxygen, few | none | none | none | met |
| 3. ammonia of day 10, few against none | +8 % | +7 % | +12 % | met |
| 4. bacteria under each corpse against the same place without, at most | 1.08, 1.06 | 1.22, 1.05 | 1.05, 1.00 | **missed** (2 asked) |
| 5. ammonia's peak, many, umol/L | 5.3 | 5.4 | 4.7 | **missed** (over 50 asked) |
| 5. the same, taken out after six hours | 3.6 | 3.6 | 3.2 | lower, as asked |

Beside it: of the few half was gone after about three days and all in the eighth to tenth day; of six grown grammas about a fifth was left after ten days. Copepods multiplied up to five
times on the many. Without corpses ammonia peaked at 1.9 to 2.4. Books within 1e-12.

**Likely reasons, not tested.** 4: a corpse has no bacteria of its own. Most of what rots goes into the open water, and only crumbs feed the film of the rock under it, which
grazers, more of them by then, also eat. 5: the estimate in the design let all nitrogen out at once with nothing using it. In fact about an eighth of the tissue rots in a day, and the
grown-in rock takes the ammonia up about as fast. Nothing was changed after the run.

## The early check, second time: corpses with their own bacteria

**Conditions, written 2027-01-02 before any run of it.** The owner chose to give corpses their own bacteria (`params-changelog.md`) and to only report the ammonia of six dead fish. Tanks, cases, feeding and length as the first time.
**Passed** if in all three tanks:

1. to 3. as the first time (few: at most 10 % of the soft tissue left after day 10; no stress; ammonia of day 10 within 20 % of none);
4. with few, the bacteria at each of the two corpses are at some hour at least twice as many as at the same place and hour with none. They are now those on the body and those of the film under it. **Measured otherwise than the first time:** a slot's
   film goes through the whole depth of the rock layer, far beyond the body, so only the share of it is counted that the body covers (7.5 cm² of fish, 1 cm² of crab). The first time's ratios would be the same by this measure, as
   the bodies had none of their own. The ratio with the whole film is reported beside it;
5. ammonia's peak with many is lower when they are removed.

Reported, no condition: ammonia's peak with many; whether decay starts slowly and speeds up; the scavengers' numbers.
