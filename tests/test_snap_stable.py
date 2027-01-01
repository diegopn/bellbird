import hashlib
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

SCRIPT = Path("scripts/publish-snap-stable.sh").resolve()


class StableSnapTests(unittest.TestCase):
    def run_publish(self, *, stable=False, corrupt=False):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = root / "fixture"
            fixture.mkdir()
            filename = "Bellbird-0.6.2-amd64.snap"
            package = b"reviewed snap"
            (fixture / filename).write_bytes(package if not corrupt else b"changed")
            (fixture / "SHA256SUMS.txt").write_text(f"{hashlib.sha256(package).hexdigest()}  {filename}\n")
            (fixture / "old.snap").write_bytes(b"old snap")
            commands = {
                "gh": """if [[ $1 == api ]]; then echo v0.6.2; else cp "$FIXTURE"/Bellbird-*.snap "$FIXTURE/SHA256SUMS.txt" dist/; fi""",
                "sudo": """exit 0""",
                "snap": """if [[ $1 == list ]]; then
  if [[ ${2:-} == bellbird ]]; then printf 'Name Version Rev\nbellbird 0.6.2 2\n'; fi
  exit 0
fi
if [[ $1 == download ]]; then
  for arg in "$@"; do
    case "$arg" in
      --target-directory=*) target=${arg#*=} ;;
      --revision=*) revision=${arg#*=} ;;
    esac
  done
  if [[ ${revision:-} == 2 || $STABLE == true ]]; then
    cp "$FIXTURE"/Bellbird-*.snap "$target/bellbird_2.snap"
  else
    cp "$FIXTURE/old.snap" "$target/bellbird_1.snap"
  fi
fi
""",
                "snapcraft": """echo "$*" >> "$ROOT/uploads"
echo "Revision '2' created for 'bellbird'." """,
            }
            for name, body in commands.items():
                command = root / name
                command.write_text("#!/usr/bin/env bash\nset -euo pipefail\n" + body + "\n")
                command.chmod(0o755)
            (root / "scripts").mkdir()
            (root / "scripts/check-snap-startup.sh").write_text("echo tested >> \"$ROOT/tests-run\"\n")
            env = {
                **os.environ,
                "PATH": str(root) + os.pathsep + os.environ["PATH"],
                "FIXTURE": str(fixture), "ROOT": str(root), "RUNNER_TEMP": str(root),
                "GITHUB_REPOSITORY": "diegopn/bellbird", "STABLE": str(stable).lower(),
            }
            result = subprocess.run(["bash", str(SCRIPT), "v0.6.2", "amd64"], cwd=root, env=env,
                                    text=True, capture_output=True)
            uploads = (root / "uploads").read_text() if (root / "uploads").exists() else ""
            return result, uploads

    def test_rejects_changed_release_before_upload(self):
        result, uploads = self.run_publish(corrupt=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(uploads, "")

    def test_uploads_only_to_stable(self):
        result, uploads = self.run_publish()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("--release=stable", uploads)

    def test_skips_identical_stable_revision(self):
        result, uploads = self.run_publish(stable=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(uploads, "")
