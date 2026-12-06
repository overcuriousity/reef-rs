# Shop Artwork and Surroundings Rewrite Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Deliver the approved coral shop artwork and redraw tank surroundings, including lamp light masks and the empty stand.

**Architecture:** Shop portraits, frags, origin vignettes and marks use the strict `Asset` exporter with an explicit `shop` kind. Surroundings use independent base/detail maps and separate underside masks. All artwork remains neutral and reproducible; no runtime integration is included.

**Tech Stack:** Python 3, Pillow 12, `unittest`, RGBA PNG.

**Spec:** `docs/superpowers/specs/2026-12-05-sprite-refinement-stage2-design.md`; `docs/art/sprite-brief.md`, Tasks 5 and 7. Core `Asset`, `check_assets` and reference manifest come from `2026-12-05-art-1-coral-and-pipeline.md`.

## Global Constraints

- The owner approved Task 5 and 7 proposed sizes and counts.
- Exactly 12 shop PNGs and ten surroundings PNGs are delivered.
- Base/detail drawings are independent; no resizing or coordinate multiplication.
- Simulation-lit sprites use at most 16 opaque RGB colours; portraits use at most 32.
- All runtime PNGs have binary alpha. Review backgrounds and lighting derivatives stay outside runtime asset directories.
- The lamp mask identifies shining pixels only; it is not a coloured lighting variant.
- The empty stand uses the cabinet's established 120 x 240 base and 480 x 960 detail cells.
- Do not change Rust, client, server, simulation or world files.
- Commit commands below require explicit owner authorisation before they are run.

## File Structure

- `tools/sprite_art/surroundings_base.py`: independent lamp/rim/cabinet/stand base maps.
- `tools/sprite_art/surroundings_detail.py`: independent detail maps.
- `tools/sprite_art/surroundings.py`: inventory and lamp-mask assembly.
- `tools/sprite_art/shop_portraits.py`: three 96 x 96 colony portraits.
- `tools/sprite_art/shop_frags.py`: base/detail frags and cannot-stand mark.
- `tools/sprite_art/shop_origins.py`: two origin vignettes.
- `tools/sprite_art/shop.py`: shop inventory assembly.
- `tools/sprite_art/tests/test_shop_surroundings.py`: exact inventory, dimensions, colour and mask tests.
- `assets/shop/`: 12 shop PNGs.
- `docs/art/review/`: surroundings repeats and shop contact sheets.

---

### Task 1: Rewrite Lamp, Rim and Cabinet

**Files:**
- Create: `tools/sprite_art/surroundings_base.py`
- Create: `tools/sprite_art/surroundings_detail.py`
- Modify: `tools/sprite_art/surroundings.py`
- Create: `tools/sprite_art/tests/test_shop_surroundings.py`
- Generate: original six surroundings files and repeat reviews

**Interfaces:**
- Produces base/detail `draw_lamp(size)`, `draw_rim(size)`, `draw_cabinet(size)` functions returning one RGBA image. Dispatch is by explicit size; geometry remains in separate modules.
- Cells remain lamp 120 x 30/480 x 120, rim 32 x 6/128 x 24, cabinet 120 x 240/480 x 960.

- [x] **Step 1: Write failing surroundings tests**

Create `tools/sprite_art/tests/test_shop_surroundings.py`:

```python
import unittest

from tools.sprite_art.surroundings import create_assets


class SurroundingsTests(unittest.TestCase):
    def setUp(self):
        self.assets = create_assets()
        self.by_name = {asset.filename: asset for asset in self.assets}

    def test_original_surroundings_have_exact_dimensions(self):
        expected = {
            "lamp": ((120, 30), (480, 120)),
            "rim": ((32, 6), (128, 24)),
            "cabinet": ((120, 240), (480, 960)),
        }
        for name, sizes in expected.items():
            for size, cell in zip(("base", "detail"), sizes):
                self.assertEqual(self.by_name[f"surroundings_{name}_tile_{size}.png"].frame_size, cell)

    def test_horizontal_repeats_have_matching_edge_columns(self):
        for name in ("lamp", "rim", "cabinet"):
            for size in ("base", "detail"):
                frame = self.by_name[f"surroundings_{name}_tile_{size}.png"].frames[0]
                left = [frame.getpixel((0, y)) for y in range(frame.height)]
                right = [frame.getpixel((frame.width - 1, y)) for y in range(frame.height)]
                self.assertEqual(left, right, name)
```

Run: `python3 -m unittest tools.sprite_art.tests.test_shop_surroundings.SurroundingsTests -v`; expect failures from the old edges or missing additions in later tasks.

