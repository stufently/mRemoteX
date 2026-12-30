//! The reports of hooks in the answer to a poll.

use mrx_agent::{Reason, Source, Stamp, Status};
use mrx_core::Agent;
use mrx_tmux::poll::PaneFound;

use super::poll::{answer, found, only};
use super::{N, marked};

/// A hook of this process, 4711 with the start 99.
const VALUE: &str = "1:1798300123000000000:claude:blocked:permission:4711:99";
const ASKS: Status = Status::NeedsInput(Some(Reason::Permission));
/// The terminal `/dev/pts/5` as `/proc` has it.
const PTS_5: u32 = 34_821;

/// The line of a pane: its number, its terminal and what runs there.
fn line(pane: u32, terminal: &str, command: &str) -> String {
    format!("~<812~1798300000~$3~1798300100~1~@4~%{pane}~0~{terminal}~{command}~~~~~0~x~1~0~sh~>\n")
        .replace('~', N)
}

fn panes(lines: &str, hooks: &str) -> Vec<PaneFound> {
    let stdout = String::from_utf8(answer(lines, "")).unwrap();
    let time = String::from_utf8(marked("~T")).unwrap();
    let hooks = String::from_utf8(marked(hooks)).unwrap();
    let stdout = stdout.replace(&time, &format!("{hooks}{time}"));
    only(found(stdout.as_bytes(), "")).panes
}

fn seen(lines: &str, hooks: &str) -> Vec<(Option<Agent>, Option<Status>)> {
    let panes = panes(lines, hooks).into_iter();
    let seen = panes.map(|pane| (pane.agent, pane.raw.map(|raw| raw.status)));
    seen.collect()
}

#[test]
fn a_report_counts_only_with_its_process() {
    let pane = line(5, "/dev/pts/5", "bash");
    let raw = panes(&pane, &format!("~A5:{VALUE}:S:{PTS_5}:99\n")).remove(0);
    let raw = raw.raw.unwrap();
    assert_eq!(
        (raw.source, raw.status, raw.maybe),
        (Source::Hook, ASKS, false)
    );
    assert_eq!(raw.stamp, Stamp::new("1798300123000000000"));

    let reported = (Some(Agent::Claude), Some(ASKS));
    for (process, expected) in [
        ("R:34821:99", reported),
        ("D:34821:99", reported),
        ("T:34821:99", reported),
        // A zombie keeps its start.
        ("Z:34821:99", (None, None)),
        ("X:34821:99", (None, None)),
        // Another process with the number, and none.
        ("S:34821:100", (None, None)),
        ("::", (None, None)),
        // Without a terminal, in another pane and on a console.
        ("S:0:99", (None, None)),
        ("S:34822:99", (None, None)),
        ("S:1029:99", (None, None)),
        ("S::99", (None, None)),
        ("S:34821:", (None, None)),
    ] {
        let hook = format!("~A5:{VALUE}:{process}\n");
        assert_eq!(seen(&pane, &hook), [expected], "{process}");
    }
}

/// The lower eight bits of 300 and 44 are the same.
#[test]
fn the_number_of_a_terminal_can_be_long() {
    let hook = format!("~A5:{VALUE}:S:1083436:99\n");
    let agent = |terminal| seen(&line(5, terminal, "bash"), &hook)[0].0;
    assert_eq!(agent("/dev/pts/300"), Some(Agent::Claude));
    for other in ["/dev/pts/44", "/dev/tty300", "/dev/pts/", ""] {
        assert_eq!(agent(other), None, "{other}");
    }
}

/// All panes of a window have an option of the window.
#[test]
fn only_the_pane_of_the_process_has_the_report() {
    let lines = line(5, "/dev/pts/5", "bash") + &line(6, "/dev/pts/6", "claude");
    let hook = |pane| format!("~A{pane}:{VALUE}:S:{PTS_5}:99\n");
    let hooks = hook(5) + &hook(6);
    let reported = (Some(Agent::Claude), Some(ASKS));
    assert_eq!(
        seen(&lines, &hooks),
        [reported, (Some(Agent::Claude), None)]
    );
}

#[test]
fn a_line_that_does_not_fit_spoils_nothing() {
    let pane = line(5, "/dev/pts/5", "bash");
    let version = VALUE.replacen('1', "2", 1);
    for hook in [
        // The pane has gone, or has come after the list of the panes.
        format!("~A6:{VALUE}:S:{PTS_5}:99\n~F6:claude\n"),
        format!("~A5:{version}:S:{PTS_5}:99\n"),
        format!("~A:{VALUE}:S:{PTS_5}:99\n"),
        format!("~A5:{VALUE}\n"),
        "~A\n~F\n~A5\n~F5\n~Fx:claude\n".to_owned(),
    ] {
        assert_eq!(seen(&pane, &hook), [(None, None)], "{hook}");
    }
}

/// OpenCode tells its terminal only idle, working and blocked, so tmux 3.9 does not know its Done
/// and its Error. The plugin does.
#[test]
fn the_plugin_of_opencode_counts_more_than_tmux() {
    let open = Some(Agent::OpenCode);
    let claude = Some(Agent::Claude);
    let (done, idle) = (Status::Done, Status::Idle);
    for (tmux, hook, process, expected) in [
        (
            "opencode",
            "opencode:done",
            "S:34821:99",
            (open, Some(done)),
        ),
        (
            "opencode",
            "opencode:error",
            "S:34821:99",
            (open, Some(Status::Error)),
        ),
        // Its process has ended, is on another terminal or is the one of another agent.
        (
            "opencode",
            "opencode:done",
            "Z:34821:99",
            (open, Some(idle)),
        ),
        (
            "opencode",
            "opencode:done",
            "S:34822:99",
            (open, Some(idle)),
        ),
        (
            "opencode",
            "opencode:gone",
            "S:34821:99",
            (open, Some(idle)),
        ),
        ("opencode", "codex:done", "S:34821:99", (open, Some(idle))),
        // The others tell tmux all that they know.
        (
            "claude-code",
            "claude:done",
            "S:34821:99",
            (claude, Some(idle)),
        ),
        (
            "claude-code",
            "opencode:done",
            "S:34821:99",
            (claude, Some(idle)),
        ),
    ] {
        let pane = line(5, "/dev/pts/5", "node").replace(
            &format!("node{}", N.repeat(4)),
            &format!("node{N}idle{N}{N}{tmux}{N}"),
        );
        let hook = format!("~A5:1:1798300123000000000:{hook}:none:4711:99:{process}\n");
        assert_eq!(seen(&pane, &hook), [expected], "{tmux} {hook}");
    }
}

/// The agent may still end, or a new one is there without a hook.
#[test]
fn an_agent_that_has_ended_has_no_report() {
    let gone = VALUE.replace("blocked:permission", "gone:none");
    let hook = format!("~A5:{gone}:S:{PTS_5}:99\n");
    for (command, agent) in [("claude", Some(Agent::Claude)), ("bash", None)] {
        let pane = line(5, "/dev/pts/5", command);
        assert_eq!(seen(&pane, &hook), [(agent, None)], "{command}");
    }
}
