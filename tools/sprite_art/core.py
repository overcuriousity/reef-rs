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
        "shop": r"[a-z0-9_-]+\.png",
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
    missing = sorted(expected.keys() - actual)
    if missing:
        raise ValueError(f"inventory mismatch: missing={missing}")
    for filename, asset in expected.items():
        sheet = strip(asset)
        with Image.open(output_dir / filename) as reopened:
            reopened.load()
            if reopened.mode != "RGBA" or reopened.size != sheet.size:
                raise ValueError(f"{filename}: exported format changed")
            if reopened.tobytes() != sheet.tobytes():
                raise ValueError(f"{filename}: exported pixels changed")
