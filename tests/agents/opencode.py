"""OpenCode, whose window runs our plugin: what it says, and that it never disturbs the window."""

import os
import pathlib
import shutil
import subprocess
import time

from drive import Pane

PERMISSION, QUESTION = "blocked:permission", "blocked:question"
PLUGIN = pathlib.Path("/home/agent/.config/opencode/plugins/mremotex/tui.ts")
SCRIPT = pathlib.Path("/home/agent/.mremotex/agent-status.sh")
SAYS = "the stub says so"


def opencode():
    turns()
    names()
    two_panes()
    auto()
    broken()


def turns():
    pane = Pane("opencode", "opencode")
    pane.step("start", [], ["idle"], 40)
    pane.step("a turn", ["T:text"], ["working", "done"])
    pane.step("the next turn", ["T:text"], ["working", "done"])
    pane.step("asks", ["T:bash"], ["working", PERMISSION])
    pane.step("yes", ["Enter"], ["working", "done"])
    pane.step("asks", ["T:bash"], ["working", PERMISSION])
    pane.step("Esc", ["Escape"], ["idle"], calm=3)
    pane.step("Esc in a turn", ["C-u", "T:slow", "Escape", "Escape"], ["working", "idle"], calm=3)
    pane.step("a question", ["C-u", "T:ask"], ["working", QUESTION])
    pane.step("its answer", ["Enter"], ["working", "done"])
    pane.step("a question", ["T:ask"], ["working", QUESTION])
    pane.step("Esc", ["Escape"], ["idle"], calm=3)
    # Such a short turn is over before the pause of the plugin.
    pane.step("an error of the server", ["C-u", "T:err"], ["error"], passing="working")
    pane.step("two ask", ["T:both"], ["working", PERMISSION])
    pane.step("yes to the first", ["Enter"], [], calm=3)
    pane.step("yes to the second", ["Enter"], ["working", "done"])
    # Its own turn ends at once and goes on after the sub-agent.
    pane.step("a sub-agent", ["T:agent"], ["working", "done"], 25, calm=6)
    pane.step("a sub-agent asks", ["T:asking"], ["working", PERMISSION], 25)
    pane.step("yes", ["Enter"], ["working", "done"], 25, calm=4)
    pane.step("a job in the background", ["T:bg"], ["working", PERMISSION])
    pane.step("yes", ["Enter"], ["working", "done"], 25, calm=8)
    pane.step("/new", ["/new"], ["idle"])
    leaves(pane)
    pane.end()


def names():
    # The last turn of the old session has ended well, but not now.
    pane = Pane("opencode2", "opencode2 --continue")
    pane.step("the other name, an old session", [], ["idle"], 40)
    # As the removal of our hooks does it. The window notices it itself.
    text = PLUGIN.read_text()
    shutil.rmtree(PLUGIN.parent)
    pane.step("the plugin is removed", [], ["gone"], 20)
    PLUGIN.parent.mkdir()
    PLUGIN.write_text(text)
    pane.step("and comes back", [], ["idle"], 20)
    pane.end()


def two_panes():
    """One server has the sessions of both windows and tells both of all of them."""
    one = Pane("opencode-one", "opencode")
    one.step("start", [], ["idle"], 40)
    other = Pane("opencode-other", "opencode")
    other.step("start", [], ["idle"], 40)
    other.start = len(other.log())
    one.step("asks", ["T:bash"], ["working", PERMISSION])
    check("the other pane is still idle", other.last.split(":")[3] == "idle" and not other.seen)
    other.step("a turn in the other", ["T:text"], ["working", "done"])
    check("the first still asks", one.states()[-1] == PERMISSION)
    one.end()
    other.end()


def auto():
    """It asks and answers itself after some milliseconds."""
    pane = Pane("opencode-auto", "opencode --auto")
    pane.step("start", [], ["idle"], 40)
    pane.step("nobody is asked", ["T:bash"], ["working", "done"])
    process = pane.process()
    os.kill(process, 9)
    pane.step("kill -9", [], [], calm=2)
    check("its process is gone", not os.path.exists("/proc/%d" % process))
    pane.end()


def broken():
    """Whatever happens to the plugin, the window shows the answer and closes."""
    plugin, script = PLUGIN.read_text(), SCRIPT.read_text()
    hangs = "echo $$ >>/tmp/hangs; sleep 1000 & wait\n"
    for what, new_plugin, new_script in [
        ("the script hangs", plugin, hangs),
        ("no script", plugin, None),
        ("a script cut off", plugin, script[:len(script) // 2]),
        ("no shell", plugin.replace('"/bin/sh"', '"/none/sh"'), script),
        ("spawn throws", plugin.replace('"/bin/sh"', "undefined"), script),
        ("other data than known", plugin.replace("ctx.data.job", "ctx.data.other"), script),
        ("another router", plugin.replace("ctx.ui.router", "ctx.ui.other"), script),
        ("another solid-js", plugin.replace("createRoot((", "undefined(("), script),
    ]:
        assert (new_plugin, new_script) != (plugin, script), what
        PLUGIN.write_text(new_plugin)
        SCRIPT.write_text(new_script) if new_script is not None else SCRIPT.unlink()
        pane = Pane("opencode-broken", "opencode")
        pane.shows("Ask anything", 40)
        for _ in range(2):
            pane.keys("T:say")
            check("%s: the answer is shown" % what, pane.shows(SAYS, 10))
            pane.keys("/new")
            time.sleep(1)
        if new_script == hangs:
            check("one script at a time", pathlib.Path("/tmp/hangs").exists() and len(hanging()) <= 1)
            time.sleep(6)
            check("a script that hangs is ended", all(age < 6 for age in hanging()))
        leaves(pane)
        pane.end()
    PLUGIN.write_text(plugin)
    SCRIPT.write_text(script)


def hanging():
    """The ages in seconds of the "sleep" that the scripts have left."""
    ages = subprocess.run(["ps", "-C", "sleep", "-o", "etimes=,args="], capture_output=True, text=True, check=False)
    lines = [line.split() for line in ages.stdout.splitlines()]
    return [int(line[0]) for line in lines if line[-1] == "1000"]


def leaves(pane):
    """The window does not wait for the script, so "gone" may come or not: the process says it."""
    windows = lambda: subprocess.run(["pgrep", "-x", "opencode"], capture_output=True, text=True, check=False).stdout.split()
    pane.keys("/exit")
    end = time.time() + 2
    while windows() and time.time() < end:
        time.sleep(0.05)
    check("%s: the window has closed at once" % pane.name, not windows())


def check(what, good):
    Pane.failed += not good
    print("%-4s %-12s %s" % ("ok" if good else "FAIL", "opencode", what), flush=True)
