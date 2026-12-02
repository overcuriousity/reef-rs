# First-cast sprite assets: design

Date: 2026-12-02. Status: implemented as a technical first pass; visual refinement is required by `docs/art/sprite-iteration-plan.md`.

## Purpose

Produce the complete artwork described in `docs/art/sprite-brief.md` for the
reef simulation. The art must be naturalistic, readable at tank scale and
suitable for relighting by the simulation. The owner approved independent
base/detail pixel drawings exported with Python and Pillow.

## Art direction

- Side-on animals face right. Use recognisable anatomy, restrained colours and
  hand-placed clusters rather than outlines and shading added automatically.
- Neutral white-light appearance only: soft form shading is allowed, but no
  directional highlight, cast shadow, water tint, emitted light or ambient
  background is painted into the assets.
- Base and detail versions are independent drawings. The detail versions add
  fin rays, facial features, shell texture, coral structure and other anatomy;
  they are not enlarged or sharpened copies of the base versions.
- Every PNG has a transparent background, hard pixel edges, only fully opaque
  or fully transparent pixels, and at most 16 non-transparent RGB colours.

## File layout and production

- `tools/generate_sprites.py`: editable pixel-map and drawing source, palette
  definitions, exporter and technical validation.
- `assets/sprites/`: all deliverable PNGs, flat in one directory using the
  filenames specified below.
- `docs/art/review/`: nearest-neighbour contact sheets and tiled previews for
  visual inspection; these are review aids, not runtime assets.

Python 3 and Pillow are the only production dependencies. Generation is local,
deterministic and requires no network access. Each asset definition declares
its frame size, frame count, palette and independently authored base/detail
frames. The exporter joins frames horizontally and writes RGBA PNGs without
resampling. A validation pass runs after all files are generated; any missing
asset, bad dimensions, wrong frame count, unexpected colour or partial alpha
stops generation with a nonzero exit status.

## Shared animation conventions

- All frames in one strip have the same cell dimensions and a consistent body
  centre and horizontal midline. Frames are side by side in one PNG.
- Motion comes from anatomy and silhouette changes, not from translating the
  whole animal inside its cell. Small, deliberate exceptions are allowed for a
  dart, hop or death pose.
- The clownfish turn strip runs side view to three-quarter view to front view;
  playing it in reverse turns away. Other strips play left to right and loop
  unless they are the single-frame withdrawn, empty-shell or dead states.
- Filenames follow `species_stage_animation_size.png`; glow layers insert
  `_glow` before `_size`. `base` and `detail` are the only size suffixes.

## Ocellaris clownfish

Stages and approximate drawn animal lengths inside the fixed frame cells are:

| Stage | Base body | Detail body | Base frame | Detail frame |
|---|---:|---:|---:|---:|
| Juvenile | 17 px | 68 px | 24 x 16 | 96 x 64 |
| Adult male | 43 px | 172 px | 52 x 32 | 208 x 128 |
| Adult female | 60 px | 240 px | 68 x 40 | 272 x 160 |

Every stage has these strips and exact frame counts:

- `swim`: 6 frames; travelling body wave, alternating pectoral fins and a tail
  sweep, returning cleanly to the first pose.
- `hover`: 4 frames; nearly stationary body with pectoral sculling and subtle
  dorsal/anal fin movement.
- `turn`: 3 frames; side, three-quarter and front view.
- `bite`: 3 frames; approach, open mouth and close.
- `dart`: 2 frames; tucked fins and an extended startled pose.
- `rest`: 2 frames; gently lowered fins and slow pectoral movement, with the
  naturally paler resting coloration kept free of painted darkness.
- `dead`: 1 frame; unmistakably lifeless, belly-up body with relaxed fins.

The filenames use `clownfish_juvenile`, `clownfish_male` and
`clownfish_female`, for example `clownfish_female_swim_base.png`. Orange body
colour, three white bars with dark edging, facial proportions and fin shapes
follow Amphiprion ocellaris. Males are slimmer, females fuller and juveniles
have proportionally larger eyes. There are 42 clownfish PNGs and no glow
layers.

## Trochus snail

The shell is approximately 20 px wide at base and 80 px at detail. Use a
conical Trochus shell with spiral sculpture, muted cream/brown/purple pattern,
a muscular crawling foot and an operculum in the withdrawn pose. The empty
shell has a visible aperture and no foot.

