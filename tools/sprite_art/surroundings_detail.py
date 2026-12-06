from PIL import Image, ImageDraw

from tools.sprite_art.surroundings_base import PALETTE


def lamp():
    image = Image.new("RGBA", (480, 120))
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 16, 479, 84), fill=PALETTE["black"])
    draw.rectangle((0, 23, 479, 70), fill=PALETTE["housing"])
    draw.line((0, 23, 479, 23), fill=PALETTE["metal"], width=4)
    draw.rectangle((0, 77, 479, 91), fill=PALETTE["metal"])
    for x in (48, 312):
        draw.rectangle((x, 0, x + 23, 19), fill=PALETTE["black"])
        draw.rectangle((x + 5, 0, x + 18, 13), fill=PALETTE["metal"])
        draw.point((x + 8, 7), fill=PALETTE["edge"])
    for x in (28, 104, 180, 256, 332, 408):
        draw.rectangle((x, 36, x + 43, 45), fill=PALETTE["vent"])
        for slot in range(x + 4, x + 40, 6):
            draw.line((slot, 37, slot, 43), fill=PALETTE["black"])
    for x in (36, 140, 244, 348, 436):
        draw.rectangle((x, 79, x + 39, 87), fill=PALETTE["edge"])
        draw.rectangle((x + 4, 81, x + 35, 85), fill=PALETTE["housing"])
        draw.point((x + 3, 82), fill=PALETTE["mark"])
    return image


def rim():
    image = Image.new("RGBA", (128, 24), color=PALETTE["black"])
    draw = ImageDraw.Draw(image)
    draw.line((0, 3, 127, 3), fill=PALETTE["edge"], width=3)
    draw.rectangle((0, 7, 127, 15), fill=PALETTE["metal"])
    draw.line((0, 8, 127, 8), fill=PALETTE["housing"], width=2)
    draw.line((0, 17, 127, 17), fill=PALETTE["housing"], width=4)
    draw.rectangle((61, 7, 62, 16), fill=PALETTE["vent"])
    draw.line((65, 8, 65, 20), fill=PALETTE["edge"])
    return image


def cabinet():
    image = Image.new("RGBA", (480, 960), color=PALETTE["seam"])
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 0, 479, 34), fill=PALETTE["black"])
    draw.line((0, 34, 479, 34), fill=PALETTE["bevel"], width=3)
    draw.rectangle((0, 38, 479, 922), fill=PALETTE["panel_alt"])
    for box, key in (((12, 57, 227, 892), "panel"), ((253, 57, 468, 892), "panel_alt")):
        draw.rectangle(box, fill=PALETTE["bevel"])
        inner = (box[0] + 8, box[1] + 8, box[2] - 8, box[3] - 8)
        draw.rectangle(inner, fill=PALETTE[key])
        inset = (box[0] + 29, box[1] + 35, box[2] - 29, box[3] - 35)
        draw.rectangle(inset, outline=PALETTE["seam"], width=4)
        draw.line((inset[0] + 5, inset[1] + 4, inset[2] - 5, inset[1] + 4), fill=PALETTE["panel_alt"], width=2)
    draw.rectangle((0, 926, 479, 959), fill=PALETTE["black"])
    for x in (209, 263):
        draw.rectangle((x, 421, x + 12, 479), fill=PALETTE["black"])
        draw.rectangle((x + 2, 423, x + 9, 476), fill=PALETTE["handle"])
    for x, y, length in ((70, 153, 41), (364, 208, 55), (116, 670, 62), (411, 752, 44), (48, 812, 37), (325, 512, 48)):
        draw.line((x, y, x + length, y), fill=PALETTE["panel"] if x > 240 else PALETTE["panel_alt"], width=2)
    return image


def lamp_mask():
    image = Image.new("RGBA", (480, 120))
    draw = ImageDraw.Draw(image)
    for x in (36, 140, 244, 348, 436):
        draw.rectangle((x + 4, 81, x + 35, 85), fill=(255, 255, 255, 255))
    return image


def empty_stand():
    image = cabinet()
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 0, 479, 21), fill=PALETTE["housing"])
    draw.line((0, 0, 479, 0), fill=PALETTE["metal"], width=4)
    draw.line((0, 21, 479, 21), fill=PALETTE["rubber"], width=4)
    for x in (36, 404):
        draw.rectangle((x, 932, x + 39, 959), fill=PALETTE["rubber"])
    return image


detail_drawers = {
    "lamp": lamp,
    "rim": rim,
    "cabinet": cabinet,
    "lamp_mask": lamp_mask,
    "empty_stand": empty_stand,
}
