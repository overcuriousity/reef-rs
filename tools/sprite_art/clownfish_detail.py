from PIL import Image, ImageChops, ImageDraw

from tools.sprite_art.clownfish_palette import PALETTE, REST_PALETTE, STAGES

FEMALE_BODY = ((52, 67), (66, 48), (100, 33), (145, 29), (187, 33), (220, 44), (241, 58), (252, 76), (250, 87), (233, 105), (202, 122), (158, 133), (112, 132), (76, 117), (55, 96))
JUVENILE_BODY = ((20, 27), (28, 17), (42, 12), (57, 13), (70, 20), (78, 29), (77, 36), (68, 45), (51, 52), (34, 49), (22, 40))
FEMALE_DEAD_BODY = ((52, 94), (70, 116), (108, 132), (151, 134), (198, 121), (232, 103), (251, 85), (250, 74), (237, 58), (213, 43), (176, 31), (133, 28), (91, 35), (64, 50), (53, 68))
JUVENILE_DEAD_BODY = ((20, 37), (29, 47), (43, 52), (58, 49), (71, 41), (78, 32), (76, 25), (67, 17), (52, 12), (37, 13), (26, 19))
MALE_BODY = ((42, 54), (60, 36), (94, 27), (131, 27), (162, 35), (185, 47), (196, 61), (193, 72), (176, 87), (145, 99), (107, 102), (73, 94), (48, 78))
MALE_DEAD_BODY = ((42, 77), (60, 94), (92, 103), (128, 100), (161, 89), (185, 76), (196, 63), (192, 51), (174, 38), (144, 29), (105, 27), (70, 34), (49, 48))


def detail_pose(points, wave=0, head_x=190, height=160, invert=False):
    result = []
    for x, y in points:
        weight = max(0.0, min(1.0, (head_x - x) / max(head_x, 1)))
        result.append((x, height - y if invert else y + round(wave * weight)))
    return result


def masked_polygon(size, points, colour, body):
    mask = Image.new("L", size)
    ImageDraw.Draw(mask).polygon(points, fill=255)
    layer = Image.new("RGBA", size, (*colour, 255))
    return Image.composite(layer, Image.new("RGBA", size), ImageChops.multiply(mask, body))


