from math import atan2, cos, sin

from PIL import Image, ImageDraw

from tools.sprite_art.core import Asset

PALETTE = {
    "edge": (128, 105, 99),
    "cream": (220, 199, 171),
    "light": (241, 222, 193),
    "pink": (205, 158, 153),
    "dark": (157, 127, 117),
    "mouth": (109, 84, 82),
    "glow": (108, 220, 138),
}
BASE_POSES = (
    ((5, 1), (8, 2), (10, 4), (10, 7), (8, 8), (3, 8), (1, 6), (2, 3)),
    ((5, 0), (9, 1), (11, 4), (11, 7), (8, 9), (3, 9), (0, 6), (1, 2)),
    ((5, 0), (9, 0), (11, 3), (11, 7), (9, 10), (2, 10), (0, 7), (0, 2)),
    ((5, 2), (8, 2), (10, 4), (9, 7), (7, 8), (3, 8), (2, 6), (2, 3)),
    ((5, 4), (7, 4), (8, 5), (8, 7), (7, 8), (4, 8), (3, 7), (3, 5)),
    ((5, 2), (8, 2), (10, 4), (10, 6), (8, 8), (3, 8), (2, 6), (2, 3)),
)
DETAIL_POSES = (
    ((23, 9), (34, 10), (41, 18), (41, 28), (35, 35), (14, 36), (7, 29), (8, 17)),
    ((23, 4), (36, 6), (44, 16), (45, 29), (37, 38), (12, 39), (3, 29), (4, 14)),
    ((23, 1), (37, 3), (46, 14), (46, 29), (38, 40), (10, 41), (1, 29), (2, 12)),
    ((23, 12), (33, 12), (40, 19), (40, 28), (34, 34), (15, 35), (8, 28), (9, 18)),
    ((23, 19), (29, 18), (34, 22), (34, 28), (30, 32), (18, 32), (14, 28), (15, 22)),
    ((23, 10), (34, 10), (41, 18), (42, 27), (35, 35), (14, 36), (7, 28), (8, 17)),
)


def wrapped_point(draw, size, x, y, fill, radius=0):
    width, height = size
    for dy in (-height, 0, height):
        draw.ellipse((x - radius, y + dy - radius, x + radius, y + dy + radius), fill=fill)


def draw_stalk(size):
    cell = (6, 12) if size == "base" else (24, 48)
    image = Image.new("RGBA", cell)
    glow = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    glow_draw = ImageDraw.Draw(glow)
    if size == "base":
        draw.rectangle((1, 0, 4, 11), fill=PALETTE["edge"])
        draw.rectangle((2, 0, 3, 11), fill=PALETTE["cream"])
        for y, key in ((1, "pink"), (5, "dark"), (9, "light")):
            draw.line((2, y, 3, y), fill=PALETTE[key])
        for y in (2, 8):
            glow_draw.point((3, y), fill=PALETTE["glow"])
    else:
        draw.rectangle((4, 0, 20, 47), fill=PALETTE["edge"])
        draw.rectangle((6, 0, 18, 47), fill=PALETTE["cream"])
        draw.rectangle((9, 0, 15, 47), fill=PALETTE["light"])
        draw.line((6, 0, 6, 47), fill=PALETTE["dark"], width=2)
        draw.line((18, 0, 18, 47), fill=PALETTE["pink"], width=2)
        clusters = ((8, 4, 2, "pink"), (15, 11, 2, "dark"), (10, 20, 3, "pink"), (16, 29, 2, "light"), (8, 38, 2, "dark"), (14, 46, 2, "pink"))
        for x, y, radius, key in clusters:
            wrapped_point(draw, cell, x, y, PALETTE[key], radius)
        for x, y in ((11, 7), (16, 18), (9, 32), (14, 43)):
            wrapped_point(glow_draw, cell, x, y, PALETTE["glow"], 1)
    return image, glow


def draw_base_pulse(index):
    cell = (12, 12)
    image = Image.new("RGBA", cell)
    glow = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    glow_draw = ImageDraw.Draw(glow)
    center = (6, 7)
    draw.line((5, 11, 5, 7), fill=PALETTE["edge"])
    draw.line((6, 11, 6, 7), fill=PALETTE["cream"])
    for x, y in BASE_POSES[index]:
        draw.line((center[0], center[1], x, y), fill=PALETTE["edge"])
        draw.point((x, y), fill=PALETTE["pink"])
        glow_draw.point((x, y), fill=PALETTE["glow"])
    radius = 2 if index != 4 else 3
    draw.ellipse((6 - radius, 7 - radius // 2, 6 + radius, 7 + radius // 2), fill=PALETTE["cream"])
    draw.point((6, 7), fill=PALETTE["mouth"])
    return image, glow


def draw_detail_pulse(index):
    cell = (48, 48)
    image = Image.new("RGBA", cell)
    glow = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    glow_draw = ImageDraw.Draw(glow)
    center = (24, 29)
    draw.polygon([(19, 47), (20, 29), (28, 29), (29, 47)], fill=PALETTE["edge"])
    draw.polygon([(22, 47), (22, 29), (26, 29), (26, 47)], fill=PALETTE["cream"])
    for x, y in DETAIL_POSES[index]:
        dx, dy = x - center[0], y - center[1]
        angle = atan2(dy, dx)
        draw.line((center[0], center[1], x, y), fill=PALETTE["edge"], width=5)
        draw.line((center[0], center[1], x, y), fill=PALETTE["pink"], width=3)
        draw.line((center[0], center[1], x, y), fill=PALETTE["light"], width=1)
        for t in (0.45, 0.64, 0.81):
            px = center[0] + dx * t
            py = center[1] + dy * t
            barb = 3 if index == 4 else 5
            for side in (-1, 1):
                bx = px + cos(angle + side * 1.05) * barb
                by = py + sin(angle + side * 1.05) * barb
                draw.line((round(px), round(py), round(bx), round(by)), fill=PALETTE["pink"], width=2)
                draw.point((round(bx), round(by)), fill=PALETTE["light"])
        draw.ellipse((x - 2, y - 2, x + 2, y + 2), fill=PALETTE["light"])
        glow_draw.ellipse((x - 1, y - 1, x + 1, y + 1), fill=PALETTE["glow"])
    radius = 7 if index != 4 else 9
    draw.ellipse((24 - radius, 29 - radius // 2, 24 + radius, 29 + radius // 2), fill=PALETTE["cream"])
    draw.arc((24 - radius, 29 - radius // 2, 24 + radius, 29 + radius // 2), 190, 345, fill=PALETTE["pink"], width=2)
    draw.ellipse((22, 27, 26, 31), fill=PALETTE["mouth"])
    return image, glow


def create_assets():
    assets = []
    for size in ("base", "detail"):
        stalk, stalk_glow = draw_stalk(size)
        assets.extend((
            Asset(f"xenia_cream_stalk_{size}.png", stalk.size, (stalk,)),
            Asset(f"xenia_cream_stalk_glow_{size}.png", stalk.size, (stalk_glow,)),
        ))
        drawer = draw_base_pulse if size == "base" else draw_detail_pulse
        pairs = [drawer(index) for index in range(6)]
        cell = pairs[0][0].size
        assets.extend((
            Asset(f"xenia_cream_pulse_{size}.png", cell, tuple(pair[0] for pair in pairs)),
            Asset(f"xenia_cream_pulse_glow_{size}.png", cell, tuple(pair[1] for pair in pairs)),
        ))
    return assets
