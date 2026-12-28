//! A new session, from the window to its client.

use mrx_core::SavedTab;

use super::super::asking::password;
use super::ending::said;
use super::listed::{PAUSE, listed};
use super::*;
use crate::main_window::questions::QUESTION_TICK;

/// What tmux says of the session with the number 3. The status is that of the whole call.
pub fn created(status: u32) -> impl Fn(&str) -> Answer {
    said(
        &format!("~<812~1798300000~$3~1798300100~>\n~R{status}\n"),
        "",
    )
}

impl Fixture {
    /// The window from the menu of the server "web-01", filled in.
    pub fn new_session(&self, name: &str, folder: &str, cx: &mut TestAppContext) {
        self.choose_in_menu("web-01", strings::NEW_SESSION, cx);
        self.replace_text("session-name", name, cx);
        self.replace_text("session-folder", folder, cx);
    }

    /// The tabs for the next start.
    pub fn saved_tabs(&self, cx: &mut TestAppContext) -> (Vec<SavedTab>, Option<usize>) {
        self.document(cx, |document| {
            let session = &document.session;
            (session.tabs.clone(), session.active)
        })
    }
}

impl Wire {
    /// The scripts that would create a session, of those that wait for an answer.
    pub fn creations(&self) -> Vec<String> {
        let polls = self.polls.borrow();
        let scripts = polls.iter().map(|poll| poll.script.clone());
        scripts
            .filter(|script| script.contains("new-session"))
            .collect()
    }

    pub fn say(&self, say: &dyn Fn(&str) -> Answer, cx: &mut TestAppContext) {
        let mark = self
            .polls
            .borrow()
            .front()
            .expect("no command")
            .mark
            .clone();
        self.answer(say(&mark), cx);
        // A window that comes by itself looks first whether somebody types.
        cx.executor().advance_clock(QUESTION_TICK);
        cx.run_until_parked();
    }
}

/// A server, and a tab that has logged in and creates the session "billing" there.
pub async fn creating(cx: &mut TestAppContext) -> (Fixture, NodeId, TcpListener, Wire) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    fixture.new_session("billing", "~/billing", cx);
    fixture.choose("session-create", cx);
    assert!(!fixture.has_dialog(cx));
    let wire = fixture.wire(0, cx);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    assert_eq!(wire.creations().len(), 1);
    (fixture, id, server, wire)
}

#[gpui_kit::test]
async fn a_session_is_created_and_shown(cx: &mut TestAppContext) {
    for (status, is_whole) in [(0, true), (1, false)] {
        let (fixture, id, server, wire) = creating(cx).await;
        assert_eq!(fixture.says(0, cx), "Creating the session…");
        let script = wire.creations().remove(0);
        assert!(script.contains(" -s 'billing' "), "{script}");
        assert!(script.contains("\nd='~/billing'\n"), "{script}");
        assert!(!script.contains("send-keys"), "{script}");
        assert!(fixture.saved_tabs(cx).0.is_empty(), "it can still fail");
        let folders = |cx: &mut TestAppContext| {
            fixture.document(cx, |document| document.session.folders.get(&id).cloned())
        };
        assert_eq!(folders(cx), None);

        // Its number comes from the answer, and the usual way to a session begins.
        wire.say(&created(status), cx);
        assert_eq!(folders(cx), Some(vec!["~/billing".to_owned()]));
        assert_eq!((wire.polls(), wire.creations().len()), (1, 0));
        wire.find(&Tmux::new(&[(0, "other"), (3, "billing")]), cx);
        let program = wire.programs.borrow()[0].clone();
        for part in ["attach-session -t $3'", "812", "1798300000", "1798300100"] {
            assert!(program.contains(part), "{part}: {program}");
        }
        fixture.event(0, SessionEvent::Connected, cx);
        assert_eq!(fixture.titles(cx), ["billing"]);
        let session = billing(server.local_addr().unwrap().port());
        let tab = SavedTab::Tmux {
            server: id,
            session,
        };
        assert!(fixture.saved_tabs(cx) == (vec![tab], Some(0)));
        let text = "The session was created, but the command was not typed.";
        assert_eq!(!fixture.texts(cx).contains(text), is_whole);
    }
}

