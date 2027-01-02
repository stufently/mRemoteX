#!/usr/bin/env python3
"""Runs test programs that cargo has built, several at a time.

Standard input is what `cargo test --no-run --message-format=json` prints. Every test runs, also
the ignored ones. Only the order differs from `cargo test`: that runs one program after the other.

With "--without-servers", for Windows, the ignored ones stay out, and the programs must be those of
ON_WINDOWS. What follows is for every program.
"""

import json
import os
import re
import subprocess
import sys
import threading
import time
from pathlib import Path
from queue import Empty, Queue

# The longest of the others come first, so that nothing long is left for the end. A name that is not
# here is no error, only a little slower.
LONG = (
    "mrx-app/mRemoteX",
    "mrx-store/crash",
    "mrx-store/store",
    "mrx-store/master",
    "mrx-import/mremoteng",
    "mrx-ssh/login_rules",
    "mrx-store/upgrade",
    "mrx-core/import",
)
MOST_AT_A_TIME = 4
# On Windows one next to the window, which has as many threads as there are processors. With two the
# window took 86 s instead of 54, and those of mrx-store 113 s instead of 40.
MOST_ON_WINDOWS = 2
# They start real shells. PowerShell needs more than half a minute for that next to other programs.
ALONE_ON_WINDOWS = "mrx-local/"
# All that can differ there. One that is missing would be no error of cargo: `--test` takes a name that
# any of the crates has.
ON_WINDOWS = {
    "mrx-app/mRemoteX",
    "mrx-import/mrx_import",
    "mrx-import/ssh_config",
    "mrx-local/mrx_local",
    "mrx-local/windows",
    "mrx-local/windows_console",
    "mrx-local/windows_end",
    "mrx-local/windows_leaks",
    "mrx-ssh/exec",
    "mrx-ssh/full_window",
    "mrx-ssh/hostkey",
    "mrx-ssh/login_rules",
    "mrx-ssh/mrx_ssh",
    "mrx-store/disk",
    "mrx-store/dpapi",
    "mrx-store/files",
    "mrx-store/master",
    "mrx-store/master_changes",
    "mrx-store/mrx_store",
    "mrx-store/settings",
    "mrx-store/store",
    "mrx-store/upgrade",
}


def programs(lines):
    """The name of each test program, with its file and the folder of its crate."""
    found, built = {}, False
    for line in lines:
        message = json.loads(line)
        if message["reason"] == "build-finished":
            built = message["success"]
        if message["reason"] != "compiler-artifact" or not message["profile"]["test"]:
            continue
        if message["executable"] is None:
            continue
        crate = Path(message["manifest_path"]).parent
        name = f"{crate.name}/{message['target']['name']}"
        if name in found:
            sys.exit(f"Two test programs are called {name}.")
        found[name] = (message["executable"], crate)
    # The last line of cargo. Without it some programs can be missing.
    if not built:
        sys.exit("The list of the test programs is not complete: the build did not end well.")
    return found


def needs_server(program, crate):
    """Whether it has an ignored test: all that talk to the servers of tests/fixture are."""
    listed = subprocess.run(
        [program, "--ignored", "--list"], cwd=crate, stdout=subprocess.PIPE, check=True
    )
    return b": test\n" in listed.stdout


def queue_of(found, servers):
    """What one worker takes at a time: all programs that need a server, or a single other one.

    Those are the same user on the same servers. They see the processes, the files and the tmux of
    each other, so they run one after the other, in the order of cargo.
    """
    with_server = [name for name in found if servers and needs_server(*found[name])]
    # First by crate. The messages come in the order in which the builds end.
    with_server.sort(key=lambda name: name.split("/"))
    if servers and not with_server:
        sys.exit("No test program needs tests/fixture. Are its tests still ignored?")
    others = [name for name in found if name not in with_server]
    others.sort(key=lambda name: LONG.index(name) if name in LONG else len(LONG))
    work = Queue()
    if with_server:
        print(f"One after the other: {', '.join(with_server)}", flush=True)
        work.put(with_server)
    for name in others:
        work.put([name])
    return work


def main():
    options = sys.argv[1:]
    servers = options[:1] != ["--without-servers"]
    options = ["--include-ignored", *options] if servers else options[1:]
    found = programs(sys.stdin)
    if not servers and found.keys() != ON_WINDOWS:
        wrong = ", ".join(sorted(found.keys() ^ ON_WINDOWS))
        sys.exit(f"Not the test programs of ON_WINDOWS: {wrong}")
    alone = [name for name in found if not servers and name.startswith(ALONE_ON_WINDOWS)]
    work = queue_of({name: found[name] for name in found if name not in alone}, servers)
    start = time.monotonic()
    lock = threading.Lock()
    failed, passed = [], 0

    def run(name):
        nonlocal passed
        program, crate = found[name]
        began = time.monotonic()
        # As cargo does it: in the folder of the crate.
        done = subprocess.run(
            [program, *options],
            cwd=crate,
            env={**os.environ, "CARGO_MANIFEST_DIR": str(crate)},
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            check=False,
        )
        took = time.monotonic() - began
        output = done.stdout.decode(errors="replace")
        result = re.findall(r"^test result: ok\. (\d+) passed", output, re.MULTILINE)
        with lock:
            if done.returncode == 0 and result:
                passed += int(result[-1])
                print(f"ok     {took:6.1f} s  {name}: {result[-1]} passed", flush=True)
            else:
                failed.append(name)
                print(f"{output}\nFAILED {took:6.1f} s  {name}: exit {done.returncode}", flush=True)

    def one_after_the_other(names):
        for name in names:
            try:
                run(name)
            except Exception as error:  # Without this the end would say that all is well.
                with lock:
                    failed.append(name)
                    print(f"FAILED {name}: {error}", flush=True)

    def worker():
        while True:
            try:
                names = work.get_nowait()
            except Empty:
                return
            one_after_the_other(names)

    one_after_the_other(alone)
    # One of them has the servers, or the window.
    most = MOST_AT_A_TIME if servers else MOST_ON_WINDOWS
    count = max(2, min(most, os.cpu_count() or 1))
    workers = [threading.Thread(target=worker) for _ in range(count)]
    for thread in workers:
        thread.start()
    for thread in workers:
        thread.join()
    took = time.monotonic() - start
    print(f"{len(found)} test programs, {passed} tests passed, {took:.0f} s")
    if failed:
        sys.exit(f"FAILED: {', '.join(sorted(failed))}")


if __name__ == "__main__":
    main()
