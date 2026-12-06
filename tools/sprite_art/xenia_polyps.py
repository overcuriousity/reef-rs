from PIL import Image, ImageDraw

from tools.sprite_art.core import Asset
from tools.sprite_art.xenia_surfaces import PALETTE

DIRECTIONS = ((0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1))
PULSE_LENGTHS = {"base": (4, 5, 5, 3, 2, 4), "detail": (15, 20, 21, 12, 7, 16)}
LEAN = {"upright": 0, "slight": 1, "strong": 2}


def draw_pulse(size, lean, index, bud=False):
    cell = (12, 12) if size == "base" else (48, 48)
    image = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    anchor = (6, 11) if size == "base" else (24, 47)
    lean_pixels = LEAN[lean] if size == "base" else LEAN[lean] * 3
    if size == "base":
        centre = (6 + lean_pixels, 7 if index != 4 else 8)
        length = PULSE_LENGTHS[size][index]
        body_radius = 1 if index != 4 else 2
    else:
        centre = (24 + lean_pixels, 35 if index != 4 else 39)
        length = PULSE_LENGTHS[size][index]
        body_radius = 4 if index != 4 else 7
    if bud:
        length = max(1, length // (3 if index == 0 else 2))
    draw.line((anchor, centre), fill=PALETTE["B"], width=1 if size == "base" else 4)
    for arm, (dx, dy) in enumerate(DIRECTIONS):
        end = (
            max(0, min(cell[0] - 1, centre[0] + round(dx * length))),
            max(0, min(cell[1] - 2, centre[1] + round(dy * length))),
        )
        draw.line((centre, end), fill=PALETTE["D"], width=1 if size == "base" else 3)
        draw.point(end, fill=PALETTE["C"])
        if size == "detail" and not bud:
            vx, vy = end[0] - centre[0], end[1] - centre[1]
            for t in (0.45, 0.65, 0.82):
                px = centre[0] + vx * t
                py = centre[1] + vy * t
                barb = 3 if index == 4 else 5
                draw.line((round(px - dy * barb), round(py + dx * barb), round(px + dy * barb), round(py - dx * barb)), fill=PALETTE["C"], width=1)
        if arm % 2 == 0:
            draw.point((end[0], max(0, end[1] - 1)), fill=PALETTE["C"])
    draw.ellipse((centre[0] - body_radius, centre[1] - body_radius // 2, centre[0] + body_radius, centre[1] + body_radius // 2), fill=PALETTE["B"])
    draw.point(centre, fill=PALETTE["A"])
    draw.point(anchor, fill=PALETTE["B"])
    return image


def create_assets():
    assets = []
    for size in ("base", "detail"):
        anchor = (6, 11) if size == "base" else (24, 47)
        for lean in ("upright", "slight", "strong"):
            frames = tuple(draw_pulse(size, lean, index) for index in range(6))
            assets.append(Asset(
                f"xenia_cream_pulse_{lean}_{size}.png",
                frames[0].size,
                frames,
                anchors=(anchor,) * 6,
            ))
        frames = tuple(draw_pulse(size, "upright", index, bud=True) for index in (4, 3, 0))
        assets.append(Asset(
            f"xenia_cream_bud_{size}.png",
            frames[0].size,
            frames,
            anchors=(anchor,) * 3,
        ))
    return assets
