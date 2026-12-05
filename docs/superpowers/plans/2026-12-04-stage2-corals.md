# Stage 2: Corals — Master Plan and Implementation Plan A

> **Tasks 2 to 10 are replaced by `2026-12-05-stage2-plan-a.md` after the design round. Plans B and C below are outlines against the old answers and are rewritten when they are built: (h) is H2 (no stocking age), the wire protocol for corals is 4.**

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Two corals live in the matured stage 1 tank: Pocillopora damicornis, which builds a branching skeleton from the water's calcium and carbonate, and pulsing xenia, a soft coral. Each colony is run by a small inherited network whose starter weights come from a coral hatchery. The moonlight follows the real moon.

**Architecture:** A coral is not a strain and not a porous cell. It is a colony: a list of grid cells of a new kind (`Coral` for skeleton with tissue on it, `Soft` for xenia's stalk), one network, and three stores of matter that the inventory counts (tissue with its symbionts, a carbohydrate reserve, the skeleton's calcium carbonate). Coral cells block light and flow as rock does, hold no pore water and get no slot, so the slot numbering of stage 1 never changes. Each colony stands for a bush as deep as it is wide, not for the tank's whole depth. Corals exchange matter with the open water only. The body's rates are fixed physiology; the network chooses within them. Everything that differs between species is in a species definition file, which also produces the species sheet.

**Tech Stack:** Rust, the existing crates `reef-core` and `reef`. The browser client in plain JavaScript modules. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-02-reef-rs-design.md`, sections 2, 3, 5, 6.1 to 6.5, 6.7, 7, 8, 10, 11, 12 (stage 2, "Also for stage 2's design round", the lunar cycle), 13 and 15. Sprites: `docs/superpowers/specs/2026-12-02-sprite-assets-design.md` and `docs/art/sprite-brief.md`. Records this plan follows the form of: `docs/params-changelog.md`, `docs/gates-stage1.md`.

**Stage 2 is not being built now.** The owner asked for the worked-out plan. Nothing in it has been run or measured.

## This file is a master plan

The skill's scope check applies: stage 2 holds three subsystems that each give working, testable software on their own. This file therefore contains:

- the **design round** (Task 1), in full;
- **Plan A**, in full (Tasks 2 to 10): the simulation core of corals, the lunar cycle, and the migration of the stage 1 tank. It ends with corals that can be placed by command in the migrated tank and live or die by its water;
- **Plan B**, outlined (Tasks 11 to 14): species packages, the coral hatchery, reproduction in the tank, feeding in fast forward;
- **Plan C**, outlined (Tasks 15 to 19): wire protocol 3, the view, species sheets, the key holder's stocking controls, and the last task, "gates and the stage 2 report", which is written out in full because it names the gates.

Plans B and C are outlined, not written out, for two reasons. Their interfaces depend on the owner's answers in Task 1. And they depend on numbers Plan A produces (what a coral step costs, how fast a colony grows). Each gets its own plan file when Plan A is done; the outlines here fix their scope, their files and the names they share with Plan A.

## How the work is run

- One branch. One task at a time, each through implementation, review and fixes before the next starts.
- Tasks run in parallel only where they touch different files. In Plan A that is Task 9 (lunar cycle: `light.rs`, `equipment.rs`) beside any of Tasks 5 to 8 (`coral/`), and nothing else.
- Long runs only at the end of the stage (Task 19), once. No task runs a tank day. The single exception named in this plan is the migration check in Task 10, which runs once when Plan A is complete.
- Build and test in release: `cargo test -p reef-core --release` and `cargo test -p reef --release`.

## Global Constraints

- **Tests** (`CLAUDE.md`): the two normal suites together stay under 8 minutes on the machine in use. Normal tests are unit tests on tiny worlds, a few steps at most. No normal test runs a tank day or starts the `reef` binary for more than a few steps. Multi-day runs are `#[ignore]`d, named `long_…` or `gate2_…`, and run once in Task 19.
- **Conservation is a hard rule** (spec 6.1). Carbon, nitrogen, phosphorus, oxygen and calcium are accounted for at every step. Every coral flux is a reaction with its real stoichiometry or a move from one store to another. The 1,000-step conservation test stays below 1e-12 relative drift after every task, with a colony in the world from Task 5 on.
- **Repeatable** (spec 3): the same world, seed and commands give the same bytes on 1, 3 and 4 threads after every task.
- **Chemistry and energy are laws; networks only choose within them** (spec 7). No coral network output may create or destroy matter or energy; each scales a rate the body allows.
- **No gradient-based training** anywhere. The hatchery is selection with mutation, offline.
- **Networks use the cheap activation** (`z / (1 + |z|)`, `net.rs`), never `tanh`.
- **Every parameter has value, unit and source**, in `crates/reef-core/params/default.toml` (section `[coral]`) or in a species file `crates/reef-core/species/<name>/species.toml` (same `{ value, unit, source }` form). Every new or changed value gets an entry in `docs/params-changelog.md` written before the value is used. Display constants go under "Display" there.
- **Sources are honest.** A source is one of: a citation that was read (say so, with the date); a citation marked "recalled, to be verified"; or the word "assumption". Task 1 verifies the recalled ones before the values are frozen. Nobody invents a citation.
- **Coral parameters are frozen before any coral outcome is seen** (spec 13), in the commit of Task 2. Later changes are logged with their reason.
- **File format:** `save::VERSION` becomes 4 in Task 2, with `save::UPGRADES` gaining `(3, upgrade_v3_to_v4)` and the format 3 mirror types in `crates/reef-core/src/save/v3.rs`. Tasks 3 to 10 complete format 4 without raising the number, as plan 5 did for format 3: no format 4 tank is saved or published before Task 10. After Task 10 every change of the world's shape raises the number and adds an upgrade step (`save/v4.rs`, and so on). An unknown version is refused, never misread.
- **Slots do not change.** Slots `0..n_porous` are rock surfaces and sand in row-major order, followed by the rock insides. Coral cells are never porous and never get a slot.
- **Wire protocol** stays 2 through Plan A (the server must only keep working: coral cells show as water to a protocol 2 client). It becomes 3 in Task 15.
- **Speed:** every task that adds per-cell work states its expected cost and stays inside the budget below. No optimisation beyond what the budget section names (owner: "do not optimise much").
- **The two pinned step tests** (`world.rs`: `the_step_is_unchanged_by_the_review_fixes`, `the_daytime_step_is_unchanged`) are re-pinned deliberately at the end of Tasks 3 and 9 only, which change what a world without corals does (light in caves, moonlight). In Task 2 they are changed to hash the world in its format 3 layout (`to_v3()`) and keep their constants. Tasks 2, 4 to 8 and 10 must leave the constants unchanged: a tank without corals steps exactly as before.
- **Not weather.** The lamp's programme changes only by the lunar cycle (Task 9).

## Review Focus

1. **A colony grows into something** (rock, sand, the glass, the water surface, another colony): the tip turns or stops; no cell is claimed twice, no coral cell replaces a rock or sand cell, and the books still close. → Task 6 (`a_tip_stops_at_rock_glass_and_surface`, `two_colonies_never_share_a_cell`).
2. **A colony dies or is removed while it shades and blocks:** its soft cells become water at once, its dead skeleton stays as bare `Coral` cells, light and flow are rebuilt, and all tissue and reserve are back in the water as particles to 1e-12. → Task 5 (`a_dead_colony_returns_its_tissue`), Task 8 (`a_starving_xenia_frees_its_cells`), Task 10 (`removing_a_colony_exports_it`).
3. **Corals and microbes drain the same open water in one step** (ammonia, phosphate or oxygen near zero): nothing goes below zero; corals take at most `coral.uptake_share` of any field per coral step. → Task 5 (`corals_never_overdraw_the_open_water`).
4. **A format 3 tank that is unusual:** a dead tank, a tank whose key holder changed the lamp schedule (moonlight points moved or removed), a tank saved in daylight between two light steps. The upgrade loads it, conserves every element to 1e-12, keeps a changed schedule as it is and says so. → Task 2 (`an_upgraded_dead_tank_loads`), Task 9 (`a_changed_schedule_is_kept_on_upgrade`).
5. **A fast forward followed by the clock moving back:** the moon's phase jumps back by the days run. The lamp must follow the tank's date without a panic or a negative phase, and the jump is written to the log. → Task 9 (`the_phase_follows_the_clock_backwards`).

## Speed budget

