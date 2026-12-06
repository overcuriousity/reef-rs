# Coral Art and Pipeline Rewrite Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Replace the asset pipeline's drawing foundation and deliver the revised Pocillopora, xenia, motes, symbiont, reference, assembly and review-only lighting artwork.

**Architecture:** A strict `Asset` model exports horizontal RGBA strips and supports sprites, masks, swatches and shop art without weakening validation. Coral drawing is split into surfaces and motion pieces; base and detail functions contain independent geometry. Review composition and colour multiplication never write into runtime asset directories.

**Tech Stack:** Python 3, Pillow 12, `unittest`, RGBA PNG and animated GIF. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-05-sprite-refinement-stage2-design.md`; governing brief `docs/art/sprite-brief.md`, Tasks 1 to 4.

## Global Constraints

- Rewrite first-pass drawing geometry; do not retain weak shapes merely because they exist.
- Base and detail artwork is independent: no `resize`, coordinate multiplication or shared normalised geometry in runtime drawing modules.
- Runtime PNGs use binary alpha and at most 16 opaque RGB colours. Only green Pocillopora receives glow masks.
- Neutral runtime art has no directional light, cast shadow, water tint or painted emission.
- Review-only blue and moon images live below `docs/art/review/`; runtime sprites remain neutral.
- Every reference has source URL, creator where available, licence, access date and a note describing its use. Task 1's branch sheet must include a reusable Pocillopora photograph.
- Do not change Rust, client, server, simulation or world files.
- Commit commands below require explicit owner authorisation before they are run.

## File Structure

- `tools/sprite_art/core.py`: asset model, strip assembly, validation and exact export.
- `tools/sprite_art/pocillopora_surfaces.py`: tissue, vertical/45-degree tips, skeleton and swatches.
- `tools/sprite_art/pocillopora_polyps.py`: four extension frames and three leans.
- `tools/sprite_art/pocillopora.py`: Pocillopora inventory assembly.
- `tools/sprite_art/xenia_surfaces.py`: stalk tile, base and top.
- `tools/sprite_art/xenia_polyps.py`: pulse and bud strips.
- `tools/sprite_art/xenia.py`: xenia inventory assembly.
- `tools/sprite_art/motes.py`: eight independently drawn designs at two sizes.
- `tools/sprite_art/review.py`: contact sheets, repeats, assemblies, GIFs and review-only lighting.
- `tools/sprite_art/references.py`: reference manifest loading and required-field validation.
- `tools/sprite_art/tests/test_core.py`: export and validation unit tests.
- `tools/sprite_art/tests/test_coral.py`: coral counts, geometry, masks, anchors and periodicity tests.
- `tools/generate_sprites.py`: family registry, output routing, full inventory check and `--check` mode.
- `docs/art/review/references/sources.md`: reference manifest.
- `docs/art/review/`: regenerated coral reviews and previews.

---

### Task 1: Strict Asset Foundation and Read-Only Checking

**Files:**
- Modify: `tools/sprite_art/core.py`
- Create: `tools/sprite_art/tests/__init__.py`
- Create: `tools/sprite_art/tests/test_core.py`
- Modify: `tools/generate_sprites.py`

**Interfaces:**
- Produces: `Asset(filename: str, frame_size: tuple[int, int], frames: tuple[Image.Image, ...], max_colours: int = 16, kind: str = "sprite", anchors: tuple[tuple[int, int], ...] | None = None)`.
- Produces: `strip(asset: Asset) -> Image.Image`, `validate_asset(asset: Asset) -> None`, `export_assets(assets, output_dir: Path) -> None`.
- Produces: `check_assets(assets, output_dir: Path) -> None`, which performs a byte-for-byte pixel comparison without writing.
- `kind` is `sprite`, `swatch` or `shop`. Sprites require `_base.png` or `_detail.png`; swatches require `_symbiont_swatch.png`; shop filenames permit the documented portraits and origin vignettes.

- [x] **Step 1: Write failing foundation tests**

Create `tools/sprite_art/tests/test_core.py`:

```python
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from PIL import Image

from tools.sprite_art.core import Asset, check_assets, export_assets, pixel_map, strip


