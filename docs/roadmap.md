# reef-rs: roadmap

Date: 2026-12-08. This is the one list of work that is not done yet. It replaces the handoffs,
plans, reports and gates documents of stages 1 and 2. Work that is built is left out; how it was
built, measured and decided is in git history, and the design it follows is in the master spec,
`docs/superpowers/specs/2026-12-02-reef-rs-design.md`. Where this roadmap and the spec seem to
differ, the spec describes what is built and this file what is still to come; a real
contradiction is a fault in one of them and is fixed there.

Read `CLAUDE.md` first: build and test in release only; both normal suites together stay under
8 minutes; anything that simulates tank days is an `#[ignore]`d probe, run on demand, once.

Where things stand (2026-12-09): stages 1 and 2 are closed (release v0.2.0). Master is at save
format 12 (44cf20f: the corals' light, PR #24) and wire protocol 7, deployed on 2026-12-09
without a migration: the owner starts a new tank (the old format-11 tank is kept in
`/var/backups/reef-2026-12-09-1052-format11-tank`). Master also has with the brighter lamp (1000), films on the rock's drawn face, the run-in that
waits for the diatom bloom, and coral placement with the Front/Middle toggle. Stage 3 is being
built on the branch `stage3` and is tracked there.

Each item says what kind of work it is: **build**, **measure** (a run), **owner** (a decision
only the owner makes), **check** (look at it, by eye or in a source).

## 1. The corals' two core problems (first)

**2026-12-09, done for Pocillopora:** pull request #24 (merged, deployed) brought
photoacclimation, linear coral uptake, heat dissipation of excess light (`coral.npq_max` 0.8),
a stress that can heal while lit, and `coral.canopy_flow` (a stopgap until the flow solve,
section 11). Fed copy of the live tank at lamp 1000: Pocillopora's bleaching share 42 % → about
3 %, symbionts per host carbon level off (0.16 → 0.19), host carbon +6 % in 6 days. Lamp 500 is
no longer used (owner). The 30-day fed runs at 1000 and 1500 were left running
(`~/coral-run/npq-*.txt`): read their ends and write them here.

**Xenia, checked again 2026-12-31 with the animals of stages 3 and 4:** the water holds 0.4 to 1.4 µmol/L
phosphate now, not 0.005, so the microbes' rules need no variable phosphorus quota. Xenia grows, but slowly:
0.4 to 1.1 % of host carbon a day on top of the rock in three full half tanks. There it has light but little
current (mostly 0.04 m/s), and the oxygen its algae make cannot leave; in water moving four times that, 0.9 to
1.6 %. Details: `docs/gates-stage4.md`.

**Open: the page's light for a place is that of the brightest single cell a frag takes.** A frag against the
rock's face shades itself: places the page calls good for xenia (395 PAR) gave its tissue 47 in the mean, and it
starved there. The mean on the tissue against `par_min` is not the answer for every coral (Pocillopora grows at
such places, by its food), so the verdict wants the frag's own daily balance there: light with its own shade,
current and food (**build**).

The owner calls these the core problems. Look at them without assumptions; the candidate causes
below are untested and unranked. Report findings to the owner before changing the model. For
each cause found, say whether it is a fault, a missing piece, or a value to tune with a source.

1. **Fed corals do not grow tissue** (**build** after a cause search). With a full reserve, host
   tissue stays flat or shrinks. Copy of the live tank at day 57.6 (8 Pocillopora, 7 xenia),
   lamp 1000, fed 0.18 g a day, 10 days:

   | day 0 → 10 | Pocillopora (8) | xenia (7) |
   |---|---|---|
   | host carbon, mol C | 0.15661 → 0.15580 (−0.5 %) | 0.14822 → 0.14988 (+1.1 %) |
   | reserve, mol C | 0.00227 → 0.00976 (× 4.3) | 0.0260 → 0.0390 (× 1.5) |
   | skeleton, mol | 1.09703 → 1.12528 | — |
   | symbiont carbon, mol C | 0.02934 → 0.02637 (−10 %) | 0.010019 → 0.009855 (−1.6 %) |
   | patches at or above bleaching stress | 4.3 % → 15 % (flat from day 3) | 5.5 % → 16 % (rising) |

   The slow xenia of the 100-day check (one stalk in 100 days, its reserve doubling while its
   tissue grew 0.2 % a day) is likely the same problem.
2. **The colonies do not adapt to light** (**build** after a cause search). At the brighter lamp
   a growing share of each colony sits above the bleaching stress and keeps shedding symbionts.
   The model adapts only through symbiont density and the network's behaviour; it has no
   photoacclimation of the algae and no protective pigments.

How to measure (the corals must be fed: the tank has no animals yet, and an unfed run only shows
starving corals). Get a tank with `sudo cp /var/lib/reef/world.reef ~/tank.reef` on the
production server, then:

```
WORLD=tank.reef LAMP=1000 FEED=0.18 DAYS=10 \
  cargo test -p reef-core --release --test coral_probe -- --ignored --nocapture
```

Run first: fed at lamp 500, the fair comparison. Then 30 days fed at 500, 1000 and 1500. Adapting
and benefiting would mean: symbionts per host carbon level off lower instead of falling on;
patches at or above bleaching stress stay well under 5 % and do not rise; host carbon and skeleton
end higher than at 500.

Where in the code: `crates/reef-core/src/coral/body.rs` (light stress and shedding: `ros_k`,
`repair`, `bleach_at`, `bleach_rate`; tissue building and `host_room`; the reserve's limit
`reserve_max`), `coral/needs.rs` (`par_min`, `par_stress`), `coral/skeleton.rs`, `coral/soft.rs`,
`coral/frag.rs`, the species' values in `crates/reef-core/species/<name>/species.toml`.

Candidate causes: something missing from the simulation; something stage 3's food will resolve;
networks bred under conditions that no longer hold (old lamp, old rock, unfed); the rule that hands
built tissue to patches (no room unless the form grows); nitrogen or phosphorus at the moment of
building; the reserve's cost or limit; the stress balance against the light at the tips; missing
photoacclimation.

## 2. The next hatch of both corals

**2026-12-09, owner: run on another machine, from master once the flow solve (section 11) is
merged.** A hatch from a worktree pinned at e201790 (before heat dissipation and before the flow
solve) was run on the production server and stopped by the owner: its stocks are bred on rules
that are not shipped and must not go into `stock.bin`. What that run learned, for the machine
that runs it next:

- Reference tank: `reef new --seed 7 --out ref-seed7-new.reef`, then
  `reef run ref-seed7-new.reef --days 30 --no-feed --log runin-log --out ref-seed7-day30.reef`
  (unfed: `reef run` cannot ghost-feed a tank without corals; on 2026-12-09 it ended at ammonia
  0.02, nitrite 0.01, nitrate 0.01 µmol/L, about 24 ms a step). Then from the repository root:
  `BASE_WORLD=/path/ref-seed7-day30.reef tools/closing/hatch.sh <threads>` (it migrates the base
  tank, levels the water, then hatches both species; output in `closing-run/`, not in git; it can
  be started again after a stop).
- Times on the 2-core server: water levelled after 15 tank days; xenia 50 generations in 4 h 6
  min; Pocillopora about 8 min a generation (about 7 h). A faster machine with more threads is
  why it moves.
- Xenia's selection barely moved (best tissue +1 % over 50 generations, pulsing 0.22
  throughout): its frags hardly grow in 10 days, so the score hardly separates the networks.
  This is the phosphorus problem of section 1; expect the same until stage 3 frees phosphorus, and
  say so in the hatch log rather than reading it as a failed hatch.
