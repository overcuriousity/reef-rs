# Sprite refinement and Stage 2 art: design

Date: 2026-12-05. Status: implemented as an asset delivery on 2026-12-06; Plan C and animal-renderer lighting acceptance pending.

## Purpose

Replace the first-pass artwork with a complete, reproducible second-pass set. This covers the visual refinement in `docs/art/sprite-iteration-plan.md` and every task in `docs/art/sprite-brief.md`, including its Stage 2 additions. The simulation lights and moves the assets; this work does not implement Plan C or any other runtime integration.

## Decisions

- Rewrite the existing drawing sources rather than patching first-pass geometry. Regenerate every delivered PNG.
- Keep Python 3 and Pillow as the only production dependencies. Generation is deterministic, local after references have been collected, and requires no network access.
- The owner approved the proposed sizes and counts in Stage 2 Tasks 5 to 7.
- The interface direction is **A, Quiet Instrument**: one-pixel charcoal frames, restrained sea-green active states, compact tabular readings, square pixel geometry, and the tank as the brightest element.
- Internet reference images are allowed for every species. Record source, creator where available, licence, access date and the anatomical or visual features used. References are review material, never runtime assets.
- Blue-heavy lamp and moonlight images are review-only colour multiplications. There are no pre-lit runtime variants.
- Final acceptance in Plan C's real coral renderer, and later in the animal renderer, remains pending. The delivered interim reviews do not claim to replace it.
- Pink Pocillopora and xenia glow files are dropped. Only green Pocillopora has glow masks. Existing obsolete glow files are removed during regeneration.
- No runtime client, server or simulation code changes are part of this work.

## Precedence

`docs/art/sprite-brief.md`, including Stage 2, is the governing art brief. This design resolves unspecified production details. The older first-cast design and iteration plan remain relevant only where they do not conflict with those two documents. In particular, animal refinement is being produced now by explicit owner request even though the Stage 2 brief otherwise schedules animals for later stages.

## Production architecture

The authoritative sources remain under `tools/sprite_art/`, with `tools/generate_sprites.py` as the entry point. The rewrite separates:

- asset and palette definitions;
- independent base and detail drawing;
- strict export and validation;
- reference collection and attribution;
- assembled coral and animation review rendering;
- shop artwork;
- interface mock-ups, icons and style documentation.

The existing family boundaries may remain where useful, but none of the first-pass animal, coral, surroundings or review drawing geometry is retained merely because it already exists. Small modules have one purpose; shared code supplies export, validation and review composition, not normalised geometry shared between base and detail art.

### Drawing rules

- Runtime sprites are RGBA PNGs with transparent backgrounds, hard pixel edges and binary alpha.
- Simulation-lit sprites have at most 16 non-transparent RGB colours across the whole file. Shop portraits have at most 32.
- Frames are horizontal, equal-sized and registered to a documented anchor. Single-frame pieces use the same asset model as animation strips.
- Base and detail versions are independently authored. Resizing, coordinate multiplication and shared normalised drawing between sizes are forbidden. Nearest-neighbour enlargement is allowed only in review sheets.
- Neutral source art contains no directional highlight, cast shadow, water tint or painted emission. Soft non-directional form shading is allowed.
- Lit review images and review backgrounds are written only below `docs/art/review/` or `docs/art/ui/`, never into runtime sprite directories.
- The generator rejects missing, extra or duplicate files, invalid names, bad dimensions, wrong frame counts, partial alpha, excess colours, misregistered masks and non-reproducible output. Any failure returns a nonzero status.

## References

Create reference boards below `docs/art/review/references/` for:

- Amphiprion ocellaris: side, three-quarter and front views, plus fin and mouth close-ups;
- Trochus: conical shell, aperture, operculum, crawling foot and shell sculpture;
- Tisbe-like copepods: body proportions, antennae, limbs and rear furca;
- Pocillopora damicornis: branch tips, verrucae, corallites, extended polyps and bare skeleton;
- pulsing xenia: stalk attachment, eight-tentacle hands, pulse poses and withdrawn buds.

Each board links to a manifest entry with source URL, licence and access date. Use images that can lawfully be included in the repository; where reuse terms cannot be established, use a link and an independently drawn proportion study instead of embedding the photograph. Continue searching until at least one reusable Pocillopora branch photograph is available for Task 1's required side-by-side acceptance sheet. Do not copy aquarium lighting or water tint into neutral sprites.

## Pocillopora surfaces and bleaching

### Living tissue