class AssetTests(unittest.TestCase):
    def asset(self, **changes):
        values = dict(
            filename="probe_adult_idle_base.png",
            frame_size=(2, 2),
            frames=(pixel_map(("o.", ".o"), {"o": (200, 100, 50)}),) * 2,
        )
        values.update(changes)
        return Asset(**values)

    def test_strip_joins_frames_horizontally(self):
        self.assertEqual(strip(self.asset()).size, (4, 2))

    def test_export_and_read_only_check_round_trip(self):
        with TemporaryDirectory() as directory:
            export_assets([self.asset()], Path(directory))
            check_assets([self.asset()], Path(directory))
            with Image.open(Path(directory) / "probe_adult_idle_base.png") as image:
                self.assertEqual(image.size, (4, 2))

    def test_check_detects_changed_pixels(self):
        with TemporaryDirectory() as directory:
            path = Path(directory)
            export_assets([self.asset()], path)
            changed = Image.new("RGBA", (4, 2), (1, 2, 3, 255))
            changed.save(path / "probe_adult_idle_base.png")
            with self.assertRaisesRegex(ValueError, "pixels changed"):
                check_assets([self.asset()], path)

    def test_partial_alpha_is_rejected(self):
        frame = Image.new("RGBA", (2, 2), (1, 2, 3, 128))
        with self.assertRaisesRegex(ValueError, "partial alpha"):
            strip(self.asset(frames=(frame,)))

    def test_colour_limit_covers_the_whole_strip(self):
        frames = tuple(
            pixel_map((("o",),), {"o": (index, 0, 0)}) for index in range(17)
        )
        asset = self.asset(frame_size=(1, 1), frames=frames)
        with self.assertRaisesRegex(ValueError, "17 colours"):
            strip(asset)

    def test_swatch_and_shop_names_are_explicit_kinds(self):
        frame = Image.new("RGBA", (1, 1), (10, 20, 30, 255))
        strip(Asset("pocillopora_pink_symbiont_swatch.png", (1, 1), (frame,), kind="swatch"))
        strip(Asset("pocillopora_origin.png", (1, 1), (frame,), kind="shop"))
        with self.assertRaisesRegex(ValueError, "invalid filename"):
            strip(Asset("pocillopora_origin.png", (1, 1), (frame,)))

    def test_anchor_count_matches_frames(self):
        with self.assertRaisesRegex(ValueError, "anchor count"):
            strip(self.asset(anchors=((1, 1),)))
```

Run: `python3 -m unittest tools.sprite_art.tests.test_core -v`

Expected: failures because `check_assets`, `strip`, `kind` and `anchors` do not exist.

- [x] **Step 2: Replace the core with strict validation**

Use this complete implementation:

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
    max_colours: int = 16
    kind: str = "sprite"
    anchors: tuple[tuple[int, int], ...] | None = None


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
    patterns = {
        "sprite": r"[a-z0-9_]+_(?:base|detail)\.png",
        "swatch": r"[a-z0-9_]+_symbiont_swatch\.png",
        "shop": r"[a-z0-9_]+\.png",
    }
    if asset.kind not in patterns or not re.fullmatch(patterns[asset.kind], asset.filename):
        raise ValueError(f"{asset.filename}: invalid filename or kind")
    if not asset.frames:
        raise ValueError(f"{asset.filename}: no frames")
    width, height = asset.frame_size
    if width <= 0 or height <= 0:
        raise ValueError(f"{asset.filename}: invalid frame size")
    if asset.anchors is not None and len(asset.anchors) != len(asset.frames):
        raise ValueError(f"{asset.filename}: anchor count does not match frames")
    colours: set[RGB] = set()
    for frame in asset.frames:
        if frame.mode != "RGBA" or frame.size != asset.frame_size:
            raise ValueError(f"{asset.filename}: inconsistent RGBA frame")
        if any(value not in (0, 255) for value in frame.getchannel("A").getdata()):
            raise ValueError(f"{asset.filename}: partial alpha")
        colours.update(pixel[:3] for pixel in frame.getdata() if pixel[3] == 255)
    if len(colours) > asset.max_colours:
        raise ValueError(f"{asset.filename}: {len(colours)} colours")


def strip(asset: Asset) -> Image.Image:
    validate_asset(asset)
    width, height = asset.frame_size
    sheet = Image.new("RGBA", (width * len(asset.frames), height))
    for index, frame in enumerate(asset.frames):
        sheet.paste(frame, (index * width, 0))
    return sheet


def export_assets(assets: Sequence[Asset], output_dir: Path) -> None:
    filenames = [asset.filename for asset in assets]
    if len(filenames) != len(set(filenames)):
        raise ValueError("duplicate asset filename")
    output_dir.mkdir(parents=True, exist_ok=True)
    for asset in assets:
        sheet = strip(asset)
        path = output_dir / asset.filename
        sheet.save(path, format="PNG", optimize=False)
        with Image.open(path) as reopened:
            reopened.load()
            if reopened.mode != "RGBA" or reopened.size != sheet.size:
                raise ValueError(f"{asset.filename}: exported format changed")
            if reopened.tobytes() != sheet.tobytes():
                raise ValueError(f"{asset.filename}: exported pixels changed")


def check_assets(assets: Sequence[Asset], output_dir: Path) -> None:
    expected = {asset.filename: asset for asset in assets}
    if len(expected) != len(assets):
        raise ValueError("duplicate asset filename")
    actual = {path.name for path in output_dir.glob("*.png")}
    if actual != expected.keys():
        missing = sorted(expected.keys() - actual)
        extra = sorted(actual - expected.keys())
        raise ValueError(f"inventory mismatch: missing={missing}, extra={extra}")
    for filename, asset in expected.items():
        sheet = strip(asset)
        with Image.open(output_dir / filename) as reopened:
            reopened.load()
            if reopened.mode != "RGBA" or reopened.size != sheet.size:
                raise ValueError(f"{filename}: exported format changed")
            if reopened.tobytes() != sheet.tobytes():
                raise ValueError(f"{filename}: exported pixels changed")
```

