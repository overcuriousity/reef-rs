# Animal Sprite Refinement Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Replace all clownfish, Trochus and copepod first-pass geometry with reference-led, independently drawn base/detail artwork and readable animation.

**Architecture:** Clownfish base and detail drawing live in separate modules with separate anatomy tables. Side-view animation, turning views and small animals use explicit poses; shared code is limited to palette and validation utilities. Review sheets include silhouettes, before/after comparisons and actual-size/integer-scale animation.

**Tech Stack:** Python 3, Pillow 12, `unittest`, RGBA PNG and animated GIF. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-05-sprite-refinement-stage2-design.md`; `docs/art/sprite-iteration-plan.md`; reference manifest from `2026-12-05-art-1-coral-and-pipeline.md`.

## Global Constraints

- Exactly 42 clownfish PNGs, six Trochus PNGs and one detail-only copepod PNG remain.
- One art pixel is 1.5 mm base and 0.375 mm detail. Side views face right; runtime mirrors left.
- Base/detail geometry is independent. Do not use `resize`, coordinate multiplication or shared normalised geometry.
- Runtime PNGs use binary alpha and at most 16 opaque RGB colours across each entire strip.
- No directional light, cast shadow, water tint or painted glow. Lighting review outputs are review-only.
- Motion changes anatomy, not whole-sprite translation. Head/eye registration stays fixed unless the pose requires movement.
- The adult female and juvenile prototypes require visual approval before full clownfish propagation.
- Final real-renderer animal acceptance remains pending; do not claim it from review-only colour multiplication.
- Do not change Rust, client, server, simulation or world files.
- Commit commands below require explicit owner authorisation before they are run.

## File Structure

- `tools/sprite_art/clownfish_palette.py`: neutral normal/rest palettes and stage/canvas constants.
- `tools/sprite_art/clownfish_base.py`: independent base side-view poses and animations.
- `tools/sprite_art/clownfish_detail.py`: independent detail side-view poses and animations.
- `tools/sprite_art/clownfish_turns.py`: independent base/detail three-quarter and front views.
- `tools/sprite_art/clownfish.py`: inventory assembly only.
- `tools/sprite_art/small_animals_base.py`: Trochus base poses.
- `tools/sprite_art/small_animals_detail.py`: Trochus detail and copepod detail poses.
- `tools/sprite_art/small_animals.py`: inventory assembly only.
- `tools/sprite_art/tests/test_animals.py`: inventory, registration, colour, silhouette and pose-difference tests.
- `docs/art/review/clownfish_*`: before/after, silhouette, contact and animation reviews.
- `docs/art/review/small_animals_*`: regenerated small-animal reviews.

---

### Task 1: Reference Proportions and Two Clownfish Prototypes

**Files:**
- Create: `tools/sprite_art/clownfish_palette.py`
- Create: `tools/sprite_art/clownfish_base.py`
- Create: `tools/sprite_art/clownfish_detail.py`
- Create: `tools/sprite_art/tests/test_animals.py`
- Generate: `docs/art/review/clownfish_prototypes.png`, `clownfish_prototypes_silhouette.png`

**Interfaces:**
- Produces: `STAGES`, `FRAME_COUNTS`, `PALETTE`, `REST_PALETTE` from `clownfish_palette.py`.
- Produces: `draw_base_side(stage: str, animation: str, index: int) -> Image.Image`.
- Produces: `draw_detail_side(stage: str, animation: str, index: int) -> Image.Image`.
- Prototype calls are `draw_base_side("female", "hover", 0)`, `draw_detail_side("female", "hover", 0)`, `draw_base_side("juvenile", "hover", 0)` and `draw_detail_side("juvenile", "hover", 0)`.

- [x] **Step 1: Record measured proportions from references**

Use the ocellaris board from Plan 1. Record body length/height, snout taper, forehead, peduncle, eye position, fin attachments and bar boundaries as pixel measurements within the established canvases. Do not copy source lighting. Preserve these exact cell sizes and approximate body lengths:

```python
STAGES = {
    "juvenile": {"body": (17, 68), "base_cell": (24, 16), "detail_cell": (96, 64)},
    "male": {"body": (43, 172), "base_cell": (52, 32), "detail_cell": (208, 128)},
    "female": {"body": (60, 240), "base_cell": (68, 40), "detail_cell": (272, 160)},
}
FRAME_COUNTS = {"swim": 6, "hover": 4, "turn": 3, "bite": 3, "dart": 2, "rest": 2, "dead": 1}
```

- [x] **Step 2: Write failing prototype tests**

Create `tools/sprite_art/tests/test_animals.py`:

```python
import unittest

