# Quiet Instrument Interface and Final Art Delivery Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Deliver all sixteen Quiet Instrument UI mock-ups, fourteen equipment icons, the visual style sheet/style guide, and the final audited art inventory.

**Architecture:** A Pillow-only interface renderer composes real delivered coral/shop/surroundings art with deterministic tank scenes, pixel-thresholded type and reusable panel/control components. Desktop and phone layouts have independent geometry. A final read-only audit checks every runtime/shop/UI image and reconciles documentation with the delivered files.

**Tech Stack:** Python 3, Pillow 12, `unittest`, RGBA PNG. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-05-sprite-refinement-stage2-design.md`; `docs/art/sprite-brief.md`, Tasks 5 to 7. Plans 1 to 3 supply the art used in mock-ups.

## Global Constraints

- The selected direction is A, Quiet Instrument: charcoal one-pixel frames, sea-green active states, compact readings and a bright tank.
- Eight screens at 1920 x 1080 and 390 x 844, sixteen PNGs total; seven equipment icons at 16 and 32 px, fourteen PNGs total; one visual style-sheet PNG.
- Type is non-antialiased in delivered images. No external font or network request is implied.
- Desktop uses right-side overlays; phone uses bottom sheets while preserving critical readings.
- Mock-ups and icons are design deliverables only; do not modify the runtime client.
- Final Plan C and animal-renderer lighting reviews remain pending. Interim blue/moon images are labelled approximations.
- Do not change Rust, client, server, simulation or world files.
- Commit commands below require explicit owner authorisation before they are run.

## File Structure

- `tools/sprite_art/ui_theme.py`: exact palette, type and geometry constants.
- `tools/sprite_art/ui_components.py`: binary text, panels, buttons, sliders, tabs, progress bars and tank scene composition.
- `tools/sprite_art/ui_screens.py`: eight independent desktop/phone screen definitions.
- `tools/sprite_art/ui_icons.py`: seven independently drawn icons at two sizes.
- `tools/sprite_art/ui.py`: UI inventory and style-sheet assembly.
- `tools/sprite_art/tests/test_ui.py`: dimensions, inventory, alpha, colour and layout tests.
- `docs/art/ui/`: sixteen mock-ups, `icons/`, `style-sheet.png`, `style-guide.md`.
- `tools/audit_sprites.py`: independent whole-delivery audit.

---

### Task 1: Quiet Instrument Theme and Pixel Controls

**Files:**
- Create: `tools/sprite_art/ui_theme.py`
- Create: `tools/sprite_art/ui_components.py`
- Create: `tools/sprite_art/tests/test_ui.py`

**Interfaces:**
- Produces: `COLOURS`, `TYPE` and layout constants from `ui_theme.py`.
- Produces: `text(image, xy, value, size=13, colour=TEXT)`, `panel(image, box, title)`, `button(image, box, label, state="normal")`, `slider(image, box, fraction)`, `tabs(image, box, labels, active)`, `progress(image, box, fraction)`.
- All functions mutate a supplied RGBA review/mock-up image and return `None`.

- [x] **Step 1: Write failing theme/control tests**

Create `tools/sprite_art/tests/test_ui.py`:

```python
import unittest

from PIL import Image


class ComponentTests(unittest.TestCase):
    def test_text_is_binary_and_controls_fit(self):
        from tools.sprite_art.ui_components import button, progress, slider, tabs, text
        from tools.sprite_art.ui_theme import ACTIVE, TEXT
        image = Image.new("RGBA", (240, 160), (0, 0, 0, 255))
        text(image, (4, 4), "DAY 110", 13, TEXT)
        button(image, (4, 28, 100, 52), "DRAG FRAG", "active")
        slider(image, (4, 64, 180, 80), 0.5)
        tabs(image, (4, 92, 220, 116), ("SHOP", "EQUIPMENT"), 0)
        progress(image, (4, 128, 180, 144), 0.25)
        self.assertEqual(set(image.getchannel("A").getdata()), {255})
        self.assertTrue(any(pixel[:3] == ACTIVE for pixel in image.getdata()))
        self.assertTrue(any(pixel[:3] == TEXT for pixel in image.getdata()))

    def test_fraction_bounds_are_checked(self):
        from tools.sprite_art.ui_components import progress
        image = Image.new("RGBA", (100, 30))
        for value in (-0.1, 1.1):
            with self.assertRaisesRegex(ValueError, "fraction"):
                progress(image, (0, 0, 90, 12), value)
