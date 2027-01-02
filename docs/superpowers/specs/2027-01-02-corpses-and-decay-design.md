# Corpses and decay: design

Approved 2027-01-02.

A dead fish, crab, snail or slug stays where it died. Scavengers and bacteria eat it over days, its nitrogen goes into the water, and a skeleton or shell
remains. It can be taken out at any time. A few corpses are absorbed by the tank; many at once poison it.

## What happens in reality

| What was seen | Source |
|---|---|
| On a wild reef, fish carcasses were all eaten within 24 hours, mostly by larger fish | publish.csiro.au/mf/MF10194 |
| In reef tanks small dead fish are gone in hours to a week, bones are often left; copepods, hermit crabs and bristle worms do the work. Ammonia: often no rise, sometimes a small one for half a day to a week | keepers, forums.reefcentral.com threads 150689 and 1789594 |
| Without large scavengers 27 % of a lamprey was left after 24 days in a stream; phosphorus came out within 1 week, nitrogen within 3, faster when warmer | pubs.usgs.gov/publication/70187292 |
| Dead fish release ammonium and phosphate steadily from the start | Gulf of Mexico study, S1568988314000535 |
| Bones hold roughly half to four fifths of a fish's phosphorus | Hendrixson et al. 2006 |
| Most of a crab's shell breaks down within two years; claws last over 13 | digitalcommons.oberlin.edu/faculty_schol/3411 |

Not found: a decay rate of a small reef fish at 25 degrees without scavengers, and how long small bones last. Several sources were read as abstracts only.

## Approaches

- **A, chosen:** a real corpse that bacteria and animals eat; its decay depends on the bacteria at the spot, temperature and oxygen.
- B: a corpse that shrinks on a timer. Nothing would respond to it.
- C: a complete bacterial film on each corpse. Slower, and little more to see than with A.

## Design

- **Body.** It sinks to the first surface below; one that died in its hole stays there. Soft tissue and a hard part (bones, crab shell, snail shell; the
  Berghia has none). Fish grow bones from calcium in the water and phosphorus in their food; those of older tanks get theirs once. Animals below about 1 mg of carbon
  become particles where they died.
- **Decay.** Its own enzymes leak from the start; bacteria at the spot multiply on it and speed it up; short of oxygen it slows. Ammonia and phosphate go through the tank's
  cycles, crumbs feed what lives below. Nothing decides that the tank copes.
- **Who eats it.** Amphipods, worms, copepods and the crab (also dead crabs). The crab smells it from about 30 cm; no new choice is added to its network.
- **Remains.** Fish bones months, crab shell half gone in six months, snail shell years (assumptions); acidic water speeds it up.
- **Page (after the early check).** The corpse fades, is ragged, then only bones or a shell. A click shows how old it is and what is left, with Remove. Remove
  takes out what is left; what leaked stays.
- **Fixed, not learned:** the body's chemistry, the fastest decay, how fast hard parts dissolve, how far a crab smells a corpse.
- **Left out:** larger scavengers, floating or drifting corpses, disease, hydrogen sulfide, dead corals (they already leave a skeleton).

## Order

Core with fast tests; the early check (`docs/gates-corpses.md`) and its result to the owner; then the page. Nothing reaches master before the stage 4 release.