- Feed is part of the hatch's side world (the script's step 1); check the hatch log's
  `tank_flow_m_s` against `tools/place-frags` as below, and with the flow solve also that the
  frags' places are not in still water.

**Done 2026-12-31:** xenia, Pocillopora and Montipora hatched with copepods as prey, the crab's nip and the
gramma's water, and compared in full tanks (`docs/gates-stage4.md`). What follows is the older plan.

**measure**, after section 1. The stocks in the program are the first full hatch of 2026-12-06,
bred before the score counted skeleton, before the 2026-12-07 rules on oxygen, water and food,
before the brighter lamp and the rock faces, and for Pocillopora's old thick branches (now 9 mm,
forking every 5 cells) and upright frags (frags now lean).

- Run with `tools/closing/hatch.sh` (it runs the water's tank until nitrate and phosphate are
  level, then hatches both species, 50 generations, 32 networks, 10 days; started again, it takes
  a stopped hatch up). Its reference tank `worlds/reference-seed7-stage2b.reef` was removed on
  2026-12-08: make a fresh reference tank first and point the script at it.
- Read `skeleton_gained` in the hatch log: it must not fall to nothing. The hatch log's
  `tank_flow_m_s` must equal the flow `tools/place-frags` prints for the species' first frag.
- Put the new stocks into `crates/reef-core/species/<name>/stock.bin` and their logs into
  `docs/hatch/<name>/`; re-pin only constants that pin a stock's behaviour.
