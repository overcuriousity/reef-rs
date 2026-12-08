# Stage 3: the animal framework, design

Date: 2026-12-07. Brainstormed with the owner. This is the design round that the stage 3 cast
design (`2026-12-07-stage3-cast-design.md`, section 7) left open: how animals are stored and
stepped, their senses, brains, learning, breeding, the animal hatchery, movement in depth, the
sessile plan, the keeper's removal tool and what the picture shows. It covers all three body plans
at once; the patches of the cast design (section 3 there) build it in order.

## Intent

The cast design settled who comes and in what order. This round settles how an animal lives in the
simulation, so that every patch plugs a species in without changing the core again. The owner's
standing measures hold: behaviour comes from brains within physics, never from scripts (master spec
7); every animal is booked to the mole; the tank stays an honest environment for stage 4's fish.

## Goals

- One framework for swarm, forager and sessile animals; a species is data on a body plan.
- Swarms of tens to hundreds of thousands of real animals at a cost that keeps the run-in, fast
  forward and the hatchery fast.
- Brains that are inherited with mutation; foragers that also learn during life.
- Starter brains seeded with each species' known behaviour, then selected (master spec 7).
- Individual animals visible in the picture where a real one would be.

## Non-goals

- Fish, the keeper at the glass (master spec 6.6; stage 4).
- The hitchhikers after stage 3.
- Gradient training on the server (master spec 7).

## Anti-goals

- Behaviour written as rules in the tank: the scripted behaviour of section 6 exists only to make a
  seed offline and never runs in a tank.
- A death, cap or settlement chance that stands in for something the physics could decide (for
  example, "crab larvae never survive").
- A swarm so costly that the run-in or the hatchery slows by several times.

## Constraints

- Speed gate (master spec 13). Today a tank day takes about 2 minutes on 2 cores (14 settling days
  in 28 minutes, `docs/gates-stage2.md`); the run-in (up to 56 days) and the hatchery are the tight
  limits, not live running.
- The open water is one mixed pool (master spec 5, 6.5). Local differences in open water are only
  the coral plumes and the current; chemistry differs place by place only in rock and sand pores and
  films.
- Grids: environment 6 mm, fine 3 mm, three layers (front 30 %, rock 50 %, back 20 % of the depth).
  The microbe step is 10 s (`DT_S`); corals step every 6 steps (`COR_EVERY`, 60 s).
- Save format and wire protocol may change; worlds are disposable until stage 4's release.
- `CLAUDE.md`: release builds, both normal suites under 8 minutes, unit tests on tiny worlds,
  one on-demand multi-day side-world check per completed patch.

## Approaches

How a swarm is simulated (the decision that shapes everything else):

- **A. Groups with a head count.** Each simulated body stands for several real animals of one
  species and life stage, with one place, one brain and a count. Matter is per head × count.
- **B. Every animal on its own.** Most literal; 100,000 copepods stepped every 10 s would slow the
  run-in and the hatchery by several times and invite a cap on numbers that real tanks don't have.
- **C. Densities per cell, as microbes.** Cheapest; no individual brains or inheritance, against
  master spec 6.6.

**Chosen: B (owner, 2026-12-08).** Foragers are single animals (a group of one). Sessile animals are
colonies, as corals.

