from PIL import Image, ImageDraw

PALETTE = {
    "outline": (47, 35, 38), "cream": (214, 197, 158), "light": (237, 221, 184),
    "tan": (167, 137, 103), "brown": (108, 75, 65), "purple": (105, 75, 96),
    "nacre": (193, 194, 177), "foot": (86, 66, 65), "foot_mid": (139, 110, 98),
    "foot_light": (181, 148, 119), "aperture": (35, 28, 34), "eye": (17, 18, 20),
}


def draw_base_trochus(mode, index):
    image = Image.new("RGBA", (28, 24))
    draw = ImageDraw.Draw(image)
    p = PALETTE
    lift = (0, 0, 1, 0)[index] if mode == "crawl" else 0
    shell = ((12, 2 - lift), (9, 6 - lift), (6, 11 - lift), (4, 16 - lift), (6, 19 - lift), (20, 20 - lift), (24, 17 - lift), (22, 12 - lift), (17, 6 - lift))
    draw.polygon(shell, fill=p["cream"])
    draw.line(((12, 3 - lift), (10, 8 - lift), (7, 13 - lift), (5, 17 - lift)), fill=p["light"])
    for points, key, width in (
        (((10, 6), (13, 7), (16, 7)), "tan", 1),
        (((7, 10), (11, 11), (17, 10), (20, 12)), "purple", 1),
        (((5, 14), (9, 15), (14, 14), (20, 16), (22, 15)), "brown", 1),
        (((6, 18), (11, 17), (16, 19), (21, 18)), "purple", 1),
    ):
        draw.line(tuple((x, y - lift) for x, y in points), fill=p[key], width=width)
    for x, y in ((11, 5), (8, 9), (13, 10), (18, 12), (8, 14), (12, 16), (19, 17)):
        draw.point((x, y - lift), fill=p["tan"] if (x + y) % 2 else p["purple"])
    draw.arc((16, 12 - lift, 24, 20 - lift), 260, 90, fill=p["nacre"], width=1)
    if mode == "crawl":
        draw.polygon(((3, 19), (8, 17), (19, 18), (25, 20), (26, 22), (5, 23), (3, 22)), fill=p["foot"])
        draw.line(((5, 20), (10, 19), (17, 20), (23, 21)), fill=p["foot_mid"], width=2)
        wave = (5, 9, 13, 17)[index]
        draw.line(((wave, 20), (wave + 3, 21)), fill=p["foot_light"])
        draw.line(((22, 20), (26, 16 - index % 2)), fill=p["foot"])
        draw.line(((21, 20), (24, 14 + index % 2)), fill=p["foot"])
        draw.point((26, 16 - index % 2), fill=p["eye"])
    elif mode == "withdrawn":
        draw.ellipse((16, 14 - lift, 23, 20 - lift), fill=p["foot"])
        draw.arc((17, 15 - lift, 22, 19 - lift), 85, 275, fill=p["foot_light"])
    else:
        draw.pieslice((14, 11, 24, 21), 270, 90, fill=p["aperture"])
        draw.arc((14, 11, 24, 21), 270, 90, fill=p["nacre"], width=2)
        draw.arc((17, 14, 22, 20), 280, 80, fill=p["purple"])
    return image