```

Run: `python3 -m unittest tools.sprite_art.tests.test_ui.ComponentTests -v`; expect import failure.

- [x] **Step 2: Define exact theme values**

Create `ui_theme.py`:

```python
ROOM = (5, 9, 10, 255)
PANEL = (13, 20, 22, 245)
PANEL_SOLID = (13, 20, 22, 255)
PANEL_ALT = (20, 32, 35, 255)
FRAME = (83, 97, 102, 255)
TEXT = (229, 236, 235, 255)
MUTED = (147, 163, 166, 255)
ACTIVE = (167, 217, 205, 255)
ACTIVE_DARK = (40, 71, 63, 255)
WARNING = (215, 183, 122, 255)
DANGER = (208, 131, 122, 255)
BLACK = (0, 0, 0, 255)
TYPE = {"small": 11, "body": 13, "heading": 16, "phone": 12}
COLOURS = (ROOM, PANEL, PANEL_SOLID, PANEL_ALT, FRAME, TEXT, MUTED, ACTIVE, ACTIVE_DARK, WARNING, DANGER, BLACK)
```

- [x] **Step 3: Implement binary text and reusable controls**

Use this complete text helper; thresholding the font mask ensures delivered type has no grey edge pixels:

```python
from PIL import Image, ImageDraw, ImageFont
from tools.sprite_art.ui_theme import ACTIVE, ACTIVE_DARK, BLACK, FRAME, MUTED, PANEL_ALT, PANEL_SOLID, TEXT


def text(image, xy, value, size=13, colour=TEXT):
    font = ImageFont.load_default(size=size)
    mask = Image.new("L", image.size)
    ImageDraw.Draw(mask).text(xy, value, font=font, fill=255)
    mask = mask.point(lambda value: 255 if value >= 128 else 0)
    image.paste(colour, (0, 0), mask)


def panel(image, box, title):
    draw = ImageDraw.Draw(image)
    draw.rectangle(box, fill=PANEL_SOLID, outline=FRAME, width=1)
    x0, y0, x1, _ = box
    draw.line((x0 + 1, y0 + 30, x1 - 1, y0 + 30), fill=FRAME)
    text(image, (x0 + 12, y0 + 8), title.upper(), 16, TEXT)


def button(image, box, label, state="normal"):
    colours = {
        "normal": (PANEL_ALT, FRAME, TEXT),
        "hover": (ACTIVE_DARK, ACTIVE, TEXT),
        "active": (ACTIVE_DARK, ACTIVE, ACTIVE),
        "disabled": (PANEL_SOLID, FRAME, MUTED),
        "focus": (PANEL_ALT, ACTIVE, TEXT),
    }
    if state not in colours:
        raise ValueError(f"unknown button state: {state}")
    fill, border, foreground = colours[state]
    ImageDraw.Draw(image).rectangle(box, fill=fill, outline=border, width=1)
    text(image, (box[0] + 8, box[1] + 6), label, 13, foreground)


def slider(image, box, fraction):
    if not 0 <= fraction <= 1:
        raise ValueError("fraction must be between zero and one")
    draw = ImageDraw.Draw(image)
    x0, y0, x1, y1 = box
    middle = (y0 + y1) // 2
    draw.line((x0, middle, x1, middle), fill=FRAME, width=2)
    position = round(x0 + fraction * (x1 - x0))
    draw.line((x0, middle, position, middle), fill=ACTIVE, width=2)
    draw.rectangle((position - 3, y0, position + 3, y1), fill=ACTIVE)


def tabs(image, box, labels, active):
    x0, y0, x1, y1 = box
    width = (x1 - x0 + 1) // len(labels)
    for index, label in enumerate(labels):
        left = x0 + index * width
        right = x1 if index == len(labels) - 1 else left + width - 1
        button(image, (left, y0, right, y1), label, "active" if index == active else "normal")


