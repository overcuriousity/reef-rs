//! Frames as messages on the wire, the protocol version, and the HTTP API.
//!
//! Protocol 16. Fields and routes may be added under the same protocol number; the number
//! rises when a field changes meaning or goes away; clients ignore fields they do not know.
//! (Messages too may be added, and are ignored the same way.)
//!
//! What changed from protocol 15 (the nudibranch Berghia):
//! - The animals picture ends with the slugs and their egg spirals, after the fish: `u32 s`, then per slug, in the
//!   order of the foragers, `id: u32` (its low 32 bits), `state: u8` (bits 0 to 2 what it is doing: 0 rest, 1
//!   search, 2 follow a smell, 3 eat, 4 to a partner, 5 to lay; bit 3 hidden in its shelter), `length: u8`, mm, and
//!   `brown: u8` (255 just fed, 0 two and a half days after a meal); then `u32 e` and per spiral `x: u16`,
//!   `y: u16` (tenths of a fine cell), `layer: u8` (as an animal's) and `across: u8`, mm. A page of protocol 15
//!   would refuse the picture.
//! - `GET /api/animal/{id}` of a slug gains `"slug"`: `{"doing","hidden","gut" (how full its gut is, 0 to 1),
//!   "length_mm","brown" (0 to 1),"can_lay" (it holds a partner's sperm),"spirals" (laid in its life),"unhatched",
//!   "stings" (taken from small, middle and large anemones),"expects":[{"size","known","hurt"}]}`: how well it
//!   knows anemones of that size and how much it expects a meal there to hurt, 0 to 1 each.
//! - `GET /api/species/{name}` of a slug has the check `anemones` (how many the tank holds) in place of `food`.
//! - The living report's animals gain `spirals` and `young` (settled, under 3 mm, not in `heads`).
//!
//! What changed from protocol 14 (the royal gramma; stage 4):
//! - The animals picture ends with the fish, after the crabs: `u32 k`, then per fish, in the order of the
//!   foragers, `id: u32` (its low 32 bits), `state: u8` (bits 0 to 2 what it is doing: 0 hide, 1 hover, 2
//!   forage, 3 wait for food, 4 explore; bit 3 hidden in its hole; bit 4 startled; bits 5 and 6 what it does
//!   about a rival: 0 nothing, 1 threaten, 2 attack, 3 flee) and `length: u8`, mm. A page of
//!   protocol 14 would refuse the picture.
//! - Picture 10 is the falling food (see the tags below).
//! - `GET /api/animal/{id}` of a fish gains `"fish"`: `{"doing","hidden","startled","gut" (how full its gut
//!   is, 0 to 1),"length_mm","expects":[[...]]}`: the food it expects to see, 0 to 1, for each stretch of the tank
//!   from the left in each hour of the day from midnight; `"shy"` and `"trust"`, 0 to 1: how likely the sight of the
//!   key holder at the glass sends it to its hole, and how surely it expects food from them.
//!   Also `"rival"`: `{"id","does" ("threaten", "attack", "giveway")}`, null while it lets all be, and `"rivals"`:
//!   `[{"id","length_mm","odds"}]`, the living ones it has fought with and how sure it is to beat each, -1 to 1.
//! - `GET /api/species/{name}` of an animal gains `"swims"`: it is let into open water, not set on a surface.
//!
//! What changed from protocol 13 (the rubble crab; stage 3, patch 5):
//! - The animals picture ends with the crabs: `u32 m`, then per crab, in the order of the
//!   foragers, `id: u32` (its low 32 bits) and `state: u8` (bits 0 to 2 what it is doing: 0
//!   shelter, 1 graze, 2 hunt, 3 nip, 4 explore, 5 seek a mate; bit 3 hidden in its shelter; bit 4
//!   soft after a moult; bit 5 carrying a brood). A page of protocol 13 would refuse the picture.
//! - The living report names a crab species' empty shells `shed_shells` and gives 0 `shells`: most
//!   are moults, not deaths; its `brooding` counts the females carrying eggs.
//! - `GET /api/animal/{id}` of a crab gains `"crab"`: `{"doing","hidden","soft_h" (hours its
//!   shell stays soft),"next_moult_days","reward_today","reward_yesterday" (what the day was
//!   worth to it, in days of its resting upkeep),"eggs","hatch_days" (null without eggs),
//!   "choices":[{"name","now","at_first"}]}`: for what it senses now, the chance of each choice
//!   by its network as it has learned and as it was born with.
//!
//! What changed from protocol 12 (Aiptasia; stage 3, patch 4):
//! - Picture 9 is the polyps: where every settled Aiptasia polyp stands (see the tags below). A
//!   page of protocol 12 would ignore it and show a tank without them; the number rises so that
//!   it says so instead.
//! - The frame's `colonies`, the shapes and the coral state leave an anemone's colonies out (its
//!   polyp is the picture's, not a coral's), and a polyp adrift is no piece of the colonies.
//! - `GET /api/animal/{id}` answers a polyp (`"kind":"polyp"`); `GET /api/species` lists no
//!   anemone and no polyp.
//! - `GET /api/colony/{id}` of a polyp's colony and `GET /api/patch` at a cell of its body answer
//!   the polyp's entry, as `/api/animal/{id}` does; the layers `reserve` and `stress` leave
//!   anemones' colonies out, and the layer `animals` counts each settled polyp at its foot.
//! - The frame gains `polyp_colonies`: `[[polyp, colony], ...]`, each settled polyp's id (low
//!   32 bits, as the polyps picture) and its colony's id, in the polyps picture's order, so that
//!   a `CoralAttacked` whose `attacker` is a polyp's colony is told to be a polyp's sting.
//!
//! Added within protocol 11 (copepod pools, 2026-12-10): `readings` gains `larvae_n`, the
//! drifting eggs and larvae per m³ of open water; `GET /api/cell` answers `"copepods"`
//! (`{"young","adult","c"}`: the heads hidden in the cell's slot and their carbon, mol C) for a
//! slot that holds a pool, at the top for the drawn face and under `"back"` for the outline.
//! Fields a page of protocol 11 may ignore, so the number stays.
//!
//! Added within protocol 11 (trochus spawning; stage 3, patch 2c): `GET /api/animal/{id}` of a
//! forager answers `"sex"`, `"female"` or `"male"`. A field a page of protocol 11 may ignore,
//! so the number stays.
//!
//! Added within protocol 11 (rule behaviour, 2026-12-10): an animal answers `"rule"`,
//! `"dials"` and, for a forager, `"blocked_steps"`; a forager no longer answers `"brain"`.
//! `AddAnimal.brain` remains accepted for client compatibility but is ignored. A coral colony
//! answer gains `"controller":"network"|"rule"` and, for a rule, named `"dials"`.
//!
//! What changed from protocol 10 (the rock as one surface; animals-alive plan, 2026-12-09):
//! - The animals picture's `layer` 4 is an animal on the rock's front face (of the rock layer).
//!   A page of protocol 10 would draw it nowhere.
//! - `GET /api/animal/{id}`'s `layer` answers `"face"` for it.
//!
//! What changed from protocol 9 (the trochus, the first forager; stage 3, patch 2b):
//! - The animals picture carries the foragers after the swarm's animals, never left out by
//!   the cap; its `layer` 3 is a forager on the front glass; its `flags` bits 1 to 4 are every
//!   animal's heading in 16 steps. A page of protocol 9 would draw a snail on the glass in no
//!   layer at all.
//! - Hello's `animal_species` entries gain `sold`, `stock`, `represents` and `suggested`.
//! - The commands `AddAnimal` and `RemoveAnimal`, logged as the events `AnimalAdded` and
//!   `AnimalRemoved`.
//!
//! What changed from protocol 8 (films on the front glass; stage 3, patch 2a):
//! - Picture 8 is the film on the front glass (see the tags below), sent with the films. A
//!   client of protocol 8 would ignore it and show clean glass; the number rises so that it says
//!   so instead.
//! - Hello gains `glass_tile`.
//! - The command `{"WipeGlass":{}}`.
//! - A cell layer gains `glass`, and a front-layer cell's answer its tile's film.
//!
//! What changed from protocol 7 (the tank holds animals; stage 3):
//! - Picture 7 is the animals: where every animal is (see the tags below). Every change here
//!   is an addition a client of protocol 7 ignores; the number rises all the same, so that a
//!   page that cannot show the animals says so instead of showing a tank without them.
//! - Hello gains `animal_species`.
//! - `GET api/animal/{id}` answers an animal; the layers gain `animals`.
//! - Automatic feeding and the advice's feeding groups gain one group per animal species.
//!
//! What changed from protocol 6 (the sand in front of the rock is the front layer's):
//! - The films picture holds, after the rock layer's slots, one entry per porous slot of the
//!   front layer (its sand), numbered by the kinds picture's front half the same way. A protocol
//!   6 client would take the longer picture for one that does not fit its kinds.
//! - A cell layer (`api/layer/NAME`, not the corals' reserve and stress) gains `front`: the
//!   front layer's sand on the same scale as `cells`, `LAYER_NONE` elsewhere.
//!
//! What changed from protocol 5 (the current has three dimensions, xenia stalks are paths,
//! pieces of xenia drift, frags from the shop snap to a place):
//! - Picture 5 is the current in three dimensions, per slab of the depth and cell, three bytes
//!   each (it was the flow of the rock layer, two bytes per cell). It is sent with the first
//!   frame a viewer gets, and again only if its bytes differ from what the viewers hold, which
//!   does not happen while an aquarium runs; a new tank comes on a new connection.
//! - Hello gains `slabs` and `slab_share`.
//! - In the shapes picture a stalk is its path of steps and its angle (it was a column with a
//!   height and a count of polyps).
//! - A frame's light picture carries a gain, `light_gain` in the frame's text: its bytes are
//!   the light times that gain (they were the light itself).
//! - A colony row's `flow` has three parts, `[vx, vy, vz]`; rows gain `adrift`, and the pieces
//!   adrift come as rows after the colonies.
//! - The fit (`api/species/{name}/fit`) answers for the nearest place within 3 cm where a frag
//!   can stand: `snapped`, `cells`, `stalks` and `tips` are new.
//! - The command `CutStalk` is new.
//!
//! What changed from protocol 4 (a server can be without a tank, and a new tank runs in):
//! - `mode` has a third form, `{"RunIn":{...}}`, during a new tank's run-in and after one that
//!   failed. A client that takes every mode but `"Live"` for a fast forward would show it wrongly.
//! - A server without a tank sends `{"protocol":5,"mode":"NoTank"}` (now 8) as its hello and as
//!   `api/state`, and nothing more; its tank questions answer 404 `no aquarium`.
//!
//! The tank's life cycle (`serve::keeper`; all need the key, and all exist without a tank):
//! - `GET api/layout?length_cells=&depth_m=&seed=[&rocks=&rock_height=]`: the rockscape of that
//!   seed as a PNG, a pixel per cell; the tank's litres in the header `X-Reef-Litres`. 400 for a
//!   size no tank has. `rocks` (1 to 24 pieces) and `rock_height` (0.3 to 0.9 of the water
//!   above the sand) default to what the length gets (`Rockwork::for_length`); 400 outside.
//! - `POST api/tank/new {"length_cells","depth_m","seed"[,"rocks","rock_height"]}`: archives the
//!   live tank, makes the new one and starts its run-in. `{"archived": id or null}`.
//! - `GET api/export`: the live tank as a file. 409 during a run-in and after a failed one,
//!   and during a fast forward; 404 without a tank.
//! - `POST api/import`: the body is a tank file of at most 64 MB, of this format or an older
//!   one (carried over without settling). Checked before anything changes: 400 with the reason.
//!   Then the live tank is archived and replaced: `{"archived", "carried_over_from"}`.
//! - `GET api/restore`: `{"copies":[{"day","bytes"}],"archive":[{"id","unix_s","why","litres",
//!   "tank_day","colonies","run_in_unfinished"}]}`, both newest first. `POST api/restore` with
//!   `{"copy": day}` is a rollback; with `{"archive": "id"}` it archives the live tank and puts
//!   the archived one in its place (its run-in taken up again if it was unfinished).
//! - `POST api/run-in/abandon`: ends a run-in and leaves no tank; the tank is archived.
//!   `POST api/run-in/go-live`: after a failed run-in the tank goes live as it is.
//! - Whatever replaces the tank ends the connections: the server builds its inner parts anew,
//!   and a client connects again. A second such request meanwhile is answered 409.
//!
//! Protocol 4 against protocol 3 (the ground can change: dead coral skeleton becomes rock, and a
//! rollback can undo that, so the cell kinds are no longer told once):
//! - Hello's `kinds` is gone. The cell kinds are a picture of their own (tag 6), sent to a new
//!   viewer and whenever they change, before the films that are numbered by them; it holds the
//!   front layer's kinds too.
//! - The frame's booleans `films` and `light` are gone; `pictures` lists the tags of the
//!   pictures that follow, in the order they come.
//! - Hello gains `species` and `flow_full_m_s`.
//! - The corals come: pictures 3 coral shapes, 4 coral state and 5 flow; the frame gains
//!   `colonies`, and `readings` gains `pom_c`, `drift_c`, `omega_arag` and `moon_lit`.
//!
//! Earlier: protocol 3 made the cells 6 mm and named their size in `cell_mm` (protocol 2 had
//! cells of 3 mm and 180 rows); protocol 2 gave the rock a lit surface and a hidden inside (a
//! rock cell's light is its surface's, and `/api/cell` holds the inside under `inside`).
//!
//! # The stream: `GET /stream` (websocket)
//!
//! A viewer is first sent `{"t":"hello",...}` with the fields of `Hello`, once; hello does not
//! change during a connection (it is made once when the server starts). Then each frame is
//! one text message, `{"t":"frame",...}`, with the fields of `Frame` under their Rust names
//! (not `light_checked`; `pictures` is the list of the tags of the pictures that follow, in
//! the order they follow). A picture is one binary message: a tag byte, a step as a
//! little-endian u64, then the bytes in zlib format (what a browser's
//! `DecompressionStream("deflate")` reads). The tags:
//! - 6 kinds: one byte per cell (0 water, 1 rock, 2 sand), row-major from the surface down,
//!   the rock layer's `width × height` cells, then the front layer's as many (its sand bed
//!   and the rock before it, on which front corals stand). The films are numbered by the rock
//!   layer's half, then the front layer's.
//! - 1 films and 2 light: see Frame below; 16 bands per slot or cell, slots and cells in
//!   row-major order.
//! - 3 coral shapes, all little-endian. `u32 n_cells`, then per coral cell 8 bytes: `x: u16`,
//!   `y: u16` (fine cells of 3 mm, x to the right, y from the surface down), `colony: u16` (the
//!   index of its colony in the frame's `colonies`), `layer: u8` (0 rock, 1 front), `flags: u8`
//!   (bit 0 patch: the colony lives and the cell carries tissue; bit 1 soft coral; bit 3 dead:
//!   the colony is dead; the other bits 0). Colonies in the order of `colonies`, each colony's
//!   cells in the order the tank keeps them. Then `u16 n_stalks`, per soft coral stalk:
//!   `colony: u16`, `n: u16` (its steps), `n` times `x: u16, y: u16` (the centre of each step,
//!   fine cells, from the foot on the rock outward; a step's cells are those of the shapes'
//!   cells around it, three wide across the way the stalk runs), then `angle: i8`, the way the
//!   stalk's far end points (where its next step would go): radians × 127 / π, 0 straight up,
//!   positive to the right, 127 straight down. Colonies in the order of `colonies`, each
//!   colony's stalks in the order the tank keeps them (the index `CutStalk` takes). Then
//!   `u16 n_tips`, per growing tip of a living stony colony 7 bytes: `colony: u16`, `x: u16`,
//!   `y: u16` (fine cells, rounded), `dir: u8` (0 up, within 22.5° of straight up; 1 up-left;
//!   2 up-right; a tip pointing below the horizontal is sent as its side).
//! - 4 coral state: per cell of the shapes with the patch flag, in the shapes' order, 21
//!   bytes: `ext` (how far the polyps are out, 0..1 as 0..255), `pulse` (0..1 as 0..255),
//!   `sym` (the symbionts' carbon per m² of tissue, 255 = the species' `sym_c_m2_max`, capped),
//!   `host` (the host's carbon per m² of tissue, 127 = the species' `host_c_m2`, capped at 255),
//!   `pigment` (the symbionts' chlorophyll share, 0..1 as 0..255), then the light on the cell's
//!   face in the 16 bands, 255 = that band at the surface under the full lamp times 2 to the
//!   power of the state's gain. After the last cell one byte: that gain's power, 0 to 6, chosen
//!   so that the brightest band still fits a byte (a tank by moonlight keeps its light's shape).
//!   A state of no patches is empty. A state whose length is not 21 times the patches of the
//!   shapes a client holds, and one, is to be ignored.
//! - 5 current: for each of hello's `slabs` slabs, from the front glass back, for each cell
//!   `width × height`, row-major from the surface down, the current `vx, vy, vz` as three
//!   signed bytes (i8), 127 = hello's `flow_full_m_s` (clamped to -127..127; x to the right, y
//!   down, z toward the back glass). Byte `3 × ((s × height + y) × width + x) + k`. Slabs 0 to 2
//!   are the front layer's, 3 to 5 the rock layer's, 6 and 7 the back layer's (their shares of
//!   the depth in hello's `slab_share`). 0 in rock and sand (of the slice in the rock layer's
//!   slabs, of the front grid in the front layer's). The field is the aquarium's, computed
//!   once from rock and sand: a cell a coral fills is still in the simulation while it is
//!   filled, but the picture does not say so; the shapes show which cells corals fill.
//! - 8 glass: per tile of the front glass, 16 bands as in films: the transmission of the film
//!   on the inside of the pane, 255 clear. Tiles are `glass_tile` × `glass_tile` cells (hello),
//!   `ceil(width / glass_tile)` to a row, `ceil(height / glass_tile)` rows from the surface
//!   down; tiles at the right and bottom edges are cut by the tank. A tile with no water behind
//!   it (sand or rock of the front layer against the pane) is clear. Sent with the films.
//!
//! - 9 polyps: `u32 n`, then per polyp not adrift, in the order of the tank's list, 16 bytes,
//!   little-endian: `id` (u32, its low 32 bits), `x`, `y` (u16, the foot's fine cell), `layer`
//!   (u8, 0 rock, 1 front), `stage` (u8, 0 piece, 1 young, 2 adult), `normal` (i8, the rock's
//!   outward normal at the foot as a stalk's angle: radians × 127 / π, 0 straight up, positive
//!   to the right), `ext` (u8, the crown's mean extension, 0..1 as 0..255), `sym` (u8, the
//!   symbionts' carbon over the species' full density on its whole tissue area, capped at 255),
//!   `cells` (u8, the fine cells its body covers), `flags` (u8, bit 0 creeping, bit 1 stinging)
//!   and one byte of padding.
//! - 10 food: `ring: u16`, the middle of the floating feeding ring at the surface of the front layer, tenths of a
//!   fine cell from the left; `u32 n`, then per morsel of falling food `x`, `y` (u16, tenths of a fine cell; it is in the
//!   front layer), the oldest first. Little-endian.
//!
//! Order: a frame's pictures come straight after its text, in the order kinds, films, light,
//! shapes, coral state, current, animals, glass, polyps, food (those it carries), and never before the text that announces
//! them; nothing else comes between. The step in a picture's
//! header is the step of some earlier or equal frame (where the picture was made, not
//! necessarily the frame it comes with); clients must not interpret it. A
//! joining viewer is sent the newest frame with every newest picture, which may have been
//! made at an earlier step; a picture whose frame was skipped is sent again with a later frame.
//! Either way it is the picture to show now, whatever step its header holds. The kinds are
//! compared with the ones viewers hold on every frame that may carry pictures, and sent when
//! they differ, with films numbered by them; also on the first frame and when the step went
//! back (a rollback). A films picture whose length does not fit the kinds a client holds is
//! to be ignored. The shapes and the coral state are compared the same way, on every frame
//! that may carry pictures, and sent when they differ (a polyp drawing in shows within a
//! step); the coral state comes with every new shapes, after them. The current does not change
//! while an aquarium runs: it comes with a viewer's first frame, and again only if its bytes
//! differ from what the viewers hold. A viewer holds
//! every picture empty until one comes, and an empty picture (the coral state of a tank
//! without living corals) need not be sent to a joining viewer.
//!
//! Pictures come at most every 5 s of real time while the tank is not on live pace (catching
//! up or fast forwarding); the frames between carry none, and a picture that came due on one
//! of them goes with the next frame that may carry pictures. The last frame of a catch-up or a
//! fast forward, the first on pace, carries the current pictures.
//!
//! The server closes a viewer's connection with a close code:
//! - 1013 when the server is full: the upgrade is accepted without a seat, one text message
//!   `{"t":"full","retry_after_s":30}` is sent, then the close; try again after that many
//!   seconds. (A request to `/stream` that is no websocket upgrade gets a plain 503 with
//!   `Retry-After: 30` instead while the server is full.)
//! - 4001, reason `lagging`, when the viewer fell more than 8 frames behind the others;
//!   reconnect.
//! - 1001, reason `stopped`, when the simulation has stopped (the server is shutting down).
//!   Best-effort: the close frame races the server's own shutdown, so a viewer may instead
//!   see the connection end without it.
//!
//! A viewer whose socket does not take a message within 10 s is dropped without a close frame.
//! What a viewer sends is read (at most 1 KiB a message) and ignored.
//!
//! # Hello
//!
//! - `protocol`: 8. A client that does not know the number must not go on.
//! - `cfg`: `{"length_cells":216,"depth_m":0.65,"seed":7}`; tank length in cells of 6 mm,
//!   distance front to back glass in metres, and the seed the tank was made with.
//! - `width` (= `cfg.length_cells`) and `height` (always 90): cells.
//! - `cell_mm`: the edge of a cell in millimetres (6). An art pixel is 1.5 mm, so a cell is
//!   drawn as `cell_mm / 1.5` art pixels across and down.
//! - `species`: the coral species of the tank, in the order the tank keeps them, each
//!   `{"name","latin","plan","host_c_m2","sym_c_m2_max","forms":[{"name","pigments":[...]}]}`:
//!   `plan` `"StonyBranching"`, `"StonyPlating"` or `"SoftStalked"`; `host_c_m2` the host's full tissue and
//!   `sym_c_m2_max` the symbionts' full density, mol C per m² of tissue; a form's pigments
//!   those of its host's tissue, each `{"absorb_nm","absorb_width_nm","emit_nm",
//!   "emit_width_nm","quantum_yield","peak_m2_per_mol_c"}` (nm; photons given back per photon
//!   taken; m² per mol host C at the peak), as the species file gives them.
//! - `animal_species`: the animal species of the tank, in the order the tank keeps them, each
//!   `{"name","latin","plan","stages":[...],"sold","stock","represents","suggested"}`: `plan`
//!   `"Swarm"` or `"Forager"`; `stages` the names of its life stages, in the order of the
//!   animals picture's `stage`; `sold` whether the shop sells it; `stock` is 0 because rule
//!   species have no starter networks; `represents` the real animals one simulated animal stands for;
//!   `suggested` how many simulated animals suit the tank (gross litres over the species'
//!   litres per head times `represents`, rounded), null for a species not sold.
//! - `flow_full_m_s`: what a current byte of 127 stands for, m/s (1.0).
//! - `slabs`: the slabs the depth is cut into for the current (8).
//! - `slab_share`: each slab's share of the depth from the front glass back, 8 numbers that
//!   sum to 1: the front layer's 30 % in three slabs, the rock layer's 50 % in three, the back
//!   layer's 20 % in two (`[0.1, 0.1, 0.1, 0.1667, 0.1667, 0.1667, 0.1, 0.1]`).
//! - `band_centres_nm`: the centre of each of the 16 light bands, in nm.
//! - `glass_tile`: the edge of a tile of the film on the front glass, in cells (4).
//! - `holes`: the holes in the rock's face, each `[x, y, wide, high, lean]`: the cell it is centred on, its size,
//!   mm, and how far its long way leans from level, radians. A hidden crab, slug or fish is in the one at its cell.
//! - `lamp_channels`: the names of the lamp's channels, in the order of a frame's `lamp`.
//! - `max_viewers`: the most viewers at once.
//! - `step_s`: tank seconds per step (10); `steps_per_day`: steps per tank day (8640).
//! - `band_full_umol`: 16 numbers, the photon flux per band at the water surface under the
//!   full lamp (every channel at level 1, caps not applied) at the greatest strength the key
//!   holder can set (`light::LAMP_STRENGTH_MAX`, 2000), whatever the lamp's strength now, in
//!   µmol photons/m²/s: what a light byte of 255 stands for in that band. Neither a lowered
//!   cap nor a lower strength changes this reference: such a lamp shows as light bytes below
//!   255, and the view's picture is darker.
//! - `scatter` and `scatter_reach`: the tank's light parameters of those names, for reading
//!   the light picture (which already carries the light of rock and sand; the view need not
//!   compute it). A sand cell with water directly above gets that water's light, any other
//!   gets `scatter` times the mean light of the water cells beside, above and below it, and
//!   none when no water cell touches it. A rock surface gets, per band, the larger of that and
//!   `scatter` times the light an unshaded column of open water has at the rock's row (the
//!   water in front of and behind the rock). Water in shadow gets
//!   `scatter × exp(-(d + 1) / scatter_reach)` of its row's mean lit light, `d` cells from lit water.
//! - `utc_offset_minutes`: the tank's local time, minutes east of UTC, as it was when the
//!   server started (hello does not change). The current offset is the frame's
//!   `utc_offset_minutes`, which follows a later `SetUtcOffset`.
//!
//! # Frame
//!
//! - `step`: steps since the tank was made. A tank day number is `step / steps_per_day`.
//! - `unix_s`: the tank's time of that step, Unix seconds. During a fast forward it runs ahead
//!   of real time and snaps back when the fast forward ends (the clock moves back by the days
//!   run, so the time of day stays).
//! - `utc_offset_minutes`: the tank's local time at this step, minutes east of UTC; the
//!   lamp's schedule and the feeder's times are seconds of this local day.
//! - `mode`: `"Live"` or `{"FastForward":{"done":4320,"total":17280}}`: STEPS done of steps
//!   asked (`total` = days asked × 8640); or `{"RunIn":{"day","min_days","max_days","tan",
//!   "no2","clear_days","need_clear_days","failed","brown","brown_peak","bloom_fall"}}`: the
//!   run-in's day (1 is the first), the earliest and the last day it can end on, the last
//!   ended day's means of ammonia and nitrite in mol/m³ (`null` before the first day has
//!   ended), the days in a row both were below their limits and how many are needed, whether
//!   it ended without success (the tank then stands still), and the diatoms' brown film on the
//!   rock faces at the last ended day's end and at its most, mg C/m², with the share of its
//!   most it must have fallen to (`null`: no condition on the film).
//! - `behind_s`: whole seconds the tank is behind real time while it catches up after an
//!   outage, a fast forward or a start, in mode `Live`; 0 when on pace (less than one step
//!   behind) and during a fast forward. A client shows "catching up" while it is above 0.
//!   Catching up, frames come at most twice a second.
//! - `readings`, of the open water: `temp_c` the water temperature in °C, as the simulated
//!   heater and room make it; `ph` on the total scale; `alk` total alkalinity in eq/m³;
//!   `o2`, `tan` (total ammonia), `no2`, `no3`, `po4`, `si`, `ca`, `mg` in mol/m³ (× 1000 for
//!   µmol/L); `salinity` in PSU (a fixed parameter of the tank); `pom_c` (particles) and
//!   `drift_c` (drifting microbes, as the corals' food counts them) in mol C per m³;
//!   `omega_arag` the aragonite saturation of the open water; `moon_lit` the lit share of the
//!   moon's disc at the tank's time, 0 (new moon) to 1 (full moon); `larvae_n` the drifting
//!   eggs and larvae of all cohorts per m³ of open water.
//! - `colonies`: the coral colonies, in the order the tank keeps them (the shapes picture's
//!   colony indices point into it), each `{"id","species","form","layer","cells","alive",
//!   "flow","adrift"}`: `species` the index into hello's `species`, `form` into that species'
//!   `forms`, `layer` 0 rock or 1 front, `cells` how many fine cells it takes, `alive` false
//!   for a dead colony (its skeleton stands), `flow` `[vx, vy, vz]` in m/s, the current at the
//!   colony's place as the colony meets it (x to the right, y down, z toward the back glass),
//!   `adrift` `null`. After the colonies come the pieces of xenia adrift, in the order the
//!   tank keeps them, as rows of the same form: `cells` 0, `alive` true, `layer` 1 while the
//!   piece is in the front layer's slabs and 0 elsewhere, `flow` the current of the cell it is
//!   in, and `adrift` `{"x","y","depth"}`: environment cells of 6 mm along and down (not
//!   rounded; x to the right, y from the surface down) and the depth from the front glass (0)
//!   to the back glass (1). A piece has no cells in the shapes. When it attaches it becomes a
//!   colony with the same id.
//! - `strains`: the living strains, in the order the tank keeps them (oldest first; a new
//!   strain is added at the end). An id names one strain and is not given again within one
//!   timeline; after a rollback, ids of the abandoned timeline can be given to other strains.
//!   `parent` is `null` for the seed strains. `total_c` is the strain's carbon in the whole
//!   tank, open water and pores, in mol C. `born_step` is the step it appeared at.
//!   `pigment`: `"None"`, `"Brown"` (diatom-like), `"Red"` (red cyanobacteria-like) or
//!   `"Green"` (green algae-like).
//! - `abilities` (in strains and in `Born`): a bit set; bit 0 aerobic heterotroph, 1 ammonia
//!   oxidiser, 2 nitrite oxidiser, 3 denitrifier, 4 phototroph, 5 nitrogen fixer, 6 grazer,
//!   7 silica shell.
//! - `lamp`: each channel's level 0..1 after its cap, in the order of hello's `lamp_channels`:
//!   the levels the next step runs with.
//! - `events`, oldest first, each one of
//!   `{"Born":{"id":7,"parent":3,"step":100,"abilities":17}}` (a mutant strain appeared),
//!   `{"Extinct":{"id":7,"step":100}}` (a strain dwindled to nothing),
//!   `{"Culled":{"id":7,"step":100}}` (removed to stay within the limit on strains),
//!   `{"Command":{"step":100,"text":"Feed { grams: 1.0 }"}}` (a key holder's command took
//!   effect, or the server's own: a rollback, a fast forward started (with the step it
//!   started at), the equipment set for live running; `text` is for people to read, not to
//!   parse). Events are best-effort: the
//!   events of a frame that was skipped never arrive, and a joining viewer gets only those of
//!   the newest frame. A rollback's event arrives one frame late, with the first frame after
//!   the rolled-back tank's next step. The measurement log is the full record.
//! - `pictures`: the tags of the pictures that follow (see above). Films:
//!   transmission of the film per band, 255 = clear, one entry per rock or sand cell: for rock,
//!   the film on its drawn face, over the face's area (what lives on its hidden back and in
//!   its inside is not in it). Light: the photon flux
//!   per band, linear, times the frame's `light_gain`: byte / `light_gain` = 255 for that
//!   band's value at the surface under the full lamp (all channels at level 1). Water: the
//!   light in the cell. Rock: the light the rock's drawn face
//!   receives, from the water beside it and from the water in front of it (a rock
//!   cell with no water beside it in the slice is lit too). Sand: the light its film receives,
//!   0 for sand with no water beside or above it (deep sand, sand against the glass). These
//!   are the light the simulation's films grow by.
//! - `light_gain`: the gain of the light picture a viewer holds after this frame (the one that
//!   follows, or the last one sent): the number, 1 to 64, that makes the picture's largest
//!   byte 255, so that a dim picture uses the whole byte range; 1 for a dark picture and where
//!   some light reaches the full lamp's, and close to 1 by day under the full lamp. It changes
//!   only with a light picture.
//! - `storage_error`: `null`, or why the last save or log write failed; the tank runs on.
//!
//! Numbers that are not finite (NaN, infinity) arrive as `null`, here and in the HTTP API.
//!
//! # HTTP API
//!
//! Every error is `{"error":"why"}` with the status. Day numbers are step days, `step / 8640`.
//!
//! - `GET /api/state`: the newest frame's text, as on the stream, with `pictures` empty: no
//!   pictures come with it.
//! - `GET /api/cell?x=X&y=Y` (public): for water `{"x","y","kind":"water","light":[16],
//!   "band_nm":[16],"par"}`, light in µmol photons/m²/s per band and `par` their sum from
//!   400 nm; for sand `{"x","y","kind":"sand","pore":{FIELD: mol/m³},"strains":[{"id",
//!   "mol_c"}]}`: `pore` the concentration of every field (dissolved and particulate) in mol
//!   per m³ of the cell's pore water, `strains` the living strains there with `mol_c` their
//!   carbon in the cell's pore space in mol C, densest first (ties by id). For rock the same
//!   keys hold the rock's SURFACE: `pore` in mol per m³ of the surface's own water (its share
//!   of the cell's pore water), `strains` the carbon on the surface; and `"inside":{"pore",
//!   "strains"}` holds the rock's inside in the same form, `pore` in mol per m³ of the inside's
//!   own water (the rest of the cell's pore water), `strains` the carbon in the inside, mol C,
//!   densest first. Sand and water have no `inside` key. 404 outside the tank, 400 when x or y
//!   is missing or not a whole number.
//! - `GET /api/strain/{id}` (public): `{"id","parent","born_step","abilities":[names],
//!   "pigment","descent":[{"id","born_step","abilities"}],"total_c","pool_c",
//!   "open_water_share","inputs":[...],"outputs":[...],"weights":{"w1","b1","w2","b2"}}`;
//!   `descent` is the line back to the seed, nearest first. Not consistent with the frames,
//!   and left so: `abilities` is a list of names here (`AerobicHet`, `AmmOx`, `NitOx`,
//!   `Denit`, `Photo`, `NFix`, `Graze`, `Shell`, in bit order) but a bit set in `descent`, in
//!   frames and in events. 404 when no living strain has the id.
//! - `GET /api/colony/{id}` (public): a coral colony, `{"id","species","latin","form","layer"
//!   ("rock" or "front"),"alive","cells","patches" (cells with tissue),"born_step","age_days",
//!   "parent" (id or null),"depth_m","tissue_c","reserve_c" (mol C),"skeleton_mol","sym_per_host"
//!   (symbiont over host carbon),"flow":[vx,vy,vz] (m/s),"mean_inputs":[12],"mean_outputs":[10],
//!   "input_names":[12],"output_names":[10]}`; the means are over the living patches of the
//!   colony's behaviour controller (what each senses and asks for) and empty for a dead colony.
//!   `"controller"` is `"network"` or `"rule"`; a rule also has `"dials":[{"name","value"}]`.
//!   404 when no colony has the id.
//! - `GET /api/animal/{id}` (public): an animal by the low 32 bits of its id, as the animals
//!   picture gives it: `{"id","species","latin","stage" (its name),"layer" ("rock", "front" or
//!   "back"),"x","y" (fine cells, as in the picture but not rounded),"on_surface","c" (its
//!   structure, mol C),"reserve_c" (mol C),"reserve_share" (of the most it can hold),
//!   "age_days","since_meal_h","brooding","harm" (0 to 1),"represents" (the real animals it
//!   stands for; its carbon is theirs together),"dials":[{"name","value"}] (its rule's dials, in
//!   the rule's order), "rule" (its statically dispatched species rule)}`. A forager also has
//!   `"blocked_steps"`, its persistent rule state, and `"layer":"glass"` where it stands on the
//!   front glass. It has no `brain` object. 404 when no animal has the id. (`represents` and
//!   `dials` were added on 2026-12-08 within protocol 8: additive, the page reads them when present.)
//! - `GET /api/patch?layer=rock|front&x=X&y=Y` (public): a coral patch at fine cell (X, Y) of the
//!   layer, `{"layer","x","y","colony","alive","light":[16] (µmol photons/m²/s per band on its
//!   face),"par","ext","pulse","sym_c_m2","host_c_m2" (mol C per m² of tissue),"stress","touch",
//!   "light_mean","inputs":[12],"outputs":[10]}` (names as in `/api/colony`). A cell without
//!   tissue (inside a branch, of a dead colony) has `inputs` and `outputs` empty and its tissue
//!   values 0. 404 where no coral cell is or outside the tank, 400 for a missing or malformed
//!   number or layer.
//! - `GET /api/species` (public): every species of the tank, `[{"name","latin","plan"
//!   ("StonyBranching", "StonyPlating" or "SoftStalked"),"forms":[names]}]`.
//! - `GET /api/species/{name}` (public): a species sheet, `{"name","latin","origin","plan",
//!   "forms":[{"name","pigments":[{"absorb_nm","absorb_width_nm","emit_nm","emit_width_nm",
//!   "quantum_yield","peak_m2_per_mol_c"}]}],"sheet":{"summary","origin","care":[{"text"}]},
//!   "needs":{"par_min","par_stress","flow_min","flow_grow","temp_max_c",
//!   "omega_min","feeds_on":[names]},"checks":[{"need","met","value","places"}],"places":{"standable",
//!   "lit","swept","both"},"stress_light_conditions"}`. `sheet` is short text for a
//!   keeper; where its statements come from stays in the sheet's file. `needs`
//!   come from the numbers that run the body: `par_min` the PAR on the face (µmol photons/m²/s)
//!   at which it breaks even over a day, `par_stress` the PAR above which it bleaches, both for
//!   the conditions in `stress_light_conditions`, `flow_min` the slowest current in m/s
//!   it breaks even in, `flow_grow` the slowest it grows 2 % a day in (both in full light),
//!   `temp_max_c` in °C, `omega_min` the aragonite saturation below which it lays down nothing;
//!   each `null` where none exists (no light is enough, no light is too much, a soft coral).
//!   `checks` holds, in this order, `light`, `current`, `temperature`, `saturation` (stony
//!   corals only) and `food`, each `met` now or not. Temperature (`value` the tank's °C, met at
//!   or below `temp_max_c`), saturation (`value` the open water's aragonite saturation, met at
//!   or above `omega_min`) and food (`value` particles plus drifting microbes, mol C per m³, met
//!   above 0) are the tank's, with `places` null. Light and current belong to a place: `places`
//!   counts the places where a frag can stand and has light enough and not too much
//!   (`places.lit`) or current enough (`places.swept`), met when there is one; `value` is the
//!   brightest noon PAR (light) or the fastest current in m/s (current) over all the places
//!   where a frag can stand, whether or not they meet the need (0 where there is none). The
//!   light and current of a place are enough when a day there leaves the whole frag more than it
//!   burns, in its own shade, by the tank's lamp and with what the water now feeds it; too little
//!   current where a better one would do. The PAR of `value` is the largest over the fine cells
//!   the frag would take, at the brightest step of the tank's own lamp schedule (caps applied, no moonlight), through the open water
//!   as it was when the needs and places were last made; the current is the speed at its cell
//!   (front layer: its row's). `places` counts every fine cell of both layers where a frag can
//!   stand. The noon light, needs and places are made anew when the tank day, the shapes, the
//!   cell kinds or the lamp's settings have changed since; otherwise they are as last made.
//!   During a fast forward they are not made anew (only once if none were made yet): the light
//!   and current checks, `places` and the fit can lag the tank until it ends. 404 for a species
//!   the tank does not have.
//! - `GET /api/species/{name}/fit?layer=rock|front&x=X&y=Y` (public): a frag from the shop of
//!   the species near fine cell (X, Y) of the layer. `{"snapped" (the nearest fine cell of the
//!   same layer within 10 fine cells, 3 cm, along and down, where the frag can stand:
//!   `{"layer":"rock"|"front","x","y"}`, nearest by the straight distance, then the higher,
//!   then the further left; null where there is none),"cells" (the fine cells the frag takes
//!   at the snapped place, `[[x, y], ...]`, empty without a snap),"stalks" (a soft frag's
//!   stalks there, `[{"steps":[[x, y], ...],"angle"}]`, as the shapes picture gives them but
//!   with `angle` in radians),"tips" (a stony frag's tips there, `[{"x","y","dir"}]`, as the
//!   shapes picture gives them),"can_place","reason" (why it cannot stand there, or null),
//!   "par_noon" (the mean noon PAR on the frag's tissue, in its own shade, null where the frag has
//!   no shape),
//!   "par_min","par_stress","light" ("too little", "ok" or "too much"; judged as for
//!   `places`, too much where its brightest cell gets more than `par_stress`),"flow_m_s",
//!   "flow_min","flow_grow","flow" ("too little" or "ok")}`. The verdict (`can_place` to `flow`)
//!   is the snapped place's, or (X, Y)'s without a snap; `AddCoral` at the snapped place sets exactly `cells`. 404 for an unknown
//!   species or outside the tank, 400 for a missing or malformed number or layer.
//! - `GET /api/layer/{name}` (public): a layer of the tank for the overlay; `name` is `light`
//!   (µmol photons/m²/s from 400 nm: the water's, and on rock and sand what their films
//!   receive), `current` (the rock layer's water speed, m/s), `phototrophs`, `nitrifiers`
//!   (ammonia and nitrite oxidisers), `denitrifiers`, `heterotrophs` (the carbon of the strains
//!   with that ability in a sand cell, or on a rock cell's surface and in its inside, mol C),
//!   `reserve` (a colony's reserve as a share of the most it can hold) or `stress` (the mean
//!   over a colony's living patches, 0 to 1). The first six answer `{"name","w","h","unit",
//!   "lo","hi","log","cells":[...]}`: one whole number per environment cell, row-major, 255
//!   where the layer has nothing (the current in rock and sand, the microbes in open water),
//!   else 0 for `lo` to 254 for `hi`, evenly, or along the logarithm where `log` is true (the
//!   microbes: `hi` is the largest value in the tank, `lo` a ten-thousandth of it). The last
//!   two of those answer `{"name","unit","lo","hi","log","colonies":[[id, n], ...]}`, n as
//!   above, for every living colony. `animals` (the heads of every animal species in an
//!   environment cell, of all three layers, the back layer's by its place in the rock layer's
//!   coordinates) answers as the first six, never 255, evenly from `lo` 0, and adds
//!   `"species":[{"name","heads":[...]}]`: each species' heads per cell, row-major, in the
//!   order of hello's `animal_species`. 404 for any other name.
//! - `GET /api/equipment` (public): the settings the controls change, as the tank holds them
//!   now: `{"lamp":{"channels":[{"name","spectrum":[16],"max_umol"}]},"lamp_caps":[per
//!   channel],"schedule":{"points":[[second_of_day,[level per channel]],...]},
//!   "heater":{"target_c","watts"},"skimmer":{"on"},"doser":{"alk_target","ca_target",
//!   "max_eq_per_day"},"feeder":{"times_s":[...],"grams"},"changer":{"every_days",
//!   "fraction"},"pumps":[{"kind","x","y","depth","dir","rate_m3_s"}],"utc_offset_minutes","fast_forward",
//!   "schedule_default":{"points":[...]},"lamp_strength","lamp_strength_min",
//!   "lamp_strength_max","turbines":[{"x","y","depth","dir","turnover_per_h"}],"turbine_max"}`, in the units of the commands below; the lamp's strength is its
//!   photon flux at the surface at full power, the warm channel left out, in µmol/m²/s.
//! - `GET /api/advice` (public): the keeper's advice from the tank as it is now:
//!   `{"step","feeding":{"suggested_g_day","times_s","cap_g_day","groups":[{"group","count",
//!   "suggested_g_day","eaten_yesterday_g"}]},"water":{"due","suggested_fraction",
//!   "next_change_step","trend_days","readings":[{"field","now","limit","over",
//!   "trend_per_day"}]}}`: the groups `corals`, then one per animal species by its name
//!   (`times_s`: when to feed it, seconds of the day; its `feed_share` of its animals' carbon; what its animals ate the day before, of all
//!   food). The
//!   readings are nitrate, phosphate, ammonia and nitrite in mol/m³, their limits from
//!   `params/advice.toml`, the trend in mol/m³ per tank day over its last days from the
//!   measurement log (null where the log holds too little). `suggested_fraction` is null when
//!   nothing is due; `next_change_step` is null with no automatic change, and during a fast
//!   forward (whose changer is the run's). 404 without a tank.
//!   `schedule_default` is the day's programme of a new tank: the page holds the lamp by
//!   hand with a `SetSchedule` of one point, and gives this back to end it. A lamp channel's `spectrum` is its share of light in
//!   each of the 16 bands (summing to 1) and `max_umol` its photon flux at the water surface
//!   at level 1, µmol photons/m²/s; `watts` is the heater's power in W; `max_eq_per_day` the
//!   most the doser adds in a day, of either; `feeder.times_s` are seconds of the tank's
//!   local day and `feeder.grams` dry food per meal; `pumps` stand where the program put them
//!   (a key holder sets only a turbine's flow, `SetTurbine`): `kind` is "Return", "Overflow" or "Turbine", (`x`, `y`) its cell, `depth` its
//!   share of the tank's depth from the front glass, `dir` the unit vector of its jet (x along
//!   the tank, y down, z to the back) and `rate_m3_s` the water it moves (negative for the
//!   overflow, which takes out what the return brings). `turbines` are the stream turbines
//!   in the order `SetTurbine` counts them (0 the low one on the right wall, 1 the upper one on
//!   the left), each with its place, its jet's direction and its flow in tank volumes an hour;
//!   `turbine_max` the most a turbine may be set to.
//!   `fast_forward` is true while a fast forward runs: the answer then shows the equipment as
//!   the fast forward runs it (its own water change, no meals), not the key holder's
//!   settings, which come back when it ends. A client must not fill or refresh controls from
//!   an answer with `fast_forward` true (nor while the frames' mode is `FastForward`), so as
//!   not to write those rules back; it asks again once the mode is `Live`.
//! - `GET /api/history?field=F&from_day=A&to_day=B` (public): `{"field":F,"points":[[step,
//!   value],...]}` from the measurement log, one point a tank minute, days A to B inclusive,
//!   at most 60 days (400 otherwise, and for an unknown field). `field` is a dissolved
//!   field's name (`O2`, `Tan`, `Alk`, ...) or `ph`, `omega_arag`, `temp_c`, `par_surface`.
//!   More than 2000 points are thinned by picking evenly spaced points, not by averaging.
//!   The log only appends, so the rows are read in the order written; a row for a step at or
//!   below the last point kept replaces every kept point from that step on (the latest
//!   written wins), and rows above the tank's current step are left out: after a rollback, a
//!   stopped fast forward or a restart, the points are those of the timeline that holds, in
//!   step order, each step once.
//! - The public routes allow 4 questions a second per client (429 with `Retry-After: 1`
//!   above); 503 with `Retry-After: 1` when 32 questions already wait for the simulation or 2
//!   history reads are under way.
//! - Controls need `Authorization: Bearer KEY`. 401 without a key file on the server, or with
//!   a wrong or missing key; 429 with `Retry-After` while the throttle on wrong keys is
//!   closed; 413 for a body over 16 KiB; 400 for a body that is not the JSON asked for; 503
//!   with `Retry-After: 1` when the simulation's queue is full.
//! - `POST /api/command`: one `Command`, externally tagged, answered `{"step":n,"saved":b}`
//!   with the step it was applied at; its effect shows with the next step's frame. Commands
//!   that arrive together (before the same step) are saved together, once, and each is
//!   answered after that save. `saved` says exactly whether the live file was written with
//!   the command in it: true, it survives a kill; false, the live file could not be written,
//!   the command is applied and the tank runs with it, but a kill before the next good save
//!   loses it, and the next save (with the next command, at the next regular save or at
//!   shutdown) writes it. Other storage trouble (a daily copy, the log) does not make
//!   `saved` false; it shows, as does a failed live file, as the frames' `storage_error`.
//!   422 with the reason when the tank refuses it, 409 during a fast forward.
//!   The variants, with their units and limits:
//!   `{"Feed":{"grams":g}}` food now, 0 < g <= the tank's limit (a fixed amount per litre);
//!   `{"SetLampLevelCap":{"channel":i,"cap":c}}` channel index in `lamp_channels`, cap 0..1;
//!   `{"SetLampStrength":{"surface_par":p}}` the lamp's strength, 100 to 2000 µmol/m²/s at the
//!   surface at full power, every channel scaled alike;
//!   `{"SetSchedule":{"points":[[second_of_day,[level per channel]],...]}}` seconds of the
//!   tank's local day 0..86399, increasing, levels 0..1;
//!   `{"SetMoonlight":{"lunar":true,"levels":[level per channel],"start_s":s,"end_s":e}}` the
//!   lamp's moonlight: levels at full moon 0..0.2, shining between two seconds of the local
//!   day 0..86399 (the window may wrap over midnight); `lunar` false gives the full level
//!   every night;
//!   `{"SetAlkTarget":{"eq_m3":a}}` 1..5 eq/m³;
//!   `{"SetCaTarget":{"mol_m3":c}}` 8..13 mol/m³;
//!   `{"SetTempTarget":{"celsius":t}}` 18..32 °C;
//!   `{"SetFeeder":{"times_s":[s,...],"grams":g}}` at most 12 seconds of the local day,
//!   each 0..86399, g grams a meal 0..the feed limit;
//!   `{"SetSkimmer":{"on":true}}`;
//!   `{"SetWaterChanger":{"every_days":d,"fraction":f}}` d 0 (off) or 1/24..365 days,
//!   f 0..0.5 of the open water;
//!   `{"WaterChange":{"fraction":f}}` now, 0 < f <= 1;
//!   `{"SetUtcOffset":{"minutes":m}}` -720..840, the tank's local time for the lamp and
//!   feeder;
//!   `{"AddCoral":{"species":"name","form":"name","brain":"Naive","layer":"Rock","x":x,"y":y}}`
//!   a frag at fine cell (x, y) (cells of 3 mm, row 0 at the surface) of the layer `"Rock"` or
//!   `"Front"` (a frag from the shop, the shape the fit gives): the centre of a stony frag's foot, the
//!   centre of a soft frag's first stalk's foot. Refused (422) if the species
//!   or its colour form is unknown, if the frag does not fit in open water or has nothing to
//!   stand on (rock; in the front layer also the bed, or rock behind it), if it would reach
//!   the surface row or come within 2 cells of another colony, or if the tank holds as many
//!   patches as it may. `brain` `{"Stock":n}` gives the frag network n of its species' stock
//!   (best first); refused if the stock holds no such network;
//!   `{"SetTurbine":{"turbine":k,"turnover_per_h":t}}` sets stream turbine k (as `turbines`
//!   counts them in `GET /api/equipment`) to t tank volumes an hour, 0 (off) to `turbine_max`;
//!   the water is solved anew with it and takes effect within the tank hour; refused (422) for
//!   a turbine the tank has not (`there is no turbine K`);
//!   `{"WipeGlass":{}}` wipes the inside of the front glass: its film goes into the water as
//!   particles;
//!   `{"RemoveCoral":{"id":n}}` takes a colony out, living or dead;
//!   `{"CutStalk":{"id":n,"stalk":k}}` cuts stalk k (the index into the colony's stalks, in
//!   the order the shapes picture sends them) off the soft colony n; its matter leaves the
//!   tank as with `RemoveCoral`, and the last stalk takes the colony with it. Refused (422)
//!   for an unknown colony (`there is no colony N`), a colony without stalks, a stony one
//!   included (`colony N has no stalks to cut`), and an unknown stalk (`colony N has no stalk
//!   K`);
//!   `{"Disturb":{"layer":"Rock","x":x,"y":y,"radius_cells":r}}` brushes the corals of a layer
//!   within r fine cells (1..20) of (x, y): they feel the touch and lose a little tissue;
//!   `{"Presence":{"x":x,"y":y}}` says that the key holder stands before the front glass at fine cell
//!   (x, y); it holds for a minute unless told again, and is not written to disk at once
//!   (`saved` false);
//!   `{"AddAnimal":{"species":"trochus","brain":"Naive","layer":"Rock","glass":false,"x":x,"y":y}}`
//!   buys one simulated adult of a species the shop sells (hello's `sold`), standing for its
//!   `represents` real animals: it is set at the nearest fine cell within 4 fine cells of
//!   (x, y) where it can stand, a surface of the layer `"Rock"` or `"Front"`, or with
//!   `"glass":true` (front layer only) the inside of the front glass. `brain` remains on the wire
//!   for client compatibility but is ignored: the animal receives its species' starting rule dials.
//!   Refused (422) for an unknown species (`there is no
//!   animal species`), one not sold (`NAME is not sold in the shop`), `glass` outside the
//!   front layer, no place to stand in reach (`no surface ...`, `no glass ...`); never for how many
//!   animals the tank holds;
//!   `{"RemoveAnimal":{"id":n}}` takes forager n out: all it is made of leaves the tank.
//!   Refused (422) for a swarm animal (`animal N is one of a swarm ...`) and an unknown id
//!   (`there is no animal N`).
//! - `POST /api/fast-forward` `{"days":n,"feeding":f,"water":w}`: 202 `{"days":n}` as soon as
//!   it starts; frames show the progress. `feeding` (default `"livestock"`): `"livestock"` feeds
//!   each day what the livestock is suggested to eat, `"feeder"` keeps the keeper's feeder,
//!   `"none"` feeds nothing. `water` (default: the keeper's automatic change): `"changer"` the
//!   keeper's, `"due"` changes the suggested share on a day the advice is due, `"none"` none,
//!   `{"every_days","fraction"}` a schedule of its own (422 `water: …` where the changer would
//!   refuse it). The keeper's feeder and changer are restored when it ends. 400 for another
//!   value. 422 for days outside 1..3650. The newest copy when it starts is pinned
//!   (`copies/fast-forward-from`) and never pruned until the next fast forward pins another,
//!   so a rollback can undo a fast forward of any length. 409 while one runs. Stopped part way (the server shuts down), it keeps
//!   the whole days done; the unfinished day is dropped, and the note in the log names the
//!   void step range.
//! - `POST /api/rollback` `{"day":n}`: 200 `{"step":n}`, the step the tank is at now; 422
//!   when there is no loadable copy of that day. Once the rolled-back tank is saved, copies of
//!   later days are set aside in `copies/abandoned/` (no longer listed, not deleted; the
//!   previous set aside is replaced); if that save fails, they stay where they are.
//! - `GET /api/copies`: `[{"day":n,"bytes":n}]`, oldest first.

