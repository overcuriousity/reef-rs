from PIL import Image, ImageDraw

from tools.sprite_art.core import Asset, pixel_map

PALETTE = {
    "outline": (47, 35, 38),
    "cream": (214, 197, 158),
    "light": (237, 221, 184),
    "tan": (167, 137, 103),
    "brown": (108, 75, 65),
    "purple": (105, 75, 96),
    "nacre": (193, 194, 177),
    "foot": (86, 66, 65),
    "foot_mid": (139, 110, 98),
    "foot_light": (181, 148, 119),
    "aperture": (35, 28, 34),
    "eye": (17, 18, 20),
}


def draw_base_trochus(mode, index):
    image = Image.new("RGBA", (28, 24))
    draw = ImageDraw.Draw(image)
    p = PALETTE
    lift = (0, 0, 1, 0)[index] if mode == "crawl" else 0
    apex = (12, 3 - lift)
    shell = [apex, (4, 17 - lift), (7, 19 - lift), (22, 19 - lift), (24, 16 - lift)]
    draw.polygon(shell, fill=p["outline"])
    inner = [(12, 5 - lift), (6, 16 - lift), (8, 17 - lift), (21, 17 - lift), (22, 16 - lift)]
    draw.polygon(inner, fill=p["cream"])
    draw.polygon([(12, 5 - lift), (8, 11 - lift), (18, 11 - lift)], fill=p["tan"])
    draw.line((7, 12 - lift, 21, 12 - lift), fill=p["purple"], width=2)
    draw.line((6, 15 - lift, 22, 15 - lift), fill=p["brown"], width=1)
    draw.line((9, 8 - lift, 17, 8 - lift), fill=p["light"])
    for x, y in ((10, 6), (9, 10), (14, 13), (18, 16), (8, 16)):
        draw.point((x, y - lift), fill=p["brown"])
    draw.line((12, 5 - lift, 10, 16 - lift), fill=p["light"])
    draw.arc((16, 12 - lift, 23, 19 - lift), 260, 90, fill=p["nacre"])
    if mode == "crawl":
        draw.polygon([(3, 18), (8, 16), (20, 17), (26, 19), (24, 22), (5, 22)], fill=p["outline"])
        draw.polygon([(5, 19), (10, 18), (20, 18), (24, 19), (23, 20), (6, 21)], fill=p["foot_mid"])
        wave_x = 7 + index * 4
        draw.line((wave_x, 19, wave_x + 3, 20), fill=p["foot_light"])
        draw.line((23, 18, 26, 15 - index % 2), fill=p["foot"])
        draw.line((22, 18, 24, 14 + index % 2), fill=p["foot"])
        draw.point((24, 18), fill=p["eye"])
    elif mode == "withdrawn":
        draw.ellipse((16, 14, 23, 20), fill=p["foot"])
        draw.arc((17, 15, 22, 19), 90, 270, fill=p["foot_light"])
    else:
        draw.pieslice((14, 11, 24, 22), 270, 90, fill=p["aperture"])
        draw.arc((14, 11, 24, 22), 270, 90, fill=p["nacre"], width=2)
        draw.arc((17, 14, 22, 20), 280, 80, fill=p["purple"])
    return image


