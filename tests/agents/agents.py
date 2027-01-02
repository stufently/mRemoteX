"""What a person does with each agent, and the states that its hooks have to give."""

import os
import pathlib
import signal
import sys
import time

from answer import COMMANDS, answers
from drive import Pane, finish
from opencode import opencode

PERMISSION, QUESTION, MAYBE = "blocked:permission", "blocked:question", "blocked:maybe"
JOB = "working:background"


def claude():
    pane = Pane("claude", "claude --permission-mode default")
    pane.step("start", [], ["idle"], 40)
    pane.step("a turn", ["T:text"], ["working", "done"])
    pane.step("the next turn", ["T:text"], ["working", "done"])
    pane.step("asks", ["T:bash"], ["working", PERMISSION])
    before = pane.last
    time.sleep(8)
    print("     asked again after a while: %s" % (pane.last != before))
    pane.step("yes", ["Enter"], ["working", "done"])
    pane.step("asks", ["T:bash"], ["working", PERMISSION])
    pane.step("Esc", ["Escape"], ["idle"], calm=3)
    pane.step("Esc in a turn", ["T:slow", "Escape"], ["working", "idle"], calm=3)
    pane.step("a question", ["C-u", "T:ask"], ["working", PERMISSION])
    pane.step("its answer", ["Enter"], ["working", "done"])
    pane.step("an error of the server", ["T:err"], ["working", "error"])
    pane.step("one tool ends, one asks", ["T:two"], ["working", PERMISSION])
    pane.step("yes", ["Enter"], ["working", "done"])
    pane.step("two ask", ["T:both"], ["working", PERMISSION])
    pane.step("yes to the first", ["Enter"], ["working", PERMISSION], calm=8)
    pane.step("yes to the second", ["Enter"], ["working", "done"])
    pane.step("a sub-agent", ["T:agent"], ["working", JOB, "working", "done"], 25, calm=6)
    pane.step("a job in the background", ["T:bg"], ["working", PERMISSION])
    pane.step("yes", ["Enter"], ["working", JOB, "working", "done"], 25, calm=8)
    pane.step("/clear", ["/clear"], ["gone", "idle"])
    pane.step("/exit", ["/exit"], ["gone"])
    pane.end()
    pane = Pane("claude-kill", "claude --permission-mode default")
    pane.step("start", [], ["idle"], 40)
    killed(pane)


def qwen():
    pane = Pane("qwen", "qwen --approval-mode default")
    pane.step("start", [], ["idle"], 40)
    pane.step("a turn", ["T:text"], ["working", "done"])
    pane.step("asks", ["T:bash"], ["working", PERMISSION])
    pane.step("yes", ["Enter"], ["working", "done"])
    pane.step("asks", ["T:bash"], ["working", PERMISSION])
    pane.step("Esc", ["Escape"], ["idle"], calm=3)
    # The words of a stopped turn come back into the line.
    pane.step("Esc in a turn", ["C-u", "T:slow", "Escape"], ["working", "idle"], calm=3)
    pane.step("a question", ["C-u", "T:ask"], ["working", PERMISSION])
    pane.step("its answer", ["Enter"], ["working", "done"])
    # It also says that it waits, a moment before the error or after it.
    pane.step("an error of the server", ["T:err"], ["working", "error"], passing="idle")
    pane.step("one tool ends, one asks", ["T:two"], ["working", PERMISSION])
    pane.step("yes", ["Enter"], ["working", "done"])
    pane.step("two ask", ["T:both"], ["working", PERMISSION])
    # Both run only after the second answer, so nothing has changed.
    pane.step("yes to the first", ["Enter"], [], calm=4)
    pane.step("yes to the second", ["Enter"], ["working", "done"])
    pane.step("a sub-agent asks", ["T:agent"], ["working", PERMISSION])
    pane.step("yes", ["Enter"], ["working", JOB, "done"], 25, calm=8)
    pane.step("/clear", ["/clear"], ["gone", "idle"])
    pane.step("/quit", ["/quit"], ["gone"])
    pane.end()
    pane = Pane("qwen-kill", "qwen --approval-mode default")
    pane.step("start", [], ["idle"], 40)
    killed(pane)


def killed(pane):
    """Nobody can say it then: the option stays, and the poll has to look at the process."""
    process = pane.process()
    os.kill(process, signal.SIGKILL)
    pane.step("kill -9", [], [], calm=2)
    print("     its process is gone: %s" % (not os.path.exists("/proc/%d" % process)))
    pane.end()


def codex():
    pane = Pane("codex-new", "codex --no-daemon")
    pane.shows("Trust this folder?")
    pane.keys("Enter")
    pane.shows("need review")
    pane.keys("Down", "Down", "Enter")
    pane.step("hooks without trust", ["T:text"], [], calm=6)
    pane.end()

    pane = Pane("codex", "codex --no-daemon")
    pane.shows("need review")
    # Only a person can say it, so this presses the keys that a person would.
    pane.keys("Down", "Enter")
    pane.step("start", [], [], calm=4)
    pane.step("a turn", ["T:text"], ["working", "done"])
    pane.step("asks", ["T:bash"], ["working", MAYBE])
    pane.step("yes", ["Enter"], ["working", "done"])
    pane.step("asks", ["T:bash"], ["working", MAYBE])
    pane.step("Esc", ["Escape"], ["idle"], calm=3)
    pane.step("Esc in a turn", ["C-u", "T:slow", "Escape"], ["working", "idle"], calm=3)
    pane.step("a question for later", ["C-u", "T:async"], ["working", "done"])
    pane.step("an error of the server", ["C-u", "T:err"], ["working", "error"], calm=4)
    pane.step("a sub-agent", ["T:agent"], ["working", "done"], calm=8)
    # Only the plan mode has this question.
    pane.keys("BTab")
    pane.step("a question", ["T:ask"], ["working", QUESTION])
    pane.step("its answer", ["Enter"], ["working", "done"])
    pane.step("/quit", ["/quit"], ["gone"])
    pane.end()

    # The process for all windows cannot say which pane it is: rather nothing than a wrong pane.
    pane = Pane("codex-shared", "codex")
    pane.step("a shared process", ["T:text"], [], calm=8)
    print(pane.screen())
    pane.end()

    pane = Pane("codex-kill", "codex --no-daemon")
    pane.step("a turn", ["T:text"], ["working", "done"], 40)
    killed(pane)


def antigravity():
    """Only with -p: its window wants a person to accept the terms of Google."""
    for what, kind, expected in [
        ("a turn", "text", ["idle", "working", "done"]),
        ("a tool", "bash", ["idle", "working", "done"]),
        ("a question", "ask", ["idle", "working", QUESTION, "working", "done"]),
        ("an error of the server", "err", ["idle", "working", "error"]),
        ("a job in the background", "bg", ["idle", "working", JOB, "working", "done"]),
        ("a sub-agent", "agent", ["idle", "working", JOB, "working", "done"]),
    ]:
        pane = Pane("agy-" + kind, "agy -p T:%s" % kind)
        pane.step(what, [], expected, 40, calm=6)
        pane.end()


def others(name):
    """The hook of somebody else in the same file still runs. OpenCode has a file of its own for us."""
    good = pathlib.Path.home().joinpath("other-" + name).exists()
    print("%-4s %-12s the hook of somebody else" % ("ok" if good else "FAIL", name))
    Pane.failed += not good


if __name__ == "__main__":
    for name in sys.argv[1:] or ["claude", "codex", "qwen", "antigravity", "opencode"]:
        globals()[name]()
        if name != "opencode":
            others(name)
        if name in COMMANDS:
            answers(name)
    finish()