/// Somebody has just asked for it, so its login does not wait until the tab is on the screen.
#[gpui_kit::test]
async fn its_login_asks_as_one_of_a_person(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    fixture.new_session("billing", "", cx);
    fixture.choose("session-create", cx);
    fixture.wire(0, cx);
    fixture.shell(id, cx);
    let _answer = fixture.login_asks(0, password(false), cx);
    assert!(fixture.has("login-answer", cx));
}

/// The command for an agent is typed as it is in the settings.
#[gpui_kit::test]
async fn an_agent_begins_with_its_command(cx: &mut TestAppContext) {
    for (run, changed, typed) in [
        ("run-claude", None, "claude"),
        ("run-codex", None, "codex"),
        ("run-antigravity", None, "agy"),
        ("run-qwen", None, "qwen"),
        (
            "run-claude",
            Some("claude --continue # it is; fine"),
            "claude --continue # it is; fine",
        ),
    ] {
        let fixture = Fixture::new(cx).await;
        let (_server, port) = silent_server();
        fixture.here(None, "web-01", port, cx);
        let workspace = fixture.workspace(cx).unwrap();
        workspace.update(cx, |workspace, cx| {
            let changed = changed.map(str::to_owned);
            workspace.set_launch(mrx_core::Agent::Claude, changed, cx);
        });
        fixture.new_session("billing", "", cx);
        fixture.click(run, cx);
        fixture.choose("session-create", cx);
        let wire = fixture.wire(0, cx);
        fixture.event(0, SessionEvent::LoggedIn, cx);
        let script = wire.creations().remove(0);
        let keys = format!("send-keys -l -- '{typed}' \\; send-keys Enter");
        assert!(script.contains(&keys), "{run}: {script}");
    }
}

/// tmux ends with its last window there, so the session can go before anybody sees it.
#[gpui_kit::test]
async fn a_tmux_that_ends_too_soon_is_told_before(cx: &mut TestAppContext) {
    for (exit_unattached, warns) in [("on", true), ("off", false), ("", false)] {
        let tmux = Tmux {
            exit_unattached,
            ..Tmux::new(&[(3, "billing")])
        };
        let (fixture, _, _server, wire) = listed(&tmux, cx).await;
        fixture.new_session("billing", "", cx);
        assert_eq!(
            fixture.has("session-warning", cx),
            warns,
            "{exit_unattached}"
        );
        fixture.choose("session-create", cx);
        let new = fixture.wire(1, cx);
        fixture.event(1, SessionEvent::LoggedIn, cx);
        new.say(&created(0), cx);
        new.find(&tmux, cx);
        // Who has read it is not asked again.
        assert_eq!(new.programs(), usize::from(!exit_unattached.is_empty()));
        assert_eq!(fixture.has_dialog(cx), exit_unattached.is_empty());
        fixture.wait(PAUSE, cx);
        assert_eq!((wire.creations().len(), new.creations().len()), (0, 0));
    }
}

/// Nobody could know it before, because no tmux was there yet.
#[gpui_kit::test]
async fn a_session_that_ends_at_once_says_why(cx: &mut TestAppContext) {
    let (fixture, _, server, wire) = creating(cx).await;
    wire.say(&created(0), cx);
    wire.find(&Tmux::new(&[]), cx);
    assert_eq!(wire.programs(), 0);
    let [reason] = &fixture.reasons(cx)[..] else {
        panic!("it is not over");
    };
    assert!(reason.contains("\"billing\" was created, but it has ended at once"));
    assert!(reason.contains("exit-unattached"), "{reason}");
    // The way to another one, with nothing in it.
    fixture.choose("new-session", cx);
    assert_eq!(fixture.value_of("session-name", cx), "");
    assert_eq!(fixture.tabs(cx), 1);
    drop(server);
}
