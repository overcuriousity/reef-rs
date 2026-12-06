from pathlib import Path

from PIL import Image, ImageDraw

from tools.sprite_art.core import Asset, check_assets, export_assets, strip
from tools.sprite_art.ui_components import button, panel, progress, slider, tabs, text
from tools.sprite_art.ui_icons import create_icons
from tools.sprite_art.ui_screens import SLUGS, render_screen
from tools.sprite_art.ui_theme import ACTIVE, COLOURS, FRAME, MUTED, ROOM, TEXT, TYPE


def screen_assets():
    assets = []
    for screen_id, slug in enumerate(SLUGS, 1):
        for device, size in (("desktop", (1920, 1080)), ("phone", (390, 844))):
            frame = render_screen(screen_id, device)
            assets.append(Asset(
                f"{screen_id:02d}-{slug}-{device}.png",
                size,
                (frame,),
                max_colours=256,
                kind="shop",
            ))
    return assets


def build_style_sheet():
    image = Image.new("RGBA", (1600, 1000), ROOM)
    draw = ImageDraw.Draw(image)
    text(image, (32, 24), "QUIET INSTRUMENT / VISUAL STYLE", 24, TEXT)
    text(image, (32, 62), "One-pixel charcoal frames. Sea-green active states. The tank stays brightest.", 13, MUTED)
    names = ("ROOM", "PANEL", "PANEL SOLID", "PANEL ALT", "FRAME", "TEXT", "MUTED", "ACTIVE", "ACTIVE DARK", "WARNING", "DANGER", "BLACK")
    for index, (name, colour) in enumerate(zip(names, COLOURS)):
        x = 32 + (index % 4) * 250
        y = 108 + (index // 4) * 92
        draw.rectangle((x, y, x + 64, y + 48), fill=colour, outline=FRAME)
        text(image, (x + 76, y + 4), name, 11, TEXT)
        text(image, (x + 76, y + 24), f"#{colour[0]:02X}{colour[1]:02X}{colour[2]:02X}", 11, MUTED)
    panel(image, (1060, 100, 1560, 340), "PANEL / ONE PIXEL")
    text(image, (1080, 150), "Desktop: right-side overlay", 13, TEXT)
    text(image, (1080, 180), "Phone: bottom sheet", 13, TEXT)
    text(image, (1080, 214), "Square geometry / no soft shadows", 11, MUTED)
    text(image, (32, 402), "PIXEL TYPE / MASK THRESHOLD 128", 13, TEXT)
    text(image, (32, 434), "Small 11 px / readings and metadata", 11, MUTED)
    text(image, (32, 462), "Body 13 px / controls and labels", 13, TEXT)
    text(image, (32, 492), "Heading 16 px / panel titles", 16, TEXT)
    text(image, (32, 530), "Phone body 12 px / compact controls", 12, TEXT)
    for index, state in enumerate(("normal", "hover", "active", "disabled", "focus")):
        button(image, (32 + index * 202, 600, 220 + index * 202, 636), state.upper(), state)
    slider(image, (32, 674, 420, 692), 0.65)
    tabs(image, (480, 666, 1000, 696), ("SHOP", "EQUIPMENT"), 0)
    progress(image, (1060, 672, 1550, 694), 0.62)
    text(image, (32, 738), "EQUIPMENT ICONS / 2 PX CLEAR SPACE AT 16, 4 PX AT 32", 12, MUTED)
    icons = create_icons()
    by_name = {asset.filename: asset for asset in icons}
    for index, equipment in enumerate(("lamp", "heater", "skimmer", "dosers", "feeder", "water_changer", "pumps")):
        x = 32 + index * 220
        image.alpha_composite(by_name[f"icon_{equipment}_16.png"].frames[0], (x, 790))
        image.alpha_composite(by_name[f"icon_{equipment}_32.png"].frames[0], (x + 40, 782))
        text(image, (x, 842), equipment.upper().replace("_", " "), 11, TEXT)
    text(image, (32, 930), "Design assets only. Runtime integration is a separate implementation task.", 13, MUTED)
    return image


def write_style_sheet(path: Path) -> None:
    build_style_sheet().save(path, optimize=False)


def write_ui(output_dir: Path) -> None:
    output_dir.mkdir(parents=True, exist_ok=True)
    export_assets(screen_assets(), output_dir)
    export_assets(create_icons(), output_dir / "icons")
    write_style_sheet(output_dir / "style-sheet.png")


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
        if style_sheet.tobytes() != build_style_sheet().tobytes():
            raise ValueError("style-sheet.png: pixels changed")