def progress(image, box, fraction):
    if not 0 <= fraction <= 1:
        raise ValueError("fraction must be between zero and one")
    draw = ImageDraw.Draw(image)
    draw.rectangle(box, fill=PANEL_ALT, outline=FRAME)
    x0, y0, x1, y1 = box
    right = x0 + 1 + round(fraction * (x1 - x0 - 2))
    if fraction > 0:
        draw.rectangle((x0 + 1, y0 + 1, right, y1 - 1), fill=ACTIVE_DARK)
```

- [x] **Step 4: Verify controls**

Run: `python3 -m unittest tools.sprite_art.tests.test_ui.ComponentTests -v`; expected two passing tests. Render a component probe only as part of the later style sheet, not as an extra delivered screen.

- [x] **Step 5: Commit if authorised**

```bash
git add tools/sprite_art/ui_theme.py tools/sprite_art/ui_components.py tools/sprite_art/tests/test_ui.py
git commit -m "art: Quiet Instrument pixel UI components"
```

### Task 2: Tank Scene and Eight Screen Definitions

**Files:**
- Modify: `tools/sprite_art/ui_components.py`
- Create: `tools/sprite_art/ui_screens.py`
- Modify: `tools/sprite_art/tests/test_ui.py`

**Interfaces:**
- Produces: `tank_scene(size: tuple[int, int], state: str) -> Image.Image`, where state is `empty`, `setup`, `running`, `stocked` or `night`.
- Produces: `render_screen(screen_id: int, device: str) -> Image.Image`; `screen_id` is 1 to 8 and device is `desktop` or `phone`.
- Output names are `{number:02d}-{slug}-{device}.png` with slugs `no-tank`, `new-tank`, `running-in`, `menu`, `shop`, `equipment`, `fast-forward`, `export-import`.

- [x] **Step 1: Add failing screen tests**

```python
class ScreenTests(unittest.TestCase):
    def test_sixteen_screens_have_exact_dimensions_and_content(self):
        from tools.sprite_art.ui_screens import render_screen
        for screen_id in range(1, 9):
            for device, size in (("desktop", (1920, 1080)), ("phone", (390, 844))):
                image = render_screen(screen_id, device)
                self.assertEqual(image.size, size)
                self.assertEqual(image.mode, "RGBA")
                self.assertGreater(len(image.getcolors(maxcolors=1000000)), 10)

    def test_invalid_screen_is_rejected(self):
        from tools.sprite_art.ui_screens import render_screen
        with self.assertRaisesRegex(ValueError, "screen_id"):
            render_screen(9, "desktop")
        with self.assertRaisesRegex(ValueError, "device"):
            render_screen(1, "tablet")
