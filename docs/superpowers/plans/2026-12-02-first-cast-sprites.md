# First-Cast Sprite Assets Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Produce and visually verify all 87 transparent pixel-art PNGs specified in `docs/superpowers/specs/2026-12-02-sprite-assets-design.md`.

**Architecture:** A small Python package authors animal, coral and surroundings sprites as independent base/detail RGBA frames. A single exporter assembles horizontal strips, validates every asset and writes review renders; asset-family modules contain only their own palettes, geometry and animation poses.

**Tech Stack:** Python 3.14.10, Pillow 12.3.0, RGBA PNG, nearest-neighbour review rendering.

## Global Constraints

- Follow `docs/art/sprite-brief.md` and the approved design spec exactly.
- Naturalistic side-on animals face right; use neutral white-light colours with no directional light, cast shadow, water tint or painted glow.
- Base and detail frames must be independently authored. Never derive one size from the other with `resize`, coordinate multiplication or a shared normalised drawing.
- Runtime PNGs have hard edges, binary alpha and at most 16 non-transparent RGB colours each.
- One file per animation, equal-size horizontal frames, and names ending in `_base.png` or `_detail.png`; glow layers insert `_glow` before the size.
- Deliver exactly 87 runtime PNGs in `assets/sprites/`; review images live only in `docs/art/review/`.
- Do not add third-party dependencies, test files or runtime/game integration.
- Do not make git commits unless the owner explicitly asks for them.

---

## File Structure

- Create `tools/sprite_art/core.py`: `Asset` type, pixel-map helper, strip export and technical validation.
- Create `tools/sprite_art/review.py`: labelled animation sheets and repeated-tile previews; nearest-neighbour scaling is allowed here only.
- Create `tools/sprite_art/clownfish.py`: all clownfish stages, poses and animation strips.
- Create `tools/sprite_art/small_animals.py`: Trochus and copepod artwork.
- Create `tools/sprite_art/pocillopora.py`: both colour forms, tissue, polyps, tips and registered glow layers.
- Create `tools/sprite_art/xenia.py`: stalk tiles, six-frame pulses and registered glow layers.
- Create `tools/sprite_art/surroundings.py`: lamp, rim and cabinet repeating strips.
- Create `tools/generate_sprites.py`: command-line entry point and family registry.
- Create `tools/sprite_art/__init__.py`: empty package marker.
- Generate `assets/sprites/*.png` and `docs/art/review/*.png`; do not hand-edit exported files.

### Task 1: Export, Validation and Review Foundation

**Files:**
- Create: `tools/sprite_art/__init__.py`
- Create: `tools/sprite_art/core.py`
- Create: `tools/sprite_art/review.py`
- Create: `tools/generate_sprites.py`

**Interfaces:**
- Produces: `Asset(filename: str, frame_size: tuple[int, int], frames: tuple[Image.Image, ...])`.
- Produces: `pixel_map(rows: Sequence[str], palette: Mapping[str, tuple[int, int, int]]) -> Image.Image`; `.` means transparent and every other key must exist in the palette.
- Produces: `validate_asset(asset: Asset) -> None`, raising `ValueError` with the filename and failed rule.
- Produces: `export_assets(assets: Sequence[Asset], output_dir: Path) -> None`.
- Produces: `write_review_sheets(assets: Sequence[Asset], review_dir: Path, group: str) -> None`, writing `{group}_base.png` and `{group}_detail.png` when those sizes exist.
- Produces: `write_tile_preview(asset: Asset, path: Path, repeat: tuple[int, int]) -> None` for periodic assets.

- [ ] **Step 1: Implement the asset model and strict validation**

Use this complete model as the foundation:

