"""Tests of check-tag.sh: which tags make a release, and which kind.

Usage: python3 -I -B scripts/test_check_tag.py
"""

import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "check-tag.sh"
CARGO = '[workspace.package]\nversion = "0.1.0"\nrust-version = "1.100"\n\n[workspace.dependencies]\nserde = { version = "=1.0.230" }\n'


def check(*arguments, cargo=CARGO):
    with tempfile.TemporaryDirectory() as folder:
        Path(folder, "Cargo.toml").write_text(cargo, "utf-8")
        command = ["bash", str(SCRIPT), *arguments]
        return subprocess.run(command, cwd=folder, capture_output=True, text=True)


class CheckTag(unittest.TestCase):
    def assert_refused(self, *arguments, **options):
        done = check(*arguments, **options)
        self.assertNotEqual(done.returncode, 0, arguments)
        # The job passes on what is there.
        self.assertEqual(done.stdout, "", arguments)
        self.assertIn("::error::", done.stderr, arguments)

    def test_good_tags(self):
        for tag, kind in (
            ("v0.1.0-test.1", "test"),
            ("v0.1.0-test.17", "test"),
            ("v0.1.0", "full"),
        ):
            done = check(tag)
            self.assertEqual(done.returncode, 0, done.stderr)
            self.assertEqual(done.stdout, f"version={tag[1:]}\nkind={kind}\n")

    def test_other_tags(self):
        for tag in (
            "",
            "0.1.0",
            "v",
            "v0.2.0",
            "v0.1.1-test.1",
            "v0.1",
            "v0.1.0.0",
            "v0x1x0",
            "v0.1.0-rc.1",
            "v0.1.0-test",
            "v0.1.0-test.",
            "v0.1.0-test.0",
            "v0.1.0-test.01",
            "v0.1.0-test.1a",
            "v0.1.0-test.1-rc.1",
            "v0.1.0+1",
            "xv0.1.0",
            "vv0.1.0-test.1",
            "v0.1.0-testx1",
            "v0x1x0-test.1",
            "v0.1.0\nkind=full",
            "v0.1.0-test.1\nkind=full",
        ):
            self.assert_refused(tag)
        self.assert_refused()

    def test_a_version_that_is_not_understood(self):
        for version in ("", 'version = "0.1"\n', 'version = "0.1.0-rc.1"\n', CARGO + CARGO):
            self.assert_refused("v0.1.0", cargo=version)
        for version in ("", "0.1.0-rc.1", "beta0.1.0"):
            self.assert_refused(f"v{version}", cargo=f'version = "{version}"\n')


if __name__ == "__main__":
    unittest.main()
