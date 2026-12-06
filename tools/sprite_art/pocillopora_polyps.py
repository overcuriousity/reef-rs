from PIL import Image, ImageDraw

from tools.sprite_art.core import Asset
from tools.sprite_art.pocillopora_surfaces import PALETTES

DIRECTIONS = ((0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1))
COUNTS = (0, 4, 6, 8)
LENGTHS = (0, 3, 5, 7)


def draw_polyp_pair(form, size, lean, stage):
    palette = PALETTES[form]
    cell = (3, 3) if size == "base" else (12, 12)
    image = Image.new("RGBA", cell)
    mask = Image.new("RGBA", cell)
    draw = ImageDraw.Draw(image)
    mask_draw = ImageDraw.Draw(mask)
    centre = (1, 1) if size == "base" else (6, 6)
    draw.point(centre, fill=palette["pit"])
    if size == "base":
        if stage == 0:
            draw.point(centre, fill=palette["mid"])
            return image, mask
        points = ((1, 0), (0, 1), (2, 1), (1, 2), (0, 0), (2, 0), (2, 2), (0, 2))
        count = (0, 2, 4, 8)[stage]
        shift = {"upright": 0, "slight": 1, "strong": 2}[lean]
        for x, y in points[:count]:
            exposed = (min(2, x + shift), y)
            draw.point(exposed, fill=palette["light"])
            if form == "green":
                mask_draw.point(exposed, fill=palette["glow"])
        draw.point(centre, fill=palette["mid"])
        return image, mask

    if stage == 0:
        draw.ellipse((4, 5, 8, 8), fill=palette["pit"])
        draw.point(centre, fill=palette["mid"])
        return image, mask
    shift = {"upright": (0, 0), "slight": (2, 1), "strong": (4, 1)}[lean]
    length = LENGTHS[stage]
    for dx, dy in DIRECTIONS[:COUNTS[stage]]:
        end = (
            max(0, min(11, centre[0] + dx * length + shift[0])),
            max(0, min(11, centre[1] + dy * length + shift[1])),
        )
        draw.line((centre, end), fill=palette["mid"], width=2)
        draw.line((centre, end), fill=palette["light"], width=1)
        if form == "green":
            mask_draw.line((centre, end), fill=palette["glow"], width=1)
        draw.point(end, fill=palette["light"])
    radius = 1 if stage < 3 else 2
    draw.ellipse((centre[0] - radius, centre[1] - radius, centre[0] + radius, centre[1] + radius), fill=palette["base"])
    draw.point(centre, fill=palette["pit"])
    return image, mask


def draw_polyp(form: str, size: str, lean: str, stage: int) -> Image.Image:
    return draw_polyp_pair(form, size, lean, stage)[0]


def create_polyp_assets():
    assets = []
    for form in ("pink", "green"):
        for size in ("base", "detail"):
            anchor = (1, 1) if size == "base" else (6, 6)
            for lean in ("upright", "slight", "strong"):
                pairs = tuple(draw_polyp_pair(form, size, lean, stage) for stage in range(4))
                cell = pairs[0][0].size
                assets.append(Asset(
                    f"pocillopora_{form}_polyp_{lean}_{size}.png",
                    cell,
                    tuple(pair[0] for pair in pairs),
                    anchors=(anchor,) * 4,
                ))
                if form == "green":
                    assets.append(Asset(
                        f"pocillopora_{form}_polyp_{lean}_glow_{size}.png",
                        cell,
                        tuple(pair[1] for pair in pairs),
                        anchors=(anchor,) * 4,
                    ))
    return assets