- Compare stock against naive in the tank with places swapped in a second run (`place-frags`
  takes the stock from the tank file, so carry the tank over with the new program first).
- Look at what the first hatch left untraced: xenia's stock bred its pulsing down (0.063 seeded,
  0.020 lit); the touch reflex.

## 3. Runs on today's master

1. **The nitrifiers' rate `amm_ox.vmax` 36 has never been run** (**measure**). Run
   `gate_run_in` and `runin_probe GHOST=0.25 DAYS=30` once. Expected: the ghost-fed dose test
   passes narrowly, and `gate_run_in`, which runs the tank unfed, fails on ammonia 24 h after the
   dose.
2. **Should `gate_run_in` ghost-feed as the program's run-in does?** (**owner**)
3. **The stage gates** (**measure**): rerun all gates once on master after 1 and 2, and record the
   results. Conservation, repeatability, the run-in rise and the worst-case speed (210 ms mean)
   were last run on 2026-12-08 before `maint_photo` and vmax 36.
4. **What Pocillopora's catch does to the water's particles and drifting cells**, with a run
   without corals beside it (**measure**).
5. **A xenia colony creeping and letting a stalk go** has never been seen in a run (**measure**).

## 4. Decisions for the owner

- **The film targets are partly missed.** The sand's film shows only from day 13 (target days
  7 to 10), and on day 30 the faces do not clear: red takes over, because nothing grazes the films
  yet. Accept, or wait for stage 3's grazers.
- **The corals look pale lilac** under the blue lamp: their pigments are faint and the picture
  adapts only half way to the lamp (`ADAPTATION` 0.5 in `client/js/palette.js`). Stronger
  pigments, or pigments and fluorescence that answer to light, are a model change.
- **Rulings made while building stage 2, never put to the owner:** a piece adrift is dormant and
  attaches within two fine cells; a xenia frag has one to three stalks; xenia's spacing is measured
  straight from foot to foot; dissolved carbon uptake does not reach the design's 15 to 1 against
  particles; a colony's own plume is left out at its own cells and neighbours only; a body's
  outline uses two rules on top of blur and threshold; the motes' overflow place is the cell beside
  the top right corner of the last slab; the night's floor is about 26 of 255; the ghost of a frag
  has a fixed colour per colour form; the night lift starts below 0.3 of the full lamp
  (`NIGHT_BELOW`).
- **The keeper's app's author's calls, never ruled on:** no dose test in the browser's run-in;
  "go live anyway" after a failed run-in; an abandoned run-in is archived; the archive is never
  pruned; the shop is readable without the key; older imports are carried over without settling;
  no export during a run-in; a shop frag gets a random network of the stock; the installer checks
  the data's format first.