```

Run the tests; expect import failure.

- [x] **Step 2: Implement deterministic tank scenes**

`tank_scene` uses only local delivered art and deterministic drawing. At desktop 1920 x 1080, draw the tank at 3x whole-pixel scale and fill the height. At phone 390 x 844, draw the tank at 2x, centred vertically with 41 px above and 83 px below for surroundings; allow a wider simulated tank to crop horizontally. Use the new surroundings for `empty`; use subdued carbonate rock polygons, sand and delivered shop frags/portraits for `stocked`; use a partially filled tank for `running`. Every tank pixel is scaled with `Image.Resampling.NEAREST` only as part of mock-up scene presentation, never to create a runtime base/detail asset.

Add quick readings to non-empty screens: `DAY 110`, `NH3 0.04`, `NO2 0.00`, `NO3 0.06 umol/L`. The mock-up uses plain ASCII `umol/L` if the selected bitmap font lacks Greek glyphs.

- [x] **Step 3: Define desktop layouts**

Use right overlays with these exact boxes:

```python
DESKTOP_PANELS = {
    2: (1320, 72, 1872, 1008),
    3: (80, 872, 1160, 1032),
    4: (1410, 48, 1872, 524),
    5: (1240, 48, 1872, 1032),
    6: (1170, 48, 1872, 1032),
    7: (660, 270, 1260, 810),
    8: (600, 220, 1320, 860),
}
```

Screen 1 shows the empty stand and `NO TANK YET / Use the key to create a reef.` Screen 2 contains length/depth fields, fixed `Height 54 cm`, calculated litres, four rockscape thumbnails and `SHOW ME FOUR OTHERS`. Screen 3 contains day/time progress and ammonia/nitrite/nitrate. Screen 4 shows readings, lens, species sheets, shop, equipment, fast forward, export and import. Screen 5 shows three species cards with one open Pocillopora pink card and drag-frag instruction. Screen 6 contains lamp channels/schedule/moonlight, heater, skimmer, dosers, feeder, water changer and pumps. Screen 7 contains day choice, confirmation and progress. Screen 8 contains export, import and replace-with-archive confirmation.

- [x] **Step 4: Define independent phone layouts**

Use bottom sheets `(8, 398, 382, 836)` for setup/shop/equipment and `(28, 278, 362, 640)` for modal fast-forward/export. Keep quick readings at `(8, 8)` outside the sheet. Screen 1 uses the empty stand and one line at `(20, 700)`. Screen 3 places progress/readings in `(8, 566, 382, 836)`. Screen 4 uses a two-column menu in `(8, 470, 382, 836)`. Shop cards scroll conceptually as a vertical stack in the static mock-up; equipment uses a two-column icon grid with the selected lamp controls below.

Define `SLUGS = ("no-tank", "new-tank", "running-in", "menu", "shop", "equipment", "fast-forward", "export-import")`. Implement one named function per screen, `screen_1` through `screen_8`, each accepting `device`; dispatch with a dictionary keyed 1 to 8. Reject unknown ids/devices with `ValueError` naming the argument.

- [x] **Step 5: Inspect all layouts before export**

Run the screen tests; expected two passes. Write the sixteen screens to a temporary in-memory review contact sheet and open representative desktop/phone images for each screen with `ReadMediaFile`. Confirm no clipped text, all required controls are present, phone readings remain visible and the tank remains the brightest region. Revise the exact layout boxes as needed while retaining the approved direction.

- [x] **Step 6: Commit if authorised**

```bash
git add tools/sprite_art/ui_components.py tools/sprite_art/ui_screens.py tools/sprite_art/tests/test_ui.py
git commit -m "art: eight Quiet Instrument screens at desktop and phone sizes"
```

### Task 3: Equipment Icons

**Files:**
- Create: `tools/sprite_art/ui_icons.py`
- Modify: `tools/sprite_art/tests/test_ui.py`
- Generate: `docs/art/ui/icons/icon_{equipment}_{16,32}.png`

**Interfaces:**
- Produces: `create_icons() -> list[Asset]` with 14 `kind="shop"` assets so unsuffixed-by-size icon design names remain valid.
- Equipment keys are exactly `lamp`, `heater`, `skimmer`, `dosers`, `feeder`, `water_changer`, `pumps`.

- [x] **Step 1: Add a failing icon test**

```python
class IconTests(unittest.TestCase):
    def test_seven_equipment_icons_at_two_sizes(self):
        from tools.sprite_art.ui_icons import create_icons
        assets = create_icons()
        self.assertEqual(len(assets), 14)
        by_name = {asset.filename: asset for asset in assets}
        for equipment in ("lamp", "heater", "skimmer", "dosers", "feeder", "water_changer", "pumps"):
            for size in (16, 32):
                asset = by_name[f"icon_{equipment}_{size}.png"]
                self.assertEqual(asset.frame_size, (size, size))
                self.assertEqual(asset.frames[0].getchannel("A").getextrema(), (0, 255))