use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use reef_core::Event;
use serde::Serialize;

use super::corals::ColonyRow;
use super::frame::{Frame, Hello, Mode, Readings, StrainRow};
use super::pictures::WIRE_ORDER;

pub const PROTOCOL: u32 = 16;

/// One frame, ready to send to every viewer.
pub struct Encoded {
    pub text: String,
    /// The binary messages after the text: tag and message, in wire order.
    pub pictures: Vec<(u8, Vec<u8>)>,
}

#[derive(Serialize)]
struct HelloText<'a> {
    t: &'static str,
    #[serde(flatten)]
    hello: &'a Hello,
}

#[derive(Serialize)]
struct FrameText<'a> {
    t: &'static str,
    step: u64,
    unix_s: i64,
    mode: &'a Mode,
    readings: &'a Readings,
    strains: &'a [StrainRow],
    colonies: &'a [ColonyRow],
    lamp: &'a [f64],
    events: &'a [Event],
    polyp_colonies: &'a [(u32, u32)],
    /// The tags of the pictures that follow, in wire order.
    pictures: &'a [u8],
    light_gain: f32,
    storage_error: &'a Option<String>,
    behind_s: u64,
    utc_offset_minutes: i32,
}

pub fn encode_hello(h: &Hello) -> String {
    serde_json::to_string(&HelloText { t: "hello", hello: h }).expect("a hello always serialises")
}

