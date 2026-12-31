import runpy
import unittest

update_config = runpy.run_path("scripts/sync-site-release.py")["update_config"]

CONFIG = """title: Bellbird
application:
  name: Bellbird
  version: "0.6.0"
  download_url: "https://github.com/diegopn/bellbird/releases/tag/v0.6.0"
  microsoft: "https://apps.microsoft.com/search?query=Bellbird"
other:
  version: "9.9.9"
"""


class SiteReleaseTests(unittest.TestCase):
    product_id = "9ABCDEFGHIJK"

    def test_updates_only_application(self):
        result = update_config(CONFIG, "v0.6.1", self.product_id)
        self.assertIn('  version: "0.6.1"', result)
        self.assertIn('releases/tag/v0.6.1"', result)
        self.assertIn('  version: "9.9.9"', result)
        self.assertIn("https://apps.microsoft.com/store/detail/9ABCDEFGHIJK", result)
        self.assertEqual(update_config(result, "v0.6.1", self.product_id), result)

    def test_rejects_downgrades_and_invalid_configuration(self):
        for tag in ("v0.5.9", "0.6.1", "v0.6.1/other"):
            with self.subTest(tag=tag), self.assertRaises(ValueError):
                update_config(CONFIG, tag, self.product_id)
        with self.assertRaises(ValueError):
            update_config(CONFIG.replace("tag/v0.6.0", "tag/v0.5.0"), "v0.6.1", self.product_id)
        with self.assertRaises(ValueError):
            update_config(CONFIG, "v0.6.1", "invalid")
