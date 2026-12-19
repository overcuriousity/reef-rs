# Stage 3, patch 4: Aiptasia (design)

Owner's decisions from 2026-12-11 to 12-13 (handoff `docs/handoff-stage3-patch4.md`, section 2;
this design approved in outline on 2026-12-13). Marked **(author's call)** where the owner did not
decide; the owner may overturn any of them.

## Intent

The glass anemone, *Exaiptasia diaphana*, is the cast's nuisance (cast design, section 1): a
hitchhiker of live rock that a keeper has to decide about. The owner wants it as **an interesting
species in its own right**: what interests the owner is **its behaviour you can watch and its life
cycle**. It opens in light, snaps shut when touched, creeps over the rock on its foot, leaves pieces
of its foot behind that grow into new anemones, stings corals beside it and bleaches under stress.

It is built as **an animal with a coral's physiology** (option C, owner 2026-12-13). Aiptasia is an
animal, a sea anemone, closely related to the corals: it carries the same symbiotic algae, feeds
on them and on what it catches, and bleaches as corals do (it is the standard laboratory model of
coral symbiosis). Unlike a coral it is a single polyp without skeleton or colony, and it moves.

## Goals

- One simulated Aiptasia stands for **one real polyp** (author's call, as the trochus: one per
  animal). It is born as a foot piece, grows to an adult, creeps, leaves pieces and dies.
- Its photosynthesis, symbionts, pigment, stress, bleaching, uptake from the water, catching of
  copepods and larvae, feeding on particles and keeper food are **the corals' own physiology**,
  the same code and the same books, with its own species data.
- **The sting** (owner, option b): corals within reach of its tentacles lose tissue.
- **It competes for rock space** with the corals: its foot and body take fine cells of the coral
  grid.
- It **opens** in light and when hungry; **closes fast on touch** (trochus, swarm animals, later
  the crab) and **reopens slowly** (owner, accepted as played back).
- It **creeps** on its foot, more when hungry, away from strong and blue light; **letting go and
  drifting is rare** (owner).
- It multiplies **by pedal laceration only**: the creeping foot leaves pieces that grow into
  polyps over days to weeks. **No sexual reproduction** (owner: the species spawns in the lab only
  under a simulated lunar cycle of blue light, Grawunder et al. 2015, Sci. Rep., PMC4620495; the
  tank has no moonlight; real tanks are overrun by clones of one animal).
- **More pieces when well fed follow from its energy**, as any animal's breeding (owner: no tuned
  outbreak mode).
- The keeper **removes** it with Remove; a piece of its foot may survive and regrow (framework
  design, section 9).
