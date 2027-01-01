# The Berghia nudibranch (design)

Date: 2026-12-30. **Status: approved by the owner on 2026-12-30, learning test first.** Everything here is the author's call unless
marked **(owner)**, and the owner may overturn it. The owner's standing rule decided the choices: where approaches compete,
take the one closest to the species' real behaviour.

## Intent

*Berghia stephanieae* is a sea slug of one to two centimetres that eats glass anemones and nothing else. In all three 30-day
tanks the glass anemones multiplied and nothing ate them. The slug closes that gap: a keeper with too many anemones buys a few, sees little
for weeks, and then the anemones go.

## What will happen in a tank

**The slugs can eat the anemones out and then starve.** That is what real ones do, and nothing in the design prevents it.
The keeper can take them out in time with Remove, or let it run.

## Goals

- By day hidden, by night searching for anemones by smell, on rock.
- It weighs its hunger against the sting, and learns in its life which anemones are worth it.
- It lays egg spirals; young grow up only where they find small anemones soon.
- Its colour shows when it last ate.
- Everything it eats, breathes, lays and gives off is booked to the mole.

## Non-goals

- Photosynthesis by the algae it swallows: they fade within days and seem to bring the slug nothing (Frontiers 2022).
- Other foods, other nudibranchs, slugs coming in with live rock.
- Following slime trails: tested, no preference found (Social predation, 2024).

## Anti-goals

- A cap, a hidden food or a minimum number of anemones that keeps either side alive.
- Release before stage 4. This stays on its own branch until stage 4 is out.
- Conditions changed after a check has been seen.

## What was checked first

**Real behaviour**

| what | found | source |
|---|---|---|
| food | glass anemones only | 1, 2 |
| activity | most were active at night; the rhythm went on in darkness, period 21 h | 3 |
| light | 84 % of the time on the dark side of a dish | 4 |
| finding food | by smell, with the rhinophores, even in still water | 5 |
| hunger and sting | hungry slugs stand more stinging, retreat less, explore less | 2 |
| company | they feed alone or in small groups, 1.8 on average | 6 |
| sexes | each is both; needs a partner; keeps sperm for months | 7 |
| eggs | spirals; under 100 eggs at first, later 1,000 to 2,000; hatch after 11 to 12 days at 24 °C | 8, 9 |
| larvae | live on yolk, settle after 1 to 3 days; most settle near anemones | 8 |
| young | first meal 3 to 4 days after settling; can lay from about day 50 (about 16 weeks at 20 °C) | 7, 8 |
| life | 6 to 18 months | 7 |
| without food | 30 and 60 % dead at the end of two trials, against 10 % of the fed; sellers say 5 to 7 days | 10, 11 |
| enemies | peppermint shrimp, several crabs and wrasses | 11, 12 |
| clearing a tank | about 2 to 3 months | 11, 12 |

**Does it learn?** No study showing it was found. A larger sea slug, *Pleurobranchaea*, learned to avoid a stinging prey
within about five tries and still knew it after one to three days, unless very hungry (13). That Berghia does the same is an **assumption**.

**Food in the tank.** On day 30 the three half tanks held 4.4e-3, 5.3e-3 and 7.5e-3 mol C of anemone tissue in 24 to 26
anemones, growing 2.5 to 3.9 % a day over the last ten days. A slug of 15 mm holds roughly 2.6e-4 mol C (about 60 mg wet, 13 % dry, 40 % of
that carbon: assumptions), a third of a grown anemone. How much it eats is the weakest number: from about 3.5e-5 mol C a day (upkeep and
some eggs) to 1.3e-4 (a large anemone in about a week; keepers say "several days"). A sum over a year, not the simulation, for one half tank:

| three slugs that eat, mol C a day | without young | with three young per adult a month |
|---|---|---|
| 3.5e-5 | never cleared | cleared after 3 to 6 months, or never |
| 7e-5 | after 2 to 4 months, or never | after 2 to 3 months |
| 1.3e-4 | after 3 to 4 weeks | after 3 to 4 weeks |

The middle row fits what keepers report. In it the last slugs die 3 to 8 weeks after the anemones.

