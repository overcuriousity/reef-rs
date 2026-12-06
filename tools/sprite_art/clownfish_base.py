from PIL import Image, ImageChops, ImageDraw

from tools.sprite_art.clownfish_palette import PALETTE, REST_PALETTE, STAGES

FEMALE_BODY = ((13, 17), (18, 12), (26, 9), (38, 8), (49, 10), (57, 13), (62, 17), (63, 20), (60, 23), (53, 28), (41, 31), (29, 31), (20, 28), (14, 24))
JUVENILE_BODY = ((4, 7), (7, 4), (11, 3), (15, 4), (19, 6), (20, 8), (18, 11), (13, 13), (8, 12), (5, 10))
MALE_BODY = ((10, 14), (15, 9), (24, 7), (33, 8), (41, 11), (46, 15), (46, 18), (41, 22), (32, 25), (22, 25), (14, 22), (10, 18))
MALE_DEAD_BODY = ((10, 18), (15, 23), (24, 26), (34, 24), (42, 21), (46, 17), (45, 13), (39, 9), (29, 7), (19, 8), (13, 11))
FEMALE_DEAD_BODY = ((13, 23), (19, 28), (28, 31), (40, 31), (51, 28), (59, 24), (63, 20), (61, 17), (55, 13), (47, 10), (35, 9), (24, 11), (17, 14), (14, 19))
JUVENILE_DEAD_BODY = ((4, 9), (7, 12), (12, 13), (17, 11), (20, 8), (19, 5), (15, 3), (10, 3), (6, 5))


def posed_points(points, wave=0, head_x=48, canvas_height=40, invert=False):
    posed = []
    for x, y in points:
        weight = max(0.0, min(1.0, (head_x - x) / max(head_x, 1)))
        posed_y = canvas_height - y if invert else y + round(wave * weight)
        posed.append((x, posed_y))
    return posed


def masked_colour(size, points, colour, body):
    mask = Image.new("L", size)
    ImageDraw.Draw(mask).polygon(points, fill=255)
    layer = Image.new("RGBA", size, (*colour, 255))
    return Image.composite(layer, Image.new("RGBA", size), ImageChops.multiply(mask, body))


def draw_female_base(palette, pectoral_phase=0, sweep=0, wave=0, mouth_open=False, tucked=False, dead=False):
    cell = STAGES["female"]["base_cell"]
    image = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    tail_outer = ((14, 17), (8, 12 + sweep), (4, 11 + sweep), (5, 16 + sweep), (3, 20 + sweep), (5, 24 + sweep), (4, 29 + sweep), (9, 27 + sweep), (14, 23))
    tail_inner = ((13, 18), (8, 14 + sweep), (6, 13 + sweep), (7, 17 + sweep), (5, 20 + sweep), (7, 24 + sweep), (6, 27 + sweep), (10, 25 + sweep), (14, 22))
    draw.polygon(tail_outer, fill=palette["E"])
    draw.polygon(tail_inner, fill=palette["O"])
    for points in (((7, 15), (12, 19)), ((6, 25), (12, 22)), ((5, 20), (12, 20))):
        draw.line(points, fill=palette["T"])
    dorsal = ((20, 11), (23, 6), (27, 8), (31, 4), (34, 8), (39, 5), (43, 10), (48, 11))
    anal = ((22, 28), (25, 34), (30, 32), (34, 35), (39, 30))
    if tucked:
        dorsal = ((20, 11), (27, 8), (34, 8), (41, 9), (48, 11))
        anal = ((22, 28), (28, 31), (34, 31), (39, 30))
    if dead:
        dorsal = posed_points(dorsal, canvas_height=40, invert=True)
        anal = posed_points(anal, canvas_height=40, invert=True)
    draw.polygon(dorsal, fill=palette["E"])
    draw.polygon(anal, fill=palette["E"])
    draw.polygon(((43, 28), (42, 34), (46, 32), (48, 27)), fill=palette["E"])
    body = Image.new("L", cell)
    body_points = FEMALE_DEAD_BODY if dead else FEMALE_BODY
    ImageDraw.Draw(body).polygon(posed_points(body_points, wave), fill=255)
    image.paste(Image.new("RGBA", cell, (*palette["O"], 255)), (0, 0), body)
    for points, colour in (
        (((19, 14), (25, 11), (28, 13), (24, 16)), "T"),
        (((35, 10), (43, 11), (45, 14), (38, 15)), "L"),
        (((19, 24), (24, 26), (29, 26), (27, 29), (21, 27)), "S"),
        (((42, 25), (48, 22), (51, 24), (47, 27), (42, 28)), "U"),
        (((54, 16), (59, 17), (58, 20), (54, 20)), "L"),
    ):
        image.alpha_composite(masked_colour(cell, points, palette[colour], body))
    bars = (
        (((13, 15), (18, 14), (19, 26), (14, 26)), ((15, 16), (17, 15), (17, 24), (15, 24))),
        (((29, 9), (36, 9), (37, 14), (36, 20), (38, 26), (35, 30), (29, 30), (27, 24), (28, 17)), ((31, 10), (34, 10), (35, 15), (33, 20), (36, 26), (33, 28), (31, 28), (29, 23), (30, 17))),
        (((48, 10), (54, 12), (55, 17), (53, 23), (50, 27), (46, 27), (48, 22), (49, 17)), ((50, 12), (52, 13), (53, 17), (51, 22), (49, 25), (48, 25), (50, 21), (51, 17))),
    )
    for outer, inner in bars:
        outer = posed_points(outer, wave, canvas_height=40, invert=dead)
        inner = posed_points(inner, wave, canvas_height=40, invert=dead)
        image.alpha_composite(masked_colour(cell, outer, palette["B"], body))
        image.alpha_composite(masked_colour(cell, inner, palette["W"], body))
    draw = ImageDraw.Draw(image)
    draw.line(((44, 15), (42, 20), (43, 24)), fill=palette["R"])
    pectoral = ((43, 21), (35, 23 + pectoral_phase), (35, 28 + pectoral_phase), (42, 26))
    draw.polygon(pectoral, fill=palette["E"])
    draw.line(((41, 23), (37, 26 + pectoral_phase)), fill=palette["T"])
    eye_y = 24 if dead else 16
    draw.ellipse((54, eye_y - 2, 58, eye_y + 2), fill=palette["D"])
    draw.ellipse((55, eye_y - 1, 57, eye_y + 1), fill=palette["I"])
    draw.point((56, eye_y), fill=palette["K"])
    if mouth_open:
        draw.polygon(((63, 17), (58, 20), (63, 23)), fill=palette["K"])
        draw.line(((62, 17), (59, 20)), fill=palette["L"])
        draw.line(((62, 23), (59, 20)), fill=palette["L"])
    else:
        draw.line(((60, 20), (62, 19)), fill=palette["D"])
    return image


