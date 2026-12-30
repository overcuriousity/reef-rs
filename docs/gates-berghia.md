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
