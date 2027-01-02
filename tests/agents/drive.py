"""Runs an agent in tmux as a person does and compares what its hooks say with what is expected."""

import pathlib
import subprocess
import sys
import time


def tmux(*arguments):
    return subprocess.run(["/usr/bin/tmux", *arguments], capture_output=True, text=True, check=False).stdout.rstrip("\n")


class Pane:
    """An agent in a session of its own, behind a script that waits for it in the background."""

    failed = 0

    def __init__(self, name, command, wrap=True):
        self.name = name
        command = "/lab/wrap " + command if wrap else command
        # tmux would end with the last pane, and a new one in this moment gets "server exited unexpectedly".
        tmux("start-server", ";", "set-option", "-g", "exit-empty", "off")
        self.pane = tmux("new-session", "-d", "-P", "-F", "#{pane_id}", "-s", name, "-x", "130", "-y", "45",
                         "-c", "/home/agent/work", "exec env PATH=/lab:$PATH " + command)
        assert self.pane, name
        self.start = 0

    def log(self):
        """All values of the option after each hook, see the program "tmux" here."""
        file = pathlib.Path("/tmp/seen" + self.pane)
        return file.read_text().splitlines() if file.exists() else []

    @property
    def seen(self):
        return self.log()[self.start:]

    @property
    def last(self):
        return self.log()[-1]

    def states(self):
        """Without values that were there before, and repeats, which only have a new time."""
        log = self.log()
        values = [value for number, value in enumerate(log)
                  if number >= self.start and (number == 0 or log[number - 1] != value)]
        states = [":".join(value.split(":")[3:5]).removesuffix(":none") for value in values]
        return [state for number, state in enumerate(states) if number == 0 or states[number - 1] != state]

    def screen(self):
        lines = tmux("capture-pane", "-p", "-t", self.pane).splitlines()
        return "\n".join([line for line in lines if line.strip()][-25:])

    def shows(self, text, patience=30):
        end = time.time() + patience
        while time.time() < end:
            if text in self.screen():
                time.sleep(0.5)
                return True
            time.sleep(0.1)
        print("NOT SHOWN %s: %r\n%s" % (self.name, text, self.screen()))
        Pane.failed += 1
        return False

    def keys(self, *keys):
        for key in keys:
            if callable(key):
                key()
                continue
            if key.startswith("T:") or key.startswith("/"):
                tmux("send-keys", "-t", self.pane, "-l", key)
                time.sleep(0.7)
                key = "Enter"
            tmux("send-keys", "-t", self.pane, key)
            time.sleep(0.3)

    def step(self, what, keys, expected, patience=15, calm=1.5, passing=None):
        """Sends keys and waits until the states have come and nothing else for a while. The state
        "passing" can be among them or not."""
        self.start = len(self.log())
        self.keys(*keys)
        end = time.time() + patience
        while time.time() < end and self.states()[-1:] != expected[-1:] or not self.is_calm(calm, end):
            time.sleep(0.05)
            if time.time() > end:
                break
        states = [state for state in self.states() if state != passing]
        good = states == expected
        Pane.failed += not good
        print("%-4s %-12s %-34s %s" % ("ok" if good else "FAIL", self.name, what, " ".join(states) or "-"), flush=True)
        if not good:
            print("     expected %s\n%s\n%s" % (" ".join(expected) or "-", "\n".join(self.seen), self.screen()), flush=True)

    def is_calm(self, calm, end):
        count = len(self.seen)
        time.sleep(calm)
        return count == len(self.seen) or time.time() > end

    def process(self):
        return int(self.last.split(":")[5])

    def end(self):
        tmux("kill-session", "-t", "=" + self.name)


def finish():
    print("%d failed" % Pane.failed)
    sys.exit(bool(Pane.failed))
