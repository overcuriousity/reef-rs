import unittest

from PIL import Image


class ComponentTests(unittest.TestCase):
    def test_text_is_binary_and_controls_fit(self):
        from tools.sprite_art.ui_components import button, progress, slider, tabs, text
        from tools.sprite_art.ui_theme import ACTIVE, TEXT
        image = Image.new("RGBA", (240, 160), (0, 0, 0, 255))
        text(image, (4, 4), "DAY 110", 13, TEXT)
        button(image, (4, 28, 100, 52), "DRAG FRAG", "active")
        slider(image, (4, 64, 180, 80), 0.5)
        tabs(image, (4, 92, 220, 116), ("SHOP", "EQUIPMENT"), 0)
        progress(image, (4, 128, 180, 144), 0.25)
        self.assertEqual(set(image.getchannel("A").getdata()), {255})
        self.assertTrue(any(pixel[:3] == ACTIVE[:3] for pixel in image.getdata()))
        self.assertTrue(any(pixel[:3] == TEXT[:3] for pixel in image.getdata()))

    def test_fraction_bounds_are_checked(self):
        from tools.sprite_art.ui_components import progress
        image = Image.new("RGBA", (100, 30))
        for value in (-0.1, 1.1):
            with self.assertRaisesRegex(ValueError, "fraction"):
                progress(image, (0, 0, 90, 12), value)


class ScreenTests(unittest.TestCase):
    def test_sixteen_screens_have_exact_dimensions_and_content(self):
        from tools.sprite_art.ui_screens import render_screen
        for screen_id in range(1, 9):
            for device, size in (("desktop", (1920, 1080)), ("phone", (390, 844))):
                image = render_screen(screen_id, device)
                self.assertEqual(image.size, size)
                self.assertEqual(image.mode, "RGBA")
                self.assertGreater(len(image.getcolors(maxcolors=1000000)), 10)

    def test_invalid_screen_is_rejected(self):
        from tools.sprite_art.ui_screens import render_screen
        with self.assertRaisesRegex(ValueError, "screen_id"):
            render_screen(9, "desktop")
        with self.assertRaisesRegex(ValueError, "device"):
            render_screen(1, "tablet")


class IconTests(unittest.TestCase):
    def test_seven_equipment_icons_at_two_sizes(self):
        from tools.sprite_art.ui_icons import create_icons
        assets = create_icons()
        self.assertEqual(len(assets), 14)
        by_name = {asset.filename: asset for asset in assets}
        for equipment in ("lamp", "heater", "skimmer", "dosers", "feeder", "water_changer", "pumps"):
            for size in (16, 32):
                asset = by_name[f"icon_{equipment}_{size}.png"]
                self.assertEqual(asset.frame_size, (size, size))
                self.assertEqual(asset.frames[0].getchannel("A").getextrema(), (0, 255))