- **`api/copies` and `api/rollback`** are still routed beside `api/restore`, which the page uses.
  Keep or remove.
- **A rollback to a copy made before the server adopted the tank** brings automatic water changes
  back (the server does not adopt it again).
- **Nitrate builds up under feeding.** Carbon dosing, a refugium and the sand's depth as a setting
  were deferred in stage 1 and are not in the spec.
- **A separate cave share of light**, left open since stage 2 (`light.scatter_reach` is unread).
- **The static (musl) release binary is 73 % slower per step** than the normal build (8.64 against
  5.00 ms in the v0.2.0 workflow); the design allowed a tenth and a fallback to an old glibc. Build
  the fallback, or accept.
- **The overhang light**: the visual overhaul planned a stepless fade under overhangs
  (`OVERHANG_SMOOTH_CELLS`) that was never built. Look at it by eye; build or drop.

## 5. Faults

Server and keeper's app:

- A request sent while a tank is made, imported or restored can be dropped (no state is lost).
- The import directory's name is predictable (`reef-import-{pid}-{n}`, `serve/lifecycle.rs`).
- A kill between the run-in's checkpoint and `server.json` skips that day's verdict; a kill
  during an install leaves a stale `server.json`, so imports get 409.
- A second "new aquarium" right after the first archives the first.
- No viewer cap while there is no tank (not verified).
- An import that passes every check yet crashes the simulation would loop on restart; not judged.
- `install.sh` rewrites `reef.service` on every run, is not guarded against a cut-off download,
  and misreads a `noexec` `/tmp`. Its download from a release has never been tried in a clean
  place.
- `World::shift_clock` adds without a check; `migrate`'s fold of `max_tan`/`max_no2` ignores NaN.
- Store pruning can remove a just-saved lower-day copy after a rollback (partly guarded by the
  pinned copy).
- `/api/colony/{id}` answers 404 for a piece adrift.

Simulation:

- A colony meets its own plume in cells it grew into since the day's end, and a colony split off
  meets its parent's, until the next day's end. A plume's positive excess has no floor on what it
  takes from the open water. The plume's daily mean under-weights a colony present part of the day.
- Frags set side by side attack each other every day; `CoralAttacked` comes 48 times a day and its
  `lost_c` is one step's loss; `eaten_c` may mix gross and net.
- The hatchery and the placing check take a place's current as the largest of 3 × 3 cells; a patch
  in the tank meets its own cell and four neighbours.
- The settle step's mutations are unsalted (`perturb_net` in `breed.rs`); the hatchery
  re-evaluates kept survivors every generation (speed only).
- `reef info`'s needs lines use the full lamp's surface light, not the tank's lamp or the light at
  a depth.
- The plume took 152 ms on the server (18 ms on the development machine).
- Flow solve (format 13), its checks of 2026-12-09: particles settled mostly on the rock tops
  (59 %, 37 % before), and fed Pocillopora at lamp 1000 bleached 7.1 % of its patches (2.4 %
  before). Looked into on 2026-12-09 (`docs/params-changelog.md`, "the flow's two open faults"):
  jets pushed with only 57 to 67 % of their outlets' momentum, now fixed (about a third faster
  water everywhere); the "rock tops" mixed valley and cave floors with exposed tops (the probe now
  splits them); the rest follows the chosen layout: the water over the rock is calm because no jet
  crosses it and the rock is solid through the whole rock layer, and Pocillopora's patches meet
  2 to 5 cm/s against its own minimum of 6.1 cm/s. The owner chose both fixes (format 15,
  2026-12-09): a second turbine high on the left wall, 30 volumes an hour like the first and both
  set in the Care panel, and rock that narrows upward in the solve. In one solve of the closing
  run's tank, sheltered rock tops now have a median speed of 4.1 cm/s and exposed tops 6.5 cm/s
  (1.2 and 2.0 before). The share of a place's settling that stays is 0.13 and 0.01 on the tops
  and 0.37 at the rock's foot (0.62, 0.40 and 0.76 before). Every Pocillopora patch meets more
  than 5 cm/s, with a mean stress of 0.02 and none at its bleaching mark. Open: the multi-day
  settling probe and the fed coral check on the live tank after the upgrade; the drawn turbine
  waits for the owner's verdict.