def draw_juvenile_base(palette, pectoral_phase=0, sweep=0, wave=0, mouth_open=False, tucked=False, dead=False):
    cell = STAGES["juvenile"]["base_cell"]
    image = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    draw.polygon(((5, 6), (2, 3 + sweep), (1, 4 + sweep), (2, 7 + sweep), (1, 10 + sweep), (2, 12 + sweep), (5, 10)), fill=palette["E"])
    draw.polygon(((4, 7), (2, 5 + sweep), (3, 8 + sweep), (2, 10 + sweep), (5, 9)), fill=palette["O"])
    draw.polygon(((7, 5), (8, 2), (10, 3), (12, 1), (14, 4), (16, 4)), fill=palette["E"])
    draw.polygon(((8, 11), (10, 14), (12, 12), (14, 14), (15, 11)), fill=palette["E"])
    body = Image.new("L", cell)
    body_points = JUVENILE_DEAD_BODY if dead else JUVENILE_BODY
    ImageDraw.Draw(body).polygon(posed_points(body_points, wave, head_x=14, canvas_height=16), fill=255)
    image.paste(Image.new("RGBA", cell, (*palette["O"], 255)), (0, 0), body)
    for outer, inner in (
        (((4, 6), (7, 5), (7, 11), (5, 11)), ((5, 7), (6, 6), (6, 10), (5, 10))),
        (((9, 3), (12, 3), (12, 7), (13, 11), (10, 13), (8, 11)), ((10, 4), (11, 4), (11, 8), (12, 11), (10, 11), (9, 10))),
        (((14, 4), (17, 5), (17, 8), (15, 11), (13, 11), (14, 8)), ((15, 5), (16, 6), (16, 8), (15, 9), (14, 10), (15, 7))),
    ):
        outer = posed_points(outer, wave, head_x=14, canvas_height=16, invert=dead)
        inner = posed_points(inner, wave, head_x=14, canvas_height=16, invert=dead)
        image.alpha_composite(masked_colour(cell, outer, palette["B"], body))
        image.alpha_composite(masked_colour(cell, inner, palette["W"], body))
    draw = ImageDraw.Draw(image)
    draw.polygon(((13, 8), (9, 9 + pectoral_phase), (10, 12 + pectoral_phase), (14, 10)), fill=palette["E"])
    draw.point((12, 10 + pectoral_phase), fill=palette["T"])
    eye_y = 10 if dead else 5
    draw.ellipse((15, eye_y - 1, 18, eye_y + 2), fill=palette["D"])
    draw.point((17, eye_y), fill=palette["I"])
    draw.point((17, eye_y + 1), fill=palette["K"])
    if mouth_open:
        draw.polygon(((20, 6), (17, 8), (20, 10)), fill=palette["K"])
    else:
        draw.point((19, 8), fill=palette["D"])
    return image