from tools.sprite_art.clownfish_palette import FRAME_COUNTS, STAGES


class PrototypeTests(unittest.TestCase):
    def test_female_and_juvenile_prototypes_fit_and_differ(self):
        from tools.sprite_art.clownfish_base import draw_base_side
        from tools.sprite_art.clownfish_detail import draw_detail_side
        for stage in ("female", "juvenile"):
            base = draw_base_side(stage, "hover", 0)
            detail = draw_detail_side(stage, "hover", 0)
            self.assertEqual(base.size, STAGES[stage]["base_cell"])
            self.assertEqual(detail.size, STAGES[stage]["detail_cell"])
            self.assertEqual(set(base.getchannel("A").getdata()) <= {0, 255}, True)
            self.assertEqual(set(detail.getchannel("A").getdata()) <= {0, 255}, True)
        self.assertNotEqual(
            draw_base_side("female", "hover", 0).tobytes(),
            draw_base_side("juvenile", "hover", 0).tobytes(),
        )
```

Run: `python3 -m unittest tools.sprite_art.tests.test_animals.PrototypeTests -v`; expect import failure.

- [x] **Step 3: Establish a restrained neutral palette**

Create `clownfish_palette.py` with the `STAGES` and `FRAME_COUNTS` constants above and at most these 14 colours:

```python
PALETTE = {
    "D": (48, 30, 25), "E": (105, 51, 30), "O": (224, 101, 35),
    "U": (186, 70, 31), "L": (239, 137, 57), "S": (202, 82, 35),
    "T": (232, 119, 45), "R": (165, 65, 35), "W": (241, 237, 213),
    "V": (185, 186, 170), "Q": (215, 211, 190), "B": (78, 53, 43),
    "K": (16, 18, 20), "I": (185, 139, 67),
}
REST_PALETTE = PALETTE | {
    "O": (213, 128, 75), "U": (178, 91, 60), "L": (232, 153, 94),
    "S": (194, 105, 66), "T": (222, 137, 82), "R": (158, 86, 61),
}
```

- [x] **Step 4: Draw independent female and juvenile side prototypes**

In base art, author explicit silhouette rows for a tapered snout, rising forehead, fuller female belly, narrow peduncle and attached fins. Juveniles have shorter bodies and proportionally larger eyes. Use clustered `O`, `T`, `S` and `L` patches constrained by anatomy rather than horizontal bands. Draw three irregular white bars with narrow dark edging, and use attached fin polygons without uniform black outlines.

In detail art, separately author the same anatomy in the larger cells. Add fin rays, gill opening, lips and selective scale-edge clusters only where they follow anatomy. Do not scale base coordinates. The female's body length is approximately 60 base and 240 detail pixels; juvenile is 17 and 68.

- [x] **Step 5: Generate silhouette and colour review sheets**

Add `silhouette(image)` to `review.py`:

```python
def silhouette(image):
    result = Image.new("RGBA", image.size)
    result.putdata([(30, 34, 36, 255) if alpha else (0, 0, 0, 0) for alpha in image.getchannel("A").getdata()])
    return result