```python
from dataclasses import dataclass
from pathlib import Path
import re
from typing import Mapping, Sequence
from PIL import Image

RGB = tuple[int, int, int]

@dataclass(frozen=True)
class Asset:
    filename: str
    frame_size: tuple[int, int]
    frames: tuple[Image.Image, ...]


def pixel_map(rows: Sequence[str], palette: Mapping[str, RGB]) -> Image.Image:
    if not rows or len({len(row) for row in rows}) != 1:
        raise ValueError("pixel map must be rectangular and nonempty")
    image = Image.new("RGBA", (len(rows[0]), len(rows)))
    for y, row in enumerate(rows):
        for x, key in enumerate(row):
            if key != ".":
                if key not in palette:
                    raise ValueError(f"unknown palette key: {key}")
                image.putpixel((x, y), (*palette[key], 255))
    return image


def validate_asset(asset: Asset) -> None:
    if not re.fullmatch(r"[a-z0-9_]+_(?:base|detail)\.png", asset.filename):
        raise ValueError(f"{asset.filename}: invalid filename")
    if not asset.frames:
        raise ValueError(f"{asset.filename}: no frames")
    width, height = asset.frame_size
    if width <= 0 or height <= 0:
        raise ValueError(f"{asset.filename}: invalid frame size")
    for frame in asset.frames:
        if frame.mode != "RGBA" or frame.size != asset.frame_size:
            raise ValueError(f"{asset.filename}: inconsistent RGBA frame")
        if frame.getchannel("A").getextrema() not in {(0, 0), (255, 255), (0, 255)}:
            raise ValueError(f"{asset.filename}: partial alpha")
        if any(alpha not in (0, 255) for alpha in frame.getchannel("A").getdata()):
            raise ValueError(f"{asset.filename}: partial alpha")
        colours = {pixel[:3] for pixel in frame.getdata() if pixel[3] == 255}
        if len(colours) > 16:
            raise ValueError(f"{asset.filename}: {len(colours)} colours")
```

- [ ] **Step 2: Implement horizontal export and post-write validation**

`export_assets` must reject duplicate filenames, validate in memory, create the output directory, paste frames at `(index * width, 0)`, save without resampling and reopen each file. Confirm the reopened image is RGBA, has size `(width * len(frames), height)`, and contains exactly the source pixels. The CLI returns a nonzero status by allowing validation exceptions to propagate.

- [ ] **Step 3: Implement review rendering without changing runtime assets**

Use `Image.Resampling.NEAREST` only inside `review.py`. Label each row with its filename using Pillow's default bitmap font on a neutral dark background. Use 4x display scale for base sprites and 1x for detail sprites. For tile previews, repeat the first frame before display scaling so edge continuity is visible. Keep review backgrounds out of `assets/sprites/`.

- [ ] **Step 4: Implement the command-line registry**

The entry point accepts `--group` with choices `clownfish`, `small_animals`, `pocillopora`, `xenia` and `surroundings`, plus `--review`. With no `--group`, load every family. Use this registry contract:

```python
GROUP_LOADERS = {
    "clownfish": ("tools.sprite_art.clownfish", "create_assets"),
    "small_animals": ("tools.sprite_art.small_animals", "create_assets"),
    "pocillopora": ("tools.sprite_art.pocillopora", "create_assets"),
    "xenia": ("tools.sprite_art.xenia", "create_assets"),
    "surroundings": ("tools.sprite_art.surroundings", "create_assets"),
}
EXPECTED_COUNTS = {
    "clownfish": 42,
    "small_animals": 7,
    "pocillopora": 24,
    "xenia": 8,
    "surroundings": 6,
}
```

Dynamically import the selected loader, call its `create_assets() -> list[Asset]`, enforce its expected count and export to `assets/sprites/`. With `--review`, call the review writer and make 3 x 3 previews for tissue, 1 x 3 for vertical stalks and 3 x 1 for horizontal surroundings.

- [ ] **Step 5: Exercise the foundation with an in-memory asset**

Run:

```bash
python3 - <<'PY'
from pathlib import Path
from tempfile import TemporaryDirectory
from tools.sprite_art.core import Asset, export_assets, pixel_map
asset = Asset("probe_adult_idle_base.png", (2, 2), (pixel_map(("o.", ".o"), {"o": (200, 100, 50)}),) * 2)
with TemporaryDirectory() as directory:
    export_assets([asset], Path(directory))
print("foundation probe passed")
PY
```