- [x] **Step 2: Establish the neutral material palette**

Use no more than these 12 colours across any strip:

```python
PALETTE = {
    "black": (19, 22, 24), "housing": (34, 39, 42), "metal": (55, 62, 64),
    "edge": (72, 78, 78), "vent": (15, 18, 20), "panel": (48, 44, 41),
    "panel_alt": (43, 40, 38), "seam": (26, 26, 26), "bevel": (61, 55, 50),
    "handle": (78, 74, 68), "rubber": (23, 27, 28), "mark": (93, 98, 94),
}
```

- [x] **Step 3: Author independent surroundings maps**

Base lamp has a slim dark housing, inset vent groups, mounting brackets and an underside with physically distinct LED windows. Detail lamp separately draws those structures at 480 x 120 with finer vent slots, fasteners and window divisions. Do not derive detail coordinates from base.

Rim is a narrow dark glass/metal section with no painted light. Cabinet has quiet charcoal-brown door panels, seams and handles with lower contrast than livestock. Make the first and last columns identical by wrapping all edge-crossing geometry; do not create an artificial bright seam. Use the same authored pattern at each horizontal boundary.

- [x] **Step 4: Generate and inspect repeats**

Run the original six assets through `export_assets`, then call `write_tile_preview(asset, review_path, (3, 1))` for each asset and its review path. Run the dimension test. Open all six 3 x 1 reviews at base 4x and detail 1x. Confirm no seams, exact heights and readable cabinet doors. Revise source geometry and regenerate if a repeat is visible.

- [x] **Step 5: Commit if authorised**

```bash
git add tools/sprite_art/surroundings*.py tools/sprite_art/tests/test_shop_surroundings.py assets/sprites docs/art/review
git commit -m "art: redraw seamless aquarium surroundings"
```

### Task 2: Lamp Lit Mask and Empty Stand

**Files:**
- Modify: `tools/sprite_art/surroundings_base.py`
- Modify: `tools/sprite_art/surroundings_detail.py`
- Modify: `tools/sprite_art/surroundings.py`
- Modify: `tools/sprite_art/tests/test_shop_surroundings.py`
- Generate: four new surroundings PNGs and empty-stand reviews

**Interfaces:**
- Produces: `surroundings_lamp_lit_mask_{size}.png`, same dimensions as the corresponding lamp, binary alpha, white opaque mask pixels.
- Produces: `surroundings_empty_stand_{size}.png`, cabinet-sized cells.
- `create_assets()` returns ten files in this order: six original surroundings, two lamp masks, two empty stands.

- [x] **Step 1: Add failing mask and stand tests**

```python
    def test_stage_two_surroundings_and_mask_registration(self):
        self.assertEqual(len(self.assets), 10)
        for size, cell in (("base", (120, 240)), ("detail", (480, 960))):
            self.assertEqual(self.by_name[f"surroundings_empty_stand_{size}.png"].frame_size, cell)
        for size in ("base", "detail"):
            lamp = self.by_name[f"surroundings_lamp_tile_{size}.png"].frames[0]
            mask = self.by_name[f"surroundings_lamp_lit_mask_{size}.png"].frames[0]
            self.assertEqual(mask.size, lamp.size)
            for lamp_pixel, mask_pixel in zip(lamp.getdata(), mask.getdata()):
                if mask_pixel[3]:
                    self.assertEqual(mask_pixel[:3], (255, 255, 255))
                    self.assertEqual(lamp_pixel[3], 255)
```

Run it; expected failure because the four assets do not exist.

- [x] **Step 2: Draw underside masks and empty stand**

Create mask frames with `Image.new("RGBA", lamp.size)` and fill only the LED-window interiors with `(255, 255, 255, 255)`. Base windows are independently enumerated from the new base lamp; detail windows from the new detail lamp. Every mask pixel must lie on an opaque lamp underside pixel. Leave housing, vents, brackets and background transparent.

Draw the empty stand as a cabinet-sized scene with the cabinet, visible top support and no tank, rim, water or lamp. Use the neutral surroundings palette, independent detail geometry and identical horizontal edge columns. It should read clearly under the no-tank message without introducing a second bright focal point.

- [x] **Step 3: Assemble the ten-file inventory**

