from PIL import Image, ImageDraw

from tools.sprite_art.core import Asset
from tools.sprite_art.pocillopora_surfaces import PALETTES as POC_PALETTES
from tools.sprite_art.xenia_surfaces import PALETTE as XENIA_PALETTE


def pocillopora_portrait(form):
    palette = POC_PALETTES[form]
    image = Image.new("RGBA", (96, 96))
    draw = ImageDraw.Draw(image)
    branches = (
        ((48, 86), (47, 63), (49, 41), (47, 17), 10),
        ((47, 68), (35, 56), (28, 39), (20, 23), 9),
        ((49, 70), (63, 57), (72, 39), (79, 23), 9),
        ((45, 58), (36, 44), (39, 27), (36, 14), 7),
        ((54, 54), (61, 41), (59, 27), (65, 13), 7),
        ((36, 59), (25, 57), (17, 46), (12, 37), 6),
        ((62, 61), (75, 59), (83, 48), (87, 37), 6),
    )
    for *points, width in branches:
        draw.line(tuple(points), fill=palette["mid"], width=width, joint="curve")
        draw.line(tuple(points), fill=palette["base"], width=max(2, width - 4), joint="curve")
        x, y = points[-1]
        radius = max(3, width // 2)
        draw.ellipse((x - radius, y - radius, x + radius, y + radius), fill=palette["light"])
    pits = ((47, 74), (46, 57), (50, 45), (46, 31), (34, 52), (29, 39), (22, 27), (62, 54), (70, 41), (77, 28), (38, 36), (37, 22), (61, 32), (63, 20), (23, 52), (16, 43), (75, 54), (83, 44))
    for index, (x, y) in enumerate(pits):
        draw.ellipse((x - 1, y - 1, x + 1, y + 1), fill=palette["pit"])
        draw.point((x, y), fill=palette["mid"])
        if index % 3 == 0:
            draw.point((x + 2, y), fill=palette["light"])
    return image


def xenia_hand(draw, centre, length=11):
    for dx, dy in ((0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)):
        end = (centre[0] + dx * length, centre[1] + dy * length)
        draw.line((centre, end), fill=XENIA_PALETTE["D"], width=2)
        draw.line((centre, end), fill=XENIA_PALETTE["C"], width=1)
        vx, vy = end[0] - centre[0], end[1] - centre[1]
        for t in (0.45, 0.68):
            x = centre[0] + vx * t
            y = centre[1] + vy * t
            draw.line((round(x - dy * 2), round(y + dx * 2), round(x + dy * 2), round(y - dx * 2)), fill=XENIA_PALETTE["C"])
    draw.ellipse((centre[0] - 3, centre[1] - 2, centre[0] + 3, centre[1] + 2), fill=XENIA_PALETTE["B"])


def xenia_portrait():
    image = Image.new("RGBA", (96, 96))
    draw = ImageDraw.Draw(image)
    hands = ((28, 34), (44, 23), (59, 29), (72, 40), (23, 49), (51, 43))
    bases = ((42, 86), (47, 86), (52, 86), (56, 86), (40, 86), (50, 86))
    for centre, base in zip(hands, bases):
        draw.line((base, (centre[0], centre[1] + 5)), fill=XENIA_PALETTE["A"], width=6)
        draw.line((base, (centre[0], centre[1] + 4)), fill=XENIA_PALETTE["B"], width=3)
        draw.ellipse((centre[0] - 3, centre[1] + 2, centre[0] + 3, centre[1] + 7), fill=XENIA_PALETTE["B"])
    for index, centre in enumerate(hands):
        xenia_hand(draw, centre, 10 if index % 2 else 12)
    return image


# Leaf-plate Montipora: thin plates in tiers spiralling out from a short base, each with a pale
# growing rim (photographs of M. capricornis in the trade; the plates are a few mm thick).
MONTIPORA_PALETTES = {
    "orange": {"base": (196, 112, 52), "mid": (219, 138, 70), "rim": (240, 196, 140), "under": (128, 72, 38)},
    "green": {"base": (98, 150, 70), "mid": (124, 178, 88), "rim": (196, 226, 150), "under": (62, 96, 48)},
    "purple": {"base": (122, 84, 150), "mid": (146, 108, 172), "rim": (206, 176, 222), "under": (78, 52, 98)},
}


def montipora_portrait(form):
    palette = MONTIPORA_PALETTES[form]
    image = Image.new("RGBA", (96, 96))
    draw = ImageDraw.Draw(image)
    draw.polygon(((42, 88), (54, 88), (51, 66), (45, 66)), fill=palette["under"])
    # (centre x, centre y, half width, half height of the plate seen from slightly above)
    plates = ((48, 72, 34, 7), (38, 56, 28, 6), (60, 44, 26, 6), (44, 30, 22, 5), (56, 18, 15, 4))
    for cx, cy, rx, ry in plates:
        draw.ellipse((cx - rx, cy - ry + 2, cx + rx, cy + ry + 2), fill=palette["under"])
        draw.ellipse((cx - rx, cy - ry, cx + rx, cy + ry), fill=palette["base"])
        draw.ellipse((cx - rx + 4, cy - ry + 1, cx + rx - 4, cy + ry - 2), fill=palette["mid"])
        draw.arc((cx - rx, cy - ry, cx + rx, cy + ry), 160, 380, fill=palette["rim"], width=2)
        for k in range(-rx + 6, rx - 4, 6):
            draw.point((cx + k, cy - 1 + (k // 6) % 2), fill=palette["base"])
    return image


def create_portraits():
    assets = []
    for name, drawer in (
        ("pocillopora_pink", lambda: pocillopora_portrait("pink")),
        ("pocillopora_green", lambda: pocillopora_portrait("green")),
        ("pocillopora_brown", lambda: pocillopora_portrait("brown")),
        ("xenia_cream", xenia_portrait),
        ("montipora_orange", lambda: montipora_portrait("orange")),
        ("montipora_green", lambda: montipora_portrait("green")),
        ("montipora_purple", lambda: montipora_portrait("purple")),
    ):
        frame = drawer()
        assets.append(Asset(f"{name}_portrait.png", (96, 96), (frame,), max_colours=32, kind="shop"))
    return assets
