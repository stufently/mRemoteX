"""Tests of parallel_tests.py: a list of programs that is not complete must not pass.

Usage: python3 -I -B scripts/test_parallel_tests.py
"""

import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().parent / "parallel_tests.py"
spec = importlib.util.spec_from_file_location("parallel_tests", SCRIPT)
parallel_tests = importlib.util.module_from_spec(spec)
spec.loader.exec_module(parallel_tests)

GOOD = '#!/bin/sh\necho "test result: ok. 2 passed"\n'
BAD = "#!/bin/sh\nexit 101\n"
FINISHED = {"reason": "build-finished", "success": True}


def run(names, last, program=GOOD):
    """What the script says about programs with these names and this last line of cargo."""
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder, "program")
        path.write_text(program, "utf-8")
        path.chmod(0o755)
        lines = []
        for crate, name in (name.split("/") for name in sorted(names)):
            Path(folder, crate).mkdir(exist_ok=True)
            artifact = {
                "reason": "compiler-artifact",
                "profile": {"test": True},
                "executable": str(path),
                "manifest_path": str(Path(folder, crate, "Cargo.toml")),
                "target": {"name": name},
            }
            lines.append(json.dumps(artifact))
        lines += [json.dumps(line) for line in last]
        command = [sys.executable, "-I", "-B", str(SCRIPT), "--without-servers"]
        text = "\n".join(lines)
        return subprocess.run(command, input=text, capture_output=True, text=True)


class ParallelTests(unittest.TestCase):
    def test_only_a_complete_list_passes(self):
        windows = parallel_tests.ON_WINDOWS
        done = run(windows, [FINISHED])
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn(f"{len(windows)} test programs, {2 * len(windows)} tests passed", done.stdout)
        cases = {
            "cut": (windows, [], GOOD),
            "the build failed": (windows, [{**FINISHED, "success": False}], GOOD),
            "one is missing": (windows - {"mrx-store/master"}, [FINISHED], GOOD),
            "one is new": (windows | {"mrx-store/new"}, [FINISHED], GOOD),
            "a test fails": (windows, [FINISHED], BAD),
        }
        for case, arguments in cases.items():
            self.assertNotEqual(run(*arguments).returncode, 0, case)

    def test_only_programs_that_share_the_servers_wait_for_each_other(self):
        found = {name: () for name in ("mrx-tmux/b", "mrx-ssh/a", "mrx-agent/c", "mrx-ssh/b")}
        with mock.patch.object(parallel_tests, "needs_server", lambda: True):
            work = parallel_tests.queue_of(found, True)
        taken = [work.get_nowait() for _ in range(work.qsize())]
        self.assertEqual(taken, [["mrx-agent/c", "mrx-tmux/b"], ["mrx-ssh/a"], ["mrx-ssh/b"]])


if __name__ == "__main__":
    unittest.main()
