from PIL import Image, ImageDraw

from tools.sprite_art.core import Asset

PALETTES = {
    "pink": {
        "base": (183, 105, 124),
        "mid": (199, 126, 140),
        "light": (222, 158, 165),
        "pit": (145, 79, 99),
        "glow": (255, 255, 255),
    },
    "green": {
        "base": (96, 145, 79),
        "mid": (119, 166, 94),
        "light": (157, 192, 119),
        "pit": (69, 112, 60),
        "glow": (255, 255, 255),
    },
    # no host pigment: the colour of the symbionts alone (Dove et al. 1995, Biol. Bull. 189:288)
    "brown": {
        "base": (139, 104, 68),
        "mid": (158, 122, 84),
        "light": (186, 152, 110),
        "pit": (104, 76, 50),
        "glow": (255, 255, 255),
    },
}
SKELETON = {
    "base": (218, 211, 190),
    "mid": (235, 229, 208),
    "pit": (181, 177, 160),
}
SYMBIONTS = {
    "pocillopora_pink": (139, 102, 55),
    "pocillopora_green": (139, 102, 55),
    "pocillopora_brown": (139, 102, 55),
    "xenia_cream": (177, 145, 96),
    "montipora_orange": (139, 102, 55),
    "montipora_green": (139, 102, 55),
    "montipora_purple": (139, 102, 55),
}
BASE_TISSUE = (
    "ABBAAAAAAAAAABAA",
    "ABBBAAAAAACAAAAA",
    "AABBAAAAAACCCAAA",
    "AAAAAAAAACCCAAAA",
    "AAAAAACAAACCAAAA",
    "AACAAACCAABBAAAA",
    "ACCCAACCAABBBAAA",
    "ACCCAAAAAABBBAAA",
    "AACCAAAAAAAABAAA",
    "AAABBBAAAAABBBAA",
    "AAABBBCCAABBBBAA",
    "AAAAAACCCAAAAAAA",
    "ABBAAACCCAAAAACC",
    "ABBAAAAAACAAAACC",
    "AAAAAAAAAAAAAAAA",
    "ABBAAAAAAAAAABAA",
)
DETAIL_WARTS = (
    (8, 8, 4, 3),
    (27, 6, 5, 3),
    (47, 13, 4, 3),
    (16, 25, 5, 3),
    (38, 31, 4, 3),
    (58, 39, 4, 4),
    (7, 48, 4, 3),
    (27, 55, 5, 3),
    (48, 59, 4, 3),
)
DETAIL_PITS = (
    (2, 5), (11, 2), (19, 8), (29, 4), (39, 10), (51, 5), (60, 9),
    (6, 16), (15, 13), (25, 19), (34, 14), (45, 20), (56, 16),
    (1, 27), (10, 23), (20, 31), (30, 25), (41, 30), (52, 26), (62, 32),
    (5, 39), (15, 35), (24, 43), (35, 38), (46, 44), (57, 39),
    (1, 52), (11, 48), (20, 56), (31, 50), (42, 58), (51, 51), (61, 56),
    (6, 63), (26, 63), (47, 63),
)


def wrapped_ellipse(draw, size, x, y, rx, ry, fill):
    width, height = size
    for dx in (-width, 0, width):
        for dy in (-height, 0, height):
            draw.ellipse((x + dx - rx, y + dy - ry, x + dx + rx, y + dy + ry), fill=fill)


def draw_tissue(form, size):
    palette = PALETTES[form]
    if size == "base":
        image = Image.new("RGBA", (16, 16))
        colours = {"A": palette["base"], "B": palette["mid"], "C": palette["light"]}
        for y, row in enumerate(BASE_TISSUE):
            for x, key in enumerate(row):
                image.putpixel((x, y), (*colours[key], 255))
        glow = Image.new("RGBA", image.size)
        if form == "green":
            glow_draw = ImageDraw.Draw(glow)
            for x, y in ((2, 1), (11, 2), (6, 6), (13, 10), (3, 13)):
                glow_draw.point((x, y), fill=palette["glow"])
        return image, glow

    image = Image.new("RGBA", (64, 64), (*palette["base"], 255))
    glow = Image.new("RGBA", image.size)
    draw = ImageDraw.Draw(image)
    glow_draw = ImageDraw.Draw(glow)
    for x, y, rx, ry in DETAIL_WARTS:
        wrapped_ellipse(draw, image.size, x, y, rx, ry, palette["mid"])
        wrapped_ellipse(draw, image.size, x, y, max(1, rx - 2), 1, palette["light"])
    for index, (x, y) in enumerate(DETAIL_PITS):
        wrapped_ellipse(draw, image.size, x, y, 1, 1, palette["pit"])
        draw.point((x, y), fill=palette["base"])
        if form == "green" and index % 3 == 0:
            wrapped_ellipse(glow_draw, image.size, x, y - 1, 1, 0, palette["glow"])
    return image, glow


