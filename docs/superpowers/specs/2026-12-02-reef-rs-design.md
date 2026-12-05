# reef-rs: design

Date: 2026-12-02. Status: draft, awaiting the owner's approval.

Items marked **(author's call)** were decided by the author of this document and
not explicitly by the owner. Everything else was decided by the owner in
conversation.

## 1. Intent

A living reef tank that exists only on a server. It is a persistent world that
keeps running whether or not anyone watches. Organisms in it move, eat,
metabolise, reproduce and die, and they interact with each other and with the
water. Anyone can watch it in a browser as fine pixel art; someone holding an
access key can feed it and adjust equipment and chemistry.

**Why.** The owner's main interest is to explore how accurately a reef
microbiome can be simulated when the behaviour of its organisms is driven by
small neural networks. The aquarium layer exists for a little fun interaction.
The owner has never kept a reef tank and always wanted one; the tank should be
beautiful enough to leave open on a second screen at work.

## 2. Goals, non-goals, anti-goals

**Goals**

1. A microbial community that assembles itself from an open menu of real
   metabolic abilities, and a tank chemistry that can be compared with what real
   tanks do.
2. Every organism that makes decisions is driven by a small neural network that
   is inherited with mutation (and, for larger animals, adjusted during life).
   The contribution of the networks is measurable against controls.
3. A world that runs unattended in real time on a small server.
4. A beautiful, crisp pixel-art view that works on any screen shape.
5. A highly automated aquarium, with a few controls for a key holder.
6. Traceability: accurate measurements, a continuous log, and an inspector, so
   that the cause of any event (including the death of the tank) can be found.
7. New species arrive as packages without changes to the core.

**Non-goals for the first release**

- The full cast of 30 species (section 12 lists it; the first release has five
  species plus microbes, and stage 1 has microbes only).
- Zoom and level of detail (last item on the roadmap).
- Resizing or migrating a living tank.
- Validating any tank size other than the reference tank.
- Breeding of species that do not breed in real tanks.
- A 3D world.
- User accounts. There is one access key.
- Sound.

**Anti-goals** (these would make it a failure even if it runs)

- Scripted behaviour presented as learned or evolved behaviour.
- Painted lighting, or decoration that does not come from the simulation.
- Chemistry that creates or loses matter.
- Automatic rescue of a dying tank.
- Animal behaviour tuned on chemistry that is not yet right.
- Heavy training on the server.
- Blurry pixels from non-integer scaling.

## 3. Constraints

- The simulation and server are written in Rust. The client is a browser.
- Server assumption (pessimistic): 2 cores, 4 GiB RAM. It may have more. The
  owner asked not to over-optimise for this.
- **The whole application is one executable file.** The owner's deployment
  manifest requires it. The server, with the browser client's files embedded,
  and the warm-up and hatchery tools are subcommands of one program, `reef`.
  World files and logs are data beside it, not part of it.
- A desktop (Ryzen 5 7600, 6 cores) is available for offline work.
- After stocking, the tank runs in real time, also when nobody watches. Faster
  than real time is used only offline, before stocking.
- The same seed and the same inputs must always produce the same world.
  **(author's call on the reach)** This holds for the same build on the same
  CPU architecture, and must not depend on how many threads are used. It is not
  required across architectures. A world warmed up on the desktop simply
  continues on the server from its file. Re-running logged inputs to reproduce
  an event is not required; tracing relies on the measurement log and the daily
  copies.

## 4. Approaches considered

| Decision | Options | Chosen | Why |
|---|---|---|---|
| How microbes are represented | Plain populations with fixed equations; individual agents (clumps of cells); strains (one network plus a density map) | Strains | Keeps true population scale, puts networks into the microbiome itself, and community composition emerges. Measured as affordable (section 14). |
| How much freedom evolution has | Fixed kinds (a nitrifier stays a nitrifier); open menu (abilities can be gained and lost) | Open menu | Whether specialists emerge becomes a result instead of something written in. Risk: wrong cost tuning gives unrealistic do-everything strains. |
| World geometry | 3D volume; 2D vertical slice | 2D slice | Detail goes where the microbial question is (gradients inside rock and sand), and it fits a small server. |
| Default view | Tank only; tank with instrument strip; tank with permanent microbe lens | Tank only, with a menu that fades in on pointer movement | Nothing competes with the tank on a second screen. |
| Fitting screens | Fixed 16:9 world with bars; wide world that every screen is a window onto | Wide world | Narrow screens must crop anyway; a wide world also fills wide screens. |
| Breeding | Realistic; every species breeds in the tank | Realistic | Matches real tanks. Reaching breeding conditions is a later challenge. |
| Tank death | Allowed with manual rollback; automatic safety net | Allowed | A tank that cannot fail proves nothing. |
| Build order | Bottom-up in the tank's order; thin slice of everything first; headless lab first | Bottom-up | Answers the main question in stage 1, no behaviour is evolved on wrong chemistry, and there is something to watch from the first release. Risk: flaws in the animal framework show late; reduced by outlining all tiers here. |

## 5. The world

- A 2D vertical slice through a tank, seen through the front glass.
- **Scale.** One art pixel is 1.5 mm. One simulation cell is 2 × 2 art pixels,
  so 3 mm.
- **Height is fixed** at 360 art pixels = 180 cells = 54 cm. The screen-fitting
  rule and the sprite scale depend on this.
- **Length and depth are chosen when a world is created** and never change
  afterwards. Depth is the distance from front glass to back glass; each cell
  stands for a column of water of that depth, so volumes and concentrations are
  real quantities. Animals can pass each other as if at different depths.
- **Reference tank:** 864 art pixels = 432 cells = 130 cm long, 54 cm tall,
  65 cm deep, about 450 litres. Supported range: about 70 litres
  (45 × 54 × 30 cm) to about 800 litres (250 × 54 × 60 cm). Only the reference
  tank is validated for the first release.
- **Equipment is sized from the dimensions** automatically (lamp, pumps, heater,
  skimmer).
- **Cell kinds:** open water, rock (porous), sand (porous), glass. Coral
  skeleton and tissue are added in stage 2.
- **Three layers of depth (decided by the owner on 2026-12-04).** Seen from the
  front, the tank has three layers: the water in front of the rock, the rock
  layer, and the water behind the rock. The grid described above is the rock
  layer. Stage 1 builds only the cheap half: the front and back layers are
  open water that belongs to the same well-mixed pool, and nothing moves
  between layers. Flow in the front and back layers, how the tank's depth is
  divided between the layers, and movement in depth are left to later stages.
  In stage 1 a cell's volume is still the whole column from front glass to back
  glass.
- **A rock cell is a surface and an inside (decided by the owner on
  2026-12-04).** Every rock cell seen on screen is the rock's front surface: it
  faces the front and back water, receives light, and films grow on it where
  they can be seen. Behind it lies the rock's inside, which is simulated but
  never drawn: it has no light and no contact with open water and exchanges only
  with its own surface, slowly, so that it runs short of oxygen. The surface
  holds a fixed share of the cell's pore water, the inside the rest.
- **Sand has no front face (decided by the owner on 2026-12-04).** The sand bed
  spans the tank from front to back and lies against the front glass. A sand
  cell touching water has a surface as today; sand below it is dark, has no
  contact with open water, and exchanges only with its neighbours.
- **Rock layout** is generated from a seed: massive mounds with see-through windows
  and ledges, mixed with structures of leaning pillars joined by arches, so there is
  open water to swim under. One structure is clearly the tallest. Before the warm-up the owner picks
  from a handful of candidates. **(author's call)**
- **Time** advances in fixed steps. Different processes may run at different
  rates (the spike assumed microbes update every 10 s of tank time).

## 6. Layers

Each layer lives on the ones below it.

### 6.1 Water and chemistry

- Tracked at least: oxygen, dissolved inorganic carbon, alkalinity (pH is
  derived from the carbonate equilibrium), calcium, magnesium, total ammonia,
  nitrite, nitrate, phosphate, dissolved organic carbon, particulate organic
  matter, salinity, temperature. Sulfide is added if sulfate reduction is on the
  menu.
- **Conservation is a hard rule.** Carbon, nitrogen, phosphorus, oxygen and
  calcium are accounted for at every step. Every reaction uses its real
  stoichiometry and energy yield.
- Open water is strongly mixed by pumps; porous cells exchange slowly, which
  produces the oxygen gradients inside rock and sand that separate microbial
  ways of life.
- **Where the gradients come from (decided by the owner on 2026-12-04).** A rock
  surface exchanges with the open water through its front and back faces, and
  through its faces in the slice where it touches water. A rock inside exchanges
  dissolved matter only with its own surface, by molecular diffusion through the
  porous rock over a length set by the size of real rock pieces. Dissolved
  organic matter alone cannot use the oxygen of the inside up, so particles
  formed on the surface (dead cells, grazers' waste) are worked into the inside
  slowly. Particles that land on sand are worked into the bed, as pore-water
  flow does in real sand; the faster mixing of pore water by moving water holds
  only for the top of the bed. Inside rock and deep in the sand, what organic
  matter arrives uses the oxygen up, and nitrate is breathed where it is gone. The builder may treat open water as one mixed pool for chemistry
  if that holds up against the benchmarks. **(author's call)**
- Gas exchange at the surface, evaporation, and the skimmer's removal of
  organics are modelled.
- Calcification follows the saturation-state rate law G = k(Ω − 1)^n (stage 2).

### 6.2 Light

Decided by the owner: light is simulated physically, and every pixel's colour
comes out of that physics.

- The lamp is an LED fixture with colour channels (white, royal blue, violet and
  so on), each with its own spectrum, on a daily schedule with dawn, dusk and
  moonlight. The tank's day follows a real time zone set by the key holder.
- Light travels down through the grid in about a dozen wavelength bands between
  380 and 700 nm (at least 8).
- Water absorbs by wavelength (red more than blue). Rock, sand and coral cast
  shadows. Dissolved organic matter absorbs blue, which couples light to the
  microbiome. Particles attenuate.
- **Light on rock (decided by the owner on 2026-12-04).** The front and back
  layers are well mixed and not shadowed by rock, so their light is one
  profile: the lamp's light weakened by the water, row by row. A rock surface
  gets that profile at its row times the share a face lit from the side
  receives, or the light of the water above or beside it in the slice, whichever
  is larger. A rock inside gets no light. Sand gets light only where it touches
  water.
- Organisms receive what actually arrives at their cell: photosynthesis depends
  on spectrum and intensity, including damage from too much light.
- The same light field drives the picture (section 10).

### 6.3 Flow **(author's call)**

Pumps create a steady current that bends around rock and coral. It is
recomputed when shapes change, not every step. Flow carries food, oxygen and
smells.

In stage 1 no shapes change, so the field is computed once when the world is
created, by a cheap method, not a fluid solver. Two things use it: how fast
water exchanges with rock and sand surfaces, and where particulate matter
settles. It is right enough when sheltered spots behind rock collect detritus
and run lower in oxygen than exposed ones. Anything more waits for stage 2.

The field is the sum of two parts, as in a real reef tank:

- **Return pump.** A slow through-flow from the return outlet to the overflow.
- **Wavemaker.** A roll that turns the whole body of water over, with a current
  along every exposed surface. It carries most of the speed. Without it most
  rock and sand sat in nearly still water and the rock ran short of oxygen.

The flow field exists only in the rock layer. The front and back faces of rock
are swept by the same roll, so they exchange with the open water through a
boundary layer of one set thickness, like a typical exposed face (decided by
the owner on 2026-12-04).

The slice has no depth, so a hole seen in a rock is taken to go through it front
to back: water moves in it, faster the wider it is. Only narrow cracks stay
nearly still. This is a rule of thumb, not a result of three-dimensional flow.

### 6.4 Microbes

- A **strain** is: one small network, a set of abilities, a pigment, and a
  density for every place where it lives (rock surfaces, rock insides, sand
  cells, and the open water). A film on a rock surface counts its crowding
  against the whole cell's pore water, as a film covers an area (decided by the
  owner on 2026-12-04).
- **The menu of abilities** (each with real stoichiometry and energy yield):
  eating organic matter with oxygen; ammonia to nitrite; nitrite to nitrate;
  breathing nitrate where oxygen is gone; photosynthesis; nitrogen fixation;
  consuming other strains (single-celled grazers); building a silica shell,
  as diatoms do. A shell makes growth cheaper but needs dissolved silicate:
  where silicate runs out, a shelled strain stops growing. The shells stay
  behind as particles and dissolve back slowly. Sulfate reduction, sulfide
  oxidation and crust-forming calcification are candidates the builder may add.
- **The network** stands in for the cell's regulation. Inputs: local chemistry,
  light, temperature, own density. Outputs: how strongly to run each carried
  ability, attach or drift, go dormant.
- **Costs.** Every carried ability costs upkeep whether used or not; running it
  costs more. A cell that cannot pay its upkeep shuts down what it
  cannot pay for and loses biomass only slowly, as starving cells do. This is
  built in, not left to the network: without it, starved seed strains died out
  within weeks. Growth comes from net energy. These costs are what decide between
  specialists and generalists and need careful grounding.
- **Nitrogen for growth.** Any strain builds biomass from the nitrogen in its
  food first, then from ammonia, nitrite, nitrate, and, if it can fix it, N2.
  Nitrite, nitrate and N2 cost energy. Where one source is short, the others
  make up for it. Nitrite matters for the nitrite oxidisers: ammonia oxidisers
  keep ammonia near zero, and nitrite is what the nitrite oxidisers live in.
  Real ones carry the enzymes for it (Mundinger et al. 2019, Front. Microbiol.
  10:1325, on Nitrospira moscoviensis).
- **Grazing and shelter.** Grazers eat the other strains in a place. In open
  water they take each in proportion to its biomass. Inside rock and sand two
  things protect a film. Grazers reach only what exceeds a set density. And
  the firmer a strain holds on (its attach output), the less of it they can
  pick off, so loose, fast-growing strains are eaten first and nitrifiers,
  which hold on tightly, are mostly spared. Holding on has its price: such a
  strain spreads more slowly. Grazers also die faster the denser they are.
  That stands for their own predators, which stage 1 does not have; from
  stage 3 on, copepods take that role and are part of the run-in. Without that shelter
  grazers multiplied until they had eaten the films bare, nitrifiers included.
  Cells drifting in open water have no shelter.
- **Mutation.** When a strain grows, a small fraction becomes a new strain with
  perturbed weights; rarely an ability is gained or lost.
- **Limits.** A cap on living strains (the spike used 200), extinct strains are
  removed, and cells where a strain is effectively absent are skipped.
- **Seeds.** The world starts from specialists modelled on real groups
  (ammonia-oxidising archaea, nitrite oxidisers, oxygen-using and
  nitrate-breathing consumers of organic matter, diatoms, cyanobacteria,
  grazers, green algae). Seeds must be viable from the first step.
- **Seeds have abilities but no regulation. (author's call)** A seed's network
  starts flat: it runs each of its abilities at a constant, hand-chosen level
  (0.9 of full strength) and responds to nothing. Any responsiveness found later was evolved, which
  keeps scripted behaviour out. Microbes breed in hours, so the warm-up is
  their hatchery; there is no separate microbe hatchery.

### 6.5 Corals (stage 2, outline)

- **Body:** physiology per colony (energy budget, symbiotic algae population in
  the style of Cunning et al. 2017, skeleton growth tied to carbonate
  chemistry). Shape grows on the grid.
- **Brain:** one network per colony. Every polyp patch runs the same network on
  its local inputs (light, flow, food, touch, chemical signals). Outputs:
  extend or retract, feed, attack neighbours, produce mucus, keep or expel
  symbionts, spawn.
- Networks are inherited with mutation. Corals do not learn during life.

### 6.6 Animals (stages 3 and 4, outline)

- **Small animals** (copepods; thousands; one to a few pixels): individuals with
  a simple body and energy budget, a very small network, inherited, with little
  or no learning in life.
- **Larger animals** (snail, fish; dozens): a fuller body model and a larger
  network with memory. Inherited, and adjusted during life by a learning rule
  that is itself inherited. **(author's call on the mechanism)**
- **Senses are physical.** Smell is what the current brings, sight is the light
  reaching the eyes, plus touch and flow. Every individual gives off a slightly
  different signature, so recognising a particular neighbour is possible but
  must be learned. **(author's call)**

### 6.7 Equipment and control

- **Automatic:** lamp schedule, heater, pumps, topping up evaporated water,
  skimmer, dosing to hold calcium and alkalinity, timed feeder.
- **Key holder:** extra feeding, lamp and dosing settings, water changes, adding
  livestock from the hatchery, rolling back to a saved copy.
- **Everyone:** watch, pan, use the lens, read measurements, open the inspector
  and species sheets.
- Instruments read true values, not noisy test-kit values. **(author's call)**
- **Two ways of running (owner's decision).**
  - **Live.** The tank runs in real time, always. Feeding and maintenance are
    the key holder's job: nothing is fed and no water is changed unless they do
    it or set the equipment to.
  - **Fast forward.** The key holder can at any time send the tank forward by a
    chosen number of days, as fast as the machine allows. While it runs, all
    maintenance is automatic: water changes, and feeding matched to whatever
    lives in the tank and how much it needs. The run-in is always done this
    way.
- **Minerals are always ideal (owner's decision).** The mineral make-up of the
  water (salinity, calcium, magnesium, alkalinity) is taken to be at its best
  at all times, and any water that enters the tank is ideal seawater. Mineral
  shortages are not something the key holder has to manage.

## 7. Rules for all brains

- **Chemistry and energy are laws; networks only choose within them.** A network
  never invents chemistry. It decides what its organism does, and the organism
  lives or dies by the consequences.
- Networks are small and of fixed shape. Weights are inherited with mutation.
- No gradient-based training on the server.
- Networks use a cheap activation function. The spike measured `tanh` as six
  times slower than a rational function of the same shape.
- A random network cannot keep an organism alive, and most species breed too
  slowly to evolve one in the tank. Starter brains for corals and animals
  therefore come from the hatchery (section 8). Microbes are the exception
  (section 6.4).

## 8. Programs

One simulation core, used by three modes of the one `reef` program (section 3):

- **Hatchery** (offline, desktop). Breeds each species in a stripped-down side
  world for many generations at high speed until its network keeps it alive.
  The survivors are the stock. For species that do not breed in the tank, the
  hatchery is the only source of new individuals.
- **Warm-up** (offline, desktop). Creates a world and runs it fast until it is
  ready for what comes next: through the run-in (2 to 8 weeks with live rock),
  or on through months of maturing before demanding species go in. Produces a
  world file.
- **Server.** Loads a world file and runs it in real time (live), and fast
  forwards it when the key holder asks (section 6.7).

Shared:

- **World file:** complete save and load. The server keeps a daily copy; a key
  holder can roll back to one.
- **Measurement log:** continuous record of chemistry, strain composition and
  events, kept alongside the copies, for tracing causes. Every key-holder action
  is logged with the step at which it took effect.

## 9. Server and stream

- The server streams the **state of the world**, not video. Each browser draws
  its own window, so screen shapes cost the server nothing.
- The light picture carries, for each rock cell, the light its surface receives
  (decided by the owner on 2026-12-04). The inside of rock is never streamed as
  a picture; the inspector reports surface and inside of a rock cell.
- Viewing is public and read-only. Control requires the access key.
- Inspector details are sent only for the one thing a viewer is inspecting.
- Viewers must not slow the simulation down.

## 10. The view

- **Layout.** The tank fills the screen. Moving the pointer fades in a small
  menu leading to readouts, lens, species sheets and (with the key) controls.
- **Fitting any screen.**
  - The tank is drawn at full height with a whole-number scale, so pixels stay
    crisp. 360 divides evenly into 720p, 1080p, 1440p and 4K.
  - Where the height does not divide evenly, the leftover shows the lamp above
    and the equipment cabinet below (about one third above, two thirds below).
  - Width is whatever fits. On screens narrower than the tank the view drifts
    slowly along it; dragging pans. A tank shorter than the screen sits in a
    dark room.
- **Colour comes from the light.** Each pixel's colour is the local spectrum
  times the surface's colour, converted to screen colour. Glowing coral pigments
  absorb blue and re-emit green or red. Sprites are drawn as they look in even
  white light and are lit by the simulation.
- **How the light becomes a picture (decided by the owner on 2026-12-04).**
  - The eye adapts to the lamp: colours are shifted part of the way towards
    neutral (a fixed degree), so a tank under blue-heavy lamps keeps a strong
    blue cast without everything being one violet. Exposure is fixed and set
    for lit sand, the brightest surface; there is no automatic exposure, so
    night is dark.
  - The back of the tank is seen behind everything, also through holes and
    caves in the rock, lit by the unshadowed light of its depth.
  - The sand bed against the glass is in front of the rock and is lit like the
    rock's front faces, evenly along the tank. This is for the picture only:
    the simulation gives sand without water beside it no light.
  - Bare rock carries a fixed texture per tank (blotches and pits). The
    simulation holds one rock material; the texture is a display choice.
  - These display rules and their constants are listed in
    `docs/params-changelog.md` under "Display".
- **Quick readings on the tank (decided by the owner on 2026-12-04).**
  Temperature, pH, ammonia, nitrite and nitrate appear as small text over the
  tank when the pointer moves, and fade with the menu. The cabinet below the
  tank carries no figures; at the common screen heights it is not visible, and
  that is wanted.
- **Microbe films are visible without the lens.** Dense light-using strains tint
  rock and sand with their pigment. A new tank should pass through the brown,
  red and green phases real tanks have. **(author's call)**
- **Lens.** Shows which strains live on each spot, one colour per strain.
- **Readouts.** Chemistry over time and strain composition.
- **Inspector.** Clicking a creature, or a strain under the lens, shows age,
  energy, ancestry, what it senses now, and its network firing live. For a
  strain: its abilities and its line of descent. Present from stage 1 for
  strains.
- **Species sheets.** Where a species comes from, what it needs (temperature,
  light, flow, water values, food, space, tank length, tolerated companions),
  and a live check of each need against current conditions and inhabitants.
- **Art.** Animal sprites are drawn by hand (outsourced; see the art brief in
  `docs/art/sprite-brief.md`). Rock is drawn lit by the light its surface
  receives (decided by the owner on 2026-12-04). Rock and coral shapes come out of the
  simulation; only their textures and polyp styles are drawn.

## 11. Species packages

A species is one package: a definition file (body parameters, needs, origin),
sprites, and starter brains from the hatchery. The species sheet is generated
from the same definition that drives the body, so stated needs cannot drift from
behaviour. Adding a species does not change the core.

## 12. Stages

Each stage must pass its gates (section 13) before the next is built. Stages 2
to 4 get their own design round first.

**Worlds are disposable until the first full release.** Every stage may start a
fresh world, and a change to the simulation's rules does not have to convert a
living one. An earlier world may be reused where that happens to work. From the
release of stage 4 onward the tank is continuous, and new species arrive as
packages into the living world.

**Stage 1: water, light, rock, microbes.** Core (grid, chemistry, light, flow,
strains; rock as a lit surface with a hidden inside, decided by the owner on
2026-12-04), world creation, warm-up, world file, daily copies, measurement log,
server and stream, and the view (tank, lighting, films, menu, readouts, lens,
strain inspector). Equipment and key-holder controls as far as they apply
without animals; feeding adds organic matter. Publicly viewable as a bare tank
that is cycling.

Stage 1 details **(author's calls)**:

- **Rock insides step once a minute (2026-12-04).** Their metabolism runs every
  sixth step with a step of 60 s; surfaces, sand, water and all transport run
  every 10 s. Introduced because the worst-case speed gate failed after the
  rock got its inside; an inside exchanges with its surface over hours.
- **A tank can be carried to new rules.** Although worlds are disposable until
  the first full release, `reef migrate` upgrades a saved tank to the current
  file format and rules; the matured stage 1 tank was carried over this way
  when the rock model changed (owner's decision, 2026-12-04).
- **Tests.** Normal tests are unit tests and take about a minute; anything that
  simulates tank days is run on demand, once, when a stage is complete
  (`CLAUDE.md`).

- **The public tank is shown after its run-in (owner's decision).** The warm-up
  program takes a new tank through the run-in; visitors first see a tank whose
  ammonia and nitrite are already handled. The algae phase and the months of
  maturing that follow happen in public, in real time.
- **Starting recipe and run-in.** The tank starts the way a reef keeper starts
  one, and is then left alone until its values settle:
  - Live rock (decided by the owner on 2026-12-04: the films sit on the rock
    surfaces and in the insides behind them, the dead material in the insides),
    placed by rule: every seed strain sits in the outer cells of
    the rock at a set density. A start from dry rock stays possible (densities
    of zero). Dry rock gives off no ammonia of its own, so that start (a later
    stage) needs ammonia dosed during the run-in, as keepers do when they
    cycle a tank without fish. The live rock start gets no dosing: its own
    die-off supplies the ammonia.
  - New sand, bare of life.
  - Freshly mixed saltwater with the traces of nitrate, phosphate and
    silicate a salt mix carries. New rock and sand hold phosphate and
    silicate that leach out over weeks. The silicate feeds the diatom bloom
    of a new tank, and the bloom ends when it is used up.
  - No feeding. A tank without animals is not fed; the feeder is fitted but
    has no meal times until the key holder sets them.
  - An automatic water change, a tenth of the water every week by default.
  - Live rock brings dead material with it. As that breaks down, ammonia
    rises in the first days, then nitrite, and both fall again as the films
    catch up.
  - **The run-in is over** when the measurements say so, not on a date:
    ammonia and nitrite have stayed below what a test kit can detect for
    several days, and a small dose of ammonia is worked off within about a
    day without ammonia or nitrite rising again. With live rock this takes 2
    to 8 weeks. Run in means only that; it does not mean mature.
  - **After the run-in** comes the algae phase (months 1 to 3: diatoms, films,
    cyanobacteria, other algae; not the same in every tank), then maturing
    (months 3 to 12), in which films and nutrient cycles steady.
  - **When later stages may stock** (conservative practice, counted from the
    start of the tank, always subject to the measurements): a few grazing
    snails, copepods and amphipods, and the first hardy fish such as the
    ocellaris clownfish once the run-in is over (often week 3 to 6); hardy soft
    corals from week 6 to 8, after one to two weeks of steady values; hardy
    large-polyp stony corals from month 2 to 3; small-polyp stony corals,
    anemones and the mandarin dragonet from month 6, the demanding ones later.
    Animals go in a few at a time, with measurements after each addition.
- **Deployment:** stage 1 ends with the server running as a single program on
  Linux, with written instructions for putting it behind a web server that
  handles encryption. Hosting it is the owner's step. The number of simultaneous
  viewers is capped by a setting; a few hundred is the working assumption.

**Stage 2: corals.** Pocillopora and pulsing xenia. Coral hatchery. The design
round for this stage decides whether the tank stays a flat slice or gets a few
coarse layers of depth (about 8). Stage 1 does not need depth; corals shading
each other and animals moving around rock might. Since 2026-12-04 (decided by
the owner) stage 1 declares three layers (front water, rock, back water) and
builds only the rock's surface and inside; stage 2's design round decides about
more layers, how the tank's depth is divided between them (in stage 1 the rock
still stands for the whole column), flow in the front and back layers, and
movement in depth.

Also for stage 2's design round, from stage 1 (noted on 2026-12-04):

- **Light in caves.** In stage 1 water enclosed by rock in the slice gets no
  light in the simulation, although the rock's front faces around it do. The
  view shows the back of the tank through such holes; the simulation's light
  there is decided together with the layers.
- **Depth in the picture.** With layers the view should show depth (what is in
  front of what, shading by layer). Stage 1 draws one flat slice.
- **Cell size: two grids (the owner's leaning, 2026-12-05; tests decide).**
  Stage 1 uses 3 mm cells throughout. The owner expects the environment
  (water, rock, sand and the microbes in them) to be better off on a 6 mm grid,
  with corals, small animals and fish kept on the 3 mm grid: one 6 mm cell is
  2 × 2 cells of 3 mm, so every fine cell knows its environment cell. The cost
  of a step is almost all microbe metabolism per slot, so the coarse
  environment takes the speed gain while shapes and the picture stay fine.
  Open points for the design round: whether sand also goes to 6 mm (its oxygen
  gradient is resolved by the grid, not inside the cell as the rock's is);
  whether the rock's shape stays at 3 mm with partly filled environment cells;
  how light and shading pass between the grids; carrying the stage 1 tank over
  by merging four slots into one. Evidence so far: with 6 mm cells throughout,
  the run-in gate passes with the same timeline as at 3 mm (run in on day
  11.2). The comparison of the fine structure (strata after 22 days, both cell
  sizes) and the timings are part of the stage 1 report, and the decision is
  taken from them.
- **Coral fluorescence** (section 10) needs the pigments' absorption and
  emission bands; the stage 1 converter handles reflected light only.

Added by the owner on 2026-12-04: the moonlight follows a **lunar cycle**. Its
level rises and falls with the real moon's phase for the tank's date (a synodic
month of 29.53 days), from none at new moon to the full moonlight level at full
moon, in place of the same dim blue every night. It belongs to this stage
because corals take the moon as a cue. The key holder can switch it off. It
changes the lamp's programme, so it is a rule change with an entry in the
changelog.

**Stage 3: copepods and the trochus snail.** Animal framework and hatchery.

**Stage 4: the ocellaris clownfish.** Learning during life.

**Later patches, the rest of the cast**

- Corals: Acropora, Montipora, torch coral, lobed brain coral, sun coral,
  zoanthids, toadstool leather, sea fan.
- Small animals: amphipods, bristle worms, feather duster worm, nassarius snail,
  hermit crab, cleaner shrimp, pistol shrimp, bubble-tip anemone.
- Fish: blue-green chromis, yellow tang, mandarin dragonet, yellow watchman
  goby, royal gramma, sixline wrasse, lawnmower blenny, Banggai cardinalfish,
  flame hawkfish.

**Roadmap after that:** conditions under which more species breed, other tank
sizes validated, live rock matured in one simulated tank and reused to start
another, zoom with level of detail (last).

**Weather and sky of a real place (added by the owner on 2026-12-04; far down
the roadmap, outline only).** The server can be set to a place on Earth, and the
tank's light then imitates the sky there: day length and the course of the day
by date and latitude, the colour of dawn and dusk, clouds dimming and passing,
dull days and bright ones, and the moon as above. The lamp remains the only
light source in the simulation; the weather drives its programme. Open for the
design round of that patch:

- where the weather comes from: live observations fetched for the place (the
  server then needs outbound network access, which it does not have today), or
  weather generated from the place's climate;
- how it stays reproducible: section 3 demands that the same seed and the same
  inputs give the same world, so fetched weather must be recorded in the log as
  an input like a key-holder command;
- whether the lamp gets channels that can make a warm sunrise and sunset (the
  present channels are white, blues and violet);
- whether weather touches anything but light (water temperature through the
  room, for example). Nothing but light is assumed here.

## 13. What counts as proof

**Gates and findings.** The owner decided that how the microbiome organises
itself is a finding, not a requirement, with a review later.

- A **gate** must pass before the next stage is built. The gates are the ones
  that are right or wrong without judgment: conservation of matter, the
  run-in, speed, and repeatability. Together they
  mean the tank is an accurate environment for the higher species, which is the
  owner's condition for moving on.
- A **finding** is measured and reported whatever it turns out to be. Which
  strains emerge, whether specialists appear, how they sort by depth, the
  comparison with Bik et al., the film colour phases, and the outcome of the
  network-against-control tests are findings.
- To keep findings honest, the costs of abilities are fixed from the literature
  before the outcome is looked at, and every later change to them is logged with
  its reason.

The list:

- **Chemistry is right.** A new tank with live rock runs in within 8 weeks:
  after the first rise from dead material, ammonia and nitrite stay below
  detection for several days, and a small dose of ammonia is worked off within
  about a day. Conservation holds at every step. (Stage 1)
- **The microbiome organises itself.** From the open menu, specialists emerge
  and sort by depth: oxygen users on lit surfaces, nitrate breathers inside
  rock (the hidden inside behind each rock surface, and deep sand; decided by
  the owner on 2026-12-04). Oxygen and pH swing between day and night. Compared qualitatively with
  the succession in Bik et al. 2019. (Stage 1)
- **The networks earn their keep,** each against a control:
  - strains with evolved regulation beat the same strains with regulation
    scrambled (stage 1). **(author's call on the method)** Take a world after
    warm-up. In several copies of it, started with different seeds, add for each
    dominant strain two twins that carry the same abilities: one with its network
    flattened to its average output, one with its weights shuffled. Run 30 tank
    days. The measure is each strain's share of biomass against its twins,
    across the copies;
  - coral polyps follow a day and night rhythm and pull back when disturbed
    (stage 2);
  - copepods that evolved alongside the fish survive it better than naive ones
    from the hatchery (stage 4);
  - the fish arrives at the feeding spot before food does (stage 4).
- **It runs.** Real time on two cores with room to spare, warm-up in hours on
  the desktop, same seed gives the same world.

## 14. Measured in the spike

A throwaway benchmark of the strain update (work of the right shape, no
biology), one core of the desktop, build without CPU-specific flags:

| Cells | Strains | Where strains live | Time per update |
|---|---|---|---|
| 25,000 | 200 | everywhere | 92 ms |
| 25,000 | 200 | 10% of the tank each | 13 ms |
| 25,000 | 50 | everywhere | 23 ms |
| 5,400 | 200 | everywhere | 20 ms |

The reference tank has 77,760 cells; scaling the worst case linearly gives
roughly 0.3 s per update on one desktop core. That figure is an estimate, not a
measurement. At one update per 10 s of tank time it leaves ample room on the
server. Six months of warm-up is about 1.6 million updates.

## 15. Left to the builder

- Crate layout, data layout, file formats, stream protocol, transport security
  and how the access key is checked.
- Exact chemical species list, numerical methods, time-step schedule.
- Number of wavelength bands (at least 8), lamp channel spectra, absorption
  data.
- Network sizes and the mutation scheme; how seed strains are made viable.
- Upkeep and running costs of abilities, grounded in literature where possible.
- Strain cap and pruning rule.
- How many daily copies are kept.
- Rendering technique in the browser.

## 16. References

From a quick literature pass; coefficients must be checked against the papers
before use.

- Bik et al. 2019, microbial succession in saltwater aquaria:
  https://www.ncbi.nlm.nih.gov/pmc/articles/PMC6382968/
- Archaeal ammonia oxidisers in aquaria:
  https://pmc.ncbi.nlm.nih.gov/articles/PMC3156731
- Public saltwater aquarium start-up microbiome:
  https://mdpi.com/2076-2615/15/10/1446
- Global microbialization of coral reefs:
  https://pubmed.ncbi.nlm.nih.gov/27572833/
- Cunning et al. 2017, coral and symbiont bioenergetic model:
  https://www.biorxiv.org/content/early/2017/03/26/120733.article-metrics
- Fazio and Jannelli 2006, aquarium nitrogen model:
  https://mat521.unime.it/~fazio/preprints/AMC2006.pdf
- Recirculating-system alkalinity model:
  https://www.biorxiv.org/content/10.1101/2024.06.28.600787.full.pdf
- Calcification rate law:
  https://pmc.ncbi.nlm.nih.gov/articles/PMC5548905/figure/Fig4
- Follows et al. 2007, self-assembling microbial communities in an ocean model
  (cited from memory, not checked).
