# Films on the rock's drawn face, and a run-in that shows its succession

Owner's decisions, 2026-12-08. Diagnosis that led here: the end of this file.

## Goal

A new tank shows the succession a keeper sees in a real one: a brown diatom film on the rock
face and the sand, visible by day 7 to 10, strongest around days 14 to 21, fading by day 30 as
silicate runs out; then a lighter green; red cyanobacteria only with excess nutrients. The
run-in lasts at least 30 days. Every rate and density that is tuned carries a source or is
marked as an assumption in `params/default.toml` and `docs/params-changelog.md`.

## The model

A rock cell has three slots (today two):

| slot | what it stands for | drawn | light | water |
|---|---|---|---|---|
| **face** (new) | the front face of the rock seen through the glass: `CELL_M² · face_relief` | yes | the face light the view already computes: per band the larger of `at_slot` and `share · profile[y]` (`LightField::at_surface` today) | the oxic skin on that area: `φ · A_face · rock_surface_share / rock_sigma` |
| **back** (today's surface slot) | the rest of the pieces' outline, behind and between them | no | `at_slot` (the slice water beside it), and of the face term only the share `light.back_share` | today's surface water minus the face's |
| **inside** | unchanged | no | none | unchanged |

- Name: the new slot is the **face** (`front` already names the front layer). Today's surface
  slot keeps its index and is called the **back** in prose and new names.
- Slot numbering per layer grid: porous `0..P`, insides `P..P+R`, faces `P+R..P+2R`, one per
  rock cell in the order of the insides. The front layer's rock (dead skeleton) gets faces too.
- Crowding volume of a face: its water / `rock_surface_share` (= `φ · A_face / rock_sigma`), the
  same convention as a back (whole cell's pore water for a skin of share `f`).
- Pairs:
  - face ↔ inside: dissolved diffusion `2 · D_s · φ · σ · A_face` (today's surface-inside
    conductance `2·D_s·φ·σ²·V` with `σV` replaced by the face's area); film creep
    `d_bio · 2σ · A_face` over the crowding densities, as `dynamics::spread` does for surfaces.
  - face ↔ open water: exchange through `A_face`, with the boundary layer of the front water's
    flow, as today's surface uses for its front term; settling of cells with `A_face / face_m2`
    faces. The back keeps its slice-water faces and `(σV − A_face) / face_m2`.
  - No face ↔ back pair: cells the back lets go reach the face through the open water.
  - Particles: faces trap into their inside as backs do (`k_trap`); nothing lands on a face.
- Faces run their metabolism every step. Backs keep running every step unless the speed gate
  fails, in which case backs move to the insides' minute (`INSIDE_EVERY`).
- Live rock: every face gets live rock at full share (every face is an outer surface), whatever
  its distance from slice water; backs and insides as today. Today only cells within about 1.5
  cells of slice water get live rock, so about 2,300 of the reference tank's 2,968 drawn rock
  faces start bare.
- Live rock brings more film (owner, 2026-12-08). At today's 0.2 mol C/m³ a face would start
  at about 1.3 mg C/m²; a film that shows needs about 500 mg C/m², which even at the top of the
  sourced growth range (about 0.5 per day net over the light cycle) is more than 10 days away.
  The diatoms' seed on faces is raised so that the face starts at about 3 to 10 mg C/m² (about
  0.1 to 0.25 mg chlorophyll a/m² at C:Chl 40 to 61, de Jonge 1980), the exact value set in
  tuning. The other strains' seeds, `dead_c` and the rock's silicate and phosphate
  (`start.rock_si`, `start.rock_po4`) are checked in the same tuning, one lever per run, each
  change with a source or marked as an assumption.
- Corals sit on faces: whatever today meets a coral through a rock surface slot (plumes'
  `film_excess`, contacts) meets the face.
- The view: films and the light picture of a rock cell come from its face, with the film's
  transmission `exp(−a · C / A_face)`. Sand is unchanged.
- Inspector (`/api/cell`): a rock cell's top-level keys are its face; `back` and `inside` follow
  in the same form. The microbe layers sum face, back and inside. Strata: places `rock face`,
  `rock back` (was `rock surface`), `rock inside`.

## New parameters

- `physics.face_relief` = 2.0, area of the drawn face per projected area. Assumption.
- `light.back_share` = 0.1, the share of the face light the hidden outline gets. Assumption:
  most of it lies between pieces in shade.

They change the stored `Params`: the save format becomes 9, with a frozen format 8 copy of the
changed types (`save/v8.rs`, as `save/v7.rs` keeps format 7's). Upgrading a format 8 tank adds
the faces: each face gets its back's concentration of every field and its back's crowding
density of every strain, taken from the back, so that nothing is created. Format 7 goes 7 → 8
→ 9.

## Tuning targets (fresh reference tank, seed 7, unfed, default lamp)

Median transmission of the drawn rock faces and of sand touching water, at 450 nm:

| day | rock faces | sand |
|---|---|---|
| 7–10 | ≤ 0.85 | ≤ 0.85 |
| 14–21 (lowest) | ≤ 0.65, brown the largest pigment | ≤ 0.65 |
| 30 | ≥ 0.85, or brown no longer the largest | ≥ 0.85, or brown no longer the largest |

Silicate in the open water below 2 µmol/L by day 30. Levers, in this order: `live_rock.c`
(diatoms, and the other phototrophs as needed), `microbe.kin.photo.vmax` (net growth at
saturating light 1.2 to 1.6 per day: Mikhail & Gergis, *Achnanthes longipes*, 20 °C,
light/dark), `light.back_share`. If the fade does not come about with sourced values, report
before changing a rule (silicate is not obligate for diatoms today: `shell_saving` only makes
a shell cheaper).

## Run-in rule

`Rule::STANDARD.min_days` 14 → 30; `max_days` 56 and the rest stay.

Added 2026-12-08 (owner: the run-in ends only after the algae phase): the run-in also waits
until the diatoms' brown film on the rock faces has fallen to half its peak or less
(`Rule::bloom_fall` 0.5, `World::face_film_mg_m2`). The run-in panel shows the film and the
amount it must fall to. The run-in ghost-feeds a quarter of the feeder's daily amount
(`serve::maintenance::GHOST_SHARE`), so that the nitrifiers are not starved once the die-off
is spent.

## Old reference tanks

`worlds/reference-seed7-*.reef` and `worlds/reference-seed7-log` go. They predate the
surface/inside split, and the format 2 → 3 upgrade emptied their rock surfaces. Tests that read
them use `save/fixtures/tiny-v7.reef` or a tank made with `reef new`. Docs that name them are
records of what was run and stay as they are.

## Out of scope

Deploying format 9: the live tank must be migrated, which needs the owner's go-ahead.

## Diagnosis (2026-12-08)

- Fresh reference tank, current code: rock-face diatoms net about 0.12 per day (+1.0 per day at
  saturating light for about 10 lit hours, −0.05 per day at night; median face light at noon
  90 µmol/m²/s). No transport loss, no nutrient or grazing limit. Day 30: median rock 0.96 at
  450 nm, silicate 17 → 3 µmol/L between days 18 and 30, mostly into hidden outline.
- Today's surface slot stands for 5.2 m² of outline; the drawn face is 0.107 m². A coat
  that shows on 5.2 m² needs about 0.05 mol Si; a new tank holds about 0.008 mol.
- Live tank, day 51: every rock face filmed, median 0.89 / 0.97 / 0.98, pigments mixed, silicate
  0.8 µmol/L.
