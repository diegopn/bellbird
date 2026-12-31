import os
from pathlib import Path
import subprocess
import tempfile
import textwrap
import unittest


class ReleaseGateTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        workflow = Path(".github/workflows/release-packages.yml").read_text()
        version = workflow.split("      - id: version\n", 1)[1]
        cls.script = textwrap.dedent(
            version.split("        run: |\n", 1)[1].split(
                "\n      - name: Prepare repository signing key", 1
            )[0]
        )

    def run_gate(self, **overrides):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "Cargo.toml").write_text('[package]\nversion = "0.6.1"\n')
            (root / "scripts").mkdir()
            (root / "scripts/sync-site-release.py").write_text("pass\n")
            gh = root / "gh"
            gh.write_text("""#!/bin/bash
case "$2" in
  */releases/tags/*) echo 'HTTP 404' >&2; exit 1 ;;
  */releases/latest) echo "$MOCK_LATEST" ;;
  */commits/*) echo "$MOCK_COMMIT" ;;
  *) exit 1 ;;
esac
""")
            gh.chmod(0o755)
            env = {
                **os.environ,
                "PATH": str(root) + os.pathsep + os.environ["PATH"],
                "GITHUB_OUTPUT": str(root / "output"),
                "GITHUB_REPOSITORY": "diegopn/bellbird",
                "GITHUB_REF": "refs/heads/main",
                "GITHUB_SHA": "commit",
                "RELEASE_TAG": "",
                "AUTO_RELEASE": "true",
                "PUBLISH": "false",
                "MICROSOFT_ONLY": "false",
                "MICROSOFT_ENABLED": "false",
                "SNAP_TOKEN": "configured",
                "SITE_TOKEN": "configured",
                "STORE_PRODUCT": "9ABCDEFGHIJK",
                "STORE_IDENTITY": "identity",
                "STORE_PUBLISHER": "publisher",
                "STORE_DISPLAY": "display",
                "AZURE_TENANT": "",
                "AZURE_CLIENT": "",
                "AZURE_SECRET": "",
                "SELLER": "",
                "MOCK_LATEST": "v0.6.0",
                "MOCK_COMMIT": "commit",
                **overrides,
            }
            result = subprocess.run(
                ["bash", "-c", self.script], cwd=root, env=env,
                text=True, capture_output=True,
            )
            output = root / "output"
            values = dict(line.split("=", 1) for line in output.read_text().splitlines()) if output.exists() else {}
            return result, values

    def test_release_without_microsoft_credentials(self):
        result, values = self.run_gate()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(values["publish_release"], "true")
        self.assertEqual(values["publish_snap"], "true")
        self.assertEqual(values["publish_microsoft"], "false")

    def test_enabled_microsoft_requires_credentials(self):
        result, _ = self.run_gate(MICROSOFT_ENABLED="true")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("AZURE_AD_APPLICATION_SECRET", result.stdout)

    def test_microsoft_only_uses_published_tag(self):
        options = {
            "MICROSOFT_ONLY": "true", "AUTO_RELEASE": "false",
            "RELEASE_TAG": "v0.6.1", "GITHUB_REF": "refs/tags/v0.6.1",
            "MOCK_LATEST": "v0.6.1", "AZURE_TENANT": "tenant",
            "AZURE_CLIENT": "client", "AZURE_SECRET": "secret", "SELLER": "seller",
            "SNAP_TOKEN": "", "SITE_TOKEN": "",
        }
        result, values = self.run_gate(**options)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(values["release_tag"], "")
        self.assertEqual(values["publish_release"], "false")
        self.assertEqual(values["publish_microsoft"], "true")
        for invalid in ({"MOCK_COMMIT": "other"}, {"MOCK_LATEST": "v0.6.0"}):
            with self.subTest(invalid=invalid):
                result, _ = self.run_gate(**{**options, **invalid})
                self.assertNotEqual(result.returncode, 0)
