"""The buttons of our notifications: the same scripts as in the program, with the real dialogs."""

import pathlib
import subprocess
import time

from drive import Pane, tmux

MADE = pathlib.Path("/tmp/made")
COMMANDS = {
    "claude": "claude --permission-mode default",
    "codex": "codex --no-daemon",
    "qwen": "qwen --approval-mode default",
}
# The digit of "No", and what the hook says of a question.
NO = {"claude": ("4", "blocked:permission"), "codex": ("3", "blocked:maybe"), "qwen": ("4", "blocked:permission")}


def answers(name):
    no, asks = NO[name]
    pane = Pane(name + "-answer", COMMANDS[name])
    if name == "codex":
        pane.shows("need review")
        pane.keys("Down", "Enter")
        pane.step("start", [], [], calm=4)
    else:
        pane.step("start", [], ["idle"], 40)

    def check(what, digit, between, result, states, is_made):
        """A person presses the button after "between"."""
        MADE.unlink(missing_ok=True)
        pane.step("asks", ["C-u", "T:bash"], ["working", asks])
        told = []

        def press():
            command = ["/lab/answer", name, pane.pane, digit]
            with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as program:
                told.append(program.stdout.readline().strip())
                pane.keys(*between)
                time.sleep(1 if between else 0)
                told.append(program.communicate("\n")[0].strip())

        pane.step(what, [press], states, calm=3)
        good = told[1:] == [result] and MADE.exists() == is_made
        Pane.failed += not good
        print("%-4s %-12s %-34s %s, made: %s" % ("ok" if good else "FAIL", pane.name, "", told, MADE.exists()), flush=True)

    check("the button No", no, [], "Sent", ["idle"], False)
    check("the button Yes", "1", [], "Sent", ["working", "done"], True)
    # It looks the same, but it is another one.
    check("another question", "1", ["Escape", "C-u", "T:bash"], "Changed", ["idle", "working", asks], False)
    pane.step("Esc", ["Escape"], ["idle"], calm=3)
    check("somebody scrolls", "1", [lambda: tmux("copy-mode", "-t", pane.pane)], "Changed", [], False)
    tmux("send-keys", "-t", pane.pane, "-X", "cancel")
    pane.end()
