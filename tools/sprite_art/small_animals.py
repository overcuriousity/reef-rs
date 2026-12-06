from tools.sprite_art.core import Asset
from tools.sprite_art.small_animals_base import draw_base_trochus
from tools.sprite_art.small_animals_detail import copepod_frames, draw_detail_trochus


def create_assets():
    assets = []
    for size, cell, drawer in (
        ("base", (28, 24), draw_base_trochus),
        ("detail", (112, 96), draw_detail_trochus),
    ):
        for mode, count in (("crawl", 4), ("withdrawn", 1), ("empty", 1)):
            assets.append(Asset(
                f"trochus_adult_{mode}_{size}.png",
                cell,
                tuple(drawer(mode, index) for index in range(count)),
            ))
    assets.append(Asset("copepod_adult_hop_detail.png", (6, 5), copepod_frames()))
    return assets
