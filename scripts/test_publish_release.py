"""Tests of publish-release.sh: what it asks of gh for which tag, and when it refuses.

A small repository and a gh that only writes down what it gets: nothing leaves this computer.
Usage: python3 -I -B scripts/test_publish_release.py
"""

import hashlib
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
CI = SCRIPTS.parent / ".github/workflows/ci.yml"
ZIP = b"zip"
SHA256 = hashlib.sha256(ZIP).hexdigest()
# It fails without an answer, as gh does.
GH = r"""#!/bin/bash
echo "$*" >>"$LOG/calls"
case "$*" in
"api --paginate "*"/releases --jq"*) [ -z "$NO_LIST" ] && printf '%s\n' $EXISTING ;;
*"/commits/refs/tags/$TAG --jq"*)
    if grep -q "^release create" "$LOG/calls"; then echo "$AFTER"; else echo "$BEFORE"; fi ;;
"release create"*)
    [ -z "$NO_UPLOAD" ] && sha256sum -c "$4.sha256" >/dev/null && cp notes.md "$LOG/notes" ;;
"release edit"*) ;;
*) exit 1 ;;
esac
"""


class Published:
    """One run for a tag. The commit "old" and the newer "main" are in origin/main, "side" is not."""

    def __init__(self, tag, commit="main", *, says=None, main=True, zip_=ZIP, decoy=False, **env):
        with tempfile.TemporaryDirectory() as folder:
            self.run(Path(folder), tag, commit, says, main, zip_, decoy, env)

    def run(self, folder, tag, commit, says, main, zip_, decoy, env):
        repository, log, tools = (folder / name for name in ("repository", "log", "tools"))
        for path in (repository, log, tools):
            path.mkdir()
        path = f"{tools}:{os.environ['PATH']}"
        plain = {"PATH": path, "HOME": str(folder), "GIT_CONFIG_NOSYSTEM": "1"}

        def git(*arguments):
            names = ("-c", "user.name=t", "-c", "user.email=t@example.com")
            command = ["git", *names, *arguments]
            return subprocess.run(
                command, cwd=repository, env=plain, check=True, capture_output=True, text=True
            ).stdout.strip()

        (repository / "Cargo.toml").write_text('[workspace.package]\nversion = "0.1.0"\n', "utf-8")
        shutil.copytree(SCRIPTS, repository / "scripts")
        if says is not None:
            (repository / "scripts/check-tag.sh").write_text(f"#!/bin/bash\nprintf '{says}'\n", "utf-8")
        git("init", "--quiet", "--initial-branch=main")
        git("commit", "--quiet", "--allow-empty", "--message=old")
        commits = {"old": git("rev-parse", "HEAD")}
        git("commit", "--quiet", "--allow-empty", "--message=main")
        commits["main"] = git("rev-parse", "HEAD")
        git("checkout", "--quiet", "-b", "side")
        git("commit", "--quiet", "--allow-empty", "--message=side")
        commits["side"] = git("rev-parse", "HEAD")
        if main:
            git("update-ref", "refs/remotes/origin/main", commits["main"])
        if decoy:
            git("tag", "origin/main", commits["side"])
        (repository / "mRemoteX-windows-x64.zip").write_bytes(zip_)
        (tools / "gh").write_text(GH, "utf-8")
        (tools / "gh").chmod(0o755)
        self.commit = commits[commit]
        given = {
            "LOG": str(log),
            "TAG": tag,
            "SHA256": SHA256,
            "GITHUB_SHA": self.commit,
            "GITHUB_REPOSITORY": "o/r",
            "EXISTING": "v0.1.0-test.16 v0.0.9",
            "BEFORE": self.commit,
            "AFTER": self.commit,
            "NO_LIST": "",
            "NO_UPLOAD": "",
        }
        done = subprocess.run(
            [repository / "scripts/publish-release.sh"],
            cwd=repository,
            env=plain | given | env,
            capture_output=True,
            text=True,
        )
        self.code, self.errors = done.returncode, done.stdout + done.stderr
        calls, notes = log / "calls", log / "notes"
        calls = calls.read_text("utf-8").splitlines() if calls.exists() else []
        self.changes = [call for call in calls if not call.startswith("api ")]
        self.notes = notes.read_text("utf-8") if notes.exists() else ""


