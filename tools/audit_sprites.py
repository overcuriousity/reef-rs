from importlib import import_module
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from tools.generate_sprites import EXPECTED_COUNTS, GROUP_LOADERS
from tools.sprite_art.core import check_assets
from tools.sprite_art.ui import check_ui


def main() -> None:
    total = 0
    for group, (module_name, function_name) in GROUP_LOADERS.items():
        assets = getattr(import_module(module_name), function_name)()
        assert len(assets) == EXPECTED_COUNTS[group], group
        output = ROOT / "assets" / ("shop" if group == "shop" else "sprites")
        check_assets(assets, output)
        total += len(assets)
        print(f"{group}: {len(assets)} exact")
    assert total == 142, total
    assert len(list((ROOT / "assets" / "sprites").glob("*.png"))) == 130
    assert len(list((ROOT / "assets" / "shop").glob("*.png"))) == 12
    assert not list((ROOT / "assets" / "sprites").glob("pocillopora_pink_*_glow_*.png"))
    assert not list((ROOT / "assets" / "sprites").glob("xenia_*_glow_*.png"))
    check_ui(ROOT / "docs" / "art" / "ui")
    print("independent audit: 130 sprites + 12 shop + 31 UI PNGs passed")


if __name__ == "__main__":
    main()
