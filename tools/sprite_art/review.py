from pathlib import Path
from typing import Sequence

from PIL import Image, ImageDraw

from tools.sprite_art.core import Asset, strip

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


def assemble_pocillopora_branch(assets: Sequence[Asset], form: str, size: str) -> Image.Image:
    by_name = {asset.filename: asset for asset in assets}
    tissue = by_name[f"pocillopora_{form}_tissue_{size}.png"].frames[0]
    tip = by_name[f"pocillopora_{form}_tip_{size}.png"].frames[0]
    tip45 = by_name[f"pocillopora_{form}_tip45_{size}.png"].frames
    cell = 2 if size == "base" else 8
    cell_mask = Image.new("L", (40, 40))
    mask_draw = ImageDraw.Draw(cell_mask)
    mask_draw.line((19, 36, 18, 28), fill=255, width=5)
    mask_draw.line((18, 28, 20, 18), fill=255, width=4)
    mask_draw.line((20, 18, 19, 10), fill=255, width=3)
    mask_draw.line((19, 26, 14, 22), fill=255, width=5)
    mask_draw.line((14, 22, 10, 17), fill=255, width=4)
    mask_draw.line((10, 17, 8, 14), fill=255, width=3)
    mask_draw.line((19, 30, 25, 27), fill=255, width=5)
    mask_draw.line((25, 27, 28, 22), fill=255, width=4)
    mask_draw.line((28, 22, 31, 18), fill=255, width=3)
    mask = cell_mask.resize((40 * cell, 40 * cell), Image.Resampling.NEAREST)
    branch = Image.new("RGBA", mask.size)
    for cy in range(40):
        for cx in range(40):
            if not cell_mask.getpixel((cx, cy)):
                continue
            source_x = (cx * cell) % tissue.width
            source_y = (cy * cell) % tissue.height
            piece = tissue.crop((source_x, source_y, source_x + cell, source_y + cell))
            branch.alpha_composite(piece, (cx * cell, cy * cell))
    branch.alpha_composite(tip, (17 * cell, 7 * cell))
    branch.alpha_composite(tip45[0], (7 * cell, 12 * cell))
    branch.alpha_composite(tip45[1], (28 * cell, 17 * cell))
    return branch


def write_branch_review(
    assets: Sequence[Asset], reference_path: Path, output_dir: Path
) -> None:
    output_dir.mkdir(parents=True, exist_ok=True)
    for size in ("base", "detail"):
        assembly = assemble_pocillopora_branch(assets, "pink", size)
        zoom = 4 if size == "base" else 1
        display = assembly.resize(
            (assembly.width * zoom, assembly.height * zoom), Image.Resampling.NEAREST
        )
        sheet = Image.new("RGBA", (900, 390), BACKGROUND)
        draw = ImageDraw.Draw(sheet)
        draw.text((12, 10), f"Pocillopora two-fork assembly | {size}", fill=TEXT)
        draw.text((12, 28), "Only tissue, tip and two-frame tip45 pieces", fill=TEXT)
        sheet.alpha_composite(display, (12, 52))
        with Image.open(reference_path) as source:
            reference = source.convert("RGB")
            reference.thumbnail((540, 290), Image.Resampling.LANCZOS)
            sheet.paste(reference, (340, 52))
        draw.text((340, 350), "Reference: pocillopora-1 | Siharaditia | CC BY-SA 4.0", fill=TEXT)
        sheet.save(output_dir / f"pocillopora_branch_{size}.png", optimize=False)


def write_pocillopora_polyp_motion(assets: Sequence[Asset], output_dir: Path) -> None:
    by_name = {asset.filename: asset for asset in assets}
    output_dir.mkdir(parents=True, exist_ok=True)
    order = (0, 1, 2, 3, 2, 1, 0)
    sheet = Image.new("RGBA", (420, 2 * 3 * 58 + 34), BACKGROUND)
    sheet_draw = ImageDraw.Draw(sheet)
    y = 8
    for size in ("base", "detail"):
        zoom = 12 if size == "base" else 3
        tissue = by_name[f"pocillopora_green_tissue_{size}.png"].frames[0]
        for lean in ("upright", "slight", "strong"):
            polyp = by_name[f"pocillopora_green_polyp_{lean}_{size}.png"]
            sheet_draw.text((8, y + 12), f"{size} | {lean}", fill=TEXT)
            for index, stage in enumerate(order):
                frame = Image.new("RGBA", polyp.frame_size, (*tissue.getpixel((0, 0))[:3], 255))
                frame.alpha_composite(polyp.frames[stage])
                frame = frame.resize((36, 36), Image.Resampling.NEAREST)
                sheet.alpha_composite(frame, (128 + index * 38, y))
            y += 58
        gif_frames = []
        for stage in order:
            canvas = Image.new("RGBA", (120, 52), BACKGROUND)
            for column, current_lean in enumerate(("upright", "slight", "strong")):
                current = by_name[f"pocillopora_green_polyp_{current_lean}_{size}.png"]
                frame = Image.new("RGBA", current.frame_size, (*tissue.getpixel((0, 0))[:3], 255))
                frame.alpha_composite(current.frames[stage])
                canvas.alpha_composite(frame.resize((36, 36), Image.Resampling.NEAREST), (column * 40 + 2, 12))
            gif_frames.append(canvas.convert("P", palette=Image.Palette.ADAPTIVE))
        gif_frames[0].save(
            output_dir / f"pocillopora_polyp_motion_{size}.gif",
            save_all=True,
            append_images=gif_frames[1:],
            duration=120,
            loop=0,
        )
    sheet.save(output_dir / "pocillopora_polyp_motion.png", optimize=False)