class PublishRelease(unittest.TestCase):
    def test_what_is_published(self):
        test = ("--prerelease", "--latest=false", "Test build, not for daily work.")
        full = ("--prerelease=false", "--latest", "is an SSH terminal with tabs for Windows 10 (1809")
        for tag, commit, (kind, latest, text) in (
            ("v0.1.0-test.17", "side", test),
            ("v0.1.0-test.17", "main", test),
            # There is a v0.1.0-test.16 already.
            ("v0.1.0-test.1", "side", test),
            ("v0.1.0", "main", full),
            ("v0.1.0", "old", full),
        ):
            with self.subTest(tag=tag, commit=commit):
                done = Published(tag, commit)
                name = f"mRemoteX-{tag[1:]}-windows-x64.zip"
                self.assertEqual(done.code, 0, done.errors)
                self.assertEqual(
                    done.changes,
                    [
                        f"release create {tag} {name} {name}.sha256 --repo o/r --verify-tag --draft"
                        f" {kind} --latest=false --title mRemoteX {tag[1:]} --notes-file notes.md",
                        f"release edit {tag} --repo o/r --tag {tag} --verify-tag --draft=false"
                        f" {kind} {latest}",
                    ],
                )
                for part in (text, name, SHA256, done.commit):
                    self.assertIn(part, done.notes)
                self.assertNotRegex(done.notes, r"\{\w+\}")

    def test_what_is_refused(self):
        version = "version=0.1.0\\n"
        for tag, commit, options, why in (
            ("v0.1.0-rc.1", "main", {}, "the tag must be"),
            ("v0.2.0", "main", {}, "the tag must be"),
            ("", "main", {}, "the tag must be"),
            ("v0.1.0-test.16", "main", {}, "exists"),
            ("v0.1.0", "main", {"EXISTING": "v0.1.0-test.16 v0.1.0"}, "exists"),
            ("v0.1.0", "main", {"NO_LIST": "1"}, ""),
            ("v0.1.0", "main", {"BEFORE": "other"}, "moved"),
            ("v0.1.0", "main", {"BEFORE": ""}, "moved"),
            ("v0.1.0", "main", {"zip_": b"another"}, "not the ZIP"),
            ("v0.1.0", "main", {"says": version}, "kind of release"),
            ("v0.1.0", "main", {"says": version + "kind=\\n"}, "kind of release"),
            ("v0.1.0", "main", {"says": version + "kind=beta\\n"}, "kind of release"),
            ("v0.1.0", "main", {"says": "kind=full\\n"}, "not checked"),
            ("v0.1.0", "side", {}, "not in the branch main"),
            ("v0.1.0", "side", {"decoy": True}, "not in the branch main"),
            ("v0.1.0", "main", {"main": False}, "not in the branch main"),
        ):
            with self.subTest(tag=tag, commit=commit, options=options):
                done = Published(tag, commit, **options)
                self.assertNotEqual(done.code, 0)
                self.assertEqual(done.changes, [])
                self.assertIn(why, done.errors)

    def test_what_goes_wrong_during_the_upload_leaves_a_draft(self):
        for options in ({"AFTER": "other"}, {"NO_UPLOAD": "1"}):
            with self.subTest(options=options):
                done = Published("v0.1.0", **options)
                self.assertNotEqual(done.code, 0)
                self.assertEqual([call.split()[1] for call in done.changes], ["create"])
                self.assertIn("delete it before the next try", done.errors)

    def test_the_release_waits_for_every_other_job(self):
        jobs = CI.read_text("utf-8").split("\njobs:\n")[1]
        names = re.findall(r"^  ([\w-]+):$", jobs, re.MULTILINE)
        release = jobs.split("\n  release:\n")[1]
        needs = re.search(r"^    needs: \[(.*)\]$", release, re.MULTILINE)[1].split(", ")
        self.assertEqual(sorted([*needs, "release"]), sorted(names))


if __name__ == "__main__":
    unittest.main()
