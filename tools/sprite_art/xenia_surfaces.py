from PIL import Image, ImageDraw

from tools.sprite_art.core import Asset, pixel_map

PALETTE = {
    "A": (171, 139, 129),
    "B": (220, 199, 171),
    "C": (241, 222, 193),
    "D": (205, 158, 153),
    "E": (157, 127, 117),
}
BASE_STALK = (
    ".ABBA.",
    ".ABCA.",
    "ABBCA.",
    "ABCCA.",
    ".ABBA.",
    ".ABDA.",
    "ABBCA.",
    "ABCCA.",
    ".ABBA.",
    ".ABCA.",
    "ABDCA.",
    ".ABBA.",
)
DETAIL_PROFILE = (7, 6, 6, 7, 7, 8, 7, 6, 6, 7, 8, 8)
DETAIL_CLUSTERS = (
    (8, 4, 2, "D"), (15, 9, 2, "C"), (10, 15, 2, "E"),
    (14, 21, 3, "D"), (8, 28, 2, "C"), (16, 34, 2, "A"),
    (10, 40, 3, "D"), (14, 46, 2, "C"),
)


def draw_stalk(size):
    if size == "base":
        return pixel_map(BASE_STALK, PALETTE)
    image = Image.new("RGBA", (24, 48))
    draw = ImageDraw.Draw(image)
    for y in range(48):
        left = DETAIL_PROFILE[y % len(DETAIL_PROFILE)]
        right = 16 + (1 if y % 7 in (2, 3) else 0)
        draw.line((left, y, right, y), fill=PALETTE["B"])
        if y % 5 in (1, 2):
            draw.point((left + 2, y), fill=PALETTE["C"])
    for x, y, radius, key in DETAIL_CLUSTERS:
        for dy in (-48, 0, 48):
            draw.ellipse((x - radius, y + dy - radius, x + radius, y + dy + radius), fill=PALETTE[key])
    return image


def draw_end(size, top):
    if size == "base":
        image = Image.new("RGBA", (6, 4))
        draw = ImageDraw.Draw(image)
        if top:
            draw.polygon(((1, 0), (4, 0), (5, 2), (4, 3), (1, 3), (0, 2)), fill=PALETTE["B"])
            draw.point((2, 0), fill=PALETTE["D"])
            draw.point((3, 1), fill=PALETTE["C"])
        else:
            draw.polygon(((1, 0), (4, 0), (5, 2), (6, 3), (0, 3), (1, 2)), fill=PALETTE["A"])
            draw.line((1, 0, 4, 0), fill=PALETTE["B"])
        return image
    image = Image.new("RGBA", (24, 16))
    draw = ImageDraw.Draw(image)
    if top:
        draw.polygon(((7, 0), (16, 0), (21, 7), (18, 15), (6, 15), (3, 8)), fill=PALETTE["B"])
        draw.ellipse((8, 1, 14, 6), fill=PALETTE["D"])
        draw.ellipse((13, 3, 18, 9), fill=PALETTE["C"])
    else:
        draw.polygon(((7, 0), (16, 0), (19, 8), (24, 15), (0, 15), (5, 9)), fill=PALETTE["A"])
        draw.polygon(((7, 0), (16, 0), (18, 6), (6, 6)), fill=PALETTE["B"])
        draw.line((4, 13, 20, 13), fill=PALETTE["E"], width=2)
    return image


def create_assets():
    assets = []
    for size in ("base", "detail"):
        stalk = draw_stalk(size)
        base = draw_end(size, False)
        top = draw_end(size, True)
        assets.extend((
            Asset(f"xenia_cream_stalk_{size}.png", stalk.size, (stalk,)),
            Asset(f"xenia_cream_stalk_base_{size}.png", base.size, (base,)),
            Asset(f"xenia_cream_stalk_top_{size}.png", top.size, (top,)),
        ))
    return assets