```python
from tools.sprite_art.core import Asset
from tools.sprite_art.surroundings_base import base_drawers
from tools.sprite_art.surroundings_detail import detail_drawers


def create_assets():
    assets = []
    for name in ("lamp", "rim", "cabinet"):
        for size, drawers in (("base", base_drawers), ("detail", detail_drawers)):
            frame = drawers[name]()
            assets.append(Asset(f"surroundings_{name}_tile_{size}.png", frame.size, (frame,)))
    for size, drawers in (("base", base_drawers), ("detail", detail_drawers)):
        mask = drawers["lamp_mask"]()
        stand = drawers["empty_stand"]()
        assets.append(Asset(f"surroundings_lamp_lit_mask_{size}.png", mask.size, (mask,)))
        assets.append(Asset(f"surroundings_empty_stand_{size}.png", stand.size, (stand,)))
    return assets
```

Define `base_drawers` and `detail_drawers` as dictionaries containing exactly `lamp`, `rim`, `cabinet`, `lamp_mask` and `empty_stand` zero-argument functions. Each function returns the independently authored image for its size.

- [x] **Step 4: Verify and inspect**

Run the surroundings tests and `python3 tools/generate_sprites.py --group surroundings --review`; expected all tests pass and ten validated PNGs. Inspect lamp/mask overlays, mask repeat edges and empty-stand base/detail reviews. No mask pixel may sit on a bracket or outside the fixture.

- [x] **Step 5: Commit if authorised**

```bash
git add tools/sprite_art/surroundings*.py tools/sprite_art/tests/test_shop_surroundings.py assets/sprites docs/art/review
git commit -m "art: lamp emission masks and empty stand"
```

### Task 3: Three Neutral Shop Portraits

**Files:**
- Create: `tools/sprite_art/shop_portraits.py`
- Create: `tools/sprite_art/shop.py`
- Modify: `tools/sprite_art/tests/test_shop_surroundings.py`
- Generate: three 96 x 96 portraits and a contact sheet

**Interfaces:**
- Produces: `create_portraits() -> list[Asset]` containing `pocillopora_pink_portrait.png`, `pocillopora_green_portrait.png` and `xenia_cream_portrait.png`, each `kind="shop"`, `max_colours=32`.

- [x] **Step 1: Add a failing portrait test**

```python
class ShopPortraitTests(unittest.TestCase):
    def test_three_neutral_portraits(self):
        from tools.sprite_art.shop_portraits import create_portraits
        assets = create_portraits()
        self.assertEqual({asset.filename for asset in assets}, {
            "pocillopora_pink_portrait.png", "pocillopora_green_portrait.png", "xenia_cream_portrait.png"
        })
        for asset in assets:
            self.assertEqual(asset.frame_size, (96, 96))
            self.assertEqual(asset.kind, "shop")
            self.assertEqual(asset.max_colours, 32)
            self.assertEqual(asset.frames[0].getpixel((0, 0))[3], 0)
```

Run it; expect import failure.

- [x] **Step 2: Draw whole-colony portraits**

Use the approved reference boards and the new host-only palettes. Pink and green Pocillopora portraits are branching colonies with rounded, lighter tips, fine corallite texture and distinct irregular silhouettes. Xenia is a cluster of cream stalks with overlapping pale-pink eight-handed crowns. Draw at 96 x 96 directly, with no directional highlights, tank background, water tint, cast shadow or glow. Keep at most 32 opaque colours and transparent corners.

Use separate drawing functions `pink_portrait()`, `green_portrait()` and `xenia_portrait()` so each colony can be revised without changing the others. Assemble them with `Asset(name, (96, 96), (drawer(),), max_colours=32, kind="shop")`.

- [x] **Step 3: Verify and inspect**

Run the portrait test and export the three assets to `assets/shop/`. Compose a neutral dark contact sheet below `docs/art/review/`. Open at 1x and 2x nearest-neighbour; confirm species/form recognition, transparent corners and colony anatomy. Revise the relevant portrait and rerun validation.

- [x] **Step 4: Commit if authorised**

```bash
git add tools/sprite_art/shop_portraits.py tools/sprite_art/shop.py tools/sprite_art/tests/test_shop_surroundings.py assets/shop docs/art/review
git commit -m "art: neutral coral shop portraits"
```

### Task 4: Frags, Cannot-Stand Mark and Origin Vignettes

**Files:**
- Create: `tools/sprite_art/shop_frags.py`
- Create: `tools/sprite_art/shop_origins.py`
- Modify: `tools/sprite_art/shop.py`
- Modify: `tools/sprite_art/tests/test_shop_surroundings.py`
- Generate: remaining nine shop PNGs and review sheet

**Interfaces:**
- Produces: `create_frags() -> list[Asset]`: six frag files and one `frag_cannot_stand.png`.
- Produces: `create_origins() -> list[Asset]`: two 48 x 32 origin files.
- `shop.create_assets()` returns `create_portraits() + create_frags() + create_origins()` and asserts 12.