Picture and page:

- The selection outline rings the whole colony when one xenia stalk is selected (`hitStalk` exists
  unused).
- `client/diag.html` speaks protocol 4 and never gets past the hello (the server is at 7).
- Xenia is drawn below its simulated brightness (stalk at about half, crown about 0.6).
- Motes are lit by the rock layer's light at any depth.
- Rebuilding the corals' shape index takes about 800 ms; a frame in which every patch's light
  changed costs 15 to 21 ms; the base picture makes garbage every frame; the page redraws in still
  water.
- The client timing test `forming_the_longest_tank_takes_under_half_a_second` fails while the
  machine is busy.
- Wheel zoom and vertical drag were never tried by hand (**check**); coral faces that get no light
  were once drawn pure black (**check** one screenshot).

## 6. Clean-ups

- Sprites: 16 of the 28 files in `crates/reef/client/sprites` are never loaded (polyp and pulse
  strips, bud, stalk pieces), and `assets/` holds about 90 images nothing uses. The sprite tools
  (`tools/generate_sprites.py`, `tools/audit_sprites.py`, `tools/check_coral_art.py`,
  `tools/sprite_art/`) still expect the deleted coral tiles and would bring them back. Cut them
  down to swatches, motes and shop pictures, or remove them; update the count in
  `serve/http.rs`'s test.
- Stale text: Pocillopora's
  `maint_host` source says "to be confirmed" (it was); xenia's `clearance` source says dissolved
  carbon uptake is not simulated (`dom_uptake` exists); `wire.rs` names protocol 6 in a comment;
  `world.rs` names `flow_stale`; the test `default_feed_share_is_three_tenths` asserts 0.02;
  `MOTE_PX_PER_M` in `palette.js` is unused.
- The `api/advice` answer and the fast-forward body are documented only in `http.rs` comments.

## 7. Open findings from stage 1

**measure** or **check**, each once, on a current tank:

- The finding gate of stage 1's last plan was never measured (films on 2.2 % of surfaces; nitrate
  breathers mostly on surfaces, not inside).
- The day's oxygen minimum falls in the light; not understood.
- Deep sand richer in oxygen than upper sand; never looked into (perhaps gone at 6 mm).
- Evolution did nothing visible (four mutants in 96 days); no second seed was ever run.
- The films' density is pinned at the grazing refuge (`graze_refuge` 50, an assumption).
- No comparison with the literature for succession (Bik et al. 2019) or the daily swing.
- The twin test (spec section 13), not carried out in stage 1 by the owner's decision.
- The coral polyps' day-and-night rhythm and withdrawal against a control (spec section 13): only
  stock against naive has been run.
- View timings, bytes a minute live and the 300-viewer soak were measured on the old container
  only.

## 8. Sources to read

- Godinot et al. 2009 (doi 10.4319/lo.2009.54.5.1627): `po4_reach` 3.0 is a fit until it is read.
- Lesser et al. 1994; Comeau et al. 2013 and Langdon and Atkinson 2005; Tremblay et al. 2012 and
  Stimson 1987; Gattuso, Allemand and Frankignoulle 1999 (the owner offered to supply them).
- PMC5548905, cited for the calcification law; Follows et al. 2007 (from memory).
- A published moon table against Meeus' mean cycle.
- In `default.toml`: `microbe.maint` (Tijhuis 1993), `cost_het` and `cost_auto` (Heijnen and van
  Dijken 1992), `cdom_slope` (Bricaud 1981), `cost_photo` (Geider and Osborne 1989), the saturated
  rate's temperature (Davison 1991), `d_mix_sand` (Boudreau 1994), and the other parameters still
  marked recalled or unverified. The diatom grows 1.05 a day in culture against the measured 1.18;
  the rest is unexplained.