Expected: `foundation probe passed`. Remove no files manually because the temporary directory cleans itself up.

### Task 2: Ocellaris Clownfish Family

**Files:**
- Create: `tools/sprite_art/clownfish.py`
- Generate: `assets/sprites/clownfish_*.png`
- Generate: `docs/art/review/clownfish_base.png`, `docs/art/review/clownfish_detail.png`

**Interfaces:**
- Consumes: `Asset`, `pixel_map` from Task 1.
- Produces: `create_assets() -> list[Asset]` containing exactly 42 assets.

- [ ] **Step 1: Define exact stage geometry, palettes and frame counts**

```python
STAGES = {
    "juvenile": {"body": (17, 68), "base_cell": (24, 16), "detail_cell": (96, 64)},
    "male": {"body": (43, 172), "base_cell": (52, 32), "detail_cell": (208, 128)},
    "female": {"body": (60, 240), "base_cell": (68, 40), "detail_cell": (272, 160)},
}
FRAME_COUNTS = {"swim": 6, "hover": 4, "turn": 3, "bite": 3, "dart": 2, "rest": 2, "dead": 1}
```

Use at most 14 opaque colours: dark brown-black, fin-edge brown, deep orange, body orange, light orange, three muted orange shading tones, warm white, white shadow, three bar-edge tones and eye black. Keep resting variants within the same 16-colour budget.

- [ ] **Step 2: Draw the base animations as hand-authored pixel maps**

Provide separate maps for each stage and animation. Use the eye, lips, three white bars and tail root as registration landmarks. The swim sequence uses tail offsets `-2, -1, 0, 2, 1, 0` scaled down to one pixel for juveniles; hover changes only pectoral/dorsal fins; turn narrows the body to a front view; bite opens the rightmost mouth pixels; dart extends the body and tucks fins; dead is belly-up. Do not translate the whole sprite to fake fin motion.

- [ ] **Step 3: Draw detail animations independently**

Use hard-edged `ImageDraw` polygons and ellipses with detail-specific coordinates, then place individual fin-ray, gill, scale-edge and bar-edge pixels. Draw the three views in `turn` explicitly. Add juvenile eye proportions, male slimness and female fullness rather than enlarging base maps. Do not call a shared base geometry function with multiplied coordinates.

- [ ] **Step 4: Generate and technically verify all 42 strips**

Run: `python3 tools/generate_sprites.py --group clownfish --review`

Expected: `clownfish: 42 PNGs validated` and no exception. Confirm each animation has the exact frame count from `FRAME_COUNTS` at both sizes.

- [ ] **Step 5: Visually inspect and refine**

Open both review sheets with `ReadMediaFile`, plus `clownfish_female_swim_detail.png` and `clownfish_juvenile_turn_base.png`. Verify species recognition, exact three-bar pattern, right-facing anatomy, readable motion, stable registration and belly-up death. Revise the responsible source frames and rerun Step 4 until the images pass.

### Task 3: Trochus and Copepod

**Files:**
- Create: `tools/sprite_art/small_animals.py`
- Generate: `assets/sprites/trochus_*.png`, `assets/sprites/copepod_*.png`
- Generate: `docs/art/review/small_animals_base.png`, `docs/art/review/small_animals_detail.png`

**Interfaces:**
- Consumes: `Asset`, `pixel_map` from Task 1.
- Produces: `create_assets() -> list[Asset]` containing 6 Trochus and 1 copepod asset.

- [ ] **Step 1: Draw Trochus base frames**

Use 28 x 24 cells and an approximately 20 px-wide conical shell. In four crawl frames, move a one-pixel foot-wave boundary and shift shell pattern registration by no more than one pixel. Withdrawn shows the operculum; empty shows a dark unobstructed aperture and no foot. Use cream, tan, brown and muted purple with no more than 12 colours.

- [ ] **Step 2: Draw Trochus detail frames independently**