def female_detail(palette, phase=0, sweep=0, wave=0, mouth_open=False, tucked=False, dead=False):
    cell = STAGES["female"]["detail_cell"]
    image = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    tail = tuple((x, y + (sweep if x < 52 else 0)) for x, y in ((56, 67), (30, 43), (12, 42), (18, 65), (10, 80), (18, 99), (12, 119), (31, 116), (56, 93)))
    draw.polygon(tail, fill=palette["D"])
    draw.polygon(tuple((x, y + (sweep if x < 52 else 0)) for x, y in ((53, 69), (31, 48), (18, 47), (24, 67), (17, 80), (25, 96), (18, 113), (31, 110), (53, 91))), fill=palette["O"])
    for endpoint in ((20, 49), (17, 66), (17, 95), (20, 111)):
        draw.line((51, 81, endpoint), fill=palette["T"], width=2)
    dorsal = ((72, 51), (77, 30), (91, 34), (101, 17), (114, 28), (130, 12), (143, 26), (158, 16), (172, 30), (190, 25), (204, 42))
    if tucked:
        dorsal = ((72, 51), (92, 37), (116, 33), (143, 31), (170, 34), (204, 42))
    if dead:
        dorsal = detail_pose(dorsal, height=160, invert=True)
    draw.polygon(dorsal, fill=palette["E"])
    for root, tip in (((82, 46), (80, 32)), ((98, 39), (101, 21)), ((116, 34), (130, 16)), ((139, 32), (142, 28)), ((158, 33), (158, 20)), ((177, 37), (188, 29))):
        draw.line((root, tip), fill=palette["T"], width=2)
    anal = ((82, 119), (94, 145), (112, 137), (128, 150), (145, 136), (161, 132))
    if dead:
        anal = detail_pose(anal, height=160, invert=True)
    draw.polygon(anal, fill=palette["E"])
    for root, tip in (((94, 124), (96, 140)), ((112, 129), (126, 145)), ((133, 132), (143, 136))):
        draw.line((root, tip), fill=palette["O"], width=2)
    draw.polygon(((177, 117), (169, 144), (184, 139), (195, 115)), fill=palette["D"])
    draw.polygon(((179, 119), (175, 137), (183, 134), (190, 116)), fill=palette["O"])
    body = Image.new("L", cell)
    ImageDraw.Draw(body).polygon(detail_pose(FEMALE_DEAD_BODY if dead else FEMALE_BODY, wave), fill=255)
    image.paste(Image.new("RGBA", cell, (*palette["O"], 255)), (0, 0), body)
    clusters = (
        (((72, 55), (94, 40), (112, 39), (108, 48), (88, 58)), "T"),
        (((140, 34), (168, 34), (180, 40), (165, 46), (143, 43)), "L"),
        (((204, 48), (229, 54), (239, 64), (226, 65), (211, 59)), "T"),
        (((69, 96), (84, 110), (103, 119), (96, 126), (78, 114)), "S"),
        (((151, 113), (176, 107), (190, 111), (178, 121), (157, 128), (143, 124)), "U"),
        (((217, 85), (238, 79), (240, 87), (228, 96), (214, 96)), "L"),
    )
    for points, key in clusters:
        image.alpha_composite(masked_polygon(cell, points, palette[key], body))
    bars = (
        (((50, 56), (69, 49), (73, 108), (55, 102)), ((56, 59), (64, 55), (67, 101), (59, 98))),
        (((113, 32), (143, 29), (151, 46), (146, 71), (151, 96), (145, 125), (121, 132), (108, 116), (105, 83), (110, 55)), ((120, 37), (138, 34), (144, 48), (139, 72), (144, 96), (139, 119), (124, 125), (115, 113), (112, 84), (117, 56))),
        (((188, 34), (213, 42), (219, 57), (216, 79), (206, 101), (190, 116), (176, 118), (185, 96), (190, 72), (184, 52)), ((194, 40), (208, 45), (213, 58), (209, 78), (200, 97), (188, 108), (183, 110), (191, 94), (197, 72), (191, 53))),
    )
    for outer, inner in bars:
        outer = detail_pose(outer, wave, height=160, invert=dead)
        inner = detail_pose(inner, wave, height=160, invert=dead)
        image.alpha_composite(masked_polygon(cell, outer, palette["B"], body))
        image.alpha_composite(masked_polygon(cell, inner, palette["W"], body))
    draw = ImageDraw.Draw(image)
    for points in (((123, 48), (129, 45), (134, 48)), ((122, 109), (130, 114), (136, 113)), ((195, 86), (200, 82), (204, 84))):
        draw.line(points, fill=palette["Q"], width=2)
    draw.arc((174, 47, 202, 110), 82, 267, fill=palette["R"], width=3)
    pectoral = ((177, 80), (133, 94 + phase), (126, 120 + phase), (157, 125 + phase), (184, 103))
    draw.polygon(pectoral, fill=palette["E"])
    draw.polygon(((174, 86), (140, 98 + phase), (134, 114 + phase), (157, 118 + phase), (178, 101)), fill=palette["T"])
    for endpoint in ((139, 102 + phase), (137, 111 + phase), (151, 117 + phase), (165, 112 + phase)):
        draw.line((174, 94, endpoint), fill=palette["S"], width=2)
    eye_y = 100 if dead else 60
    draw.ellipse((213, eye_y - 9, 231, eye_y + 9), fill=palette["D"])
    draw.ellipse((216, eye_y - 6, 228, eye_y + 6), fill=palette["I"])
    draw.ellipse((219, eye_y - 4, 227, eye_y + 4), fill=palette["K"])
    draw.point((223, eye_y - 5), fill=palette["W"])
    if mouth_open:
        draw.polygon(((252, 64), (231, 81), (252, 99)), fill=palette["K"])
        draw.line(((250, 65), (233, 81)), fill=palette["L"], width=3)
        draw.line(((250, 98), (233, 81)), fill=palette["L"], width=3)
    else:
        draw.arc((237, 74, 253, 91), 78, 185, fill=palette["D"], width=2)
        draw.line(((246, 83), (250, 82)), fill=palette["L"], width=2)
    return image