## Approaches

- **A. A network that chooses, with a memory of stings (chosen).** As the gramma: the network brings the inborn behaviour and
  adjusts slowly; a small memory learns within a few meals. The crab's network alone learns over weeks and did not pay in all
  three tanks, too slow for an animal that breeds at 50 days.
- **B. Fixed rules with inherited dials**, as the snail. Simplest, and enough for hiding, searching and hunger. It gives up learning.
- **C. The crab's network unchanged.** Least new code; would probably learn too slowly to matter.

The slug has one food, so there is less for it to learn than for the crab or the gramma. If the early test shows that the memory changes
nothing, B is the honest answer and the owner decides.

## Design

### 1. The body

- A forager with a new rule `Berghia`, one simulated slug for one real one. Sold at 12 mm; full grown at about 20 mm.
- It crawls on rock, and on glass at times. It does not swim: one that lets go is carried by the current and may be lost over
  the overflow, as keepers report.
- It breathes, gives off ammonia and faeces, and suffers from bad water, starves and dies as the other animals do.
- It eats no keeper food, so automatic feeding gets no share for it.

### 2. What it does

**Reflexes, in code** (changed 2027-01-01, no forced behaviour): stung hard, it turns and chooses anew; full, it stops eating; blocked, it finds a way
round. Light outside its shelter is unpleasant to it and a sting hurts; what it does about them its network decides, which starts with the inborn leaning to hide by day.

**Choices, by the network**, for at most ten minutes at a time:

| choice | what it does |
|---|---|
| rest | stays hidden |
| search | crawls and turns to and fro, along rock |
| follow | goes up the smell of anemones |
| attack | eats at an anemone in reach |
| mate | goes to a grown slug nearby; both can lay afterwards |
| lay | puts an egg spiral on a sheltered rock face |

It smells anemones from about 10 cm (assumption), so the last few in a tank are hard to find.

**Attack.** The anemone closes, as at any touch. The slug eats its tissue bite by bite over hours or nights. Each bite may sting: more from
a large or open anemone, less for a larger slug. An anemone eaten to the foot leaves a piece that regrows with the chance that the keeper's
Remove has now (0.3; assumption). Several slugs may eat at one anemone.

### 3. How it learns

- **The sting memory** holds, for small, middle and large anemones, how much a meal brought and how much it hurt. It moves within
  a few meals and fades over some days without any (rates after *Pleurobranchaea*). It starts empty.
- The network is given what the memory expects of the anemone in reach, beside hunger, harm, light, hour, smell, and a partner near.
- **Hunger overrides it,** as in real slugs.
- The first network is fitted offline to a written rule, with the crab's gate (90 % of held-out choices, 80 % of the important ones).
- Young inherit a mix of both parents' starting networks with small changes, as the crab's do; the memory is not inherited.

### 4. Eggs and young

- Eggs are paid from the slug's reserve; a well fed one lays up to two spirals a week. A spiral stays where it was laid, is visible, and hatches after 11 to 12 days.
- Part of each spiral, half on average, hatches as crawling young that never drift (8; added 2027-01-01).
- The others are larvae: they drift for 1 to 3 days on yolk. Existing rules take many: the overflow, corals, anemones, the gramma.
- Settled young are kept as groups at a place on the rock, a count and their carbon, until 3 mm; then each is a slug of its own. A
  thousand eggs a spiral would otherwise be too many animals to compute. They crawl at random until they smell a small anemone, eat only such ones, and starve
  within days if there are none. No survival rate is set; it is what comes of this.

### 5. Enemies

- The crab eats spirals, young, and sometimes a grown slug. A slug that has eaten in the last days carries the anemone's stinging cells in its back
  appendages: a store that its meals fill. Seized, it discharges some; a crab hurt enough lets go, and learns to leave slugs alone (storage: 14; the numbers: assumptions).
- The gramma eats larvae only (assumption; no report of it eating Berghia was found). Coral-catching rules apply to larvae only.
- A small slug that attacks a large open anemone can be killed by it.

### 6. The page and the shop

