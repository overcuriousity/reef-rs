from PIL import Image, ImageDraw

from tools.sprite_art.core import Asset, pixel_map
from tools.sprite_art.pocillopora_surfaces import PALETTES
from tools.sprite_art.xenia_surfaces import PALETTE as XENIA

PLUG = {"base": (115, 111, 99), "light": (157, 151, 134), "dark": (74, 73, 68)}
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


def draw_frag(prefix, size):
    cell = (16, 16) if size == "base" else (64, 64)
    image = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    if size == "base":
        draw.polygon(((5, 11), (11, 11), (13, 14), (12, 15), (3, 15), (2, 14)), fill=PLUG["dark"])
        draw.rectangle((4, 11, 11, 13), fill=PLUG["base"])
        draw.line((5, 11, 10, 11), fill=PLUG["light"])
        if prefix.startswith("pocillopora"):
            palette = PALETTES[prefix.rsplit("_", 1)[1]]
            draw.line((8, 12, 8, 4), fill=palette["mid"], width=3)
            draw.line((8, 9, 4, 5), fill=palette["mid"], width=2)
            draw.line((8, 8, 12, 3), fill=palette["mid"], width=2)
            for x, y in ((8, 3), (4, 4), (12, 2)):
                draw.point((x, y), fill=palette["light"])
            draw.point((8, 7), fill=palette["pit"])
        else:
            draw.line((8, 12, 8, 7), fill=XENIA["B"], width=2)
            for dx, dy in ((0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)):
                draw.line((8, 7, 8 + dx * 4, 7 + dy * 4), fill=XENIA["D"])
                draw.point((8 + dx * 4, 7 + dy * 4), fill=XENIA["C"])
        return image
    draw.polygon(((20, 47), (44, 47), (53, 56), (49, 62), (14, 62), (10, 56)), fill=PLUG["dark"])
    draw.rectangle((16, 46, 47, 55), fill=PLUG["base"])
    draw.line((19, 47, 43, 47), fill=PLUG["light"], width=3)
    if prefix.startswith("pocillopora"):
        palette = PALETTES[prefix.rsplit("_", 1)[1]]
        for points, width in (
            (((31, 48), (31, 29), (29, 13)), 8),
            (((30, 37), (20, 27), (15, 14)), 6),
            (((32, 34), (43, 24), (48, 10)), 6),
            (((30, 29), (36, 19), (35, 7)), 5),
        ):
            draw.line(points, fill=palette["mid"], width=width, joint="curve")
            draw.line(points, fill=palette["base"], width=max(2, width - 3), joint="curve")
            x, y = points[-1]
            radius = width // 2
            draw.ellipse((x - radius, y - radius, x + radius, y + radius), fill=palette["light"])
        for x, y in ((30, 42), (30, 31), (28, 22), (21, 28), (17, 19), (40, 26), (45, 17), (34, 17)):
            draw.ellipse((x - 1, y - 1, x + 1, y + 1), fill=palette["pit"])
            draw.point((x, y), fill=palette["mid"])
    else:
        draw.line((31, 48, 31, 28), fill=XENIA["A"], width=8)
        draw.line((31, 47, 31, 28), fill=XENIA["B"], width=4)
        centre = (31, 27)
        for dx, dy in ((0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)):
            end = (31 + dx * 18, 27 + dy * 18)
            draw.line((centre, end), fill=XENIA["D"], width=3)
            draw.line((centre, end), fill=XENIA["C"], width=1)
            for t in (0.45, 0.68, 0.82):
                x = 31 + dx * 18 * t
                y = 27 + dy * 18 * t
                draw.line((round(x - dy * 3), round(y + dx * 3), round(x + dy * 3), round(y - dx * 3)), fill=XENIA["C"])
        draw.ellipse((27, 24, 35, 30), fill=XENIA["B"])
    return image


def create_frags():
    assets = []
    for prefix in ("pocillopora_pink", "pocillopora_green", "pocillopora_brown", "xenia_cream"):
        for size in ("base", "detail"):
            frame = draw_frag(prefix, size)
            assets.append(Asset(f"{prefix}_frag_{size}.png", frame.size, (frame,), kind="shop"))
    frame = pixel_map(CANNOT_STAND, {"R": (205, 103, 96)})
    assets.append(Asset("frag_cannot_stand.png", (8, 8), (frame,), kind="shop"))
    return assets
