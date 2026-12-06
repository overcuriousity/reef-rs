from tools.sprite_art.xenia_polyps import create_assets as create_polyp_assets
from tools.sprite_art.xenia_surfaces import create_assets as create_surface_assets


def create_assets():
    assets = create_surface_assets() + create_polyp_assets()
    assert len(assets) == 14
    return assets