- [x] **Step 1: Add failing inventory and dimension tests**

```python
class ShopPieceTests(unittest.TestCase):
    def test_complete_shop_inventory(self):
        from tools.sprite_art.shop import create_assets
        assets = create_assets()
        self.assertEqual(len(assets), 12)
        by_name = {asset.filename: asset for asset in assets}
        self.assertEqual(by_name["frag_cannot_stand.png"].frame_size, (8, 8))
        self.assertEqual(by_name["pocillopora_origin.png"].frame_size, (48, 32))
        self.assertEqual(by_name["xenia_origin.png"].frame_size, (48, 32))
        for prefix in ("pocillopora_pink", "pocillopora_green", "xenia_cream"):
            self.assertEqual(by_name[f"{prefix}_frag_base.png"].frame_size, (16, 16))
            self.assertEqual(by_name[f"{prefix}_frag_detail.png"].frame_size, (64, 64))
```

Run it; expect missing-module failures.

- [x] **Step 2: Draw six independent frag images**

Each frag sits on a neutral ceramic plug and is a small cutting of its corresponding portrait. Base is 16 x 16 and detail 64 x 64, drawn independently. Pocillopora frags have two or three short branching tips; xenia has a short stalk and one small eight-handed crown. Keep host colours neutral and do not paint light or recolouring cues. Use `kind="shop"`, 16 colours maximum, and transparent corners.

- [x] **Step 3: Draw the exact cannot-stand mark**

Use this 8 x 8 map with `R = (205, 103, 96)`:

```python
CANNOT_STAND = (
    "..RRRR..",
    ".R....R.",
    "R....R.R",
    "R...R..R",
    "R..R...R",
    "R.R....R",
    ".R....R.",
    "..RRRR..",
)
```

Convert with `pixel_map(CANNOT_STAND, {"R": (205, 103, 96)})`, then wrap as `Asset("frag_cannot_stand.png", (8, 8), (frame,), kind="shop")`.

- [x] **Step 4: Draw two origin vignettes**

Draw directly at 48 x 32 with at most 16 colours. Pocillopora shows a shallow Indo-Pacific reef-flat silhouette with branching coral and a small location marker. Xenia shows Red Sea and Indo-Pacific regions as two linked habitat markers with a soft-coral silhouette. Text labels are added only on the review sheet, not required for recognition inside the vignette. Use `kind="shop"`.

- [x] **Step 5: Verify the complete shop set**

Run all shop/surroundings tests, `python3 tools/generate_sprites.py --group shop --review`, then `python3 tools/generate_sprites.py --group shop --check`. Expected: 12 PNGs validated twice and all tests pass. Inspect the complete contact sheet for consistent neutral colour, plug readability, transparent backgrounds and the crossed-circle mark.

- [x] **Step 6: Commit if authorised**

```bash
git add tools/sprite_art/shop*.py tools/sprite_art/tests/test_shop_surroundings.py assets/shop docs/art/review
git commit -m "art: complete coral shop frags and origin artwork"
```

### Task 5: Package Audit and Documentation

**Files:**
- Modify: `docs/superpowers/specs/2026-12-02-sprite-assets-design.md`
- Generate: review-only surroundings light sheets

- [x] **Step 1: Review surroundings under interim light**

Apply Plan 1's `lighting_variants` to lamp/rim/cabinet/stand review compositions. Label blue and moon outputs as approximations and keep them below `docs/art/review/`. Confirm cabinet detail remains quiet and the lamp housing does not disappear except for intentional dark regions. Do not alter the white lamp mask with colour multiplication.

- [x] **Step 2: Run package verification**

```bash
python3 -m unittest tools.sprite_art.tests.test_shop_surroundings -v
python3 tools/generate_sprites.py --group surroundings --check
python3 tools/generate_sprites.py --group shop --check
```

Expected: all tests pass; ten surroundings and 12 shop PNGs validate exactly. Inspect every repeat and shop asset at its delivered size.

- [x] **Step 3: Update inventory prose**

Update the old first-cast design's surroundings section with lit masks and empty stand, and add the 12-file shop inventory with dimensions and colour exceptions. Keep the final total at 130 sprite PNGs plus 12 shop PNGs and exclude review/UI images.

- [x] **Step 4: Clean and commit if authorised**

Remove Python caches created during generation and leave all world files untouched. Then:

```bash
git add tools/sprite_art assets/sprites assets/shop docs/art docs/superpowers/specs/2026-12-02-sprite-assets-design.md
git commit -m "art: verify shop and surroundings delivery"
```
