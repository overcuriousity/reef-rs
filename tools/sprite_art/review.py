from pathlib import Path
from typing import Sequence

from PIL import Image, ImageDraw

from tools.sprite_art.core import Asset

BACKGROUND = (20, 23, 27, 255)
TEXT = (220, 224, 228, 255)


def write_review_sheets(
    assets: Sequence[Asset], review_dir: Path, group: str
) -> None:
    review_dir.mkdir(parents=True, exist_ok=True)
    for size in ("base", "detail"):
        selected = [asset for asset in assets if asset.filename.endswith(f"_{size}.png")]
        if not selected:
            continue
        zoom = 4 if size == "base" else 1
        label_width = max(270, max(len(asset.filename) for asset in selected) * 7 + 12)
        rows = []
        for asset in selected:
            width, height = asset.frame_size
            strip = Image.new("RGBA", (width * len(asset.frames), height))
            for index, frame in enumerate(asset.frames):
                strip.paste(frame, (index * width, 0))
            display = strip.resize(
                (strip.width * zoom, strip.height * zoom), Image.Resampling.NEAREST
            )
            rows.append((asset.filename, display))
        width = label_width + max(display.width for _, display in rows) + 16
        height = sum(max(18, display.height + 8) for _, display in rows) + 8
        sheet = Image.new("RGBA", (width, height), BACKGROUND)
        draw = ImageDraw.Draw(sheet)
        y = 8
        for filename, display in rows:
            draw.text((8, y + 3), filename, fill=TEXT)
            background = Image.new("RGBA", display.size, BACKGROUND)
            background.alpha_composite(display)
            sheet.paste(background, (label_width, y))
            y += max(18, display.height + 8)
        sheet.save(review_dir / f"{group}_{size}.png", optimize=False)


def write_tile_preview(
    asset: Asset, path: Path, repeat: tuple[int, int]
) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    zoom = 4 if asset.filename.endswith("_base.png") else 1
    frame = asset.frames[0]
    repeated = Image.new(
        "RGBA", (frame.width * repeat[0], frame.height * repeat[1])
    )
    for y in range(repeat[1]):
        for x in range(repeat[0]):
            repeated.paste(frame, (x * frame.width, y * frame.height))
    display = repeated.resize(
        (repeated.width * zoom, repeated.height * zoom), Image.Resampling.NEAREST
    )
    sheet = Image.new("RGBA", (max(300, display.width + 16), display.height + 34), BACKGROUND)
    ImageDraw.Draw(sheet).text((8, 8), asset.filename, fill=TEXT)
    sheet.alpha_composite(display, (8, 26))
    sheet.save(path, optimize=False)