def juvenile_detail(palette, phase=0, sweep=0, wave=0, mouth_open=False, tucked=False, dead=False):
    cell = STAGES["juvenile"]["detail_cell"]
    image = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    draw.polygon(tuple((x, y + (sweep if x < 22 else 0)) for x, y in ((22, 25), (13, 14), (9, 15), (12, 26), (9, 34), (12, 46), (18, 43), (24, 36))), fill=palette["D"])
    draw.polygon(tuple((x, y + (sweep if x < 22 else 0)) for x, y in ((21, 27), (14, 18), (12, 18), (15, 28), (12, 34), (15, 42), (21, 35))), fill=palette["O"])
    for endpoint in ((13, 18), (12, 34), (15, 41)):
        draw.line((21, 31, endpoint), fill=palette["T"])
    draw.polygon(((28, 20), (32, 10), (38, 12), (43, 5), (48, 11), (55, 7), (62, 15)), fill=palette["E"])
    draw.line(((33, 17), (43, 8), (47, 14), (54, 10), (59, 15)), fill=palette["T"])
    draw.polygon(((31, 45), (36, 57), (43, 52), (49, 58), (56, 49)), fill=palette["E"])
    body = Image.new("L", cell)
    ImageDraw.Draw(body).polygon(detail_pose(JUVENILE_DEAD_BODY if dead else JUVENILE_BODY, wave, head_x=60, height=64), fill=255)
    image.paste(Image.new("RGBA", cell, (*palette["O"], 255)), (0, 0), body)
    for points, key in (
        (((29, 19), (39, 14), (45, 16), (40, 22), (32, 24)), "T"),
        (((50, 15), (61, 17), (65, 22), (55, 23)), "L"),
        (((26, 37), (35, 44), (42, 46), (36, 49), (29, 44)), "S"),
    ):
        image.alpha_composite(masked_polygon(cell, points, palette[key], body))
    bars = (
        (((19, 23), (28, 20), (30, 42), (22, 40)), ((23, 25), (26, 24), (27, 38), (24, 37))),
        (((37, 13), (47, 11), (52, 22), (49, 32), (53, 43), (46, 51), (37, 49), (33, 38), (35, 25)), ((41, 16), (45, 15), (48, 23), (45, 32), (49, 42), (44, 47), (40, 45), (37, 37), (39, 26))),
        (((57, 14), (68, 19), (71, 28), (67, 39), (59, 47), (53, 46), (58, 35), (59, 25)), ((61, 18), (65, 21), (67, 28), (63, 37), (59, 41), (58, 40), (62, 33), (63, 25))),
    )
    for outer, inner in bars:
        outer = detail_pose(outer, wave, head_x=60, height=64, invert=dead)
        inner = detail_pose(inner, wave, head_x=60, height=64, invert=dead)
        image.alpha_composite(masked_polygon(cell, outer, palette["B"], body))
        image.alpha_composite(masked_polygon(cell, inner, palette["W"], body))
    draw = ImageDraw.Draw(image)
    draw.arc((50, 19, 60, 43), 80, 265, fill=palette["R"], width=1)
    draw.polygon(((54, 30), (41, 35 + phase), (39, 44 + phase), (50, 45 + phase), (58, 38)), fill=palette["E"])
    draw.line(((53, 34), (44, 40 + phase)), fill=palette["T"], width=2)
    eye_y = 39 if dead else 25
    draw.ellipse((64, eye_y - 5, 74, eye_y + 5), fill=palette["D"])
    draw.ellipse((66, eye_y - 3, 72, eye_y + 3), fill=palette["I"])
    draw.ellipse((68, eye_y - 2, 72, eye_y + 2), fill=palette["K"])
    draw.point((69, eye_y - 3), fill=palette["W"])
    if mouth_open:
        draw.polygon(((79, 25), (69, 32), (79, 39)), fill=palette["K"])
    else:
        draw.arc((73, 29, 80, 37), 75, 180, fill=palette["D"])
    return image