- [x] **Step 3: Add CLI checking and final family counts**

In `tools/generate_sprites.py`, import `check_assets`, add `parser.add_argument("--check", action="store_true")`, route groups to `assets/shop` only for a future `shop` group and all others to `assets/sprites`, and call `check_assets` instead of `export_assets` when `--check` is set. Use these final counts so later plans cannot silently drift:

```python
EXPECTED_COUNTS = {
    "clownfish": 42,
    "small_animals": 7,
    "pocillopora": 38,
    "xenia": 14,
    "motes": 16,
    "surroundings": 10,
    "symbionts": 3,
    "shop": 12,
}
GROUP_LOADERS = {
    "clownfish": ("tools.sprite_art.clownfish", "create_assets"),
    "small_animals": ("tools.sprite_art.small_animals", "create_assets"),
    "pocillopora": ("tools.sprite_art.pocillopora", "create_assets"),
    "xenia": ("tools.sprite_art.xenia", "create_assets"),
    "motes": ("tools.sprite_art.motes", "create_assets"),
    "surroundings": ("tools.sprite_art.surroundings", "create_assets"),
    "symbionts": ("tools.sprite_art.pocillopora_surfaces", "create_symbionts"),
    "shop": ("tools.sprite_art.shop", "create_assets"),
}
```

Keep `--group` choices synchronised with `GROUP_LOADERS`. Until later plans add their modules, run only existing animal groups or the new groups completed in this plan; the final audit runs after all four plans.

- [x] **Step 4: Verify the foundation**

Run: `python3 -m unittest tools.sprite_art.tests.test_core -v`

Expected: seven tests pass. Run `python3 tools/generate_sprites.py --group clownfish --check`; expected: `clownfish: 42 PNGs validated` and no writes.

- [x] **Step 5: Commit if authorised**

```bash
git add tools/sprite_art/core.py tools/sprite_art/tests tools/generate_sprites.py
git commit -m "art: strict sprite export and read-only validation"
```

### Task 2: Species References and Traceable Palettes

**Files:**
- Create: `tools/sprite_art/references.py`
- Create: `tools/sprite_art/tests/test_references.py`
- Create: `docs/art/review/references/sources.md`
- Create: `docs/art/review/references/*.png`

**Interfaces:**
- Produces: `load_manifest(path: Path) -> list[dict[str, str]]`.
- Required manifest fields: `id`, `species`, `source_url`, `creator`, `licence`, `accessed`, `local_file`, `features_used`.

- [x] **Step 1: Write the failing manifest test**

```python
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from tools.sprite_art.references import load_manifest


class ReferenceTests(unittest.TestCase):
    def test_every_reference_has_reuse_and_use_metadata(self):
        with TemporaryDirectory() as directory:
            path = Path(directory) / "sources.md"
            path.write_text(
                "| id | species | source_url | creator | licence | accessed | local_file | features_used |\n"
                "|---|---|---|---|---|---|---|---|\n"
                "| poc-1 | pocillopora | https://example.org/poc | A. Diver | CC BY-SA 4.0 | 2026-12-05 | poc.png | corallites and branch tips |\n"
            )
            self.assertEqual(load_manifest(path)[0]["id"], "poc-1")
            path.write_text(path.read_text().replace("CC BY-SA 4.0", ""))
            with self.assertRaisesRegex(ValueError, "licence"):
                load_manifest(path)
```

Run: `python3 -m unittest tools.sprite_art.tests.test_references -v`; expect failure because the module does not exist.

- [x] **Step 2: Implement strict Markdown-table loading**

