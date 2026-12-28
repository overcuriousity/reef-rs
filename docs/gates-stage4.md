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
