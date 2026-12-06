from PIL import Image, ImageDraw

from tools.sprite_art.clownfish_base import draw_base_side
from tools.sprite_art.clownfish_detail import draw_detail_side
from tools.sprite_art.clownfish_palette import PALETTE, STAGES

BASE_TURNS = {
    "juvenile": (12, 8, 7, 11),
    "male": (26, 16, 14, 19),
    "female": (34, 20, 17, 24),
}


def draw_base_turn(stage: str, view: int) -> Image.Image:
    if view == 0:
        return draw_base_side(stage, "hover", 0)
    cell = STAGES[stage]["base_cell"]
    image = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    centre_x, centre_y, width, height = BASE_TURNS[stage]
    if view == 1:
        left = centre_x - width // 2
        right = centre_x + width // 2
        top = centre_y - height // 2
        bottom = centre_y + height // 2
        draw.polygon(((left + 2, centre_y), (left - 4, centre_y - 4), (left - 5, centre_y), (left - 4, centre_y + 4)), fill=PALETTE["E"])
        draw.polygon(((left + 1, centre_y), (left + 3, top + 2), (right - 3, top), (right, centre_y - 2), (right - 1, centre_y + 3), (right - 4, bottom), (left + 2, bottom - 2)), fill=PALETTE["O"])
        for x in (left + width // 3, left + width * 2 // 3):
            draw.line((x, top + 2, x + 1, bottom - 2), fill=PALETTE["B"], width=2)
            draw.line((x, top + 3, x, bottom - 3), fill=PALETTE["W"])
        draw.ellipse((right - 5, top + 4, right - 2, top + 7), fill=PALETTE["D"])
        draw.point((right - 3, top + 5), fill=PALETTE["K"])
        draw.polygon(((centre_x - 2, centre_y + 2), (centre_x - 5, centre_y + 5), (centre_x, centre_y + 5)), fill=PALETTE["E"])
        return image
    body_width = max(7, height * 3 // 4)
    left = centre_x - body_width // 2
    right = centre_x + body_width // 2
    top = centre_y - height // 2
    bottom = centre_y + height // 2
    draw.polygon(((left + 2, centre_y), (left - 4, centre_y - 4), (left - 3, centre_y + 5)), fill=PALETTE["E"])
    draw.polygon(((right - 2, centre_y), (right + 4, centre_y - 4), (right + 3, centre_y + 5)), fill=PALETTE["E"])
    draw.polygon(((centre_x, top), (right - 2, top + 3), (right, centre_y), (right - 2, bottom - 2), (centre_x, bottom), (left + 2, bottom - 2), (left, centre_y), (left + 2, top + 3)), fill=PALETTE["O"])
    draw.arc((left + 1, top + 2, right - 1, centre_y + 3), 185, 355, fill=PALETTE["B"], width=3)
    draw.arc((left + 2, top + 3, right - 2, centre_y + 2), 190, 350, fill=PALETTE["W"], width=2)
    eye_y = top + height // 3
    for eye_x in (centre_x - body_width // 4, centre_x + body_width // 4):
        draw.ellipse((eye_x - 1, eye_y - 1, eye_x + 1, eye_y + 1), fill=PALETTE["D"])
        draw.point((eye_x, eye_y), fill=PALETTE["K"])
    draw.line((centre_x - 1, centre_y + height // 5, centre_x + 1, centre_y + height // 5), fill=PALETTE["D"])
    return image


DETAIL_TURNS = {
    "juvenile": (48, 32, 28, 43),
    "male": (104, 64, 56, 78),
    "female": (136, 80, 70, 102),
}


def draw_detail_turn(stage: str, view: int) -> Image.Image:
    if view == 0:
        return draw_detail_side(stage, "hover", 0)
    cell = STAGES[stage]["detail_cell"]
    image = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    centre_x, centre_y, width, height = DETAIL_TURNS[stage]
    if view == 1:
        left = centre_x - width // 2
        right = centre_x + width // 2
        top = centre_y - height // 2
        bottom = centre_y + height // 2
        draw.polygon(((left + 8, centre_y), (left - 16, centre_y - 16), (left - 20, centre_y), (left - 15, centre_y + 17)), fill=PALETTE["E"])
        body = ((left + 3, centre_y), (left + 12, top + 9), (right - 15, top), (right, centre_y - 8), (right - 4, centre_y + 14), (right - 15, bottom), (left + 8, bottom - 8))
        draw.polygon(body, fill=PALETTE["O"])
        for x in (left + width // 3, left + width * 2 // 3):
            draw.line((x, top + 8, x + 4, bottom - 8), fill=PALETTE["B"], width=max(4, width // 8))
            draw.line((x + 1, top + 10, x + 3, bottom - 10), fill=PALETTE["W"], width=max(2, width // 16))
        draw.arc((right - 25, top + 16, right - 3, bottom - 12), 80, 265, fill=PALETTE["R"], width=2)
        eye = (right - 16, top + height // 4)
        draw.ellipse((eye[0] - 7, eye[1] - 7, eye[0] + 7, eye[1] + 7), fill=PALETTE["D"])
        draw.ellipse((eye[0] - 4, eye[1] - 4, eye[0] + 4, eye[1] + 4), fill=PALETTE["I"])
        draw.ellipse((eye[0] - 2, eye[1] - 2, eye[0] + 2, eye[1] + 2), fill=PALETTE["K"])
        draw.polygon(((centre_x - 7, centre_y + 8), (centre_x - 24, centre_y + 24), (centre_x - 4, centre_y + 27)), fill=PALETTE["E"])
        draw.line((centre_x - 8, centre_y + 12, centre_x - 19, centre_y + 23), fill=PALETTE["T"], width=2)
        return image
    body_width = height * 3 // 4
    left = centre_x - body_width // 2
    right = centre_x + body_width // 2
    top = centre_y - height // 2
    bottom = centre_y + height // 2
    for side in (-1, 1):
        edge = centre_x + side * body_width // 2
        fin = ((edge, centre_y - 9), (edge + side * (height // 5), centre_y), (edge + side * (height // 7), centre_y + 22), (edge, centre_y + 10))
        draw.polygon(fin, fill=PALETTE["E"])
        draw.line((edge, centre_y, edge + side * (height // 8), centre_y + 15), fill=PALETTE["T"], width=2)
    body = ((centre_x, top), (right - 8, top + 12), (right, centre_y), (right - 8, bottom - 10), (centre_x, bottom), (left + 8, bottom - 10), (left, centre_y), (left + 8, top + 12))
    draw.polygon(body, fill=PALETTE["O"])
    draw.arc((left + 4, top + 8, right - 4, centre_y + 18), 185, 355, fill=PALETTE["B"], width=max(5, height // 10))
    draw.arc((left + 7, top + 11, right - 7, centre_y + 15), 190, 350, fill=PALETTE["W"], width=max(3, height // 14))
    eye_y = top + height // 3
    for eye_x in (centre_x - body_width // 4, centre_x + body_width // 4):
        draw.ellipse((eye_x - 7, eye_y - 7, eye_x + 7, eye_y + 7), fill=PALETTE["D"])
        draw.ellipse((eye_x - 4, eye_y - 4, eye_x + 4, eye_y + 4), fill=PALETTE["I"])
        draw.ellipse((eye_x - 2, eye_y - 2, eye_x + 2, eye_y + 2), fill=PALETTE["K"])
    draw.arc((centre_x - 9, centre_y + 10, centre_x + 9, centre_y + 24), 10, 170, fill=PALETTE["D"], width=2)
    draw.polygon(((centre_x - 10, bottom - 10), (centre_x, bottom + 5), (centre_x + 10, bottom - 10)), fill=PALETTE["E"])
    return image
