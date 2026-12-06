from PIL import Image, ImageDraw

PALETTE = {
    "black": (19, 22, 24), "housing": (34, 39, 42), "metal": (55, 62, 64),
    "edge": (72, 78, 78), "vent": (15, 18, 20), "panel": (48, 44, 41),
    "panel_alt": (43, 40, 38), "seam": (26, 26, 26), "bevel": (61, 55, 50),
    "handle": (78, 74, 68), "rubber": (23, 27, 28), "mark": (93, 98, 94),
}


def lamp():
    image = Image.new("RGBA", (120, 30))
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 4, 119, 21), fill=PALETTE["black"])
    draw.rectangle((0, 6, 119, 17), fill=PALETTE["housing"])
    draw.line((0, 6, 119, 6), fill=PALETTE["metal"])
    draw.rectangle((0, 18, 119, 22), fill=PALETTE["metal"])
    for x in (12, 78):
        draw.rectangle((x, 0, x + 5, 5), fill=PALETTE["black"])
        draw.rectangle((x + 1, 0, x + 4, 3), fill=PALETTE["metal"])
    for x in (7, 26, 45, 64, 83, 102):
        draw.rectangle((x, 9, x + 11, 10), fill=PALETTE["vent"])
        draw.point((x + 2, 9), fill=PALETTE["black"])
    for x in (9, 35, 61, 87, 109):
        draw.rectangle((x, 19, x + 9, 21), fill=PALETTE["edge"])
        draw.line((x + 1, 20, x + 8, 20), fill=PALETTE["housing"])
    return image


def rim():
    image = Image.new("RGBA", (32, 6), color=PALETTE["black"])
    draw = ImageDraw.Draw(image)
    draw.line((0, 1, 31, 1), fill=PALETTE["edge"])
    draw.rectangle((0, 2, 31, 3), fill=PALETTE["metal"])
    draw.line((0, 4, 31, 4), fill=PALETTE["housing"])
    draw.point((15, 2), fill=PALETTE["vent"])
    draw.point((16, 4), fill=PALETTE["vent"])
    return image


def cabinet():
    image = Image.new("RGBA", (120, 240), color=PALETTE["seam"])
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 0, 119, 8), fill=PALETTE["black"])
    draw.rectangle((0, 9, 119, 230), fill=PALETTE["panel_alt"])
    for box, key in (((3, 14, 56, 222), "panel"), ((64, 14, 117, 222), "panel_alt")):
        draw.rectangle(box, fill=PALETTE["bevel"])
        inner = (box[0] + 2, box[1] + 2, box[2] - 2, box[3] - 2)
        draw.rectangle(inner, fill=PALETTE[key])
        inset = (box[0] + 7, box[1] + 9, box[2] - 7, box[3] - 9)
        draw.rectangle(inset, outline=PALETTE["seam"])
    draw.rectangle((0, 231, 119, 239), fill=PALETTE["black"])
    for x in (52, 66):
        draw.rectangle((x, 105, x + 2, 119), fill=PALETTE["handle"])
    for x, y, length in ((15, 46, 11), (78, 62, 14), (27, 173, 9), (88, 194, 12)):
        draw.line((x, y, x + length, y), fill=PALETTE["panel"] if x > 60 else PALETTE["panel_alt"])
    return image


def lamp_mask():
    image = Image.new("RGBA", (120, 30))
    draw = ImageDraw.Draw(image)
    for x in (9, 35, 61, 87, 109):
        draw.rectangle((x + 1, 20, x + 8, 20), fill=(255, 255, 255, 255))
    return image


def empty_stand():
    image = cabinet()
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 0, 119, 5), fill=PALETTE["housing"])
    draw.line((0, 0, 119, 0), fill=PALETTE["metal"])
    draw.line((0, 5, 119, 5), fill=PALETTE["rubber"])
    for x in (9, 101):
        draw.rectangle((x, 233, x + 9, 239), fill=PALETTE["rubber"])
    return image


base_drawers = {
    "lamp": lamp,
    "rim": rim,
    "cabinet": cabinet,
    "lamp_mask": lamp_mask,
    "empty_stand": empty_stand,
}