What is known (stage 1, development machine, 2 threads, to be confirmed on the owner's machine): the worst case (reference tank, 200 strains in every slot, noon) took 1451 ms per step before the insides' stride and about 1000 to 1300 ms after it, measured under load, against a limit of 500 ms. The day-82 tank with 11 strains took 134 ms per step before plan 5 added the insides. A step is 10 s of tank time, so real time needs under 10,000 ms; the limit of 500 ms is the spec's "room to spare".

Stage 2 does not repair that gate and must not make it meaningfully worse. Its own share is capped:

| Work added | When | Expected cost | Basis |
|---|---|---|---|
| Coral networks, extension, touch | every step, per patch | about 0.2 µs per patch: 4 ms at the cap of 20,000 patches | one `Net::eval` is about 200 multiply-adds; stage 1 measured 0.62 µs per strain and slot including metabolism (134 ms / (11 × 19,586)) |
| Coral body (light use, uptake, budget, calcification) | every 6th step (`COR_EVERY`), on `step % 6 == 2`, away from the insides' step | about 1.5 µs per patch on that step: 30 ms at the cap, 5 ms averaged | estimate from the microbes' budget code; to be measured in Task 5 |
| Light on coral faces | every light step, per patch | 16 bands × 5 reads: under 1 ms at the cap | as `at_surface` |
| Growth check | every 360th step | under 1 ms | a few hundred tips |
| Cache rebuild after a shape change | at most hourly | tens of ms, once | `build_cache` without the flow |
| Flow recomputed after shape changes | at most once per tank day | one step of several seconds on the reference tank (**not measured**; making the smallest tank takes "a second or two", mostly this) | Task 4 measures it and warm-starts the solver if it is over 2,000 ms |
| Moonlight keeps the lamp on at night | every light step at night | the light field is now computed at night as by day: about 0.3 ms per step averaged (estimate) | `compute_light` over 77,760 cells every 6 steps |

- **Cap:** `coral.max_patches` = 20,000 patches in a tank (author's call). A colony may not add a cell and a coral may not be stocked beyond it. A full-grown bush has about 500 to 1,500 patches.
- **Budget:** at the cap, corals add at most 25 ms to the mean step and at most 60 ms to the worst single step other than the flow step. Task 19 measures both. A task that cannot stay inside says so in its report instead of optimising on its own.
- **The hatchery** runs side worlds without microbes: about 50 patches, no slots. Expected about 10 ms per tank day and colony; a stock of 64 colonies × 30 days × 200 generations is then about one hour on six cores. Estimate only (Task 12 measures).

## File Structure

```
crates/reef-core/src/grid.rs            CellKind::Coral, CellKind::Soft; is_porous; set_open_kind; check
crates/reef-core/src/coral/mod.rs       Corals, Colony, CoralCell, Tip, Stalk; step order; inventory; shape check
crates/reef-core/src/coral/species.rs   SpeciesDef and its parts; loading and validating a species file
crates/reef-core/src/coral/body.rs      the patch's and the colony's budget: light, symbionts, feeding, upkeep
crates/reef-core/src/coral/skeleton.rs  calcification, tips, forks, claiming cells
crates/reef-core/src/coral/brain.rs     inputs, outputs, extension, touch
crates/reef-core/src/coral/soft.rs      xenia: stalks, pulsing, spreading, shrinking
crates/reef-core/species/pocillopora_damicornis/species.toml
crates/reef-core/species/pulsing_xenia/species.toml
crates/reef-core/src/params.rs, params/default.toml      section [coral]
crates/reef-core/src/reactions.rs       STORE_C, BURN_RESERVE, BUILD_TISSUE, MUCUS, DIGEST_C, DIGEST_N, DIGEST_P, CALCIFY
crates/reef-core/src/inventory.rs       elements of reserve and skeleton
crates/reef-core/src/light.rs           light in caves, at_face, moon phase, Moonlight
crates/reef-core/src/flow.rs            recompute on shape change
crates/reef-core/src/equipment.rs       Moonlight in Equipment; commands AddCoral, RemoveCoral, Disturb, SetMoonlight
crates/reef-core/src/world.rs           corals in the step, cache, inventory, check_shape, from_v3
crates/reef-core/src/save/mod.rs, save/v3.rs             VERSION 4, upgrade from 3
crates/reef-core/src/measure.rs         coral rows and events in the log
crates/reef/src/migrate.rs, main.rs     verdict notes, `reef info` lists colonies
Plan B: crates/reef/src/hatch/ (mod.rs, side_world.rs, select.rs), crates/reef-core/src/coral/breed.rs,
        crates/reef-core/species/*/stock.bin, crates/reef/src/serve/maintenance.rs
Plan C: crates/reef/src/serve/{wire,frame,inspect,http}.rs, crates/reef/client/js/{corals,sprites,fluorescence,sheets}.js,
        scene.js, colour.js, palette.js, controls.js, inspector.js, crates/reef-core/tests/gates2.rs,
        docs/gates-stage2.md, docs/stage2-report.md
```

---

# The design round

### Task 1: Design round (no code)

**Files:**
- Modify: `docs/superpowers/specs/2026-12-02-reef-rs-design.md` (sections 5, 6.2, 6.3, 6.5, 10, 12), `docs/params-changelog.md` (one entry: "stage 2 design round, decisions"), this plan (the affected tasks, where an answer differs from the recommendation).

**Interfaces:**
- Consumes: `docs/stage1-report.md` (the 6 mm comparison), the finished stage 1 runs (`worlds/reference-seed7-migrated-day96.reef`).
- Produces: one decision per question below, written into the spec with its date and "decided by the owner" or "(author's call)". Tasks 2 to 19 are written against the recommendations. Each affected task names the answers it depends on in a line "Depends on design answers"; a different answer changes exactly those tasks.

Each question lists the options, what each means for the file format, the speed and the view, and the recommendation.

**(a) Depth.**

| Option | What it is | File format | Speed | View |
|---|---|---|---|---|
| A1 | A flat slice with the three declared layers as today: front and back water are part of the one mixed pool, rock stands for the whole column. Corals alone get a depth of their own: a colony stands for a bush as deep as it is wide (`Colony::depth_m`). | Only what corals add | No change | One slice, as today |
| A2 | The three layers made real: the tank's depth is divided (for example front 0.30, rock 0.40, back 0.30), a rock cell is only as deep as the rock layer, the pool gains the water in front and behind. Front and back stay well mixed, without a flow field. | `WorldConfig` gains the division; the upgrade must shrink every rock cell's pore water and move matter and films to match | No more cells; but the fitted run-in values (`surface_rock`, `flush_rock`, nitrifier rates) rest on today's rock volume and must be re-fitted | One slice; depth shading possible |
| A3 | About 8 coarse layers, each a grid. | Every per-cell field 8 times as large (tank file from about 10 MB to about 80 MB); slots renumbered | 8 times the slots: the worst case goes from about 1.2 s to about 10 s per step, which is no longer real time; flow needs a three-dimensional method | Pictures on the wire 8 times as large; the view must composite layers |

- Sub-questions under any option: flow in the front and back layers (none: they are the pool, and faces meet it through `bl_front` as today); movement in depth (none in stage 2: nothing moves; it is decided in stage 3's design round with the animals).
- **Recommendation: A1.** Corals shading corals, the reason the spec gave for layers, works in the slice with the answer to (b). A3 cannot run in real time on what stage 1 measured. A2 is physically better (today's rock is two to three times the rock a real tank holds) but it re-opens the run-in fit the owner closed, for no gain to corals. The one thing corals do need from depth is their own extent: a colony drawn 15 cm wide must not count as a hedge 65 cm deep, or it would draw four times the calcium and alkalinity of a real bush. Hence `depth_m` per colony: its width in the slice, at least `body.depth_min_m`, at most the tank's depth. A coral cell displaces no water in the books (the error is under 1 litre per colony).

**(b) Light in caves and under overhangs.**

| Option | What it is | File format | Speed | View |
|---|---|---|---|---|
| B1 | As stage 1: water enclosed by rock gets no light; water in shadow gets `scatter × exp(−(d+1)/scatter_reach)` of its row's lit mean. Coral faces would get the front light as rock faces do. | None | None | None |
| B2 | Every water cell gets, per band, at least `scatter ×` the unshadowed light of its row (the profile that rock faces already get), since a hole seen in the slice is taken to go through front to back (spec 6.3). Coral faces get the same. | None (the light field has the same shape) | None | The light picture changes meaning in shadowed water; the view's own `rowLight` for the back pane stays |
| B3 | A separate, smaller share for caves (`light.cave_share`). | One parameter | None | As B2 |

- **Recommendation: B2.** One rule for faces and for the water beside them. Consequence for the stage 1 tank: sand under overhangs gets a little light (`scatter²`, 9% of the unshadowed row) and the open water's mean light rises slightly; films may grow where they did not. That is a rule change with a changelog entry, and the migration check in Task 10 shows its effect. Consequence for corals: a branch shaded from above still gets 30% of the open light of its depth, so coral shades coral by a factor of about 3, not to black. B3 only if the owner finds 30% too bright in caves.

**(c) "Sand in front of the rock" and what the front layer holds.**

| Option | What it is | File format | Speed | View |
|---|---|---|---|---|
| C1 | The front layer holds water only. The sand bed lit like a front face stays a rule of the picture (display, as today). | None | None | None |
| C2 | The front layer gets a simulated strip of sand along the rock's foot, with films and light. | A second list of sand slots; slots renumbered | A few thousand more slots | The strip drawn in front of the rock |
| C3 | Corals may be placed in the front layer, in front of rock. | A second grid for the front layer | More light and flow work | Compositing |

- **Recommendation: C1.** With A1 nothing is in front of anything in the simulation. C2 and C3 belong with A2 and come up again in stage 3's design round.

**(d) Depth in the picture.**

| Option | What it is |
|---|---|
| D1 | A fixed drawing order and nothing else: back pane, rock and sand, coral skeleton with tissue, polyps and xenia crowns (which reach over neighbouring cells), later animals. |
| D2 | D1 plus shading by layer (things further back drawn darker or bluer). |

- File format and speed: none for either.
- **Recommendation: D1.** With A1 there are no layers to shade by, and a painted shade would be lighting that does not come from the simulation (anti-goal). The depth cues that are true stay: the back pane seen through holes, and each coral face drawn in the light it receives.

**(e) Cell size.**

| Option | What it is | File format | Speed | View |
|---|---|---|---|---|
| E1 | 3 mm everywhere. | None | As measured | None |
| E2 | A setting of the tank (3 or 6 mm). | `CELL_M` becomes a field of `WorldConfig`; every use of the constant changes | 6 mm: a quarter of the cells | `hello` must say the cell size; the scene's "one cell is 2 × 2 art pixels" becomes 4 × 4 |
| E3 | Coarser cells for early phases (run-in at 6 mm, then refined to 3 mm). | E2 plus a step that splits every cell in four, conserving matter | Fast run-in | As E2 |

| E4 | Two grids (the owner's leaning, 2026-12-05): the environment (water, rock, sand, microbes: the slots) at 6 mm; corals and later animals on the 3 mm grid; one environment cell is 2 × 2 fine cells. | Slots are numbered on the 6 mm grid; the fine grid carries shapes (coral cells, and the rock's outline if it stays fine). Migration merges four slots into one, conserving amounts. | The slots' cost falls to about a quarter; shapes, light and flow on the fine grid stay cheap | Coral shapes stay at 2 × 2 art pixels per cell; films tint in 6 mm patches; rock's outline fine or coarse by the sub-question below |

- **E4's sub-questions:** (1) sand at 6 mm too, or sand kept fine (its oxygen gradient is resolved by the grid; the rock's is inside the cell since plan 5); (2) rock's shape fine with partly filled environment cells, or rock coarse; (3) light for a film as the mean over its fine cells, and a coral shading part of an environment cell; (4) one re-fit of the dose-test values at 6 mm.
- **Evidence so far (2026-12-05):** with 6 mm cells throughout, `gate_run_in` passes: below detection from day 6.2, run in on day 11.2, 24 h after the dose ammonia 0.08 and nitrite 0.17 µmol/L (development machine, parameters not re-fitted).
- **Numbers from `docs/stage1-report.md` (6 mm comparison, one seed, development container):** step 7.8 ms at 6 mm against 34.7 ms at 3 mm (fresh reference tank, 2 threads, idle); worst-case gate 223 ms (passes) against 895 ms (fails); six tank months of warm-up 2.8 hours against 10.6; run in on day 11.2 against 10.8; dose test after 24 h nitrite 0.17 against 0.23 µmol/L, ammonia 0.08 both; daily oxygen swing 0.0039 against 0.0032 mol/m³, pH swing 0.022 against 0.017; nitrate on day 22.5 81.7 against 104.2 µmol/L; oxygen-poor rock insides 26% against 20%. Workable, not shown equivalent; rates were not re-fitted at 6 mm.
- **The owner leans to E4; tests decide. The draft's recommendation was written before E4 existed and stands only against E2 and E3; E4 answers its objection (branches stay on the 3 mm grid).** Draft: E1 for stage 2, whatever the numbers. A Pocillopora branch is about 1 cm thick: 4 cells at 3 mm (the artist's tip is 8 art pixels, 4 cells), 2 cells at 6 mm, where a fork can no longer be drawn. If the report shows 6 mm passing the run-in gate with at least three times the speed, E3 becomes a candidate for stage 3's warm-ups; E2 alone buys nothing a coral tank can use.

**(f) How a coral occupies cells.**

| Question | Options | Recommendation |
|---|---|---|
| Skeleton | F1: a new cell kind without pore water. F2: rock-like porous cells with surface and inside, as plan 5 gave rock. | **F1** (`CellKind::Coral`). F2 would add slots whenever a colony grows, so every per-slot vector of every strain would be renumbered on each growth; and a living skeleton is sealed by tissue, so it has no films to hold. Consequence: a dead colony's skeleton stays bare and is not overgrown in stage 2 (see "Not in this plan"). |
| Tissue | T1: a surface layer on skeleton cells that touch water. T2: cells of its own. | **T1.** Each coral cell that touches water is a patch with its own tissue, symbionts, extension and stress. Cells inside a branch hold skeleton only. |
| Branches on a 3 mm grid | G1: free accretion (a new cell wherever calcification is highest). G2: tips that advance along a direction, stamp a disc of cells, and fork after a set length; the direction bends towards the brighter side. | **G2.** Tips of radius 2 cells, a fork about every 8 cells, the angle between forks about 70°; these are body parameters of the species. G1 on a grid this coarse gives needles one cell wide. A tip advances one cell when the colony's skeleton holds enough calcium carbonate for the cells the disc adds, so growth below one cell is carried in the books, not in the picture. |
| Xenia | X1: stalk cells of a kind `Soft`, claimed when the tissue's carbon affords them and freed when it no longer does; polyps are not cells. X2: xenia as a decoration on rock cells. | **X1.** Stalks 3 cells wide and up to 20 high (the artist's stalk tile is 6 art pixels wide). The polyps of a crown are listed per stalk, are drawn over water cells, count with their tissue area, and block neither light nor flow. A colony that affords more than its stalks may hold starts a new stalk on free rock nearby: that is how xenia spreads in a real tank. |
| Coral shading coral | S1: coral cells stop the direct beam as rock does (spec 6.2); with (b) a shaded face still gets the front share. S2: tissue partly translucent. | **S1.** |
| What a coral cell does to the water's volume | V1: nothing (`pool_m3` counts water and coral cells). V2: each cell displaces its colony's depth. | **V1.** |

- File format: the grid's kinds gain two values; the world gains `corals`. Speed: see the budget. View: Tasks 15 to 17.

**(g) The coral's brain, and what is plain physiology.**

| Part | Brain (network output, 0 to 1) | Physiology (fixed rule) |
|---|---|---|
| Expansion and contraction | the wanted extension of the patch | how fast tissue can extend (slow) and withdraw (fast); what extension costs; how much more light, food and damage an extended polyp gets |
| Feeding | the capture effort | clearance per area, what is caught from the open water, what is assimilated |
| Mucus | the share of the reserve's income given off | that mucus is carbohydrate, and that it sheds settled particles |
| Symbionts | the rate of expelling them | their growth, their need for nitrogen, how much they hand to the host, light stress and bleaching |
| Attack | the effort against foreign tissue in reach | the damage done and its price |
| Reproduction | whether to release larvae or bud now | maturity, what a larva costs, where it can settle |
| Pulsing (xenia) | the pulse rate | what a pulse costs and how much it thins the boundary layer |
| Growth direction | **none** | the body plan of (f) and the light |
| Growth rate | **none** | calcification from saturation state, light and the reserve |

- What a patch senses (12 inputs, the shape of the existing `Net`): light now; light averaged over a day; flow speed; food in the water; touch (a trace that fades); foreign coral tissue in reach; its own extension; symbionts per host tissue; light stress; the colony's reserve per tissue; temperature; a constant.
- **Recommendation: as the table.** Growth direction stays out of the network: a tip moves one cell in about a month, so no hatchery could select for a direction output, and it would be noise presented as behaviour. The network is the existing `Net` (12 inputs, 8 hidden, 10 outputs; 7 outputs used, 3 spare), so evaluation, mutation and the inspector are shared with the strains.
- **What disturbs a coral in a tank without animals:** the key holder's command `Disturb { x, y, radius_cells }` (a hand or tongs in the tank), and from stage 3 on animals. The gate "pull back when disturbed" uses the command.

**Two more questions the owner should answer in the same round:**

- **(h) When Pocillopora may go in.** The spec (section 12) allows hardy soft corals from week 6 to 8 and small-polyp stony corals from month 6. The migrated tank is about day 96. Options: H1 xenia at once, Pocillopora after a fast forward to day 180 (about 84 more tank days of computing before the stage's gate runs); H2 both at once, "subject to the measurements". **Recommendation: H1**, because it is the spec's own rule and the fast forward is one run.
- **(i) Where the hatchery's stock lives.** I1: in the species package inside the program (`species/<name>/stock.bin`, embedded at build time; a new stock needs a new build). I2: a file beside the world, named when the server starts. **Recommendation: I1**, which is what "a species is one package" and "one executable" say together.

**Also in this task, before any value is frozen:**

- [ ] **Step 1:** The owner answers (a) to (i). Record each answer in the spec: section 5 (cell kinds; layers; the colony's own depth), 6.2 (light in caves; coral faces; pigments absorb), 6.3 (flow recomputed at most daily), 6.5 (body, brain, what is physiology), 10 (drawing order; fluorescence), 12 (stage 2: decisions of the design round, dated).
- [ ] **Step 2:** Fill the slot in (e) from `docs/stage1-report.md`.
- [ ] **Step 3:** Open each paper marked "recalled, to be verified" in Appendix A and correct value, unit and citation in this plan. A paper that cannot be opened keeps its mark, and its value is entered as "assumption (recalled from …)". Read Cunning et al. 2017 in full and take the symbiosis model's equations and constants for Task 5 from it; read the paper behind the spec's calcification link (reference list, section 16).
- [ ] **Step 4:** Where an answer differs from the recommendation, rewrite the tasks that name that answer under "Depends on design answers" before Task 2 starts.
- [ ] **Step 5:** Commit: `Spec: stage 2 design round decided`.

---
# Plan A: the simulation core of corals (complete)

Names used throughout Plan A:

- `COR_EVERY: u64 = 6`: the coral body runs every sixth step, for 60 s at once, on the steps with `step % 6 == 2`. The networks, extension and touch run every step.
- `GROW_EVERY: u64 = 360`: shapes may change once an hour, on the steps with `step % 360 == 2`.
- `FLOW_AT: u64 = 8639`: the flow is recomputed on the step with `step % 8640 == 8639`, and only if a shape changed since the last time.
- A **patch** is a coral cell that touches water (4 neighbours). Its tissue area is `CELL_M × colony.depth_m × body.area_factor`.

### Task 2: Coral cells, species definitions, the colony record, file format 4

**Depends on design answers:** (a) A1, (f) F1, T1, X1, V1, (i) I1. With F2 this task and Tasks 3, 4, 6 change (slots for skeleton). With A2 this task gains the depth division and a different upgrade.

**Expected cost per step:** none (no coral exists yet).

**Files:**
- Create: `crates/reef-core/src/coral/mod.rs`, `coral/species.rs`, `crates/reef-core/species/pocillopora_damicornis/species.toml`, `crates/reef-core/species/pulsing_xenia/species.toml`, `crates/reef-core/src/save/v3.rs`
- Modify: `crates/reef-core/src/lib.rs`, `grid.rs:13-120` (kinds, numbering, check, `kind`), `params.rs`, `params/default.toml`, `world.rs:56-90` (struct), `world.rs:247-302` (create), `world.rs:469-504` (inventory), `world.rs:569-607` (check_shape), `save/mod.rs:13-98`, `crates/reef/src/migrate.rs:95-105`, `crates/reef/src/serve/frame.rs:302-318` (hello), `docs/params-changelog.md`

**Interfaces:**
- Produces, `grid.rs`:
  - `CellKind::Coral = 3` (skeleton, with tissue where it touches water) and `CellKind::Soft = 4` (a soft coral's stalk);
  - `CellKind::is_porous(self) -> bool` (rock and sand). `Grid::new` numbers porous cells only; `Grid::check` accepts kinds 0 to 4 and refuses 5 and above;
  - `Grid::is_water(&self, x: usize, y: usize) -> bool`;
  - `Grid::n_water()` keeps its name and now means "cells that are not rock or sand" (water, coral, soft): the open water's volume counts them (answer V1). Its doc comment says so;
  - `Grid::set_open_kind(&mut self, x: usize, y: usize, kind: CellKind)`: changes a cell between `Water`, `Coral` and `Soft`; panics with "porous cells never change" if the old or the new kind is porous.
- Produces, `coral/species.rs` (all `Serialize, Deserialize, Clone, Debug, PartialEq`):
  - `enum BodyPlan { StonyBranching, SoftStalked }`;
  - `struct SpeciesDef { name: String, latin: String, origin: String, plan: BodyPlan, forms: Vec<ColourForm>, body: Body, stony: Option<Stony>, soft: Option<Soft> }`;
  - `struct ColourForm { name: String, pigments: Vec<HostPigment> }`;
  - `struct HostPigment { absorb_nm: f64, absorb_width_nm: f64, emit_nm: f64, emit_width_nm: f64, quantum_yield: f64, peak_m2_per_mol_c: f64 }` (`quantum_yield` 0 for a pigment that does not glow);
  - `struct Body`, `struct Stony`, `struct Soft`: one `f64` field per row of Appendix A, under the names given there;
  - `SpeciesDef::from_toml(s: &str) -> Result<SpeciesDef, String>` (uses `params::strip_annotations`, made `pub(crate)`, so a value without unit or source is refused) and `SpeciesDef::validate(&self) -> Result<(), String>` (finite; shares in 0..1; whatever is divided by above 0; `stony` present exactly for `StonyBranching`, `soft` exactly for `SoftStalked`; at least one form);
  - `built_in() -> Vec<SpeciesDef>`: the two files, `include_str!`, in the order Pocillopora, xenia.
- Produces, `coral/mod.rs`:
  - `struct Corals { species: Vec<SpeciesDef>, colonies: Vec<Colony>, next_id: u32, flow_stale: bool }`;
  - `struct Colony { id: u32, species: u16, form: u8, parent: Option<u32>, born_step: u64, net: Net, cells: Vec<CoralCell>, tips: Vec<Tip>, stalks: Vec<Stalk>, depth_m: f64, reserve_c: f64, skeleton_mol: f64, alive: bool }`;
  - `struct CoralCell { x: u16, y: u16, host_c: f64, sym_c: f64, ext: f32, touch: f32, stress: f32, light_mean: f32, pulse: f32 }` (tissue in mol C; zero for a cell that touches no water);
  - `struct Tip { x: f32, y: f32, angle: f32, since_fork: f32, live: bool }` (cells; radians, 0 = straight up);
  - `struct Stalk { x: u16, base_y: u16, height: u16 }` (left cell, the row it stands on, rows);
  - `Corals::new() -> Corals` (the built-in species, no colony);
  - `Corals::elements(&self) -> Elements`: tissue as biomass (`biomass_elements`), reserve as carbohydrate (c 1, o 1), skeleton as CaCO3 (c 1, o 3, ca 1);
  - `Corals::check(&self, grid: &Grid) -> Result<(), String>`: every colony cell is `Coral` or `Soft` in the grid as its body plan says; every `Coral` or `Soft` cell of the grid belongs to exactly one colony; species and form indices exist; every amount is finite and not negative. Names the first fault.
- Produces: `World::corals: Corals` (the last saved field). `World::inventory` and `drift_since` add `corals.elements()`. `check_shape` calls `corals.check`; `check_finite` covers coral amounts and network weights.
- Produces: `Params::coral: CoralParams { max_patches: usize, uptake_share: f64, touch_fade_s: f64, light_memory_h: f64, disturb_loss: f64 }` with the values of Appendix A.
- Produces: `save::VERSION = 4`; `save::UPGRADES = &[(2, upgrade_v2_to_v3), (3, upgrade_v3_to_v4)]`. `upgrade_v2_to_v3` now writes format 3 bytes through `v3::World` (it wrote the current world before). `save/v3.rs` holds `World` and `Params` as format 3 stored them (field order of the file; every unchanged type reused), with `v3::World::check` and `v3::Params::upgrade`.
- Produces: `World::from_v3(old: v3::World) -> World`: everything as saved, `corals = Corals::new()`, `params.coral` from the defaults. `World::to_v3(&self) -> v3::World` under `#[cfg(test)]`, for a world without corals.
- Produces: `frame::hello` sends coral and soft cells as 0 (water) while the protocol is 2.

- [ ] **Step 1: Write the failing tests.**
  - In `grid.rs`:
    - `coral_cells_get_no_slot` (a 5×4 grid with rock, sand, one `Coral` and one `Soft` cell: `slot` is `None` for both; `n_porous` and `n_slots` equal those of the same grid with water there);
    - `set_open_kind_refuses_rock` (`#[should_panic(expected = "porous cells never change")]`);
    - `check_accepts_coral_kinds_and_refuses_kind_5`;
    - `rock_beside_coral_has_one_water_face_less`.
  - In `coral/species.rs`:
    - `both_built_in_species_load_and_validate` (names `pocillopora_damicornis`, `pulsing_xenia`; plans `StonyBranching`, `SoftStalked`; Pocillopora has the forms `pink` and `green`, xenia `cream`);
    - `a_species_value_without_a_source_is_refused`;
    - `a_stony_species_without_its_stony_table_is_refused`.
  - In `coral/mod.rs`:
    - `no_colonies_hold_no_matter`;
    - `check_names_a_coral_cell_without_a_colony`;
    - `check_names_a_cell_claimed_twice`.
  - In `world.rs`:
    - `a_new_world_has_both_species_and_no_colony`;
    - `the_step_without_corals_is_the_format_3_step`: the two pinned tests hash `to_v3()` and **keep their constants**. This proves a tank without corals steps exactly as before; they are not re-pinned in this task.
  - In `save/mod.rs`:
    - `a_format_3_world_is_upgraded` (bytes written with the mirror types: loads with no colony and two species; the inventory equal to 1e-12 per element; `pool`, every pore field and every strain's `pore_c` bit-equal);
    - `an_upgraded_dead_tank_loads` (no strains);
    - `format_2_still_upgrades_through_3`;
    - `format_5_is_refused`.
  - In `crates/reef/tests/migrate.rs`: `migrating_a_format_3_tank_says_so` (the notes contain "file format 3 upgraded to 4").
  - In `frame.rs`: `protocol_2_shows_coral_cells_as_water`.
- [ ] **Step 2:** Run `cargo test -p reef-core --release grid coral save world` and `cargo test -p reef --release`. Expect compile errors and failures.
- [ ] **Step 3: Implement.** Write the two species files with every value, unit and source of Appendix A as corrected in Task 1. Add `[coral]` to `default.toml`. Write the changelog entry "stage 2: coral parameters frozen" listing every value with its source class (read, recalled, assumption) before any of them is used.
- [ ] **Step 4:** Run both suites. Expect green.
- [ ] **Step 5:** Commit: `Core: coral cells, species definitions and colonies; world file format 4 with an upgrade from 3`.

### Task 3: Light in caves, on coral faces, and through the tissue's pigments

**Depends on design answers:** (b) B2, (f) S1. With B1 only the cave pass is dropped. With S2 `compute_light` must pass a share of the beam through coral cells.

**Expected cost per step:** one more pass over the water cells per light step (under 0.5 ms on the reference tank, every 6 steps) and 16 bands per patch (under 1 ms at the cap).

**Files:**
- Modify: `crates/reef-core/src/light.rs:194-287`, `coral/mod.rs`, `world.rs:635-688` (cache, `derive_light`, `pool_light`), `docs/params-changelog.md`

**Interfaces:**
- Consumes: `CellKind::Coral`, `Soft`; `HostPigment`.
- Produces: `compute_light` (same signature) gets a third pass: every water cell takes, per band, the larger of its value and `scatter ×` the unshadowed light of its row. The beam stops at every cell that is not water, coral and soft cells included (it already does).
- Produces: `LightField::at_face(&self, grid: &Grid, profile: &[[f32; N_BANDS]], x: usize, y: usize, p: &Params) -> [f32; N_BANDS]` for a coral or soft cell: zero if no neighbour is water; otherwise per band the larger of (the water cell directly above, or `scatter ×` the mean of its water neighbours) and `scatter × profile[y]`.
- Produces, `coral/mod.rs`:
  - `pigment_bands(pg: &HostPigment) -> ([f32; N_BANDS], [f32; N_BANDS])`: absorption per band in m² per mol of host carbon (a bell at `absorb_nm`, its largest band equal to `peak_m2_per_mol_c`), and the emission's share per band (a bell at `emit_nm`, summing to 1; all zero when `quantum_yield` is 0);
  - `screen(light: &[f32; N_BANDS], pigments: &[HostPigment], host_c_m2: f64) -> ([f32; N_BANDS], [f32; N_BANDS])`: the light that passes the host's pigments and the light they absorb, per band; the two add up to `light`.
- Produces: the cache holds `face_light: Vec<Vec<[f32; N_BANDS]>>` (per colony, per cell; zeros for cells that touch no water), refreshed wherever `slot_light` is. `World::face_light(&self, colony: usize) -> Vec<[f32; N_BANDS]>` computes the same from the saved light and profile, for the server.
- Produces: `World::pool_light` divides by the number of water cells, not by `n_water()`.
- The light a pigment absorbs is gone for the symbionts (Task 5 uses `screen`'s first result). What it re-emits is not put back into the simulated light: the emitted light is at most a few percent of the tank's light (see "Spec points this plan settles"). The view computes the emission from the same definition (Task 17).

- [ ] **Step 1: Write the failing tests.**
  - In `light.rs`:
    - `water_in_a_cave_gets_the_front_share` (`pocket_grid`, the cell `POCKET`: every band equals `scatter × profile[y]` to f32 precision);
    - `lit_water_is_unchanged` (an open column equals `row_profile`);
    - `a_coral_cell_casts_a_shadow` (water, a coral cell, water below: the cell below holds `scatter × profile`, not the beam);
    - `a_coral_face_is_lit_like_a_rock_face`;
    - `an_inner_coral_cell_is_dark`.
  - In `coral/mod.rs`:
    - `the_screen_conserves_photons` (passed + absorbed = light per band to 1e-6; the absorbed light is largest in the band of `absorb_nm`);
    - `emission_shares_sum_to_one_or_zero`.
  - In `world.rs`: `the_open_waters_mean_light_ignores_coral_cells`.
- [ ] **Step 2:** Run `cargo test -p reef-core --release light coral world`. Expect failures.
- [ ] **Step 3:** Implement. Changelog entry, written first: "rule change, no new parameter: water in caves and under overhangs gets the front share of its row's light", with what it does to sand under overhangs (9% of the unshadowed row where it had less).
- [ ] **Step 4:** Run both suites. Re-pin the two pinned step tests ("re-pinned in Task 3 because shadowed water is lit from the front").
- [ ] **Step 5:** Commit: `Core: light reaches caves from the front; coral faces lit; host pigments absorb`.

### Task 4: Flow follows the shapes

**Depends on design answers:** (f) F1, X1 (coral and soft cells are obstacles).

**Expected cost per step:** nothing while shapes stand. After a change: a cache rebuild at once (tens of ms) and one flow computation at the end of that tank day (seconds on the reference tank; measured in Step 1).

**Files:**
- Modify: `crates/reef-core/src/flow.rs:186-195`, `world.rs` (step, cache), `dynamics.rs:17-27` (`Event`), `measure.rs:30-37`

**Interfaces:**
- Consumes: `Corals::flow_stale`, `Grid::set_open_kind`.
- Produces: `World::shape_changed(&mut self, cells: &[(usize, usize)])`: sets `flow.speed` to 0 in cells that are no longer water, sets `corals.flow_stale`, and drops the cache so that pairs, contacts, landing sites and face lists are rebuilt on the next step. Every change of a coral cell goes through it.
- Produces: in `World::step`, after section 9: if `step % 8640 == FLOW_AT` and `corals.flow_stale`, the flow is computed anew with `compute_flow`, the flag cleared, the cache dropped, and `Event::FlowRefreshed { step }` recorded.
- Conditional (Step 1): `Flow` gains `through: Vec<f32>` and `roll: Vec<f32>` (the two solved fields) and `compute_flow_from(grid, pumps, return_flow, wave_flow, previous: Option<&Flow>) -> Flow` starts the solver from them. Format 4 is still open, so `v3.rs` gains a `Flow` mirror and no version is raised.

- [ ] **Step 1: Measure once, on demand.** Add `#[ignore] fn long_flow_of_the_reference_tank_is_timed()` in `flow.rs` (prints the milliseconds of `compute_flow` for `WorldConfig::reference(7)`); run it alone. Record the figure in the commit message. If it is above 2,000 ms, build the conditional warm start; otherwise leave it out.
- [ ] **Step 2: Write the failing tests** in `world.rs`:
  - `a_new_coral_cell_stands_still_at_once` (speed 0 in the cell on the same step; `flow_stale` set);
  - `the_flow_is_recomputed_at_the_days_end_and_once` (two shape changes in one day: the flow's bytes change only on the step `FLOW_AT`, and `FlowRefreshed` is recorded once);
  - `a_tank_without_corals_never_recomputes_its_flow`;
  - `a_reload_between_change_and_refresh_continues_exactly` (bytes equal to the unbroken run after the refresh);
  - `rock_behind_coral_exchanges_less` (the rock slot's entry in `surface_contacts` falls when its only water neighbour becomes coral).
- [ ] **Step 3:** Run `cargo test -p reef-core --release world flow`. Expect failures. Implement.
- [ ] **Step 4:** Run both suites. The pinned step tests must be unchanged.
- [ ] **Step 5:** Commit: `Core: flow recomputed at the day's end after a shape changed`.

### Task 5: The coral's books and body

**Depends on design answers:** (a) A1 (the colony's own depth), (f) T1, V1, (g) the physiology column. With A2 the patch area uses the rock layer's depth.

**Expected cost per step:** about 1.5 µs per patch on every sixth step (estimate): 30 ms on that step at the cap, 5 ms averaged. Step 6 measures it.

**Files:**
- Create: `crates/reef-core/src/coral/body.rs`
- Modify: `crates/reef-core/src/reactions.rs`, `inventory.rs`, `coral/mod.rs`, `world.rs` (step: new section between 4 and 5), `transport.rs:111-135` (the boundary layer as a function), `testutil.rs`

**Interfaces:**
- Produces, `reactions.rs`: `Reaction` gains `reserve_c: f64` and `skeleton: f64` (mol of carbohydrate carbon and of CaCO3 formed), counted by `reaction_elements`. New reactions, all in `ALL`:

  | Name | Takes | Gives | Water formed | Energy |
  |---|---|---|---|---|
  | `STORE_C` | Dic 1 | O2 1, reserve 1 | −1 | 0 (light) |
  | `BURN_RESERVE` | reserve 1, O2 1 | Dic 1 | +1 | 479 kJ (as `RESP`) |
  | `BUILD_TISSUE` | reserve 1 | biomass C 1 | 0 | 0 (its cost is `body.cost_tissue_kj`, paid by `BURN_RESERVE`) |
  | `MUCUS` | reserve 1 | DomLC 1 | 0 | 0 |
  | `DIGEST_C` | PomC 1 | reserve 1 | 0 | 0 |
  | `DIGEST_N` | PomN 1 | Tan 1, Alk 1 | 0 | 0 |
  | `DIGEST_P` | PomP 1 | Po4 1, Alk −1 | 0 | 0 |
  | `CALCIFY` | Ca 1, Dic 1, Alk 2 | skeleton 1 | −1 | 0 (its cost is `stony.cost_calc_kj`) |

  Tissue takes its nitrogen and phosphorus with the existing `N_FROM_TAN`, `N_FROM_NO3` and `P_FROM_PO4`. Tissue that is lost becomes `PomC`, `PomN`, `PomP` in the open water in biomass proportions, as `dynamics::bury` does.
- Produces: `transport::boundary_layer_m(speed_m_s: f64, p: &Params) -> f64` (the expression `surface_contacts` uses, extracted; `bl_max` for still water).
- Produces, `coral/body.rs`:
  - `struct PatchEnv { light: [f32; N_BANDS], flow_m_s: f64, conc: [f64; N_FIELDS], temp_c: f64, omega: f64, area_m2: f64 }` (`conc` and `omega` of the open water);
  - `struct ColonyOut { d_pool: [f64; N_FIELDS], d_h2o: f64, eaten_share: f64, cells: Vec<CellOut>, d_reserve: f64, d_skeleton: f64, died: Option<&'static str> }` and `struct CellOut { d_host: f64, d_sym: f64, stress: f32 }`;
  - `demand(colony: &Colony, sp: &SpeciesDef, envs: &[PatchEnv], expr: &[[f32; N_OUT]], dt_s: f64, p: &Params) -> [f64; N_FIELDS]`: the most this colony would take from each field of the open water;
  - `budget(colony: &Colony, sp: &SpeciesDef, envs: &[PatchEnv], expr: &[[f32; N_OUT]], share: &[f64; N_FIELDS], dt_s: f64, p: &Params) -> ColonyOut`.
- Produces, `coral/mod.rs`:
  - `Corals::add_frag(&mut self, grid: &mut Grid, ledger: &mut Ledger, species: usize, form: usize, net: Net, x: usize, y: usize, step: u64, p: &Params) -> Result<u32, String>`: a stony frag is a disc of `stony.branch_radius_cells` around (x, y) with one tip pointing up; a soft frag is one stalk `soft.stalk_width_cells` wide and 4 rows high with its foot at (x, y). Tissue at `body.host_c_m2` and `body.sym_c_m2`, a reserve of `body.reserve_start` per tissue carbon, a skeleton that exactly pays for its cells; all of it booked as imported;
  - `Corals::body_step(...)`, called by `World::step` when `step % COR_EVERY == 2`: `demand` for every colony in parallel, then `share[f] = min(1, coral.uptake_share × pool[f] / total demand[f])`, then `budget` for every colony in parallel, then everything applied in colony order. `eaten_share` is taken from every strain's `pool_c` alike.
  - `Colony::set_depth(&mut self, cfg: &WorldConfig, sp: &SpeciesDef)`: `depth_m` = the colony's width in the slice (cells × `CELL_M`), not below `body.depth_min_m`, not above `cfg.depth_m`.
- Until Task 7 every patch's `expr` is the naive level of each output (`brain::NAIVE`, defined here: extend 0.5, feed 0.5, attack 0, mucus 0.1, expel 0, spawn 0, pulse 0.5).

**The body's rules**, per patch and coral step (dt = 60 s). Every name is a field of `Body` (Appendix A):

1. **Exposure.** `e = ext_floor + (1 − ext_floor) × ext`.
2. **Light.** The host's pigments screen the face's light (`screen`). Of what passes, the symbionts absorb per band `1 − exp(−sym_abs[b] × sym_c / area)`, times `e`. `sym_abs` is `pigment_absorption(Pigment::Brown, p)`.
3. **Fixation** (`STORE_C`): the smallest of
   - light: `light.quantum_yield ×` absorbed photons;
   - capacity: `pmax × sym_c`, less the share `stress`;
   - oxygen leaving: `d_solute / boundary_layer_m(flow) × area × o2_excess_max` (the tissue cannot fix carbon faster than its oxygen diffuses away).
4. **Stress.** Absorbed photons beyond what fixation used raise `stress` at `ros_k`; it falls at `repair`; temperature above `temp_max` raises it at `heat_k` per kelvin. Above `bleach_at`, symbionts are shed at `bleach_rate`. The output `expel` sheds them at up to `expel_max`.
5. **Symbionts.** From the carbon fixed they pay their upkeep (`maint_sym`) and grow at up to `sym_growth_max`, as far as nitrogen and phosphorus allow (ammonia first, then nitrate at `microbe.cost_no3`; taken from the open water at no more than `d_solute / boundary_layer × area × conc` and with half-saturation `k_tan`, `k_no3`, `k_po4`) and up to `sym_c_m2_max × area`. All other fixed carbon goes to the colony's reserve.
6. **Feeding.** The patch clears `clearance × area × e ×` (output `feed`) of water of its particles and drifting microbes. `assim` of their carbon goes to the reserve (`DIGEST_C`), the nitrogen and phosphorus that come with it are released (`DIGEST_N`, `DIGEST_P`) unless tissue is being built; the rest stays in the water as particles.
7. **Costs,** paid by `BURN_RESERVE` at 479 kJ per mol: host upkeep `maint_host × host_c` (with `microbe.q10`), extension `ext_cost × e × area`, feeding `feed_cost ×` (output `feed`) `× area`.
8. **Starvation.** Upkeep the reserve cannot pay costs host tissue at `starve_rate` (to particles), as starved microbes lose biomass slowly.
9. **Mucus.** `mucus_max ×` (output `mucus`) of the carbon that reached the reserve this step leaves as `DomLC` (`MUCUS`).
10. **Tissue.** A reserve above `reserve_keep ×` the colony's tissue carbon builds host tissue on patches below `host_c_m2 × area` (`BUILD_TISSUE`, with nitrogen and phosphorus from the open water, cost `cost_tissue_kj`).
11. **Death.** A colony whose host tissue falls below `dead_below ×` what its patches would hold dies: all tissue becomes particles, the reserve `DomLC`, soft cells become water, skeleton cells stay; `Event::CoralDied`.

- [ ] **Step 1: Write the failing tests.**
  - In `reactions.rs`: the existing balance test covers the eight new reactions (they are in `ALL`); add `calcification_takes_two_alkalinity_per_calcium`.
  - In `coral/body.rs` (one patch, hand-made `PatchEnv`, no world):
    - `a_lit_patch_stores_carbon_and_gives_off_oxygen` (`d_pool[O2] > 0`, equal to `−d_pool[Dic]` less what upkeep burnt; `d_reserve > 0`);
    - `a_dark_patch_burns_its_reserve` (`d_pool[O2] < 0`, `d_pool[Dic] = −d_pool[O2]`, `d_reserve < 0`);
    - `still_water_caps_fixation` (flow 0 against 0.1 m/s under the same bright light: less carbon fixed);
    - `symbionts_grow_only_with_nitrogen` (ammonia and nitrate 0: `d_sym <= 0` and more carbon to the reserve than with nitrogen);
    - `too_much_light_raises_stress_and_sheds_symbionts`;
    - `feeding_takes_particles_and_drifting_cells`;
    - `outputs_at_zero_stop_feeding_mucus_and_expulsion`;
    - `every_budget_balances` (2,000 hashed random patches and outputs: the elements of `ColonyOut` sum to zero to 1e-12 relative).
  - In `coral/mod.rs` (`testutil::coral_world(seed)`: the small world with a naive frag of each species on rock):
    - `a_frag_brings_its_matter_through_the_ledger` (the inventory is unchanged by `add_frag`);
    - `a_colony_is_as_deep_as_it_is_wide`;
    - `corals_never_overdraw_the_open_water` (ammonia at 1e-9 mol in the pool: after a body step it is at least `(1 − uptake_share)` of that, and no field is negative);
    - `a_starved_colony_loses_tissue_slowly_then_dies`;
    - `a_dead_colony_returns_its_tissue` (inventory equal to 1e-12; its soft cells are water, its skeleton cells still `Coral`);
    - `corals_keep_the_books` (1,000 steps, drift below 1e-12);
    - `corals_are_repeatable_on_any_thread_count` (800 steps on 1, 3 and 4 threads, saved and reloaded half-way: equal bytes).
- [ ] **Step 2:** Run `cargo test -p reef-core --release coral reactions`. Expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run both suites. The pinned step tests must be unchanged.
- [ ] **Step 5:** Commit: `Core: the coral's body: light, symbionts, feeding, upkeep, with closed books`.
- [ ] **Step 6: Measure once.** `#[ignore] fn long_cost_of_a_coral_body_step()` in `coral/mod.rs` (a small world filled with frags to 2,000 patches; prints µs per patch of `body_step`). Record the figure in the plan's budget table by a follow-up commit. Above 3 µs per patch: report to the owner before Task 6.

### Task 6: Calcification and the growing skeleton

**Depends on design answers:** (f) G2, (g) growth rate and direction are physiology, (a) A1. With G1 this task's growth rule is replaced; the rate law stays.

**Expected cost per step:** the rate law is part of Task 5's body step (a few multiplications per patch). The growth check runs every 360th step over the tips: under 1 ms.

**Files:**
- Create: `crates/reef-core/src/coral/skeleton.rs`
- Modify: `coral/body.rs` (rule 12), `coral/mod.rs`, `world.rs` (step), `dynamics.rs` (`Event::CoralGrew`), `measure.rs`

**Interfaces:**
- Consumes: `CALCIFY`, `BURN_RESERVE`, `PatchEnv::omega` (from `carbonate::solve` on the open water, once per coral step), `World::shape_changed`, the cache's `face_light`.
- Produces, `coral/skeleton.rs`:
  - `calcify_rate(omega: f64, par: f64, st: &Stony) -> f64`, in mol CaCO3 per m² of tissue per day: 0 for `omega <= 1`; otherwise `calc_k × (omega − 1)^calc_n × (calc_dark + (1 − calc_dark) × par / (par + calc_light_half))`. This is the spec's G = k(Ω − 1)^n with the light-enhanced share made explicit;
  - `cell_mol(depth_m: f64, st: &Stony) -> f64` = `CELL_M² × depth_m × skel_fill × skel_density / 100.0869`: the CaCO3 one cell of the colony holds (`skel_density` in g/m³; 100.0869 g/mol);
  - `grow(colony: &mut Colony, grid: &mut Grid, face_light: &[[f32; N_BANDS]], light: &LightField, sp: &SpeciesDef, seed: u64, step: u64, room: usize) -> Vec<(usize, usize)>`: the cells claimed (at most one tip advances per call).
- Rule 12 of the body (stony species only): each patch deposits `calcify_rate × area × dt`, less where the reserve cannot pay `cost_calc_kj` per mol; `CALCIFY` on the open water (subject to `share`); `colony.skeleton_mol` rises by the same amount.
- **Growth** (`grow`, on the steps with `step % GROW_EVERY == 2`):
  1. The live tip with the brightest light at its place is tried first (ties by index).
  2. Its next place is one cell along its angle, after the angle has turned by up to `phototropism_deg` towards the brighter of two probes 3 cells away at ±45°.
  3. The cells to claim are those of the disc of `branch_radius_cells` around the next place that are water. If the disc touches rock, sand, the tank's edge, row 0 or a cell within 1 cell of another colony, the angles ±30° and ±60° are tried in that order; if none is free the tip is no longer live.
  4. The cells are claimed only if `skeleton_mol >= cell_mol(depth after the claim) × (cells after the claim)` and the tank stays within `coral.max_patches`. Otherwise nothing happens this hour.
  5. New cells start without tissue (rule 10 grows it). The tissue of a cell that no longer touches water moves to the new cell nearest to it.
  6. `since_fork` rises by 1. At `fork_every_cells × (0.7 + 0.6 × unit(hash64(seed, id, tip, step)))` the tip is replaced by two, at ± `fork_half_angle_deg`.
  7. `set_depth`, `World::shape_changed`, `Event::CoralGrew { id, step, cells }`.

- [ ] **Step 1: Write the failing tests** in `coral/skeleton.rs` and `coral/mod.rs`:
  - `calcification_follows_the_rate_law` (0 at Ω = 1 and below; at Ω = 2 in saturating light `calc_k`; with `calc_n` = 1 doubling Ω − 1 doubles it; with `calc_n` = 1.7 it grows by 2^1.7, each to 1e-12);
  - `dark_calcification_is_the_dark_share` (`par` 0: `calc_dark ×` the lit value at saturating light);
  - `calcification_moves_calcium_into_the_skeleton` (the pool loses g of Ca, g of Dic and 2 g of Alk; `skeleton_mol` gains g; inventory closed to 1e-12);
  - `no_reserve_no_skeleton`;
  - `a_tip_advances_when_the_skeleton_affords_it` (just below the cost: no cell; just above: the disc's new cells are `Coral` and belong to the colony);
  - `a_tip_forks_after_its_length`;
  - `a_tip_bends_to_the_light`;
  - `a_tip_stops_at_rock_glass_and_surface`;
  - `two_colonies_never_share_a_cell`;
  - `buried_tissue_moves_to_the_new_cell` (tissue carbon of the colony unchanged by `grow`);
  - `a_tank_at_the_patch_cap_does_not_grow`;
  - `growth_is_the_same_on_any_thread_count`.
- [ ] **Step 2:** Run `cargo test -p reef-core --release coral`. Expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run both suites. The pinned step tests must be unchanged.
- [ ] **Step 5:** Commit: `Core: calcification by saturation state; Pocillopora's branches grow and fork on the grid`.

### Task 7: The colony's brain

**Depends on design answers:** (g). A different list of inputs or outputs changes this task and Tasks 12, 15 and 18.

**Expected cost per step:** one network evaluation per patch every step: about 0.2 µs per patch, 4 ms at the cap.

**Files:**
- Create: `crates/reef-core/src/coral/brain.rs`
- Modify: `coral/mod.rs`, `coral/body.rs` (reads the patch's outputs), `world.rs` (step), `dynamics.rs:157-172` (`perturb_net` takes `&mut Net`)

**Interfaces:**
- Consumes: `Net` (12 inputs, 8 hidden, 10 outputs), `Net::eval_block`.
- Produces, `coral/brain.rs`:
  - output indices `COUT_EXTEND = 0`, `COUT_FEED = 1`, `COUT_ATTACK = 2`, `COUT_MUCUS = 3`, `COUT_EXPEL = 4`, `COUT_SPAWN = 5`, `COUT_PULSE = 6`; outputs 7 to 9 are unused;
  - `NAIVE: [f32; N_OUT]` and `naive_net() -> Net` (`Net::flat(NAIVE)`): a body without regulation, as the seed strains have;
  - `patch_inputs(cell: &CoralCell, colony: &Colony, env: &PatchEnv, food_c_m3: f64, foreign: f32) -> [f32; N_IN]`, in this order, each scaled to order one with `ln(1 + value / reference)` where a reference is given: light now (PAR, 10 µmol/m²/s); `light_mean` (100); flow (0.05 m/s); food (0.05 mol C/m³); `touch`; `foreign` (1 if tissue of another colony lies within `body.reach_cells`, else 0); `ext`; `sym_c / host_c` (0.05); `stress`; `reserve_c /` tissue carbon (0.1); `(temp_c − 25) / 5`; 1;
  - `Corals::sense(&mut self, ...) -> Vec<Vec<[f32; N_OUT]>>`, every step: the outputs of every patch; then `ext` moves towards the output `extend` by at most `dt / body.extend_s` upwards and `dt / body.retract_s` downwards; `touch` fades by `exp(−dt / coral.touch_fade_s)`; `light_mean` follows the light with the time `coral.light_memory_h`;
  - `Corals::disturb(&mut self, pool: &mut [f64; N_FIELDS], x: usize, y: usize, radius_cells: u8, p: &Params)`: every patch within the radius gets `touch = 1` and loses `coral.disturb_loss × ext` of its host and symbiont tissue to particles in the open water;
  - `World::patch_view(&self, colony_id: u32, x: usize, y: usize) -> Option<([f32; N_IN], [f32; N_OUT])>`: what that patch senses and answers now, built by the same code as the step (for the inspector).
- Produces: `dynamics::perturb_net(net: &mut Net, seed: u64, step: u64, parent_id: u64, p: &Params)`, so that Plan B mutates coral networks with the same code. Strains' mutation is unchanged in its numbers.

- [ ] **Step 1: Write the failing tests** in `coral/brain.rs` and `coral/mod.rs`:
  - `inputs_are_in_the_documented_order` (each input set alone moves exactly its index);
  - `extension_rises_slowly_and_falls_fast` (with `extend_s` 600 and `retract_s` 20: from 0 towards 1, `ext` is 0.1 after 60 s; from 1 towards 0 it is 0 after 20 s);
  - `touch_fades_with_its_time` (after `touch_fade_s`: e⁻¹ to 1e-6);
  - `a_disturbance_costs_extended_tissue` (loss proportional to `ext`; a withdrawn patch loses nothing; inventory closed);
  - `a_naive_colony_ignores_touch_and_a_wired_one_withdraws` (a network with one weight from touch to `extend` set to −8: `ext` falls below 0.1 within 3 steps of a disturbance);
  - `the_inspector_sees_what_the_step_feeds` (`patch_view` equals the inputs and outputs the step used);
  - `outputs_only_scale_what_the_body_allows` (all outputs 1: no flux of `budget` exceeds its body maximum; hashed random networks over 500 steps: drift below 1e-12);
  - `mutating_strains_is_unchanged` (a strain's mutant has the same weights as before the refactoring, for three seeds).
- [ ] **Step 2:** Run `cargo test -p reef-core --release coral dynamics`. Expect failures.
- [ ] **Step 3:** Implement. The world step calls `sense` every step and hands its result to `body_step` on coral steps.
- [ ] **Step 4:** Run both suites. The pinned step tests must be unchanged.
- [ ] **Step 5:** Commit: `Core: one network per colony, run by every patch on what it senses`.

### Task 8: Pulsing xenia

**Depends on design answers:** (f) X1, (g) pulsing. With X2 this task is replaced.

**Expected cost per step:** as other patches; a reshape check every 360th step.

**Files:**
- Create: `crates/reef-core/src/coral/soft.rs`
- Modify: `coral/body.rs` (rules 3 and 7 for soft bodies), `coral/mod.rs`, `world.rs` (step)

**Interfaces:**
- Consumes: `Stalk`, `CellKind::Soft`, `World::shape_changed`, `COUT_PULSE`.
- Produces, `coral/soft.rs`:
  - `cells_afforded(tissue_c: f64, depth_m: f64, so: &Soft) -> usize` = `tissue_c / (so.c_per_m3 × CELL_M² × depth_m)`;
  - `polyps(stalk: &Stalk, so: &Soft) -> u8` = `min(so.polyps_max, 2 + stalk.height / 2)`; each polyp adds `so.polyp_area_m2` to the tissue area of the stalk's top row;
  - `reshape(colony: &mut Colony, grid: &mut Grid, sp: &SpeciesDef, seed: u64, step: u64, room: usize) -> Vec<(usize, usize)>`: the cells claimed or freed, on the steps with `step % GROW_EVERY == 2`:
    1. If the tissue affords more than `(1 + so.grow_margin) ×` its cells: the lowest stalk below `so.stalk_max_cells` gains a row (all `stalk_width_cells` cells must be water).
    2. If every stalk is full height: a new stalk of 2 rows starts at the nearest free foot within `so.spread_cells` of an existing stalk. A free foot is `stalk_width_cells` water cells in a row, each directly above rock, none within 1 cell of another colony (ties by `hash64(seed, id, step, x)`).
    3. If the tissue affords fewer than `so.shrink_at ×` its cells: the top row of the tallest stalk becomes water; its tissue moves to the row below. A stalk of no rows is removed.
- Soft bodies in `budget`:
  - the boundary layer over a stalk's top row is `boundary_layer_m(flow) / (1 + so.pulse_gain × pulse)` (pulsing stirs the water over the crown), which raises the oxygen cap of rule 3 and the uptake limits of rule 5;
  - rule 7 gains `so.pulse_cost × pulse ×` crown area;
  - `pulse` follows the output `pulse` within one coral step;
  - no calcification; tissue is built on every cell (rule 10 with `so.c_per_m3` in place of `host_c_m2`).

- [ ] **Step 1: Write the failing tests** in `coral/soft.rs` and `coral/mod.rs`:
  - `a_well_fed_xenia_adds_a_row_and_then_a_stalk`;
  - `a_new_stalk_stands_on_rock_within_reach`;
  - `xenia_never_claims_rock_sand_or_coral`;
  - `a_starving_xenia_frees_its_cells` (the cells are water, `flow_stale` is set, tissue carbon is unchanged by `reshape`);
  - `pulsing_pays_in_still_bright_water` (flow 0.01 m/s, PAR 300: `pulse` 1 fixes more carbon net of its cost than `pulse` 0);
  - `pulsing_costs_in_the_dark` (PAR 0: `pulse` 1 leaves a smaller reserve than `pulse` 0);
  - `in_fast_water_pulsing_gains_nothing` (flow 0.3 m/s: fixation within 1%);
  - `soft_cells_block_light_and_flow_and_polyps_do_not`;
  - `xenia_keeps_the_books` (1,000 steps with growth and shrinking forced by hand: drift below 1e-12).
- [ ] **Step 2:** Run `cargo test -p reef-core --release coral`. Expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run both suites. The pinned step tests must be unchanged.
- [ ] **Step 5:** Commit: `Core: pulsing xenia: stalks that grow, spread and shrink; pulsing that stirs the water`.

### Task 9: The lunar cycle of the moonlight

**Depends on design answers:** none (owner's decision of 2026-12-04, spec section 12). May run beside Tasks 5 to 8.

**Expected cost per step:** the lamp is no longer fully off on moonlit nights, so the light field is computed at night as by day: about 0.3 ms per step averaged on the reference tank (estimate). On nights around new moon the dark skip still applies.

**Files:**
- Modify: `crates/reef-core/src/light.rs:93-158`, `equipment.rs:57-110` (struct, `sized_for`, `lamp_output`), `equipment.rs:112-251` (command, validation), `world.rs` (the three callers of `lamp_output`; `apply`; `from_v3`), `save/v3.rs` (an `Equipment` mirror), `measure.rs:110` , `crates/reef/src/serve/frame.rs` (the frame's `lamp`), `crates/reef/src/migrate.rs`, `docs/params-changelog.md`

**Interfaces:**
- Produces, `light.rs`:
  - `SYNODIC_DAYS: f64 = 29.530588861` and `NEW_MOON_UNIX_S: i64 = 947_168_374` (Meeus' mean new moon of 2000-01-06 14:19:34 UTC; read through PyMeeus on 2026-12-05, see Appendix A);
  - `moon_age_days(unix_s: i64) -> f64` (0 at new moon, below `SYNODIC_DAYS`, also for times before the epoch);
  - `moon_lit(unix_s: i64) -> f64` = `(1 − cos(2π × age / SYNODIC_DAYS)) / 2`: 0 at new moon, 1 at full moon;
  - `TankClock::unix_s(&self, step: u64) -> i64`;
  - `struct Moonlight { lunar: bool, levels: Vec<f64>, start_s: u32, end_s: u32 }`: the level of each lamp channel at full moon, and the seconds of the local day between which the moon shines (the window may wrap over midnight);
  - `default_schedule()` no longer holds moonlight: the points at 19 h and 23 h and the point at 23 h + 60 s are replaced by one point `(19 × H, zeros)`.
- Produces, `equipment.rs`:
  - `Equipment::moon: Moonlight`; `sized_for` sets `lunar: true`, `levels: [0.02, 0.02, 0.02, 0.0]` (the level the default schedule used), `start_s` 19 h, `end_s` 6 h;
  - `Equipment::lamp_levels(&self, second_of_day: u32, unix_s: i64) -> Vec<f64>`: per channel, the larger of the scheduled level and, inside the window, `moon.levels[c] × f`, with `f = moon_lit(unix_s)` if `moon.lunar` and 1 otherwise; then the cap. `Equipment::lamp_output(&self, second_of_day: u32, unix_s: i64) -> [f64; N_BANDS]` uses it;
  - `Command::SetMoonlight { lunar: bool, levels: Vec<f64>, start_s: u32, end_s: u32 }`: one level per channel, each 0 to 0.2; times below 86,400.
- Produces: `World::from_v3` gives a tank whose saved schedule equals the format 3 default the new default schedule and the default `Moonlight`. Any other schedule is kept as it is, with `Moonlight { lunar: false, levels: zeros, .. }`; `reef migrate` then notes "the lamp schedule was changed by the key holder and is kept; the lunar moonlight is off until it is set".
- Produces: the log's `chem` row gains `moon_lit`.

- [ ] **Step 1: Write the failing tests.**
  - In `light.rs`:
    - `the_moon_is_new_at_the_epoch_and_full_half_a_month_on` (`moon_lit` 0 and 1, to 1e-9);
    - `published_moons_agree` (two new and two full moons of 2026 and 2027 from a published table, looked up in Task 1 and cited in the test: within 0.02 of 0 and 1);
    - `the_phase_follows_the_clock_backwards` (a time before the epoch gives an age between 0 and `SYNODIC_DAYS`; a clock moved back 10 days gives the phase of the earlier date).
  - In `equipment.rs`:
    - `moonlight_fills_the_night_at_full_moon_and_is_gone_at_new` (02:00 local: the levels are `moon.levels` at full moon, zeros at new moon);
    - `the_day_programme_wins_where_it_is_brighter`;
    - `outside_its_window_the_moon_adds_nothing`;
    - `lunar_off_gives_the_full_level_every_night`;
    - `the_default_schedule_ends_in_darkness`;
    - `set_moonlight_is_validated` (a level of 0.3, a wrong number of levels, a time of 86,400: each refused, nothing changed).
  - In `world.rs`:
    - `a_new_moon_night_skips_the_light` (the light field stays zero and is not recomputed);
    - `a_fast_forward_and_the_clock_going_back_leave_a_sane_lamp` (`shift_clock(−10 × 86400)` then 12 steps: `check_finite` holds).
  - In `save/mod.rs`:
    - `the_default_schedule_is_replaced_on_upgrade`;
    - `a_changed_schedule_is_kept_on_upgrade` (and the upgraded tank's lamp output at 20:00 equals the format 3 tank's).
- [ ] **Step 2:** Run `cargo test -p reef-core --release light equipment world save`. Expect failures.
- [ ] **Step 3:** Implement. Changelog entry, written first: "rule change of the lamp's programme (owner's decision): the moonlight follows the moon", with the two constants, their source, and the note that the full-moon level (2% of the blue channels, about 4 µmol photons/m²/s) is that of a reef lamp's moonlight, about a thousand times a real full moon.
- [ ] **Step 4:** Run both suites. Re-pin the two pinned step tests ("re-pinned in Task 9 because the evening's moonlight follows the moon").
- [ ] **Step 5:** Commit: `Core: the moonlight follows the lunar cycle`.

### Task 10: Stocking by command, the log, and the stage 1 tank carried over

**Depends on design answers:** (g) (the disturbance command), (i) I1 (stock brains arrive in Plan B).

**Expected cost per step:** none beyond a log row per colony every 60 steps.

**Files:**
- Modify: `crates/reef-core/src/equipment.rs:112-251`, `world.rs:610-633` (`apply`), `coral/mod.rs`, `dynamics.rs` (`Event`), `measure.rs`, `crates/reef/src/main.rs:390-448` (`info`), `crates/reef/src/migrate.rs`, `crates/reef/src/serve/wire.rs` (the command list in the module docs), `crates/reef/tests/migrate.rs`, `crates/reef/tests/cli.rs`
- Create: `docs/gates-stage2.md`, `worlds/reference-seed7-stage2-dayMM.reef` (Step 6)

**Interfaces:**
- Produces, commands:
  - `Command::AddCoral { species: String, form: String, brain: BrainChoice, x: usize, y: usize }` with `enum BrainChoice { Naive, Stock(u32) }`. `Stock` is refused with "no stock yet" until Plan B;
  - `Command::RemoveCoral { id: u32 }`: tissue, reserve and skeleton are booked as exported; its cells become water;
  - `Command::Disturb { x: usize, y: usize, radius_cells: u8 }` (radius 1 to 20);
  - `CommandError::Refused(String)`.
- Produces: `Corals::can_place(&self, grid: &Grid, species: usize, x: usize, y: usize, p: &Params) -> Result<(), String>`: every cell of the frag is water; at least one touches rock; none lies within 2 cells of another colony or in row 0; the tank stays within `max_patches`.
- Produces, events: `Event::CoralAdded { id, step, species: String }`, `CoralDied { id, step, cause: String }`, `CoralRemoved { id, step }` (with `CoralGrew` and `FlowRefreshed` from Tasks 6 and 4). New variants are appended, so saved events of format 3 still read.
- Produces, the log: every 60 steps one row `{"step", "kind": "corals", "colonies": [{"id", "species", "cells", "patches", "host_c", "sym_c", "reserve_c", "skeleton_mol", "depth_m", "ext_mean", "stress_mean", "pulse_mean"}]}`.
- Produces: `reef info` lists the colonies (id, species, cells, tissue carbon, skeleton). `migrate::Readings` gains `colonies: usize`; for a format 3 input the verdict notes "no corals yet; light now reaches water in caves; the moonlight follows the moon".

- [ ] **Step 1: Write the failing tests.**
  - In `equipment.rs`: `the_new_commands_round_trip_through_json`.
  - In `world.rs`:
    - `a_frag_must_touch_rock_and_stand_in_free_water` (on sand only, inside rock, beside another colony, in row 0: each `Refused`, world bytes unchanged);
    - `an_unknown_species_or_form_is_refused`;
    - `stock_brains_are_refused_before_the_hatchery`;
    - `removing_a_colony_exports_it` (inventory constant; `ledger.exported` grows by its elements; its cells are water; `flow_stale`);
    - `a_disturb_command_reaches_the_patches`;
    - `a_frag_of_each_species_lives_a_hundred_steps` (noon, small world: both `alive`, tissue above 0.9 of the start, drift below 1e-12).
  - In `measure.rs`: `the_log_carries_a_row_per_colony`, `coral_events_are_logged_with_their_step`.
  - In `crates/reef/tests/cli.rs`: `info_lists_the_colonies` (a world file written by the test with one frag).
  - In `crates/reef/tests/migrate.rs`: `migrating_a_format_3_tank_notes_the_new_rules`.
- [ ] **Step 2:** Run both suites. Expect failures.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run both suites. The pinned step tests must be unchanged.
- [ ] **Step 5:** Commit: `Corals are stocked, removed and disturbed by command, and logged`.
- [ ] **Step 6: The migration check, once,** when Plan A is complete and the stage 1 tank exists. This is the check that the stage 1 tank survives:

  ```
  taskset -c 0,1 reef migrate worlds/reference-seed7-migrated-day96.reef --out worlds/reference-seed7-stage2-dayMM.reef --threads 2
  ```

  (14 settling days, so MM = NN + 14.) Passed means the verdict is "settled" by `migrate`'s own limits: ammonia below 3 and nitrite below 1 µmol/L over the last two days, drift at most 1e-9, at least one strain alive. Record in `docs/gates-stage2.md`, section "The stage 1 tank carried to format 4": the verdict, the notes, and before and after for ammonia, nitrite, nitrate, phosphate, pH and living strains, and the time the run took. The output file is kept: stage 2 stocks this tank. If it did not settle: record the numbers, do not tune, tell the owner.
- [ ] **Step 7:** Commit: `The stage 1 tank carried to format 4; migration recorded`.

---
# Plan B: species packages, hatchery, reproduction (outlined)

> **Replaced by `2026-12-05-stage2-plan-b.md`.** The outline below is kept as written.

Written out as its own plan file when Plan A is done and the owner has answered (g) and (i). Scope, files and shared names are fixed here.

### Task 11: Species packages and what the sheet is derived from

**Depends on design answers:** (i) I1.

- **Files:** `crates/reef-core/src/coral/species.rs`, `crates/reef-core/species/<name>/` (gains `sheet.toml`: the prose of the sheet, and `stock.bin`), `crates/reef-core/build.rs` (none today; only if `include_bytes!` of a missing stock must be tolerated).
- **Produces:** `SpeciesDef::needs(&self, p: &Params) -> Needs { par_min, par_max, flow_min, flow_max, temp_min, temp_max, omega_min, alk_min, feeds_on: Vec<String> }`, each value computed from the body parameters (for example `par_min` is the light at which a patch's fixation pays its upkeep; `omega_min` is where `calcify_rate` pays for nothing). The sheet shows these, so a sheet can never disagree with the model (spec 11). `Corals::stock(species) -> &[Net]`, read from the embedded `stock.bin` (postcard, a list of `Net`; empty until Task 12 has run).
- **Tests (unit):** the needs of both species are finite and ordered (`par_min < par_max`); raising `maint_host` raises `par_min`; a stock file with a wrong length is refused by name.
- **Cost:** none per step.

### Task 12: The coral hatchery

**Depends on design answers:** (g) (inputs and outputs), (i).

- **Files:** `crates/reef/src/hatch/mod.rs`, `hatch/side_world.rs`, `hatch/select.rs`, `crates/reef/src/main.rs` (subcommand), `docs/params-changelog.md`.
- **Produces:** `reef hatch --species <name> --generations <n> --population <n> --days <n> --seed <n> --threads <n> --out <dir>`. A side world is a small tank (`WorldConfig::small`) with rock, no microbes, water chemistry held at the reference tank's logged daily course (light, flow range, particles, ammonia, nitrate, phosphate, alkalinity, calcium, taken from the migrated tank's log), one frag, and a fixed timetable of `Disturb` commands. Fitness is the colony's tissue carbon plus reserve after `--days` (dead = 0). Each generation keeps the best quarter and refills with mutants (`dynamics::perturb_net`). The result: `stock.bin` (the 16 best networks) and `hatch-log.jsonl` (best and median fitness per generation).
- **Author's call:** fitness is survival and growth only. Day and night rhythm and withdrawal are not rewarded directly; if they appear, they appear because extension costs energy at night and a disturbance costs extended tissue. That is what makes the stage's proof a finding and not a tautology.
- **Tests (unit):** selection keeps the best and is repeatable for a seed; a side world conserves matter over 200 steps with its held chemistry booked through the ledger; the stock round-trips.
- **Long runs:** the hatchery run itself, once per species, in Task 19. Limit there: 12 hours on six cores (author's call; the spec's 24 hours is for the stage 3 warm-up).

### Task 13: Reproduction, inheritance, contact

**Depends on design answers:** (g), (f) G2 and X1.

- **Files:** `crates/reef-core/src/coral/breed.rs`, `coral/body.rs` (attack), `coral/mod.rs`, `dynamics.rs` (events).
- **Produces:**
  - Pocillopora: a colony above `stony.mature_cells` with the output `spawn` above 0.5 releases brooded larvae, each costing `stony.larva_c` of the reserve. A larva settles at once on a free rock face chosen by hash among the lit ones, as a one-disc recruit with the parent's network mutated; if `coral.max_patches` or free rock is lacking it becomes particles. The moon is an input only through the night light the patch senses; whether colonies time their release by it is a finding (Richmond and Jokiel 1984 report monthly planulation; recalled).
  - Xenia: a new stalk further than `soft.spread_cells / 2` from its parent becomes its own colony with a mutated network (fission).
  - Attack: a patch with foreign tissue within `body.reach_cells` and output `attack` above 0 damages that tissue at `body.attack_rate`, paying `body.attack_cost`; the damaged tissue becomes particles.
  - `Event::CoralSpawned { parent, child, step }`, `CoralSplit { parent, child, step }`.
- **Tests (unit):** a larva's matter comes out of the parent's reserve to 1e-12; no settlement without free lit rock; a child's network differs from its parent's in `mut_frac` of its weights; attack costs the attacker and returns the victim's tissue to the water; all of it repeatable on 1, 3, 4 threads.
- **Format:** `Colony` and the species tables gain fields: `save::VERSION` 5 with `save/v4.rs`.
- **Cost:** a check per colony per hour; attack is part of the body step.

### Task 14: Feeding matched to the corals in fast forward

- **Files:** `crates/reef/src/serve/maintenance.rs`, `crates/reef/src/migrate.rs`.
- **Produces:** `fast_forward_rules` adds to the feeder's daily amount the mean daily particle uptake of the corals over the last logged tank day (spec section 9: "feeding matched to consumption"), and doses calcium and alkalinity as live. Pocillopora may only be stocked through the server once the tank's day is at least `stony.stock_after_days` (answer (h)), unless the key holder passes `force`.
- **Tests (unit):** the rule's amount for a hand-made log; the rule is undone when the fast forward ends; the stocking age is checked.

---

# Plan C: wire, view, gates (outlined; Task 19 in full)

### Task 15: Wire protocol 3

**Depends on design answers:** (f), (g), (d).

- **Files:** `crates/reef/src/serve/wire.rs`, `frame.rs`, `inspect.rs`, `http.rs`; `crates/reef/client/js/protocol.js`; `crates/reef/client-tests/protocol.test.mjs`.
- **Produces:** `PROTOCOL = 3`.
  - `hello`: `kinds` stays rock, sand and water (it never changes while a client is connected); new `species: [{name, latin, forms: [{name, pigments}], plan}]`.
  - Picture `TAG_CORALS = 3`, sent when a multiple of 60 steps is crossed, at once after a shape change, and at once after a `Disturb`: a count, then per coral cell 9 bytes: `x: u16, y: u16, colony: u16` (index into the frame's list), `flags: u8` (bit 0 patch, bit 1 soft, bit 2 tip, bit 3 dead), `ext: u8`, `sym: u8` (symbionts against `sym_c_m2_max`, 255 = full). Per stalk: `x, base_y, height, polyps, pulse: u8`. At the cap this is under 200 kB uncompressed and changes slowly.
  - Frame text: `colonies: [{id, species, form, cells, alive}]`; `readings` gains `moon_lit`, `omega_arag`.
  - Routes: `GET /api/colony/{id}` (stores, depth, age, parent, network, mean inputs and outputs), `GET /api/cell` for a coral cell (the patch: `World::patch_view`, tissue, light), `GET /api/species`, `GET /api/species/{name}` (definition, `needs`, and per need whether this tank meets it now), `POST /api/command` takes the four new commands.
- **Tests (unit):** the picture's bytes for a hand-made colony; a protocol 2 client is refused with the existing version message; `needs` checks against a tank with low alkalinity say "not met".

### Task 16: View: skeleton, tissue, polyps, xenia

**Depends on design answers:** (d) D1, (f).

- **Files:** `crates/reef/client/js/corals.js`, `sprites.js`, `scene.js`, `palette.js`; `crates/reef/client/sprites/` (the 32 PNGs copied from `assets/sprites/` at build time by `include_dir`); `crates/reef/client-tests/corals.test.mjs`; `docs/params-changelog.md` ("Display").
- **Produces:** the artist's sprites are material, not finished pixels. Each sprite's RGB (drawn in neutral white light) is turned once into a 16-band reflectance (Smits 1999, recalled) and then lit by the cell's light through the existing converter, so a coral under blue light looks as the simulation says. Skeleton and tissue: the 16×16 base tile, repeated, on coral cells (2×2 art pixels per cell); tissue colour mixed between the form's tile and bare skeleton white by `sym` (a bleached coral is white because its symbionts are gone, not because a flag says so); the 8×8 tip sprite on live tips; the 3×3 polyp on every patch, extended or withdrawn by `ext`. Xenia: the 6×12 stalk tile, and a crown per stalk from the six 12×12 pulse frames, the frame chosen by a client clock running at `pulse` (display only, logged as such). Drawing order as D1.
- **Tests:** unit tests of the tiling, of the reflectance conversion (a white pixel reflects 1 in all bands, a sprite pixel returns its own RGB under white light to 2 of 255) and of the frame choice; one browser test (`tests/client.rs`, ignored): a world with one frag of each species shows non-background pixels at their cells.

### Task 17: View: fluorescence

**Depends on design answers:** none beyond Task 3.

- **Files:** `crates/reef/client/js/fluorescence.js`, `colour.js`, `corals.js`; `crates/reef/client-tests/fluorescence.test.mjs`.
- **Produces:** per patch, the client computes with the species' pigments exactly what Task 3 computes: the light each pigment absorbs per band; emitted photons = absorbed × `quantum_yield`, spread over the emission bell; the emitted spectrum is added to the reflected one before the converter. The artist's glow layers are masks only (where on the sprite the pigment sits). Nothing glows that the absorbed light does not pay for; under white light the glow is drowned, under blue it stands out, as in a real tank.
- **Tests:** emitted photons never exceed absorbed photons; no blue light, no green glow; the same patch is brighter in the green band under the blue channels than under the white channel at equal PAR.

### Task 18: View: species sheets, colony inspector, stocking controls

- **Files:** `crates/reef/client/js/sheets.js`, `inspector.js`, `controls.js`; client tests.
- **Produces:** a sheet per coral (name, origin, light, flow, temperature, saturation state, food, each with "met now" or "not met now" from `/api/species/{name}`; the prose from `sheet.toml`). The inspector on a coral cell shows the patch (light, extension, symbionts, stress, what the network senses and answers) and its colony (stores, age, parent, skeleton). For the key holder: stock a frag (species, form, brain from the stock, place by click; the server's `can_place` reason shown on refusal), remove a colony, disturb at a click, moonlight settings.
- **Tests:** unit tests of the sheet's rendering from a hand-made reply; one browser test: the key holder stocks a xenia frag and it appears.

### Task 19: Gates and the stage 2 report

**Depends on design answers:** (h) (when Pocillopora goes in).

**Files:**
- Create: `crates/reef-core/tests/gates2.rs`, `crates/reef/src/experiment/corals.rs`, `docs/stage2-report.md`, `experiments/stage2/`
- Modify: `docs/gates-stage2.md`, `crates/reef/src/experiment/mod.rs`, `docs/handoff-server.md`

**Interfaces:**
- Consumes: `worlds/reference-seed7-stage2-dayMM.reef` (Task 10), the stocks (Task 12), every command.
- Produces: the stocked reference tank `worlds/reference-seed7-corals-dayXX.reef`; the gates' records; the report.

Every gate is `#[ignore]`d, run once, on two pinned cores unless said otherwise, and recorded in `docs/gates-stage2.md` in the form of `docs/gates-stage1.md` (command, numbers, limit, verdict, date, machine). A failed gate is recorded and reported; nothing is tuned to pass (spec 13).

| Gate | Measurement | Limit | From |
|---|---|---|---|
| `gate2_conservation_30_days` | The stocked tank, 30 tank days with growth, a death (one colony removed from light by hand), a removal and feeding: largest relative drift of C, N, P, O, Ca | at most 1e-9 | spec 13 |
| `gate2_repeatable` | 5 tank days from the stocked tank on 1 and on 6 threads, with at least one growth event and one flow refresh in the run: the two world files | byte-identical | spec 13 |
| `gate2_speed_worst_case` | As stage 1's worst case (200 strains in every slot, noon) plus corals at `max_patches`, 2 threads: mean ms per step over 600 steps; the coral share measured as the difference to the same tank without corals; the worst single step outside the flow step | mean at most 500 ms (spec). Coral share at most 25 ms mean and 60 ms worst (this plan). Both figures and the base without corals are reported; if the base alone is over 500 ms the gate is recorded as failed "on the stage 1 base" with the coral share stated | spec 13; budget |
| `gate2_flow_refresh` | The one step that recomputes the flow, reference tank | reported; at most 10,000 ms (one step may not fall behind real time) | this plan |
| `gate2_hatchery` | Wall time of `reef hatch` for each species on six cores | at most 12 hours each | author's call |
| `gate2_run_in` | Stage 1's run-in gate, rerun on format 4 from a fresh tank without corals | ammonia below 3 and nitrite below 1 µmol/L within 8 weeks, and the dose test, as stage 1 | spec 13 |
| Migration | Task 10 Step 6 | verdict "settled" | owner's rule (migration is settled behaviour) |
| `gate2_networks_earn_their_keep` | See below | See below | spec 13 |

**Networks earn their keep** (spec 13: "coral polyps follow a day and night rhythm and pull back when disturbed", against a control). `reef experiment corals`:

- 5 copies of the stocked tank with seeds 1 to 5. In each, per species, three frags of equal size at places of equal light and flow (mirrored positions): **evolved** (the stock's best network), **flat** (a network without hidden weights whose outputs equal the evolved colony's own 30-day mean outputs: same average behaviour, no regulation), **shuffled** (the evolved weights permuted within each layer by a fixed seed).
- 30 tank days. A `Disturb` of radius 3 at each colony's centre at 11:00 and 23:00 on days 5, 10, 15, 20, 25.
- Measured from the log (extension logged per colony every step for 40 minutes after each disturbance, otherwise every 60 steps):
  1. **Rhythm:** the evolved colony's mean extension (xenia: mean pulse) by day and by night differ by at least 0.2 on at least 25 of 30 days, in at least 4 of 5 copies. The direction is reported, not prescribed (Pocillopora is expected to extend at night, xenia to pulse by day).
  2. **Withdrawal:** the mean extension of the touched patches falls by at least 50% within 60 s and is back to at least 80% of its value before within 30 minutes, in at least 8 of 10 disturbances, in at least 4 of 5 copies.
  3. **Against the controls:** the evolved colony ends with more tissue carbon plus reserve than both the flat and the shuffled colony, in at least 4 of 5 copies.
- The thresholds 0.2, 50%, 60 s, 80%, 30 minutes and "4 of 5" are author's calls: the spec names the behaviour and the control, not the numbers. They are fixed here, before any coral has run. If (1) and (2) pass and (3) fails, the finding is "the behaviour exists and does not pay under these conditions", and it is reported as such.

**Findings, reported whatever they show** (`docs/stage2-report.md`):

- Pocillopora's linear extension in mm per year and calcification in mmol/m²/h at the tank's saturation state, against the literature ranges of Appendix A;
- the tank's daily oxygen and pH swing, alkalinity and calcium use per day, with and without corals, and whether the doser keeps up;
- ammonia, nitrate and phosphate before and after stocking; whether films or corals win the nutrients; the high phosphate of the stage 1 tank and what the corals did with it;
- symbiont density over time; any bleaching and its cause;
- xenia's spread (stalks per month) and whether it had to be cut back;
- whether Pocillopora released larvae, and at which phase of the moon;
- whether the microbes' networks changed after stocking (stage 1 found evolution idle);
- the speed figures of every gate on the owner's machine.

- [ ] **Step 1:** Write `gates2.rs` and the experiment (no run). Unit tests for the experiment's bookkeeping only (the flat network reproduces given mean outputs; mirrored places have equal light to 5%).
- [ ] **Step 2:** Run both normal suites. Expect green and under 8 minutes.
- [ ] **Step 3:** Commit: `Stage 2 gates and the coral experiment, not yet run`.
- [ ] **Step 4:** Run the hatchery for both species, once. Rebuild with the stocks. Record `gate2_hatchery`.
- [ ] **Step 5:** Stock the migrated tank by the answer to (h): xenia; fast forward to day 180; Pocillopora. Save `worlds/reference-seed7-corals-dayXX.reef`.
- [ ] **Step 6:** Run each gate once, in the table's order, one at a time: `taskset -c 0,1 cargo test -p reef-core --release --test gates2 -- --ignored <name> --nocapture`. Record each.
- [ ] **Step 7:** Run `reef experiment corals --out experiments/stage2/` once. Record.
- [ ] **Step 8:** Run the long tests and the browser tests once: `cargo test -p reef-core --release -- --ignored long_`; `cargo test -p reef --release -- --ignored`.
- [ ] **Step 9:** Write `docs/stage2-report.md`: every gate with its numbers, every finding above, every deviation from this plan, and the open points for stage 3's design round (depth A2, cell size E3, movement in depth). Update `docs/handoff-server.md`.
- [ ] **Step 10:** Commit: `Stage 2: gates run, report written`.

---

## Risks

- **Phosphate is high in the stage 1 tank.** Real Pocillopora calcifies worse and browns at high phosphate. The model has no phosphate inhibition (see "Not in this plan"), so the simulated coral will do better than a real one in this water. The report must say so beside the growth figure.
- **Evolution was idle in stage 1.** The microbes' networks did not change measurably. Coral networks come from the hatchery, not from the tank, so stage 2's proof does not depend on it; but it warns that selection in this model can be weak. If the hatchery's fitness does not rise over generations, the stock is no better than naive and gate 3 of the proof fails honestly.
- **The hatchery's water is not the tank's water.** A stock raised on a held chemistry may do badly among living films. The side world takes its chemistry from the migrated tank's log to keep the gap small.
- **Speed.** The base is already over the limit in the worst case. Corals add little per step, but the flow refresh is one long step per tank day with growth; in fast forward that is a real share (a 2 s refresh against 8,640 steps of 130 ms is 0.2%; against a tiny hatchery world it would dominate, which is why side worlds are small).
- **Corals against films for nutrients.** A tank at ammonia near zero leaves corals only what the `uptake_share` rule lets them take every minute. If colonies starve of nitrogen in a tank that would keep real ones, the rule and the feeding (corals get most nitrogen from food and from their own recycling) are the place to look, not the parameters.
- **Parameter values.** Most body values are assumptions of the right order, frozen before any outcome. The first full run may show a coral that cannot live or that overgrows the tank in a month. The rule stands: record, report, change with a changelog entry and the reason.
- **B2 changes the stage 1 tank** (light in caves). The migration check shows by how much; if films bloom under overhangs the owner may prefer B3.
- **The 8-minute limit.** Plan A adds about 110 unit tests on tiny worlds. Each task's Step 4 checks the suites' time; a task that pushes them over is not finished.

## Appendix A: parameters and sources

Source classes: **read** (opened and checked, with the date), **assumption** (a value chosen by the author; where it follows a paper that was recalled but not opened, the paper is named as "recalled from <author year>, not opened 2026-12-05"). Web access on 2026-12-05 was partial. Only two things were opened: Cunning et al. 2017, through the authors' R code (coRal, `https://github.com/jrcunning/coral`, commit 7c90f9b), not through the paper; and Meeus' mean new moon and synodic month, through PyMeeus 0.5.12 (an implementation of Meeus' *Astronomical Algorithms*), not through the book. Every other paper could not be opened (the publishers' hosts were blocked), so every such value is an assumption. Search snippets are not counted as having opened a paper; where one is quoted below it is marked "unverified search snippet". Values are starting values; Task 2 freezes them. The design round (2026-12-05) kept the values of this appendix, except `calc_n` (1.0, decided by the owner) and the two moon constants.

**`[coral]` in `default.toml`**

| Name | Value | Unit | Source |
|---|---|---|---|
| `max_patches` | 20000 | patches | author's call (speed budget) |
| `uptake_share` | 0.25 | share of a pool field per coral step | assumption (half the microbes' "no more than half per step") |
| `touch_fade_s` | 300 | s | assumption |
| `light_memory_h` | 24 | h | assumption |
| `disturb_loss` | 0.02 | share of tissue of a fully extended patch | assumption |

**`Body`** (P = Pocillopora, X = xenia where they differ)

| Name | Value | Unit | Source |
|---|---|---|---|
| `host_c_m2` | 1.5 | mol C per m² tissue | assumption (order of coral tissue biomass, a few mg dry weight per cm²) |
| `sym_c_m2` | 0.10 | mol C per m² | assumption (about 1e6 cells per cm² at about 100 pg C; recalled order, no source named, not opened 2026-12-05) |
| `sym_c_m2_max` | 0.25 | mol C per m² | assumption |
| `area_factor` | 3.0 (P), 1.5 (X) | m² tissue per m² of face | assumption (branch surface within a cell's face) |
| `depth_min_m` | 0.03 | m | author's call (a frag) |
| `ext_floor` | 0.3 | share | assumption (a withdrawn polyp still photosynthesises) |
| `extend_s` / `retract_s` | 600 / 20 | s | assumption (aquarium observation) |
| `ext_cost` | 2e-7 | mol C per m² per s at full extension | assumption |
| `pmax` | 2.5 | mol C per mol symbiont C per day | assumption; form loosely after Cunning et al. 2017, whose code (coRal) was read 2026-12-05 and differs (its jCPm is 2.8; not adopted, see the note under this table) |
| `o2_excess_max` | 0.5 | mol O2 per m³ above the water | assumption (tissue reaches about 2 to 3 times saturation in light; recalled, no source named, not opened 2026-12-05) |
| `maint_sym` | 0.10 | per day | assumption; form loosely after Cunning et al. 2017, whose code (coRal) was read 2026-12-05 and differs (its symbiont turnover jST0 is 0.03 per day with 90% recycled; not adopted) |
| `sym_growth_max` | 0.3 | per day | assumption; form loosely after Cunning et al. 2017, whose code (coRal) was read 2026-12-05 and differs (its jSGm is 0.25 per day; not adopted) |
| `k_tan`, `k_no3`, `k_po4` | 1e-3, 2e-3, 1e-4 | mol per m³ | assumption (order of measured coral uptake half-saturations; coRal's one DIN half-saturation, KN = 1.5e-3 mol/m³, read 2026-12-05, is of the same order as the first two) |
| `ros_k`, `repair`, `bleach_at`, `bleach_rate` | 1.0, 0.5 per day, 0.5, 0.2 per day | see names | assumption; form loosely after Cunning et al. 2017, whose code (coRal) was read 2026-12-05 and differs (its ROS form has no repair rate and no threshold; see the note under this table) |
| `temp_max`, `heat_k` | 30, 0.3 | °C, per K per day | assumption (bleaching above about 30 °C; recalled, no source named, not opened 2026-12-05). Not from Cunning: the model in coRal has no temperature term |
| `expel_max` | 0.1 | per day | assumption |
| `maint_host` | 0.08 | per day at 25 °C | assumption (coral respiration of the order of a tenth of tissue carbon per day; recalled from Muscatine et al. 1984, not opened 2026-12-05) |
| `clearance` | 1e-5 | m³ water per m² tissue per s | assumption (recalled from Houlbrèque and Ferrier-Pagès 2009 for the order, not opened 2026-12-05) |
| `assim` | 0.7 | share | assumption |
| `feed_cost` | 1e-7 | mol C per m² per s | assumption |
| `mucus_max` | 0.4 | share of fixed carbon | assumption (recalled from Crossland et al. 1980: up to about 40% of fixed carbon as mucus; not opened 2026-12-05; an unverified search snippet of the abstract agrees) |
| `reserve_start`, `reserve_keep` | 0.2, 0.3 | mol C per mol tissue C | assumption |
| `cost_tissue_kj` | 100 | kJ per mol C built | assumption (the order of the microbes' growth cost) |
| `starve_rate` | 0.02 | per day | assumption |
| `dead_below` | 0.05 | share | assumption |
| `reach_cells` | 3 | cells | assumption (sweeper reach about 1 cm) |

What differs from Cunning et al. 2017 as coded in coRal (read 2026-12-05; the paper itself was not opened): the plan's symbiont and stress rules are its own simpler rules (a repair rate and a bleaching threshold), whereas coRal divides photosynthesis by a relative ROS production cROS = 1 + (max(jeL − jNPQ, 0)/kROS)^k and raises symbiont loss with it, with no repair rate and no threshold, and its values (jCPm 2.8, jSGm 0.25, jST0 0.03) are not the plan's, so they are not adopted here.

**`Stony`** (Pocillopora damicornis)

| Name | Value | Unit | Source |
|---|---|---|---|
| `calc_k` | 0.024 | mol CaCO3 per m² tissue per day at Ω − 1 = 1, saturating light | assumption (recalled from Langdon and Atkinson 2005, not opened 2026-12-05: G about 8 (Ω − 1) mmol per m² per h for a community, per planar area); divided by `area_factor` and a day's light. Starting value is 1 mmol/m²/h. An unverified search snippet gives a linear extension of 0.7 to 1.5 cm per year for P. damicornis, which would suggest about halving `calc_k`; no rate was verified, so the value stays |
| `calc_n` | 1.0 | - | decided by the owner (2026-12-05): 1.0, a first-order law. Assumption (recalled from Langdon and Atkinson 2005, not opened 2026-12-05; an unverified search snippet says "first-order"). Burton and Walter 1987 (recalled, not opened 2026-12-05) give 1.7 for inorganic aragonite at 25 °C: not used |
| `calc_dark` | 0.33 | share | assumption (recalled from Gattuso et al. 1999, not opened 2026-12-05: light calcification about 3 times dark; an unverified search snippet agrees) |
| `calc_light_half` | 100 | µmol photons per m² per s | assumption |
| `cost_calc_kj` | 50 | kJ per mol CaCO3 | assumption (about 1 ATP per 2 Ca²⁺ by the Ca-ATPase would be about 25; with overhead) |
| `skel_density` | 2.0e6 | g per m³ | assumption (bulk density of Pocillopora skeleton about 1.8 to 2.2 g/cm³; recalled, no source named, no P. damicornis value found 2026-12-05) |
| `skel_fill` | 0.5 | share of a cell's volume | author's call (a branch is round, the cell is square, and the bush is open in depth) |
| `branch_radius_cells` | 2.0 | cells | sprite brief (tip 8 art pixels) and the species (branches about 1 cm) |
| `fork_every_cells` | 8 | cells | assumption (aquarium observation) |
| `fork_half_angle_deg` | 35 | degrees | assumption |
| `phototropism_deg` | 10 | degrees per cell | assumption; recalled from Kaandorp et al. 2005, not opened 2026-12-05, for the idea of light- and flow-led accretion |

A check of scale, with these starting values: at Ω = 3.5 `calc_k` gives 0.06 mol/m²/day in saturating light and about 0.035 as a day's mean (half the day lit, the dark share at night). A cell of a bush 6 cm deep holds 9e-6 m² × 0.06 m × 0.5 × 2e6 g/m³ / 100 g/mol = 5.4e-3 mol. A bush 6 cm wide with 100 patches has 100 × 0.003 m × 0.06 m × 3 = 0.054 m² of tissue and deposits 1.9e-3 mol per day: 0.35 cells per day, about 130 cells per year. A tip that advances one cell adds about 4 cells; with 4 live tips that is about 8 advances per tip per year, 2.4 cm, less as the bush deepens (every cell's cost rises with `depth_m`). The target it is checked against is a linear extension of about 1 to 5 cm per year (recalled range for P. damicornis, not verified; an unverified search snippet gives 0.7 to 1.5 cm per year, at the low end). The check was not redone on 2026-12-05, because no `calc_k` was verified and the value did not change; the 2.4 cm per year above is as unverified as `calc_k`.

**`Soft`** (pulsing xenia)

| Name | Value | Unit | Source |
|---|---|---|---|
| `c_per_m3` | 2000 | mol C per m³ of stalk | assumption (soft tissue about 5% organic carbon by wet mass) |
| `stalk_width_cells`, `stalk_max_cells` | 3, 20 | cells | sprite brief (6-pixel stalk tile); stalks up to about 6 cm |
| `polyps_max`, `polyp_area_m2` | 12, 2e-4 | -, m² | assumption |
| `grow_margin`, `shrink_at` | 0.2, 0.7 | share | assumption |
| `spread_cells` | 8 | cells | assumption |
| `pulse_gain` | 4.0 | - (boundary layer divided by 1 + gain) | assumption (recalled from Kremien et al. 2013, not opened 2026-12-05: pulsing raised photosynthesis by about an order of magnitude in still water; the gain here is deliberately smaller; an unverified search snippet agrees) |
| `pulse_cost` | 5e-7 | mol C per m² crown per s | assumption |

**Pigments**

| Form | Pigment | Absorbs (peak, width) | Emits | Yield | Source |
|---|---|---|---|---|---|
| Pocillopora green | green fluorescent protein | 490 nm, 25 nm | 515 nm, 20 nm | 0.5 | assumption (recalled from Alieva et al. 2008, not opened 2026-12-05: cyan and green proteins of this class); yield assumption |
| Pocillopora pink | pocilloporin (chromoprotein) | 560 nm, 30 nm | none | 0 | assumption (recalled from Dove et al. 2001, not opened 2026-12-05; an unverified search snippet of an earlier paper, Dove et al. 1995, gives 560 nm) |
| Pocillopora pink | red fluorescent protein | 560 nm, 25 nm | 590 nm, 25 nm | 0.1 | assumption (the artist's glow layer shows one; no source for such a protein in P. damicornis was found 2026-12-05, so it may be dropped) |
| Xenia cream | none simulated | | | | no source for xenia pigments was found 2026-12-05, so no glow is simulated for xenia |

`peak_m2_per_mol_c`: 20 for each (assumption: a strongly coloured coral absorbs about a quarter of the light in its pigment's band).

**Constants**

| Name | Value | Source |
|---|---|---|
| `SYNODIC_DAYS` | 29.530588861 | Meeus, Astronomical Algorithms, ch. 49, the coefficient of k in the mean new moon formula; read 2026-12-05 through PyMeeus 0.5.12 (`pymeeus/Moon.py`), not through the book. The earlier value 29.530588853 was not found there |
| `NEW_MOON_UNIX_S` | 947_168_374 (2000-01-06 14:19:34 UTC) | Meeus' mean new moon for k = 0, JDE 2451550.09766 (TT), read 2026-12-05 through PyMeeus; converted with ΔT 64 s: (2451550.09766 − 2440587.5) × 86400 − 64 = 947,168,373.8 s. The owner chose the mean epoch (2026-12-05). The earlier value 947,182,440 (the true new moon, 18:14 UTC, recalled) is 14,066 s later and was not checked |

No published moon table could be opened on 2026-12-05. Unverified search snippets give, for 2026, a full moon on 3 January at about 10:03 UTC and a new moon on 18 January at 19:52 UTC. A check against a published table stays open for the owner.

**Literature, by status**

- Read by earlier work on this project (not for this plan): Pope and Fry 1997; Martens-Habbena et al. 2009; Rasheed et al. 2004; Yuen et al. 2009; Li et al. 2017.
- Read on 2026-12-05, in part: Cunning, Muller, Gates and Nisbet 2017 (J. Theor. Biol. 431:49), through the authors' R code coRal (the paper itself was not opened); Meeus, Astronomical Algorithms, ch. 49, through PyMeeus 0.5.12 (the book was not opened).
- Recalled, not opened 2026-12-05 (every value taken from them is an assumption): Langdon and Atkinson 2005 (J. Geophys. Res. 110:C09S07); Burton and Walter 1987 (Geology 15:111); Gattuso, Allemand and Frankignoulle 1999 (Am. Zool. 39:160); Kremien, Shavit, Mass and Genin 2013 (PNAS 110:8978); Houlbrèque and Ferrier-Pagès 2009 (Biol. Rev. 84:1); Muscatine et al. 1984 (Proc. R. Soc. B 222:181); Richmond and Jokiel 1984 (Bull. Mar. Sci. 34:280); Sammarco 1982 (Mar. Ecol. Prog. Ser. 10:57); Salih et al. 2000 (Nature 408:850); Dove, Hoegh-Guldberg and Ranganathan 2001 (Coral Reefs 19:197); Alieva et al. 2008 (PLoS ONE 3:e2680); Crossland, Barnes and Borowitzka 1980 (Mar. Biol. 60:81); Wild et al. 2004 (Nature 428:66); Osinga et al. 2011 (Mar. Biotechnol. 13:658); Kaandorp et al. 2005 (Proc. R. Soc. B); Smits 1999 (J. Graphics Tools 4(4):11).
- Not read: the paper behind the spec's calcification link (PMC5548905). An unverified search snippet suggests it is Comeau, Cornwall and McCulloch 2017 (Sci. Rep.), whose rate is modelled against Ω of the calcifying fluid, not seawater Ω, and in which P. damicornis calcification did not change with seawater pH. Re-check before citing it for G = k(Ω − 1)^n.

## Self-review

- **Spec coverage.** Section 12's stage 2 line (Pocillopora with G = k(Ω − 1)^n, tissue, symbionts; xenia; hatchery): Tasks 5, 6, 8, 12. The design round's seven questions and the two added: Task 1. Lunar cycle: Task 9. Section 6.5 (body plan fixed, network chooses, one definition per species, the sheet derived from it): Tasks 2, 7, 11, 18. Section 6.2 (fluorescence): Tasks 3 and 17. Section 13 (gates, the stage's proof, findings): Task 19. Migration (settled behaviour): Tasks 2, 9, 10. Not covered and listed below: phosphate inhibition, dead skeleton becoming rock, dissolution.
- **Names.** `Corals`, `Colony`, `CoralCell`, `Tip`, `Stalk`, `SpeciesDef`, `Body`, `Stony`, `Soft`, `PatchEnv`, `ColonyOut`, `COR_EVERY`, `GROW_EVERY`, `FLOW_AT`, `COUT_*`, `Moonlight` and the commands are used with one spelling and one signature throughout. Every field of `Body`, `Stony` and `Soft` that a rule names has a row in Appendix A; Plan B's additions (`mature_cells`, `larva_c`, `attack_rate`, `attack_cost`, `stock_after_days`) get theirs in Plan B's file.
- **Review Focus.** Each of the five named tests is in the Step 1 of the task that owns it.
- **Known weak spot.** The scale check under `Stony` rests on `calc_k` per tissue area, the least certain number in this plan (a community rate per planar area turned into a rate per tissue area by an assumed factor).

## Spec points this plan settles

- **A coral is a colony, not a strain and not a porous cell** (author's call). The spec's section 5 lists cell kinds without coral; this plan adds `Coral` and `Soft`, without pore water and without slots.
- **A colony has its own depth** (author's call): its width in the slice. The spec's layers stay declared, not simulated.
- **Corals exchange with the open water only** (author's call), through the boundary-layer law the rock faces use. They do not touch the pore water of the rock they stand on.
- **Three stores:** tissue as biomass of fixed composition, reserve as carbohydrate, skeleton as CaCO3. Calcification takes one calcium, one inorganic carbon and two alkalinity per mol (spec 6.1).
- **G = k(Ω − 1)^n** is applied per tissue area with a light term (dark share `calc_dark`) and an energy cost from the reserve (author's call: the spec gives the law's form only). Below Ω = 1 nothing is deposited and nothing dissolves.
- **Growth on the grid** is by tips, discs and forks; growth direction and rate are physiology, not network outputs (author's call, question (g)).
- **The coral's network is the microbes' `Net`**, one per colony, evaluated per patch (author's call).
- **Fluorescent pigments absorb in the simulation and emit only in the view** (author's call). The emitted photons are not returned to the simulated light: at a yield of 0.5 on a quarter of one band on coral faces only, they are below 1% of the tank's photons. The energy books lose nothing material; the photon is counted as absorbed.
- **Moonlight** is a window of the night with a level per channel, scaled by the moon's lit fraction at the tank's date; the default schedule no longer carries it (owner's decision; details author's call). The level stays a lamp's moonlight, not a real moon's.
- **Flow follows shapes at most once a tank day** (author's call).
- **Coral cells displace no water** (author's call).
- **Stocking age:** the spec's "month 6" for stony corals is enforced for the server's stocking command with a key holder's override (author's call, question (h)).
- **Hatchery fitness is survival and growth only** (author's call), so that the stage's proof is not built in.
- **The thresholds of the stage's proof** (author's call, Task 19).
- **Caps:** `coral.max_patches`; the hatchery's 12 hours.

## Open questions for the owner

| Question | Options | Recommendation |
|---|---|---|
| (a) Depth | A1 flat slice, colonies with their own depth; A2 three real layers; A3 about 8 layers | A1 |
| (b) Light in caves and under overhangs | B1 as today; B2 every water cell gets the front share of its row; B3 a separate cave share | B2 |
| (c) Sand in front of the rock, the front layer | C1 water only, sand a rule of the picture; C2 a simulated sand strip; C3 corals in the front layer | C1 |
| (d) Depth in the picture | D1 drawing order only; D2 shading by layer | D1 |
| (e) Cell size | E1 3 mm; E2 a setting; E3 coarse early phases, then refined; **E4 two grids: environment (water, rock, sand, microbes) at 6 mm, corals and later animals at 3 mm (the owner's leaning, 2026-12-05)** | The draft recommended E1. The owner leans to E4; it is decided from the 6 mm numbers in `docs/stage1-report.md` (run-in gate at 6 mm passed with the 3 mm timeline; strata after 22 days and timings to come). If E4: Task 2 (cells, format 4) gains the second grid and the merge of four slots into one on migration, Tasks 3 and 4 (light, flow) work on the fine grid and hand averages to the environment, and the plan is revised before it is built. |
| (f) How a coral occupies cells | skeleton F1 new kind / F2 porous; tissue T1 layer / T2 cells; branches G1 accretion / G2 tips and forks; xenia X1 stalk cells / X2 decoration; shading S1 opaque / S2 translucent; volume V1 none / V2 displaced | F1, T1, G2, X1, S1, V1 |
| (g) Brain and physiology | the table in Task 1; or growth direction as an output; or fewer outputs | the table: extension, feeding, mucus, expulsion, attack, spawning, pulsing by the network; growth rate and direction by physiology |
| (h) When Pocillopora goes in | H1 xenia at once, Pocillopora after a fast forward to day 180; H2 both at once | H1 |
| (i) Where the stock lives | I1 embedded in the species package; I2 a file beside the world | I1 |
| `calc_n` | 1.0 (coral communities, Langdon and Atkinson) or 1.7 (inorganic aragonite, Burton and Walter) | 1.0, after reading both |
| Moon epoch | true new moon of 2000-01-06 or Meeus' mean new moon | mean (the cycle is a mean cycle) |
| B2 and the stage 1 tank | accept light under overhangs in the migrated tank, or B3 | accept; look at the migration check |

## Author's objections

- **The spec asks for a hatchery before anything is known about what a coral step costs or whether selection works here.** Stage 1 found evolution idle. I would build Plan A, stock naive colonies, and look at them before writing Plan B in detail. The plan is ordered that way.
- **"Month 6" for Pocillopora costs about 84 tank days of computing before the gate.** It is the spec's rule and I recommend keeping it, but the model has nothing in it that makes a day-96 tank worse for a stony coral than a day-180 tank, unless the measurements differ. If they do not, the wait proves nothing.
- **Fitness that does not reward the behaviour may fail the stage's proof.** That is the honest design, and the owner should expect that outcome as possible.
- **The speed gate.** Stage 2 is planned on a base that fails its worst-case gate. I have kept to "do not optimise much", but a gate that is recorded as failed at every stage loses its meaning. Either the limit or the worst case (200 strains in every slot) should be reconsidered once, by the owner, with the owner's machine's numbers.
- **Colony depth is a patch on a flat model.** It makes a bush's demand right and leaves the rock two to three times too large. A2 is the real answer and belongs before animals move in depth.
- **Two corals drawn from 32 sprites as material, relit by the simulation, may not look like the artist's drawings.** Reflectance from RGB is not unique. If the result looks wrong, the fix is in the display conversion and is logged under "Display"; it must not become lighting the simulation does not produce.
- **Most coral numbers are assumptions.** Appendix A says so line by line. Until Task 1 Step 3 is done, no growth figure from this model is evidence of anything.

## Not in this plan

- Weather (owner's decision).
- Carbon dosing, the refugium, the sand bed depth setting (deferred from stage 1, still deferred).
- Optimising the stage 1 step beyond the budget section.
- Depth division A2 or A3; a front layer with contents; movement in depth; depth shading.
- Cell size as a setting; coarse early phases.
- Dead skeleton overgrown by films or turned into rock; dissolution of skeleton or rock below Ω = 1; bioerosion.
- Phosphate inhibition of calcification; magnesium, strontium and trace elements in the skeleton; skeletal organic matrix.
- Translucent tissue; light emitted by pigments returned to the simulated light.
- Coral diseases; tissue necrosis other than starvation, stress and attack; polyp bail-out as a rule of its own (Sammarco 1982; recalled).
- Sexual reproduction with gametes, larvae that drift in the flow, settlement cues from films.
- Other corals than these two; other colour forms than the artist's.
- Fragging by the key holder (cutting a colony in two); moving a colony.
- Zoom, a second view, sound.
- Animals and anything that eats or shelters in coral (stage 3).