- **Live rock brings a few polyps** in a new tank.
- **Drawn as pixel art** from the accepted mockups
  (https://claude.ai/artifact/GY9DnD9V2uHPgU7j7Lh5WE, private to the owner; "looks not bad"): open,
  closed, reopening, creeping with foot pieces, stinging a xenia stalk, bleached, and the life
  cycle from piece to adult. About 2.5 cm tall, 1.5 mm an art pixel.
- Every mole booked: conservation holds through every step, piece, sting, catch, removal and
  death.

## Non-goals

- Sexual reproduction, larvae, moonlight.
- The sponge (deferred to after stage 3, owner 2026-12-11).
- Splitting `coral/body.rs` into shared functions (the refactor option C was first sketched with;
  see Approaches).
- Animal touch on corals in general (the crab's nip, patch 5). Only Aiptasia closes on an
  animal's touch in this patch.
- Fish or other predators of Aiptasia (peppermint shrimp, filefish): not in the cast.
- A network for Aiptasia: it does not learn in life (behaviour rules design, rule 1).

## Anti-goals

- **An outbreak mode or a cap.** Aiptasia is regulated by its own needs (light, food, space) and by
  the keeper, not by a tuned rate or a count limit (cast design, anti-goals). Its polyps must not
  count against the corals' patch limit (`coral.max_patches`), and no new limit replaces it.
- **Scripted behaviour beyond its rule.** It runs a rule set written from its known behaviour,
  with dials inherited (with mutation) by its pieces, like the trochus and the swarms.
- **Two copies of the coral physiology** that can drift apart (why option B was dropped).
- **Values tuned after outcomes are seen** without a params changelog entry.

## Constraints

- Speed gate (framework design, section 12): the full cast's run-in at most 1.5 × stage 2's wall
  time on 2 cores; the patch measures its cost per tank day on the reference tank.
- Grids: environment 6 mm; corals and animals 3 mm (fine cells); three layers of depth.
- Save format may change (stage 3 stays on its branch; worlds disposable until stage 4). Format 26.
- Tests per `CLAUDE.md`: unit tests on tiny worlds; one on-demand multi-day side-world check when
  the patch is complete (stage 3 exception).
- No prose in panels: the inspector shows short labels and values.
- Species files: every value with unit and source, or marked as assumption or author's call
  (the species loader refuses a value without a source).

## Approaches

- **A. A third coral body plan.** Everything coral comes free; creeping would be cells given up
  behind and taken in front, as a colony grows, and it would share the corals' patch limit. It
  models a colony, not one animal that moves. Not chosen.
- **B. An animal like the trochus**, its algae and bleaching rebuilt on the animal side. Two
  copies of the same biology. Not chosen.
- **C. An animal body with coral physiology** (owner, 2026-12-13): moves, is drawn and is removed
  as an animal; its physiology is the corals'. Chosen as the build that best reflects the real
  animal.

How C is built **(author's call, accepted in the outline on 2026-12-13)**: the coral body's
functions (`coral/body.rs`: `demand`, `budget`, `catch_hazard`, rules 4 and 4b) already work on a
colony's list of tissue cells and their environments. Each polyp therefore **owns one colony
record** in the corals' list, with a new body plan, whose cells are the fine cells the polyp's body
covers. The corals' step runs that record with all others: the shared oxygen limit, the uptake
shares, plumes, catching, attacks and the day's books come with it, and `body.rs` is not split.
The animal side holds what moves and decides: place, stage, dials, rule state. The full split of
`body.rs` (about 1,800 lines) gives the same behaviour at much higher cost and risk; it stays
possible later if a second species needs it.

## Design

### 1. Two halves of one polyp

- **The animal half** is a new animal plan, `Polyp` **(author's call on the name)**, kept in its own
  list beside the foragers: place (layer, fine cell, on rock surface), stage (piece, young, adult),
  age, dials, rule state, and the id of its tissue colony. It holds **no carbon of its own**: its
  `c` and `reserve` stay 0, so nothing is booked twice.
- **The tissue half** is a colony in `Corals::colonies` with a new body plan
  `BodyPlan::Anemone` in `coral/species.rs` and a new behaviour `CoralBehaviour::Polyp` that holds
  **no dials** (author's call, after the builder check: one copy of the dials, in the polyp). The
  coral step does not run `decide` for it: it takes the outputs the polyp's rule wrote (extend,
  feed, attack, expel; spawn and pulse 0), **one value for the whole polyp, applied to all its
  cells** (an anemone closes as a whole). Code that resets or mutates coral dials (`use_rules`,
  `mutated`) skips it. Its own coral species file
  (`species/exaiptasia_diaphana/`) with `[body]` data as Pocillopora's and Xenia's, an `anemone`
  section for what is new (shape, creeping, pieces), and a back-reference to its polyp. All matter
  lives here: host tissue and symbionts per cell, the reserve, no skeleton.
- **Lifetimes are joined.** The colony dies (starvation, stress, attack, temperature) → the polyp
  is removed and its matter goes to particles as a dead colony's does. The polyp is removed by the
  keeper → its colony is removed as `RemoveCoral` removes one (elements leave through the ledger).
- **Every place that counts or draws corals skips anemone colonies** where it must: the patch limit
  (`max_patches`), the coral scene in the page (drawn as an animal instead), the corals' hatchery,
  the shop's coral list, the coral network and stock code. The inspector and Remove reach the
  polyp through the animal half.

### 2. The body's shape on the grid

- A polyp's colony covers the fine cells of its body: a **foot** on the rock surface, the
  **column** above it, and the **crown** of tentacles at the top **(author's call)**. The shape
  grows with the polyp's tissue carbon, from one cell for a fresh piece to the adult's shape (about
  2.5 cm tall: about 8 fine cells, the crown about 3 to 5 cells wide when open; to match the
  mockups and the sourced adult size).
- The cells are **set in the coral grid's occupancy** like any colony's: corals cannot grow,
  drift or be placed into them, and the polyp cannot creep or grow into a coral or another polyp.
  This is the competition for rock space.
- The column stands **out from the surface into the water** along the rock's outward normal, the
  way xenia's stalks stand (`coral/soft.rs`), so it works on walls and overhangs as well as tops.
- Each cell's tissue area for the physiology comes from the species data (crown cells carry the
  tentacles' area, like xenia's `crown_m2`). Closing (low extension) changes what the cells catch
  and how much light they take, through the existing extension terms; the cells themselves stay
  **(author's call: no reshaping per step; the picture shows the crown shut)**.

### 3. Physiology (the corals' code, its own data)

Runs in the corals' step every `COR_EVERY` steps with all colonies.

- **Light, symbionts, pigment, stress, bleaching:** rules 1 to 4b of the coral body, unchanged.
  Bleaching is the coral expel output, set by the rule (section 4) when stress is high.
- **Uptake and excretion:** ammonium, nitrate, phosphate, oxygen, dissolved carbon, as corals,
  within the shared share of the open water (`coral.uptake_share`).
- **Food:** drifting microbes and particles through the feed output (keeper food arrives as
  particles); **copepods and drifting larvae** through the existing catch paths
  (`catch_hazard` for animals touching its cells, the cohort share for larvae), by its
  `catch_copepods` value. What else it catches follows the corals' rule of 2026-12-11 (no worms,
  no amphipods) unless its sources show otherwise.
- **Automatic feeding** gives it a share like any colony's (keeper panels design; framework design,
  section 9).

### 4. The rule: open, close, sting, creep, break off

A rule set with dials (behaviour rules design), stepped with the animals. Each number below is a
dial with a starting value from a source or marked as the author's call; pieces inherit the
parent's dials with mutation.

- **Senses** (from its colony and place): light on its crown (and its mean), the blue share of that
  light, hunger (reserve against full), stress, touch, whether a coral stands in reach.
- **Extension.** Opens toward full in light and when hungry; partly closed in the dark when fed.
  **On touch it closes fast and reopens slowly**: the coral cells' existing extend and retract
  times (`body.extend_s`, `body.retract_s`), retract seconds, extend tens of minutes (to source).
- **Touch (owner, 2026-12-13: larger animals only).** The polyp's cells stay solid to animals, as
  any coral's. An **amphipod, a trochus or (patch 5) a crab** standing in or beside one of its
  cells (the 3 × 3 neighbourhood the catch path uses) touches it; the touch is set on all its
  cells, without tissue loss. **Copepods are prey, not a closing touch**: they are caught, and a
  caught copepod does not close it. Worms are not on its surfaces. Which species touch is species
  data (a flag on the animal species, author's call), so the crab joins by its file. Corals are not
  touched by animals yet (patch 5).
- **Sting.** When a coral's patch stands within its reach, the rule sets the attack output; the
  corals' attack step takes the victim's tissue at the species' `attack_rate` within
  `reach_cells` (tentacle length) and returns it to the water as particles; the polyp pays
  `attack_cost`. **Polyps do not sting polyps** (clones of one animal); contacts between two anemone
  colonies are skipped **(author's call)**. Corals with sweepers (Pocillopora) sting back by their
  own data.
- **Bleaching.** Expel output from stress, as the corals' rule controller does.
- **Creeping.** The polyp decides to move with a chance per hour that rises with hunger and with
  strong or blue light on it; a move carries it a distance (fine cells) along the rock surface,
  **away from the light** (down the light gradient; negative phototaxis under blue light,
  Sci. Rep. 2023, PMC10587101), else a random direction along the surface. Sourced rates (Bedgood
  et al. 2020, snippet): fed about 4.9 moves a week of about 16 mm; starved about 16 moves a week
  of about 39 mm. A move takes time (the foot creeps at a speed to source); while moving the polyp
  is partly closed. Strong light suppresses moving in symbiotic animals (Strumpen et al. 2022); the
  dial set must give both: more moves in blue light that harms it, fewer in moderate white light
  **(author's call on how they combine, written into the rule's comments with the sources)**.
  Blocked by a coral or polyp, it stays.
- **Letting go.** A very small chance per day that it lets go and drifts in the current (Lam et
  al. 2017: rare; rate an assumption). **Through the corals' drifting-piece path**
  (`Corals::adrift`, `coral/drift.rs`), as a xenia piece **(author's call, after the builder
  check)**: adrift it holds no cells and is dormant (nothing fixed, burnt or caught), settles on
  rock as a drifting piece does, or leaves through the overflow (an export, as a xenia piece's).
  The polyp half is marked adrift and follows its colony: placed again where it settles, removed
  if it is exported.
- **Pedal laceration.** When a polyp creeps, its foot may tear: with a chance per move set by its
  reserve against a threshold (more when well fed; the energy decides, no outbreak dial), it
  leaves a **piece** at the cell it left: a new polyp in the piece stage with a share of the
  parent's host tissue, symbionts and reserve (the same share of each), and the parent's dials with
  mutation. Matter only moves; nothing is made.
- **Growth of a piece.** A piece grows by the coral physiology; it gets its tentacles (young stage)
  and becomes an adult by its tissue carbon, which should take **days to weeks** as observed (to
  source; the stage thresholds are species data). A piece that starves dies.

### 5. Keeper

- **Remove** takes a polyp out with its colony (the existing Remove tool, as for a trochus).
  With the species' **regrowth chance** (keepers' reports, to source; else assumption), a piece of
  its foot stays at the foot's cell and grows again. The removal is logged as the trochus's is.
- **The shop does not sell Aiptasia.** It comes only with live rock.

### 6. Arrival

- **A new tank's live rock brings a few polyps** (number to source, else author's call): adults on
  lit rock surfaces chosen by the tank's seed, their colonies made from nothing at creation (the
  tank's books start after it is made, as for the animals since 2026-12-13).
- **Existing tanks get one polyp** (owner, 2026-12-13). A tank of format 25 read into format 26
  gets one adult polyp, as an established tank gets Aiptasia in reality: one hitchhiker on a frag
  or a rock, whose clones spread from there. It is placed on a lit rock surface by the tank's seed
  and **paid from the pores' dead material** (the tank's books are running), as the worms and
  amphipods were in formats 24 and 25 (`seed_species` with `pay`). A tank without enough dead
  material for one adult gets none. The format's note says so.

### 7. The picture

- Each polyp is drawn as an animal from the accepted mockups: open, closed, reopening, creeping,
  the foot pieces, stinging, bleached (pale with the symbionts' loss, from its colony's symbiont
  carbon), each stage from piece to adult. The client gets a new `aiptasia.js` beside
  `trochus.js`. Its colony's cells are not drawn as coral.
- The **inspector** shows a polyp with labels and values: stage, tissue, symbionts, reserve,
  extension, stress, age. The **animals layer** shows polyps.
- Particles from the sting and from death appear as motes where they leave (framework design,
  section 10).
- The owner judges the look against the real animal in a browser screenshot (standing rule); the
  acceptance closes the patch's picture, not its other tasks.
- Protocol version and save format go up by one.

### 8. Gates and findings

- **Unit tests** (normal suite, tiny worlds, a few steps): conservation through a coral step with a
  polyp, a piece, a sting, a catch, a removal and a death; occupancy (no creeping into corals,
  corals not placed into a polyp); the touch closes and reopens at the species' times; pieces
  split matter exactly; removal and regrowth; polyps not counted against `max_patches`; no sting
  between polyps; the format 25 to 26 read (one polyp, paid from the dead material, books closed); repeatability with polyps whatever the thread count.
- **Speed:** cost per tank day on the reference tank with the seeded polyps, and with a few
  hundred (an outbreak), against the speed gate.
- **One multi-day side-world check** when the patch is complete (cast design, section 3; run
  once): Aiptasia spread with and without feeding (cast design, section 5), its effect on corals
  within reach, its bleaching under the tank's lamp.

### 9. Numbers to source before the species file

Sourced where a source can be read; else marked as assumption or author's call, fixed before any
outcome is seen.

| Number | Known so far |
|---|---|
| Adult size: column height, crown span, foot diameter | about 2.5 cm tall (mockups); to source |
| Physiology: symbiont density, photosynthesis, respiration, assimilation | Aiptasia is a model organism; papers on its symbiosis to read |
| `catch_copepods` (clearance per tissue area) | to source; else as Pocillopora's, marked |
| Sting: `reach_cells`, `attack_rate`, `attack_cost` | to source (Aiptasia stinging corals, keepers' and lab reports) |
| Extend and retract times | to source |
| Creeping: chance per hour, distance, speed, light effect | Bedgood et al. 2020 (snippet), Strumpen et al. 2022, Sci. Rep. 2023 |
| Letting go | Lam et al. 2017: rare; rate an assumption |
| Pedal laceration: chance per move, share of tissue a piece takes, reserve threshold | Bedgood et al. 2020; to read further |
| Piece to adult: days to weeks | to source |
| Regrowth after removal | keepers' reports |
| Polyps a new tank's rock brings | to source, else author's call |

## Owner's answers of 2026-12-18 (after the sourcing, `docs/tasks/2026-12-13-aiptasia-sources.md`)

These replace the text above where they differ:

- **Moves:** Bedgood et al. 2020's move counts are per aquarium of eight anemones, not per
  anemone (`move_per_h` 0.00363, about 0.6 moves a week fed).
- **Pedal laceration: starved polyps tear more** (Clayton 1985, Bedgood et al. 2020), replacing
  "more pieces when well fed" in Goals and section 4. A piece is torn on an hourly chance
  `tear_per_h × (1 + tear_hunger × hunger)`, independent of moving (option A): at the cell the
  foot left while creeping, else beside the foot. Matter only moves; a piece that cannot stand is
  not torn.
- **A piece gets its tentacles by age** (about 7 days, Clayton 1985), not by growth; it becomes
  an adult by its tissue carbon.
- **Thin tissue kept:** host 0.3 mol C per m², with the derived symbiont share.
- Format and protocol: this patch is format 27 (26 is the Montipora's) and protocol 13.
- **Only adults tear (2026-12-19).** Pieces and young polyps never tear a piece; the hourly
  tearing chance applies to adults only (Bedgood et al. 2020's 1.63 lacerates a week were
  measured on adults; pieces do not split into ever smaller pieces).

## Left to the builder

- Where the polyp list lives (`Animals` beside `foragers`, or its own) and how the polyp and its
  colony find each other after a save and load.
- The exact shape rule of the body (foot, column, crown) and how it follows growth; how the shape
  is placed again after a creep (shift along the surface, or rebuild from the new foot).
- The cadence of the rule's step (every step or every coral step).
- How the light gradient and the blue share are sensed (from the light fields the corals use).
- How the page's coral code learns to skip anemone colonies (by body plan in the wire data).
