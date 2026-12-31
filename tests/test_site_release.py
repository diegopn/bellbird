import runpy
import unittest
from unittest.mock import patch

module = runpy.run_path("scripts/sync-site-release.py")
update_config = module["update_config"]
publish_config = module["publish_config"]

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

    def test_publish_uses_a_pull_request(self):
        updated = update_config(CONFIG, "v0.6.1", self.product_id)
        pull = {"number": 12, "head": {"sha": "head", "repo": {"full_name": "diegopn/bellbird-site"}}}
        calls = []

        def api(path, method="GET", payload=None):
            calls.append((path, method, payload))
            if "/pulls?state=" in path:
                return []
            if "/git/ref/heads/main" in path:
                return {"object": {"sha": "main"}}
            if path.endswith("/pulls") and method == "POST":
                return pull
            if path.endswith("/files"):
                return [{"filename": "_config.yml"}]
            if path.endswith("/merge"):
                return {"merged": True}
            if "?ref=head" in path:
                import base64
                return {"content": base64.b64encode(updated.encode()).decode()}
            return {}

        with patch.dict(publish_config.__globals__, {"api": api}):
            publish_config("v0.6.1", CONFIG, updated, {"sha": "old"})
        self.assertTrue(any(path.endswith("/pulls") and method == "POST" for path, method, _ in calls))
        self.assertEqual(calls[-1][2], {"merge_method": "merge", "sha": "head"})
        self.assertFalse(any("?ref=main" in path and method == "PUT" for path, method, _ in calls))
