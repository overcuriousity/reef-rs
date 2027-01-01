# Stage 3, patch 5: the rubble crab (design)

Date: 2026-12-19. Branch `claude/intelligent-mayer-c3221n` (on master cb7d21c, patch 4 merged as
PR #45). Owner's decisions of 2026-12-19 are marked **(owner)**; everything else is the
**(author's call)** and the owner may overturn it. Sources: `docs/tasks/2026-12-19-crab-sources.md`
(cited below as "sources note, item n").

## Intent

The crab is the cast's predator (cast design, section 1): a small xanthid rubble crab that comes
with live rock. It eats algae, detritus, worms, amphipods, copepods and small snails, and nips
coral. Its role is to close the cast's food web from above and to bring the cost of a touch back
to the corals (master spec 8).

**The owner wants the crab to be the first animal whose behaviour comes from a neural network
that learns during its life (owner, approach B):** "I want to finally utilize the neural
networks." What the owner expects to see: the crab **behaving naturally, and adapting its
behaviour to optimise its survival and reproduction based on its environment** (owner). A crab
in one tank should, over weeks, come to behave differently from a crab in another, because of
what each tank taught it.

## Goals

- A crab hides in a shelter in the rock by day and forages at night from its first day, as
  rubble xanthids do, without any learning first.
- Its choices come from a small network that **learns in life from reward**: carbon gained
  counts for, harm, stress and spent energy count against. What it learns is readable: it comes
  to prefer what pays in its tank (for example, coming out when the feeder fires, hunting where
  amphipods are, leaving alone a coral that pulls its polyps in).
- What it inherits (starting weights, learning rates, innate drives) passes to its young with
  mutation and recombination, so evolution in the tank acts on its learning, not only on its
  behaviour.
- **Predation**: it takes swarm animals out in the open and hidden heads from the rock's pools
  while it shelters; it cracks small trochus. Every eaten animal is booked to the mole.
- **The nip** (framework design, section 8): a touch, then a bite 10 to 30 s later that takes
  coral tissue in proportion to the polyps' extension at that moment. A coral that pulls in on
  touch loses little.
- **A life cycle**: sexes, moults, mating when a male meets a female just after her moult, a
  brood carried under her abdomen, zoea larvae that drift and feed, a megalopa that settles.
- Live rock brings a pair of crabs, the shop sells them, Remove takes them out; the page draws them as pixel art; the
  inspector shows what a crab is doing and what it has learned.
- The coral hatchery's stand-in nip (Disturb three times a day) is replaced by a real crab in
  the side world with the seed network, learning in life but not evolving (framework design,
  section 8: "stand-ins that run their own stocked brains without evolving"), ready for the
  corals' re-hatch after this patch. Its cost is one forager per side world.

## Non-goals

- A forager hatchery. The crab's starting network is fitted offline (section 4); learning in life
  and evolution in the tank do the rest. A hatchery is proposed only if the check of section 9
  shows the starting network fails (then it must be resumable first, behaviour rules design 5).
- The corals' re-hatch and the fresh tank of cast design section 4: they follow this patch, each
  its own step.
- Networks for any other species. The trochus, swarms and Aiptasia keep their rules.
- Predators of the crab (none in stage 3; fish are stage 4).
- A GPU. Everything here fits the CPU (CLAUDE.md: ask first).

## Anti-goals

- A crab that has to learn the basics before it can survive: getting free when blocked, not
  falling, closing up when hurt. The trochus network failed exactly there (behaviour rules
  design, "Why"). Those are reflexes in code here.
- A network that drifts without effect, as the corals' did: what it chooses must change what the
  crab eats and whether it lives. The check (section 9) compares learning crabs with the same
  crabs not learning; a learning crab that does no better is a failed design, not a finding to
  file.
- A crab so strong it eats the swarm species out in every run, or held back by a cap. It is
  regulated by its own needs, its numbers and the keeper (cast design, anti-goals).
- Learned behaviour inherited (Lamarck): the young inherit the parents' starting network, not
  what the parents learned.
- Parameters tuned after seeing outcomes without a changelog entry (master spec 13).

## Constraints

- Speed: a tank day with crabs stays within the framework's 1.5x budget against stage 2 (patch 4
  measured about 144 s a tank day). A handful of crabs with a network of a few hundred weights
  each is negligible; the cost to watch is the prey search, which is bounded by reach.
- Repeatability: a crab's choices and learning are the same on any thread count (its draws come
  from its id and the step, as `SIN_CHANCE` does; each crab updates only itself).