- Pixel art: 12 mm is about 8 art pixels, 20 mm about 13. White-grey body, rows of brown appendages, orange marks at the head (from memory; to be checked against photographs). **The
  brown fades within two to three days without food,** so a pale slug is a hungry one. Hidden slugs are not drawn unless the animals layer is on.
- The inspector shows what it does, how full it is, days since its last meal, and what it expects of small, middle and large anemones.
- The shop sells it one at a time and advises one for about 45 L (keepers: 1 per 10 to 12 gallons), so ten in the 455 L tank. It says that
  the slug eats only glass anemones, how many the tank has, and that it starves without them. It sells all the same.
- The next free save format and protocol; tanks of stage 4 are carried over, without slugs.

## Order of building

1. The body, the smell of anemones, the bite and the sting.
2. **The learning test, early.** No eggs, no page. If it fails, building stops and the owner decides.
3. Eggs, larvae, young, the crab as enemy.
4. Page and shop, then the check of the whole.

## Checks

Unit tests on tiny worlds as usual. Longer runs once each, conditions fixed here:

- **Learning test (part 2):** smallest tank, one slug, small, middle and large anemones that are replaced when eaten, 10 days, 3 seeds, each
  with the memory and with a twin whose memory stays empty. From day 4 on, in all three seeds: at least a fifth less harm per carbon eaten
  than the twin, and at least nine tenths of the carbon the twin ate.
- **The whole (part 4):** the three saved half tanks, 30 days, with five slugs (the shop's advice) and without. In every tank: less anemone tissue
  with slugs than without; at least three of the five alive, or fewer than three anemones left; at least two thirds of their crawling in the dark; no
  coral lost that lives in the tank without them. Reported beside it: stings, spirals, young that reach 3 mm, slugs lost to crabs and overflow.
- **What is not covered:** whether a tank is cleared in 2 to 3 months and what follows. That needs one run of about 90 days. It is left out and offered to
  the owner after part 4.
- **Speed:** a tank day costs at most a tenth more with ten slugs.

A failed condition is brought to the owner before anything is changed.

## Left to the builder

- Weight, breathing, share taken up and greatest meal, each with its source or marked as an assumption, frozen before the first run. The
  only breathing rate found for this species (Borgstein et al. 2024) gives contradictory units.
- Crawling speed: only relative speeds were found (59 % faster in the dark).
- Sting strength and chances, the memory's rates, inputs and size of the network, the crab's chances, the pixel art.

## Sources

Read 2026-12-30 through a page reader that summarises, not word for word; numbers must be checked again before they go into the species file.

1. en.wikipedia.org/wiki/Berghia_stephanieae
2. Otter and Katz, SICB abstract 91-4 (sicb.org/?p=39662)
3. SICB abstract P2-85 (sicb.org/?p=6648)
4. State-dependent, visually guided behaviors, 2022 (biorxiv 10.1101/2022.10.24.513581; PMC10560555)
5. SICB abstract P2-74 (sicb.org/?p=6430)
6. Social predation by a nudibranch mollusc, 2024 (biorxiv 10.1101/2024.07.01.600874)
7. Taraporevala et al. 2022, Integr. Org. Biol. 4:obac030
8. Carroll and Kempf 1990, Biol. Bull. (as *B. verrucicornis*; archive.org, biostor-10348)
9. Kristof and Klussmann-Kolb 2010, Front. Zool. 7:5 (PMC2822759)
10. Silva, Cartaxana and Calado 2021, Animals 11:2200 (PMC8388370)
11. Seller's page: saltyunderground.com/category/berghia-qanda
12. Keepers' pages: saltwateraquariumblog.com/berghia-nudibranch-aiptasia-control; berghia.com; reefcentral thread 1989448
13. Selective prey avoidance learning, J. Exp. Biol. 216:3231 (2013)
14. Movement and storage of nematocysts, Front. Zool. 2022 (PMC9016961)

Not reached: Monteiro et al. 2020 (J. World Aquac. Soc., 10.1111/jwas.12645), on feeding frequency and prey size, the likeliest source for how much
it eats. The algae in Berghia: Frontiers Mar. Sci. 2022, 10.3389/fmars.2022.934307.
