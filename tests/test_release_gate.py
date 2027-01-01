import os
from pathlib import Path
import subprocess
import tempfile
import textwrap
import unittest


class ReleaseGateTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.workflow = Path(".github/workflows/release-packages.yml").read_text()
        version = cls.workflow.split("      - id: version\n", 1)[1]
        cls.script = textwrap.dedent(
            version.split("        run: |\n", 1)[1].split(
                "\n      - name: Prepare repository signing key", 1
            )[0]
        )

    def run_gate(self, **overrides):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            version = overrides.pop("VERSION", "0.6.2")
            (root / "Cargo.toml").write_text(f'[package]\nversion = "{version}"\n')
            (root / "scripts").mkdir()
            (root / "scripts/sync-site-release.py").write_text("pass\n")
            gh = root / "gh"
            gh.write_text("""#!/bin/bash
case "$2" in
  */releases/tags/*)
    case "$MOCK_RELEASE" in
      absent) echo 'HTTP 404' >&2; exit 1 ;;
      error) echo 'HTTP 500' >&2; exit 1 ;;
      *) printf '%s\\n' "$MOCK_RELEASE" ;;
    esac ;;
  */releases/latest) echo "$MOCK_LATEST" ;;
  */git/ref/tags/*)
    if [[ "$MOCK_TAG" == absent ]]; then echo 'HTTP 404' >&2; exit 1; fi
    if [[ "$MOCK_TAG" == error ]]; then echo 'HTTP 500' >&2; exit 1; fi
    echo '{}' ;;
  */commits/*)
    if [[ "$MOCK_TAG" == absent ]]; then echo 'HTTP 404' >&2; exit 1; fi
    if [[ "$MOCK_TAG" == error ]]; then echo 'HTTP 500' >&2; exit 1; fi
    echo "$MOCK_TAG" ;;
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
                "RELEASE_TAG": f"v{version}",
                "PUBLISH": "true",
                "MICROSOFT_ONLY": "false",
                "MICROSOFT_ENABLED": "true",
                "SNAP_TOKEN": "configured",
                "SITE_TOKEN": "configured",
                "STORE_PRODUCT": "9ABCDEFGHIJK",
                "STORE_IDENTITY": "identity",
                "STORE_PUBLISHER": "publisher",
                "STORE_DISPLAY": "display",
                "AZURE_TENANT": "tenant",
                "AZURE_CLIENT": "client",
                "AZURE_SECRET": "secret",
                "SELLER": "seller",
                "MOCK_RELEASE": "absent",
                "MOCK_TAG": "absent",
                "MOCK_LATEST": "v0.6.1",
                **overrides,
            }
            result = subprocess.run(
                ["bash", "-c", self.script], cwd=root, env=env,
                text=True, capture_output=True,
            )
            output = root / "output"
            values = dict(line.split("=", 1) for line in output.read_text().splitlines()) if output.exists() else {}
            return result, values

    def test_push_and_test_build_cannot_publish(self):
        self.assertIn("github.event_name == 'workflow_dispatch' && inputs.publish_release", self.workflow)
        result, values = self.run_gate(PUBLISH="false")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(values["release_tag"], "")
        self.assertEqual(values["publish_release"], "false")
        self.assertEqual(values["publish_snap"], "false")
        self.assertEqual(values["publish_microsoft"], "false")

    def test_store_rollout_waits_for_verified_stable_snap(self):
        for job in ("pages", "flatpark", "microsoft-store"):
            section = self.workflow.split(f"\n  {job}:\n", 1)[1].split("\n  ", 1)[0]
            self.assertIn("snap-stable", section)
        self.assertIn("needs.snap-stable.result == 'success'", self.workflow)
        self.assertIn("needs.version.outputs.microsoft_only == 'true'", self.workflow)

    def test_release_requires_main_matching_tag_and_all_store_credentials(self):
        result, values = self.run_gate()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(values["release_tag"], "v0.6.2")
        self.assertEqual(values["publish_release"], "true")
        self.assertEqual(values["publish_snap"], "true")
        self.assertEqual(values["publish_microsoft"], "true")
        for options in (
            {"GITHUB_REF": "refs/heads/develop"}, {"RELEASE_TAG": ""},
            {"RELEASE_TAG": "v0.6.1"}, {"SNAP_TOKEN": ""}, {"SITE_TOKEN": ""},
            {"AZURE_SECRET": ""}, {"STORE_PRODUCT": "invalid"},
        ):
            with self.subTest(options=options):
                result, _ = self.run_gate(**options)
                self.assertNotEqual(result.returncode, 0)

    def test_release_rejects_published_wrong_commit_and_api_errors(self):
        for options in (
            {"MOCK_RELEASE": '{"draft":false}'},
            {"MOCK_RELEASE": '{"draft":true,"target_commitish":"other"}'},
            {"MOCK_RELEASE": "error"}, {"MOCK_TAG": "other"}, {"MOCK_TAG": "error"},
            {"MOCK_LATEST": "v0.6.2"}, {"MOCK_LATEST": "v0.7.0"},
        ):
            with self.subTest(options=options):
                result, _ = self.run_gate(**options)
                self.assertNotEqual(result.returncode, 0)
        result, values = self.run_gate(
            MOCK_RELEASE='{"draft":true,"target_commitish":"commit"}', MOCK_TAG="commit"
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(values["publish_release"], "true")

    def test_future_release_can_defer_microsoft(self):
        result, values = self.run_gate(
            VERSION="0.6.3", RELEASE_TAG="v0.6.3", MICROSOFT_ENABLED="false", AZURE_SECRET=""
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(values["publish_microsoft"], "false")
        result, _ = self.run_gate(
            VERSION="0.6.3", RELEASE_TAG="v0.6.3", MICROSOFT_ENABLED="true", AZURE_SECRET=""
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("AZURE_AD_APPLICATION_SECRET", result.stdout)

    def test_linux_release_can_proceed_while_microsoft_credentials_are_unavailable(self):
        result, values = self.run_gate(
            MICROSOFT_ENABLED="false", AZURE_TENANT="", AZURE_CLIENT="", AZURE_SECRET="", SELLER=""
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(values["publish_release"], "true")
        self.assertEqual(values["publish_microsoft"], "false")

    def test_microsoft_only_uses_published_tag(self):
        options = {
            "VERSION": "0.6.3", "MICROSOFT_ONLY": "true", "PUBLISH": "false",
            "RELEASE_TAG": "v0.6.3", "GITHUB_REF": "refs/tags/v0.6.3",
            "MOCK_LATEST": "v0.6.3", "MOCK_TAG": "commit",
            "SNAP_TOKEN": "", "SITE_TOKEN": "",
        }
        result, values = self.run_gate(**options)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(values["release_tag"], "")
        self.assertEqual(values["publish_release"], "false")
        self.assertEqual(values["publish_microsoft"], "true")
        for invalid in ({"MOCK_TAG": "other"}, {"MOCK_LATEST": "v0.6.2"}, {"PUBLISH": "true"}):
            with self.subTest(invalid=invalid):
                result, _ = self.run_gate(**{**options, **invalid})
                self.assertNotEqual(result.returncode, 0)


class ReleaseAssetTests(unittest.TestCase):
    def test_package_validation(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            packages = root / "packages"
            packages.mkdir()
            version = "0.6.2"
            for arch in ("amd64", "arm64"):
                for extension in ("deb", "snap"):
                    (packages / f"Bellbird-{version}-{arch}.{extension}").write_bytes(b"package")
            for fedora in (44, 45):
                for arch in ("x86_64", "aarch64"):
                    (packages / f"bellbird-{version}-1.fc{fedora}.{arch}.rpm").write_bytes(b"package")
            for arch in ("x64", "arm64"):
                (packages / f"Bellbird-{version}-windows-{arch}-setup.exe").write_bytes(b"MZinstaller")
            commands = {
                "dpkg-deb": """case "$3" in
  Package) echo bellbird ;;
  Version) echo 0.6.2 ;;
  Architecture) [[ "$2" == *arm64.deb ]] && echo arm64 || echo amd64 ;;
