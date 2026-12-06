from PIL import Image, ImageDraw

from tools.sprite_art.core import pixel_map
from tools.sprite_art.small_animals_base import PALETTE


def draw_detail_trochus(mode, index):
    image = Image.new("RGBA", (112, 96))
    draw = ImageDraw.Draw(image)
    p = PALETTE
    lift = (0, 1, 3, 1)[index] if mode == "crawl" else 0
    shell = ((49, 7 - lift), (39, 20 - lift), (28, 36 - lift), (19, 53 - lift), (13, 68 - lift), (20, 78 - lift), (48, 81 - lift), (79, 80 - lift), (97, 70 - lift), (91, 52 - lift), (76, 29 - lift), (61, 13 - lift))
    draw.polygon(shell, fill=p["cream"])
    draw.line(((49, 9 - lift), (44, 25 - lift), (34, 44 - lift), (24, 64 - lift), (20, 73 - lift)), fill=p["light"], width=3)
    cords = (
        (((40, 20), (49, 22), (59, 20), (65, 24)), "tan", 2),
        (((31, 33), (42, 36), (55, 32), (69, 35), (77, 40)), "purple", 2),
        (((23, 48), (37, 51), (49, 47), (65, 51), (82, 50), (89, 55)), "brown", 2),
        (((16, 63), (29, 66), (45, 62), (61, 68), (80, 65), (94, 69)), "purple", 3),
        (((21, 74), (38, 72), (55, 77), (75, 73), (88, 75)), "tan", 2),
    )
    for points, key, width in cords:
        draw.line(tuple((x, y - lift) for x, y in points), fill=p[key], width=width)
    beads = ((44, 16), (37, 26), (52, 27), (30, 38), (46, 39), (65, 38), (24, 52), (39, 56), (58, 53), (76, 55), (20, 66), (35, 69), (53, 66), (72, 70), (87, 67), (31, 75), (62, 76))
    for x, y in beads:
        draw.ellipse((x - 2, y - 1 - lift, x + 2, y + 2 - lift), fill=p["tan"])
        draw.point((x, y - lift), fill=p["purple"] if (x + y) % 3 else p["brown"])
    draw.arc((61, 44 - lift, 97, 81 - lift), 260, 95, fill=p["nacre"], width=4)
    if mode == "crawl":
        draw.polygon(((12, 75), (28, 68), (68, 71), (94, 75), (105, 82), (99, 89), (28, 90), (13, 85)), fill=p["foot"])
        draw.polygon(((18, 78), (32, 73), (67, 75), (94, 78), (100, 82), (94, 85), (30, 86)), fill=p["foot_mid"])
        wave = (25, 43, 61, 79)[index]
        draw.arc((wave, 76, wave + 18, 87), 10, 170, fill=p["foot_light"], width=2)
        for x in (32, 48, 66, 84):
            draw.line((x, 84, x + 5, 85), fill=p["foot"])
        draw.line((94, 77, 106, 60 - index * 2), fill=p["foot"], width=2)
        draw.line((90, 76, 96, 55 + index * 2), fill=p["foot"], width=2)
        draw.point((106, 60 - index * 2), fill=p["eye"])
    elif mode == "withdrawn":
        draw.ellipse((65, 57 - lift, 94, 81 - lift), fill=p["foot"])
        draw.arc((69, 59 - lift, 91, 78 - lift), 85, 275, fill=p["foot_light"], width=3)
        draw.arc((74, 62 - lift, 89, 75 - lift), 85, 275, fill=p["brown"], width=2)
    else:
        draw.pieslice((58, 43, 99, 86), 270, 90, fill=p["aperture"])
        draw.arc((58, 43, 99, 86), 270, 90, fill=p["nacre"], width=5)
        draw.arc((68, 52, 92, 81), 275, 85, fill=p["purple"], width=3)
    return image


def copepod_frames():
    palette = {"a": (222, 198, 140), "b": (183, 142, 85), "h": (93, 75, 56), "l": (132, 105, 72), "t": (132, 105, 72)}
    elongated = ("a....a", "lbbbha", "tblhh.", "a.l...", "...l.l")
    tucked = (".....a", "a.bhha", "tbbhh.", ".ll...", "l....l")
    return pixel_map(elongated, palette), pixel_map(tucked, palette)
