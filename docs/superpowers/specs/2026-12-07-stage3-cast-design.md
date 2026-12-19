# Stage 3: the cast that travels with live rock, design

Date: 2026-12-07. Brainstormed with the owner. This document settles **which animals stage 3 brings,
in which order, how a species plugs in, and what follows after stage 3**. The animal framework's
internals (senses, brains, learning, the animal hatchery, movement in depth) get their own design
round; section 7 lists what that round must settle.

## Intent

The master spec (section 12) widened stage 3 on 2026-12-07 to "copepods, the trochus snail and
everything that typically travels with live rock", without naming the rest. The owner wants a cast
that is **realistic for the simulation** (affordable, every animal booked to the mole) and still
**a realistic ecosystem**: food chains close, populations regulate each other, nothing is scripted.
The animals arrive **gradually and as modules**, one patch at a time.

The cast is chosen **by role first** (decided by the owner): one species for each job the tank's
cycle needs, plus one nuisance that gives the keeper a real decision. More hitchhikers go on a list
for after stage 3.

## Goals

- Every role the tank's matter cycle lacks is filled: microbe grazing with a real predator in place
  of the grazers' stand-in death rate (master spec 6.4), film grazing, detritus processing inside
  rock and sand and on surfaces, filtering of bacteria and dissolved carbon, predation on
  invertebrates.
- Each species is a package (master spec 11): a definition file, sprites, a species sheet and
  starter brains. Most later hitchhikers are added as data on an existing body plan.
- Conservation holds: every animal books carbon, nitrogen, phosphorus and oxygen through eating,
  breathing, excretion (ammonia, phosphate), faeces (particulate organic matter) and death.
- At the end of stage 3 a fresh tank starts from live rock carrying the whole cast, and copepods
  and the rest take part in the run-in.

## Non-goals

- Fish (stage 4) and learning in life beyond what a body plan needs here.
- The framework's internals (section 7).
- Hitchhikers on the later list (section 6).
- Plants and macroalgae that travel with rock (Valonia, Caulerpa); they belong to the microbe and
  algae side, not this cast.

## Anti-goals

- A species whose behaviour is scripted (follow the light, eat when hungry by rule). Behaviour comes
  from the brain within the body's physics (master spec 7).
  **Exception (owner, 2026-12-08):** swarm species (copepods, later bristle worms and amphipods)
  run a rule written from their known behaviour, whose few numbers are inherited with mutation
  and selected in the tank (`2026-12-08-stage3-swarm-rules-design.md`). Foragers keep networks.
- Many look-alike species that cost a body each and add nothing to the cycle.
- Parameters tuned after the outcome is seen without a changelog entry (master spec 13).
- A predator or pest so strong that the cast collapses in every run; the crab and Aiptasia are
  regulated by their own needs and by the keeper, not by caps.

## Constraints

- Speed gate: real time on two cores with room to spare (master spec 13). Swarms of thousands of
  copepods must be cheap per individual.
- Grids: environment at 6 mm, corals and animals at 3 mm, three layers of depth (master spec 5, 12).
- Save format changes are allowed: worlds are disposable until the release of stage 4 (master spec
  12).
- Tests per `CLAUDE.md`: normal tests are unit tests on tiny worlds; multi-day runs only on demand,
  once, when the stage is complete.

## Approaches

Considered for how a species plugs in:

- **A. A few animal body plans in code, species as data.** As corals do today (`BodyPlan` in
  `crates/reef-core/src/coral/species.rs`, the species in `species/<name>/species.toml`). Three
  plans cover the stage 3 cast. A species needing a new mechanism adds it to its plan. Costs a
  careful design of the plans up front.
- **B. One body plan per species in code.** Most faithful per species; every one of about twenty
  species across stage 3 and the later list becomes a code module.
- **C. One generic animal, everything a parameter.** Most modular; one body fits a sponge and a
  crab badly, against the goal of realism.