esac""",
                "unsquashfs": """[[ "$2" == *arm64.snap ]] && arch=arm64 || arch=amd64
printf 'name: bellbird\\nversion: 0.6.2\\narchitectures:\\n- %s\\n' "$arch" """,
                "rpm": """name=${@: -1}
[[ "$name" == *x86_64.rpm ]] && arch=x86_64 || arch=aarch64
[[ "$name" == *.fc44.* ]] && fedora=44 || fedora=45
echo -n "bellbird 0.6.2 1.fc$fedora $arch" """,
            }
            for name, script in commands.items():
                command = root / name
                command.write_text("#!/bin/bash\n" + script + "\n")
                command.chmod(0o755)
            env = {**os.environ, "PATH": str(root) + os.pathsep + os.environ["PATH"]}
            command = ["bash", "scripts/check-release-assets.sh", str(packages), version]
            result = subprocess.run(command, env=env, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            (packages / "Bellbird-0.6.2-windows-arm64-setup.exe").write_bytes(b"invalid")
            self.assertNotEqual(subprocess.run(command, env=env, capture_output=True).returncode, 0)
            (packages / "Bellbird-0.6.2-windows-arm64-setup.exe").unlink()
            self.assertNotEqual(subprocess.run(command, env=env, capture_output=True).returncode, 0)
