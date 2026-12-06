from tools.sprite_art.pocillopora_polyps import create_polyp_assets
from tools.sprite_art.pocillopora_surfaces import create_surface_assets


def create_assets():
    assets = create_surface_assets() + create_polyp_assets()
    assert len(assets) == 38
    return assets
