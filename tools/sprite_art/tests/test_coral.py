import unittest

from tools.sprite_art.pocillopora_surfaces import create_surface_assets, create_symbionts


class SurfaceTests(unittest.TestCase):
    def setUp(self):
        self.assets = create_surface_assets()
        self.by_name = {asset.filename: asset for asset in self.assets}

    def test_surface_inventory_and_tip_frames(self):
        self.assertEqual(len(self.assets), 20)
        for form in ("pink", "green"):
            for size, cell in (("base", (8, 8)), ("detail", (32, 32))):
                asset = self.by_name[f"pocillopora_{form}_tip45_{size}.png"]
                self.assertEqual(asset.frame_size, cell)
                self.assertEqual(len(asset.frames), 2)
                self.assertNotEqual(asset.frames[0].tobytes(), asset.frames[1].tobytes())

    def test_only_green_has_glow(self):
        glows = [name for name in self.by_name if "_glow_" in name]
        self.assertEqual(len(glows), 6)
        self.assertTrue(all(name.startswith("pocillopora_green_") for name in glows))

    def test_tissue_has_three_near_host_tones_at_base(self):
        for form in ("pink", "green"):
            asset = self.by_name[f"pocillopora_{form}_tissue_base.png"]
            colours = {pixel[:3] for pixel in asset.frames[0].getdata() if pixel[3]}
            self.assertLessEqual(len(colours), 3)
            self.assertGreaterEqual(len(colours), 2)

    def test_skeleton_and_swatches(self):
        self.assertEqual(self.by_name["pocillopora_skeleton_tile_base.png"].frame_size, (16, 16))
        self.assertEqual(self.by_name["pocillopora_skeleton_tile_detail.png"].frame_size, (64, 64))
        self.assertEqual(len(create_symbionts()), 4)
        self.assertTrue(all(asset.kind == "swatch" for asset in create_symbionts()))


class PolypTests(unittest.TestCase):
    def setUp(self):
        from tools.sprite_art.pocillopora_polyps import create_polyp_assets
        self.assets = create_polyp_assets()
        self.by_name = {asset.filename: asset for asset in self.assets}

    def test_eighteen_polyp_files_have_four_registered_frames(self):
        self.assertEqual(len(self.assets), 18)
        for asset in self.assets:
            self.assertEqual(len(asset.frames), 4)
            self.assertEqual(asset.frame_size, (3, 3) if asset.filename.endswith("_base.png") else (12, 12))
            self.assertIsNotNone(asset.anchors)

    def test_green_masks_are_registered_and_pink_has_none(self):
        for lean in ("upright", "slight", "strong"):
            for size in ("base", "detail"):
                colour = self.by_name[f"pocillopora_green_polyp_{lean}_{size}.png"]
                mask = self.by_name[f"pocillopora_green_polyp_{lean}_glow_{size}.png"]
                for colour_frame, mask_frame in zip(colour.frames, mask.frames):
                    self.assertTrue(all(a == 0 or c == 255 for c, a in zip(colour_frame.getchannel("A").getdata(), mask_frame.getchannel("A").getdata())))
                self.assertNotIn(f"pocillopora_pink_polyp_{lean}_glow_{size}.png", self.by_name)


class XeniaTests(unittest.TestCase):
    def setUp(self):
        from tools.sprite_art.xenia import create_assets
        self.assets = create_assets()
        self.by_name = {asset.filename: asset for asset in self.assets}

    def test_inventory_counts_and_no_glow(self):
        self.assertEqual(len(self.assets), 14)
        self.assertFalse(any("_glow_" in name for name in self.by_name))
        for lean in ("upright", "slight", "strong"):
            for size in ("base", "detail"):
                self.assertEqual(len(self.by_name[f"xenia_cream_pulse_{lean}_{size}.png"].frames), 6)
        self.assertEqual(len(self.by_name["xenia_cream_bud_base.png"].frames), 3)

    def test_anchors_and_stalk_piece_dimensions(self):
        for name, asset in self.by_name.items():
            if "_pulse_" in name or "_bud_" in name:
                anchor = (6, 11) if name.endswith("_base.png") else (24, 47)
                self.assertEqual(set(asset.anchors), {anchor})
        self.assertEqual(self.by_name["xenia_cream_stalk_base_base.png"].frame_size, (6, 4))
        self.assertEqual(self.by_name["xenia_cream_stalk_top_detail.png"].frame_size, (24, 16))


class LightingTests(unittest.TestCase):
    def test_review_multipliers_do_not_change_source(self):
        from PIL import Image
        from tools.sprite_art.review import lighting_variants
        source = Image.new("RGBA", (1, 1), (100, 150, 200, 255))
        blue, moon = lighting_variants(source)
        self.assertEqual(source.getpixel((0, 0)), (100, 150, 200, 255))
        self.assertEqual(blue.getpixel((0, 0)), (42, 102, 200, 255))
        self.assertEqual(moon.getpixel((0, 0)), (10, 22, 56, 255))
        self.assertNotEqual(id(source), id(blue))
