# reef-rs: design

Date: 2026-12-02; kept up to date with the code. Stages 1 and 2 are built and
closed. Open work is gathered in `docs/roadmap.md`; where the two differ, this
document is corrected.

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
- Level of detail when zoomed (last item on the roadmap; the view already
  zooms in whole steps).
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
- **Scale.** One art pixel is 1.5 mm. In stage 1 one simulation cell is
  2 × 2 art pixels, so 3 mm.
- **Two grids (decided by the owner on 2026-12-05, for stage 2).** The
  environment (water, rock, sand and the microbes in them, the slots) lives on a
  grid of 6 mm cells. Corals, and later animals, live on a grid of 3 mm cells
  laid over it: one environment cell is 2 × 2 fine cells, so every fine cell
  knows its environment cell. An environment cell is 4 × 4 art pixels. The
  length of a tank is counted in environment cells (about 75 to 417; the
  reference tank is 216), with a cell of 0.006 m, a fine cell of 0.003 m, 90
  environment rows and 180 fine rows. **(author's call)**
- **Height is fixed** at 360 art pixels = 54 cm: 180 cells of 3 mm in stage 1,
  and in stage 2 90 environment cells of 6 mm over 180 fine cells of 3 mm. The
  screen-fitting rule and the sprite scale depend on this.
- **Length and depth are chosen when a world is created** and never change
  afterwards. Depth is the distance from front glass to back glass; each cell
  stands for a column of water of that depth, so volumes and concentrations are
  real quantities. Animals can pass each other as if at different depths.
- **Reference tank:** 864 art pixels = 432 cells of 3 mm (216 environment
  cells of 6 mm) = 130 cm long, 54 cm tall,
  65 cm deep, about 450 litres. Supported range: about 70 litres
  (45 × 54 × 30 cm) to about 800 litres (250 × 54 × 60 cm). Only the reference
  tank is validated for the first release.
- **Equipment is sized from the dimensions** automatically (lamp, pumps, heater,
  skimmer).
- **Cell kinds:** open water, rock (porous), sand (porous), glass. Coral
  skeleton and tissue are added in stage 2. The cell kinds are unchanged by the
  design round (decided by the owner on 2026-12-05); corals are cells of the
  fine grid and do not take part in the environment grid's kinds.
- **Three layers of depth (decided by the owner on 2026-12-04).** Seen from the
  front, the tank has three layers: the water in front of the rock, the rock
  layer, and the water behind the rock. The grid described above is the rock
  layer. Stage 1 builds only the cheap half: the front and back layers are
  open water that belongs to the same well-mixed pool, and nothing moves
  between layers. In stage 1 a cell's volume is still the whole column from
  front glass to back glass.
- **Three real layers in stage 2 (decided by the owner on 2026-12-05).** The
  tank's depth is divided once and for all: the front layer is 30%, the rock
  layer 50% and the back layer 20% of the depth. There is no setting. A rock or
  sand cell of the slice is as deep as the rock layer (0.5 × the tank's depth),
  and the rock layer is the slice of stage 1. All open water of the three
  layers is the one mixed pool, and its volume is the water of all three.
  Nothing joins the layers but the pool: there is no diffusion between the
  slice's sand and the front bed, and a front coral does not shade the rock
  behind it. Both are simplifications. **(author's call)** The back layer holds
  water only; its floor is taken as bare. **(author's call)** The tank's
  surface for gas exchange stays length × the full depth. **(author's call)** For
  the current, these layers are divided into eight slabs: three front, three
  rock and two back (section 6.3). Corals and films still live in the three
  layers.
- **The front layer (decided by the owner on 2026-12-05).** It holds water, a
  sand bed and corals now; animals may move there later. Its water is part of
  the mixed pool and is covered by three slabs of the aquarium's current
  (section 6.3). Its cells are 0.3 × the
  tank's depth deep. The bed's height in a column is the number of sand cells in
  that column of the slice, and the bed starts as the slice's sand starts
  (seawater in the pores, the starting phosphate and silicate, no films).
  **(author's call)**
- **A colony's depth (author's call, 2026-12-05).** A coral stands in one layer.
  Its depth is its width in that layer (fine cells × 3 mm), at least a minimum
  of 3 cm and at most the layer's depth.
- **A rock cell is a face, a back and an inside (decided by the owner on
  2026-12-04; the face added on 2026-12-08, save format 9).** Every rock cell
  seen on screen has a **face**: the drawn front face towards the front water.
  It receives the face light (section 6.2), its area is `physics.face_relief`
  (2.0) times the cell's projected area, and the films seen on screen grow on
  it. The **back** is the rest of the rock's outline, between the pieces and
  towards the back water, mostly in shade: it gets `light.back_share` (0.1) of
  the face's light. Behind both lies the rock's **inside**, which is simulated
  but never drawn: it has no light and no contact with open water and exchanges
  only with the cell's surfaces, slowly, so that it runs short of oxygen. Face
  and back each hold a fixed share of the cell's pore water, the inside the
  rest.
- **Sand has no front face (decided by the owner on 2026-12-04).** The sand bed
  spans the tank from front to back and lies against the front glass. A sand
  cell touching water has a surface as today; sand below it is dark, has no
  contact with open water, and exchanges only with its neighbours.
- **Rock layout** is generated from a seed: massive mounds with see-through windows
  and ledges, mixed with structures of leaning pillars joined by arches, so there is
  open water to swim under. One structure is clearly the tallest. Before the warm-up the owner picks
  from a handful of candidates. **(author's call)** In stage 2 the layout is
  still made at 3 mm from the same seed and merged 2 × 2 by the rule of the
  6 mm experiment, so a seed gives the rock it always gave. **(author's call,
  2026-12-05)**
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
  cell's face and back exchange with the open water in front of and behind it,
  and with the water beside them in the slice. A rock inside exchanges
  dissolved matter only with its own cell's surfaces, by molecular diffusion through the
  porous rock over a length set by the size of real rock pieces. Dissolved
  organic matter alone cannot use the oxygen of the inside up, so particles
  formed on the surface (dead cells, grazers' waste) are worked into the inside
  slowly. Particles that land on sand are worked into the bed, as pore-water
  flow does in real sand; the faster mixing of pore water by moving water holds
  only for the top of the bed. Inside rock and deep in the sand, what organic
  matter arrives uses the oxygen up, and nitrate is breathed where it is gone.
  The open water is one mixed pool for chemistry (decided by the owner on
  2026-12-06; section 6.5).
- Gas exchange at the surface, evaporation, and the skimmer's removal of
  organics are modelled.
- Calcification follows the saturation-state rate law G = k(Ω − 1)^n (stage 2).

### 6.2 Light

Decided by the owner: light is simulated physically, and every pixel's colour
comes out of that physics.

- The lamp is an LED fixture with colour channels (white, royal blue, blue,
  violet, and a warm channel for dawn and dusk), each with its own spectrum, on
  a daily schedule with dawn, dusk and moonlight. The tank's day follows a UTC
  offset set by the key holder.
- Light travels down through the grid in about a dozen wavelength bands between
  380 and 700 nm (at least 8).
- Water absorbs by wavelength (red more than blue). Rock, sand and coral cast
  shadows. Dissolved organic matter absorbs blue, which couples light to the
  microbiome. Particles attenuate.
- **Light on rock (decided by the owner on 2026-12-04; the face light since
  2026-12-08).** The front and back layers are well mixed and not shadowed by
  rock, so their light is one profile: the lamp's light weakened by the water,
  row by row. A rock face gets that profile at its row times the face's share:
  the face's shape is estimated from the rock's outline (inflated into a rounded
  body), and the share is the light it receives through Snell's window, weighted
  by cos² θ and blocked by rock and sand in the way, plus the scattered share
  `scatter` from the upper half of the sky, against a level open surface at the
  same depth (1 for an open level top, about 0.27 for an open vertical face,
  less under an overhang). A rock back gets `back_share` of its face's light; a
  rock inside gets none. Sand gets light only where it touches water.
- **Light in stage 2 (decided by the owner on 2026-12-05).**
  - Light is computed on the fine grid (3 mm). The environment reads means.
    **(author's call)** It is computed once per layer. An environment water
    cell's light is the mean over its free fine cells; a slot's light is taken
    from that coarsened field as before. **(author's call)** The pool's mean
    light is the volume-weighted mean over the rock layer's water, the front
    layer's water and the back layer (the unshadowed row profile). **(author's
    call)**
  - Caves: every water cell gets at least `scatter ×` the unshadowed light of
    its row, so water enclosed by rock or under an overhang is no longer dark.
  - Coral cells are opaque to light, and a coral's crown casts no shade (the
    corals' shading is decided as opaque cells). A coral patch gets the light
    that arrives at its cell.
  - A coral's pigments absorb light in their own bands. What they absorb is
    lost to the symbionts below them in the same patch; the light field of the
    water is not changed by it. What a fluorescent pigment emits is shown in
    the view only. **(author's call)**
- **The lamp's light spreads (decided by the owner on 2026-12-05).** A lamp is
  not the sun: its light thins out with the distance from it. The fixture is
  taken as a panel glowing evenly over the whole of the water's top, 0.21 m
  above it, and the light is judged under the tank's middle; under water a
  depth d counts as d / 1.34 of air, because refraction bends the beams towards
  the vertical. This is on top of what the water takes. **(author's call on the
  form)** The default lamp gives 1000 µmol photons per m² and second at the
  surface at full power (decided by the owner on 2026-12-08; it was 500, the
  figure of one fixture for a tank half this length). The key holder sets the
  strength from 100 to 2000.
- Organisms receive what actually arrives at their cell: photosynthesis depends
  on spectrum and intensity, including damage from too much light.
- The same light field drives the picture (section 10).

### 6.3 Flow **(author's call)**

Pumps create a smooth, steady current with direction in three dimensions. It is
not a fluid solver. The current sets how fast water exchanges with rock and sand
surfaces, where particulate matter settles, and where a drifting xenia piece
goes.

The field lives on the environment grid (6 mm) in length and height. The depth
is divided into eight slabs: three in the front layer, three in the rock layer
and two in the back layer. The reference tank's field is therefore
216 × 90 × 8 cells. The slice's rock and sand are solid in all three rock slabs,
and the front grid's rock and sand in all three front slabs. The back slabs hold
water only. Corals and films keep living in the three layers, not in separate
slabs.

The field is the sum of two parts, as in a real reef tank:

- **Return pump.** A slow through-flow from the return outlet to the overflow,
  both in the last back slab.
- **Wavemaker.** A roll driven by a push along the tank in the upper fifth of
  the water. It carries most of the speed and turns through and around the rock.

The two parts are scaled to `return_flow` and `mean_flow` over all water cells
and added. No water is created or lost in a cell, and nothing passes a solid,
the glass or the surface.

**Once per aquarium (decided by the owner on 2026-12-06).** The field is
computed when the aquarium is created, from rock and sand alone, and saved with
it. It is never computed again, and there is no refresh at a day's end. The hatchery
computes its side world's field once per hatch, not per network or generation.
Of the rockscapes offered for a new aquarium, only the chosen one gets a field.

Corals are not part of the computation. An environment water cell that corals
hold with at least 2 of its 4 fine cells, living or dead, counts as still for as
long as it is filled. Rock or sand beside it does not exchange through that
face, and particles do not land through it. When the coral goes, the cell has
its computed current again. Skeleton that has become rock stays still. The
pool's volume ignores corals. **(author's call)**

The layers and surfaces read the saved field as follows:

- A rock or sand face inside the slice takes the mean speed of its open
  neighbours, averaged over the rock slabs.
- A rock cell's face and back take the speed in the nearest front slab
  and nearest back slab at that place. This replaces the one set boundary layer
  `bl_front` for those faces. Where the front cell at that place is sand, rock
  or filled by a front coral, the front face counts as still.
- A front sand top takes the mean speed of its open neighbours, averaged over
  the front slabs (its own cell is sand, and still).
- A coral patch in either layer takes the largest speed among its environment
  cell and that cell's four neighbours, averaged over the layer's slabs. Filled
  cells count as still. Placement fit reads the mean layer speed at the frag's
  own cell. The colony current sent to the view is the mean vector over the
  distinct open cells that hold or touch the colony.
- Particles land by the speed at the landing place. A drifting xenia piece
  follows the three-dimensional vectors through all eight slabs. The plume's
  tracers and drifting pieces read the saved field as computed, without the
  "filled cells count as still" view.
- The current is computed when the aquarium is made and saved with it. `physics.mean_flow` and `physics.return_flow`
  act at that moment only; changing them later does not change a tank's
  current. Rock that forms later from dead skeleton is still water to the saved
  field and is kept out by whoever reads it.

The open water stays one mixed pool for chemistry. What corals give off and take
up is laid over it as plumes (section 6.5); dissolved matter is not moved from
cell to cell by the current.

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
  oxidation and crust-forming calcification are candidates the builder may add
  (none is built).
- **The network** stands in for the cell's regulation. Inputs: local chemistry,
  light, temperature, own density. Outputs: how strongly to run each carried
  ability, attach or drift, go dormant.
- **Costs.** Every carried ability costs upkeep whether used or not; running it
  costs more. A strain that carries photosynthesis also pays the upkeep of its
  light-harvesting machinery (`microbe.maint_photo`), and carbon fixed by light
  is built into biomass at the cost of growth respiration (`microbe.cost_photo`);
  the films' algae absorb with their own pigment peak (`light.pigment_peak`),
  the corals' symbionts with theirs (`light.symbiont_peak`) (2026-12-08). A cell
  that cannot pay its upkeep shuts down what it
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
  The crowding death is removed everywhere (owner, 2026-12-11): copepods and bristle worms
  graze in its place.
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

**Decided by the owner on 2026-12-05 and 06 (the stage 2 design rounds).**

- **Body.** A coral is a colony of fine cells in one layer, with one network
  and three stores of matter: tissue with its symbionts, a carbohydrate
  reserve, and the skeleton's calcium carbonate. The skeleton is a new cell
  kind (it blocks light and flow as rock does); tissue is a layer on it, not
  cells of its own; branches grow from tips that fork; xenia has stalks made of
  paths of cells; cells are opaque and a crown casts no shade; a coral displaces
  no water in the pool's volume. Living coral holds no pore water and no films.
- **Xenia's stalks (decided by the owner on 2026-12-06).** A stalk is a path of
  fine cells, three wide, from a foot on any rock face: a top, a wall or an
  overhang. In the front layer it may also hold on to the rock behind it. It
  does not attach to sand. The first steps grow straight out of the surface;
  after them the far end turns towards the brighter side by at most the species'
  set angle per step. Its cells do not move, and the crown of polyps sits at the
  far end. A stalk shrinks from the far end.
- **Creeping and splitting.** A well-fed colony first lengthens a stalk that can
  grow. If none can, it starts a new stalk at the nearest free foot along the
  rock surface within `spread_cells`, going round corners and onto walls and
  overhangs. A new stalk more than half of `spread_cells` from the nearest other
  foot, measured on the fine grid, becomes a colony of its own. Growth and
  splitting are physiology, not outputs of the network.
- **Letting pieces go.** When a crowded, well-fed colony can neither lengthen a
  stalk nor find a free foot, it may let an outer stalk go with the species'
  chance per day. The piece holds no cells. It keeps its tissue, symbionts and
  reserve and is carried by the current as one point through all eight slabs.
  While adrift it is dormant: its polyps are in, and it does not pulse, catch,
  fix or burn anything. It can attach to rock in the rock layer, or to front
  rock or rock behind it in the front layer, but nowhere in the back layer. It
  attaches as a new stalk of two steps that carries all the piece held. A piece
  that reaches the overflow leaves the tank, booked as exported. One not
  attached after two tank days dies: its tissue becomes particles and its
  reserve dissolved organic carbon.
- **Dissolved organic carbon.** Xenia takes up labile dissolved organic matter
  through its tissue and crown while its polyps are out. The carbon goes to the
  reserve; the nitrogen and phosphorus that come with it are given off as
  ammonia and phosphate at the tissue. Pocillopora takes up none. A key holder
  can cut a single stalk, whose matter leaves the tank as exported. Cutting the
  last stalk removes the colony.
- **Symbionts need nutrients to last (decided by the owner on 2026-12-05).**
  A coral loses a small share of its symbionts every day and must regrow them,
  which takes nitrogen and phosphorus. In water without nutrients a coral pales
  over weeks, fixes less and in the end starves. **(author's call on the rate)**
- **Brain.** Growth rate and growth direction are physiology, not outputs of
  the network. The network chooses extension, feeding, mucus, expulsion of
  symbionts, attack, spawning and pulsing.
- **Physiology.** Pocillopora damicornis calcifies by G = k(Ω − 1)^n with
  n = 0.3 (approved by the owner on 2026-12-06; it was 1.0). Both corals, Pocillopora and pulsing xenia, may be put into the tank
  at once: there is no stocking age. The stock of starter brains is embedded in
  the species package.
- **Parameters settled at the completion of stage 2.** Pocillopora's
  `maint_host` is 0.045 per day at 25 °C, confirmed by the owner on 2026-12-06.
  Both species' `body.po4_reach` is 3.0: phosphate reaches the tissue at three
  times the rate that diffusion through the boundary layer alone brings. This
  is a fitted assumption, not a value read from Godinot et al. 2009, which was
  not opened. With light, food and nitrogen ample, it makes growth at
  0.3 µmol/L phosphate at least 80% of growth at 2 µmol/L. The films' nitrate
  cycling stays unchanged: a third of the tank's nitrate a day, with nitrite at
  0.5 to 0.7 µmol/L as its by-product. No source verifies this turnover; it
  remains an assumption. The reasons and fits are recorded in
  `docs/params-changelog.md` under "2026-12-06: the completion of stage 2".
- **Oxygen for burning (2026-12-07).** Everything a coral burns from its
  reserve takes oxygen from the open water, and all colonies together take at
  most `coral.uptake_share` of it in a coral step. A colony asks for the oxygen
  it could burn in that step and no more: for its upkeep, for the tissue it
  could build (as far as its room, the nitrogen and phosphorus in its reach and
  in its food, and its reserve above what it keeps allow), for its skeleton and
  for taking up nitrate. Before, a colony asked for the oxygen to fill all the
  room it had for tissue in one step. Two 5 cm xenia frags so asked for more
  than the tank's share, every colony's burning was cut to 85 %, and a
  Pocillopora whose upkeep was above 85 % of what it had asked for had no
  oxygen left for its skeleton and laid none down. Oxygen is shared out by what
  is asked; upkeep is paid first within a colony, then tissue, then skeleton.
  **Upkeep that cannot be paid costs host tissue, whether the reserve or the
  oxygen is short (author's call):** a coral that cannot burn cannot keep its
  tissue, however full its reserve. With the oxygen asked for honestly this
  happens only where the water's oxygen itself is short.
- **Plumes from corals.** The open water stays one mixed pool, and all exchange
  is booked against it. A plume is the difference between water that has passed
  a coral and the pool, laid over the pool's concentration at each place. It is
  computed once at the end of a tank day, only when living corals exist, from
  the fixed current and what each colony exchanged on average that day. The
  result holds for the next day. Without a living colony that exchanged
  anything, the aquarium's plume is empty; no old plume outlives its corals. The
  hatchery's side worlds compute no plumes. Other corals' patches and films on
  rock and sand meet the pool plus the difference there, never below zero. A
  colony's own share is subtracted at its cells and their four neighbours.
- **Dead skeleton becomes rock.** At the day's end every environment water cell
  with at least 2 dead skeleton cells and no living coral cell becomes a rock
  cell with a face, a back and an inside, its pores filled from the pool, and films
  settle on it. Slots are renumbered then and only then. The skeleton's
  limestone leaves the books through the ledger, because rock's limestone is
  outside them. Single dead cells that fill no environment cell stay as bare
  skeleton. This does not recompute the current. **(author's call)**
- **Shop frags of 5 cm (decided by the owner on 2026-12-06).** A frag from the
  shop is a small grown coral set directly on its footing, with no plug.
  Pocillopora is a branched piece laid out by the species' growth geometry, with
  live tips: branches 9 mm thick that fork about every centimetre, the piece
  leaning away from the surface it stands on (within 90° of upright), as frags
  are wedged into rock (2026-12-08). Xenia is a cluster of 1 to 3 short stalks, as the animal is: the
  first stands 15 mm out of the rock (the owner, 2026-12-07: the frag as in
  real life; a 5 cm stalk, as it was until then, burnt more than it fixed.
  Source: Halász et al. 2019, Zootaxa 4652:201, colonies 15 to 22 mm high with
  stalks or branches of 5 to 15 mm), and as many as two shorter stalks are added
  on the nearest free feet that fit. Every cell must be open water. Recruits the corals produce
  themselves stay small.
- **A frag's footing (owner, 2026-12-08).** A stony frag (Pocillopora) may
  stand on rock or on sand, in either layer; a soft frag (xenia) holds on rock,
  not sand. Either coral in the front layer may hold on to the rock behind it.
  The places that take a species are known in advance (a map of places, sent to
  the browser), and the shop places a frag in the layer the keeper picks
  (Front or Middle). The checks' and the hatchery's frags lean by the same
  rule. **(author's call on the details)**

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
- **The keeper at the glass (the owner's idea, recorded 2026-12-06; for the
  stage with the fish).** Fish in a real tank come to know their keeper passing
  by. The equivalent here: while someone who has entered the access key has the
  pointer over the tank, a presence stands in front of the glass at that place,
  and animals whose eyes face the front glass can see it, as one more thing in
  their sight. Nothing tells a fish what it means. That this presence is
  followed by food (the key holder feeds) is for the fish to learn in its life,
  like the recognising of a neighbour above; a fish that never was fed after it
  has no reason to come. Visitors without the key are not seen: they cannot act
  on the tank. To settle when that stage is designed:
  - It is an input to the simulation from outside, like a command: it is taken
    in at a step, recorded with the events, and a replay with the same record
    gives the same tank (section 13, repeatability). It is not the picture
    acting back on the simulation (section 10): the pointer's place is sent by
    the key holder's browser as a control, not read off anyone's view.
  - What the animal senses: where along the glass, and that something is there;
    whether also how it moves. One keeper, or several key holders at once.
  - A phone has no pointer: a touch, or the finger's last place for a while.
  - Fast forward and runs for evaluation have no keeper; the hatchery needs a
    stand-in if recognising the keeper is to be bred rather than learned.
- **Stage 3's framework (design: `2026-12-07-stage3-animal-framework-design.md`, 2026-12-07).**
  - **Every animal is an individual (owner, 2026-12-07)**, copepods included,
    with its own place, body and brain: real *Tisbe* do not move as cohesive
    groups. (The design first chose groups with a head count; the owner dropped
    them during patch 1's build.)
  - **Senses** are local and nearby: taste of food and chemistry here and a few
    cells ahead, light, touch, current, the body's own state, and the scent of
    other animals: a fixed scent per species plus an individual part inherited
    with noise, so kin smell alike (owner). What a scent means is for selection
    or learning to find.
  - **Foragers carry memory and learn in stage 3 already (owner):** a recurrent
    network whose connections change by a reward-gated Hebbian rule; the
    plasticity numbers are inherited, the learned weights are not.
  - Every animal has a layer and **crosses to the next layer in open water**;
    the back layer has nothing to stand on (owner, author's call).
  - **Breeding follows real life (owner):** swarms brood young in the tank;
    foragers breed through drifting larvae that settle when their larval time
    is over and they meet a fitting surface.
  - **The front glass gets films (owner)** that crawlers graze and the keeper can
    wipe.

### 6.7 Equipment and control

- **Automatic:** lamp schedule, heater, pumps, topping up evaporated water,
  skimmer, dosing to hold calcium and alkalinity, timed feeder.
- **Key holder:** extra feeding, lamp and dosing settings, water changes, adding
  livestock from the hatchery, rolling back to a saved copy.
  The lamp can be held by hand (the owner, 2026-12-07): a level for each channel
  that stays, in place of the day's programme, until the key holder gives the
  lamp back to its schedule. The corals live under the held light. It is kept as
  a schedule of one point, so it needs no field of its own in the tank file; the
  channel caps still apply, and the moonlight is still added by night.
- **Everyone:** watch, pan, use the layers, read measurements, open the inspector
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
  - **Runs for evaluation and development are fed (decided by the owner on
    2026-12-05).** `reef run` and the long checks feed a tank that holds living
    coral by themselves, once a day. The hatchery keeps its frags in the water
    of such a fed tank, averaged over a day. Live running stays as above.
  - **Automatic feeding is scaled to what lives in the tank (decided by the
    owner on 2026-12-05, later the same day).** Wherever the program feeds by
    itself (fast forward, the settling days of a migration, `reef run`) the
    day's food is a fixed share of the carbon in the living corals' tissue
    (`equipment.feed_share_per_day`, 0.02 a day), never more than the feeder's
    daily amount for the tank's size, so that overfeeding is practically not
    possible. The owner set the share to 0.3 on 2026-12-06 and back to 0.02 on
    2026-12-07: 0.3 was chosen with small frags, and four 5 cm frags then got
    2,274 mg a day, ate about 3 % of it, and the water filled with nitrate. A
    tank keeps the share it holds; one migrated without `--keep-params` gets
    0.02. This replaces both earlier amounts: the feeder's full daily
    amount in `reef run` (two frags in 455 L got 2.27 g a day and the water
    filled with nitrate and phosphate) and fast forward's "what the corals ate
    and lacked the day before". **(author's call on the share)**
    From 2026-12-07 the day's food is the sum of a share
    for each group of organisms that eats added food, the corals' share being
    the one above, still under the tank's cap; each kind of organism from stage
    3 on brings its own share.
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
- **Starter brains are seeded, then selected (decided by the owner on
  2026-12-06).** For every species the hatchery's first generation holds,
  beside the naive network, a seeded network that is made to show the species'
  known behaviour. The seed follows the animal, not what pays (decided by the
  owner on 2026-12-06: a sound simulation settles with the real behaviour): for
  pulsing xenia, polyps out and pulsing at all hours (Kremien et al. 2013: over
  95 % of the time, night included); for Pocillopora, polyps out at all hours;
  both draw in on touch. The hatchery then selects as before. Reasons: breeding from
  a naive network alone is too slow (after 50 generations xenia had not found
  a day and night rhythm that pays about 1.5 times better), it finds what pays
  in the hatchery and not what the animal does, and it will not reach the
  behaviour of animals that move. Selection stays on top because a seeded
  behaviour that does not pay under the simulation's laws must show: the
  hatchery's record states for every species whether its stock kept the seeded
  behaviour or left it, and a stock that left it is a finding about the body
  or the world, reported and not tuned away. A seeded network is made by hand
  where the behaviour is a simple reflex; how the seed of an animal that moves
  is made (for instance by training offline to follow a scripted behaviour,
  never on the server) is settled in that stage's design round.
- **The seed of an animal that moves is fitted offline to a scripted rule (owner,
  2026-12-07; `2026-12-07-stage3-animal-framework-design.md`, section 8).** The species' known behaviour is written as a
  plain rule of the senses, each part with its source; the hatchery fits a
  network to copy it on the desktop CPU (an evolution strategy on recorded
  senses), puts that seed into the first generation beside the naive network,
  and selects. The rule never runs in a tank.

## 8. Programs

One simulation core, used by three modes of the one `reef` program (section 3):

- **Hatchery** (offline, desktop). Breeds each species in a stripped-down side
  world for many generations at high speed until its network keeps it alive.
  The survivors are the stock. For species that do not breed in the tank, the
  hatchery is the only source of new individuals. **The side world's conditions
  are those of the reference tank (decided by the owner on 2026-12-06):** a
  frag in the hatchery stands in the current and under the light that the
  places frags are set at in the reference tank have, and in its water (the
  day's mean of a fed run). Before, the hatchery's frag stood
  in faster water (0.39 m/s against 0.17 to 0.33) and brighter light than the
  tank's places, so what paid in the hatchery was not what pays in the tank.
  **A touch in the hatchery takes no tissue (decided by the owner on
  2026-12-06), until stage 3 brings animals that nip.** The frag is still
  touched a few times a day and feels it. Before, every touch took 2 % of a
  patch's tissue times its extension at that instant, which no reflex could
  avoid: a frag with its polyps out lost more to the touches than it fixed, and
  the hatchery bred polyps held in. With stage 3 the loss comes back in a form
  that a withdrawal can protect against, in that stage's design round.
  **The hatchery's score counts growth (ruled by the owner on 2026-12-07).** A
  network's score is the carbon of everything that lives in its side world at
  the end of the run, in mol C: the tissue with its symbionts, the reserve, and
  the skeleton laid down since the frag was set, one carbon for every calcium
  carbonate. The skeleton the frag came with counts for nothing, and a frag
  that died scores 0. A stony coral that stops calcifying therefore scores less
  than one that goes on, and cannot win; a soft coral lays down no skeleton and
  its growth is its tissue. Tissue plus reserve alone is no longer the score:
  the full hatch of 2026-12-06 under that score gave a Pocillopora stock that
  filled its reserve and laid down no skeleton in the tank. Every generation's
  line of the hatch log carries the skeleton its best frag laid down.
  **The hatchery's water is that of a tank that is not filling up, and its food
  follows the tank's day (decided by the owner on 2026-12-07).** The water is
  taken from the reference tank with the checks' four frags, fed by the tank's
  own rule and run until the day's mean of nitrate and of phosphate no longer
  rises from one day to the next (by at most 2 % of the day before, or
  0.05 µmol/L; the author's tolerances); a log that still rises is refused. The
  side world holds every field at the mean of that tank's last full day, except
  the food: particles and drifting cells take that day's course in parts of ten
  minutes, by the tank's own time of day, so the noon pulse of the feeder comes
  at noon in the side world too. Before, the water was the tenth day of a tank
  fed 30 % of its corals' tissue carbon a day (nitrate 59 µmol/L and rising 8 a
  day), and the day's mean of the particles was there at all hours, so feeding
  at night paid five times better in the hatchery than in the tank.
  **The place the hatchery breeds for** is the one a frag of the species is set
  at for the checks, found by one rule that the hatchery and the placing tool
  share: in the tank without corals, one frag of every species in the species'
  order, each at the highest place of the rock layer that takes it in a current
  of at least 0.15 m/s (any current if there is none such), among equals the
  fastest water, at least 16 fine cells from those set before. A tank that
  already holds the checks' frags gives the same places. Before, the hatchery
  read the place from the tank the water was made in, which held the checks'
  frags, and so bred for the next free place (0.122 and 0.054 m/s against the
  0.228 and 0.142 m/s the frags stood in).
  **The animal hatchery (stage 3; `2026-12-07-stage3-animal-framework-design.md`, section 8).** A lineage's score is the
  carbon alive at the end in the founder and all its offspring (groups: count
  times body), 0 if all died. The side world holds the reference tank's
  dissolved chemistry, but not its food: films, drifting cells, particles and
  prey are eaten down and regrow by the side world's own physics, and the
  feeder's particles arrive by the tank's day. A forager lives a fixed span in
  the hatchery (20 to 30 tank days, author's call) with learning from the start.
  The species that eat the bred one stand in, running their own stocks without
  evolving (copepods with Pocillopora). The hatchery runs on the desktop's CPU
  cores first; the owner offered a local GPU (2026-12-07), and a GPU port of the
  side world is proposed only if a needed hatch does not fit in about a day.
- **In the browser (decided by the owner on 2026-12-05 and 06):** the
  server also runs without a tank; a key holder makes one in the browser, and its run-in runs
  inside the server. Its rule is the stage 1 gate's without the dose test, and with the
  algae (owner, 2026-12-08: the run-in ends only after the algae phase): run in on the
  first day, not before day 30, on which ammonia and nitrite have been below 3 and
  1 µmol/L for five days running and the diatoms' brown film on the rock faces has fallen
  to half its peak; failed at the end of day 56 without that. During the run-in the tank is
  fed a quarter of the feeder's daily amount, as a keeper ghost-feeds a new tank. Replacing
  a tank archives it first.
  - The server is in one of four states: no tank, run-in, live, fast forward; the state
    survives a restart through the data directory. With no tank, viewers see the empty
    glass.
  - A new aquarium: length (45 to 250 cm) and depth (30 to 70 cm) on sliders, then one of
    four rockscapes (with "four others"), then the run-in. A failed run-in leaves the tank
    stopped and offers a new aquarium or going live anyway; an abandoned run-in is
    archived. Corals cannot be added during the run-in; fast forward and rollback are
    refused.
  - Archive: a replaced, abandoned or restored-over tank goes to the archive with its log
    and a note; its daily copies are deleted. The archive is never pruned. Export
    downloads the live tank (not during a run-in); import takes a file of a format the
    program reads (at most 64 MB), checks it and replaces the live tank; restore puts back
    a daily copy or an archived tank, which keeps its equipment as saved and takes up an
    unfinished run-in again.
  - The shop is readable by everyone; placing is the key holder's. A frag gets a network
    of the species' stock chosen at random.
  - The log keeps 30 tank days. Releases are built by the repository's workflow on a tag
    `v*` (a static binary with its checksum); `install.sh` installs or updates a server
    and refuses to replace a binary that cannot read the data directory. Details are in
    `docs/deploy.md`.
- **Warm-up** (offline, desktop). Creates a world and runs it fast until it is
  ready for what comes next: through the run-in (30 to 56 days with live rock),
  or on through months of maturing before demanding species go in. Produces a
  world file.
- **Server.** Loads a world file and runs it in real time (live), and fast
  forwards it when the key holder asks (section 6.7).

Shared:

- **World file:** complete save and load. The server keeps a daily copy; a key
  holder can roll back to one. The current file format is 11. It saves the
  three-dimensional current, the rock cells' faces, backs and insides, the xenia
  stalk paths and pieces adrift, and the plumes and the day's exchange totals
  from which the next plumes are computed. Formats 9 and 10 are upgraded on
  loading and by `reef migrate` (each adds parameters at their defaults); older
  formats are not read (owner, 2026-12-08: no legacy is carried). A tank of
  format 7 or 8 is first carried to 9 by the program of commit 683fdf7, one of
  formats 2 to 6 to 7 by that of commit e361680.
- **Measurement log:** continuous record of chemistry, strain composition and
  events, kept alongside the copies, for tracing causes. Every key-holder action
  is logged with the step at which it took effect.

## 9. Server and stream

- The server streams the **state of the world**, not video. Each browser draws
  its own window, so screen shapes cost the server nothing.
- The light picture carries, for each rock cell, the light its face receives
  (decided by the owner on 2026-12-04). The back and inside of rock are never
  streamed as a picture; the inspector reports face, back and inside of a rock
  cell.
- Viewing is public and read-only. Control requires the access key.
- Inspector details are sent only for the one thing a viewer is inspecting.
- Viewers must not slow the simulation down.
- For motion in the view (section 10) the stream carries what the browser needs
  to move things itself: the current at each colony and in open water, the
  particle and drifting-cell content of the water, and each colony's polyp
  extension and pulsing. The server never sends motion frame by frame.
  **(author's call)**
- **Limits that protect the key holder (author's call).** The right key always
  passes; five wrong keys within a minute close the door to wrong or missing
  keys for a minute. At most 32 inspector questions wait at once and at most 2
  history reads run at once; IPv6 clients are counted by their /64. Light is
  resent to a viewer when what it holds differs from the current light.
- **The clock.** A tank's clock is tied to real time; a tank run ahead offline
  moves back by whole days, so the time of day never jumps, and a tank behind
  is caught up (`docs/deploy.md`, "First start").

## 10. The view

- **Layout.** The tank fills the screen. Moving the pointer fades in a small
  menu leading to readouts, layers, species sheets and (with the key) controls.
- **Fitting any screen.**
  - The tank is drawn at full height with a whole-number scale, so pixels stay
    crisp. 360 divides evenly into 720p, 1080p, 1440p and 4K.
  - Where the height does not divide evenly, the leftover shows the lamp above
    and the equipment cabinet below (about one third above, two thirds below).
  - Width is whatever fits. On screens narrower than the tank the view stands
    still for two to four minutes, then moves to a random other place along
    the tank and stands there again (the owner, 2026-12-07; before, it drifted
    without rest); dragging pans. A tank shorter than the screen sits in a
    dark room.
- **Colour comes from the light.** Each pixel's colour is the local spectrum
  times the surface's colour, converted to screen colour. Glowing coral pigments
  absorb blue and re-emit green or red. Surface colours are taken as they look in even
  white light (the symbiont swatches, or the pigments of a species file) and are
  lit by the simulation.
- **How the light becomes a picture (decided by the owner on 2026-12-04).**
  - The eye adapts to the lamp: colours are shifted part of the way towards
    neutral (a fixed degree), so a tank under blue-heavy lamps keeps a strong
    blue cast without everything being one violet. Exposure is fixed, set
    for lit sand under the lamp at its greatest strength; there is no automatic
    exposure, so a dim tank looks dim.
  - Night is dark, not black (decided by the owner on 2026-12-06: "i would
    expect to see something even at midnight, although dark"). Below three
    tenths of the full lamp's brightness the picture is lifted, more the less
    light there is: a dim blue-grey floor is added to every surface by its own
    colour and shading, so that lit sand is at about a tenth of the screen's
    brightness with no light at all, and colours lose about half their
    strength. The lift is a matter of the picture only and nothing in the
    simulation sees it. More lamp light never gives a darker picture, and a
    full moon is lighter than a new one.
  - The back of the tank is seen behind everything, also through holes and
    caves in the rock, lit by the unshadowed light of its depth.
  - The sand bed in front of the rock shows the front layer's sand (its films
    and light); the bed behind the layers' border shows the rock layer's. The
    bed's top rises toward the back wall, and the sand against the front glass
    shows grains and darkens toward the bottom (picture only).
  - Bare rock has a form of its own, worked out once when the rock changes:
    rounded lumps, crevices and pores, lit from above, occluded and
    self-shaded, its light spread within a window of cells and drawn in a few
    dithered steps (`client/js/rockform.js`, `sandform.js`). The simulation
    holds one rock material; the form is a display choice.
  - These display rules and their constants are listed in
    `docs/params-changelog.md` under "Display".
- **Depth in the picture (decided by the owner on 2026-12-05 and 06).** No
  shading by layer: the back of the tank is drawn first, then the rock layer,
  then the front layer with its sand bed and corals, so that what is in front
  hides what is behind. The box is seen in perspective: things at the front
  glass are drawn at their size, the back wall at 0.86 of it, toward an eye a
  third of the way down. An environment cell is drawn as 4 × 4 art pixels, and
  the wire protocol (now version 7) tells the client the cell size. The view
  zooms in whole steps from 1× to 6×. **(author's call)**
- **Quick readings on the tank (decided by the owner on 2026-12-04).**
  Temperature, pH, ammonia, nitrite and nitrate appear as small text over the
  tank when the pointer moves, and fade with the menu. The cabinet below the
  tank carries no figures; at the common screen heights it is not visible, and
  that is wanted.
- **Motion (decided by the owner on 2026-12-05).** The tank moves smoothly.
  Everything that moves in the picture is driven by the simulation's state at
  that place and time (current, particles, drifting cells, polyp extension,
  pulsing, light); the view invents no motion of its own. This is not
  negotiable. The picture does not act back on the simulation, and the display rules and their constants are listed in
  `docs/params-changelog.md` under "Display".
  - **Smooth animation.** The browser animates at the screen's own frame rate,
    independent of the simulation's steps. Values that arrive with the stream
    (positions, polyp extension, pulsing, light) are eased from the last state
    to the new one and never jump. Sprite animations run on the browser's
    clock. Pixels stay hard-edged; smooth means motion, not blurring.
    **(author's call on the details)**
  - **Corals lean and flutter in the stream (decided by the owner on
    2026-12-05).** Soft corals (xenia stalks and polyps) and the extended
    polyps of stony corals lean with the simulated current at their place;
    the faster the current, the stronger the lean. Skeleton does not move.
    About that lean they flutter slightly, as in a real tank, where water
    driven by a steady pump is still turbulent. The simulated current is the
    steady mean (kept so by the owner on 2026-12-05); its eddies are not
    simulated one by one. So the flutter is to the current what the motes are
    to the particles: its strength and its pace follow the simulated speed at
    that place (a fixed small share of the lean; quicker in faster water;
    none in still water), and only the single movements are filled in by the
    view, differently for each polyp and stalk. It stays small: a flutter,
    not a wave. Slow, wide swinging back and forth belongs to pumps on a wave
    programme and comes only if such a current is simulated. Future animals
    and plants that are fixed in place follow the same rule.
    **(author's call on the details)**
  - **Polyps follow the simulation.** How far polyps are out and how strongly
    xenia pulses is what the colony's network decided; the picture shows it,
    eased.
  - **Small things in the water.** Drifting motes are drawn in open water and
    carried along the simulated current. Their number at a place follows the
    simulated particles and drifting cells there, by a fixed scale with no
    floor: clear water looks clear, a fed or stirred tank looks full. Single
    motes are not simulated; only the amounts are. Copepods (stage 3) are
    simulated one by one and are drawn as themselves.
    **(author's call on the details)**
- **Microbe films are visible on rock and sand.** Dense light-using strains tint
  rock and sand with their pigment. A new tank should pass through the brown,
  red and green phases real tanks have. **(author's call)**
- **Layers** (the owner, 2026-12-07; in place of the lens, which showed the strains
  of a dozen cells under the pointer and no corals). One layer at a time lies over
  the dimmed tank in colour, with its scale: the light, the current, the microbes
  of one kind (phototrophs, nitrifiers, denitrifiers, heterotrophs), the corals'
  reserve and the corals' stress. All are the simulation's own values. With a layer
  shown, a click on rock, sand or water opens that cell's sheet.
- **Inspector.** Clicking a creature, or a strain of a cell's sheet, shows age,
  energy, ancestry, what it senses now, and its network firing live. For a
  strain: its abilities and its line of descent. Present from stage 1 for
  strains.
- **Species sheets.** Where a species comes from, what it needs (temperature,
  light, flow, water values, food, space, tank length, tolerated companions),
  and a live check of each need against current conditions and inhabitants
  (space, tank length and companions are not checked yet). A sheet states only
  what the simulation does, and no value with a recalled source.
- **The picture of stage 2 (the owner, 2026-12-06; accepted on sight
  2026-12-07).** One art pixel is 1.5 mm; the tank is 360 art pixels high.
  - The front glass is the frame; behind it the tank is a box with side glass,
    the water surface seen from below as a light band, and a floor running
    back. Toward the back things take on a little of the back pane's simulated
    colour (a haze). Faint light rays from the lamp follow its level. One
    module (`client/js/projection.js`) maps between tank and picture both ways;
    everything that turns a pointer place into a cell goes through it. Nothing
    moves with the pointer.
  - Rock: the outline is the cell mask smoothed, within half a cell of the
    true edge; its form and shade average 1 over a rock, so brightness and
    colour stay the simulation's; light and film tint are taken smoothly
    between cells.
  - Sand: one bed, its height per column the simulation's, its top seen from
    slightly above from the glass to the back wall (the back layer's bare floor
    is drawn as sand too), cut at the glass with a face of grains. The rock
    stands sunk into the bed.
  - Corals are drawn from their 3 mm cells as the rock is, their colour from
    their patches (host pigment over skeleton, symbiont cover), taken smoothly
    along the colony; a dead colony is bare skeleton. A thin crust of tissue
    joins a colony to the rock. Polyps and the xenia crowns move as the
    simulation says; xenia stalks lean with the current and droop while the
    polyps are in. A piece adrift is drawn small and closed.
  - Motes follow the saved current through all eight slabs, smaller and hazier
    toward the back, with a small wobble growing with the speed.
  - The lamp is a fixture with one glow in the channels' mixed colour; the
    tank has a glass rim and stands on a cabinet in a dark room, drawn only
    where the screen has room. The Lamp panel shows each channel's colour.
  - The light picture carries a gain per picture, so a dim picture uses the
    whole byte range.
- **Using the page (the owner, 2026-12-06 and 2026-12-08).**
  - Placing: with the key, a species card is dragged onto the tank. The frag
    hangs on the pointer at its true size, in the layer the keeper picked
    (Front or Middle), and snaps to the nearest place where it can stand,
    shown as it would be set; where it cannot stand it is grey. A short
    verdict from the server's fit stands beside it. Letting go places it;
    outside the tank or Escape cancels.
  - Clicking a coral selects it and, with the key, offers Remove; a xenia stalk
    also offers Cut stalk. Each asks once.
  - Panels carry labels and values only, no explanatory sentences; a
    confirmation before a destructive action may say what happens.
  - With the key: Care (feeding, water changes, targets for temperature,
    alkalinity and calcium, the skimmer, with advice from the tank's own state
    and a mark when something is due), Lamp (channels, strength, schedule),
    Fast forward (with a plan of what
    will happen), and Aquarium (new, export, import, restore).
- **Art.** Corals, rock, sand and the surroundings are drawn in code from the
  simulation's state; each species, coral or animal, is judged against a
  picture of the real one, replicated as detailed pixel art, and accepted by
  the owner from a browser screenshot (owner's standing rule). Colours are
  simulated and never shifted. Only the symbiont swatches, the motes and the
  shop's pictures are drawn images. The panels follow `docs/art/ui/style-guide.md`.
  Rock is drawn lit by the light its face receives (decided by the owner on
  2026-12-04). Rock and coral shapes come out of the simulation.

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
  file format and rules (owner's decision, 2026-12-04). Since 2026-12-08 it
  carries only the formats the program still reads (section 8).
- **Tests.** Normal tests are unit tests; both suites together stay under 8
  minutes. Anything that simulates tank days is run on demand, once, when a
  stage is complete (`CLAUDE.md`).

- **The public tank is shown after its run-in (owner's decision).** The warm-up
  program takes a new tank through the run-in; visitors first see a tank whose
  ammonia and nitrite are already handled and whose first diatom bloom has
  passed (owner, 2026-12-08). The later algae phases and the months of
  maturing happen in public, in real time.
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
  - Ghost-feeding during the run-in: a quarter of the feeder's daily amount,
    in two meals (2026-12-08). Outside the run-in a tank without animals is
    not fed; the feeder is fitted but has no meal times until the key holder
    sets them.
  - An automatic water change, a tenth of the water every week by default.
  - Live rock brings dead material with it. As that breaks down, ammonia
    rises in the first days, then nitrite, and both fall again as the films
    catch up.
  - **The run-in is over** when the measurements say so, not on a date:
    ammonia and nitrite have stayed below what a test kit can detect for
    several days, and a small dose of ammonia is worked off within about a
    day without ammonia or nitrite rising again (the gate); the program's
    run-in also waits until the diatom film has fallen to half its peak, and
    takes 30 to 56 days (section 8). Run in means only that; it does not mean
    mature.
  - **After the run-in** come the later algae phases (to month 3: films,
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
round for this stage was to decide whether the tank stays a flat slice or gets a
few coarse layers of depth (about 8). Since 2026-12-04 (decided by the owner)
stage 1 declares three layers (front water, rock, back water) and builds only
the rock's surface and inside.

**The design round's decisions (the owner, 2026-12-05).**

- **Layers of depth.** Three real layers, fixed: front 30%, rock 50%, back 20%
  of the tank's depth. No setting (section 5). Movement in depth is left to the
  stages with animals.
- **Light in caves.** Every water cell gets at least `scatter ×` the unshadowed
  light of its row (section 6.2). A separate cave share was left open for the
  owner (`light.scatter_reach` is kept in the parameters, unread).
- **The front layer.** Water, a sand bed and corals now; animals later. Its
  water is part of the mixed pool and is covered by three slabs of the
  three-dimensional current (sections 5 and 6.3).
- **Depth in the picture.** Drawing order only (section 10).
- **Cell size.** Two grids (section 5): water, rock and sand at 6 mm; corals,
  and later animals, at 3 mm.
- **Corals on the grid.** A new cell kind for the skeleton, and a dead skeleton
  becomes rock; tissue as a layer on the skeleton; branches grown from tips and
  forks; xenia as paths of stalk cells; cells opaque and crowns casting no
  shade; corals take up no volume of the pool (section 6.5).
- **The brain.** Growth rate and growth direction are physiology (section 6.5).
- **When Pocillopora goes in (H2).** Both corals may go in at once; there is no
  stocking age. The earlier option (xenia at once, Pocillopora after a fast
  forward to day 180) is dropped.
- **Where the stock lives.** Embedded in the species package.
- **Calcification exponent.** `calc_n` was set to 1.0 (Langdon and Atkinson, a
  first-order law); on 2026-12-06 the owner approved 0.3, from measurements on
  P. damicornis and Porites (section 6.5).
- **The moon's epoch.** Meeus' mean new moon, because the lunar cycle is a mean
  cycle: 2000-01-06 14:19:34 UTC, 947,168,374 s of Unix time, with a synodic
  month of 29.530588861 days (the coefficient of Meeus' mean-phase formula, read
  in an implementation, PyMeeus, on 2026-12-05).
- **Scope of the design round's work.** The first plan only (two grids, three
  layers, the front layer, the two corals, the lunar moonlight). The hatchery
  and the rest were written and built later.

**The completion of stage 2 (decided by the owner on 2026-12-06).**

- **The current.** Three-dimensional, in eight slabs through the depth (three
  front, three rock, two back), smooth and steady. It is computed once when the
  aquarium is created, saved with the tank and
  never refreshed at a day's end (section 6.3).
- **The mixed pool and plumes.** The open water stays one mixed pool. Coral
  plumes are computed once at the end of a tank day and only when living corals
  exist. The hatchery computes none (section 6.5).
- **Xenia.** Stalks are paths that start on any rock face, grow straight out and
  then turn towards the light. New stalks spread along the rock surface.
  Crowded, well-fed colonies can release an outer stalk, which drifts dormant,
  attaches to rock, leaves by the overflow or dies after two tank days. Xenia
  takes up dissolved organic carbon through its polyps, and one stalk can be
  cut (section 6.5).
- **Shop frags.** Small grown corals with no plug: a branched Pocillopora piece
  of 5 cm or a cluster of 1 to 3 xenia stalks of 15 mm. Recruits stay small. A
  coral in the front layer may hold on to the rock behind it (section 6.5).
- **Parameters.** Automatic feeding uses a share of 0.02 of living coral tissue
  carbon a day (0.3 from 2026-12-06 to 2026-12-07). Pocillopora's `maint_host` is 0.045 per day at 25 °C. Both
  species' `po4_reach` is the fitted value 3.0. The films' nitrate cycling is
  unchanged and remains unverified (sections 6.5 and 6.7).
- **Save format.** Format 8 at the completion of stage 2; the format has moved
  on since (section 8).

Author's calls that follow from these answers, for the stage 2 build:

- **The re-fit (author's call).** After the rule changes that touch a tank
  without corals the run-in gate and the dose test are run once. If they fail,
  the nitrifiers' rates are calibrated against the gate, one change per run (at
  most three runs), with a changelog entry.
- **Carrying a stage 1 tank over (author's call; the rule at that stage, no
  longer in the program).** A
  tank of format 3 (3 mm cells, rock as deep as the tank) was carried over by
  merging cells 2 × 2 with their amounts summed. Half of everything in rock and
  sand (pore water's solutes, particles, films) was then booked as exported, as
  if half the rock and sand were taken out. The pool keeps its concentrations in its new volume, the
  difference booked as imported. The front bed arrives as new sand, imported.
  Inventory plus ledger closes to 1e-12.

Also from stage 1 (noted on 2026-12-04 and 2026-12-05):

- **Cell size: two grids (decided by the owner on 2026-12-05).** Stage 1 uses
  3 mm cells throughout. From stage 2 the environment (water, rock, sand and the
  microbes in them) is on a 6 mm grid and corals, small animals and fish are on
  the 3 mm grid; one 6 mm cell is 2 × 2 cells of 3 mm. Sand goes to 6 mm with
  the rest. The rock's shape is made at 3 mm and merged 2 × 2, so an
  environment cell may be partly filled by corals (filled when 2 of its 4 fine
  cells are taken, section 6.3). Light is computed on the fine grid and
  averaged to the environment (section 6.2). The stage 1 tank was carried over by
  merging four slots into one. The reason is speed: the cost of a step is almost
  all microbe metabolism per slot. Evidence: with 6 mm cells throughout, the
  run-in gate passed with the same timeline as at 3 mm (run in on day 11.2).
- **Coral fluorescence** (section 10): built in stage 2. The pigments carry
  absorption and emission bands, and the view shows what they emit.

Added by the owner on 2026-12-04: the moonlight follows a **lunar cycle**. Its
level rises and falls with the real moon's phase for the tank's date (a synodic
month of 29.53 days), from none at new moon to the full moonlight level at full
moon, in place of the same dim blue every night. It belongs to this stage
because corals take the moon as a cue. The key holder can switch it off. It
changes the lamp's programme, so it is a rule change with an entry in the
changelog.

Decided by the owner on 2026-12-05: the cycle is Meeus' mean one. The synodic
month is 29.530588861 days and a mean new moon is 2000-01-06 14:19:34 UTC
(947,168,374 s of Unix time, with ΔT 64 s). The coefficient and the epoch were
read through PyMeeus, an implementation of Meeus' *Astronomical Algorithms*,
on 2026-12-05; the book and a published moon table could not be opened, and a
check against such a table stays open.

**Stage 3: copepods, the trochus snail and everything that typically travels
with live rock.** Animal framework and hatchery. (Widened by the owner on
2026-12-07.)

**The cast of stage 3 (decided by the owner on 2026-12-07; design in
`docs/superpowers/specs/2026-12-07-stage3-cast-design.md`).** Chosen by role
first, one species for each job the tank's cycle needs, plus one nuisance:

- microbe grazer: copepod, *Tisbe* sp.;
- film grazer: trochus snail, *Trochus* sp.;
- detritivore inside rock and sand: bristle worm, a small deposit-feeding capitellid
  such as *Capitella* sp. (the fireworm *Eurythoe* was dropped: too large, a scavenger);
- detritivore on surfaces: amphipod, a gammarid such as *Elasmopus* sp.;
- filter feeder: encrusting sponge, *Halisarca caerulea*;
- nuisance: glass anemone, *Exaiptasia diaphana*;
- predator: a generic rubble crab of the *Chlorodiella*/*Pilodius* group (Xanthidae).
  Its diet is mostly unstudied; the split of its diet and how often it nips coral are
  author's calls, fixed before its outcome is looked at.

Pocillopora and Aiptasia catch copepods, as real cnidarians take zooplankton; xenia
does not. How stage 3 is built:

- **Body plans in code, species as data** (as corals are): swarm (copepods,
  amphipods, bristle worms), forager (trochus, crab) and sessile (sponge,
  Aiptasia, on the coral grid). Diet is data: a species lists what it eats from
  one shared set of food sources, so a later predator names its prey without the
  prey changing.
- **Order of the patches (author's call):** the animal framework and copepods; trochus; bristle
  worms and amphipods; sponge and Aiptasia; the crab.
- Each completed patch gets one multi-day side-world check (`CLAUDE.md`). Stage 3
  stays on a branch and is not deployed until its end. The corals are hatched once
  more after the last patch, with copepods as prey and the crab's nip in the
  hatchery's side world.
- **A fresh tank at the end.** When all patches are in, a new tank starts from live
  rock carrying the whole cast except trochus, and replaces the public tank. Trochus
  does not travel with rock: the keeper buys it in the shop and adds it after the
  run-in, as the stocking rule above says. **(author's call)** The
  rock's dead material is reduced by exactly what the seeded animals carry, so the
  total organic load stays as calibrated; the animals live or die through the
  run-in by their physiology, and how many survive is a finding.
- The run-in gate and the dose test are run once on the new tank; if they fail, the
  re-fit rule of stage 2 applies (at most three runs, changelog entry). **(author's
  call)** A re-fit may also touch animal parameters and seeding densities, each with a
  changelog entry; after three failed runs the builder stops and asks the owner.
- **(author's call)** The shop sells trochus; the other species come only with the
  rock. A species that died out does not come back on its own.
- **(author's call)** In the finished stage 3 the grazers' stand-in death (section
  6.4) is removed everywhere: copepods graze open water, surfaces and the top of the
  sand, and bristle worms take microbe biomass with the detritus in rock insides and
  deep sand. During the build the stand-in stays only in places no animal yet covers.
  Films eaten bare in the end check fail the run-in gate and are answered by a re-fit.
- The framework's internals (senses, brains, learning, the animal hatchery,
  movement in depth, how a swarm is stepped) are settled in `2026-12-07-stage3-animal-framework-design.md`.
  Its speed gate (owner): the fresh tank's run-in with the full cast takes at most
  1.5 times stage 2's wall time on the same 2 cores.

**Stage 4: the royal gramma.** Learning during life. (Owner, 2026-12-27, in place of the ocellaris
clownfish; design `2026-12-27-stage4-royal-gramma-design.md`.)

**Later patches, the rest of the cast**

- Corals: Acropora, Montipora, torch coral, lobed brain coral, sun coral,
  zoanthids, toadstool leather, sea fan.
- Small animals: feather duster worm, nassarius snail, hermit crab, cleaner
  shrimp, pistol shrimp, bubble-tip anemone.
- After stage 3, hitchhikers (2026-12-07): *Eurythoe* fireworm, mantis shrimp, *Trapezia* guard crab
  (lives in Pocillopora), *Berghia* nudibranch (eats Aiptasia), spaghetti worm,
  *Asterina* stars, *Ophiactis* brittle stars, *Stomatella* snails, chitons,
  vermetid snails, *Convolutriloba* flatworms, tunicates.
- Fish: blue-green chromis, yellow tang, mandarin dragonet, yellow watchman
  goby, sixline wrasse, lawnmower blenny, Banggai cardinalfish,
  flame hawkfish.

**Roadmap after that:** conditions under which more species breed, other tank
sizes validated, live rock matured in one simulated tank and reused to start
another, level of detail when zoomed (last).

**Realism of the corals we have (recorded by the owner on 2026-12-07, for later
evaluation).** Behaviour known of the real species that the simulation does not
have yet, and that the species sheets therefore do not state (they state only what
the simulation does). Each is to be weighed for whether it is worth building:

- *Pocillopora damicornis*: a broken branch becomes a new colony. Today a stony
  colony never breaks; only a xenia stalk lets go and drifts. Source to read
  first: Highsmith 1982, Mar. Ecol. Prog. Ser. 7:207, "Reproduction by
  fragmentation in corals" (only seen cited, by Combosch & Vollmer 2013, Ecol.
  Evol. 3:3379). Open: what breaks a branch in a tank (a fish, a crab, the
  keeper's hand, its own weight), and where the piece lands.
- Pulsing xenia: pulsing slows when the water changes. In *Xenia umbellata*
  pulsing fell by 17 %, 26 % and 32 % at pH 8.0, 7.8 and 7.6 against controls
  at 37 to 41 beats a minute (Tilstra et al. 2023, PLoS ONE 18:e0294470, read
  2026-12-07), and fell by 56 % at 32 °C (Vollstedt et al. 2020, PeerJ 8:e9182,
  only seen in a search summary). Today the polyps' networks sense no water
  chemistry, so nothing ties the pulse to pH. Open: whether this is a new sense
  for the network (pH or saturation), or a cost or limit on pulsing set by the
  water, and what the measured drop then means for photosynthesis.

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
    scrambled (stage 1; not carried out in stage 1, by the owner's decision,
    and still open). **(author's call on the method)** Take a world after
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
