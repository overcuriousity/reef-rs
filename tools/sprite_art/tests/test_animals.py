import unittest

from tools.sprite_art.clownfish_palette import FRAME_COUNTS, STAGES


class PrototypeTests(unittest.TestCase):
    def test_female_and_juvenile_prototypes_fit_and_differ(self):
        from tools.sprite_art.clownfish_base import draw_base_side
        from tools.sprite_art.clownfish_detail import draw_detail_side
        for stage in ("female", "juvenile"):
            base = draw_base_side(stage, "hover", 0)
            detail = draw_detail_side(stage, "hover", 0)
            self.assertEqual(base.size, STAGES[stage]["base_cell"])
            self.assertEqual(detail.size, STAGES[stage]["detail_cell"])
            self.assertEqual(set(base.getchannel("A").getdata()) <= {0, 255}, True)
            self.assertEqual(set(detail.getchannel("A").getdata()) <= {0, 255}, True)
        self.assertNotEqual(
            draw_base_side("female", "hover", 0).tobytes(),
            draw_base_side("juvenile", "hover", 0).tobytes(),
        )


class BaseAnimationTests(unittest.TestCase):
    def test_every_base_animation_has_distinct_required_frames(self):
        from tools.sprite_art.clownfish_base import draw_base_side
        from tools.sprite_art.clownfish_turns import draw_base_turn
        for stage in STAGES:
            for animation, count in FRAME_COUNTS.items():
                if animation == "turn":
                    frames = [draw_base_turn(stage, index) for index in range(count)]
                else:
                    frames = [draw_base_side(stage, animation, index) for index in range(count)]
                self.assertEqual(len(frames), count)
                if count > 1:
                    self.assertGreater(len({frame.tobytes() for frame in frames}), 1)
                for frame in frames:
                    self.assertEqual(frame.size, STAGES[stage]["base_cell"])

    def test_swim_is_not_only_tail_recolouring(self):
        from tools.sprite_art.clownfish_base import draw_base_side
        for stage in STAGES:
            frames = [draw_base_side(stage, "swim", index) for index in range(6)]
            self.assertGreater(len({frame.getchannel("A").tobytes() for frame in frames}), 2)


class DetailAnimationTests(unittest.TestCase):
    def test_every_detail_animation_matches_required_geometry(self):
        from tools.sprite_art.clownfish_detail import draw_detail_side
        from tools.sprite_art.clownfish_turns import draw_detail_turn
        for stage in STAGES:
            for animation, count in FRAME_COUNTS.items():
                frames = ([draw_detail_turn(stage, index) for index in range(count)]
                          if animation == "turn" else
                          [draw_detail_side(stage, animation, index) for index in range(count)])
                self.assertTrue(all(frame.size == STAGES[stage]["detail_cell"] for frame in frames))
                colours = {pixel[:3] for frame in frames for pixel in frame.getdata() if pixel[3]}
                self.assertLessEqual(len(colours), 16)

    def test_detail_turn_has_three_distinct_views(self):
        from tools.sprite_art.clownfish_turns import draw_detail_turn
        for stage in STAGES:
            views = [draw_detail_turn(stage, view) for view in range(3)]
            self.assertEqual(len({view.tobytes() for view in views}), 3)


class ClownfishInventoryTests(unittest.TestCase):
    def test_exact_inventory(self):
        from tools.sprite_art.clownfish import create_assets
        assets = create_assets()
        self.assertEqual(len(assets), 42)
        names = {asset.filename for asset in assets}
        self.assertEqual(len(names), 42)
        for stage in STAGES:
            for animation in FRAME_COUNTS:
                for size in ("base", "detail"):
                    self.assertIn(f"clownfish_{stage}_{animation}_{size}.png", names)


class SmallAnimalTests(unittest.TestCase):
    def test_inventory_and_hop_poses(self):
        from tools.sprite_art.small_animals import create_assets
        assets = create_assets()
        self.assertEqual(len(assets), 7)
        copepod = next(asset for asset in assets if asset.filename == "copepod_adult_hop_detail.png")
        self.assertEqual(copepod.frame_size, (6, 5))
        self.assertEqual(len(copepod.frames), 2)
        self.assertNotEqual(copepod.frames[0].tobytes(), copepod.frames[1].tobytes())
        self.assertFalse(any(asset.filename == "copepod_adult_hop_base.png" for asset in assets))

    def test_trochus_states_are_distinct(self):
        from tools.sprite_art.small_animals import create_assets
        assets = create_assets()
        for size in ("base", "detail"):
            withdrawn = next(asset for asset in assets if asset.filename == f"trochus_adult_withdrawn_{size}.png")
            empty = next(asset for asset in assets if asset.filename == f"trochus_adult_empty_{size}.png")
            self.assertNotEqual(withdrawn.frames[0].tobytes(), empty.frames[0].tobytes())
