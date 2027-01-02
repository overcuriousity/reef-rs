# Stage 4: the royal gramma (design)

Date: 2026-12-27. **Status: approved by the owner on 2026-12-28, without the keeper at the glass**
(section 6, moved to a later patch). Decisions of the owner are marked
**(owner)**; everything else is the author's call and the owner may overturn it.

## Intent

The tank gets its first fish, the royal gramma (*Gramma loreto*), in place of the clownfish
**(owner, 2026-12-27)**: a clownfish without an anemone loses what makes it interesting, and its
behaviour is complex. A gramma keeps a hole in the rock, hovers near it, picks plankton from the
water and darts back when startled.

Stage 4 keeps the two proofs of the master spec (section 13):

1. the fish is at the feeding spot before the food is;
2. copepods that evolved alongside the fish survive it better than ones that did not.

## Goals

- One gramma that behaves like one from its first day: in its hole at night, near it by day, eating
  what drifts past, back in the hole when startled.
- It learns in its life where and when food comes, and unlearns it when the feeding changes.
- Food falls into the tank at a place and can be seen falling.
- Copepods can evolve to hide more, or less.
- Everything it eats, breathes and gives off is booked to the mole.

## Non-goals

- Breeding, sexes, a second gramma, other fish. Grammas are territorial; the shop advises one a tank.
  With no young, nothing of the fish is inherited or evolves in this stage.
- Cleaning parasites off other fish (FishBase lists it): there are neither parasites nor other fish.
- Other animals chasing or eating the fish.
- A GPU. Everything here fits the CPU.

## Anti-goals

- Telling the fish the meal times. It may know only what it has seen.
- A fish that starves in a tank fed as the page advises, or that is kept alive by a hidden rule.
- A cap that protects the prey. If the fish eats a species out, that is reported to the owner.
- Conditions changed after a check has been seen.

## What was checked first (2026-12-27)

- **There is no feeding spot today.** `equipment::feed` adds a meal to the one mixed open-water
  pool; it has no place.
- **Prey alone cannot feed the fish.** Estimate, mol C a day, for the 455 L tank:

  | | |
  |---|---|
  | a 5 cm gramma (1.5 g) needs | about 5e-4 (15 mg of dry food) |
  | an 8 cm gramma (6.3 g) needs | about 1.9e-3 (50 mg) |
  | copepods and amphipods grow together | about 1.5e-3 to 2e-3 |

  Needs: weight from FishBase's length-weight figures; resting breathing of 8 to 17 g reef fish at
  28.5 °C (Rummer et al. 2016, PMC4922262: 143 to 258 mg O2 per kg per h), scaled to size and 25 °C, times
  1.75 for activity, 80 % assimilated (the last three are assumptions). Growth of the prey: third
  30-day crab check, days 10 to 30, half tanks doubled, eaten times assimilated less burnt. No
  measurement of a gramma was found; a factor of two either way is possible.
- **Corals and crabs already take much of that growth.** Copepods are mostly hidden and out of a
  fish's reach. Amphipods fell under the crabs already and are the species at risk.
- **The crab's way of learning is too slow for meal times.** In a toy (one fish, three places, two
  meals a day, 20 runs a setting) it had not learned them after 60 days, at any of the rates tried.
  A memory of when food was seen did in two weeks, in 20 of 20 runs: five times likelier to be at
  the spot in the half hour before a meal than far from meals. It faded in the week without food
  and followed meals moved by two hours. The toy is not the tank.
- **How much copepods hide is fixed per species** (`[pool]`), so today they could evolve almost
  nothing against a fish.

## Approaches

- **A. A network that chooses, with a memory of where and when food was seen (chosen, owner,
  2026-12-27).** More new code; the only one that learned meal times in the toy.
- **B. The crab's learning unchanged.** Least new code; would probably fail proof 1.
- **C. Fixed rules.** Simplest; gives up proof 1.

## Design

### 1. Food falls at a place

