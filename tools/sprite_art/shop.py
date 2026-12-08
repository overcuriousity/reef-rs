from tools.sprite_art.shop_frags import create_frags
from tools.sprite_art.shop_origins import create_origins
from tools.sprite_art.shop_portraits import create_portraits


def create_assets():
    assets = create_portraits() + create_frags() + create_origins()
    assert len(assets) == 15
    return assets
