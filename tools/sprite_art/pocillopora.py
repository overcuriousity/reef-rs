from PIL import Image, ImageDraw

from tools.sprite_art.core import Asset

PALETTES = {
    "pink": {
        "base": (154, 91, 101),
        "mid": (185, 116, 124),
        "light": (213, 151, 153),
        "dark": (105, 66, 78),
        "aperture": (82, 55, 65),
        "glow": (244, 91, 45),
    },
    "green": {
        "base": (100, 125, 69),
        "mid": (132, 151, 85),
        "light": (173, 182, 111),
        "dark": (64, 86, 53),
        "aperture": (48, 67, 43),
        "glow": (76, 229, 101),
    },
}
BASE_CLUSTERS = (
    (1, 2, 1, "mid", True),
    (5, 1, 1, "light", False),
    (9, 3, 1, "dark", True),
    (14, 2, 1, "mid", False),
    (3, 6, 1, "dark", False),
    (7, 7, 1, "mid", True),
    (12, 6, 1, "light", False),
    (0, 10, 1, "light", True),
    (4, 12, 1, "mid", False),
    (9, 11, 1, "dark", True),
    (14, 13, 1, "light", False),
    (7, 15, 1, "mid", True),
)
DETAIL_CLUSTERS = (
    (2, 5, 4, "mid", True), (13, 3, 3, "light", False),
    (24, 8, 5, "dark", True), (39, 4, 4, "mid", False),
    (53, 7, 5, "light", True), (63, 15, 4, "dark", False),
    (8, 18, 5, "dark", False), (19, 23, 3, "mid", True),
    (33, 18, 4, "light", False), (46, 24, 6, "mid", True),
    (58, 29, 3, "light", False), (1, 32, 5, "light", True),
    (13, 37, 4, "mid", False), (28, 34, 5, "dark", True),
    (40, 39, 3, "light", False), (54, 42, 5, "mid", True),
    (63, 48, 4, "dark", False), (6, 52, 6, "mid", True),
    (21, 55, 3, "light", False), (34, 51, 4, "dark", True),
    (47, 57, 5, "light", False), (59, 62, 4, "mid", True),
    (16, 64, 5, "dark", False), (31, 63, 3, "light", True),
)


def wrapped_ellipse(draw, size, x, y, radius, fill):
    width, height = size
    for dx in (-width, 0, width):
        for dy in (-height, 0, height):
            draw.ellipse(
                (x + dx - radius, y + dy - radius, x + dx + radius, y + dy + radius),
                fill=fill,
            )