```

Import `Image` in `review.py`. Compose female and juvenile base/detail colour prototypes and their silhouettes, labelled by stage and size. Run the prototype unit test; expected pass. Open both sheets with `ReadMediaFile` and confirm recognition without bars before requesting owner approval.

- [x] **Step 6: Obtain prototype approval and commit if authorised**

Present the colour and silhouette sheets to the owner. Do not propagate the style until the anatomy and cluster treatment are approved. After approval:

```bash
git add tools/sprite_art/clownfish_*.py tools/sprite_art/tests/test_animals.py docs/art/review/clownfish_prototypes*.png
git commit -m "art: reference-led clownfish anatomy prototypes"
```

### Task 2: Base Clownfish Animation Rewrite

**Files:**
- Modify: `tools/sprite_art/clownfish_base.py`
- Create: `tools/sprite_art/clownfish_turns.py`
- Modify: `tools/sprite_art/tests/test_animals.py`
- Generate: base animation contact sheets and GIFs

**Interfaces:**
- Produces every base frame for `swim`, `hover`, `bite`, `dart`, `rest` and `dead` through `draw_base_side`.
- Produces base turns through `draw_base_turn(stage: str, view: int) -> Image.Image`; views are side, three-quarter, front.

- [x] **Step 1: Write failing registration and pose tests**

Append:

```python
class BaseAnimationTests(unittest.TestCase):
    def test_every_base_animation_has_distinct_required_frames(self):
        from tools.sprite_art.clownfish_base import draw_base_side
        from tools.sprite_art.clownfish_turns import draw_base_turn
        for stage in STAGES:
            for animation, count in FRAME_COUNTS.items():
                if animation == "turn":
                    frames = [draw_base_turn(stage, index) for index in range(count)]
                else:
                    frames = [draw_base_side(stage, animation, index) for index in range(count)]
                self.assertEqual(len(frames), count)
                if count > 1:
                    self.assertGreater(len({frame.tobytes() for frame in frames}), 1)
                for frame in frames:
                    self.assertEqual(frame.size, STAGES[stage]["base_cell"])

    def test_swim_is_not_only_tail_recolouring(self):
        from tools.sprite_art.clownfish_base import draw_base_side
        for stage in STAGES:
            frames = [draw_base_side(stage, "swim", index) for index in range(6)]
            self.assertGreater(len({frame.getchannel("A").tobytes() for frame in frames}), 2)
```

Run the tests; expect missing-turn or insufficient-pose failures.

- [x] **Step 2: Author explicit base animation pose tables**

Define per-stage tables for body silhouette, peduncle, dorsal/anal attachments, pectoral fin and tail. Swim tail sweeps are juvenile `-1, 0, 0, 1, 0, 0`, male/female `-2, -1, 0, 2, 1, 0`, with coordinated peduncle narrowing and fin changes rather than a tail-only redraw. Hover changes pectoral sculling and dorsal/anal fins while the eye and head stay fixed. Bite frames are approach, open jaw, close. Dart frames are tucked and extended. Rest frames have relaxed fins and the rest palette. Dead is an explicitly authored belly-up silhouette, not a vertical flip of a living frame.

Use these exact pectoral phase offsets:

```python
PECTORAL_PHASES = {
    "swim": (-1, 0, 1, 1, 0, -1),
    "hover": (-1, 0, 1, 0),
    "rest": (0, 1),
    "bite": (0, 0, 0),
    "dart": (0, 0),
    "dead": (0,),
}
```

Apply the offsets only at each stage's explicitly attached pectoral root. Do not translate the whole body.

- [x] **Step 3: Author base turn views**

View 0 is the approved side anatomy. View 1 uses a narrower three-quarter body, one visible eye and an offset pectoral fin. View 2 uses a front-facing body with two eyes and paired fins. Preserve volume and the three-bar identity across views using separately drawn maps for each stage; do not narrow a side image with resampling.

- [x] **Step 4: Verify base loops visually**

Run `python3 -m unittest tools.sprite_art.tests.test_animals.BaseAnimationTests -v`; both tests pass. Generate each base strip at actual size and 4x nearest-neighbour, plus 100 ms swim/hover GIFs and 180 ms other-animation GIFs. Inspect stable eye/head landmarks, intentional silhouettes, clean loop joins, jaw readability and belly-up death. Revise source poses and rerun until these checks pass.

- [x] **Step 5: Commit if authorised**

```bash
git add tools/sprite_art/clownfish_base.py tools/sprite_art/clownfish_turns.py tools/sprite_art/tests/test_animals.py docs/art/review
git commit -m "art: coordinated base clownfish animation"
```

### Task 3: Detail Clownfish Animation Rewrite

**Files:**
- Modify: `tools/sprite_art/clownfish_detail.py`
- Modify: `tools/sprite_art/clownfish_turns.py`
- Modify: `tools/sprite_art/tests/test_animals.py`
- Generate: detail animation contact sheets and GIFs

**Interfaces:**
- Produces: `draw_detail_turn(stage: str, view: int) -> Image.Image`.
- All detail side animations use the established `STAGES[stage]["detail_cell"]` canvases and counts.

- [x] **Step 1: Write failing detail tests**

```python
class DetailAnimationTests(unittest.TestCase):
    def test_every_detail_animation_matches_required_geometry(self):
        from tools.sprite_art.clownfish_detail import draw_detail_side
        from tools.sprite_art.clownfish_turns import draw_detail_turn
        for stage in STAGES:
            for animation, count in FRAME_COUNTS.items():
                frames = ([draw_detail_turn(stage, index) for index in range(count)]
                          if animation == "turn" else
                          [draw_detail_side(stage, animation, index) for index in range(count)])
                self.assertTrue(all(frame.size == STAGES[stage]["detail_cell"] for frame in frames))
                colours = {pixel[:3] for frame in frames for pixel in frame.getdata() if pixel[3]}
                self.assertLessEqual(len(colours), 16)

    def test_detail_turn_has_three_distinct_views(self):
        from tools.sprite_art.clownfish_turns import draw_detail_turn
        for stage in STAGES:
            views = [draw_detail_turn(stage, view) for view in range(3)]
            self.assertEqual(len({view.tobytes() for view in views}), 3)