```python
from pathlib import Path

FIELDS = ("id", "species", "source_url", "creator", "licence", "accessed", "local_file", "features_used")


def load_manifest(path: Path) -> list[dict[str, str]]:
    lines = [line.strip() for line in path.read_text().splitlines() if line.startswith("|")]
    if len(lines) < 3:
        raise ValueError("reference manifest has no entries")
    header = tuple(cell.strip() for cell in lines[0].strip("|").split("|"))
    if header != FIELDS:
        raise ValueError("reference manifest columns do not match required fields")
    records = []
    for line in lines[2:]:
        values = [cell.strip() for cell in line.strip("|").split("|")]
        record = dict(zip(FIELDS, values, strict=True))
        for field in FIELDS:
            if not record[field]:
                raise ValueError(f"reference {record.get('id', '?')}: missing {field}")
        if record["licence"].lower() in {"unknown", "all rights reserved"}:
            raise ValueError(f"reference {record['id']}: licence does not permit inclusion")
        records.append(record)
    return records
```

- [x] **Step 3: Collect reusable references**

Search Wikimedia Commons and other clearly licensed sources for each species named in the design. Use searches including `Amphiprion ocellaris side front mouth`, `Trochus shell aperture crawling`, `Tisbe copepod microscopy`, `Pocillopora damicornis corallites branch`, and `Xenia octocoral polyps stalk`. Fetch the source pages, verify the stated licence on each page, and record the actual URLs and access date. Include at least one Pocillopora branch photograph whose licence permits redistribution. Create nearest-neighbour reference boards with labels linking each image to its manifest `id`.

- [x] **Step 4: Validate references**

Run: `python3 -m unittest tools.sprite_art.tests.test_references -v` and then load `docs/art/review/references/sources.md` with `load_manifest`. Expected: one test passes and every reference record loads. Open every board with `ReadMediaFile`; confirm the required anatomy is visible and the Pocillopora branch photograph is present.

- [x] **Step 5: Commit if authorised**

```bash
git add tools/sprite_art/references.py tools/sprite_art/tests/test_references.py docs/art/review/references
git commit -m "art: licensed species reference boards"
```

### Task 3: Pocillopora Surfaces, Tips, Skeleton and Symbionts

**Files:**
- Create: `tools/sprite_art/pocillopora_surfaces.py`
- Create: `tools/sprite_art/tests/test_coral.py`
- Modify: `tools/sprite_art/pocillopora.py`
- Generate: `assets/sprites/pocillopora_*`, `assets/sprites/*_symbiont_swatch.png`
- Generate: `docs/art/review/pocillopora_branch_{base,detail}.png`

**Interfaces:**
- Produces: `create_surface_assets() -> list[Asset]` with 20 files: tissue 6, vertical tips 6, two-frame tip45 strips 6, skeleton 2.
- Produces: `create_symbionts() -> list[Asset]` with pink Pocillopora, green Pocillopora and xenia swatches.
- `tip45` frame order is up-left, up-right. Glow mask alpha is nonzero only where the matching colour frame is opaque.

- [x] **Step 1: Add failing surface tests**

```python
import unittest
from tools.sprite_art.pocillopora_surfaces import create_surface_assets, create_symbionts


class SurfaceTests(unittest.TestCase):
    def setUp(self):
        self.assets = create_surface_assets()
        self.by_name = {asset.filename: asset for asset in self.assets}

    def test_surface_inventory_and_tip_frames(self):
        self.assertEqual(len(self.assets), 20)
        for form in ("pink", "green"):
            for size, cell in (("base", (8, 8)), ("detail", (32, 32))):
                asset = self.by_name[f"pocillopora_{form}_tip45_{size}.png"]
                self.assertEqual(asset.frame_size, cell)
                self.assertEqual(len(asset.frames), 2)
                self.assertNotEqual(asset.frames[0].tobytes(), asset.frames[1].tobytes())

    def test_only_green_has_glow(self):
        glows = [name for name in self.by_name if "_glow_" in name]
        self.assertEqual(len(glows), 6)
        self.assertTrue(all(name.startswith("pocillopora_green_") for name in glows))

    def test_tissue_has_three_near_host_tones_at_base(self):
        for form in ("pink", "green"):
            asset = self.by_name[f"pocillopora_{form}_tissue_base.png"]
            colours = {pixel[:3] for pixel in asset.frames[0].getdata() if pixel[3]}
            self.assertLessEqual(len(colours), 3)
            self.assertGreaterEqual(len(colours), 2)

    def test_skeleton_and_swatches(self):
        self.assertEqual(self.by_name["pocillopora_skeleton_tile_base.png"].frame_size, (16, 16))
        self.assertEqual(self.by_name["pocillopora_skeleton_tile_detail.png"].frame_size, (64, 64))
        self.assertEqual(len(create_symbionts()), 3)
        self.assertTrue(all(asset.kind == "swatch" for asset in create_symbionts()))
```

