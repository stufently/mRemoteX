//! When there is nothing to choose, and a tab opens its shell.

use mrx_core::{SavedTab, SessionState};

use super::super::line::has_connection;
use super::super::restoring::folder_with;
use super::choosing::choosing;
use super::*;

impl Fixture {
    /// Whether the connection of the tab waits for a choice. The tests say the rest for it.
    fn chooses(&self, index: usize, cx: &TestAppContext) -> bool {
        self.main.read_with(cx, |main, _| {
            main.tabs.iter().nth(index).unwrap().choosing.is_some()
        })
    }
}

/// As before: no command next to the shell before it is there, and nothing to choose.
#[gpui_kit::test]
async fn the_usual_double_click_opens_a_shell(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.here(None, "web-01", port, cx);
    fixture.double_click_row("web-01", cx);
    assert!(!fixture.chooses(0, cx));
    let wire = fixture.wire(0, cx);
    fixture.event(0, SessionEvent::Connected, cx);
    fixture.look_twice(cx);
    assert!(!fixture.has_dialog(cx));
    assert_eq!((wire.shells.get(), wire.programs()), (0, 0));
    assert_eq!(fixture.state(0, cx), "connected");
}

#[gpui_kit::test]
async fn without_sessions_a_shell_opens_at_once(cx: &mut TestAppContext) {
    let tmux = |stdout: &'static str| {
        move |n: &str| {
            Ok(ExecOutput {
                stdout: stdout.replace('~', n).into(),
                stderr: Vec::new(),
                status: Some(0),
            })
        }
    };
    type Say = Box<dyn Fn(&str) -> Answer>;
    let cases: [(&str, Say); 7] = [
        ("none", Box::new(|n| Ok(Tmux::new(&[]).output(n)))),
        ("no tmux", Box::new(tmux("~BEGIN\n~NOTMUX\n~END\n"))),
        ("old", Box::new(tmux("~BEGIN\n~Vtmux 2.9\n~END\n"))),
        ("garbled", Box::new(tmux("what?"))),
        ("no room", Box::new(|_| Err(ExecError::NoChannel))),
        ("slow", Box::new(|_| Err(ExecError::Timeout))),
        ("too long", Box::new(|_| Err(ExecError::TooLong))),
    ];
    for (what, say) in cases {
        let (fixture, id, server, wire) = choosing(cx).await;
        assert!(has_connection(&server) && fixture.chooses(0, cx));
        let mark = wire.polls.borrow()[0].mark.clone();
        wire.answer(say(&mark), cx);
        assert_eq!((wire.shells.get(), wire.polls()), (1, 0), "{what}");
        assert_eq!(wire.sent(), "", "{what}: nobody reads it yet");
        fixture.event(0, SessionEvent::Connected, cx);
        assert_eq!(wire.sent(), "htop\r", "{what}");
        assert_eq!(fixture.state(0, cx), "connected", "{what}");
        fixture.look_twice(cx);
        assert!(!fixture.has_dialog(cx), "{what}");
        assert!(
            fixture.saved_tabs(cx).0[0] == SavedTab::Server(id),
            "{what}"
        );
        fixture.press("x", cx);
        assert_eq!(wire.sent(), "x", "{what}");
        // It ends like every shell, and Enter opens one without a list.
        let closed = SessionEvent::Closed {
            exit_status: Some(3),
        };
        fixture.event(0, closed, cx);
        assert_eq!(fixture.reasons(cx), [strings::shell_exited(3)], "{what}");
        fixture.press_enter_later(cx);
        assert!(has_connection(&server), "{what}");
        assert!(!fixture.chooses(0, cx), "{what}");
        let line = fixture.attach(0, cx);
        fixture.event(0, SessionEvent::Connected, cx);
        assert_eq!(line.take(), "htop\r", "{what}");
        assert_eq!(fixture.state(0, cx), "connected", "{what}");
    }
}

/// Only the tree asks: not a quick connection, and not a tab of the last time.
#[gpui_kit::test]
async fn other_connections_open_a_shell(cx: &mut TestAppContext) {
    for what in ["quick", "restored"] {
        let (server, port) = silent_server();
        let dir = folder_with(port, |[_, first, _]| SessionState {
            tabs: vec![SavedTab::Server(*first)],
            active: Some(0),
            ..Default::default()
        });
        let fixture = Fixture::with_folder(dir, cx).await;
        fixture.show_sessions_first(cx);
        let index = match what {
            "quick" => {
                fixture.quick("connect", port, cx);
                1
            }
            _ => {
                fixture.press_enter_later(cx);
                0
            }
        };
        assert!(has_connection(&server), "{what}");
        assert!(!fixture.chooses(index, cx), "{what}");
        let wire = fixture.wire(index, cx);
        fixture.event(index, SessionEvent::Connected, cx);
        fixture.look_twice(cx);
        assert!(!fixture.has_dialog(cx), "{what}");
        assert_eq!(fixture.state(index, cx), "connected", "{what}");
        assert_eq!(wire.shells.get(), 0, "{what}");
    }
}