```

Run both tests; expect missing-turn failures.

- [x] **Step 2: Author detail body waves and fin anatomy**

Create independent detail pose tables for every stage and animation. Female swim uses peduncle-height changes `0, -2, -4, 0, 3, 1` pixels and tail sweeps `-12, -6, 0, 12, 6, 0`; male uses the same sweep sequence with a slimmer body; juvenile uses `-5, -2, 0, 5, 2, 0`. Coordinate dorsal, anal and pectoral fins with each body pose. Keep eye/head registration fixed for swim and hover.

Detail fin rays converge on visible attachment roots. Use selective gill, lip and scale-edge clusters, never a regular dot grid. Bite opens an anatomical jaw; dart changes fin tuck and peduncle extension; rest uses relaxed fins and the rest palette; dead has an independently drawn belly-up pose with relaxed fins.

- [x] **Step 3: Author detail three-quarter and front views**

Draw each stage's three-quarter and front views from separate geometry. Preserve head volume, paired fin placement, eye spacing and organic bar edges. Add anatomical detail without a uniform outline. The front view has two symmetrically placed eyes but allows natural fin asymmetry.

- [x] **Step 4: Verify detail animation and close-ups**

Run all animal tests; expected pass. Inspect every detail strip at 1x, swim/hover GIFs and enlarged crops of fins, mouth and eyes. Compare against the reference board and approved prototypes. Confirm all seven animations read clearly, detail adds anatomy and no frame flickers into an unrelated shape. Regenerate after revisions.

- [x] **Step 5: Commit if authorised**

```bash
git add tools/sprite_art/clownfish_detail.py tools/sprite_art/clownfish_turns.py tools/sprite_art/tests/test_animals.py docs/art/review
git commit -m "art: anatomical detail clownfish animations"
```

### Task 4: Assemble the 42-File Clownfish Inventory

**Files:**
- Modify: `tools/sprite_art/clownfish.py`
- Modify: `tools/sprite_art/tests/test_animals.py`
- Generate: `assets/sprites/clownfish_*`

**Interfaces:**
- `create_assets() -> list[Asset]` produces three stages x seven animations x two sizes = 42 assets.
- Turn strips call turn drawers; all other strips call side drawers.

- [x] **Step 1: Add the failing inventory test**

```python
class ClownfishInventoryTests(unittest.TestCase):
    def test_exact_inventory(self):
        from tools.sprite_art.clownfish import create_assets
        assets = create_assets()
        self.assertEqual(len(assets), 42)
        names = {asset.filename for asset in assets}
        self.assertEqual(len(names), 42)
        for stage in STAGES:
            for animation in FRAME_COUNTS:
                for size in ("base", "detail"):
                    self.assertIn(f"clownfish_{stage}_{animation}_{size}.png", names)