Run: `python3 -m unittest tools.sprite_art.tests.test_coral.SurfaceTests -v`; expect import failure.

- [x] **Step 2: Implement independent surface geometry**

Use host-only palettes with no brown symbiont cast:

```python
PALETTES = {
    "pink": {"base": (183, 105, 124), "mid": (199, 126, 140), "light": (222, 158, 165), "pit": (145, 79, 99), "glow": (255, 255, 255)},
    "green": {"base": (96, 145, 79), "mid": (119, 166, 94), "light": (157, 192, 119), "pit": (69, 112, 60), "glow": (255, 255, 255)},
}
SKELETON = {"base": (218, 211, 190), "mid": (235, 229, 208), "pit": (181, 177, 160)}
SYMBIONTS = {
    "pocillopora_pink": (139, 102, 55),
    "pocillopora_green": (139, 102, 55),
    "xenia_cream": (177, 145, 96),
}
BASE_PITS = ((2, 3), (6, 2), (11, 4), (14, 7), (4, 8), (8, 10), (1, 13), (12, 14))
DETAIL_PITS = tuple((x, y) for y, row in enumerate((
    3, 11, 20, 29, 37, 46, 55, 62)) for x in ((row * 7) % 61 + 1, (row * 13 + 17) % 61 + 1))
DETAIL_WARTS = ((9, 8, 3), (27, 6, 4), (46, 13, 3), (17, 25, 4), (38, 31, 3), (57, 38, 4), (7, 47, 3), (27, 54, 4), (48, 58, 3))
```

`draw_tissue(form, size)` fills with `base`, places `mid`/`light` one-pixel clusters at base and low wrapped ellipses at detail, then cuts `pit` pixels. Base uses `BASE_PITS` only as near-tone variation, never black dots. Detail uses `DETAIL_WARTS` and 3-pixel-wide `DETAIL_PITS`; wrap every edge-crossing cluster in both axes. `draw_tip(form, size, angle)` uses separate base/detail cap coordinates: base vertical cap occupies x=1..6 and y=0..7; detail vertical cap occupies x=5..26 and y=0..31; base 45-degree caps use opposite diagonal stair steps; detail 45-degree caps use independently placed stepped rows. No outline colour is drawn. `draw_skeleton(size)` repeats the same pit scale with `SKELETON`, independently at both sizes.

Create assets with `Asset` and use `kind="swatch"` for one-frame 8 x 8 symbiont images. Record that swatches are artistic display choices informed by the collected host/symbiont references, not measured reflectance spectra.

- [x] **Step 3: Assemble the two-fork branch review**

Add `write_branch_review(surface_assets, reference_path, output_dir)` in `review.py`. Build a vertical tissue column, attach up-left and up-right `tip45` branches at different heights, and cap the central column with `tip`. Use no pixels other than the delivered tile/tip frames. Compose base and detail separately and place the licensed Pocillopora reference photograph beside them with its manifest id and licence.

- [x] **Step 4: Run technical and visual checks**

Run: `python3 -m unittest tools.sprite_art.tests.test_coral.SurfaceTests -v`; expected: four tests pass. Run `python3 tools/generate_sprites.py --group pocillopora --review` only after Task 4 supplies the polyp inventory. Before then, call `export_assets(create_surface_assets(), Path("assets/sprites"))` and the branch review writer directly. Open both branch sheets and 3 x 3 tissue/skeleton repeats with `ReadMediaFile`. Revise coordinates if dots, hard outlines, seams or a 2 x 2-cell grid remain.

- [x] **Step 5: Commit if authorised**

```bash
git add tools/sprite_art/pocillopora_surfaces.py tools/sprite_art/pocillopora.py tools/sprite_art/review.py tools/sprite_art/tests/test_coral.py assets/sprites docs/art/review
git commit -m "art: natural Pocillopora surfaces and skeleton"
```

### Task 4: Four-Stage Leaning Pocillopora Polyps

**Files:**
- Create: `tools/sprite_art/pocillopora_polyps.py`
- Modify: `tools/sprite_art/pocillopora.py`
- Modify: `tools/sprite_art/tests/test_coral.py`
- Generate: `docs/art/review/pocillopora_polyp_motion.{gif,png}`

**Interfaces:**
- Produces: `create_polyp_assets() -> list[Asset]` with 18 files: 12 colour strips and six green masks.
- Produces: `draw_polyp(form: str, size: str, lean: str, stage: int) -> Image.Image`.
- `lean` is `upright`, `slight` or `strong`; stage 0 is withdrawn and stage 3 is fully extended. Anchor is `(1, 1)` base and `(6, 6)` detail in every frame.

