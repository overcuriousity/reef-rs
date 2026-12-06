from tools.sprite_art.clownfish_base import draw_base_side
from tools.sprite_art.clownfish_detail import draw_detail_side
from tools.sprite_art.clownfish_palette import FRAME_COUNTS, STAGES
from tools.sprite_art.clownfish_turns import draw_base_turn, draw_detail_turn
from tools.sprite_art.core import Asset


def create_assets():
    assets = []
    for stage in STAGES:
        for animation, count in FRAME_COUNTS.items():
            for size in ("base", "detail"):
                if animation == "turn":
                    drawer = draw_base_turn if size == "base" else draw_detail_turn
                    frames = tuple(drawer(stage, index) for index in range(count))
                else:
                    drawer = draw_base_side if size == "base" else draw_detail_side
                    frames = tuple(drawer(stage, animation, index) for index in range(count))
                assets.append(Asset(
                    f"clownfish_{stage}_{animation}_{size}.png",
                    STAGES[stage][f"{size}_cell"],
                    frames,
                ))
    return assets