```

Run it and confirm it fails if assembly is incomplete.

- [x] **Step 2: Replace the assembly module**

```python
from tools.sprite_art.clownfish_base import draw_base_side
from tools.sprite_art.clownfish_detail import draw_detail_side
from tools.sprite_art.clownfish_palette import FRAME_COUNTS, STAGES
from tools.sprite_art.clownfish_turns import draw_base_turn, draw_detail_turn
from tools.sprite_art.core import Asset


def create_assets():
    assets = []
    for stage in STAGES:
        for animation, count in FRAME_COUNTS.items():
            for size in ("base", "detail"):
                if animation == "turn":
                    drawer = draw_base_turn if size == "base" else draw_detail_turn
                    frames = tuple(drawer(stage, index) for index in range(count))
                else:
                    drawer = draw_base_side if size == "base" else draw_detail_side
                    frames = tuple(drawer(stage, animation, index) for index in range(count))
                assets.append(Asset(
                    f"clownfish_{stage}_{animation}_{size}.png",
                    STAGES[stage][f"{size}_cell"],
                    frames,
                ))
    return assets
```

- [x] **Step 3: Generate and audit**

Run `python3 tools/generate_sprites.py --group clownfish --review`, then `python3 tools/generate_sprites.py --group clownfish --check`. Expected: 42 PNGs validated twice and the inventory test passes. Inspect `clownfish_base.png` and `clownfish_detail.png` end to end.

- [x] **Step 4: Commit if authorised**

```bash
git add tools/sprite_art/clownfish.py tools/sprite_art/tests/test_animals.py assets/sprites docs/art/review
git commit -m "art: regenerate complete clownfish cast"
```

### Task 5: Trochus and Copepod Refinement

**Files:**
- Create: `tools/sprite_art/small_animals_base.py`
- Create: `tools/sprite_art/small_animals_detail.py`
- Modify: `tools/sprite_art/small_animals.py`
- Modify: `tools/sprite_art/tests/test_animals.py`
- Generate: `assets/sprites/trochus_*`, `assets/sprites/copepod_*`, small-animal reviews

**Interfaces:**
- Produces: `draw_base_trochus(mode: str, index: int) -> Image.Image` and `draw_detail_trochus(mode: str, index: int) -> Image.Image`.
- Produces: `copepod_frames() -> tuple[Image.Image, Image.Image]` with two independent 6 x 5 detail frames.
- Modes remain `crawl`, `withdrawn`, `empty`; crawl has four frames and the others one.

- [x] **Step 1: Add failing small-animal tests**

```python
class SmallAnimalTests(unittest.TestCase):
    def test_inventory_and_hop_poses(self):
        from tools.sprite_art.small_animals import create_assets
        assets = create_assets()
        self.assertEqual(len(assets), 7)
        copepod = next(asset for asset in assets if asset.filename == "copepod_adult_hop_detail.png")
        self.assertEqual(copepod.frame_size, (6, 5))
        self.assertEqual(len(copepod.frames), 2)
        self.assertNotEqual(copepod.frames[0].tobytes(), copepod.frames[1].tobytes())
        self.assertFalse(any(asset.filename == "copepod_adult_hop_base.png" for asset in assets))

    def test_trochus_states_are_distinct(self):
        from tools.sprite_art.small_animals import create_assets
        assets = create_assets()
        for size in ("base", "detail"):
            withdrawn = next(asset for asset in assets if asset.filename == f"trochus_adult_withdrawn_{size}.png")
            empty = next(asset for asset in assets if asset.filename == f"trochus_adult_empty_{size}.png")
            self.assertNotEqual(withdrawn.frames[0].tobytes(), empty.frames[0].tobytes())
