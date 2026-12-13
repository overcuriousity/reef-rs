# Stage 3, patch 3: bristle worms and amphipods, the detritus loop

Date: 2026-12-11. Implements patch 3 of `2026-12-07-stage3-cast-design.md` (section 3) and of
`2026-12-07-stage3-animal-framework-design.md` (section 11), on the rule layer of
`2026-12-10-behaviour-rules-design.md` and the pools of `2026-12-10-copepod-pools-design.md`.
Owner's decisions in conversation on 2026-12-11 are marked (owner); everything else is the
author's call, marked as such where it is not already settled in the documents above.

## Intent

Two swarm species close the tank's detritus loop: a deposit-feeding bristle worm (*Capitella*
sp.) in rock insides and sand, and a gammarid amphipod on rock and sand surfaces. With the worms
in the rock insides and deep sand, every place that holds microbes has an animal that eats them,
so the grazers' stand-in death (master spec 6.4) can go (cast design 3b). The patch's findings
are the cast design's: detritus in rock and sand with and without worms and amphipods, whether
films are eaten bare without the stand-in, and how many of each species live.

## Goals

- **Two new rule species** with sourced species files (`crates/reef-core/animals/<name>/`), each
  a detailed rule with dials on the shared situation layer (behaviour-rules design 1–2). No
  hatchery, no network.
- **Both hide as pools, about 1 % outside (owner, 2026-12-11: as the copepods).** Most animals
  of each species are numbers in pools; about 1 % by day are single animals, each one real
  animal, running the rule. At night more come out, by the species' `night_emerge`, as for Tisbe.
- **Worm pools reach where copepods do not:** every rock inside and every sand slot (deep sand
  included), besides the surface slots of rock and sand. Worms come out only from slots that meet
  water, at the fine cells where an animal stands.
- **Deposit feeding.** Worms swallow detritus with its microbes: pore particles and the strains
  of films, without the selectivity a surface grazer has (section 3).
- **The stand-in death is removed** everywhere, whether or not any animal lives in a place
  (owner, 2026-12-11; section 5).