def male_detail(palette, phase=0, sweep=0, wave=0, mouth_open=False, tucked=False, dead=False):
    cell = STAGES["male"]["detail_cell"]
    image = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    tail = tuple((x, y + (sweep if x < 44 else 0)) for x, y in ((44, 52), (25, 34), (10, 33), (16, 52), (10, 63), (16, 77), (10, 95), (26, 91), (45, 75)))
    draw.polygon(tail, fill=palette["D"])
    draw.polygon(tuple((x, y + (sweep if x < 44 else 0)) for x, y in ((42, 54), (26, 39), (16, 38), (22, 54), (16, 64), (22, 75), (16, 90), (27, 86), (43, 72))), fill=palette["O"])
    for endpoint in ((17, 39), (16, 63), (18, 89)):
        draw.line((40, 64, endpoint), fill=palette["T"], width=2)
    dorsal = ((58, 39), (64, 22), (76, 26), (87, 12), (99, 24), (113, 10), (126, 24), (141, 15), (153, 30), (169, 36))
    anal = ((62, 87), (76, 111), (94, 103), (109, 115), (127, 102), (144, 96))
    if tucked:
        dorsal = ((58, 39), (78, 29), (101, 25), (127, 26), (153, 31), (169, 36))
        anal = ((62, 87), (83, 99), (108, 102), (127, 99), (144, 96))
    if dead:
        dorsal = detail_pose(dorsal, height=128, invert=True)
        anal = detail_pose(anal, height=128, invert=True)
    draw.polygon(dorsal, fill=palette["E"])
    draw.polygon(anal, fill=palette["E"])
    for root, tip in (((68, 36), (66, 24)), ((84, 31), (87, 16)), ((105, 28), (113, 14)), ((128, 28), (140, 19))):
        draw.line((root, tip), fill=palette["T"], width=2)
    body = Image.new("L", cell)
    ImageDraw.Draw(body).polygon(detail_pose(MALE_DEAD_BODY if dead else MALE_BODY, wave, head_x=150, height=128), fill=255)
    image.paste(Image.new("RGBA", cell, (*palette["O"], 255)), (0, 0), body)
    for points, key in (
        (((61, 43), (80, 32), (96, 32), (91, 42), (73, 50)), "T"),
        (((112, 31), (139, 32), (151, 38), (137, 44), (116, 41)), "L"),
        (((62, 78), (79, 89), (99, 94), (91, 100), (72, 91)), "S"),
        (((147, 78), (169, 70), (178, 75), (165, 85), (148, 91)), "U"),
    ):
        image.alpha_composite(masked_polygon(cell, points, palette[key], body))
    bars = (
        (((42, 45), (59, 39), (63, 86), (47, 82)), ((48, 48), (55, 45), (58, 81), (51, 78))),
        (((88, 29), (111, 27), (119, 43), (114, 61), (120, 82), (112, 100), (94, 102), (83, 89), (81, 63), (85, 43)), ((95, 34), (107, 32), (113, 44), (108, 61), (114, 81), (107, 95), (97, 96), (90, 86), (87, 64), (91, 44))),
        (((134, 29), (158, 34), (169, 46), (166, 63), (157, 82), (142, 94), (130, 94), (138, 77), (142, 58), (136, 42)), ((141, 34), (154, 38), (162, 47), (159, 62), (151, 78), (142, 85), (137, 86), (144, 75), (148, 58), (142, 43))),
    )
    for outer, inner in bars:
        outer = detail_pose(outer, wave, head_x=150, height=128, invert=dead)
        inner = detail_pose(inner, wave, head_x=150, height=128, invert=dead)
        image.alpha_composite(masked_polygon(cell, outer, palette["B"], body))
        image.alpha_composite(masked_polygon(cell, inner, palette["W"], body))
    draw = ImageDraw.Draw(image)
    draw.arc((125, 39, 145, 89), 82, 267, fill=palette["R"], width=2)
    draw.polygon(((137, 64), (105, 76 + phase), (101, 94 + phase), (123, 97 + phase), (143, 82)), fill=palette["E"])
    draw.line(((135, 72), (110, 87 + phase)), fill=palette["T"], width=2)
    eye_y = 77 if dead else 51
    draw.ellipse((156, eye_y - 8, 172, eye_y + 8), fill=palette["D"])
    draw.ellipse((159, eye_y - 5, 169, eye_y + 5), fill=palette["I"])
    draw.ellipse((162, eye_y - 3, 168, eye_y + 3), fill=palette["K"])
    draw.point((165, eye_y - 4), fill=palette["W"])
    if mouth_open:
        draw.polygon(((196, 51), (179, 64), (196, 79)), fill=palette["K"])
        draw.line(((194, 52), (181, 64)), fill=palette["L"], width=2)
    else:
        draw.arc((184, 60, 198, 75), 75, 185, fill=palette["D"], width=2)
    return image


def draw_detail_side(stage: str, animation: str, index: int) -> Image.Image:
    palette = REST_PALETTE if animation in {"rest", "dead"} else PALETTE
    phases = {
        "swim": (-4, -1, 2, 4, 1, -2),
        "hover": (-3, 0, 3, 0),
        "rest": (0, 3),
        "bite": (0, 0, 2),
        "dart": (0, 0),
        "dead": (0,),
    }
    sweep = 0
    wave = 0
    if animation == "swim":
        sweep = (-5, -2, 0, 5, 2, 0)[index] if stage == "juvenile" else (-12, -6, 0, 12, 6, 0)[index]
        wave = (0, -1, -2, 0, 2, 1)[index] if stage == "juvenile" else (0, -2, -4, 0, 3, 1)[index]
    elif animation == "dart":
        sweep = -10 if index == 0 else 10
    drawer = {"female": female_detail, "male": male_detail, "juvenile": juvenile_detail}.get(stage)
    if drawer is None:
        raise ValueError(f"unknown detail stage: {stage}")
    return drawer(
        palette,
        phase=phases[animation][index],
        sweep=sweep,
        wave=wave,
        mouth_open=animation == "bite" and index == 1,
        tucked=animation == "dart" and index == 0,
        dead=animation == "dead",
    )