def draw_male_base(palette, pectoral_phase=0, sweep=0, wave=0, mouth_open=False, tucked=False, dead=False):
    cell = STAGES["male"]["base_cell"]
    image = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    draw.polygon(((11, 13), (6, 9 + sweep), (3, 8 + sweep), (5, 13 + sweep), (3, 18 + sweep), (5, 23 + sweep), (8, 21 + sweep), (11, 18)), fill=palette["E"])
    draw.polygon(((10, 14), (6, 11 + sweep), (5, 10 + sweep), (7, 14 + sweep), (5, 19 + sweep), (8, 19 + sweep), (11, 17)), fill=palette["O"])
    dorsal = ((16, 10), (19, 5), (23, 7), (27, 3), (30, 7), (35, 5), (39, 10))
    anal = ((16, 22), (20, 27), (25, 24), (29, 28), (34, 23))
    if tucked:
        dorsal = ((16, 10), (23, 7), (30, 7), (39, 10))
        anal = ((16, 22), (23, 24), (29, 25), (34, 23))
    if dead:
        dorsal = posed_points(dorsal, canvas_height=32, invert=True)
        anal = posed_points(anal, canvas_height=32, invert=True)
    draw.polygon(dorsal, fill=palette["E"])
    draw.polygon(anal, fill=palette["E"])
    body = Image.new("L", cell)
    ImageDraw.Draw(body).polygon(posed_points(MALE_DEAD_BODY if dead else MALE_BODY, wave, head_x=35, canvas_height=32), fill=255)
    image.paste(Image.new("RGBA", cell, (*palette["O"], 255)), (0, 0), body)
    for points, key in (
        (((17, 11), (23, 9), (27, 10), (23, 13)), "T"),
        (((29, 10), (36, 11), (38, 14), (32, 14)), "L"),
        (((17, 20), (24, 22), (27, 21), (24, 24), (19, 22)), "S"),
    ):
        image.alpha_composite(masked_colour(cell, points, palette[key], body))
    bars = (
        (((10, 12), (15, 10), (16, 21), (11, 21)), ((12, 13), (14, 12), (14, 20), (12, 20))),
        (((23, 7), (29, 7), (30, 13), (29, 18), (31, 23), (26, 25), (22, 23), (21, 16)), ((25, 9), (28, 9), (28, 14), (27, 18), (29, 22), (26, 23), (24, 22), (23, 16))),
        (((34, 8), (40, 10), (42, 14), (40, 19), (36, 22), (32, 22), (34, 17), (35, 13)), ((36, 10), (39, 11), (40, 14), (38, 18), (36, 20), (34, 20), (36, 17), (37, 13))),
    )
    for outer, inner in bars:
        outer = posed_points(outer, wave, head_x=35, canvas_height=32, invert=dead)
        inner = posed_points(inner, wave, head_x=35, canvas_height=32, invert=dead)
        image.alpha_composite(masked_colour(cell, outer, palette["B"], body))
        image.alpha_composite(masked_colour(cell, inner, palette["W"], body))
    draw = ImageDraw.Draw(image)
    draw.line(((32, 12), (31, 16), (32, 19)), fill=palette["R"])
    draw.polygon(((33, 16), (26, 18 + pectoral_phase), (27, 23 + pectoral_phase), (34, 20)), fill=palette["E"])
    draw.line(((32, 18), (29, 21 + pectoral_phase)), fill=palette["T"])
    eye_y = 20 if dead else 13
    draw.ellipse((38, eye_y - 2, 42, eye_y + 2), fill=palette["D"])
    draw.ellipse((39, eye_y - 1, 41, eye_y + 1), fill=palette["I"])
    draw.point((40, eye_y), fill=palette["K"])
    if mouth_open:
        draw.polygon(((46, 13), (42, 16), (46, 19)), fill=palette["K"])
    else:
        draw.line(((44, 16), (46, 15)), fill=palette["D"])
    return image


def draw_base_side(stage: str, animation: str, index: int) -> Image.Image:
    palette = REST_PALETTE if animation in {"rest", "dead"} else PALETTE
    phases = {
        "swim": (-1, 0, 1, 1, 0, -1),
        "hover": (-1, 0, 1, 0),
        "rest": (0, 1),
        "bite": (0, 0, 1),
        "dart": (0, 0),
        "dead": (0,),
    }
    phase = phases[animation][index]
    sweep = 0
    wave = 0
    if animation == "swim":
        sweep = (-1, 0, 0, 1, 0, 0)[index] if stage == "juvenile" else (-2, -1, 0, 2, 1, 0)[index]
        wave = (0, 0, 1, 0, 0, -1)[index] if stage == "juvenile" else (-1, 0, 1, 1, 0, -1)[index]
    elif animation == "dart":
        sweep = -2 if index == 0 else 2
    drawer = {
        "female": draw_female_base,
        "male": draw_male_base,
        "juvenile": draw_juvenile_base,
    }.get(stage)
    if drawer is None:
        raise ValueError(f"unknown base stage: {stage}")
    return drawer(
        palette,
        pectoral_phase=phase,
        sweep=sweep,
        wave=wave,
        mouth_open=animation == "bite" and index == 1,
        tucked=animation == "dart" and index == 0,
        dead=animation == "dead",
    )