Use 112 x 96 cells and an approximately 80 px shell. Place spiral cords, aperture nacre and foot texture with detail-specific polygons and pixel clusters. Preserve the same four crawl poses without resampling or multiplying base coordinates.

- [ ] **Step 3: Draw the two-frame detail copepod**

Create `copepod_adult_hop_detail.png` with two 6 x 5 cells. Frame one has an elongated roughly 4 px body, antennae and forked rear; frame two tucks the body and limbs for a hop. Use at most four opaque colours and no base file.

- [ ] **Step 4: Generate and inspect**

Run: `python3 tools/generate_sprites.py --group small_animals --review`

Expected: `small_animals: 7 PNGs validated`. Inspect both sheets and the actual two-frame copepod PNG. Confirm the shell remains conical rather than spiral-flat, crawl motion reads at base size, withdrawn and empty states differ, and the copepod silhouette changes. Refine and regenerate if needed.

### Task 4: Pocillopora Colour Forms and Glow

**Files:**
- Create: `tools/sprite_art/pocillopora.py`
- Generate: `assets/sprites/pocillopora_*.png`
- Generate: `docs/art/review/pocillopora_base.png`, `docs/art/review/pocillopora_detail.png`, and tiled tissue previews

**Interfaces:**
- Consumes: `Asset`, `pixel_map` from Task 1.
- Produces: `create_assets() -> list[Asset]` containing exactly 24 assets.
- Produces: for each form and size, aligned `tissue`, `polyp`, `tip` assets and three `_glow` counterparts.

- [ ] **Step 1: Define colour-specific palettes and geometry**

Use `pink` and `green` in filenames. Pink tissue is dusty rose with orange-red fluorescence; green tissue is muted olive with green fluorescence. Normal and glow assets must be constructed from the same frame masks so every glowing pixel is opaque in the colour frame and every non-glow pixel is transparent in the glow frame.

- [ ] **Step 2: Draw periodic tissue and independent detail tissue**

Base tissue is 16 x 16 and detail is 64 x 64. Place granular clusters with wrapped copies at `x ± width` and `y ± height` whenever a cluster crosses an edge. Inspect a 3 x 3 repeat; avoid high-contrast isolated pixels and obvious repeated focal motifs. Do not generate detail by scaling base.

- [ ] **Step 3: Draw polyps and rounded tips**

Polyps have two frames, extended then withdrawn, in 3 x 3 base and 12 x 12 detail cells. Tips are one frame, 8 x 8 base and 32 x 32 detail, with lighter living growth tips and small polyp apertures. Keep all eight tentacle directions suggested in the detail extended polyp while preserving the tiny base silhouette.

- [ ] **Step 4: Generate, validate and visually inspect**

Run: `python3 tools/generate_sprites.py --group pocillopora --review`

Expected: `pocillopora: 24 PNGs validated`. Open normal/glow review sheets and 3 x 3 tissue previews. Check both colour forms, frame dimensions, polyp state differences, rounded tips, exact glow registration and seamless tissue. Refine and regenerate if needed.

### Task 5: Pulsing Xenia and Glow

**Files:**
- Create: `tools/sprite_art/xenia.py`
- Generate: `assets/sprites/xenia_*.png`
- Generate: `docs/art/review/xenia_base.png`, `docs/art/review/xenia_detail.png`, and stalk repeat previews

**Interfaces:**
- Consumes: `Asset`, `pixel_map` from Task 1.
- Produces: `create_assets() -> list[Asset]` containing exactly 8 assets.

- [ ] **Step 1: Draw vertically periodic stalks**

Use 6 x 12 base and 24 x 48 detail cells with cream/pale-pink stalk tissue. Wrap every edge-crossing cluster by the cell height. Add restrained green fluorescence only to selected tissue pixels and use the same mask for the glow tile.

- [ ] **Step 2: Draw the six-frame pulse at both sizes**