**Changed to B (owner, 2026-12-07, during patch 1's build): there are no groups.** Real *Tisbe*
do not move as cohesive groups, and a group with one place and one brain moves as one. Every
swarm animal is an individual with its own place, body and brain; the head count, the target
group size and splitting are gone. Wherever this design speaks of a group below (scent,
brains, predation, corals catching copepods, breeding, larvae, the picture, the speed
fallback), read one animal; section 1 says how. The
cost of B is measured in patch 1 (section 12); if it does not fit, senses run less often or
brains are evaluated every few steps, as the owner decides then.

## Design

### 1. Storage and stepping

> **Amended 2026-12-08 (owner):** a swarm animal is a representative of a fixed number of real animals of its species (copepods: 10), its matter theirs together; it carries dials instead of a brain. See `2026-12-08-stage3-swarm-rules-design.md`.

- **Individuals (owner, 2026-12-07; superseding groups).** A swarm animal is one animal: species,
  life stage, layer, place on the fine grid (sub-cell position as two numbers), heading, reserve
  and structural mass, age, brain, signature. All animals are kept in one list in booking order.
  A brood releases its young as single animals, each with the parent's brain mutated once for
  the brood (siblings share that brain). An animal is gone when it dies or is eaten.
- **Foragers** are single animals in their own list: the same fields with a count of one, plus a
  larger brain, its memory and its learned weights (section 3).
- **Rates (author's call).** Animals sense, decide and move every step (10 s). Eating, breathing,
  excretion and growth are booked every `COR_EVERY` steps (60 s), alongside the corals, from what the
  animal did in those steps. Booking is ordered and deterministic (master spec 13, repeatability):
  groups in list order, random draws from the world's seed and the step.
- **Where animals stand.** An animal is in one layer and on one fine cell: open water, a surface
  (rock face, sand top, glass, a coral's tissue for animals that walk on it), or, for burrowers,
  inside rock or sand (section 4). It never stands in a cell a coral occupies, except where its
  species walks on coral.

### 2. Senses (owner: local and nearby, with individual signatures)

Every animal's network reads:

- **Taste and smell** of food and chemistry at its cell and at a few cells ahead in four to eight
  directions (author's call on the number), so gradients near surfaces can be followed. In open water
  this is the pool plus the plume there; on surfaces and in pores it is the film, pore water and
  particles of that place. What counts as food is the species' diet (cast design, section 2).
- **Light** at its eyes and ahead (the light picture the films already use).
- **Touch:** rock, sand, glass, coral tissue, another animal.
- **Current:** speed and direction at its place from the stored three-dimensional current.
- **Its body:** reserve, harm in the last steps, oxygen and ammonia stress, time since last meal,
  life stage.
- **Scent of other animals (owner: signatures now).** Every species has a fixed scent, a short
  vector of numbers in its species data; every animal (or group) adds a small individual part,
  inherited from its parents with noise, so kin smell alike. An animal senses the summed scent of
  the animals near it, weighted by count and distance (author's call: a few numbers, a reach of a few
  fine cells, carried a little downstream by the current). Nothing labels a scent "crab" or
  "kin": what a scent means is for selection (swarms) or learning (foragers) to find.

### 3. Brains

> **Amended 2026-12-08 (owner):** swarm animals have no network: each runs its species' rule, written from the sources, with a few dials inherited with mutation. Foragers keep the networks below. See `2026-12-08-stage3-swarm-rules-design.md`.

- **Swarm brains (author's call on sizes).** One small fixed network per group, of the shape and
  cheap activation of the microbe network (`net.rs`): about 24 inputs, 8 hidden, about 6 outputs
  (move direction, speed, eat, settle on or leave a surface, rest/hide, breed). Breeding is an
  output that acts only above the species' reserve threshold and in the breeding stage (author's
  call). Inherited
  with mutation; no learning in life (master spec 6.6).
- **Scripted behaviour for the smallest animals stays open (owner's note, 2026-12-07).** The owner
  noted that very small organisms may be needlessly hard to run on a network and that a simple
  scripted behaviour would be acceptable for them, to be explored beside the networks later. Not
  decided: patch 1 builds the networks as designed; the scripted copepod rule that Task 12
  writes for the seed makes a later comparison cheap (the same senses in, the same outputs out).
- **Forager brains (owner: learning already in stage 3).** A larger network with memory: about 32
  inputs, 16 hidden units that also feed back into themselves at the next step (so state carries
  from step to step: keep heading somewhere, keep hiding till dark), about 8 outputs. Sizes are
  author's calls.
- **Learning: reward-gated Hebbian (owner).** Each connection carries inherited plasticity numbers
  (how much the weight changes when its two ends fire together, and the parts that depend on each
  end alone, in the style of evolved neuromodulated plasticity). A connection changes only while a
  modulating signal is present. The signal is computed from the body, not chosen: energy gained,
  harm (a nip, low oxygen, ammonia), each with an inherited weight. Learned weights are bounded and
  are not inherited; the young start from the parent's inherited weights and plasticity, mutated.
  Cost: a few multiplications per connection per step, for dozens of animals.
- **Inheritance.** Brains, plasticity numbers, signature and nothing else are passed on. Mutation
  as for corals' networks (author's call on rates, recorded in the species files).

### 4. Movement, layers and depth (owner: each animal has a layer, crosses in water)

- In open water a swimming animal moves by the current plus its own swimming (speed and direction
  from its brain, capped by the species' speed). Copepods and larvae are mostly carried; the same
  three-dimensional current carries the coral pieces adrift (`coral/drift.rs`).
- On surfaces a crawling animal moves along the face from fine cell to fine cell, round corners as
  xenia's feet do. A trochus also crawls on the glass.
- **Crossing layers (owner).** In open water an animal can move to the neighbouring layer as one of
  its moves; where front rock meets the rock behind it, a crawler can cross there. One number per
  animal; nothing else joins the layers but the pool, as today. The back layer has no cells: an
  animal there is in open water with nothing to stand on, its floor taken as bare (master spec 5);
  it can swim back. (author's call)
- **Front glass films (owner).** The front pane becomes a microbe place: a film on the inside of the
  front glass of every layer-front column, lit by the lamp, fed by the pool, growing by the same
  rules as films on rock surfaces, with its own slots. It is drawn as a haze over the view, which a
  trochus grazes clean where it crawls and which the keeper can wipe (a new key holder action,
  logged). Crawlers in the front layer reach it. This is a change to the microbe core and is built
  in patch 2; the run-in gate is run with it in the fresh tank. Side and back glass get no films.
  (author's calls on which panes and the wipe)
- **Burrowers.** Bristle worms move into rock insides and sand; copepods do not (cast design,
  section 3b). Inside,
  an animal is in the environment cell's inside or a sand cell and eats there (section 5). It comes
  out onto the surface by its own choice (at night, by its seed; cast design, section 2).
- An animal at the overflow leaves the tank, booked as exported (as pieces adrift do).

### 5. Body: eating, breathing, excretion, death (all plans)

- **Diet is data** (cast design, section 2): microbe strains selected by ability, particles,
  dissolved organic carbon, keeper food, coral tissue, other species by name.
- **Eating films and drifting cells.** An animal grazing a place takes strain biomass from that
  place's slot (or the pool), within the shelter rule the grazer strains already obey: firm-holding
  strains are spared (master spec 6.4). (author's call; the reach is species data.)
- **Eating animals.** A predator takes heads from a group it touches (or a single animal) by its
  species' capture rate; the prey's matter becomes the predator's food, the uneaten part particles.
- **Corals catch copepods (cast design).** A copepod group touching an extended polyp patch of a
  species that catches them loses heads at a rate set by the coral species' capture data and the
  patch's extension; the coral books them as caught food, as it books particles today. Xenia catches
  none.
- **Breathing and excretion.** Oxygen from the pool in open water and at surfaces, from pore water
  inside rock and sand; ammonia and phosphate given off there; faeces as particles. Every animal
  suffers from ammonia, nitrite, low oxygen and temperature outside its range, by species data
  (cast design, section 2).
- **Death.** By starvation (reserve gone), harm, stress, predation, and old age (species lifespan).
  A dead animal becomes particles where it is; a dead group's heads likewise.
- **Oxygen sharing.** Animals and corals share the step's oxygen limit (`coral.uptake_share`) by
  what each asks; upkeep first (author's call, as for corals).

### 6. Breeding and life stages (owner: follow real life; the crab breeds too)

- **Swarms breed in the tank.** Copepods carry egg sacs, amphipods and capitellids brood: a group
  with reserve above its species' threshold and of the breeding stage makes a new group of young at
  its place, with the parent's brain mutated. Young are a life stage with their own size, diet share
  and stage length (species data). Copepods (a generation in about 10 days at 25 °C) evolve in the
  tank.
- **Foragers breed with drifting larvae (owner).** Crabs have two sexes; a mated female carries eggs
  and releases zoea larvae as a drifting group. Trochus spawns (author's call: male and female, as
  *Trochus* is); its larvae drift a few days without feeding. Larvae are groups of the swarm plan
  with the species' larval data: they feed (crab) or not (trochus), are carried by the current,
  exported at the overflow, eaten by corals, Aiptasia and the sponge where those catch them, and
  settle when their larval time is over and they meet a fitting surface.
- **Mating (author's calls).** A trochus spawns by a brain output: eggs and sperm go into the pool
  as gametes that live for some hours (species data). Since the pool is mixed, the fraction of eggs
  fertilised follows the concentration of the other sex's sperm in the tank's water, by a published
  sperm-limitation curve for broadcast spawners, to be sourced with the species file. A few snails
  in 450 L then fertilise few eggs unless they spawn together, as in the sea. A crab mates when a
  male touches a receptive female (after her moult, species data); she then carries eggs. A settled larva becomes a
  single forager with the parents' mutated brain. Nothing decides their survival but the tank's
  physics; whether crabs or snails multiply is a finding.
- **Sessile animals** grow and split as corals do (Aiptasia by foot pieces; the sponge by spreading
  its crust).

### 7. The sessile plan (author's call)

The sponge and Aiptasia are corals in the code: two new `BodyPlan` variants beside `StonyBranching`
and `SoftStalked` in `coral/species.rs`, so the colony list, the shared oxygen limit, plumes,
Place/Remove, the inspector and the hatchery come with them. The sponge is an encrusting crust that
needs no light and filters bacteria, drifting cells and dissolved carbon, shedding particles (the
sponge loop). Aiptasia is a polyp with symbionts that catches copepods and larvae and spreads by
foot pieces.

### 8. The animal hatchery

> **Amended 2026-12-08 (owner):** swarm species have no hatchery and no seed; their dials evolve in the tank. What follows holds for foragers. See `2026-12-08-stage3-swarm-rules-design.md`.

- **Score (owner):** the carbon alive at the end of the run in the animal and all its offspring
  (groups: count × body), as for corals; 0 if all died.
- **A forager's life in the hatchery is a fixed span (owner).** Learning runs from the start and the
  score is taken after a set number of tank days (author's call: 20 to 30, fixed before outcomes are
  seen), counting any young settled in that time. Learning that pays within weeks is selected;
  slower effects over years are not, which the hatchery's record states.
- **Water in an animal's side world (owner: chemistry held, food eaten down).** Dissolved chemistry
  is held from the reference tank as the coral hatchery holds it. Food is not held: films, drifting
  cells, particles and prey are eaten down and regrow by the side world's own physics, and the
  feeder's particles arrive by the tank's day as in the coral hatchery. Numbers are then limited by
  food, and selection rewards using it, not the run's length.
- **Computing.** The hatchery runs on the desktop's CPU cores, all of them. The owner offered a
  local GPU (2026-12-07) if the side world can be emulated there. (author's call:) the hatchery is
  built on the CPU first and measured in patch 1 and 2; only if a needed hatch does not fit in about
  a day of computing is a GPU port of the side world proposed to the owner, as its own decision.
- **Side world (owner: its food and its predators).** A piece of the reference tank's rock and
  water with its films (the coral hatchery's water rule, master spec 8), the species' food, and the
  species that eat it as stand-ins that run their own stocked brains without evolving: copepods
  with Pocillopora polyps; trochus and amphipods with the crab once it exists. Species bred before
  their predators existed are hatched once more at the end of stage 3, together with the corals
  (cast design, section 3).
- **Seeds (owner: offline fit to a scripted behaviour).** For each species the known behaviour is
  written as a plain rule of the senses (crab: hide by day, forage at night; copepod: graze films,
  leave the surface into the water at night; trochus: graze lit films, keep moving), each with its
  source. The hatchery fits a network to copy the rule offline on the desktop CPU (an evolution
  strategy or least squares on recorded senses; no GPU, never on the server), puts that seed into
  the first generation beside the naive network, and selects as for corals. The hatchery's record
  states whether the stock kept the seeded behaviour (master spec 7). A forager's seed sets its
  inherited weights; its plasticity numbers start small and are selected.
- **The corals' hatchery gets the crab's nip (owner: touch first, bite a moment later).** A crab
  touches a patch before it bites; the bite comes a short time after the touch (author's call:
  about 10 to 30 s) and takes tissue in proportion to the patch's extension at the moment of the
  bite. A coral that draws in on touch loses little. The coral hatchery's stand-in crab touches and
  bites the same way, and its side world holds copepods for the corals to catch.

### 9. Keeper

- **Removing (owner: the Remove tool, Aiptasia may regrow).** The existing Remove tool also takes
  Aiptasia and single foragers (crab, trochus). Removing an Aiptasia leaves a small chance (species
  data, sourced from keepers' reports where possible) that a piece of its foot survives on the rock
  and regrows. Swarm groups cannot be removed.
- **Adding.** The shop sells trochus (cast design, section 4).
- **Feeding.** Automatic feeding's day's food gets a share for each kind of animal that eats added
  food (master spec 6.7, keeper panels design), under the tank's cap. Each share is a fixed fraction
  of that kind's living carbon, like the corals' rule (author's call; the fraction is species data).

### 10. The picture

- **Individuals are drawn (owner).** A group is drawn as its head count of animals around its
  place, each with a steady offset set from the group's number, so they don't flicker and move as
  the group moves. Clicking one opens its group in the inspector (count, stage, reserve). Foragers
  are drawn and inspected singly. Each species' look is judged against the real animal as detailed
  pixel art and shown to the owner in a browser screenshot (owner's standing rule). Where counts are
  very high the builder may cap what is drawn per cell, without changing the simulation.
- **Hidden animals (owner: not drawn; a layer shows them).** Animals inside rock or deep sand are
  not drawn; worms appear when they come out onto a surface. The layers panel gets an animals layer
  with the density of each species, hidden ones included.
- **What leaves an animal is drawn where it leaves (owner, 2026-12-09).** Faeces, the uneaten part
  of prey, a dead animal or group's heads, the sponge's shed particles and Aiptasia's (as for
  corals) appear as particle motes at the animal, group or colony that gave them off and are then
  carried by the current. This uses the mechanism of the roadmap, section 12 (corals' shed
  symbionts and lost tissue): the server sends each source's release since the last frame by kind,
  the page starts that many of the particle motes there, so the number drawn still follows the
  open water's `pom_c`. Each kind has its colour (faeces darker than coral matter). If section 12
  is not built when stage 3 needs it, stage 3 builds it for corals and animals together. Microbes
  leaving films are not drawn this way (owner).
- Animals are sent over the wire (a new protocol version); a tank file of a new format holds them.
- **Who draws (author's call).** The builder draws each species in code as the corals are drawn
  (`js/` beside `coralscene.js`). The owner's acceptance of a browser screenshot closes the patch
  that brings the species; it does not hold up the patch's other tasks.

### 11. What each patch builds of this framework (author's call)

1. **Framework and copepods:** groups, senses (with scent), swarm brains, movement in open water
   and on surfaces and between layers, body and booking, breeding with young, corals catching
   copepods, the hatchery for swarms with seeds and a predator stand-in, the picture and the
   inspector for groups, the animals layer, save format and wire protocol. The grazers' stand-in
   death is lifted where copepods graze (open water, surfaces, top of the sand) and stays in rock
   insides and deep sand (cast design, section 3b).
2. **Trochus:** single foragers, the brain with memory and Hebbian learning, crawling on faces and
   glass, films on the front glass and the keeper's wipe, sexes, spawning and drifting larvae, the
   hatchery for learners, the shop entry, Remove for foragers.
3. **Bristle worms and amphipods:** burrowing into rock insides and sand; the stand-in death removed
   everywhere.
4. **Sponge and Aiptasia:** the two new coral body plans, catching copepods and larvae, Aiptasia's
   foot pieces and regrowth after removal.
5. **Crab:** predation on groups and foragers, the nip, zoea larvae, the crab stand-in in the
   hatcheries; then the corals' and earlier animals' re-hatch, and the fresh tank (cast design,
   section 4).

### 12. Gates and findings

The gates of the cast design hold, with: conservation including every animal at every coral step;
repeatability with animals; **speed (owner): the fresh tank's run-in with the full cast takes at
most 1.5 × stage 2's wall time on the same 2 cores** (stage 2: about 2 minutes per tank day), and
live running stays real time with room. If it is slower, group sizes grow or senses run less often
until it fits (author's call on which). Each patch measures its own cost per tank day on the
reference tank so the budget is watched as the cast grows. Findings add: whether stocks kept their
seeded behaviour; what learning changed in a forager's life; whether crab or trochus larvae ever
settled; copepod evolution in the tank.

## Left to the builder

- Network input lists, sizes and mutation rates within the shapes above.
- How many directions the senses look ahead, the scent vector's length and reach.
- The bite delay within 10 to 30 s; the regrowth chance after removal.
- Each species' numbers (body, metabolism, stage lengths, speeds, capture rates, lifespans,
  group sizes, scripted seed behaviour), sourced and recorded as the coral species files do.
- Whether to cap drawn animals per cell, and how.