- [x] **Step 1: Add failing polyp tests**

```python
class PolypTests(unittest.TestCase):
    def setUp(self):
        from tools.sprite_art.pocillopora_polyps import create_polyp_assets
        self.assets = create_polyp_assets()
        self.by_name = {asset.filename: asset for asset in self.assets}

    def test_eighteen_polyp_files_have_four_registered_frames(self):
        self.assertEqual(len(self.assets), 18)
        for asset in self.assets:
            self.assertEqual(len(asset.frames), 4)
            self.assertEqual(asset.frame_size, (3, 3) if asset.filename.endswith("_base.png") else (12, 12))
            self.assertIsNotNone(asset.anchors)

    def test_green_masks_are_registered_and_pink_has_none(self):
        for lean in ("upright", "slight", "strong"):
            for size in ("base", "detail"):
                colour = self.by_name[f"pocillopora_green_polyp_{lean}_{size}.png"]
                mask = self.by_name[f"pocillopora_green_polyp_{lean}_glow_{size}.png"]
                for colour_frame, mask_frame in zip(colour.frames, mask.frames):
                    self.assertTrue(all(a == 0 or c == 255 for c, a in zip(colour_frame.getchannel("A").getdata(), mask_frame.getchannel("A").getdata())))
                self.assertNotIn(f"pocillopora_pink_polyp_{lean}_glow_{size}.png", self.by_name)
```

Run the two new tests; expect import failure.

- [x] **Step 2: Draw all stages and leans**

Implement `draw_polyp` with explicit, separate geometry. Base stage 0 is a `pit` centre with one `mid` pixel; stages 1 and 2 add two and four short tentacle pixels; stage 3 uses eight neighbouring pixels where the 3 x 3 grid permits. Detail stage 0 is a 3 px pit; stages 1 to 3 use four, six and eight tentacles with lengths 3, 5 and 7 pixels. Lean offsets from the centre to tentacle tips are `(0, 0)`, `(1, 0)` and `(2, 0)` base, and `(0, 0)`, `(2, 1)` and `(4, 1)` detail. Apply lean only to exposed tentacles, never the anchored pit. Return a green mask built from the same tentacle mask; pink returns no mask.

`create_polyp_assets` loops over forms, sizes and leans, uses stage order 0, 1, 2, 3, and sets identical anchor tuples on colour and mask assets. `pocillopora.create_assets()` returns `create_surface_assets() + create_polyp_assets()` and asserts 38.

- [x] **Step 3: Produce motion acceptance previews**

Extend `review.py` with a frame-sheet/GIF writer that plays stages `0, 1, 2, 3, 2, 1, 0` for every lean, on a neutral tissue background, at base 4x nearest-neighbour display and detail 1x. Keep each lean labelled. GIF frame duration is 120 ms and loop count is zero.

- [x] **Step 4: Verify and inspect**

Run all coral unit tests and the Pocillopora generator with `--review`; expected 38 validated files and all tests pass. Open the GIF and frame sheet with `ReadMediaFile`. Confirm four distinct extension levels, fixed anchors and stronger right lean without centre drift.

- [x] **Step 5: Commit if authorised**

```bash
git add tools/sprite_art/pocillopora_polyps.py tools/sprite_art/pocillopora.py tools/sprite_art/review.py tools/sprite_art/tests/test_coral.py assets/sprites docs/art/review
git commit -m "art: staged Pocillopora polyps leaning with current"
```

### Task 5: Xenia Stalks, Pulse, Buds and Crowns

**Files:**
- Create: `tools/sprite_art/xenia_surfaces.py`
- Create: `tools/sprite_art/xenia_polyps.py`
- Modify: `tools/sprite_art/xenia.py`
- Modify: `tools/sprite_art/tests/test_coral.py`
- Generate: `assets/sprites/xenia_*`
- Generate: `docs/art/review/xenia_crown_motion.{gif,png}`, stalk repeat/displacement reviews

**Interfaces:**
- Produces: `xenia_surfaces.create_assets() -> list[Asset]`: stalk tile, base and top at both sizes, six files.
- Produces: `xenia_polyps.create_assets() -> list[Asset]`: three six-frame pulse strips and one three-frame bud strip at both sizes, eight files.
- Pulse and bud anchors are bottom-centre: `(6, 11)` base and `(24, 47)` detail. No polyp frame contains stalk pixels.

- [x] **Step 1: Add failing xenia tests**

