import argparse
import importlib
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from tools.sprite_art.core import check_assets, export_assets
from tools.sprite_art.review import write_review_sheets, write_tile_preview

GROUP_LOADERS = {
    "clownfish": ("tools.sprite_art.clownfish", "create_assets"),
    "small_animals": ("tools.sprite_art.small_animals", "create_assets"),
    "pocillopora": ("tools.sprite_art.pocillopora", "create_assets"),
    "xenia": ("tools.sprite_art.xenia", "create_assets"),
    "motes": ("tools.sprite_art.motes", "create_assets"),
    "surroundings": ("tools.sprite_art.surroundings", "create_assets"),
    "symbionts": ("tools.sprite_art.pocillopora_surfaces", "create_symbionts"),
    "shop": ("tools.sprite_art.shop", "create_assets"),
}
EXPECTED_COUNTS = {
    "clownfish": 42,
    "small_animals": 7,
    "pocillopora": 38,
    "xenia": 14,
    "motes": 16,
    "surroundings": 10,
    "symbionts": 3,
    "shop": 12,
}


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--group", choices=GROUP_LOADERS)
    parser.add_argument("--review", action="store_true")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    groups = [args.group] if args.group else list(GROUP_LOADERS)
    total = 0
    for group in groups:
        module_name, function_name = GROUP_LOADERS[group]
        module = importlib.import_module(module_name)
        assets = getattr(module, function_name)()
        if len(assets) != EXPECTED_COUNTS[group]:
            raise ValueError(
                f"{group}: expected {EXPECTED_COUNTS[group]} assets, got {len(assets)}"
            )
        output_dir = ROOT / "assets" / ("shop" if group == "shop" else "sprites")
        if args.check:
            check_assets(assets, output_dir)
        else:
            export_assets(assets, output_dir)
        if args.review and not args.check:
            review_dir = ROOT / "docs" / "art" / "review"
            write_review_sheets(assets, review_dir, group)
            for asset in assets:
                repeat = None
                if "_tissue" in asset.filename or "_skeleton_tile" in asset.filename:
                    repeat = (3, 3)
                elif "_stalk" in asset.filename:
                    repeat = (1, 3)
                elif asset.filename.startswith("surroundings_"):
                    repeat = (3, 1)
                if repeat:
                    path = review_dir / asset.filename.replace(".png", "_repeat.png")
                    write_tile_preview(asset, path, repeat)
        print(f"{group}: {len(assets)} PNGs validated")
        total += len(assets)
    print(f"total: {total} PNGs validated")


if __name__ == "__main__":
    main()