For pink and green forms, draw seamless 16 x 16 base and 64 x 64 detail tiles. Base tissue uses two or three near tones without resolved dots. Detail tissue shows corallite pits about 3 px across in loose rows and low verrucae about 2 to 4 mm across. Neither size may show a grid when cut into simulation cells and reassembled arbitrarily.

The tissue carries host colour without symbiont brown. Check and lighten any palette that already includes a brown symbiont cast. Green glow masks indicate pigment location only; their RGB colour carries no runtime meaning.

### Branch tips

Draw 8 x 8 base and 32 x 32 detail caps that sit on tissue columns without a seam or outline, with lighter growing ends. Deliver vertical `tip` files and `tip45` files. A `tip45` strip has two frames: up-left, then up-right. Both forms have normal art; green also has aligned glow masks.

Assemble a two-fork branch entirely from these pieces at both sizes. Its review sheet places both assemblies beside a reusable Pocillopora branch reference photograph with its attribution.

### Skeleton and symbionts

Add `pocillopora_skeleton_tile_{size}.png`: seamless 16 x 16 and 64 x 64 white-to-cream aragonite with visible corallite pits and no glow.

Add one flat, size-independent swatch for each of `pocillopora_pink`, `pocillopora_green` and `xenia_cream`, named `{species}_{form}_symbiont_swatch.png`. Pocillopora uses golden brown and xenia a lighter tan. The reference manifest records the basis of each swatch.

## Coral pieces cut for motion

### Pocillopora polyps

Each form and size has `upright`, `slight` and `strong` strips. Each strip has four 3 x 3 base or 12 x 12 detail frames ordered fully withdrawn, one-third extended, two-thirds extended, fully extended. Polyps face forward and remain anchored at the cell centre. Slight and strong frames lean right; runtime mirroring produces leftward motion. Green has one registered mask per strip.

### Xenia polyps

The upright, slight and strong pulse strips each retain six frames in 12 x 12 base or 48 x 48 detail cells. Every frame has the same bottom-centre attachment pixel and contains no stalk. Eight feathery tentacles remain readable when hands overlap. Add a three-frame `xenia_cream_bud_{size}.png` strip for drawn-in polyps, with the same attachment convention. No xenia glow files are produced.

### Xenia stalks

Redraw the vertically repeating stalk at 6 x 12 base and 24 x 48 detail so row-wise whole-pixel displacement does not expose ruled edges or long vertical lines. Review a two-row and three-row remnant as well as a tall stalk. Add base and top pieces, 6 x 4 base and 24 x 16 detail. Assemble upright and leaning stalks with crowns of eight pulsing polyps.

### Motes

Produce four `mote_snow` and four `mote_cell` designs, each at base and detail sizes, one frame each. Base silhouettes fit within 1 to 3 px and detail silhouettes within 4 to 10 px. Snow is irregular and pale; translucency is suggested with tone, never alpha. Cells are rounder and greenish or brownish.

### Motion acceptance

Deliver GIFs and frame sheets showing:

- one Pocillopora polyp extending and withdrawing at every lean;
- an eight-polyp xenia crown on an upright and a leaning stalk;
- the same pieces at base and detail sizes;
- stable anchors, clean loops and readable overlap.

## Animal refinement

### Clownfish prototypes and propagation

Build the ocellaris reference board and record body proportions. Redraw one adult female side-view prototype and one juvenile prototype. Review silhouette-only versions before colour pattern. The approved anatomy and cluster style then propagate to male and juvenile stages and every animation.

Replace geometric bodies, straight bars, horizontal colour bands, regular scale dots and uniform fin outlines with species-specific anatomy and restrained clustered form shading. Detail art adds fin rays, gill structure and facial anatomy rather than extra outline pixels.

All three stages retain seven strips and their established counts: swim 6, hover 4, turn 3, bite 3, dart 2, rest 2 and dead 1. Swim has a travelling body wave and coordinated fins; hover uses pectoral sculling; turn preserves volume through side, three-quarter and front views; bite has readable jaw action; dart contrasts tucked and extended poses; rest has relaxed fins; death is belly-up. Heads and eyes remain stable unless anatomy requires movement, and loops join without a positional jump.

### Trochus and copepod

Review and redraw Trochus against shell references: conical proportions, spiral sculpture, aperture, operculum and crawling foot. Preserve four crawl frames and the withdrawn and empty states. Refine the two-frame detail-only Tisbe-like copepod hop with readable antennae, limbs, furca and elongated/tucked contrast. No base copepod is added.

### Animal acceptance

Deliver before/after sheets, silhouette-only checks, every animation at actual base size and integer enlargement, and detail close-ups. Recognition cannot depend solely on orange-and-white bars. Review-only light multiplication may expose palette problems but is not represented as final real-renderer approval.

