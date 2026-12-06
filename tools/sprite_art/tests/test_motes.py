import unittest

from tools.sprite_art.motes import create_assets


class MoteTests(unittest.TestCase):
    def test_sixteen_motes_fit_their_scale_and_are_opaque(self):
        assets = create_assets()
        self.assertEqual(len(assets), 16)
        for asset in assets:
            self.assertEqual(len(asset.frames), 1)
            frame = asset.frames[0]
            limit = 3 if asset.filename.endswith("_base.png") else 10
            self.assertLessEqual(max(frame.size), limit)
            self.assertEqual(set(frame.getchannel("A").getdata()) <= {0, 255}, True)
        for kind in ("snow", "cell"):
            for index in range(1, 5):
                self.assertTrue(any(asset.filename.startswith(f"mote_{kind}{index}_") for asset in assets))
