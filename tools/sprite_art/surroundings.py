from PIL import Image, ImageDraw

from tools.sprite_art.core import Asset

PALETTE = {
    "black": (20, 22, 24),
    "housing": (35, 38, 41),
    "metal": (54, 57, 59),
    "edge": (69, 70, 68),
    "vent": (16, 18, 20),
    "panel": (49, 43, 39),
    "panel_alt": (45, 40, 37),
    "seam": (25, 24, 24),
    "bevel": (62, 53, 47),
    "handle": (77, 71, 63),
}


def draw_lamp(size):
    cell = (120, 30) if size == "base" else (480, 120)
    image = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    p = PALETTE
    if size == "base":
        draw.rectangle((0, 4, 119, 20), fill=p["black"])
        draw.rectangle((0, 6, 119, 17), fill=p["housing"])
        draw.line((0, 6, 119, 6), fill=p["metal"])
        draw.line((0, 17, 119, 17), fill=p["edge"])
        draw.rectangle((0, 19, 119, 22), fill=p["metal"])
        draw.line((0, 22, 119, 22), fill=p["black"])
        for x in (12, 78):
            draw.rectangle((x, 0, x + 5, 5), fill=p["black"])
            draw.rectangle((x + 1, 0, x + 4, 3), fill=p["metal"])
        for x in (7, 23, 39, 55, 71, 87, 103):
            draw.rectangle((x, 9, x + 9, 11), fill=p["vent"])
        for x in (16, 48, 80, 112):
            draw.rectangle((x, 20, x + 7, 20), fill=p["edge"])
    else:
        draw.rectangle((0, 16, 479, 82), fill=p["black"])
        draw.rectangle((0, 23, 479, 70), fill=p["housing"])
        draw.line((0, 23, 479, 23), fill=p["metal"], width=4)
        draw.line((0, 69, 479, 69), fill=p["edge"], width=3)
        draw.rectangle((0, 78, 479, 90), fill=p["metal"])
        draw.line((0, 90, 479, 90), fill=p["black"], width=3)
        for x in (48, 312):
            draw.rectangle((x, 0, x + 23, 19), fill=p["black"])
            draw.rectangle((x + 5, 0, x + 18, 13), fill=p["metal"])
            draw.point((x + 8, 7), fill=p["edge"])
        for x in (28, 92, 156, 220, 284, 348, 412):
            draw.rectangle((x, 37, x + 39, 45), fill=p["vent"])
            draw.line((x + 3, 38, x + 36, 38), fill=p["black"])
        for x in (64, 192, 320, 448):
            draw.rectangle((x, 80, x + 30, 83), fill=p["edge"])
        for x in (15, 465):
            draw.ellipse((x, 54, x + 5, 59), fill=p["metal"])
    return image


def draw_rim(size):
    cell = (32, 6) if size == "base" else (128, 24)
    image = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    p = PALETTE
    if size == "base":
        draw.rectangle((0, 0, 31, 5), fill=p["black"])
        draw.line((0, 1, 31, 1), fill=p["edge"])
        draw.rectangle((0, 2, 31, 3), fill=p["metal"])
        draw.line((0, 4, 31, 4), fill=p["housing"])
        draw.line((15, 2, 15, 5), fill=p["vent"])
    else:
        draw.rectangle((0, 0, 127, 23), fill=p["black"])
        draw.line((0, 3, 127, 3), fill=p["edge"], width=3)
        draw.rectangle((0, 7, 127, 15), fill=p["metal"])
        draw.line((0, 8, 127, 8), fill=p["housing"], width=2)
        draw.line((0, 17, 127, 17), fill=p["housing"], width=4)
        draw.line((0, 22, 127, 22), fill=p["vent"], width=2)
        draw.rectangle((61, 7, 64, 22), fill=p["vent"])
        draw.line((65, 8, 65, 20), fill=p["edge"])
    return image


def draw_cabinet(size):
    cell = (120, 240) if size == "base" else (480, 960)
    image = Image.new("RGBA", cell, (*PALETTE["seam"], 255))
    draw = ImageDraw.Draw(image)
    p = PALETTE
    if size == "base":
        draw.rectangle((0, 0, 119, 8), fill=p["black"])
        draw.rectangle((0, 9, 119, 230), fill=p["panel_alt"])
        for box, key in (((3, 14, 56, 222), "panel"), ((64, 14, 117, 222), "panel_alt")):
            draw.rectangle(box, fill=p["bevel"])
            inner = (box[0] + 2, box[1] + 2, box[2] - 2, box[3] - 2)
            draw.rectangle(inner, fill=p[key])
            inset = (box[0] + 6, box[1] + 8, box[2] - 6, box[3] - 8)
            draw.rectangle(inset, outline=p["seam"])
        draw.rectangle((0, 231, 119, 239), fill=p["black"])
        draw.line((0, 231, 119, 231), fill=p["bevel"])
        draw.rectangle((52, 105, 54, 119), fill=p["handle"])
        draw.rectangle((66, 105, 68, 119), fill=p["handle"])
        for x, y in ((17, 38), (91, 52), (29, 167), (103, 188), (12, 203)):
            draw.line((x, y, x + 8, y), fill=p["panel_alt"] if x < 60 else p["panel"])
    else:
        draw.rectangle((0, 0, 479, 34), fill=p["black"])
        draw.line((0, 34, 479, 34), fill=p["bevel"], width=3)
        draw.rectangle((0, 38, 479, 922), fill=p["panel_alt"])
        for box, key in (((12, 57, 227, 892), "panel"), ((253, 57, 468, 892), "panel_alt")):
            draw.rectangle(box, fill=p["bevel"])
            inner = (box[0] + 8, box[1] + 8, box[2] - 8, box[3] - 8)
            draw.rectangle(inner, fill=p[key])
            inset = (box[0] + 27, box[1] + 33, box[2] - 27, box[3] - 33)
            draw.rectangle(inset, outline=p["seam"], width=4)
            draw.line((inset[0] + 4, inset[1] + 4, inset[2] - 4, inset[1] + 4), fill=p["panel_alt"] if key == "panel" else p["panel"], width=2)
        draw.rectangle((0, 926, 479, 959), fill=p["black"])
        draw.line((0, 925, 479, 925), fill=p["bevel"], width=3)
        for x in (209, 263):
            draw.rectangle((x, 421, x + 12, 479), fill=p["black"])
            draw.rectangle((x + 2, 423, x + 9, 476), fill=p["handle"])
        grain = ((70, 153, 41), (364, 208, 55), (116, 670, 62), (411, 752, 44), (48, 812, 37), (325, 512, 48))
        for x, y, length in grain:
            draw.line((x, y, x + length, y), fill=p["panel_alt"] if x < 240 else p["panel"], width=2)
    return image


def create_assets():
    assets = []
    for name, drawer in (("lamp", draw_lamp), ("rim", draw_rim), ("cabinet", draw_cabinet)):
        for size in ("base", "detail"):
            frame = drawer(size)
            assets.append(Asset(f"surroundings_{name}_tile_{size}.png", frame.size, (frame,)))
    return assets
