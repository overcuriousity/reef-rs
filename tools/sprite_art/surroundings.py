from tools.sprite_art.core import Asset
from tools.sprite_art.surroundings_base import base_drawers
from tools.sprite_art.surroundings_detail import detail_drawers


def create_assets():
    assets = []
    for name in ("lamp", "rim", "cabinet"):
        for size, drawers in (("base", base_drawers), ("detail", detail_drawers)):
            frame = drawers[name]()
            assets.append(Asset(f"surroundings_{name}_tile_{size}.png", frame.size, (frame,)))
    for size, drawers in (("base", base_drawers), ("detail", detail_drawers)):
        mask = drawers["lamp_mask"]()
        stand = drawers["empty_stand"]()
        assets.append(Asset(f"surroundings_lamp_lit_mask_{size}.png", mask.size, (mask,)))
        assets.append(Asset(f"surroundings_empty_stand_{size}.png", stand.size, (stand,)))
    return assets