- A meal, by the feeder or by hand, enters at the surface at the tank's **feeding spot**, one place
  along the tank, set when the tank is made. Measured (2026-12-28): the current carries loose food
  round a half tank in about 20 seconds, so a bare spot would be no place to wait at. The spot is
  therefore a floating **feeding ring** (author's call), over the calmest surface water of the front
  layer and away from the overflow: morsels float in it for about two minutes, ten at most, then sink.
- The fifth that dissolves goes into the open water as now. The rest falls as **morsels**: at most
  200 a meal, sharing its carbon, nitrogen and phosphorus. They drift with the current and sink.
- A morsel crumbles into the open water's particles with a half-life of 10 minutes; one that comes
  to rest gives what is left to the detritus there; they stay in the
  front layer, and the overflow, in the back one, does not take them (author's call).
  Corals and small animals therefore eat as now, a few minutes later.
- The same in every tank, with or without a fish. The page draws morsels as falling food.

### 2. The body

- A forager with the new rule `Gramma`, one simulated fish for one real fish. Bought at 5 cm, about
  1.4e-2 mol C; grows to 8 cm, about 5.9e-2 mol C, if it is fed well. Length follows from carbon.
- It swims in the front and rock layers, through open water only, round rock and coral. Cruising is
  about one body length a second, a dart several times that. The route to its hole is a search over
  open water, as the crab's over surfaces (`animal/route.rs`).
- It breathes, gives off ammonia and faeces, suffers from low oxygen, ammonia, nitrite and heat,
  starves and dies as the other animals do.
- Numbers go in its species file, each with its source or the word "assumption", frozen before the
  first simulation.

### 3. What it does

**Reflexes, in code:** when startled (a sudden jump in light, the keeper's Disturb, sharp new harm)
it darts to its hole and stays a few minutes; in the dark it goes to its hole; blocked, it finds a
way round; full, it stops eating.

**Choices, by the network**, for at most ten minutes at a time:

| choice | what it does |
|---|---|
| hide | in its hole |
| hover | within about 20 cm of the hole, belly to the nearest rock, taking what drifts by |
| forage | further out in open water, toward food it sees |
| wait | at the place where its memory expects food |
| explore | looks around the tank |

**The hole** is one of the rock's own holes (`rock_holes.rs`, owner 2027-01-01): they come from the rock and its
seed, before any animal, and never move. The large ones are cracks, mostly where rock hangs over; the small ones
are round and lie in groups. The fish takes the nearest it sees that it fits into, and another when it
outgrows it; with none in sight it looks along the rock. One animal to a hole. A gramma does not take
one a crab holds, and a crab does not drive it out.

**Sight:** only in light and with no rock in between. It strikes at prey up to 6 cm away (measured
mean strike distances of four similar plankton eaters: 1.7 to 5.9 cm; Frontiers in Marine Science 2023,
10.3389/fmars.2023.1327581) and sees falling food from further off (assumption: 50 cm).

**It eats** morsels, and copepods, amphipods, worms and drifting larvae outside the rock. It does
not reach into the pools, and does not bite corals. Prey notice a hunter only 6 mm away, less than a fish's
strike, so escape is part of the chance that a strike succeeds (an assumption for each prey species).

### 4. How it learns

- **The memory.** The tank is divided into coarse places (about 10 cm long, three heights), the day
  into 24 hours that overlap. For each place and hour the fish holds one number: how much food it
  expects to see. Whenever a place is in its sight, the number for that hour moves toward what it
  sees there, up or down. It starts empty.
  Changed after the first learning test (2026-12-28, chosen by the owner): only the first half minute after food
  comes into sight counts, because the current then spreads it over half the tank.
- **From memory to action.** The network is given the strongest expectation for the next half hour,
  how far away that place is, and the way there. Its starting weights make a fish with a strong expectation
  and an appetite likely to choose "wait".
- **The network** is the crab's kind (one hidden layer, learning from reward), its starting weights
  fitted offline to a written rule of the behaviour in section 3, with the crab's fit gate (90 % of
  held-out choices, 80 % of the important ones).
- The memory is saved with the tank.

### 5. Copepods can evolve against it

- Two new inherited dials for the copepod and the amphipod: how readily a hidden one comes out, and
  how quickly one outside goes in by day. They start at today's values, so nothing changes at first.
- **Limit:** hidden animals are counts that share one average of their dials, so tendencies blend within
  a hiding place and evolution is slower than among single animals. A small run first shows whether strong
  hunting moves the dials at all. If not, the owner decides before the long runs.
- **Risk:** if hiding costs nothing, both groups of proof 2 evolve to hide as much as they can,
  because corals catch copepods too, and the proof shows nothing. Crowded hiding places run short
  of food, which should be a cost. This is measured in a small run before the long one.

### 6. The keeper at the glass (a later patch: owner, 2026-12-28)

The owner's idea (master spec 6.6), not built in the stage itself. While someone with the key has the pointer or a finger over the
tank, the fish can see that something stands there. It gets a second small memory: how often food
follows that sight. The place is sent as a control and recorded like a command, so runs repeat.
Visitors without the key are not seen, and evaluation runs have no keeper.

Built 2026-12-30, after the stage (`animal/keeper.rs`; numbers in `docs/params-changelog.md`). Settled there: the fish senses where
the person stands, not how they move; there is one place, the last one told, for all key holders; a finger's last place holds for a minute;
a fast forward has nobody at the glass. A new gramma is shy of the person and gets used to them visit by visit. Whether it hides from them is its network's choice.

### 7. The page

- Pixel art, violet in front and yellow behind; 5 cm is about 33 art pixels, 8 cm about 53. It turns,
  hovers belly to the rock, darts, and is seen in the mouth of its hole (`holes.js`), which is always drawn. The owner judges the look from
  screenshots; that does not hold up the other parts.
- The inspector shows what it is doing, how full it is, and its memory as a small map: where and at
  what hours it expects food.
- The shop advises one a tank and water with ammonia and nitrite at rest, but sells more, into any water
  (owner, 2027-01-01); Remove takes it out. Of two at one hole the bigger has it; that they chase each
  other is not simulated.
- Automatic feeding gets a share for the fish, 10 % of its carbon a day, within the tank's cap. A small
  gramma burns about 4 %, a fifth dissolves and some is missed. A tank with a fish gets it in two meals,
  10:00 and 16:00, instead of one at noon; the fish can hold half a day's need at once.
- Save format 29 and protocol 15. From the release of stage 4 worlds are kept for good, so 29 must
  carry a format 28 tank over.

## Order of building

Each part is usable without the next. No release before part 4.

1. Food at a place.
2. **The learning test, early:** swimming, the memory and a first fitted network with hide, hover, explore
   and wait; no hunting, no page. If it fails its condition, building stops and the owner decides.
3. The whole fish: body, hunting, fitted network, page, shop.
4. Copepods that can evolve, and both proofs.

## Checks

Unit tests on tiny worlds as usual. Multi-day runs are on demand, once each, conditions fixed here:

- **Learning test (part 2):** half tank (65 cm), meals at 10:00 and 16:00, 21 days, 3 seeds, each with
  the memory and with a twin whose memory stays empty; the hole at least 25 cm from the feeding spot. "At
  the spot" is within 10 cm of it along the tank and in the upper half of the water. On days 15 to 21, the last without
  food, the fish's share of time at the spot in the half hour before a meal is at least twice its own at
  other lit hours two or more hours from a meal, and at least twice its twin's before meals, in all three seeds.
- **The whole fish (part 4):** half tanks with crabs and corals, 30 days, 3 seeds, with and without
  the fish. The same learning condition on days 22 to 30, day 30 without food; the fish is alive and has not lost carbon; it is in its hole
  for at least 90 % of the dark hours; no prey species is below a tenth of its number in the tank without the fish.
- **Copepods (part 4):** smallest tank, 3 seeds, each 60 days with a fish and 60 without. Then 500
  copepods from each go into a new tank of their own with a fish, both tanks from the same start, for 10
  days. (Not mixed in one tank: they would blend in the hiding places.) The ones that lived with a fish keep
  a larger share of their number in all three seeds, and at least a tenth more pooled. Three seeds are weak
  evidence: without any effect all three would agree by luck one time in eight. The report says so.
- **Speed:** a tank day costs at most a tenth more with the fish than without.

A failed condition is brought to the owner before anything is changed.

## Left to the builder

- Exact inputs and size of the network, the memory's rate and overlap, the sinking speed of morsels.
- Capture chances, handling time, dart speed, the size of the coarse places.
- The pixel art and the layout of the memory map.
