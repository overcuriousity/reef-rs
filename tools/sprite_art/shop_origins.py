from PIL import Image, ImageDraw

from tools.sprite_art.core import Asset

PALETTE = {
    "water": (42, 87, 96), "shallow": (75, 125, 120), "land": (143, 134, 99),
    "reef": (201, 159, 128), "marker": (225, 210, 164), "dark": (31, 51, 54),
}


def origin(species):
    image = Image.new("RGBA", (48, 32), (*PALETTE["water"], 255))
    draw = ImageDraw.Draw(image)
    draw.polygon(((0, 12), (7, 9), (12, 11), (18, 6), (24, 8), (30, 5), (38, 8), (47, 4), (47, 0), (0, 0)), fill=PALETTE["land"])
    draw.line((0, 25, 47, 25), fill=PALETTE["shallow"], width=3)
    if species == "pocillopora":
        markers = ((36, 10),)
        coral = (25, 24)
    elif species == "montipora":
        # the western and central Indo-Pacific
        markers = ((30, 10), (40, 8))
        coral = (25, 24)
    else:
        markers = ((10, 9), (35, 10))
        coral = (26, 24)
    for x, y in markers:
        draw.ellipse((x - 3, y - 3, x + 3, y + 3), fill=PALETTE["marker"])
        draw.ellipse((x - 1, y - 1, x + 1, y + 1), fill=PALETTE["dark"])
    x, y = coral
    if species == "pocillopora":
        draw.line((x, y, x, y - 9), fill=PALETTE["reef"], width=3)
        draw.line((x, y - 4, x - 5, y - 10), fill=PALETTE["reef"], width=2)
        draw.line((x, y - 5, x + 5, y - 11), fill=PALETTE["reef"], width=2)
    elif species == "montipora":
        draw.line((x, y, x, y - 3), fill=PALETTE["reef"], width=2)
        for dy, half in ((3, 7), (6, 5), (9, 3)):
            draw.line((x - half, y - dy, x + half, y - dy - 1), fill=PALETTE["reef"])
    else:
        draw.line((x, y, x, y - 8), fill=PALETTE["reef"], width=2)
        for dx, dy in ((-4, -4), (0, -6), (4, -4), (-5, 0), (5, 0)):
            draw.line((x, y - 8, x + dx, y - 8 + dy), fill=PALETTE["reef"])
    return image


def create_origins():
    assets = []
    for species in ("pocillopora", "xenia", "montipora"):
        frame = origin(species)
        assets.append(Asset(f"{species}_origin.png", frame.size, (frame,), kind="shop"))
    return assets