```

Run the tests; confirm failure before rewriting.

- [x] **Step 2: Redraw Trochus at both sizes**

Use the Trochus reference measurements. Base frames remain 28 x 24 with a roughly 20 px conical shell; detail frames remain 112 x 96 with an independently drawn roughly 80 px shell. Replace horizontal geometric bands with spiral cords that follow the cone, irregular cream/brown/purple pattern, a visible nacre aperture and a muscular foot. Withdrawn includes the operculum; empty has an unobstructed dark aperture and no foot.

Crawl foot-wave phases are `0, 1, 2, 3` along the foot, with shell lift base `0, 0, 1, 0` and detail `0, 1, 3, 1`. Keep the shell conical and the foot attached in all four frames.

- [x] **Step 3: Redraw the copepod hop**

Retain two 6 x 5 frames and at most four colours. Frame 1 is elongated with antennae and rear furca; frame 2 is tucked with a changed body/limb silhouette. Draw both maps explicitly. Do not add a base file.

- [x] **Step 4: Verify and inspect**

Run the small-animal tests and `python3 tools/generate_sprites.py --group small_animals --review`; expected seven validated PNGs and passing tests. Open both review sheets and the copepod at integer enlargement. Confirm crawl reads at base size, withdrawn/empty differ, and the copepod hop changes silhouette.

- [x] **Step 5: Commit if authorised**

```bash
git add tools/sprite_art/small_animals*.py tools/sprite_art/tests/test_animals.py assets/sprites docs/art/review
git commit -m "art: reference-led Trochus and copepod refinement"
```

### Task 6: Animal Acceptance and Before/After Audit

**Files:**
- Modify: `tools/sprite_art/review.py`
- Generate: `docs/art/review/clownfish_before_after_{base,detail}.png`, silhouette sheets, animation GIFs and review-only light sheets
- Modify: `docs/art/sprite-iteration-plan.md`

- [x] **Step 1: Produce before/after and silhouette sheets**

Load the original PNGs from git without restoring them into the working tree:

```bash
git show e1c3bb8:assets/sprites/clownfish_female_swim_detail.png > /tmp/clownfish_female_swim_detail_before.png
```

Use a Python/Pillow review composition that reads that temporary image and the new delivered strip, labels `before` and `after`, and writes below `docs/art/review/`. Repeat for juvenile turn base and each family contact sheet. Remove `/tmp/clownfish_female_swim_detail_before.png` after composition. Create silhouette sheets from the new female and juvenile swim/turn frames.

- [x] **Step 2: Produce review-only lighting derivatives**

Use `lighting_variants` from Plan 1 with blue `(0.42, 0.68, 1.00)` and moon `(0.10, 0.15, 0.28)` on representative female swim, juvenile turn, Trochus crawl and copepod compositions. Label them `review-only RGB multiplication; not simulation output`. Do not write them to `assets/sprites/`.

- [x] **Step 3: Run complete animal verification**

```bash
python3 -m unittest tools.sprite_art.tests.test_animals -v
python3 tools/generate_sprites.py --group clownfish --check
python3 tools/generate_sprites.py --group small_animals --check
```

Expected: all tests pass; 42 and seven PNGs validate with exact pixel equality. Inspect every base/detail contact sheet and GIF at actual base size and integer enlargement. Revise and regenerate until silhouette recognition, anatomy, loops, poses and close-up detail satisfy the design.

- [x] **Step 4: Update refinement status honestly**

Update `docs/art/sprite-iteration-plan.md` to record delivered refinements and audits. Retain an explicit pending item for representative assets under the real animal renderer. Do not claim that review-only multiplication proves final in-tank appearance.

- [x] **Step 5: Clean and commit if authorised**

Remove temporary probes and `__pycache__` directories created by Python. Confirm no world file changed. Then, if authorised:

```bash
git add tools/sprite_art assets/sprites docs/art
git commit -m "art: verify refined animal sprites and animations"
```
