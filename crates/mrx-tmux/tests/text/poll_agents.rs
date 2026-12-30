//! Agents that no hook has reported: by their program and by what tmux 3.9 knows of them.

use mrx_agent::{Raw, Reason, Source, Status};
use mrx_core::Agent;
use mrx_tmux::poll::PaneFound;

use super::N;
use super::poll::{answer, found, only};

/// The pane 5 with "~" between the fields from `pane_dead` to `pane_program_message`. A hook has
/// said that Codex works there.
fn pane(fields: &str) -> PaneFound {
    let line = format!("~<812~1798300000~$3~1798300100~1~@4~%5~{fields}~0~x~1~0~sh~>\n");
    let stdout = String::from_utf8(answer(&line.replace('~', N), "")).unwrap();
    let hook = "A5:1:1798300123000000000:codex:working:none:4711:99:S:34822:99\n";
    let stdout = stdout.replace(&format!("{N}T"), &format!("{N}{hook}{N}T"));
    only(found(stdout.as_bytes(), "")).panes.remove(0)
}

#[test]
fn an_agent_is_known_by_its_program() {
    for (command, agent) in [
        ("claude", Some(Agent::Claude)),
        ("codex", Some(Agent::Codex)),
        ("agy", Some(Agent::Antigravity)),
        ("qwen", Some(Agent::Qwen)),
        ("opencode", Some(Agent::OpenCode)),
        ("opencode2", Some(Agent::OpenCode)),
        // Its server.
        ("opencode.exe", None),
        ("node", None),
        ("claude2", None),
        ("Claude", None),
        ("", None),
    ] {
        let found = pane(&format!("0~/dev/pts/5~{command}~~~~"));
        assert_eq!((found.window, found.pane), (4, 5));
        assert_eq!((found.agent, found.raw), (agent, None), "{command}");
    }
    // tmux keeps the pane, and the name of the program with it.
    assert_eq!(pane("1~/dev/pts/5~claude~done~~claude-code~").agent, None);
}

#[test]
fn an_agent_behind_node_is_known_only_where_the_server_says_so() {
    let nodes = [5, 6].map(|pane| {
        format!(
            "~<812~1798300000~$3~1798300100~1~@4~%{pane}~0~/dev/pts/{pane}~node~~~~~0~x~1~0~sh~>\n"
        )
    });
    let stdout = String::from_utf8(answer(&nodes.concat().replace('~', N), "")).unwrap();
    let stdout = stdout.replace(&format!("{N}T"), &format!("{N}F6:qwen\n{N}T"));
    let panes = only(found(stdout.as_bytes(), "")).panes;
    let agents: Vec<_> = panes.iter().map(|pane| pane.agent).collect();
    assert_eq!(agents, [None, Some(Agent::Qwen)]);
}

#[test]
fn tmux_itself_knows_the_states() {
    let asks = |reason| Status::NeedsInput(reason);
    for (program, agent, status) in [
        ("idle~~claude-code", Agent::Claude, Status::Idle),
        ("working~~codex", Agent::Codex, Status::Working),
        ("done~~qwen-code", Agent::Qwen, Status::Done),
        ("error~~antigravity", Agent::Antigravity, Status::Error),
        ("working~~opencode", Agent::OpenCode, Status::Working),
        (
            "blocked~permission~codex",
            Agent::Codex,
            asks(Some(Reason::Permission)),
        ),
        (
            "blocked~question~codex",
            Agent::Codex,
            asks(Some(Reason::Question)),
        ),
        ("blocked~auth~codex", Agent::Codex, asks(Some(Reason::Auth))),
        // tmux takes any reason.
        ("blocked~zzz~codex", Agent::Codex, asks(None)),
        // Without a name it is the program that runs there.
        ("idle~~", Agent::Claude, Status::Idle),
    ] {
        for message in ["", "approve Bash: \u{202e}ls"] {
            let found = pane(&format!("0~/dev/pts/5~claude~{program}~{message}"));
            let raw = Raw {
                source: Source::Tmux,
                status,
                maybe: false,
                stamp: None,
                message: Some(message.to_owned()).filter(|text| !text.is_empty()),
            };
            assert_eq!(
                (found.agent, found.raw),
                (Some(agent), Some(raw)),
                "{program}"
            );
        }
    }
    let long = pane(&format!("0~/dev/pts/5~claude~idle~~~{}", "щ".repeat(9000)));
    assert_eq!(long.raw.unwrap().message, Some("щ".repeat(300)));
    let message = format!("{:?}", pane("0~/dev/pts/5~claude~idle~~~hunter2"));
    assert!(!message.contains("hunter2"), "{message}");
}