- **The live rock brings both species**; their matter is paid from `live_rock.dead_c` as the
  copepods' is, so the tank's organic load stays as calibrated (cast design 4).
  **Amended 2026-12-13 (owner, after the cause search in `docs/gates-stage3.md`: "the approach
  which best reflects reality"):** in a new tank the seeds come on top of `live_rock.dead_c`,
  which stands for the die-off of shipping, not for the survivors; migrations still pay from
  the pores, their books running.
- **The books close** through every pool step, exchange, seeding and migration; runs are the
  same whatever the number of threads.
- **They are drawn** as pixel art when outside, and the animals layer shows every species'
  density, hidden ones included (framework design 10).

## Non-goals

- No crab, no predator on worms or amphipods (patch 5). Corals and Aiptasia do not catch them:
  both are larger than the zooplankton a Pocillopora polyp takes (author's call; cast design
  section 1 lists only the crab and later fish as their predators).
- No bioturbation or burrow irrigation: worms do not mix the sand or pump water through it
  beyond what `transport` already does (author's call; a later patch may add it with a source).
- No free-swimming worm larvae and no amphipod larvae: *Capitella* broods in its tube and its
  larvae settle within hours to days; amphipods release crawling young from the marsupium. Young
  of both are born into the parent's pool (or beside a single parent), as Tisbe's are
  (author's call, to be checked against the species sources).
- No keeper action for either species: they cannot be bought or removed (framework design 9).
- ~~No amphipods in migrated tanks (they come with the fresh tank, cast design 4).~~ Amended by
  the owner, 2026-12-11: migrated tanks get a few amphipods as they get a few worms (a hundredth
  of a new tank's, on the upgrade to format 25). Worms: see section 6. No side-world multi-day check of patch 2 (owner, 2026-12-11).

## Anti-goals

- A pool whose per-head rates differ from a single animal's of the same species.
- A worm or amphipod rule that is a sketch: each rule models the species' known behaviour in the
  detail the sources and the simulation allow (behaviour-rules design 1).
- Matter made or lost; a run that depends on the thread count.
- A value chosen after an outcome was seen: every new number is in `docs/params-changelog.md`
  before any run that uses it (master spec 13).

## Constraints

- `CLAUDE.md`: release builds; both normal suites together under 8 minutes; unit tests on tiny
  worlds, a few steps; one on-demand multi-day side-world check when the patch is complete, run
  once.
- Speed (framework design 12): the patch measures its cost per tank day on the reference tank;
  the stage's budget is 1.5 × stage 2's wall time with the full cast.
- Save format 23 → 24; wire protocol bumped for the new species' drawing data.
- Shared code stays shared: movement, drift, body, pools, books and motor outputs are the
  existing functions; what is new per species is its rule and its file.

## Approaches

- **A. Pools for both, worm pools extended into insides and sand (chosen).** Reuses the
  copepods' pools and their body, books and release; adds pool sites without fine cells (insides,
  deep sand) and their neighbour pairs. Cost follows the pools per slot. One new idea:
  where a pool breathes (pore water for worms).
- **B. Worms as a field per slot, not as animals.** A density of worms per inside and sand slot
  stepped like a strain. Cheaper, but it would be a second body for an animal, could not come
  out and be drawn, and contradicts the owner's choice of (b) for worms.
- **C. All worms and amphipods as single animals.** Simplest code, but thousands of rule animals
  inside rock that no one sees, against the speed budget, and against the owner's choice.

Chosen: **A**. Option (b) of the owner (about 1 % out) presumes pools; B and C do not deliver it.

## Design

### 1. The species

| | bristle worm | amphipod |
|---|---|---|
| name, rule | `capitella`, `Rule::Capitella` | `elasmopus` (genus to confirm, section 7), `Rule::Amphipod` |
| plan | swarm, `represents = 1`, `[pool]` | swarm, `represents = 1`, `[pool]` |
| pools in | rock surface slots, rock insides, every sand slot | rock and sand surface slots, face slots (as Tisbe) |
| breathes, gives off (in a pool) | the slot's pore water | the open water (as Tisbe's pools) |
| eats | pore particles, strains of every ability in the slot, non-selectively (section 3) | pore particles and films of its surface, keeper food; by the diet's weights as Tisbe |
| outside | crawls on rock and sand surfaces; never swims; drifts only if dislodged | crawls on surfaces and the glass; swims, more at night; jumps away from what eats it (no predator yet) |

Each file follows Tisbe's: every number `{ value, unit, source }`, sources opened with the date
or the word "assumption", frozen in the changelog before any run. Numbers come from the
literature search of 2026-12-11 (to be cited in the files, not in this design).

### 2. Pools in rock insides and sand (worms)

- **Sites.** A species' `[pool]` gains `reach`: `"surface"` (today's sites, Tisbe and the
  amphipod) or `"burrow"` (the worm): the surface sites plus every rock inside and every sand
  slot of both layers that has no surface site. A burrow site has no fine cells; nothing comes
  out of it directly.
- **Neighbours.** Burrow sites crawl to: their own rock surface slot (inside ↔ surface, the pair
  `creep_pairs` already joins), the insides of 4-adjacent rock cells of the same layer, and
  adjacent sand slots (the pairs `sand_mix_pairs` joins), with the species' `diffuse_per_day`
  (derived from `speed_crawl` as Tisbe's, an author's call with its derivation in the changelog).
  The existing surface pairs stay. Pairs are per species: Tisbe's sites and pairs do not change.
- **Breathing in pore water.** A pool with `reach = "burrow"` steps its body with
  `AnimalEnv { slot: Some(slot) }`: oxygen is taken from that slot's pore water and ammonia,
  phosphate, CO2, faeces and dead heads go to it. The body already books pore water for single
  animals (`AnimalEnv::slot`); the oxygen it takes in a coral step never exceeds what the pore
  water holds (a test). Deep sand low in oxygen stresses or kills worms by `o2_min` and
  `anoxia_hours`; that is a finding, not a fault.
- **Leaving and hiding** as Tisbe's (copepod pools design 2): from surface sites only, with the
  species' `emerge_per_day`, `hide_per_day`, `night_emerge`, set so about 1 % are outside by day
  in the default tank (owner, 2026-12-11), each derivation in the changelog before any run.

### 3. Deposit feeding

- **What a worm takes.** In its slot a worm pool (or a single worm on a surface) takes at most
  `graze_rate × heads × dt` of carbon, in proportion to what the slot holds: pore particles and
  the biomass of every strain the diet names, shared by the diet's weights. Unlike a surface
  grazer it does not spare strains by their attachment: a deposit feeder swallows the sediment
  with what holds on to it (author's call). The film's refuge share (`graze_refuge`) still holds,
  so a slot is never swallowed clean, and a pool takes at most half of what is offered in one
  step, as Tisbe's.
- **Diet.** Bacteria (aerobic and anaerobic heterotrophs, nitrifiers), diatoms and other light
  fixers where present, grazer strains (protists), and particles; weights from the sources or
  marked as author's calls. The grazer strains must be on the diet with a real weight: worms are
  the stand-in's replacement.
- **Assimilation** is the species' `assim`; what is not taken up leaves as faeces in the slot.
  Faeces are particles, so a slot's detritus is partly recycled through the worm (the detritus
  loop); its respiration returns CO2, ammonia and phosphate to pore water.

### 4. The rules (behaviour-rules design, the species layer)

The rules are written from the sources in detail; what follows is the frame they fill, not their
branches.

- **Worm (single, outside).** Crawls slowly over rock and sand surfaces after the taste of pore
  particles; turns away from light; does not swim and does not cross layers except where front
  rock meets the rock behind; hides by the pool's rule. Dials (proposal): light it avoids, food
  half-saturation, turn in food, breed reserve. Breeds by the pool's rule when hidden, as a
  single animal by the existing brood path.
- **Amphipod (single, outside).** Crawls on rock, sand, faces and the glass, grazing films and
  particles; swims more at night (gammarids rise into the water at night: Alldredge & King,
  as for Tisbe), returns to surfaces; shelters from light by day; escape jump when touched by a
  coral or a predator sense (the shared predator sense; no predator exists yet). Dials
  (proposal): night light, food half-saturation, turn in food, swim share at night, swim height,
  breed reserve. Mating as Tisbe's (sexes, `mated_broods`), brood in the marsupium.
- Rules write the same outputs (`S_OUT`) as Tisbe's and the trochus's; the moves, drift, body and
  books are the shared ones.

### 5. Removing the stand-in

- **Removed, unconditionally (owner, 2026-12-11).** The stand-in death of the grazer strains
  (`CellEnv::stand_in`, the crowding term in `metabolism.rs`, `Cache::stand_in`, the parameter
  `microbe.graze_crowding`) goes from the code, in every place, the glass included, whether or
  not any animal lives in the tank. A tank whose worms or glass walkers died has unchecked grazer
  strains there; that is the tank's physics, and a finding where it matters.
- The worms' unit test that their pools eat grazer strains in an inside and a deep sand slot
  stays, as the check that the animal now standing in for the stand-in does so.

### 6. Seeding a new tank

- `params.animal` gains `worms_per_l_rock` and `amphipods_per_l_rock` beside
  `copepods_per_l_rock`, each sourced or an author's call with its reason in the changelog.
- The copepods' seeding becomes one function for every swarm species (`seed_swarms`): each
  species' real count is put into its pools in equal shares, as adults with a quarter of their
  reserve, worms into the rock layer's insides and sand slots, amphipods into its rock surface
  slots (then sand, as Tisbe). All are paid together from the rock's dead material, never more
  than half of it, so the order of species does not change who is seeded.
- `create_without_rock_foragers` (the corals' hatchery side worlds) seeds the swarms as it
  seeds copepods today.
- **Migrated tanks get a few worms (owner, 2026-12-11), which then multiply.** The upgrade from
  format 23 seeds worms as a new tank does, at a small share of the new tank's density
  (author's call: 1 %, `MIGRATED_WORM_SHARE`), paid from the pore particles as seeding is. No
  amphipods are added on migration.

### 7. Names to confirm

- **Bristle worm:** *Capitella* sp. (the *C. capitata* complex; *C. teleta* is the
  well-studied member). Its occurrence in reef rubble and aquarium sand is to be checked; if the
  sources do not support it, the builder reports to the owner before writing the file.
- **Amphipod:** *Elasmopus* (Maeridae) as the cast design names it, if the sources give enough
  numbers; otherwise the file takes its numbers from the nearest well-studied tropical gammaridean
  (e.g. *Parhyale hawaiensis*) and says so at each number, keeping the species name *Elasmopus*
  sp. only if its ecology matches. The builder records the choice and its reason in the file's
  head and the changelog.

### 8. Save, wire, picture

- **Format 24**: the parameters gain `worms_per_l_rock` (3b: `amphipods_per_l_rock`) and lose
  `microbe.graze_crowding`; pools may sit on burrow sites. Format 23 is frozen in `save/v23.rs`;
  a format-23 tank upgrades with a few worms (section 6); the amphipods follow on the upgrade
  to format 25 (owner's amendment, 2026-12-11).
- **Wire protocol** + 1: single animals of the new species are sent as Tisbe's are; the animals
  layer's density per species includes the burrow pools.
- **Pixel art** for both, drawn in code beside Tisbe's (`js/`), judged against photographs; the
  owner's acceptance of a browser screenshot closes the patch but does not hold up its other
  tasks (framework design 10). The inspector shows the new species' singles and pools.

### 9. Order of work (two plans, one patch)

1. **3a, worms and the stand-in:** the species file; burrow sites and pairs; pore-water
   breathing; deposit feeding; the worm rule; seeding; lifting the stand-in; format 24;
   inspector; drawing.
2. **3b, amphipods:** the species file and rule; seeding; protocol and drawing.

Then the patch's one on-demand multi-day side-world check (below) and the speed measurement.

### 10. Checks and findings

- **Normal suite (unit tests):** burrow sites and pairs on a tiny world; a burrow pool breathes
  and gives off in pore water and never takes more oxygen than is there; deposit feeding takes
  attached strains and keeps the refuge; a pool and a single animal of each species have equal
  per-head rates; seeding pays from dead material and closes the books; the stand-in is lifted
  in insides and deep sand exactly while worms live; format 23 → 24 upgrade keeps every byte of
  the old state; each rule's branches and each dial move its behaviour.
- **Speed:** cost per tank day on the reference tank before and after, as each patch has
  measured (`docs/gates-stage3.md`).
- **The one multi-day side-world check** (on demand, once, when 3b is done): the reference tank,
  30 tank days, unfed and fed, with the full cast against the same tank without worms and
  amphipods (and with the stand-in where the worms would be). Reported: worm and amphipod
  numbers and the share outside by day and by night; grazer strains and all film carbon in rock
  insides and deep sand; pore particles in rock and sand; books; and, for roadmap section 9, the
  open water's phosphate and xenia's tissue if a xenia is in the side world. If films are eaten
  bare or grazer strains bloom where the stand-in was, the numbers go to the owner before any
  value changes.

## Left to the builder

- Every species number, sourced and frozen in the changelog before use.
- The rules' branches and dials within section 4's frame.
- The emerge and hide rates that give about 1 % outside, derived before any run.
- The exact pairing of burrow sites at the meeting of front and rock layers.
- How the new species look, for the owner's acceptance.