```python
class XeniaTests(unittest.TestCase):
    def setUp(self):
        from tools.sprite_art.xenia import create_assets
        self.assets = create_assets()
        self.by_name = {asset.filename: asset for asset in self.assets}

    def test_inventory_counts_and_no_glow(self):
        self.assertEqual(len(self.assets), 14)
        self.assertFalse(any("_glow_" in name for name in self.by_name))
        for lean in ("upright", "slight", "strong"):
            for size in ("base", "detail"):
                self.assertEqual(len(self.by_name[f"xenia_cream_pulse_{lean}_{size}.png"].frames), 6)
        self.assertEqual(len(self.by_name["xenia_cream_bud_base.png"].frames), 3)

    def test_anchors_and_stalk_piece_dimensions(self):
        for name, asset in self.by_name.items():
            if "_pulse_" in name or "_bud_" in name:
                anchor = (6, 11) if name.endswith("_base.png") else (24, 47)
                self.assertEqual(set(asset.anchors), {anchor})
        self.assertEqual(self.by_name["xenia_cream_stalk_base_base.png"].frame_size, (6, 4))
        self.assertEqual(self.by_name["xenia_cream_stalk_top_detail.png"].frame_size, (24, 16))
```

Run the tests; expect missing-module or missing-file failures.

- [x] **Step 2: Rewrite stalk and polyp geometry**

Use cream/pink palettes without green glow. Stalk base rows use irregular two- to four-tone clusters with transparent, irregular side edges; detail uses separate 24 px geometry. Do not draw continuous vertical edge or highlight lines. Base and top caps use independent 6 x 4 and 24 x 16 maps and blend into the stalk tile.

Pulse frames use the sequence `half_open`, `open`, `fully_extended`, `half_closed`, `closed_fist`, `reopening`. Each has eight arms radiating from the hand, but the bottom-centre attachment remains fixed and the area below the hand is transparent. Base uses hand-authored 12 x 12 maps; detail uses separate 48 x 48 arms with paired barbs at 45%, 65% and 82% of each arm. Slight and strong variants displace hand/arm tips right by 1/2 base pixels and 3/5 detail pixels respectively. Bud frames show closed, slightly raised and fully drawn-in buds without stalk.

- [x] **Step 3: Add row-shift and crown review tools**

Implement `shift_stalk_rows(image, maximum_shift)` so row `y` shifts right by `round(maximum_shift * (height - 1 - y) / (height - 1))`; this is review assembly only. Assemble two-/three-row stalk remnants, tall upright/leaning stalks and crowns of eight overlapping pulse frames. Write a six-frame GIF plus a labelled frame sheet at both sizes and both leans.

- [x] **Step 4: Verify and inspect**

Run `python3 -m unittest tools.sprite_art.tests.test_coral -v` and `python3 tools/generate_sprites.py --group xenia --review`; expected all tests pass and 14 validated PNGs. Inspect every pulse/bud frame, two-/three-row remnants and shifted stalks. Revise any attachment jump, stalk contamination, ruled edge or crown overlap that hides individual hands.

- [x] **Step 5: Commit if authorised**

```bash
git add tools/sprite_art/xenia*.py tools/sprite_art/review.py tools/sprite_art/tests/test_coral.py assets/sprites docs/art/review
git commit -m "art: motion-ready xenia stalks and pulsing crowns"
```

### Task 6: Motes

**Files:**
- Create: `tools/sprite_art/motes.py`
- Create: `tools/sprite_art/tests/test_motes.py`
- Generate: `assets/sprites/mote_*`
- Generate: `docs/art/review/motes_{base,detail}.png`

**Interfaces:**
- Produces: `create_assets() -> list[Asset]` with 16 single-frame files named `mote_{snow|cell}{1..4}_{size}.png`.

- [x] **Step 1: Write failing bounds and inventory tests**

```python
import unittest
from tools.sprite_art.motes import create_assets


class MoteTests(unittest.TestCase):
    def test_sixteen_motes_fit_their_scale_and_are_opaque(self):
        assets = create_assets()
        self.assertEqual(len(assets), 16)
        for asset in assets:
            self.assertEqual(len(asset.frames), 1)
            frame = asset.frames[0]
            limit = 3 if asset.filename.endswith("_base.png") else 10
            self.assertLessEqual(max(frame.size), limit)
            self.assertEqual(set(frame.getchannel("A").getdata()) <= {0, 255}, True)
        for kind in ("snow", "cell"):
            for index in range(1, 5):
                self.assertTrue(any(asset.filename.startswith(f"mote_{kind}{index}_") for asset in assets))
```

Run the test; expect import failure.

- [x] **Step 2: Draw eight independent base/detail pairs**

