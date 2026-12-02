from PIL import Image, ImageChops, ImageDraw

from tools.sprite_art.core import Asset

STAGES = {
    "juvenile": {"body": (17, 68), "base_cell": (24, 16), "detail_cell": (96, 64)},
    "male": {"body": (43, 172), "base_cell": (52, 32), "detail_cell": (208, 128)},
    "female": {"body": (60, 240), "base_cell": (68, 40), "detail_cell": (272, 160)},
}
FRAME_COUNTS = {"swim": 6, "hover": 4, "turn": 3, "bite": 3, "dart": 2, "rest": 2, "dead": 1}

PALETTE = {
    "D": (42, 25, 22),
    "E": (91, 43, 25),
    "O": (229, 103, 29),
    "U": (183, 62, 23),
    "L": (246, 139, 48),
    "S": (207, 78, 24),
    "T": (238, 118, 35),
    "R": (166, 65, 29),
    "W": (244, 239, 215),
    "V": (184, 187, 170),
    "Q": (215, 214, 191),
    "B": (78, 52, 40),
    "K": (14, 15, 17),
    "G": (114, 108, 87),
    "I": (198, 143, 62),
}
REST_PALETTE = PALETTE | {
    "O": (218, 132, 76),
    "U": (177, 91, 57),
    "L": (235, 157, 94),
    "S": (198, 108, 63),
    "T": (225, 140, 80),
    "R": (161, 87, 57),
}
BASE_GEOMETRY = {
    "juvenile": (6, 19, 8, 10, 2, 1),
    "male": (11, 45, 16, 24, 3, 1),
    "female": (14, 62, 20, 32, 3, 1),
}
DETAIL_GEOMETRY = {
    "juvenile": (24, 75, 32, 40, 8, 2),
    "male": (48, 183, 64, 88, 12, 2),
    "female": (62, 251, 80, 124, 12, 3),
}


def colour(size, rgb):
    return Image.new("RGBA", size, (*rgb, 255))