**Chosen: A (owner, 2026-12-07).** It extends the coral pattern and keeps the promise of master spec
11 ("adding a species does not change the core") for most of the later list.

## Design

### 1. The cast, by role (decided by the owner, 2026-12-07)

| Role | Species | Body plan | Eats | Eaten by |
|---|---|---|---|---|
| Microbe grazer | copepod, *Tisbe* sp. | swarm | films, diatoms, single-celled grazers, detritus | corals, Aiptasia, crab |
| Film grazer | trochus snail, *Trochus* sp. | forager | films on rock and glass | crab (rarely) |
| Detritivore, inside | bristle worm, a small capitellid such as *Capitella* sp. | swarm | detritus with its microbes, in rock insides and sand | crab |
| Detritivore, surfaces | amphipod, gammarid such as *Elasmopus* sp. | swarm | detritus and films on rock | crab; stage 4 fish |
| Filter feeder | encrusting sponge, *Halisarca caerulea* | sessile | bacteria and drifting cells, dissolved organic carbon | — |
| Nuisance | glass anemone, *Exaiptasia diaphana* | sessile | copepods, keeper food; carries symbiotic algae | keeper removes it |
| Predator | rubble crab, a generic xanthid of the *Chlorodiella*/*Pilodius* group | forager | algae, detritus, worms, amphipods, small snails; nips coral | — |

- **Corals catch copepods** (owner). Pocillopora and Aiptasia feed on copepods that touch their
  polyps, as real cnidarians take zooplankton. Xenia does not: xeniids take almost no zooplankton
  and live on photosynthesis and dissolved organic matter.
- **The crab's diet is mostly unstudied.** Literature found on 2026-12-07: the *Chlorodiella*,
  *Pilodius*, *Cyclodius* clade is common on reef rubble (phylogeny of Chlorodiellinae); a
  stomach-content study lists *Leptodius affinis* as an omnivore eating algae (cited in PMC10863281);
  stomach analysis of xanthids is unreliable because prey fragments are too small (Toxins 17:228,
  2025). Predation on invertebrates and nipping coral polyps come from keepers' reports. So the
  crab's diet split and nip rate are **author's calls**, marked as such in its species file and
  fixed before its outcome is looked at; body and metabolism come from general decapod physiology.
- **Species names are to be checked** against the literature when each species file is written.
  *Halisarca caerulea* is chosen because the sponge loop (dissolved carbon taken up and shed as
  detritus) was shown on it (de Goeij et al. 2013, Science 342:108). *Exaiptasia diaphana* is a
  model organism with good data on its symbionts. The bristle worm is a small deposit-feeding
  capitellid (a few mm to about 2 cm) that swallows sediment with its detritus and microbes;
  *Capitella* blooms where sediment is rich in organic matter, which signals overfeeding.
  *Eurythoe complanata*, the common live-rock fireworm, was first chosen and dropped after review
  (owner, 2026-12-07): it grows to about 15 cm, too large for the swarm plan, and is a crevice
  scavenger rather than a deposit feeder. That *Capitella* occurs in reef live rock and sand is to
  be checked. The amphipod genus is the least settled.
- Amphipods and bristle worms move from "later patches" in master spec 12 into stage 3.
- The crab's nip brings back the cost of a touch to corals that the hatchery dropped until stage 3
  (master spec 8), in a form a withdrawal can protect against.

### 2. Body plans (approach A)

- **Swarm:** thousands of individuals, each a simple body (energy reserve, size, stage of life) with
  a very small inherited network and little or no learning in life (master spec 6.6). Copepods in
  open water and on surfaces; amphipods on rock surfaces; bristle worms in rock insides and sand,
  coming out at night.
- **Forager:** dozens of individuals with a fuller body and a larger network with memory (master
  spec 6.6). Trochus, crab; later the mantis shrimp.
- **Sessile:** patches on the 3 mm coral grid, reusing the coral machinery for tissue, symbionts
  (Aiptasia), feeding by contact and the withdrawal reflex. Sponge as an encrusting crust that needs
  no light; Aiptasia as a polyp that spreads by splitting off pieces of its foot.
- **Diet is data.** Each species lists what it eats from one shared set of food sources: microbe
  strains selected by ability (photosynthesis, silica shell, grazing, ...), particulate organic
  matter, dissolved organic carbon, keeper food, coral tissue, and other species by name. A later
  predator names its prey; the prey's files do not change.
- Every plan suffers from ammonia, nitrite, low oxygen and temperature outside its range, by
  species parameters, so that survival through the run-in follows from physiology (section 4).

### 3. Order of the patches within stage 3 (author's proposal)

1. The animal framework; copepods; corals catch copepods. (The `stage2-hatch` stocks are already
   built in, commit 46127f7; nothing to adopt.)
2. Trochus: the first forager.
3. Bristle worms and amphipods: the detritus loop.
4. Aiptasia: the sessile plan. (Owner, 2026-12-11: the sponge is deferred to after stage 3,
   section 6; Aiptasia creeps on its foot, as real ones do; xenia stays as built. Sources:
   `docs/tasks/2026-12-11-sessile-movement-sources.md`.) **Done 2026-12-19** (approach C, design
   `2026-12-13-stage3-patch4-aiptasia-design.md`; checks in `docs/gates-stage3.md`; open owner
   decisions in `docs/handoff-stage3-patch4.md`, section 3).
5. The crab: predation on invertebrates and coral nips.

Each patch is built and tested on side worlds and tiny unit worlds; the public tank is not migrated
through the patches.

- **One multi-day check per patch (decided by the owner, 2026-12-07).** When a patch is complete it
  gets one on-demand multi-day side-world run (for example: copepods regulate the grazer microbes
  before trochus is built on them). This is an exception to `CLAUDE.md` for stage 3's patches and
  is written into `CLAUDE.md` with the plan. Normal suites stay unit tests.
- **Stage 3 stays on a branch (decided by the owner, 2026-12-07).** Patches are not deployed; the
  public server keeps the stage 2 tank until the fresh tank of section 4 replaces it. No migration
  path per patch.
- **The corals are hatched once more after patch 5 (decided by the owner, 2026-12-07)**, with
  copepods as prey and the crab's nip in the hatchery's side world, before the fresh tank starts.
  One long run per species.

### 3b. The grazers' stand-in death (author's call, after the owner's question)

Every tank started after stage 3 carries the cast, so no tank kind needs the stand-in. What remains
is place: copepods graze open water, surfaces and the top of the sand; they do not reach rock
insides or deep sand. There the bristle worms take the role by deposit feeding: they swallow
microbe biomass with the detritus, as real deposit feeders do. In the finished stage 3 the
density-dependent stand-in death of master spec 6.4 is removed everywhere. During the build it
stays only in places no animal yet covers. Films eaten bare in the end check fail the run-in gate
and are answered by a re-fit (section 4). A later dry-rock start is stocked with copepods by the
keeper, as real keepers do. Removed everywhere (owner, 2026-12-11), with or without worms in the
tank.

### 4. Arrival: a fresh tank at the end of stage 3 (decided by the owner, 2026-12-07)

- When all five patches are in, a new tank starts from live rock that carries the whole cast, as
  real live rock does. By chance (the species' `forager.rock_chance`, one in three) it also brings
  one young trochus. Trade-sized trochus do not travel with rock: the keeper buys them and adds
  them after the run-in (master spec 12, stocking). The public tank is replaced once. (Amended by
  the owner, 2026-12-09: the earlier text said live rock carries no trochus at all.)
- **The rock's organic load stays as calibrated (author's proposal).** The owner noted that much of
  a rock's hitchhikers die during a run-in and asked whether the rock should carry less dead
  material. Proposal: the dead material (`live_rock.dead_c` and its N and P) is reduced by exactly
  the carbon, nitrogen and phosphorus of the animals seeded into the rock, so the total organic
  load equals today's calibrated one. The animals then live or die by their physiology; the dead
  become dead material by the normal path. The run-in remains comparable to the fitted one
  (`docs/handoff-run-in.md`), and how much of the cast survives is a finding. Rationale: most of
  real die-off is sessile life (sponges, tunicates, algae) and film, while the mobile hitchhikers
  are the hardy survivors with little biomass; no numbers for that split were found.
- The run-in gate and the dose test are run once on the new tank; if they fail, the re-fit rule of
  stage 2 applies (master spec 12, at most three runs, changelog entry). (Author's call:) a re-fit
  may also touch animal parameters and seeding densities, each with a changelog entry and its
  reason; after three failed runs the builder stops and asks the owner.
- **The keeper can add animals (author's call, from master spec 6.7).** The shop sells trochus, as
  real shops do; the other species come only with the rock. A species that died out does not come
  back on its own.

### 5. Gates and findings

Proposed for the framework's design round to confirm:

- Gates as before: conservation, run-in (now with the cast), speed with the full cast, repeatability.
- Findings: which species survive the run-in and in what numbers; copepod numbers against film and
  grazer densities; whether the grazers' stand-in death can be removed without films being eaten
  bare; detritus in rock and sand with and without worms and amphipods; sponge growth in caves;
  Aiptasia spread with and without feeding; crab effects on the swarm species and on corals.

### 6. After stage 3: the hitchhiker list (owner: role first, more hitchhikers after)

Roughly in order of what each adds:

- encrusting sponge *Halisarca caerulea* (deferred from patch 4 by the owner, 2026-12-11: less
  interesting than the rest of the cast); the sponge loop and its crawling, at most about 4 mm a
  day, are in `docs/tasks/2026-12-11-sessile-movement-sources.md`;
- *Eurythoe complanata* fireworm: a forager-sized scavenger in rock crevices;
- mantis shrimp (owner, 2026-12-07): a forager with a strike; a strong predator on snails and
  crustaceans;
- *Trapezia* guard crab: lives only in Pocillopora, eats its mucus and defends it; travels with
  coral, not rock;
- *Berghia* nudibranch: eats Aiptasia, the keeper's biological answer to it;
- feather duster worm (filter feeder, withdraws when touched) and spaghetti worm (deposit feeder);
- *Asterina* stars and *Ophiactis* brittle stars, both of which split to multiply;
- *Stomatella* snails and chitons (grazers);
- vermetid snails and *Convolutriloba* flatworms (nuisances);
- tunicates;
- the small animals already on the later list of master spec 12: nassarius snail, hermit crab,
  cleaner shrimp, pistol shrimp, bubble-tip anemone.

### 7. For the framework's design round

Not settled here: senses (smell from the current, sight from light, touch and flow, individual
signatures); network sizes and inheritance; the learning rule for foragers; the animal hatchery
and what it scores; movement in depth across the three layers (open since stage 2); how a swarm is
stored and stepped within the speed gate; reproduction and life stages per plan; whether the sponge and
Aiptasia are corals in the code or animals reusing coral parts (colony list, shared oxygen limit,
plumes, Place/Remove, the inspector); how the keeper removes Aiptasia or the crab (a tool, like Remove for corals); what the picture shows of hidden
animals (worms in rock).

### 8. Master spec

When this design is approved, master spec section 12 is updated: stage 3 names the cast of section
1 and the order of section 3; amphipods and bristle worms leave "later patches"; the list of
section 6 is added there.

## Left to the builder

- The amphipod genus and the confirmation of each species name against literature.
- Each species' numbers, sourced and recorded as the coral species files do; the crab's diet split
  and nip rate as marked author's calls.
- Seeding densities of each species in the fresh live rock.
