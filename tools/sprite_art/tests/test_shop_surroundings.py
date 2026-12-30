import unittest

from tools.sprite_art.surroundings import create_assets


class SurroundingsTests(unittest.TestCase):
    def setUp(self):
        self.assets = create_assets()
        self.by_name = {asset.filename: asset for asset in self.assets}

    def test_original_surroundings_have_exact_dimensions(self):
        expected = {
            "lamp": ((120, 30), (480, 120)),
            "rim": ((32, 6), (128, 24)),
            "cabinet": ((120, 240), (480, 960)),
        }
        for name, sizes in expected.items():
            for size, cell in zip(("base", "detail"), sizes):
                self.assertEqual(self.by_name[f"surroundings_{name}_tile_{size}.png"].frame_size, cell)

    def test_horizontal_repeats_have_matching_edge_columns(self):
        for name in ("lamp", "rim", "cabinet"):
            for size in ("base", "detail"):
                frame = self.by_name[f"surroundings_{name}_tile_{size}.png"].frames[0]
                left = [frame.getpixel((0, y)) for y in range(frame.height)]
                right = [frame.getpixel((frame.width - 1, y)) for y in range(frame.height)]
                self.assertEqual(left, right, name)

    def test_stage_two_surroundings_and_mask_registration(self):
        self.assertEqual(len(self.assets), 10)
        for size, cell in (("base", (120, 240)), ("detail", (480, 960))):
            self.assertEqual(self.by_name[f"surroundings_empty_stand_{size}.png"].frame_size, cell)
        for size in ("base", "detail"):
            lamp = self.by_name[f"surroundings_lamp_tile_{size}.png"].frames[0]
            mask = self.by_name[f"surroundings_lamp_lit_mask_{size}.png"].frames[0]
            self.assertEqual(mask.size, lamp.size)
            for lamp_pixel, mask_pixel in zip(lamp.getdata(), mask.getdata()):
                if mask_pixel[3]:
                    self.assertEqual(mask_pixel[:3], (255, 255, 255))
                    self.assertEqual(lamp_pixel[3], 255)


class ShopPortraitTests(unittest.TestCase):
    def test_a_portrait_for_every_coral_sold(self):
        from tools.sprite_art.shop_portraits import create_portraits
        assets = create_portraits()
        self.assertEqual({asset.filename for asset in assets}, {
            "pocillopora_pink_portrait.png", "pocillopora_green_portrait.png", "pocillopora_brown_portrait.png",
            "xenia_cream_portrait.png", "montipora_orange_portrait.png", "montipora_green_portrait.png",
            "montipora_purple_portrait.png",
        })
        for asset in assets:
            self.assertEqual(asset.frame_size, (96, 96))
            self.assertEqual(asset.kind, "shop")
            self.assertEqual(asset.max_colours, 32)
            self.assertEqual(asset.frames[0].getpixel((0, 0))[3], 0)


class ShopPieceTests(unittest.TestCase):
    def test_complete_shop_inventory(self):
        from tools.sprite_art.shop import create_assets
        assets = create_assets()
        self.assertEqual(len(assets), 19)
        by_name = {asset.filename: asset for asset in assets}
        self.assertEqual(by_name["frag_cannot_stand.png"].frame_size, (8, 8))
        self.assertEqual(by_name["pocillopora_origin.png"].frame_size, (96, 48))
        self.assertEqual(by_name["xenia_origin.png"].frame_size, (96, 48))
        for prefix in ("pocillopora_pink", "pocillopora_green", "pocillopora_brown", "xenia_cream"):
            self.assertEqual(by_name[f"{prefix}_frag_base.png"].frame_size, (16, 16))
            self.assertEqual(by_name[f"{prefix}_frag_detail.png"].frame_size, (64, 64))