def body_points(box, inset=0):
    left, right, cy, height = box
    left += inset
    right -= inset
    top = cy - height // 2 + inset
    bottom = cy + height // 2 - inset
    cy = (top + bottom) // 2
    width = right - left
    height = bottom - top
    return [
        (left, cy - height // 8),
        (left + width // 10, cy - height * 3 // 10),
        (left + width * 3 // 10, cy - height * 9 // 20),
        (left + width * 3 // 5, cy - height // 2),
        (left + width * 4 // 5, cy - height * 2 // 5),
        (left + width * 19 // 20, cy - height // 5),
        (right, cy - height // 20),
        (right, cy + height // 9),
        (left + width * 9 // 10, cy + height * 7 // 20),
        (left + width * 3 // 4, cy + height * 9 // 20),
        (left + width * 2 // 5, cy + height // 2),
        (left + width // 5, cy + height * 2 // 5),
        (left + width // 20, cy + height // 5),
    ]


def mask_polygon(size, points):
    mask = Image.new("L", size)
    ImageDraw.Draw(mask).polygon(points, fill=255)
    return mask


def paint_body(image, inner, palette, detail=False):
    width, height = image.size
    pixels = inner.load()
    output = image.load()
    for y in range(height):
        for x in range(width):
            if not pixels[x, y]:
                continue
            relative = (y - height / 2) / max(height / 2, 1)
            if relative < -0.28:
                key = "U"
            elif relative > 0.34:
                key = "R"
            elif -0.12 <= relative <= 0.16:
                key = "L" if detail else "T"
            else:
                key = "O"
            output[x, y] = (*palette[key], 255)


def draw_bar(image, body_mask, points, palette, white_width, detail=False):
    edge = mask_polygon(image.size, points)
    edge = ImageChops.multiply(edge, body_mask)
    image.paste(colour(image.size, palette["B"]), (0, 0), edge)
    center_x = sum(point[0] for point in points) // len(points)
    inner_points = []
    for x, y in points:
        if x < center_x:
            inner_points.append((x + white_width, y))
        else:
            inner_points.append((x - white_width, y))
    white = mask_polygon(image.size, inner_points)
    white = ImageChops.multiply(white, body_mask)
    pixels = white.load()
    output = image.load()
    for y in range(image.height):
        for x in range(image.width):
            if not pixels[x, y]:
                continue
            key = "W"
            if y > image.height * 0.58:
                key = "Q" if detail else "V"
            if detail and y > image.height * 0.72:
                key = "V"
            output[x, y] = (*palette[key], 255)


def base_tail(draw, stage, cy, sweep, palette, tucked=False):
    left, _, _, _, tip, _ = BASE_GEOMETRY[stage]
    root = left + 2
    spread = 2 if stage == "juvenile" else 6 if stage == "male" else 7
    if tucked:
        spread = max(2, spread // 2)
    points = [
        (root, cy - 2),
        (tip, cy - spread + sweep),
        (tip + 1, cy + sweep),
        (tip, cy + spread + sweep),
        (root, cy + 2),
    ]
    draw.polygon(points, fill=palette["D"])
    inner = [
        (root, cy - 1),
        (tip + 1, cy - spread + 1 + sweep),
        (tip + 2, cy + sweep),
        (tip + 1, cy + spread - 1 + sweep),
        (root, cy + 1),
    ]
    draw.polygon(inner, fill=palette["O"])
    draw.line((tip + 2, cy - spread + 2 + sweep, root - 1, cy), fill=palette["S"])


def base_fins(draw, stage, cy, palette, frame_index, anim):
    left, right, _, height, _, _ = BASE_GEOMETRY[stage]
    length = right - left
    top = cy - height // 2
    bottom = cy + height // 2
    lowered = anim in {"rest", "dead"}
    tucked = anim == "dart" and frame_index == 0
    fin_height = 1 if stage == "juvenile" else 3
    if lowered or tucked:
        fin_height = 1
    dorsal = [
        (left + length // 8, top + 2),
        (left + length // 5, top - fin_height),
        (left + length // 3, top - fin_height - 1),
        (left + length * 3 // 5, top - fin_height),
        (left + length * 4 // 5, top + 1),
    ]
    draw.polygon(dorsal, fill=palette["E"])
    draw.line(dorsal[1:-1], fill=palette["O"])
    anal = [
        (left + length // 5, bottom - 2),
        (left + length // 4, bottom + fin_height),
        (left + length // 2, bottom + fin_height),
        (left + length * 3 // 5, bottom - 1),
    ]
    draw.polygon(anal, fill=palette["E"])
    draw.line(anal[1:-1], fill=palette["O"])
    pelvic_x = left + length * 3 // 5
    draw.polygon(
        [(pelvic_x, bottom - 2), (pelvic_x - 2, bottom + fin_height + 1), (pelvic_x + 2, bottom - 1)],
        fill=palette["D"],
    )


def draw_base_side(stage, anim, index):
    cell = STAGES[stage]["base_cell"]
    image = Image.new("RGBA", cell)
    palette = REST_PALETTE if anim in {"rest", "dead"} else PALETTE
    left, right, cy, height, _, _ = BASE_GEOMETRY[stage]
    length = right - left
    if anim == "swim":
        sweeps = [-1, 0, 0, 1, 0, 0] if stage == "juvenile" else [-2, -1, 0, 2, 1, 0]
        sweep = sweeps[index]
    elif anim == "dart":
        sweep = -2 if index == 0 else 2
    else:
        sweep = 0
    draw = ImageDraw.Draw(image)
    base_tail(draw, stage, cy, sweep, palette, anim == "dart" and index == 0)
    base_fins(draw, stage, cy, palette, index, anim)
    box = (left, right, cy, height)
    outer = mask_polygon(cell, body_points(box))
    inner = mask_polygon(cell, body_points(box, 1))
    image.paste(colour(cell, palette["D"]), (0, 0), outer)
    paint_body(image, inner, palette)
    tail_width = 1 if stage == "juvenile" else 2
    mid_width = 1 if stage == "juvenile" else 2
    head_width = 1 if stage == "juvenile" else 2
    top = cy - height // 2
    bottom = cy + height // 2
    bars = [
        (left + max(2, length // 12), tail_width, -1),
        (left + length * 9 // 20, mid_width, 1),
        (left + length * 7 // 10, head_width, -1),
    ]
    for center, half, slant in bars:
        points = [
            (center - half, top - 1),
            (center + half, top - 1),
            (center + half + slant, bottom + 1),
            (center - half + slant, bottom + 1),
        ]
        draw_bar(image, inner, points, palette, 1 if half > 1 else 0)
    eye_x = left + length * 4 // 5
    eye_y = cy - max(2, height // 7)
    eye_radius = 1 if stage == "juvenile" else 2
    draw.ellipse((eye_x - eye_radius, eye_y - eye_radius, eye_x + eye_radius, eye_y + eye_radius), fill=palette["I"])
    pupil_radius = 1
    eye_colour = palette["G"] if anim == "dead" else palette["K"]
    draw.ellipse((eye_x - pupil_radius, eye_y - pupil_radius, eye_x + pupil_radius, eye_y + pupil_radius), fill=eye_colour)
    pectoral_x = left + length * 3 // 5
    pectoral_y = cy + height // 8
    flutter = index % 3 - 1 if anim in {"swim", "hover", "rest"} else 0
    pectoral = [
        (pectoral_x + 2, pectoral_y - 1),
        (pectoral_x - 3, pectoral_y + 2 + flutter),
        (pectoral_x - 1, pectoral_y + 5 + flutter),
        (pectoral_x + 3, pectoral_y + 2),
    ]
    draw.polygon(pectoral, fill=palette["E"])
    draw.line((pectoral_x + 1, pectoral_y, pectoral_x - 1, pectoral_y + 3 + flutter), fill=palette["T"])
    mouth_open = anim == "bite" and index == 1
    if mouth_open:
        mouth_depth = 2 if stage != "juvenile" else 1
        draw.polygon(
            [(right, cy - 1), (right - mouth_depth - 1, cy), (right, cy + 2)],
            fill=palette["K"],
        )
        draw.point((right, cy - 2), fill=palette["L"])
        draw.point((right, cy + 2), fill=palette["L"])
    else:
        draw.line((right - 2, cy + 1, right, cy), fill=palette["D"])
    if anim == "dead":
        image = image.transpose(Image.Transpose.FLIP_TOP_BOTTOM)
    return image


def detail_tail(draw, stage, cy, sweep, palette, tucked=False):
    left, _, _, height, tip, outline = DETAIL_GEOMETRY[stage]
    root = left + height // 12
    spread = height * 2 // 5
    if tucked:
        spread //= 2
    tail_length = root - tip
    outer = [
        (root, cy - height // 12),
        (tip + tail_length // 5, cy - spread + sweep),
        (tip, cy - spread * 3 // 4 + sweep),
        (tip + tail_length // 3, cy + sweep),
        (tip, cy + spread * 3 // 4 + sweep),
        (tip + tail_length // 5, cy + spread + sweep),
        (root, cy + height // 12),
    ]
    draw.polygon(outer, fill=palette["D"])
    inner = [(x + outline if x < root else x, y) for x, y in outer]
    inner[0] = (root, cy - height // 16)
    inner[-1] = (root, cy + height // 16)
    draw.polygon(inner, fill=palette["O"])
    ray = max(2, height // 40)
    for offset in (-spread * 2 // 3, -spread // 3, spread // 3, spread * 2 // 3):
        draw.line((root - ray, cy, tip + tail_length // 3, cy + offset + sweep), fill=palette["S"], width=ray)
    draw.line((tip + tail_length // 5, cy - spread + outline + sweep, root, cy - height // 14), fill=palette["T"], width=ray)


def detail_fins(draw, stage, cy, palette, index, anim):
    left, right, _, height, _, outline = DETAIL_GEOMETRY[stage]
    length = right - left
    top = cy - height // 2
    bottom = cy + height // 2
    fin_height = height // 7
    if anim in {"rest", "dead"} or (anim == "dart" and index == 0):
        fin_height = height // 16
    flutter = (index % 3 - 1) * max(1, height // 80) if anim in {"swim", "hover"} else 0
    dorsal = [
        (left + length // 12, top + height // 12),
        (left + length // 6, top - fin_height // 2),
        (left + length // 4, top - fin_height + flutter),
        (left + length * 3 // 8, top - fin_height // 2),
        (left + length // 2, top - fin_height + flutter),
        (left + length * 5 // 8, top - fin_height // 2),
        (left + length * 3 // 4, top - fin_height // 3),
        (left + length * 4 // 5, top + height // 12),
    ]
    draw.polygon(dorsal, fill=palette["E"])
    inner = [(x, y + outline * 2) for x, y in dorsal]
    draw.polygon(inner, fill=palette["O"])
    ray = max(1, height // 90)
    for x, y in dorsal[1:-1]:
        draw.line((x, y + outline * 2, x + length // 30, top + height // 10), fill=palette["T"], width=ray)
    anal = [
        (left + length // 7, bottom - height // 10),
        (left + length // 5, bottom + fin_height // 2),
        (left + length * 2 // 5, bottom + fin_height),
        (left + length * 3 // 5, bottom - height // 12),
    ]
    draw.polygon(anal, fill=palette["E"])
    draw.line(anal[1:-1], fill=palette["O"], width=outline * 2)
    pelvic_x = left + length * 3 // 5
    pelvic = [
        (pelvic_x - length // 30, bottom - height // 12),
        (pelvic_x - length // 16, bottom + fin_height),
        (pelvic_x + length // 20, bottom + fin_height // 2),
        (pelvic_x + length // 12, bottom - height // 10),
    ]
    draw.polygon(pelvic, fill=palette["D"])
    draw.line(pelvic[1:3], fill=palette["O"], width=outline * 2)


def draw_detail_side(stage, anim, index):
    cell = STAGES[stage]["detail_cell"]
    image = Image.new("RGBA", cell)
    palette = REST_PALETTE if anim in {"rest", "dead"} else PALETTE
    left, right, cy, height, _, outline = DETAIL_GEOMETRY[stage]
    length = right - left
    if anim == "swim":
        sweep = (-height // 10, -height // 20, 0, height // 10, height // 20, 0)[index]
    elif anim == "dart":
        sweep = -height // 8 if index == 0 else height // 8
    else:
        sweep = 0
    draw = ImageDraw.Draw(image)
    detail_tail(draw, stage, cy, sweep, palette, anim == "dart" and index == 0)
    detail_fins(draw, stage, cy, palette, index, anim)
    box = (left, right, cy, height)
    outer = mask_polygon(cell, body_points(box))
    inner = mask_polygon(cell, body_points(box, outline))
    image.paste(colour(cell, palette["D"]), (0, 0), outer)
    paint_body(image, inner, palette, detail=True)
    top = cy - height // 2
    bottom = cy + height // 2
    bar_specs = [
        (left + max(height // 10, length // 14), max(2, length // 45), -length // 55),
        (left + length * 9 // 20, max(3, length // 28), length // 45),
        (left + length * 7 // 10, max(3, length // 34), -length // 50),
    ]
    for center, half, slant in bar_specs:
        points = [
            (center - half, top - outline),
            (center + half, top - outline),
            (center + half + slant, bottom + outline),
            (center - half + slant, bottom + outline),
        ]
        draw_bar(image, inner, points, palette, max(1, outline // 2), detail=True)
    gill_x = left + length * 3 // 4
    gill_y = cy - height // 10
    draw.arc((gill_x - length // 18, gill_y - height // 5, gill_x + length // 30, gill_y + height // 3), 80, 265, fill=palette["R"], width=max(1, outline // 2))
    eye_x = left + length * 4 // 5
    eye_y = cy - height // 7
    radius = max(3, height // (13 if stage == "juvenile" else 16))
    draw.ellipse((eye_x - radius - outline, eye_y - radius - outline, eye_x + radius + outline, eye_y + radius + outline), fill=palette["D"])
    draw.ellipse((eye_x - radius, eye_y - radius, eye_x + radius, eye_y + radius), fill=palette["I"])
    pupil = max(2, radius * 2 // 3)
    eye_colour = palette["G"] if anim == "dead" else palette["K"]
    draw.ellipse((eye_x - pupil, eye_y - pupil, eye_x + pupil, eye_y + pupil), fill=eye_colour)
    pectoral_x = left + length * 3 // 5
    pectoral_y = cy + height // 9
    flutter = (index % 3 - 1) * height // 24 if anim in {"swim", "hover", "rest"} else 0
    pectoral_length = length // 8
    pectoral = [
        (pectoral_x + length // 35, pectoral_y - height // 15),
        (pectoral_x - pectoral_length, pectoral_y + height // 12 + flutter),
        (pectoral_x - pectoral_length * 3 // 4, pectoral_y + height // 5 + flutter),
        (pectoral_x + length // 30, pectoral_y + height // 10),
    ]
    draw.polygon(pectoral, fill=palette["E"])
    inner_pectoral = [(x + outline // 2, y) for x, y in pectoral]
    draw.polygon(inner_pectoral, fill=palette["T"])
    for offset in range(0, pectoral_length * 3 // 4, max(2, pectoral_length // 4)):
        draw.line((pectoral_x, pectoral_y + height // 20, pectoral_x - offset, pectoral_y + height // 7 + flutter), fill=palette["S"], width=max(1, outline // 2))
    scale_step = max(7, length // 18)
    for x in range(left + length // 5, left + length * 2 // 3, scale_step):
        for y in range(cy - height // 5, cy + height // 3, max(5, height // 14)):
            if inner.getpixel((x, y)) and image.getpixel((x, y))[:3] in {PALETTE["O"], PALETTE["T"], PALETTE["L"], REST_PALETTE["O"], REST_PALETTE["T"], REST_PALETTE["L"]}:
                draw.point((x, y), fill=palette["T"] if y < cy else palette["S"])
    mouth_open = anim == "bite" and index == 1
    if mouth_open:
        depth = max(3, length // 35)
        gape = max(3, height // 18)
        draw.polygon([(right, cy - gape), (right - depth * 2, cy), (right, cy + gape)], fill=palette["K"])
        draw.line((right, cy - gape, right - depth * 2, cy), fill=palette["L"], width=outline)
        draw.line((right, cy + gape, right - depth * 2, cy), fill=palette["L"], width=outline)
    else:
        draw.arc((right - length // 18, cy - height // 20, right + outline, cy + height // 10), 70, 175, fill=palette["D"], width=max(1, outline // 2))
    if anim == "dead":
        image = image.transpose(Image.Transpose.FLIP_TOP_BOTTOM)
    return image


def draw_base_turn(stage, view):
    if view == 0:
        return draw_base_side(stage, "hover", 0)
    cell = STAGES[stage]["base_cell"]
    image = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    palette = PALETTE
    left, right, cy, height, _, _ = BASE_GEOMETRY[stage]
    length = right - left
    if view == 1:
        width = length * 3 // 5
        center = (left + right) // 2
        x0, x1 = center - width // 2, center + width // 2
        draw.polygon([(x0 + 2, cy), (x0 - 5, cy - 4), (x0 - 4, cy + 4)], fill=palette["D"])
        draw.ellipse((x0, cy - height // 2, x1, cy + height // 2), fill=palette["D"])
        draw.ellipse((x0 + 1, cy - height // 2 + 1, x1 - 1, cy + height // 2 - 1), fill=palette["O"])
        for bx in (x0 + width // 5, x0 + width * 3 // 5):
            draw.line((bx, cy - height // 2 + 2, bx + 1, cy + height // 2 - 2), fill=palette["B"], width=3)
            draw.line((bx, cy - height // 2 + 2, bx + 1, cy + height // 2 - 2), fill=palette["W"], width=1)
        eye_x = x0 + width * 2 // 3
        draw.ellipse((eye_x - 2, cy - height // 5 - 2, eye_x + 2, cy - height // 5 + 2), fill=palette["I"])
        draw.ellipse((eye_x - 1, cy - height // 5 - 1, eye_x + 1, cy - height // 5 + 1), fill=palette["K"])
        draw.line((x1 - 3, cy + 1, x1 - 1, cy), fill=palette["D"])
        draw.polygon([(center, cy + 2), (center - 4, cy + 5), (center - 2, cy + 7)], fill=palette["E"])
        return image
    body_width = max(7, height * 3 // 4)
    center = (left + right) // 2
    x0, x1 = center - body_width // 2, center + body_width // 2
    draw.polygon([(x0 + 2, cy), (x0 - 4, cy - 5), (x0 - 3, cy + 6)], fill=palette["E"])
    draw.polygon([(x1 - 2, cy), (x1 + 4, cy - 5), (x1 + 3, cy + 6)], fill=palette["E"])
    draw.ellipse((x0, cy - height // 2, x1, cy + height // 2), fill=palette["D"])
    draw.ellipse((x0 + 1, cy - height // 2 + 1, x1 - 1, cy + height // 2 - 1), fill=palette["O"])
    draw.arc((x0 + 2, cy - height // 3, x1 - 2, cy + height // 4), 185, 350, fill=palette["W"], width=max(1, height // 10))
    eye_y = cy - height // 6
    eye_dx = max(2, body_width // 4)
    for eye_x in (center - eye_dx, center + eye_dx):
        draw.ellipse((eye_x - 1, eye_y - 1, eye_x + 1, eye_y + 1), fill=palette["K"])
    draw.line((center - 1, cy + height // 7, center + 1, cy + height // 7), fill=palette["D"])
    draw.polygon([(center - 2, cy + height // 2 - 2), (center, cy + height // 2 + 2), (center + 2, cy + height // 2 - 2)], fill=palette["E"])
    return image


def draw_detail_turn(stage, view):
    if view == 0:
        return draw_detail_side(stage, "hover", 0)
    cell = STAGES[stage]["detail_cell"]
    image = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    palette = PALETTE
    left, right, cy, height, _, outline = DETAIL_GEOMETRY[stage]
    length = right - left
    center = (left + right) // 2
    if view == 1:
        width = length * 3 // 5
        x0, x1 = center - width // 2, center + width // 2
        draw.polygon([(x0 + outline * 2, cy), (x0 - length // 10, cy - height // 5), (x0 - length // 12, cy + height // 5)], fill=palette["D"])
        draw.ellipse((x0, cy - height // 2, x1, cy + height // 2), fill=palette["D"])
        draw.ellipse((x0 + outline, cy - height // 2 + outline, x1 - outline, cy + height // 2 - outline), fill=palette["O"])
        draw.arc((x0 + outline, cy - height // 2 + outline, x1 - outline, cy + height // 2), 190, 350, fill=palette["T"], width=height // 12)
        for bx in (x0 + width // 5, x0 + width * 3 // 5):
            draw.line((bx, cy - height // 2 + outline * 2, bx + length // 40, cy + height // 2 - outline * 2), fill=palette["B"], width=max(4, length // 24))
            draw.line((bx, cy - height // 2 + outline * 2, bx + length // 40, cy + height // 2 - outline * 2), fill=palette["W"], width=max(2, length // 45))
        eye_x = x0 + width * 2 // 3
        eye_y = cy - height // 5
        radius = max(3, height // 16)
        draw.ellipse((eye_x - radius, eye_y - radius, eye_x + radius, eye_y + radius), fill=palette["I"])
        pupil = radius * 2 // 3
        draw.ellipse((eye_x - pupil, eye_y - pupil, eye_x + pupil, eye_y + pupil), fill=palette["K"])
        draw.arc((x1 - length // 12, cy - height // 20, x1, cy + height // 8), 70, 180, fill=palette["D"], width=outline)
        draw.polygon([(center, cy), (center - length // 8, cy + height // 7), (center - length // 12, cy + height // 4)], fill=palette["E"])
        draw.line((center, cy + height // 20, center - length // 12, cy + height // 6), fill=palette["T"], width=outline)
        return image
    body_width = height * 3 // 4
    x0, x1 = center - body_width // 2, center + body_width // 2
    fin_reach = height // 5
    for side in (-1, 1):
        edge = center + side * body_width // 2
        draw.polygon([(edge, cy - height // 8), (edge + side * fin_reach, cy), (edge + side * fin_reach * 3 // 4, cy + height // 4), (edge, cy + height // 8)], fill=palette["E"])
        draw.line((edge, cy, edge + side * fin_reach * 3 // 4, cy + height // 8), fill=palette["T"], width=outline * 2)
    draw.ellipse((x0, cy - height // 2, x1, cy + height // 2), fill=palette["D"])
    draw.ellipse((x0 + outline, cy - height // 2 + outline, x1 - outline, cy + height // 2 - outline), fill=palette["O"])
    draw.arc((x0 + outline * 2, cy - height // 3, x1 - outline * 2, cy + height // 4), 185, 350, fill=palette["B"], width=height // 8)
    draw.arc((x0 + outline * 2, cy - height // 3, x1 - outline * 2, cy + height // 4), 190, 345, fill=palette["W"], width=height // 11)
    eye_y = cy - height // 6
    eye_dx = body_width // 4
    radius = max(3, height // 17)
    for eye_x in (center - eye_dx, center + eye_dx):
        draw.ellipse((eye_x - radius - outline // 2, eye_y - radius - outline // 2, eye_x + radius + outline // 2, eye_y + radius + outline // 2), fill=palette["I"])
        draw.ellipse((eye_x - radius * 2 // 3, eye_y - radius * 2 // 3, eye_x + radius * 2 // 3, eye_y + radius * 2 // 3), fill=palette["K"])
    mouth_y = cy + height // 7
    draw.arc((center - body_width // 10, mouth_y - height // 30, center + body_width // 10, mouth_y + height // 20), 10, 170, fill=palette["D"], width=outline)
    draw.polygon([(center - body_width // 12, cy + height // 2 - outline * 2), (center, cy + height // 2 + height // 16), (center + body_width // 12, cy + height // 2 - outline * 2)], fill=palette["E"])
    return image


def create_assets():
    assets = []
    for stage in STAGES:
        for animation, count in FRAME_COUNTS.items():
            for size in ("base", "detail"):
                frames = []
                for index in range(count):
                    if animation == "turn":
                        drawer = draw_base_turn if size == "base" else draw_detail_turn
                        frame = drawer(stage, index)
                    else:
                        drawer = draw_base_side if size == "base" else draw_detail_side
                        frame = drawer(stage, animation, index)
                    frames.append(frame)
                assets.append(
                    Asset(
                        f"clownfish_{stage}_{animation}_{size}.png",
                        STAGES[stage][f"{size}_cell"],
                        tuple(frames),
                    )
                )
    return assets