pub fn encode(frame: &Frame) -> Encoded {
    let pictures: Vec<(u8, Vec<u8>)> = WIRE_ORDER
        .into_iter()
        .filter_map(|tag| frame.pictures.sent(tag).map(|b| (tag, binary(tag, frame.step, b))))
        .collect();
    let tags: Vec<u8> = pictures.iter().map(|(t, _)| *t).collect();
    Encoded { text: encode_text(frame, &tags), pictures }
}

/// The text of a frame, saying which pictures (by tag, in wire order) follow it.
pub fn encode_text(frame: &Frame, follow: &[u8]) -> String {
    let text = FrameText {
        t: "frame",
        step: frame.step,
        unix_s: frame.unix_s,
        mode: &frame.mode,
        readings: &frame.readings,
        strains: &frame.strains,
        colonies: &frame.colonies,
        lamp: &frame.lamp,
        events: &frame.events,
        polyp_colonies: &frame.polyp_colonies,
        pictures: follow,
        light_gain: frame.light_gain,
        storage_error: &frame.storage_error,
        behind_s: frame.behind_s,
        utc_offset_minutes: frame.utc_offset_minutes,
    };
    serde_json::to_string(&text).expect("a frame always serialises")
}

/// Tag, step, then the bytes compressed.
pub fn binary(tag: u8, step: u64, bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(9 + bytes.len() / 4);
    out.push(tag);
    out.extend_from_slice(&step.to_le_bytes());
    let mut z = ZlibEncoder::new(out, Compression::fast());
    z.write_all(bytes).expect("writing to memory cannot fail");
    z.finish().expect("writing to memory cannot fail")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::frame::hello;
    use reef_core::World;
    use serde_json::Value;
    use std::io::Read;

    fn world() -> World {
        crate::test_world::small(3, 0)
    }

    fn inflate(msg: &[u8], tag: u8, step: u64) -> Vec<u8> {
        assert_eq!(msg[0], tag);
        assert_eq!(u64::from_le_bytes(msg[1..9].try_into().unwrap()), step);
        let mut out = Vec::new();
        flate2::read::ZlibDecoder::new(&msg[9..]).read_to_end(&mut out).unwrap();
        out
    }

    fn close(v: &Value, x: f64) -> bool {
        let y = v.as_f64().unwrap();
        (y - x).abs() <= 1e-12 * x.abs().max(1e-300)
    }

    #[test]
    fn encode_round_trips() {
        let mut w = world();
        w.step = 4321;
        let events = vec![Event::Extinct { id: 3, step: 4320 }, Event::Command { step: 4321, text: "Feed".into() }];
        let mut f = Frame::of(&w, None, Mode::FastForward { done: 2, total: 9 }, events);
        f.storage_error = Some("disk full".into());
        f.behind_s = 4200;
        f.utc_offset_minutes = -90;
        let e = encode(&f);
        let v: Value = serde_json::from_str(&e.text).unwrap();
        assert_eq!(v["t"], "frame");
        assert_eq!(v["step"], 4321);
        assert_eq!(v["unix_s"], 43210);
        assert_eq!(v["mode"]["FastForward"]["done"], 2);
        assert_eq!(v["mode"]["FastForward"]["total"], 9);
        assert_eq!(v["storage_error"], "disk full");
        assert_eq!(v["behind_s"], 4200);
        assert_eq!(v["utc_offset_minutes"], -90);
        assert_eq!(v["light_gain"].as_f64().unwrap() as f32, f.light_gain);
        assert_eq!(v["pictures"], serde_json::json!(WIRE_ORDER));
        assert!(["films", "light"].iter().all(|k| v.get(k).is_none()));
        assert_eq!(v["events"][0]["Extinct"]["id"], 3);
        assert_eq!(v["events"][1]["Command"]["text"], "Feed");
        let r = &f.readings;
        for (name, x) in [
            ("temp_c", r.temp_c),
            ("ph", r.ph),
            ("o2", r.o2),
            ("tan", r.tan),
            ("no2", r.no2),
            ("no3", r.no3),
            ("po4", r.po4),
            ("si", r.si),
            ("alk", r.alk),
            ("ca", r.ca),
            ("mg", r.mg),
            ("salinity", r.salinity),
            ("pom_c", r.pom_c),
            ("drift_c", r.drift_c),
            ("omega_arag", r.omega_arag),
            ("moon_lit", r.moon_lit),
            ("larvae_n", r.larvae_n),
            ("corals_c", r.corals_c),
            ("animals_c", r.animals_c),
        ] {
            assert!(close(&v["readings"][name], x), "{name}: {} vs {x}", v["readings"][name]);
        }
        let strains = v["strains"].as_array().unwrap();
        assert_eq!(strains.len(), f.strains.len());
        for (j, s) in strains.iter().zip(&f.strains) {
            assert_eq!(j["id"], s.id);
            assert_eq!(j["parent"].as_u64().map(|p| p as u32), s.parent);
            assert_eq!(j["abilities"], s.abilities);
            assert_eq!(j["pigment"], format!("{:?}", s.pigment));
            assert!(close(&j["total_c"], s.total_c));
            assert_eq!(j["born_step"], s.born_step);
        }
        let lamp: Vec<f64> = v["lamp"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        assert_eq!(lamp.len(), f.lamp.len());
        assert!(lamp.iter().zip(&f.lamp).all(|(a, b)| (a - b).abs() <= 1e-12));
        assert!(v.get("light_checked").is_none());

        let tags: Vec<u8> = e.pictures.iter().map(|(t, _)| *t).collect();
        assert_eq!(tags, WIRE_ORDER.to_vec());
        for (tag, msg) in &e.pictures {
            assert_eq!(inflate(msg, *tag, 4321), **f.pictures.sent(*tag).unwrap());
        }

        // without pictures there are no binary messages
        w.step = 4322;
        let next = Frame::of(&w, Some(&f), Mode::Live, Vec::new());
        let e = encode(&next);
        let v: Value = serde_json::from_str(&e.text).unwrap();
        assert_eq!(v["mode"], "Live");
        assert_eq!(v["pictures"], serde_json::json!([]));
        assert_eq!(v["storage_error"], Value::Null);
        assert_eq!(v["behind_s"], 0);
        assert!(e.pictures.is_empty());
    }

    #[test]
    fn the_frame_text_lists_the_colonies() {
        let w = crate::test_world::corals(3);
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        let v: Value = serde_json::from_str(&encode(&f).text).unwrap();
        let rows = v["colonies"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        for (j, c) in rows.iter().zip(&f.colonies) {
            let mut keys: Vec<&str> = j.as_object().unwrap().keys().map(String::as_str).collect();
            keys.sort();
            assert_eq!(keys, ["adrift", "alive", "cells", "flow", "form", "id", "layer", "species"]);
            assert_eq!((j["id"].as_u64(), j["cells"].as_u64()), (Some(c.id as u64), Some(c.cells as u64)));
            assert_eq!((j["species"].as_u64(), j["layer"].as_u64()), (Some(c.species as u64), Some(c.layer as u64)));
            assert_eq!(j["alive"], true);
            assert_eq!(j["adrift"], Value::Null);
            assert_eq!(j["flow"].as_array().unwrap().len(), 3);
            for k in 0..3 {
                assert!((j["flow"][k].as_f64().unwrap() - c.flow[k] as f64).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn the_frame_text_names_each_polyps_colony() {
        let w = crate::test_world::with_polyp(3);
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        let v: Value = serde_json::from_str(&encode(&f).text).unwrap();
        let p = &w.animals.polyps[0];
        assert_eq!(v["polyp_colonies"], serde_json::json!([[p.id as u32, p.colony]]));
        // a tank without polyps sends an empty list
        let f = Frame::of(&crate::test_world::corals(3), None, Mode::Live, Vec::new());
        let v: Value = serde_json::from_str(&encode(&f).text).unwrap();
        assert_eq!(v["polyp_colonies"], serde_json::json!([]));
    }

    #[test]
    fn protocol_number_is_in_hello() {
        let w = world();
        let h = hello(&w, 20);
        let v: Value = serde_json::from_str(&encode_hello(&h)).unwrap();
        assert_eq!(v["t"], "hello");
        assert_eq!(v["protocol"], PROTOCOL);
        assert_eq!(v["width"], 75);
        assert_eq!(v["height"], 90);
        assert!(v.get("kinds").is_none(), "the kinds are a picture");
        assert_eq!(v["flow_full_m_s"], 1.0);
        assert_eq!(v["cfg"]["length_cells"], 75);
        assert_eq!(v["lamp_channels"][3], "white");
        assert_eq!(v["band_centres_nm"][15], 690.0);
        assert_eq!(v["max_viewers"], 20);
        assert_eq!(v["step_s"], 10);
        assert_eq!(v["steps_per_day"], 8640);
        assert_eq!(v["band_full_umol"].as_array().unwrap().len(), 16);
        assert_eq!(v["scatter"], w.params.light.scatter);
        assert_eq!(v["scatter_reach"], 0.0);
        assert_eq!(v["utc_offset_minutes"], 0);
    }

    #[test]
    fn protocol_is_16() {
        assert_eq!(PROTOCOL, 16);
        let v: Value = serde_json::from_str(&encode_hello(&hello(&world(), 20))).unwrap();
        assert_eq!(v["protocol"], 16);
        assert_eq!(v["glass_tile"], 4);
        assert_eq!(v["animal_species"][0]["name"], "tisbe");
        assert_eq!(v["animal_species"][0]["plan"], "Swarm");
    }

    #[test]
    fn hello_tells_which_animals_are_sold_and_how_many_suit_the_tank() {
        let w = world();
        let v: Value = serde_json::from_str(&encode_hello(&hello(&w, 20))).unwrap();
        let (tisbe, trochus) = (&v["animal_species"][0], &v["animal_species"][1]);
        assert_eq!((tisbe["sold"].as_bool(), tisbe["suggested"].is_null()), (Some(false), true));
        assert_eq!(tisbe["represents"], 1);
        assert_eq!((trochus["name"].as_str(), trochus["plan"].as_str()), (Some("trochus"), Some("Forager")));
        assert_eq!((trochus["sold"].as_bool(), trochus["represents"].as_u64()), (Some(true), Some(1)));
        assert_eq!(trochus["stock"], 0);
        let want = (w.cfg.gross_litres() / 30.0).round();
        assert_eq!(trochus["suggested"].as_f64(), Some(want));
    }

    #[test]
    fn hello_names_the_slabs_of_the_current() {
        let v: Value = serde_json::from_str(&encode_hello(&hello(&world(), 20))).unwrap();
        assert_eq!(v["slabs"], 8);
        let shares: Vec<f64> = v["slab_share"].as_array().unwrap().iter().map(|s| s.as_f64().unwrap()).collect();
        assert_eq!(shares.len(), 8);
        assert!((shares.iter().sum::<f64>() - 1.0).abs() < 1e-6);
        // the front layer 30 % in three, the rock layer 50 % in three, the back 20 % in two
        assert!(
            (shares[0] - 0.1).abs() < 1e-6 && (shares[3] - 0.5 / 3.0).abs() < 1e-6 && (shares[7] - 0.1).abs() < 1e-6
        );
    }

    #[test]
    fn the_run_in_mode_is_encoded() {
        let w = world();
        let mode = Mode::RunIn {
            day: 3,
            min_days: 30,
            max_days: 56,
            tan: f64::NAN,
            no2: 0.0004,
            clear_days: 2,
            need_clear_days: 5,
            failed: false,
            brown: 120.0,
            brown_peak: 300.0,
            bloom_fall: 0.5,
        };
        let v: Value = serde_json::from_str(&encode(&Frame::of(&w, None, mode, Vec::new())).text).unwrap();
        let m = &v["mode"]["RunIn"];
        assert_eq!((m["day"].as_u64(), m["min_days"].as_u64(), m["max_days"].as_u64()), (Some(3), Some(30), Some(56)));
        assert!(m["tan"].is_null(), "no number yet: {m}");
        assert_eq!(m["no2"], 0.0004);
        assert_eq!((m["clear_days"].as_u64(), m["need_clear_days"].as_u64()), (Some(2), Some(5)));
        assert_eq!(m["failed"], false);
        assert_eq!(
            (m["brown"].as_f64(), m["brown_peak"].as_f64(), m["bloom_fall"].as_f64()),
            (Some(120.0), Some(300.0), Some(0.5))
        );
    }

    #[test]
    fn hello_gives_the_species_under_their_rust_names() {
        let w = world();
        let v: Value = serde_json::from_str(&encode_hello(&hello(&w, 20))).unwrap();
        let poc = &v["species"][0];
        let def = &w.corals.species[0];
        assert_eq!(poc["name"], def.name.as_str());
        assert_eq!(poc["latin"], def.latin.as_str());
        assert_eq!(poc["plan"], "StonyBranching");
        assert_eq!(poc["host_c_m2"], def.body.host_c_m2);
        assert_eq!(poc["sym_c_m2_max"], def.body.sym_c_m2_max);
        assert_eq!(poc["forms"][1]["name"], "green");
        let p = &def.forms[0].pigments[0];
        let j = &poc["forms"][0]["pigments"][0];
        for (name, x) in [
            ("absorb_nm", p.absorb_nm),
            ("absorb_width_nm", p.absorb_width_nm),
            ("emit_nm", p.emit_nm),
            ("emit_width_nm", p.emit_width_nm),
            ("quantum_yield", p.quantum_yield),
            ("peak_m2_per_mol_c", p.peak_m2_per_mol_c),
        ] {
            assert_eq!(j[name], x, "{name}");
        }
        assert_eq!(v["species"][1]["plan"], "SoftStalked");
    }

    #[test]
    fn hello_names_the_cell_size() {
        let v: Value = serde_json::from_str(&encode_hello(&hello(&world(), 20))).unwrap();
        assert_eq!(v["cell_mm"], 6);
        // 54 cm of water in cells of that size
        assert_eq!(v["height"].as_u64().unwrap() * v["cell_mm"].as_u64().unwrap(), 540);
    }

    #[test]
    fn non_finite_numbers_arrive_as_null() {
        let mut f = Frame::of(&world(), None, Mode::Live, Vec::new());
        f.readings.ph = f64::NAN;
        f.readings.o2 = f64::INFINITY;
        let v: Value = serde_json::from_str(&encode_text(&f, &[])).unwrap();
        assert_eq!(v["pictures"], serde_json::json!([]));
        assert_eq!(v["readings"]["ph"], Value::Null);
        assert_eq!(v["readings"]["o2"], Value::Null);
    }
}
