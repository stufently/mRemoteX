//! A tab with a session of tmux. What others have on the same server is nobody's business: the
//! name of a session or an error can have a password in it.

use mrx_ssh::{ExecError, ExecOutput};
use mrx_tmux::create::CreateProblem;
use mrx_tmux::poll::PollProblem;
use mrx_tmux::watch::Rows;

use super::super::tmux::{Tmux, billing, mark_in};
use super::super::*;
use super::server::Server;
use super::window::{texts, wait_for};
use super::{SECRET, agent_setup, tell};
use crate::main_window::questions::QUESTION_TICK;
use crate::new_session::Filled;
use crate::tmux::{Unknown, key, new_mark, read};

/// The process of the client on the server of the test.
pub const CLIENT: u32 = 4711;

/// What `/bin/sh` answers to this script. The tree shows the names, so the secret is not one of
/// them here.
pub fn answer(script: &str) -> ExecOutput {
    let n = mark_in(script);
    let is_new = script.contains("new-session");
    let of_setup = agent_setup::answer(script);
    let mut output = match script.contains("kill-session") {
        _ if of_setup.is_some() => of_setup.unwrap_or_default(),
        _ if is_new => ExecOutput {
            stdout: format!("{n}BEGIN\n{n}R1\n{n}END\n").into(),
            stderr: format!("{n}R\nbad session name: {SECRET}\n{n}END\n").into(),
            status: Some(0),
        },
        true => ExecOutput {
            stdout: format!("{n}BEGIN\n{n}R0\n{n}END\n").into(),
            stderr: format!("{n}R\n{n}END\n").into(),
            status: Some(0),
        },
        false => {
            // What an agent asks can have a password in it.
            let mut tmux = Tmux::new(&[(3, "billing"), (7, "invoices")])
                .hears(300, ["blocked", "question", SECRET]);
            // So can the option of a hook: any program on the pane can set it.
            let own = format!("A700:1:{SECRET}:claude:working:none:4242:77:S:34821:77");
            tmux.statuses.extend([own, format!("F700:{SECRET}")]);
            tmux.output(&n)
        }
    };
    // What a login shell can write before it.
    output.stdout.splice(0..0, SECRET.bytes());
    output.stderr.splice(0..0, SECRET.bytes());
    output
}

/// The rows under the first server, and the end of a session from there.
pub fn list(fixture: &Fixture, cx: &mut TestAppContext) {
    wait_for("no sessions", fixture, cx, |cx| {
        fixture.has_row("invoices", cx)
    });
    texts("tree", fixture, cx);
    fixture.choose_in_menu("invoices", strings::END_SESSION, cx);
    assert!(texts("ending", fixture, cx).contains("End the session \"invoices\"?"));
    fixture.choose("end-agree", cx);
    wait_for("no end", fixture, cx, |cx| {
        fixture
            .accessibility_tree(cx)
            .contains("invoices\\\" has ended")
    });
    texts("ending", fixture, cx);
    // The next steps count theirs.
    fixture.window(cx, |window, cx| window.clear_notifications(cx));
    let id = fixture.document(cx, |all| all.tree.find("web-01")[0]);
    let sessions = fixture.sessions(cx);
    sessions.read_with(cx, |sessions, _| {
        tell("tree", format!("{:?}", sessions.rows(id)));
    });
    let agents = fixture.agents(cx);
    agents.read_with(cx, |agents, _| {
        let found = agents.of_session(id, &key(&billing(0)));
        assert_eq!(found[0].sign.shown.message.as_deref(), Some(SECRET));
        tell("agents", format!("{found:?} {:?}", agents.waiting()));
    });
}

/// A session that the server refuses. Its name and its folder are on the screen, so only what goes
/// elsewhere counts: nothing here prints the window.
pub fn create(fixture: &Fixture, server: &Server, cx: &mut TestAppContext) {
    let index = fixture.tabs(cx);
    fixture.new_session(SECRET, SECRET, cx);
    fixture.choose("session-create", cx);
    wait_for("no answer", fixture, cx, |cx| {
        fixture.wait(QUESTION_TICK, cx);
        fixture.has("session-problem", cx)
    });
    assert_eq!(server.received(), 1);
    let filled = Filled {
        name: SECRET.into(),
        folder: SECRET.into(),
        run: None,
        problem: Some(CreateProblem::Refused(SECRET.into())),
    };
    tell("creating", format!("{filled:?} {:?}", filled.problem));
    crate::double_click::let_time_pass();
    fixture.press("escape", cx);
    assert_eq!(fixture.tabs(cx), index);
    // The window is still drawn until it has faded away.
    wait_for("the window stays", fixture, cx, |cx| {
        fixture.wait(QUESTION_TICK, cx);
        !fixture.has("session-name", cx)
    });
    texts("creating", fixture, cx);
}

/// Shows a session of the first server until the client is detached.
pub fn run(fixture: &Fixture, server: &Server, cx: &mut TestAppContext) {
    let id = fixture.document(cx, |all| all.tree.find("web-01")[0]);
    let index = fixture.tabs(cx);
    fixture.open_session(id, billing(server.port), cx);
    wait_for("no client", fixture, cx, |cx| {
        fixture.last_line(index, cx).contains("the screen of tmux")
    });
    wait_for("not connected", fixture, cx, |cx| {
        fixture.state(index, cx) == "connected"
    });
    assert_eq!(server.received(), 1);
    let pid = |cx: &mut TestAppContext| {
        fixture
            .main
            .read_with(cx, |main, _| main.tabs.active_tab().unwrap().client_pid())
    };
    assert_eq!(pid(cx), Some(CLIENT));
    tell("tmux", fixture.last_line(index, cx));
    texts("tmux", fixture, cx);
    // This server detaches at any key.
    fixture.press("d", cx);
    wait_for("no end", fixture, cx, |cx| {
        fixture.state(index, cx) == "ended"
    });
    assert_eq!(pid(cx), None);
    tell("tmux", fixture.last_line(index, cx));
    let shown = texts("tmux", fixture, cx);
    assert!(shown.contains("Detached."));

    let mark = new_mark().unwrap();
    let tmux = Tmux {
        title: SECRET.into(),
        ..Tmux::new(&[(7, SECRET)])
    };
    let output = tmux.output(&{
        let script = mrx_tmux::poll::script(&mark);
        mark_in(&String::from_utf8(script.stdin).unwrap())
    });
    let found = read(&mark, Ok(output)).unwrap();
    assert_eq!(found.sessions[0].panes[0].place.name, SECRET);
    tell("tmux", format!("{:?}", found.sessions[0].panes));
    tell("tmux", format!("{found:?} {:?}", found.sessions));
    tell("tree", format!("{:?}", Rows::NoData(found.sessions)));
    let garbled = ExecOutput {
        stdout: SECRET.into(),
        stderr: SECRET.into(),
        status: None,
    };
    let unknown = read(&mark, Ok(garbled)).unwrap_err();
    assert_eq!(unknown, Unknown::Answer(PollProblem::Garbled));
    let lost = Unknown::Command(ExecError::Lost);
    for unknown in [unknown, lost] {
        tell(
            "tmux",
            format!("{unknown:?} {}", strings::no_sessions(unknown)),
        );
    }
}