def shift_stalk_rows(image: Image.Image, maximum_shift: int) -> Image.Image:
    shifted = Image.new("RGBA", image.size)
    for y in range(image.height):
        offset = round(maximum_shift * (image.height - 1 - y) / (image.height - 1))
        shifted.alpha_composite(image.crop((0, y, image.width, y + 1)), (offset, y))
    return shifted


def assemble_xenia_crown(assets: Sequence[Asset], size: str, lean: str, phase: int) -> Image.Image:
    by_name = {asset.filename: asset for asset in assets}
    scale = 1 if size == "base" else 4
    scene = Image.new("RGBA", (60 * scale, 100 * scale))
    tile = by_name[f"xenia_cream_stalk_{size}.png"].frames[0]
    stalk = Image.new("RGBA", (tile.width, tile.height * 4))
    for repeat in range(4):
        stalk.alpha_composite(tile, (0, repeat * tile.height))
    stalk = shift_stalk_rows(stalk, 2 * scale if lean == "strong" else 0)
    scene.alpha_composite(stalk, (27 * scale, 34 * scale))
    scene.alpha_composite(by_name[f"xenia_cream_stalk_base_{size}.png"].frames[0], (27 * scale, 82 * scale))
    scene.alpha_composite(by_name[f"xenia_cream_stalk_top_{size}.png"].frames[0], (27 * scale, 30 * scale))
    pulse = by_name[f"xenia_cream_pulse_{lean}_{size}.png"]
    anchor = (6 * scale, 11 * scale)
    offsets = ((-2, -1), (0, -1), (2, -1), (-3, 0), (-1, 0), (1, 0), (3, 0), (0, 1))
    for x, y in offsets:
        scene.alpha_composite(pulse.frames[phase], (30 * scale + x * scale - anchor[0], 34 * scale + y * scale - anchor[1]))
    return scene


def write_xenia_motion(assets: Sequence[Asset], output_dir: Path) -> None:
    output_dir.mkdir(parents=True, exist_ok=True)
    sheet = Image.new("RGBA", (1500, 1370), BACKGROUND)
    draw = ImageDraw.Draw(sheet)
    row_y = (0, 240, 480, 930)
    for row, (size, lean) in enumerate((("base", "upright"), ("base", "strong"), ("detail", "upright"), ("detail", "strong"))):
        zoom = 2 if size == "base" else 1
        for phase in range(6):
            scene = assemble_xenia_crown(assets, size, lean, phase)
            display = scene.resize((scene.width * zoom, scene.height * zoom), Image.Resampling.NEAREST)
            x = phase * 240
            y = row_y[row]
            draw.text((x + 4, y + 4), f"{size} | {lean} | {phase}", fill=TEXT)
            sheet.alpha_composite(display, (x, y + 20))
        gif_frames = []
        for phase in range(6):
            scene = assemble_xenia_crown(assets, size, lean, phase)
            gif_frames.append(scene.convert("P", palette=Image.Palette.ADAPTIVE))
        gif_frames[0].save(
            output_dir / f"xenia_crown_motion_{size}_{lean}.gif",
            save_all=True,
            append_images=gif_frames[1:],
            duration=180,
            loop=0,
        )
    sheet.save(output_dir / "xenia_crown_motion.png", optimize=False)

    remnants = Image.new("RGBA", (420, 210), BACKGROUND)
    draw = ImageDraw.Draw(remnants)
    by_name = {asset.filename: asset for asset in assets}
    positions = (12, 120, 230, 340)
    for index, (size, rows) in enumerate((("base", 2), ("base", 3), ("detail", 2), ("detail", 3))):
        tile = by_name[f"xenia_cream_stalk_{size}.png"].frames[0]
        remnant = Image.new("RGBA", (tile.width, tile.height * rows))
        for row in range(rows):
            remnant.alpha_composite(tile, (0, row * tile.height))
        zoom = 3 if size == "base" else 1
        display = remnant.resize((remnant.width * zoom, remnant.height * zoom), Image.Resampling.NEAREST)
        x = positions[index]
        draw.text((x, 8), f"{size}: {rows} tile rows", fill=TEXT)
        remnants.alpha_composite(display, (x, 28))
    remnants.save(output_dir / "xenia_stalk_remnants.png", optimize=False)