## Shop artwork

Write shop art to `assets/shop/`:

- `pocillopora_pink_portrait.png`, `pocillopora_green_portrait.png` and `xenia_cream_portrait.png`: neutral-light whole colonies, 96 x 96, at most 32 colours;
- three `{species}_{form}_frag_{size}.png` designs at 16 x 16 base and 64 x 64 detail, each on a plug and not recoloured by the program;
- `frag_cannot_stand.png`: an 8 x 8 crossed-circle mark;
- `pocillopora_origin.png` and `xenia_origin.png`: 48 x 32 habitat/origin vignettes.

Portrait backgrounds are transparent outside the colony. Vignettes distinguish Indo-Pacific reef flats from xenia's Red Sea and Indo-Pacific range without depending on text for recognition.

## Interface design

Write interface deliverables to `docs/art/ui/`. Produce these eight screens at both 1920 x 1080 and 390 x 844, sixteen mock-ups total:

1. no tank yet: empty stand, lamp off and one line of text;
2. new tank: length/depth, fixed 54 cm height, calculated litres, four rockscapes and four-other choices;
3. running in: filling tank, day/time progress, ammonia, nitrite and nitrate;
4. fading menu: readings, lens, species sheets and key-holder controls;
5. shop with one open species card;
6. equipment panel;
7. fast forward: day choice, confirmation and progress;
8. export/import and archived-tank replacement.

Desktop uses right-side dark overlays. Phone uses bottom sheets while preserving critical readings and the tank as the brightest region. Type is non-antialiased pixel type; the chosen local font, fallback and sizes are recorded, with no external runtime request implied.

Deliver a visual style sheet and a concise style guide containing exact palette values, type sizes, panel geometry, buttons in normal/hover/active/disabled/focus states, sliders, tabs and icon-grid rules. Add lamp, heater, skimmer, dosers, feeder, water-changer and pumps icons at both 16 x 16 and 32 x 32. The icons and style sheet are design assets; this task does not wire them into the client.

## Surroundings

Redraw the original lamp, rim and cabinet at both sizes with seamless horizontal repeats and quiet neutral material treatment. Add:

- `surroundings_lamp_lit_mask_{size}.png`, identifying only fixture-underside pixels that can shine;
- `surroundings_empty_stand_{size}.png`, for the no-tank screen.

The lamp mask is not a coloured lighting sprite. Rock and sand remain program-generated.

## Inventory

After regeneration, `assets/sprites/` contains 130 PNGs:

| Group | Files |
|---|---:|
| Clownfish, Trochus and copepod | 49 |
| Pocillopora, including green masks and skeleton | 38 |
| Xenia, without glow | 14 |
| Motes | 16 |
| Surroundings, including new masks and stand | 10 |
| Symbiont swatches | 3 |
| **Total** | **130** |

`assets/shop/` contains 12 PNGs. `docs/art/ui/` contains 16 screen mock-ups, 14 equipment icons and one visual style-sheet PNG. Review sheets, animation previews and reference boards are additional and are not counted as runtime assets. Update `docs/superpowers/specs/2026-12-02-sprite-assets-design.md` and the generator's expected inventory to these rulings as implementation proceeds.

## Verification

Verification has four layers:

1. **Technical:** run complete generation and an independent read-only audit. Confirm exact filenames and counts, dimensions, frame order/count, RGBA, binary alpha, colour limits, transparent backgrounds and exact reproducibility.
2. **Registration and tiling:** compare every green glow mask with its colour frame; check anchors and frame geometry; inspect repeated tissue, skeleton, stalk and surroundings; assemble arbitrary 2 x 2-cell tissue arrangements and displaced stalk rows.
3. **Visual:** inspect every family at both sizes, all animation loops, silhouette-only fish, before/after comparisons, shop art and every desktop/phone mock-up. Revise weak artwork and regenerate rather than accepting technical validity as visual completion.
4. **Lighting approximation:** multiply representative coral, animal and surroundings review compositions by the documented strong-blue and moonlight stand-ins. Confirm tones remain distinguishable. Label these sheets as approximations and retain final Plan C/animal-renderer review as pending.

No normal Rust simulation tests need to run for art-only changes. Any generated caches, temporary files or unrelated outputs are removed; pre-existing world files are left untouched.

## Completion boundary

The work is complete as an asset delivery when all listed files and reviews exist, the complete audit passes, visual inspection has driven the necessary revisions, and the inventory documentation matches reality. It must not claim final in-tank acceptance until Plan C and the later animal renderer make those reviews possible.
