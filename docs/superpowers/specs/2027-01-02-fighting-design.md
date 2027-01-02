# Fighting between animals: design

Jan 2, 2027 · approved by the owner on 2027-01-02, early test first

Any animal with a weapon can threaten, attack or give way to a rival, and decides this itself from what is at stake, how strong the rival looks and what it remembers of it. The number of animals in the tank is never an input. The royal gramma comes first, the rubble crab second.

## How real animals fight

**Crowding is not what makes grammas fight.** In the Bahamas 17 to 71 of them share one ledge. They chase each other over the best feeding places, and the chases keep a strict order of size ([Webster and Hixon 2000](https://www.int-res.com/articles/meps/196/m196p187.pdf)).

| What was seen | Species | Source |
| --- | --- | --- |
| Every chaser was as large as its target or larger, and usually chased its own size or the next smaller | Royal gramma, wild | [Webster and Hixon 2000](https://www.int-res.com/articles/meps/196/m196p187.pdf) |
| With the larger fish gone, 3 cm fish were chased less than half as often and ate 63 % more | Royal gramma, wild | same |
| Groups in tanks end very differently: six at peace in 320 gallons, mouths gaping but no bites; six in 190 gallons fought until one was left | Royal gramma, keepers | [Reef Central](https://forums.reefcentral.com/threads/royal-gramma-bad-idea.1773968/page-2) |
| Two groups of six shrank to two within 6 to 8 months; a pair shares one hole | Royal gramma, keepers | [Reef Central](https://forums.reefcentral.com/threads/royal-grammas-mixing-several.1893786) |
| Fights are rare with little food, most common with a middling amount, rare again with plenty | Convict cichlid | [Grant et al. 2002](https://bvbvf1.bib-bvb.de/vufind/PrimoRecord/cdi_proquest_miscellaneous_18356974) |
| A known rival is threatened less; the memory lasts about 5 to 10 days | Dusky damselfish | [study, 2021](https://www.ncbi.nlm.nih.gov/pmc/articles/PMC8418090/) |
| Winners fight more afterwards and losers less, for hours in some fish and over a month in another | Several fish | [mangrove killifish study](https://pmc.ncbi.nlm.nih.gov/articles/PMC3262751) |
| Attacked fish leave if there is a way out; those that stay keep to the edges, with torn fins and scales | Rainbow trout | [escape study](https://pmc.ncbi.nlm.nih.gov/articles/PMC2762607/) |
| Related mud crabs have a ranking too, and the higher one wins shelter and food | Mud crabs | [Louisiana study](https://int-res.com/abstracts/meps/v291/p189-196) |

Not found: how often grammas chase per minute, how badly they hurt each other, or whether they know each other individually. Those parts are assumptions. Some of these sources were read as abstracts only.

## What leads to a fight

Each factor reaches the animal through its own senses or memory:

- **Food both want.** The animal senses how much of the food in sight the rival would take from it. That is nothing when there is no food, most when there is about enough for one, and nothing again when there is enough for both. The pattern seen in cichlids follows from this without being written in.
- **A hole both want.**
- **Hunger.** A full animal loses nothing to a rival.
- **Strength,** judged by size, and by how earlier meetings with this rival went.
- **Its own state:** hurt, or encouraged by a win.
- **A way out.** One that can get out of sight is left alone. One that cannot is found again and again, which is how deaths in small or bare tanks can come about.

More animals therefore fight more only if food, holes or space run short.

**Are these stakes real in the simulation?** Yes, by the gramma’s present numbers, for a 5 cm fish, counted in days of its resting needs:

|  | Worth or cost, days |
| --- | --- |
| A full meal | +1.0 |
| A night in a hole instead of outside (it breathes less there) | +0.8 |
| Five copepods | +0.004 |
| Ten seconds of chasing (assumed effort) | −0.0006 |
| One bite received (assumed injury) | −0.25 |

So chasing a smaller fish off plankton pays, a bite-for-bite fight over it never does, and a hole or a scarce meal can be worth a bite. That matches the field reports: many chases, few injuries.

## Approaches

- **A. Its own small decision for rivals, shared by all species (chosen).** A small network that only works while a rival is noticed. It learns during life, and the same code serves every species. The networks the animals already have stay as they are.
- **B. One more choice in each animal’s present network.** The gramma has one place left, the crab none. Both would have to be fitted again and their learning tests repeated.
- **C. Fixed rules, such as “the bigger one chases”.** Simplest, but it is scripted behaviour, which the owner ruled out.

## Design

### The four choices

While a rival is in sight, or touched in the dark, the animal chooses anew every ten seconds:

| Choice | What the body does | What it costs |
| --- | --- | --- |
| Let be | Goes on with what it was doing | Nothing, but the rival may take food or the hole |
| Threaten | Faces the rival, mouth wide open | Some extra breathing |
| Attack | Darts at the rival and bites if it reaches it | Much extra breathing, and the risk of being bitten |
| Give way | Swims out of sight, or into its own hole | Lost feeding time |

Added while building: threats and chases tire the animal (a grown one is spent after 15 minutes of threatening or 2 of chasing, and half rested after 30; assumptions). Without it, fights had no end.

After the first early test: a fish judges its strength by size first and by old fights between near equals, as measured in swordtails, and it remembers places where it was beaten and goes there less.

A fight has no script, no set length and no declared winner. It ends when one of them gives way or both let be. Whoever then stays at the hole has it. This replaces today’s rule that the bigger gramma simply gets it.

### What a bite does

- It hurts, and part of it is lasting injury that heals at the species’ present rate. A larger biter does more damage.
- Enough bites kill. No rule protects the loser, and none decides its death.
- A chased animal eats less because it is swimming away, not because of an added penalty.

### What it remembers

- **Each rival:** how their meetings ended compared with what it expected. A settled pair needs no more fights, so an order of rank can form without being stored anywhere.
- **Itself:** a win makes it bolder for a while, a defeat more careful.
- Both fade over days and start empty.

### How it learns

It is rewarded only by what already counts: food gained, energy spent, injury and stress. **Winning itself earns nothing.** If fighting does not pay in a tank, it can unlearn it. Animals start with an inborn leaning: threaten or chase a weaker rival when something is at stake, give way to a stronger one, otherwise let be.

### What stays fixed, and why

- **The body:** speed, reach, damage, healing and the effort of each choice.
- **The inborn leaning at the start,** as with the crab and the gramma. Learning can change it.
- **How fast it learns and forgets.**
- **The sense of what a rival would take.** It is calculated for the animal, because learning that from nothing would take longer than its life.
- **Existing reflexes:** in the dark and after a fright a gramma still goes to its hole. A rival’s bite no longer counts as a fright, or every fight would end at the first bite.

### Which species

| Species | Fights | Over what |
| --- | --- | --- |
| Royal gramma | Yes, first | Food and holes |
| Rubble crab | Yes, second | Shelters and prey; replaces the rule that the heavier crab gets the shelter |
| Gramma against crab | With the second step | Holes |
| Berghia, trochus, small animals | No weapon | They can only give way |
| Later fish | By their species file: weapon, reach, effort, diet |  |

Hunting stays separate: a hunter judges a meal, a fighter judges a rival.

### What you will see

- Gaping mouths, chases, and torn fins that heal.
- In the inspector: what it is doing about which rival, and how it rates each one.
- The shop still sells as many as you like. Its tip “Best kept alone” is rewritten once the tests show what happens.

## Left out for now

- **Sexes, mates and nests.** One keeper saw a male kill another, but grammas do not breed here yet.
- **Two grammas sharing a hole.** It happens in reality. Today a hole holds one.
- **Lasting stress of the underdog** beyond lost food, effort and injury.
- **Fighting faster than ten seconds a move,** the length of a simulation step.

## Fit with the unreleased work

- **The gramma that notices you (PR 50)** changes the same part of the gramma. Once grammas come to you for food, they will also meet there as rivals. Fighting is built on top of it.
- **The Berghia branch** already separates pain from lasting injury and has a memory that learns from surprises and fades. Fighting uses both instead of adding its own.
- Both changed the save format and claim the same number. Fighting takes the next free one after them; older tanks are carried over with empty memories.
- Nothing of it reaches master before the stage 4 release.

## Order of building and checks

1. **The gramma’s fighting, with an early test.** No page yet. Back to the owner with the result.
2. **The page, inspector and shop text,** then one 30-day check.
3. **The crab,** with its own check.

The early test is 12 runs of five tank days in half tanks (65 cm), about an hour of computing. Three tanks each get three grammas with scarce, middling and plentiful food, and six grammas with plentiful food and spare holes. All numbers are fixed before the first run. It passes if, in all three tanks:

- at least nine of ten chases go from a larger fish to a smaller or equal one;
- there are fewer than half as many attacks on day 5 as on day 1;
- attacks are more frequent with middling food than with scarce or plentiful food;
- six grammas with plenty attack less per fish than three with middling food.

A separate short test confirms that a single gramma behaves exactly as before. Deaths are reported but are no condition, because keepers’ results range from peace to one survivor. A failed condition comes back to the owner before anything is changed.

**Weakest points:** the injury of a bite is a guess and decides how deadly fights are. The inborn leaning is written by hand, so the first two conditions partly test that leaning. The last two test what nobody wrote in directly.
