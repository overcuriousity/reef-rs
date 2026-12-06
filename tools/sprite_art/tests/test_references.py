import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from tools.sprite_art.references import load_manifest


class ReferenceTests(unittest.TestCase):
    def test_every_reference_has_reuse_and_use_metadata(self):
        with TemporaryDirectory() as directory:
            path = Path(directory) / "sources.md"
            path.write_text(
                "| id | species | source_url | creator | licence | accessed | local_file | features_used |\n"
                "|---|---|---|---|---|---|---|---|\n"
                "| poc-1 | pocillopora | https://example.org/poc | A. Diver | CC BY-SA 4.0 | 2026-12-05 | poc.png | corallites and branch tips |\n"
            )
            self.assertEqual(load_manifest(path)[0]["id"], "poc-1")
            path.write_text(path.read_text().replace("CC BY-SA 4.0", ""))
            with self.assertRaisesRegex(ValueError, "licence"):
                load_manifest(path)