- Xenia's `o2_excess_max` 0.5 and Pocillopora's seeded "polyps out at all hours" are from memory.
- The water-change advice limits in `crates/reef/params/advice.toml` rest on search summaries.
- The films' nitrate cycling (a third of the tank's nitrate a day) has no source.

## 9. Stage 3

Copepods, the trochus snail and what travels with live rock: the cast, the patch order and the
end of the stage are in the spec (section 12), the design in
`docs/superpowers/specs/2026-12-07-stage3-cast-design.md` and
`docs/superpowers/specs/2026-12-07-stage3-animal-framework-design.md`. It is built on the branch
`stage3` and tracked there. On master it waits for: the rebase onto master (master is at format 12; stage 3
becomes 13, or 14 if the flow solve of section 11 merges first: **owner** decides the order), stage 3's own checks, among them (done 2026-12-31, sections 1 and 2): **does xenia build tissue now?** (section 1:
the open water's phosphate was held near 0.005 µmol/L by the microbes; the owner expects stage 3's
organisms to free it; run the fed coral probe at lamp 1000 with the animals in and compare xenia's
host carbon and the water's phosphate with `~/coral-run/npq-1000.txt` on the production server,
or with PR #24's last comment), and then the corals hatched once more with copepods as prey and
the crab's nip in the hatchery (the touch loss returns, spec section 8). The species sheets'
checks of space, tank length and companions, and a feeding share for each kind of animal (spec
section 6.7), belong here. What animals give off (faeces, uneaten remains, the dead, the sponge's
particles) is drawn where it leaves them, by the mechanism of section 12.

Patch 3a (2026-12-11, format 24) is built: the bristle worm *Capitella* sp. lives in pools in
the rock's insides and the sand, deposit-feeds on dead material and films, and is seeded with
live rock (a hundredth of that into migrated tanks); the grazers' stand-in death is removed
everywhere. Patch 3b (2026-12-11, format 25) is built: the amphipod *Elasmopus pectenicrus*
hides in the surface pools by day and swims at night, comes with live rock (a hundredth of that into migrated
tanks, as the worms); hidden animals are let out and mate over a pool's neighbourhood, which fixes 3a's worms
that never came out; copepods and amphipods climb the front glass as the snails do
(`docs/handoff-stage3-patch3.md`). Patch 3 is done; its multi-day check is in
`docs/gates-stage3.md`.

**When predators come (patch 5): revisit the share outside.** The swarm species' share outside
(about 1 % by day, more at night by `night_emerge`) is a fixed target chosen for a tank without
predators (owner, 2026-12-11). Rough field bounds put reef night swimmers far lower (under 0.4 %
of rubble copepods, at most about 6 % of amphipods); reef hiding is driven by fish. With
predators in the tank, hiding is to follow predation instead (plan 3b, Decisions).
Next: patch 4, Aiptasia (the sessile plan; cast design, section 3). The sponge is deferred to
after stage 3 (owner, 2026-12-11); its research is kept in
`docs/tasks/2026-12-11-sessile-movement-sources.md`. Aiptasia creeps on its foot (fed about
1 cm a day, starved several times more, by light and hunger); xenia stays as built.
The design round and the cause search of patch 3's findings (runs not yet done) are in
`docs/handoff-stage3-patch4.md`.

## 10. After stage 3

As listed in the spec, section 12, in this order:

- **Stage 4:** the royal gramma (owner, 2026-12-27, in place of the ocellaris clownfish; design
  `docs/superpowers/specs/2026-12-27-stage4-royal-gramma-design.md`), learning during life; built and checked 2026-12-30 (`docs/gates-stage4.md`); its two proofs (copepods that
  live with the fish inherit more hiding, by the owner's choice of 2026-12-30 in place of surviving it better; the fish comes to the feeding spot
  before the food). The keeper at the glass (spec section 6.6) was built after it, 2026-12-30 (format 30); how a fish comes to know
  its keeper over weeks was not simulated.