- Conservation: everything a crab eats, breathes, excretes, moults and dies into is booked.
- Save format 28 and wire protocol 14 (the crab's network and state are saved).
- Tests per CLAUDE.md: unit tests on tiny worlds; the multi-day check (section 9) on demand,
  once, when the patch is complete.

## Approaches

- **A. A rule set with inherited dials**, as the trochus and the swarms. Cheap and readable, but
  the crab would not learn in life. Declined by the owner.
- **B. Reflexes in code, choices in a learning network (chosen, owner 2026-12-19, the details
  the author's call).** Written motor programs carry out what the crab chooses; a network chooses
  among them and learns from reward in life; starting weights, learning rates and innate drives
  are inherited and evolve.
- **C. The trochus's old network revived** (commit 74f6d3a: inherited weights, Hebbian
  plasticity modulated by a body signal, a fitted seed): it would have to learn steering and
  escape too; its seed fit reached 17 to 27 % agreement. Dropped.
- **D. A network that evolves but does not learn in life**: does not adapt within a life, which is
  what the owner asked for. Dropped.

## Design

### 1. The species

- *Chlorodiella nigra* (Forskål, 1775) (WoRMS AphiaID 209136, accepted; sources note, item 1)
  stands for the *Chlorodiella*/*Pilodius* group: carapace about 8 mm wide in collections, known
  to 20 mm; its larval stages are described. Life-history numbers come from *Leptodius exaratus*,
  a xanthid of similar size, where *C. nigra* has none. One simulated crab is one real crab.
  Correction to the cast design: PMC10863281 is a gut-microbiome study that only lists
  *Leptodius affinis* as eating algae; the xanthid diet paper is PMC10870924 (Patel et al. 2024).
- **Size:** an adult of 12 mm carapace width (author's call within 10 to 15 mm). About 0.5 g wet
  (*Leptodius* weights scaled by width cubed), 33 % dry, ash 35 % of dry. Carbon share of the
  organic part and the carbonate in the shell: assumptions, recorded in the species file.
- **Metabolism:** oxygen uptake from the *Pachygrapsus* model (mass exponent 0.754, about
  10 umol O2 per g wet per hour at 26 C, Q10 about 1.48), marked "abstract only". Assimilation
  and the greatest ingestion rate: assumptions.
- **Tolerances:** low oxygen from the crustacean mean lethal level (2.45 mg per L); ammonia,
  nitrite and temperature from non-xanthid sources or assumptions, each marked.
- **Diet (author's calls, marked in the file, fixed before any outcome is seen):** films and
  algae (Photo and Shell strains), particles, keeper food, coral tissue, and animals: tisbe,
  elasmopus, capitella, and young trochus below a shell size it can crack (author's call: the
  `young` stage). It lists its prey in `eats_animals`, so the existing predator sense makes
  copepods and amphipods jump away from it (predator sense decision). Preference weights are
  inherited (section 4) and learning acts on top of them.
- **Life:** lifespan 2 years (*Xantho*: 1 to 2); females mature from 9.6 mm (*Leptodius*);
  brood 900 to 8,700 eggs; eggs hatch in about 9 days at 25 C; a prezoea, 4 zoeae and a megalopa,
  megalopa reached in about 15 days at 25 to 28 C (sources note, item 7). The adult moult interval
  and whether females mate soft: assumptions (*Menippe* mates soft; taken for the crab).

### 2. Two layers: reflexes in code, choices by the network

The crab runs on the forager machinery (`Forager`, `foragers_turn`, `move_forager`,
`forager_body`) with a new `Rule::Crab` whose decision is made by the network.

**Reflexes (written, always on, not learned):**

- getting free when blocked (the trochus's blocked escape, as a fixed number of steps);
- falling and righting (sinking, as the trochus);
- hiding while soft after a moult (it stays in its shelter until hard);
- dropping its current option when harm rises sharply (it backs off what hurt it);
- eating less as its reserve fills, nothing when full, and no prey it has no room for once it is
  nearly full (added by plan 5d after the first check).

**Options the network chooses among** (each a written motor program; a choice holds until the
program ends or at most `option_max_s`, author's call 10 min, then the network chooses again):

| option | what the program does |
|---|---|
| `shelter` | go to its home shelter by the home sense and stay hidden there; while hidden it can eat what reaches it (below) |
| `graze` | crawl by the taste gradient of its plant and detritus foods and eat them (the trochus's steering) |
| `hunt` | move toward the strongest scent of its prey animals; strike when one is in reach |
| `nip` | go to the nearest coral tissue in reach, touch it, bite after the delay |
| `explore` | walk with persistence in a new direction; it may find and adopt a new shelter |
| `mate` | follow the scent of a crab of the other sex; a male mates on contact with a receptive female |

**The shelter.** A shelter is one of the holes in the rock's face (`rock_holes.rs`, owner 2027-01-01; before, any
surface slot of the rock) that the crab fits into, beside the rock's pools (copepod pools design). While in its shelter the crab
is hidden: seen in the hole's mouth by the viewer only, unseen by the predator sense of animals outside, and it reaches the hidden
heads of the pools of its slot and the neighbouring slots (`gather_head`), as a crab in rubble
eats what lives in the crevices. A crab keeps one home shelter; `explore` can move it. A new crab
adopts the first shelter it reaches.

**The home sense.** It knows the way and distance to its home shelter at any time, as crabs know
the way back to their burrow by path integration (fiddler crabs, sources note, item 5). It is a
sense, not learned; what it learns is when to use it.

**The internal clock.** It senses the time of day as two numbers (sine and cosine of the hour),
as a crab's endogenous circadian clock gives it; this lets it learn that food comes at a time of
day (the feeder fires at fixed times).

### 3. The network

- **Inputs (about 24, author's call):** light here; clock (2); reserve share; time since last
  meal; harm; oxygen and ammonia stress; in shelter; home distance and the home way relative to
  its heading (2); food taste here and the taste gradient's length; prey scent and its way (2);
  coral within reach, its extension and its species' scent (three numbers per coral species in
  its species file, as animals have a scent: without them a crab could not tell a coral that
  pulls in from one that does not, builder check); scent of a receptive mate; soft after a moult; brooding;
  on glass; blocked; current speed; the option it is doing; a constant 1.
- **Shape:** one hidden layer of 16 units with the microbe network's cheap activation
  (`net.rs`), a policy head with one output per option (softmax over options) and a value head
  (one output, the crab's estimate of what is to come).
- **Choosing:** the crab draws an option from the softmax with its own draw for the step
  (repeatable on any thread count). How much it tries other options is an inherited temperature
  (author's call): soft enough that it can find what pays, so a crab will sometimes come out by
  day, as real ones do now and then.

### 4. Learning in life, and what is inherited

- **Learning (author's call):** an actor-critic with eligibility traces, the standard small
  form of reinforcement learning that runs on line, one crab at a time, cheap enough for a few
  crabs a step. At each choice the critic's error (the reward received since the last choice,
  plus the discounted value now, minus the value then) moves the policy toward choices that
  turned out better than expected and the value toward what came. Weights are bounded.
- **Reward between choices:** assimilated carbon, in units of the crab's upkeep a day, minus the
  energy spent moving, minus `w_harm` times new harm, minus `w_stress` times oxygen and ammonia
  stress; a mating adds `w_mate`. These weights are the crab's innate drives.
- **Time scale of memory:** the discount reaches about a day (author's call), so a meal at the
  feeder can be credited to coming out an hour before. Crabs keep spatial memories for days to
  two weeks (sources note, item 6); this sets the starting learning rates, which are then
  inherited and selected.
- **Inherited (the genome):** the starting weights of both layers and both heads, the learning
  rates, the discount, the trace decay, the drive weights (`w_harm`, `w_stress`, `w_mate`) and
  the diet preferences. The young get a uniform crossover of mother and father, mutated (author's
  call: a mutation as the dials', per weight). What a parent learned is not inherited.
- **The seed (framework design, section 8, adapted):** the known behaviour is written as a plain
  rule of the options (in shelter by day unless starving; at night graze, hunt when prey scent is
  strong, nip rarely when hungry and a coral is near, head home at dawn, seek a mate when a
  receptive female's scent is strong and it is an adult). A side world runs crabs on that rule,
  records the inputs and the rule's choices, and the starting network is fitted to them offline
  (cross-entropy, deterministic, on the CPU). **Gate, tested first:** the fitted network's most
  likely option is the rule's in at least 90 % of held-out samples, and in at least 80 % of the samples where it
  matters most (dawn and dusk, prey near, a coral near). Choices among options are a far easier
  fit than the trochus's continuous steering, which is why this gate is reachable. The seed's
  learning rates and drives are the author's calls, recorded in the species file. The seed ships
  as `animals/crab/stock.bin`.

### 5. Predation and the nip

- **Striking (`hunt`):** a crab whose claws reach a swarm animal of a species it eats (reach:
  its own width, about 4 fine cells, author's call) catches it with a chance per step that
  depends on the prey's size and escape (author's call; the prey's existing jump may take it out
  of reach first). The caught animal is eaten: the share `assim` assimilated, the rest to faeces
  as particles at the crab (framework design, section 10: drawn where it leaves).
- **In the shelter:** the crab takes hidden heads from its pools at a rate per pool head density
  (author's call), booked like a strike.
- **Small trochus:** a young trochus in reach can be cracked (chance and handling time author's
  calls); its shell becomes an empty shell (`EmptyShell`) where it was eaten.
- **Crabs among crabs (author's call, after the builder check):** a shelter holds one crab; a
  larger crab that comes to an occupied shelter takes it and the smaller leaves (rubble crabs
  defend crevices). Adults eat young crabs and megalopae they meet (`eats_animals` lists the crab
  itself, young stage only). These, not a cap, hold crab numbers if zoeae ever settle.
- **The nip:** on `nip` the crab touches a coral cell (it sets the cell's touch, so the coral
  pulls in by its own rule, as on any touch since patch 4) and bites after a delay drawn in 10 to
  30 s (framework design). The bite takes host and symbiont carbon of that cell and its
  neighbours in proportion to the cells' extension at the bite (`nip_c` per bite at full
  extension, author's call from a claw's size), keeping the symbiont floor as the sting does. The
  crab eats what it takes. A coral that closed in time gives a small meal; the network can learn
  that.
- **Aiptasia:** the crab has `touches_anemones` (patch 4 design, section 4): it closes the polyps
  it walks by. It does not eat them (no source).

### 6. Moults, mating and young

- **Moults:** a crab moults at an interval that grows with its size (assumption: about 2 weeks
  for young, about 2 months for adults). It sheds its old shell: the shell's organic part becomes
  particles, its carbonate is taken back in part (crabs eat their moult, assumption) and the rest
  sinks as a shell item. Soft for 1 to 2 days (assumption): its reflex keeps it in its shelter.
  Growth to the next size happens at the moult (structural carbon reached between moults).
- **Mating:** a female is receptive while soft after a moult (*Menippe*, assumption for the
  crab). Her scent leaves the shelter (the framework's scent reach), and a male may enter the
  shelter of a receptive female. A male that touches a receptive female mates; she then carries one brood and stores
  sperm for one more (assumption). Mating gives both `w_mate`'s reward.
- **Brood:** she carries the eggs for about 9 days (25 C) while she can still move and learn; the
  eggs' carbon comes from her reserve. Then she releases zoeae as a cohort (patch 2c's cohorts).
- **Zoeae feed (new for cohorts):** they take drifting cells and the smallest particles at a
  clearance rate per larva (assumption; sources note: zoeae need animal prey and do poorly on
  rotifers alone, so their food is the open water's live cells plus copepod nauplii taken as
  particles, the author's call). They are carried by the current, lost at the overflow, eaten
  by corals and Aiptasia, and after about 15 days a megalopa settles on rock as a young crab with
  the parents' recombined, mutated genome. Whether any survive in the tank is a finding.

### 7. Keeper and arrival

- **Live rock** brings crabs to a new tank: `rock_count` 2 (author's call; keepers report
  "several" a batch with no counts, sources note, item 9), **always one male and one female
  (owner, 2026-12-20)**, so every tank can breed crabs; adults, moults at random phases, paid from
  the pores' dead material as the trochus and Aiptasia are.
- **Format 28** gives an existing tank the same pair the same way (as format 27 gave Aiptasia).
- **The shop sells the crab (owner, 2026-12-20; amends cast design section 4, which sold only
  trochus).** An adult, its sex drawn at random and shown in the inspector (author's call), with
  the seed network; a `stocking_l_per_head` from keepers' pages or an assumption, as the
  trochus's; refused beyond `max_foragers` as any forager. A bought crab looks for a shelter as
  a new crab does.
- **Remove** takes a crab out (the forager path).
- **Feeding:** `feed_share` gives the crab a share of the automatic feeder's food by its living
  carbon (framework design, section 9).

### 8. The picture and the inspector

- **Drawn** as pixel art at the animals' scale (1.5 mm an art pixel: a 12 mm crab is about 8 art
  pixels wide), walking sideways, claws raised when it strikes or nips, a soft pale look after a
  moult, eggs under a brooding female. In its shelter it is seen in the
  hole's mouth. The look is judged by the owner from browser screenshots (standing rule); that acceptance
  does not hold up the patch's other tasks.
- **Inspector:** a crab shows its option now, its reward over the last day, and for each option
  how much it now prefers it in its current situation against what its starting network would
  (its learning made visible), plus sex, moult and brood.
- **Wire protocol 14:** crabs are sent as foragers with a flag for hidden; the option it is doing
  is sent so the page can draw strikes and nips.

### 9. Checks and findings

Unit tests on tiny worlds (each a few steps): option programs, a strike books prey to the mole,
a nip takes tissue by extension, the shelter reaches pool heads, the learning step moves the
policy the right way on a fixed reward, inheritance recombines and mutates without carrying
learned weights, determinism across thread counts, save and load.

**The one multi-day check (on demand, once, when the patch is complete; CLAUDE.md, stage 3
exception):** a 30-day side world from the default tank, fed at fixed times, stocked with 8
crabs (4 of each sex, moults at random phases) so the comparison is not one pair; run from 3
seeds, each twice from the same start: crabs that learn, and the same crabs with learning
switched off (6 runs, about 75 minutes each on 2 cores, run in parallel). Recorded:

- the crabs' day and night pattern (share of hours out of the shelter by hour of day);
- **the pass condition for the network (fixed before the run):** the learning crabs' mean
  carbon gained over 30 days (structure, reserve and broods) exceeds the non-learning twins' in
  all 3 seeds and by at least 10 % pooled; and in the first 3 days, before learning matters, the
  share of daylight hours out of the shelter is at most a fifth of the share at night (natural
  from day one). The owner judges the readout of what the crabs came to prefer;
- whether learning crabs move their time out toward the feeder's times: a finding, not a
  condition (the feeder's particles mix through the water and settle slowly, so the gain may be
  small);
- prey eaten by species, coral tissue nipped per coral, copepods, amphipods, worms and young
  trochus against the patch 4 check; a prey species below 10 % of its patch 4 count at day 30
  counts as eaten out (anti-goals) and is brought to the owner;
- moults, matings, broods, zoeae released, any megalopa settled;
- speed: a tank day with the crabs against patch 4's 144 s.

If the learning crabs do no better than their twins, the builder stops and brings the finding to
the owner before any change (anti-goals).

## Left to the builder

- Exact input list and scaling within section 3's list; hidden size within 12 to 24.
- Learning rates, discount, trace decay and drive weights of the seed, recorded as author's calls.
- Strike chances, handling times, pool-head take rate, `nip_c`, reach, `option_max_s`.
- How the seed side world is set up and how many samples are recorded.
- The species file's numbers from the sources note, each marked as the other files are.
- The crab's pixel art and how the inspector draws the learned preferences.