def draw_skeleton(size):
    cell = (16, 16) if size == "base" else (64, 64)
    image = Image.new("RGBA", cell, (*SKELETON["base"], 255))
    draw = ImageDraw.Draw(image)
    if size == "base":
        for y, row in enumerate(BASE_TISSUE):
            for x, key in enumerate(row):
                if key == "C":
                    image.putpixel((x, y), (*SKELETON["mid"], 255))
        for x, y in ((3, 4), (11, 3), (7, 10), (14, 13)):
            draw.point((x, y), fill=SKELETON["pit"])
    else:
        for x, y, rx, ry in DETAIL_WARTS:
            wrapped_ellipse(draw, cell, x, y, rx, ry, SKELETON["mid"])
        for x, y in DETAIL_PITS:
            wrapped_ellipse(draw, cell, x, y, 1, 1, SKELETON["pit"])
            draw.point((x, y), fill=SKELETON["base"])
    return image


def draw_tip(form, size, direction="up"):
    dimension = 8 if size == "base" else 32
    cell = (dimension, dimension)
    palette = PALETTES[form]
    image = Image.new("RGBA", cell)
    glow = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    glow_draw = ImageDraw.Draw(glow)
    if size == "base":
        if direction == "up":
            draw.ellipse((1, 0, 6, 5), fill=palette["light"])
            draw.rectangle((1, 3, 6, 7), fill=palette["mid"])
            draw.rectangle((1, 5, 6, 7), fill=palette["base"])
            pits = ((3, 2), (5, 4), (2, 6))
        else:
            if direction == "left":
                draw.line((2, 2, 6, 7), fill=palette["mid"], width=5)
                draw.ellipse((0, 0, 4, 4), fill=palette["light"])
                draw.line((4, 5, 6, 7), fill=palette["base"], width=3)
                pits = ((2, 2), (5, 6))
            else:
                draw.line((5, 2, 1, 7), fill=palette["mid"], width=5)
                draw.ellipse((3, 0, 7, 4), fill=palette["light"])
                draw.line((3, 5, 1, 7), fill=palette["base"], width=3)
                pits = ((5, 2), (2, 6))
    else:
        if direction == "up":
            draw.ellipse((5, 0, 26, 18), fill=palette["light"])
            draw.rectangle((5, 10, 26, 31), fill=palette["mid"])
            draw.rectangle((5, 21, 26, 31), fill=palette["base"])
            pits = ((11, 7), (21, 5), (16, 14), (8, 23), (25, 27))
        else:
            if direction == "left":
                draw.line((9, 8, 25, 31), fill=palette["mid"], width=18)
                draw.ellipse((0, 0, 18, 17), fill=palette["light"])
                draw.line((18, 20, 25, 31), fill=palette["base"], width=14)
                pits = ((8, 5), (13, 11), (20, 24), (24, 29))
            else:
                draw.line((22, 8, 6, 31), fill=palette["mid"], width=18)
                draw.ellipse((13, 0, 31, 17), fill=palette["light"])
                draw.line((13, 20, 6, 31), fill=palette["base"], width=14)
                pits = ((23, 5), (18, 11), (11, 24), (7, 29))
    for index, (x, y) in enumerate(pits):
        if image.getpixel((x, y))[3]:
            radius = 0 if size == "base" else 1
            draw.ellipse((x - radius, y - radius, x + radius, y + radius), fill=palette["pit"])
            if form == "green" and index % 2 == 0:
                glow_draw.point((x, y - 1), fill=palette["glow"])
    return image, glow


def create_surface_assets():
    assets = []
    for form in ("pink", "green"):
        for size in ("base", "detail"):
            tissue, tissue_glow = draw_tissue(form, size)
            assets.append(Asset(f"pocillopora_{form}_tissue_{size}.png", tissue.size, (tissue,)))
            if form == "green":
                assets.append(Asset(f"pocillopora_{form}_tissue_glow_{size}.png", tissue.size, (tissue_glow,)))
            tip, tip_glow = draw_tip(form, size)
            assets.append(Asset(f"pocillopora_{form}_tip_{size}.png", tip.size, (tip,)))
            if form == "green":
                assets.append(Asset(f"pocillopora_{form}_tip_glow_{size}.png", tip.size, (tip_glow,)))
            left, left_glow = draw_tip(form, size, "left")
            right, right_glow = draw_tip(form, size, "right")
            assets.append(Asset(f"pocillopora_{form}_tip45_{size}.png", tip.size, (left, right)))
            if form == "green":
                assets.append(Asset(f"pocillopora_{form}_tip45_glow_{size}.png", tip.size, (left_glow, right_glow)))
    for size in ("base", "detail"):
        skeleton = draw_skeleton(size)
        assets.append(Asset(f"pocillopora_skeleton_tile_{size}.png", skeleton.size, (skeleton,)))
    return assets


def create_symbionts():
    assets = []
    for name, colour in SYMBIONTS.items():
        frame = Image.new("RGBA", (8, 8), (*colour, 255))
        assets.append(Asset(f"{name}_symbiont_swatch.png", frame.size, (frame,), kind="swatch"))
    return assets