- **Montipora capricornis (plating), added 2026-12-12** ahead of this order at the owner's
  request (`docs/superpowers/specs/2026-12-12-montipora-design.md`, save format 26). Its stock
  was the hatch of 2026-12-13, replaced by that of 2026-12-31; the stock-against-naive check in the
  tank is done with it (`docs/gates-stage4.md`).
- **Later patches, the rest of the cast:** eight more corals, six small animals, twelve
  hitchhikers, nine fish (spec section 12).
- **Then:** conditions under which more species breed; other tank sizes validated; resizing a
  living tank; live rock matured in one tank and reused in another; a dry-rock start with ammonia
  dosed during the run-in; the stocking calendar as a guide; pumps on a wave programme; level of
  detail when zoomed (last).
- **Realism of the corals we have**, to weigh: a broken Pocillopora branch becoming a new colony;
  xenia pulsing slower at lower pH and higher temperature (spec section 12).
- **Microbes:** sulfate reduction, sulfide oxidation, crust-forming calcification (spec 6.4).
- **Weather and sky of a real place**, far down the roadmap (spec section 12).

## 11. The tank's water flow

**build**, approved by the owner on 2026-12-09: a real fluid solve once a tank day (momentum,
turbulence, solid rock, corals as drag, the return pump at the top and a stream turbine at the
bottom), particles settling and lifting by the shear at the bed, and the current layer drawn as
arrows in three dimensions. Design `docs/superpowers/specs/2026-12-09-tank-flow-design.md`, plan
`docs/superpowers/plans/2026-12-09-tank-flow.md`, both on the branch `tank-flow` (native
execution by one agent, then one review of the branch). It takes the next free save format.

Who does what (owner, 2026-12-09): the production server's next agent builds the flow solve;
another machine runs the hatch of section 2 from master once the flow solve is merged; a third
machine builds stage 3. The flow solve and stage 3 both take a save format: whichever merges
second renumbers (13 then 14) and adds the upgrade from the other's format.

## 12. What leaves an organism is drawn where it leaves

**build**, asked by the owner on 2026-12-09. Today the motes (`client/js/motes.js`) follow the
open water's particles (`pom_c`) and drifting cells (`drift_c`) as tank-wide amounts and appear at
random open places; that stays as it is for food and microbe cells. What is missing: matter that
a visible organism gives off into the water should be drawn coming out of that organism and then
carried off by the current, so that a keeper sees a stressed coral shed.

Sources on master today (`coral/body.rs`), all booked as particles into the one open-water pool:

- **Symbionts shed** by a patch: when it bleaches (`bleach_rate` above `bleach_at`), when its
  brain expels them (`expel_max` × the expel output), and the small daily loss (`sym_loss`). Drawn
  brownish, as the strands and clouds a bleaching coral gives off. First to build.
- **Tissue lost** by a starving patch (`t.shed += starved`). Drawn pale.
- **A colony that dies:** all its tissue at once, from its cells.

Left out by the owner: microbes leaving the films (they stay the random cell motes). Not drawn:
mucus, which the model books as dissolved carbon. Already drawn as objects: pieces of xenia adrift.
A stony larva settles in the step it is released, so it never drifts.

How (to design before building): the server sends each colony's release since the last frame (by
kind, mol C, and the patches it came from: a new wire protocol version, no save-format change);
the page starts that many motes on the colony's surface cells toward open water, and they drift
by the current as other motes do. They are part of the particle motes' count, not added to it, so
the number drawn still follows `pom_c`; they keep their kind's colour until they leave the view or
are set anew. To find out first: whether a healthy coral's daily shedding is enough for one mote
at `MOTES_PER_MOL_C_M3` (if only stressed corals visibly shed, that is realistic and stays). Stage
3's animals use the same path (its framework design, section 10).