Create `BASE_MAPS` and `DETAIL_MAPS` dictionaries keyed `snow1` through `cell4`. Use 1 x 1, 2 x 1, 2 x 2 and 3 x 2 snow bases and 4 x 4, 6 x 4, 7 x 7 and 10 x 8 snow details. Use 1 x 1, 2 x 1, 2 x 2 and 3 x 3 cell bases and 4 x 4, 6 x 5, 8 x 8 and 10 x 10 cell details. Snow uses warm white/grey irregular clusters; cells use muted olive/brown rounded clusters. Every detail map is explicitly drawn rather than enlarged from base. Build assets with `pixel_map` and the exact naming rule.

- [x] **Step 3: Verify and inspect**

Run the mote unit test and `python3 tools/generate_sprites.py --group motes --review`; expected one passing test and 16 validated PNGs. Inspect base silhouettes at actual size and detail maps at 1x. Confirm snow and cells remain distinguishable without partial alpha.

- [x] **Step 4: Commit if authorised**

```bash
git add tools/sprite_art/motes.py tools/sprite_art/tests/test_motes.py assets/sprites docs/art/review
git commit -m "art: marine snow and drifting-cell motes"
```

### Task 7: Review-Only Lighting and Coral Package Audit

**Files:**
- Modify: `tools/sprite_art/review.py`
- Modify: `tools/sprite_art/tests/test_coral.py`
- Modify: `docs/superpowers/specs/2026-12-02-sprite-assets-design.md`
- Generate: `docs/art/review/*_blue.png`, `docs/art/review/*_moon.png`

**Interfaces:**
- Produces: `write_lighting_review(image: Image.Image, path: Path) -> None` using fixed review-only multipliers.
- Blue multiplier is `(0.42, 0.68, 1.00)` and moon multiplier is `(0.10, 0.15, 0.28)` per RGB channel. These are display-review assumptions, not simulation parameters.

- [x] **Step 1: Write failing lighting tests**

```python
class LightingTests(unittest.TestCase):
    def test_review_multipliers_do_not_change_source(self):
        from PIL import Image
        from tools.sprite_art.review import lighting_variants
        source = Image.new("RGBA", (1, 1), (100, 150, 200, 255))
        blue, moon = lighting_variants(source)
        self.assertEqual(source.getpixel((0, 0)), (100, 150, 200, 255))
        self.assertEqual(blue.getpixel((0, 0)), (42, 102, 200, 255))
        self.assertEqual(moon.getpixel((0, 0)), (10, 22, 56, 255))
        self.assertNotEqual(id(source), id(blue))
```

Run it; expect missing-function failure.

- [x] **Step 2: Implement non-mutating lighting derivatives**

```python
def lighting_variants(image):
    variants = []
    for factors in ((0.42, 0.68, 1.00), (0.10, 0.15, 0.28)):
        result = Image.new("RGBA", image.size)
        result.putdata([
            (round(r * factors[0]), round(g * factors[1]), round(b * factors[2]), a)
            for r, g, b, a in image.getdata()
        ])
        variants.append(result)
    return tuple(variants)
```

`write_lighting_review` writes the two returned images with suffixes `_blue.png` and `_moon.png`, adds a label stating `review-only RGB multiplication; not simulation output`, and never modifies its input.

- [x] **Step 3: Generate and inspect all coral acceptance material**

Generate neutral, blue and moon reviews for Pocillopora branch/tissue/polyps, xenia stalk/crowns and motes. Open every sheet and GIF. Record visual revisions in the responsible drawing source, regenerate, and repeat the unit/read-only checks. Do not create runtime lit variants.

- [x] **Step 4: Update the inventory documentation**

Update the old first-cast design's status and Pocillopora/xenia sections to the new filenames, four-stage/three-lean strips, dropped glow files, skeleton, swatches, motes and 130-file final target. State that Plan C real-light acceptance remains pending and that blue/moon sheets are approximations. Do not mark that final acceptance complete.

- [x] **Step 5: Run the package audit**

Run:

```bash
python3 -m unittest tools.sprite_art.tests.test_core tools.sprite_art.tests.test_references tools.sprite_art.tests.test_coral tools.sprite_art.tests.test_motes -v
python3 tools/generate_sprites.py --group pocillopora --check
python3 tools/generate_sprites.py --group xenia --check
python3 tools/generate_sprites.py --group motes --check
python3 tools/generate_sprites.py --group symbionts --check
```

Expected: all unit tests pass; group checks report 38, 14, 16 and 3 validated PNGs. `git status --short` must not show caches or world-file changes caused by this work.

- [x] **Step 6: Commit if authorised**

```bash
git add tools assets/sprites docs/art docs/superpowers/specs/2026-12-02-sprite-assets-design.md
git commit -m "art: complete coral motion assets and interim light reviews"
```