```

Run it; expect import failure.

- [x] **Step 2: Draw independent 16 and 32 px maps**

Use `ICON_16` and `ICON_32` dictionaries keyed by equipment, with explicit rows and `.` for transparency. Lamp is a bar with underside diodes; heater a probe and tick marks; skimmer a cup and bubbles; dosers two pumps/tubes; feeder a hopper and pellets; water changer two opposing arrows/drops; pumps a housing and flow jets. Use `TEXT`, `MUTED` and `ACTIVE` RGB values only. Each 32 px map is independently drawn, not a 2x resize. Wrap each map with `pixel_map`, then `Asset(filename, (size, size), (frame,), kind="shop")`, and export with `export_assets` into `docs/art/ui/icons/`.

- [x] **Step 3: Verify and inspect**

Run the icon test. Compose an icon grid with labels in the style sheet. Open at actual size and 4x nearest-neighbour; confirm each item is recognisable at 16 px and gains useful structure at 32 px. Revise unclear maps and rerun.

- [x] **Step 4: Commit if authorised**

```bash
git add tools/sprite_art/ui_icons.py tools/sprite_art/tests/test_ui.py docs/art/ui/icons
git commit -m "art: pixel equipment icon grid"
```

### Task 4: Export Mock-Ups and Style Documentation

**Files:**
- Create: `tools/sprite_art/ui.py`
- Create: `docs/art/ui/style-guide.md`
- Generate: sixteen screen PNGs and `docs/art/ui/style-sheet.png`

**Interfaces:**
- Produces: `write_ui(output_dir: Path) -> None`, writing exactly 31 PNGs: sixteen screens, fourteen icons and one style sheet.
- `check_ui(output_dir: Path) -> None` verifies those files and dimensions without writing.

- [x] **Step 1: Implement deterministic UI export**

```python
from pathlib import Path
from tools.sprite_art.core import check_assets, export_assets, strip
from tools.sprite_art.ui_icons import create_icons
from tools.sprite_art.ui_screens import SLUGS, render_screen


def screen_assets():
    from tools.sprite_art.core import Asset
    assets = []
    for screen_id, slug in enumerate(SLUGS, 1):
        for device, size in (("desktop", (1920, 1080)), ("phone", (390, 844))):
            frame = render_screen(screen_id, device)
            assets.append(Asset(f"{screen_id:02d}-{slug}-{device}.png", size, (frame,), max_colours=256, kind="shop"))
    return assets


def write_ui(output_dir: Path) -> None:
    output_dir.mkdir(parents=True, exist_ok=True)
    export_assets(screen_assets(), output_dir)
    export_assets(create_icons(), output_dir / "icons")
    write_style_sheet(output_dir / "style-sheet.png")
```

Implement `check_ui` with an explicit root-file set so the style sheet is expected rather than treated as an extra screen:

```python
def check_ui(output_dir: Path) -> None:
    assets = screen_assets()
    expected = {asset.filename for asset in assets} | {"style-sheet.png"}
    actual = {path.name for path in output_dir.glob("*.png")}
    if actual != expected:
        raise ValueError(f"UI inventory mismatch: expected={sorted(expected)}, actual={sorted(actual)}")
    for asset in assets:
        with Image.open(output_dir / asset.filename) as reopened:
            reopened.load()
            if reopened.mode != "RGBA" or reopened.tobytes() != strip(asset).tobytes():
                raise ValueError(f"{asset.filename}: UI pixels changed")
    check_assets(create_icons(), output_dir / "icons")
    with Image.open(output_dir / "style-sheet.png") as style_sheet:
        style_sheet.load()
        if style_sheet.mode != "RGBA" or style_sheet.size != (1600, 1000):
            raise ValueError("style-sheet.png: wrong mode or dimensions")