def draw_tissue(form, size):
    cell = (16, 16) if size == "base" else (64, 64)
    clusters = BASE_CLUSTERS if size == "base" else DETAIL_CLUSTERS
    palette = PALETTES[form]
    image = Image.new("RGBA", cell, (*palette["base"], 255))
    glow = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    glow_draw = ImageDraw.Draw(glow)
    for x, y, radius, key, fluorescent in clusters:
        wrapped_ellipse(draw, cell, x, y, radius, palette[key])
        if fluorescent:
            glow_radius = max(1, radius // 2)
            wrapped_ellipse(glow_draw, cell, x, y, glow_radius, palette["glow"])
    aperture_points = ((6, 4), (11, 9), (2, 14)) if size == "base" else ((17, 12), (37, 29), (9, 45), (50, 51), (29, 59))
    for x, y in aperture_points:
        radius = 0 if size == "base" else 1
        wrapped_ellipse(draw, cell, x, y, radius, palette["aperture"])
    return image, glow


def draw_polyp(form, size, withdrawn):
    cell_size = 3 if size == "base" else 12
    cell = (cell_size, cell_size)
    palette = PALETTES[form]
    image = Image.new("RGBA", cell)
    glow = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    glow_draw = ImageDraw.Draw(glow)
    if size == "base":
        if withdrawn:
            draw.point((1, 1), fill=palette["light"])
            glow_draw.point((1, 1), fill=palette["glow"])
        else:
            draw.point((1, 1), fill=palette["mid"])
            for point in ((1, 0), (0, 1), (2, 1), (1, 2)):
                draw.point(point, fill=palette["light"])
                glow_draw.point(point, fill=palette["glow"])
        return image, glow
    center = (6, 7)
    if withdrawn:
        draw.ellipse((3, 4, 9, 10), fill=palette["dark"])
        draw.ellipse((4, 5, 8, 9), fill=palette["mid"])
        draw.point((6, 7), fill=palette["light"])
        glow_draw.point((6, 7), fill=palette["glow"])
        return image, glow
    endpoints = ((6, 0), (9, 1), (11, 4), (11, 7), (8, 10), (4, 11), (1, 8), (1, 3))
    for x, y in endpoints:
        draw.line((center[0], center[1], x, y), fill=palette["dark"], width=3)
        draw.line((center[0], center[1], x, y), fill=palette["light"], width=1)
        glow_draw.point((x, y), fill=palette["glow"])
        glow_draw.point((x, min(11, y + 1)), fill=palette["glow"])
    draw.ellipse((3, 4, 9, 10), fill=palette["mid"])
    draw.ellipse((5, 6, 7, 8), fill=palette["aperture"])
    return image, glow


def draw_tip(form, size):
    dimension = 8 if size == "base" else 32
    cell = (dimension, dimension)
    palette = PALETTES[form]
    image = Image.new("RGBA", cell)
    glow = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    glow_draw = ImageDraw.Draw(glow)
    if size == "base":
        draw.ellipse((1, 0, 6, 5), fill=palette["light"])
        draw.rectangle((1, 3, 6, 7), fill=palette["mid"])
        draw.rectangle((2, 5, 5, 7), fill=palette["base"])
        points = ((3, 1), (5, 3), (2, 5))
    else:
        draw.ellipse((5, 1, 26, 21), fill=palette["light"])
        draw.rectangle((5, 12, 26, 31), fill=palette["mid"])
        draw.rectangle((8, 23, 23, 31), fill=palette["base"])
        draw.arc((7, 3, 24, 20), 195, 345, fill=palette["mid"], width=3)
        points = ((15, 6), (23, 12), (10, 18), (19, 23), (12, 28))
    for x, y in points:
        radius = 0 if size == "base" else 1
        draw.ellipse((x - radius, y - radius, x + radius, y + radius), fill=palette["aperture"])
        glow_draw.point((x, y), fill=palette["glow"])
        if size == "detail":
            glow_draw.point((x + 1, y), fill=palette["glow"])
    return image, glow


def create_assets():
    assets = []
    for form in ("pink", "green"):
        for size in ("base", "detail"):
            tissue, tissue_glow = draw_tissue(form, size)
            tissue_cell = tissue.size
            assets.extend((
                Asset(f"pocillopora_{form}_tissue_{size}.png", tissue_cell, (tissue,)),
                Asset(f"pocillopora_{form}_tissue_glow_{size}.png", tissue_cell, (tissue_glow,)),
            ))
            polyp_frames = []
            glow_frames = []
            for withdrawn in (False, True):
                polyp, polyp_glow = draw_polyp(form, size, withdrawn)
                polyp_frames.append(polyp)
                glow_frames.append(polyp_glow)
            polyp_cell = polyp_frames[0].size
            assets.extend((
                Asset(f"pocillopora_{form}_polyp_{size}.png", polyp_cell, tuple(polyp_frames)),
                Asset(f"pocillopora_{form}_polyp_glow_{size}.png", polyp_cell, tuple(glow_frames)),
            ))
            tip, tip_glow = draw_tip(form, size)
            assets.extend((
                Asset(f"pocillopora_{form}_tip_{size}.png", tip.size, (tip,)),
                Asset(f"pocillopora_{form}_tip_glow_{size}.png", tip.size, (tip_glow,)),
            ))
    return assets
