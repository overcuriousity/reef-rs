from PIL import Image, ImageDraw, ImageFont

from tools.sprite_art.ui_theme import ACTIVE, ACTIVE_DARK, FRAME, MUTED, PANEL_ALT, PANEL_SOLID, TEXT


def text(image, xy, value, size=13, colour=TEXT):
    font = ImageFont.load_default(size=size)
    mask = Image.new("L", image.size)
    ImageDraw.Draw(mask).text(xy, value, font=font, fill=255)
    mask = mask.point(lambda value: 255 if value >= 128 else 0)
    image.paste(colour, (0, 0), mask)


def panel(image, box, title):
    draw = ImageDraw.Draw(image)
    draw.rectangle(box, fill=PANEL_SOLID, outline=FRAME, width=1)
    x0, y0, x1, _ = box
    draw.line((x0 + 1, y0 + 30, x1 - 1, y0 + 30), fill=FRAME)
    text(image, (x0 + 12, y0 + 8), title.upper(), 16, TEXT)


def button(image, box, label, state="normal"):
    colours = {
        "normal": (PANEL_ALT, FRAME, TEXT),
        "hover": (ACTIVE_DARK, ACTIVE, TEXT),
        "active": (ACTIVE_DARK, ACTIVE, ACTIVE),
        "disabled": (PANEL_SOLID, FRAME, MUTED),
        "focus": (PANEL_ALT, ACTIVE, TEXT),
    }
    if state not in colours:
        raise ValueError(f"unknown button state: {state}")
    fill, border, foreground = colours[state]
    ImageDraw.Draw(image).rectangle(box, fill=fill, outline=border, width=1)
    text(image, (box[0] + 8, box[1] + 6), label, 13, foreground)


def slider(image, box, fraction):
    if not 0 <= fraction <= 1:
        raise ValueError("fraction must be between zero and one")
    draw = ImageDraw.Draw(image)
    x0, y0, x1, y1 = box
    middle = (y0 + y1) // 2
    draw.line((x0, middle, x1, middle), fill=FRAME, width=2)
    position = round(x0 + fraction * (x1 - x0))
    draw.line((x0, middle, position, middle), fill=ACTIVE, width=2)
    draw.rectangle((position - 3, y0, position + 3, y1), fill=ACTIVE)


def tabs(image, box, labels, active):
    x0, y0, x1, y1 = box
    width = (x1 - x0 + 1) // len(labels)
    for index, label in enumerate(labels):
        left = x0 + index * width
        right = x1 if index == len(labels) - 1 else left + width - 1
        button(image, (left, y0, right, y1), label, "active" if index == active else "normal")


def progress(image, box, fraction):
    if not 0 <= fraction <= 1:
        raise ValueError("fraction must be between zero and one")
    draw = ImageDraw.Draw(image)
    draw.rectangle(box, fill=PANEL_ALT, outline=FRAME)
    x0, y0, x1, y1 = box
    right = x0 + 1 + round(fraction * (x1 - x0 - 2))
    if fraction > 0:
        draw.rectangle((x0 + 1, y0 + 1, right, y1 - 1), fill=ACTIVE_DARK)
