# Handoff: stage 3, patch 2 (trochus)

Branch `stage3`. Spec: `docs/superpowers/specs/2026-12-07-stage3-cast-design.md`, section 3.
Patch 2 is split in three plans: 2a front glass films and the wipe (done), 2b the trochus
forager, 2c spawning, larvae and the forager hatchery. Executed natively (owner).

## 2a: done (plan `docs/superpowers/plans/2026-12-09-stage3-patch2a-glass-films.md`)

- 503af77..2e92ad2 (tasks 1 and 2): the front pane's inside is a microbe place. Glass slots
  follow the front grid's (`World::glass_base()`, `SlotPlace::Glass`), one per tile of
  `glass::GLASS_TILE` = 4 cells (24 mm): 54 × 23 = 1,242 in the default tank. A tile's open share
  (front water not filled by coral) scales its water, area, exchange and light. Light: the front
  layer's at the open cells × `faces::vertical_share` (0.27). Exchange through the front slab's
  boundary layer at the pane (`transport::glass_contacts`). Settled on as any surface. Save
  format stays 14; formats 13 and older get bare glass on upgrade (`save/v13.rs`).
- 16ada1c (task 3): `Command::WipeGlass {}` (key holder only; the care panel's "Front glass"
  button). All glass film goes to the open water as particulate C, N, P; the command is logged.
- f39003b (task 4): protocol 9. Picture 8 is the per-tile transmission in 16 bands; hello
  `glass_tile`. The page multiplies the finished picture by a per-tile tint, blended between tile
  centres (`client/js/glass.js`, `View.setGlass`). Microbe layers in the inspector gain `glass`;
  a cell's answer holds the film on the glass in front of it.
- f9f2185: the glass's grazers keep the stand-in crowding death (no animal reaches the glass
  until 2b).
- Cost: +7 % per step (10.05 → 10.76 ms, default tank, 2 threads). Suites: 103 s, 1,131 tests.
  `docs/gates-stage3.md` "Patch 2a: speed"; `docs/params-changelog.md` 2026-12-09 glass entry.

## Open for the owner

- The haze has **not been seen in a browser** (no browser extension or Chromium here). Look at a
  tank a few days old, then press "Wipe the front glass".
- The patch's multi-day side-world check is run once when the whole of patch 2 is complete (2c),
  not after 2a.

## 2b starts from

- The trochus must reach the glass: when it grazes there, clear `stand_in` on the glass slots it
  can reach (`World::build_cache`, the filter `*slot < glass`) and add the glass to its senses.
- `glass::tile_of(x, y, w)` maps a front cell to its tile; `World::slot_place` tells a glass slot
  from rock and front.

## Between 2a and 2b: Tisbe's behaviour (plan `2026-12-09-tisbe-behaviour.md`)

Asked by the owner after asking whether the copepods' rule is realistic (design
`2026-12-09-tisbe-behaviour-design.md`, with its sources).

- By day on a surface Tisbe searches by staying: slow and turning where there is food, fast and
  straight where there is little (dials `food_half`, `turn_most`; a turn of its own each step
  from its id and the step, the same on any thread count).
- At night it swims up only to `rise_height` (0.15 m) above the rock, sand or coral below it
  (Alldredge & King 1985), then is carried.
- Touching coral it jumps 8 mm away from it (`body.jump_mm`; Kiørboe et al. 2010).
- Six dials, still save format 14 (format-14 files made before this no longer load; scratch
  only). Speed: about 2 % faster. Open for the owner: look at the copepods by day on the films,
  at night, and beside the corals.
