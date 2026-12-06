import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from PIL import Image

from tools.sprite_art.core import Asset, check_assets, export_assets, pixel_map, strip


class AssetTests(unittest.TestCase):
    def asset(self, **changes):
        values = dict(
            filename="probe_adult_idle_base.png",
            frame_size=(2, 2),
            frames=(pixel_map(("o.", ".o"), {"o": (200, 100, 50)}),) * 2,
        )
        values.update(changes)
        return Asset(**values)

    def test_strip_joins_frames_horizontally(self):
        self.assertEqual(strip(self.asset()).size, (4, 2))

    def test_export_and_read_only_check_round_trip(self):
        with TemporaryDirectory() as directory:
            export_assets([self.asset()], Path(directory))
            check_assets([self.asset()], Path(directory))
            with Image.open(Path(directory) / "probe_adult_idle_base.png") as image:
                self.assertEqual(image.size, (4, 2))

    def test_check_detects_changed_pixels(self):
        with TemporaryDirectory() as directory:
            path = Path(directory)
            export_assets([self.asset()], path)
            changed = Image.new("RGBA", (4, 2), (1, 2, 3, 255))
            changed.save(path / "probe_adult_idle_base.png")
            with self.assertRaisesRegex(ValueError, "pixels changed"):
                check_assets([self.asset()], path)

    def test_check_allows_unrelated_families_in_shared_directory(self):
        with TemporaryDirectory() as directory:
            path = Path(directory)
            export_assets([self.asset()], path)
            Image.new("RGBA", (1, 1)).save(path / "other_family_idle_base.png")
            check_assets([self.asset()], path)

    def test_partial_alpha_is_rejected(self):
        frame = Image.new("RGBA", (2, 2), (1, 2, 3, 128))
        with self.assertRaisesRegex(ValueError, "partial alpha"):
            strip(self.asset(frames=(frame,)))

    def test_colour_limit_covers_the_whole_strip(self):
        frames = tuple(
            pixel_map((("o",),), {"o": (index, 0, 0)}) for index in range(17)
        )
        asset = self.asset(frame_size=(1, 1), frames=frames)
        with self.assertRaisesRegex(ValueError, "17 colours"):
            strip(asset)

    def test_swatch_and_shop_names_are_explicit_kinds(self):
        frame = Image.new("RGBA", (1, 1), (10, 20, 30, 255))
        strip(Asset("pocillopora_pink_symbiont_swatch.png", (1, 1), (frame,), kind="swatch"))
        strip(Asset("pocillopora_origin.png", (1, 1), (frame,), kind="shop"))
        strip(Asset("01-no-tank-desktop.png", (1, 1), (frame,), kind="shop"))
        with self.assertRaisesRegex(ValueError, "invalid filename"):
            strip(Asset("pocillopora_origin.png", (1, 1), (frame,)))

    def test_anchor_count_matches_frames(self):
        with self.assertRaisesRegex(ValueError, "anchor count"):
            strip(self.asset(anchors=((1, 1),)))