Use 12 x 12 base and 48 x 48 detail cells. The pose sequence is `half_open`, `open`, `fully_extended`, `half_closed`, `closed_fist`, `reopening`. Draw eight feathery tentacles explicitly in detail; use clustered paired pixels to suggest all eight at base. The last pose leads back to the first without a positional jump.

- [ ] **Step 3: Generate aligned glow and inspect motion**

Run: `python3 tools/generate_sprites.py --group xenia --review`

Expected: `xenia: 8 PNGs validated`. Inspect all six frames side by side at both sizes, the glow overlays and 1 x 3 stalk previews. Confirm eight-tentacle anatomy, a readable pulse, stable stalk attachment, no vertical seam and exact glow registration. Refine and regenerate if needed.

### Task 6: Tank Surroundings

**Files:**
- Create: `tools/sprite_art/surroundings.py`
- Generate: `assets/sprites/surroundings_*.png`
- Generate: `docs/art/review/surroundings_base.png`, `docs/art/review/surroundings_detail.png`, and horizontal repeat previews

**Interfaces:**
- Consumes: `Asset` and drawing primitives from Task 1.
- Produces: `create_assets() -> list[Asset]` containing exactly 6 assets.

- [ ] **Step 1: Draw the base lamp, rim and cabinet**

Use single frames of 120 x 30, 32 x 6 and 120 x 240 respectively. The lamp has a slim dark housing, vents and brackets; the rim is narrow dark glass/metal; the cabinet has charcoal-brown door panels, seams and small handles. Wrap geometry across the left/right boundary and keep contrast below the livestock.

- [ ] **Step 2: Draw detail surroundings independently**

Use 480 x 120, 128 x 24 and 480 x 960 cells. Add material texture, panel bevels and hardware using detail-specific coordinates, not enlarged base pixels. Keep the cabinet quiet and free of directional lighting.

- [ ] **Step 3: Generate and inspect horizontal repeats**

Run: `python3 tools/generate_sprites.py --group surroundings --review`

Expected: `surroundings: 6 PNGs validated`. Inspect each 3 x 1 preview at both sizes. Confirm no seam, a 30 px base lamp height, 6 px base rim height, 240 px base cabinet height and readable door seams. Refine and regenerate if needed.

### Task 7: Complete Delivery Verification

**Files:**
- Verify: `assets/sprites/*.png`
- Verify: `docs/art/review/*.png`
- Modify only if inspection exposes artwork issues: the responsible module under `tools/sprite_art/`

**Interfaces:**
- Consumes: every family loader and validator from Tasks 1-6.
- Produces: the complete 87-PNG delivery and reproducible review renders.

- [ ] **Step 1: Regenerate the entire set from source**

Run: `python3 tools/generate_sprites.py --review`

Expected final lines:

```text
clownfish: 42 PNGs validated
small_animals: 7 PNGs validated
pocillopora: 24 PNGs validated
xenia: 8 PNGs validated
surroundings: 6 PNGs validated
total: 87 PNGs validated
```

- [ ] **Step 2: Audit filenames, counts, alpha and colours independently of export**

Run a Python script that builds the expected filename set from the spec's stage, animation, colour-form, glow and size lists, compares it with `Path("assets/sprites").glob("*.png")`, and opens every file with Pillow. Assert RGBA mode, alpha values restricted to 0/255, at most 16 opaque RGB colours, no extra/missing files and the exact total of 87. Expected output: `independent audit: 87 files passed`.

- [ ] **Step 3: Inspect the delivered artwork end to end**

Use `ReadMediaFile` on every family/size review sheet and every periodic preview. Additionally open the largest clownfish strip, smallest copepod strip, one normal/glow pair for each coral form and the cabinet detail tile. Confirm visual quality and all requirements in the original brief, not merely successful Python execution.

- [ ] **Step 4: Check repository cleanliness**

Run `git status --short`. Retain the requested source, spec, plan, sprite PNGs and review PNGs. Remove only temporary probes or logs created during this work. Do not commit unless the owner explicitly requests a commit. Report the final file count, output locations and any verification that could not be completed.