/// The hook of this pane is on `/dev/pts/6`.
#[test]
fn tmux_counts_more_than_a_hook_but_not_behind_a_shell() {
    for (fields, source, agent) in [
        (
            "claude~idle~~claude-code~",
            Some(Source::Tmux),
            Some(Agent::Claude),
        ),
        (
            "bash~done~~claude-code~",
            Some(Source::Hook),
            Some(Agent::Codex),
        ),
        // Some other program, and a state of a later tmux.
        ("vim~working~~vim~", Some(Source::Hook), Some(Agent::Codex)),
        (
            "claude~asleep~~claude-code~",
            Some(Source::Hook),
            Some(Agent::Codex),
        ),
    ] {
        let found = pane(&format!("0~/dev/pts/6~{fields}"));
        let raw = found.raw.map(|raw| raw.source);
        assert_eq!((raw, found.agent), (source, agent), "{fields}");
    }
    let gone = pane("0~/dev/pts/5~zsh~done~~claude-code~");
    assert_eq!((gone.agent, gone.raw), (None, None));
}

/// A shell that waits for its agent. tmux 3.9 may still have the state of the one before.
#[test]
fn an_agent_behind_a_shell_has_the_report_of_tmux() {
    let line = |state| {
        format!("~<812~1798300000~$3~1798300100~1~@4~%5~0~/dev/pts/5~bash~{state}~0~x~1~0~sh~>\n")
    };
    let claude = Some(Agent::Claude);
    for (state, behind, agent, status) in [
        ("~~~", "F5:claude", claude, None),
        (
            "done~~claude-code~",
            "F5:claude",
            claude,
            Some(Status::Done),
        ),
        ("done~~~", "F5:claude", claude, Some(Status::Done)),
        ("done~~codex~", "F5:claude", claude, None),
        ("done~~claude-code~", "F6:claude", None, None),
        ("done~~claude-code~", "F5:vim", None, None),
    ] {
        let stdout = String::from_utf8(answer(&line(state).replace('~', N), "")).unwrap();
        let stdout = stdout.replace(&format!("{N}T"), &format!("{N}{behind}\n{N}T"));
        let pane = only(found(stdout.as_bytes(), "")).panes.remove(0);
        let raw = pane.raw.map(|raw| raw.status);
        assert_eq!((pane.agent, raw), (agent, status), "{state} {behind}");
    }
}

/// A group of sessions and a window that is linked twice give the same line again.
#[test]
fn a_pane_is_there_once_in_each_session() {
    let line = |session, window, pane| {
        format!(
            "~<812~1798300000~${session}~1798300100~1~@{window}~%{pane}~0~/dev/pts/5~claude~~~~~0~x~1~0~sh~>\n"
        )
    };
    let lines = [(3, 4, 5), (3, 6, 7), (3, 4, 5), (8, 4, 5), (8, 6, 7)];
    let lines = lines.map(|(session, window, pane)| line(session, window, pane));
    let stdout = answer(&lines.concat().replace('~', N), "");
    let sessions = found(&stdout, "").sessions;
    assert_eq!(sessions.len(), 2);
    for session in sessions {
        let panes = session.panes.iter().map(|pane| (pane.window, pane.pane));
        assert_eq!(panes.collect::<Vec<_>>(), [(4, 5), (6, 7)]);
        assert_eq!(session.windows, 2);
    }
}