```

Import `Image` from Pillow alongside `Path`. `write_style_sheet` produces a 1600 x 1000 RGBA Pillow composition containing palette swatches with hex values, type sizes, panel geometry, all five button states, slider, tabs, progress and the labelled seven-icon grid.

- [x] **Step 2: Write the exact style guide**

`docs/art/ui/style-guide.md` records every `ui_theme.py` value, Pillow's local default font with 128/255 mask threshold, type sizes 11/13/16 and phone 12, one-pixel square frames, desktop right overlays, phone bottom sheets, control-state colours, icon clear-space of 2 px at 16 and 4 px at 32, and nearest-neighbour display. It states that mock-ups are design assets and runtime integration is separate.

- [x] **Step 3: Export and inspect all 31 images**

Run `write_ui(Path("docs/art/ui"))`, then `check_ui(Path("docs/art/ui"))`. Expected: no exception and exactly 16 root screen PNGs plus `style-sheet.png`, with 14 icon PNGs below `icons/`. Open every screen at native dimensions; use crops for fine text. Inspect style-sheet controls and all icons. Revise and rerun until every Task 6 requirement is visible.

- [x] **Step 4: Commit if authorised**

```bash
git add tools/sprite_art/ui.py tools/sprite_art/ui_screens.py docs/art/ui
git commit -m "art: complete Quiet Instrument mockups and style guide"
```

### Task 5: Independent Whole-Delivery Audit

**Files:**
- Create: `tools/audit_sprites.py`
- Modify: `docs/superpowers/specs/2026-12-02-sprite-assets-design.md`
- Modify: `docs/art/sprite-iteration-plan.md`
- Modify: `docs/superpowers/specs/2026-12-05-sprite-refinement-stage2-design.md`

**Interfaces:**
- `python3 tools/audit_sprites.py` returns zero only when every runtime, shop and UI file matches its source and all technical invariants pass.

- [x] **Step 1: Implement the independent audit**

```python
from importlib import import_module
from pathlib import Path
import sys

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from tools.generate_sprites import EXPECTED_COUNTS, GROUP_LOADERS
from tools.sprite_art.core import check_assets
from tools.sprite_art.ui import check_ui


def main() -> None:
    total = 0
    for group, (module_name, function_name) in GROUP_LOADERS.items():
        assets = getattr(import_module(module_name), function_name)()
        assert len(assets) == EXPECTED_COUNTS[group], group
        output = ROOT / "assets" / ("shop" if group == "shop" else "sprites")
        check_assets(assets, output)
        total += len(assets)
        print(f"{group}: {len(assets)} exact")
    assert total == 142, total
    assert len(list((ROOT / "assets" / "sprites").glob("*.png"))) == 130
    assert len(list((ROOT / "assets" / "shop").glob("*.png"))) == 12
    assert not list((ROOT / "assets" / "sprites").glob("pocillopora_pink_*_glow_*.png"))
    assert not list((ROOT / "assets" / "sprites").glob("xenia_*_glow_*.png"))
    check_ui(ROOT / "docs" / "art" / "ui")
    print("independent audit: 130 sprites + 12 shop + 31 UI PNGs passed")


if __name__ == "__main__":
    main()
```

- [x] **Step 2: Remove obsolete outputs and regenerate everything**

Delete only obsolete generated sprite PNGs that are absent from the new expected inventory, specifically old pink Pocillopora glow files and xenia glow files. Run:

```bash
python3 tools/generate_sprites.py --review
python3 -m unittest discover -s tools/sprite_art/tests -v
python3 tools/audit_sprites.py
```

Expected: group counts 42, 7, 38, 14, 16, 10, 3 and 12; all unit tests pass; final audit prints `independent audit: 130 sprites + 12 shop + 31 UI PNGs passed`.

- [x] **Step 3: Complete the visual review sweep**

Open every family contact sheet, periodic preview, coral branch/animation acceptance sheet, animal before/after/silhouette sheet, shop sheet, style sheet and sixteen UI mock-ups with `ReadMediaFile`. Check the design's technical, registration/tiling, visual and lighting-approximation layers. Any visual weakness causes a source revision and another full generation/audit; technical validity alone is not acceptance.

- [x] **Step 4: Reconcile documentation**

Update the first-cast design status from first pass to delivered second pass, with the exact 130/12/31 inventory and dropped glow rulings. Mark completed animal refinements in the iteration plan while retaining real animal-renderer acceptance as pending. Change the new design's status to `implemented as an asset delivery; Plan C and animal-renderer lighting acceptance pending`. Do not claim final in-tank acceptance.

- [x] **Step 5: Check cleanliness and remove generated caches**

Run `git status --short`. Remove only `__pycache__`, temporary probes and outputs created by this work that are not deliverables. Leave `worlds/reference-seed7-stage2b.reef` and every other unrelated existing modification untouched. Confirm no runtime code or world file was changed.

- [x] **Step 6: Commit if authorised**

```bash
git add tools assets/sprites assets/shop docs/art docs/superpowers/specs
git commit -m "art: complete refined sprite and Stage 2 asset delivery"
```
