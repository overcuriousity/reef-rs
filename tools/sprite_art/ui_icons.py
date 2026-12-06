from PIL import Image, ImageDraw

from tools.sprite_art.core import Asset
from tools.sprite_art.ui_theme import ACTIVE, MUTED, TEXT

EQUIPMENT = ("lamp", "heater", "skimmer", "dosers", "feeder", "water_changer", "pumps")


def small(equipment):
    image = Image.new("RGBA", (16, 16))
    d = ImageDraw.Draw(image)
    if equipment == "lamp":
        d.rectangle((2, 3, 13, 6), outline=TEXT)
        d.line((5, 1, 5, 3), fill=MUTED)
        d.line((11, 1, 11, 3), fill=MUTED)
        for x in (4, 8, 12):
            d.point((x, 8), fill=ACTIVE)
            d.line((x, 9, x, 11), fill=MUTED)
    elif equipment == "heater":
        d.line((7, 2, 7, 12), fill=TEXT, width=2)
        d.ellipse((5, 11, 9, 14), outline=ACTIVE)
        for y in (4, 7, 10):
            d.line((9, y, 11, y), fill=MUTED)
        d.line((7, 2, 11, 2), fill=MUTED)
    elif equipment == "skimmer":
        d.rectangle((5, 5, 10, 13), outline=TEXT)
        d.rectangle((3, 3, 12, 6), outline=MUTED)
        d.point((7, 2), fill=ACTIVE)
        d.point((10, 1), fill=ACTIVE)
        d.line((7, 9, 10, 9), fill=ACTIVE)
    elif equipment == "dosers":
        for x in (3, 10):
            d.rectangle((x - 2, 3, x + 2, 8), outline=TEXT)
            d.point((x, 2), fill=ACTIVE)
            d.line((x, 9, x, 11), fill=MUTED)
            d.line((x, 11, x + (2 if x == 3 else -2), 13), fill=MUTED)
    elif equipment == "feeder":
        d.polygon(((3, 3), (12, 3), (10, 9), (6, 9)), outline=TEXT)
        d.line((7, 9, 7, 11), fill=MUTED)
        d.point((9, 9), fill=ACTIVE)
        d.point((6, 12), fill=ACTIVE)
        d.point((10, 13), fill=ACTIVE)
    elif equipment == "water_changer":
        d.line((2, 5, 11, 5), fill=TEXT)
        d.polygon(((10, 2), (14, 5), (10, 8)), fill=TEXT)
        d.line((13, 11, 4, 11), fill=MUTED)
        d.polygon(((6, 8), (2, 11), (6, 14)), fill=MUTED)
        d.point((8, 13), fill=ACTIVE)
    else:
        d.rectangle((2, 4, 8, 12), outline=TEXT)
        d.ellipse((4, 6, 7, 9), outline=ACTIVE)
        for y in (5, 8, 11):
            d.line((10, y, 14, y - 1), fill=ACTIVE)
    return image


def large(equipment):
    image = Image.new("RGBA", (32, 32))
    d = ImageDraw.Draw(image)
    if equipment == "lamp":
        d.rectangle((4, 7, 27, 13), outline=TEXT, width=2)
        d.line((10, 2, 10, 7), fill=MUTED, width=2)
        d.line((23, 2, 23, 7), fill=MUTED, width=2)
        for x in (8, 16, 24):
            d.rectangle((x - 1, 15, x + 1, 17), fill=ACTIVE)
            d.line((x, 19, x, 25), fill=MUTED)
            d.line((x - 2, 23, x + 2, 23), fill=MUTED)
    elif equipment == "heater":
        d.rectangle((13, 4, 18, 24), outline=TEXT, width=2)
        d.ellipse((12, 23, 19, 29), outline=ACTIVE, width=2)
        d.line((15, 4, 24, 4), fill=MUTED, width=2)
        for y in (8, 13, 18):
            d.line((20, y, 24, y), fill=MUTED, width=2)
        d.line((15, 8, 15, 22), fill=ACTIVE)
    elif equipment == "skimmer":
        d.rectangle((11, 11, 21, 28), outline=TEXT, width=2)
        d.rectangle((7, 7, 25, 13), outline=MUTED, width=2)
        d.line((13, 18, 20, 18), fill=ACTIVE, width=2)
        d.line((13, 22, 20, 22), fill=MUTED, width=2)
        for x, y in ((12, 4), (20, 2), (24, 4)):
            d.ellipse((x - 1, y - 1, x + 1, y + 1), outline=ACTIVE)
    elif equipment == "dosers":
        for x, direction in ((7, 1), (23, -1)):
            d.rectangle((x - 4, 7, x + 4, 17), outline=TEXT, width=2)
            d.rectangle((x - 2, 4, x + 2, 7), fill=ACTIVE)
            d.line((x, 18, x, 22), fill=MUTED, width=2)
            d.line((x, 22, x + direction * 5, 27), fill=MUTED, width=2)
            d.point((x + direction * 5, 28), fill=ACTIVE)
    elif equipment == "feeder":
        d.polygon(((6, 6), (26, 6), (22, 19), (12, 19)), outline=TEXT)
        d.line((6, 10, 26, 10), fill=MUTED, width=2)
        d.rectangle((14, 19, 17, 23), outline=MUTED)
        for x, y in ((21, 21), (12, 25), (20, 27), (25, 25)):
            d.rectangle((x, y, x + 2, y + 2), fill=ACTIVE)
    elif equipment == "water_changer":
        d.line((4, 10, 23, 10), fill=TEXT, width=2)
        d.polygon(((20, 5), (28, 10), (20, 15)), fill=TEXT)
        d.line((27, 22, 8, 22), fill=MUTED, width=2)
        d.polygon(((11, 17), (3, 22), (11, 27)), fill=MUTED)
        d.polygon(((15, 24), (12, 28), (15, 30), (18, 28)), fill=ACTIVE)
    else:
        d.rectangle((4, 8, 17, 26), outline=TEXT, width=2)
        d.ellipse((8, 12, 15, 19), outline=ACTIVE, width=2)
        d.line((8, 22, 14, 22), fill=MUTED, width=2)
        for y in (9, 16, 23):
            d.line((20, y, 28, y - 2), fill=ACTIVE, width=2)
            d.point((28, y - 2), fill=TEXT)
    return image


def create_icons():
    assets = []
    for equipment in EQUIPMENT:
        for size, drawer in ((16, small), (32, large)):
            frame = drawer(equipment)
            assets.append(Asset(f"icon_{equipment}_{size}.png", frame.size, (frame,), kind="shop"))
    return assets