def draw_detail_trochus(mode, index):
    image = Image.new("RGBA", (112, 96))
    draw = ImageDraw.Draw(image)
    p = PALETTE
    lift = (0, 1, 3, 1)[index] if mode == "crawl" else 0
    apex = (48, 10 - lift)
    shell = [apex, (16, 67 - lift), (23, 77 - lift), (88, 77 - lift), (97, 65 - lift)]
    draw.polygon(shell, fill=p["outline"])
    inner = [(48, 15 - lift), (21, 65 - lift), (27, 72 - lift), (85, 72 - lift), (92, 64 - lift)]
    draw.polygon(inner, fill=p["cream"])
    bands = [
        ([(48, 16 - lift), (38, 30 - lift), (62, 30 - lift)], "tan"),
        ([(36, 33 - lift), (66, 33 - lift), (75, 44 - lift), (29, 44 - lift)], "light"),
        ([(27, 47 - lift), (77, 47 - lift), (86, 58 - lift), (21, 58 - lift)], "tan"),
        ([(20, 61 - lift), (88, 61 - lift), (91, 66 - lift), (84, 71 - lift), (27, 71 - lift)], "light"),
    ]
    for points, key in bands:
        draw.polygon(points, fill=p[key])
    for y, left, right in ((29, 38, 63), (43, 30, 75), (57, 23, 85), (68, 25, 87)):
        draw.line((left, y - lift, right, y - lift), fill=p["purple"], width=3)
        draw.line((left + 2, y - 2 - lift, right - 2, y - 2 - lift), fill=p["brown"])
    draw.line((48, 16 - lift, 40, 69 - lift), fill=p["light"], width=3)
    draw.line((51, 20 - lift, 63, 68 - lift), fill=p["tan"], width=2)
    spots = [(43, 24), (52, 36), (34, 49), (60, 52), (73, 62), (38, 64), (28, 62), (57, 25), (45, 55)]
    for x, y in spots:
        draw.rectangle((x, y - lift, x + 3, y + 2 - lift), fill=p["brown"])
        draw.point((x + 1, y - lift), fill=p["purple"])
    draw.arc((66, 45 - lift, 96, 78 - lift), 260, 95, fill=p["nacre"], width=4)
    if mode == "crawl":
        draw.polygon([(12, 72), (29, 66), (75, 69), (101, 75), (106, 82), (98, 88), (20, 87), (12, 82)], fill=p["outline"])
        draw.polygon([(17, 75), (32, 70), (73, 72), (98, 77), (101, 81), (95, 84), (22, 83)], fill=p["foot_mid"])
        draw.polygon([(28, 73), (72, 74), (94, 78), (88, 80), (31, 79)], fill=p["foot_light"])
        wave_x = 23 + index * 18
        draw.arc((wave_x, 74, wave_x + 22, 85), 10, 170, fill=p["foot"], width=3)
        draw.line((94, 75, 106, 59 - index * 2), fill=p["foot"], width=3)
        draw.line((90, 74, 96, 54 + index * 2), fill=p["foot"], width=3)
        draw.point((106, 59 - index * 2), fill=p["eye"])
        draw.ellipse((94, 72, 98, 76), fill=p["eye"])
        for x in range(30, 89, 12):
            draw.line((x, 81, x + 4, 82), fill=p["foot"], width=2)
    elif mode == "withdrawn":
        draw.ellipse((66, 56, 94, 79), fill=p["foot"])
        draw.arc((69, 58, 91, 77), 85, 275, fill=p["foot_light"], width=3)
        draw.arc((74, 61, 89, 75), 85, 275, fill=p["brown"], width=2)
    else:
        draw.pieslice((59, 43, 99, 86), 270, 90, fill=p["aperture"])
        draw.arc((59, 43, 99, 86), 270, 90, fill=p["nacre"], width=5)
        draw.arc((68, 51, 93, 82), 275, 85, fill=p["purple"], width=3)
        draw.arc((75, 58, 90, 79), 280, 80, fill=p["brown"], width=2)
    return image


def copepod_frames():
    palette = {
        "b": (183, 142, 85),
        "h": (93, 75, 56),
        "a": (222, 198, 140),
        "l": (132, 105, 72),
    }
    elongated = (
        "....aa",
        "tbbbha",
        ".bllh.",
        "t.l...",
        "......",
    )
    palette = palette | {"t": (132, 105, 72)}
    tucked = (
        ".....a",
        "..bhha",
        "tbbh..",
        ".ll...",
        "t.....",
    )
    return pixel_map(elongated, palette), pixel_map(tucked, palette)


def create_assets():
    assets = []
    for size, cell, drawer in (
        ("base", (28, 24), draw_base_trochus),
        ("detail", (112, 96), draw_detail_trochus),
    ):
        for mode, count in (("crawl", 4), ("withdrawn", 1), ("empty", 1)):
            assets.append(
                Asset(
                    f"trochus_adult_{mode}_{size}.png",
                    cell,
                    tuple(drawer(mode, index) for index in range(count)),
                )
            )
    assets.append(Asset("copepod_adult_hop_detail.png", (6, 5), copepod_frames()))
    return assets