def lighting_variants(image: Image.Image) -> tuple[Image.Image, Image.Image]:
    variants = []
    for factors in ((0.42, 0.68, 1.00), (0.10, 0.15, 0.28)):
        result = Image.new("RGBA", image.size)
        result.putdata([
            (round(r * factors[0]), round(g * factors[1]), round(b * factors[2]), a)
            for r, g, b, a in image.getdata()
        ])
        variants.append(result)
    return tuple(variants)


def write_lighting_review(image: Image.Image, path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    for suffix, variant in zip(("blue", "moon"), lighting_variants(image)):
        sheet = Image.new("RGBA", (image.width, image.height + 24), BACKGROUND)
        ImageDraw.Draw(sheet).text(
            (8, 6),
            "Review-only RGB multiplication; not simulation output",
            fill=TEXT,
        )
        sheet.alpha_composite(variant, (0, 24))
        sheet.save(path.with_name(f"{path.stem}_{suffix}.png"), optimize=False)


def silhouette(image: Image.Image) -> Image.Image:
    result = Image.new("RGBA", image.size)
    result.putdata([
        (30, 34, 36, 255) if alpha else (0, 0, 0, 0)
        for alpha in image.getchannel("A").getdata()
    ])
    return result


def write_clownfish_prototypes(prototypes, output_dir: Path) -> None:
    output_dir.mkdir(parents=True, exist_ok=True)
    colour_sheet = Image.new("RGBA", (660, 190 * len(prototypes) + 20), BACKGROUND)
    silhouette_sheet = Image.new("RGBA", colour_sheet.size, BACKGROUND)
    for row, (stage, size, frame) in enumerate(prototypes):
        zoom = 4 if size == "base" else 1
        display = frame.resize((frame.width * zoom, frame.height * zoom), Image.Resampling.NEAREST)
        y = 12 + row * 190
        shape = silhouette(display)
        for sheet, image in ((colour_sheet, display), (silhouette_sheet, shape)):
            draw = ImageDraw.Draw(sheet)
            draw.text((8, y), f"{stage} | {size}", fill=TEXT)
            sheet.alpha_composite(image, (12, y + 20))
            sheet.alpha_composite(shape, (330, y + 20))
    colour_sheet.save(output_dir / "clownfish_prototypes.png", optimize=False)
    silhouette_sheet.save(output_dir / "clownfish_prototypes_silhouette.png", optimize=False)


def write_animation_gif(asset: Asset, path: Path, duration=120, zoom=4) -> None:
    frames = []
    for frame in asset.frames:
        background = Image.new("RGBA", frame.size, BACKGROUND)
        background.alpha_composite(frame)
        display = background.resize(
            (frame.width * zoom, frame.height * zoom), Image.Resampling.NEAREST
        )
        frames.append(display.convert("P", palette=Image.Palette.ADAPTIVE))
    frames[0].save(
        path,
        save_all=True,
        append_images=frames[1:],
        duration=duration,
        loop=0,
    )


def write_before_after(before: Image.Image, after: Image.Image, path: Path) -> None:
    height = max(before.height, after.height) + 34
    sheet = Image.new("RGBA", (before.width + after.width + 36, height), BACKGROUND)
    draw = ImageDraw.Draw(sheet)
    draw.text((8, 8), "BEFORE | first pass", fill=TEXT)
    draw.text((before.width + 28, 8), "AFTER | refined", fill=TEXT)
    sheet.alpha_composite(before.convert("RGBA"), (8, 28))
    sheet.alpha_composite(after.convert("RGBA"), (before.width + 28, 28))
    path.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(path, optimize=False)


def write_flat_contact(assets: Sequence[Asset], path: Path, zoom=2) -> None:
    rows = []
    for asset in assets:
        image = strip(asset)
        display = image.resize((image.width * zoom, image.height * zoom), Image.Resampling.NEAREST)
        rows.append((asset.filename, display))
    label_width = max(280, max(len(name) for name, _ in rows) * 7 + 12)
    width = label_width + max(image.width for _, image in rows) + 16
    height = sum(max(24, image.height + 8) for _, image in rows) + 8
    sheet = Image.new("RGBA", (width, height), BACKGROUND)
    draw = ImageDraw.Draw(sheet)
    y = 8
    for name, image in rows:
        draw.text((8, y + 4), name, fill=TEXT)
        sheet.alpha_composite(image, (label_width, y))
        y += max(24, image.height + 8)
    path.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(path, optimize=False)