All strips use 28 x 24 base frames and 112 x 96 detail frames:

- `trochus_adult_crawl_{size}.png`: 4 frames with foot waves and slight shell
  movement.
- `trochus_adult_withdrawn_{size}.png`: 1 frame.
- `trochus_adult_empty_{size}.png`: 1 frame.

There are 6 Trochus PNGs and no glow layers.

## Copepod

No base sprite is produced. `copepod_adult_hop_detail.png` contains two 6 x 5
frames with an approximately 4 px-long Tisbe-like body. The first is elongated
and the second is tucked for a hop; antennae and the rear furca distinguish
the silhouette without introducing subpixel smoothing.

## Pocillopora damicornis

Provide separate `pocillopora_pink` and `pocillopora_green` colour forms. Pink
is dusty rose with lighter growing tips; green is muted olive-green with
lighter growing tips. Fluorescent tissue uses saturated green for the green
form and orange-red for the pink form, with transparent non-fluorescent areas.

For each colour form and each size, replace `{form}` with `pink` or `green`:

- `pocillopora_{form}_tissue_{size}.png`: one seamless tile, 16 x 16 base and
  64 x 64 detail. Tissue is granular, not a random-noise field, and reads as
  living skin over stone.
- `pocillopora_{form}_polyp_{size}.png`: 2 frames, extended then withdrawn, in
  3 x 3 base and 12 x 12 detail cells.
- `pocillopora_{form}_tip_{size}.png`: one rounded branch tip, 8 x 8 base and
  32 x 32 detail.
- Matching `pocillopora_{form}_tissue_glow_{size}.png`,
  `pocillopora_{form}_polyp_glow_{size}.png` and
  `pocillopora_{form}_tip_glow_{size}.png` files use exactly the same
  dimensions and frame geometry as their colour images.

There are 24 Pocillopora PNGs including glow layers.

## Pulsing xenia

Use cream stalks and cream-to-pale-pink polyps, with a restrained green glow
layer limited to fluorescent tissue. The eight tentacles of each polyp must
remain distinguishable in the detail artwork.

- `xenia_cream_stalk_{size}.png` and `xenia_cream_stalk_glow_{size}.png`: one
  vertically repeating 6 x 12 base or 24 x 48 detail tile.
- `xenia_cream_pulse_{size}.png` and `xenia_cream_pulse_glow_{size}.png`: six
  12 x 12 base or 48 x 48 detail frames. The sequence opens, reaches full
  extension, closes into a fist and returns smoothly to the opening pose.

There are 8 xenia PNGs including glow layers.

## Tank surroundings

All three strips repeat horizontally without a visible seam and have base and
independently drawn detail versions. They have no glow layers.

- `surroundings_lamp_tile_{size}.png`: 120 x 30 base and 480 x 120 detail. A
  slim dark aquarium LED fixture with vents, brackets and understated metal.
- `surroundings_rim_tile_{size}.png`: 32 x 6 base and 128 x 24 detail. A narrow
  dark glass-tank rim with a subtle neutral material edge, not a painted light.
- `surroundings_cabinet_tile_{size}.png`: 120 x 240 base and 480 x 960 detail.
  Charcoal-brown cabinet panels with quiet door seams and unobtrusive handles;
  contrast stays below that of the tank inhabitants.

There are 6 surroundings PNGs.

## Complete inventory and verification

The complete delivery is 87 transparent PNGs: 42 clownfish, 6 Trochus, 1
copepod, 24 Pocillopora, 8 xenia and 6 surroundings files. Review sheets are
additional and are not counted as sprites.

Verification has two required parts:

1. Run the generator and its validation successfully. Confirm all 87 expected
   filenames, horizontal frame layouts, exact cell sizes and counts, RGBA
   transparency, binary alpha and no more than 16 RGB colours per file.
2. Inspect nearest-neighbour review renders at both sizes. Check species
   recognition, proportions, animation continuity, consistent alignment, glow
   registration and repeated tissue/stalk/surroundings seams. Review the actual
   output images, revise weak artwork and regenerate until these checks pass.

No runtime renderer or game-code integration is part of this task.
