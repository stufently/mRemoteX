//! A double click that shows the sessions of the server first.

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{MouseButton, Pixels, Point, Role};
use mrx_core::SavedTab;
use mrx_store::DoubleClick;

use super::super::line::has_connection;
use super::*;
use crate::double_click::let_time_pass;
use crate::settings;

impl Fixture {
    pub fn show_sessions_first(&self, cx: &mut TestAppContext) {
        self.window(cx, |_, cx| {
            settings::change(cx, |settings| settings.double_click = DoubleClick::Sessions);
        });
    }

    /// Long enough for a window that comes by itself.
    pub fn look_twice(&self, cx: &mut TestAppContext) {
        self.wait(QUESTION_TICK * 2, cx);
        self.frame(cx);
    }

    /// The buttons of the list, as a screen reader names them.
    fn buttons(&self, cx: &mut TestAppContext) -> Vec<(String, Point<Pixels>)> {
        if !self.has("sessions", cx) {
            return Vec::new();
        }
        self.window(cx, |window, _| {
            let list = window.find("sessions").bounds();
            let all = window.find_all_by_role(Role::Button);
            let all = all
                .iter()
                .filter_map(|button| Some((button.label()?.to_owned(), button.bounds().center())));
            all.filter(|(_, at)| list.contains(at)).collect()
        })
    }

    pub fn offered(&self, cx: &mut TestAppContext) -> Vec<String> {
        let labels = self.buttons(cx).into_iter().map(|(label, _)| label);
        // The one of the tab is behind the list.
        labels.filter(|label| label != strings::CLOSE_TAB).collect()
    }

    pub fn pick(&self, label: &str, cx: &mut TestAppContext) {
        let buttons = self.buttons(cx);
        let button = buttons.into_iter().find(|(name, _)| name == label);
        let (_, at) = button.unwrap_or_else(|| panic!("no {label}"));
        self.click_at(at, MouseButton::Left, cx);
    }
}

/// A server with a login command, and a tab that has just logged in to show the sessions there.
pub async fn choosing(cx: &mut TestAppContext) -> (Fixture, NodeId, TcpListener, Wire) {
    let fixture = Fixture::new(cx).await;
    fixture.show_sessions_first(cx);
    let (server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    fixture.set(id, cx, |own| own.login_command = Some("htop".into()));
    fixture.double_click_row("web-01", cx);
    let wire = fixture.wire(0, cx);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    (fixture, id, server, wire)
}

pub fn two() -> Tmux {
    Tmux::new(&[(3, "billing"), (7, "invoices")])
}

/// The same, with the list on the screen.
pub async fn asked(cx: &mut TestAppContext) -> (Fixture, NodeId, TcpListener, Wire) {
    let (fixture, id, server, wire) = choosing(cx).await;
    wire.find(&two(), cx);
    fixture.look_twice(cx);
    assert!(fixture.has_dialog(cx));
    (fixture, id, server, wire)
}

#[gpui_kit::test]
async fn a_double_click_and_enter_show_the_sessions(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.show_sessions_first(cx);
    let (server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    for index in 0..2 {
        match index {
            0 => fixture.double_click_row("web-01", cx),
            _ => {
                fixture.select("web-01", cx);
                fixture.press("enter", cx);
            }
        }
        assert!(has_connection(&server));
        assert_eq!(fixture.tabs(cx), index + 1);
        let wire = fixture.wire(index, cx);
        assert_eq!(fixture.says(index, cx), "Connecting…");
        fixture.event(index, SessionEvent::LoggedIn, cx);
        assert_eq!(fixture.says(index, cx), "Looking for sessions…");
        // The name of a session is any text.
        let tmux = Tmux {
            clients: vec![(4711, 7)],
            ..Tmux::new(&[(3, "bil\u{202e}ling"), (7, "invoices")])
        };
        wire.find(&tmux, cx);
        fixture.look_twice(cx);
        assert!(fixture.texts(cx).contains("Sessions on web-01"));
        let expected = ["bil\u{fffd}ling", "invoices, in use", "New shell", "Cancel"];
        assert_eq!(fixture.offered(cx), expected);
        assert!(!fixture.accessibility_tree(cx).contains('\u{202e}'));
        assert_eq!(fixture.says(index, cx), "Waiting for your answer…");
        // Nothing runs there yet, and for the next start it is a tab of the server.
        assert_eq!(
            (wire.shells.get(), wire.programs(), wire.polls()),
            (0, 0, 0)
        );
        assert!(fixture.saved_tabs(cx).0[index] == SavedTab::Server(id));
        let_time_pass();
        fixture.pick("New shell", cx);
        assert_eq!(wire.shells.get(), 1);
    }
}

#[gpui_kit::test]
async fn a_session_is_shown_over_the_same_connection(cx: &mut TestAppContext) {
    let (fixture, id, server, wire) = asked(cx).await;
    has_connection(&server);
    let_time_pass();
    fixture.pick("billing", cx);
    assert!(!fixture.has_dialog(cx));
    // It can have gone while the list was open.
    assert_eq!((wire.polls(), wire.programs()), (1, 0));
    // The name is another one now, and the session the same.
    wire.find(&Tmux::new(&[(3, "bills"), (8, "billing")]), cx);
    let program = wire.programs.borrow()[0].clone();
    for part in ["attach-session -t $3'", "812", "1798300000", "1798300100"] {
        assert!(program.contains(part), "{part}: {program}");
    }
    fixture.event(0, SessionEvent::Connected, cx);
    assert_eq!(fixture.titles(cx), ["bills"]);
    assert_eq!(wire.sent(), "", "a login command is for a shell");
    let mut session = billing(server.local_addr().unwrap().port());
    session.name = "bills".into();
    let tab = SavedTab::Tmux {
        server: id,
        session,
    };
    assert!(fixture.saved_tabs(cx) == (vec![tab], Some(0)));
    assert!(!has_connection(&server) && !wire.closed.get());
    assert_eq!((wire.shells.get(), fixture.tabs(cx)), (0, 1));
    // From now on it comes back like every tab of a session.
    fixture.lose(0, cx);
    assert!(fixture.says(0, cx).contains("Trying again"));
}

/// The usual way to a session has its question.
#[gpui_kit::test]
async fn a_session_that_can_end_is_asked_about(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = asked(cx).await;
    let_time_pass();
    fixture.pick("billing", cx);
    let ends = Tmux {
        destroy_unattached: "on",
        ..two()
    };
    wire.find(&ends, cx);
    fixture.look_twice(cx);
    assert_eq!(wire.programs(), 0);
    fixture.choose("tmux-agree", cx);
    wire.find(&ends, cx);
    assert_eq!(wire.programs(), 1);
}

#[gpui_kit::test]
async fn an_open_session_is_shown_in_its_tab(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    fixture.open_session(id, billing(port), cx);
    let first = fixture.wire(0, cx);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    first.find(&two(), cx);
    fixture.event(0, SessionEvent::Connected, cx);
    fixture.show_sessions_first(cx);
    fixture.double_click_row("web-01", cx);
    let wire = fixture.wire(1, cx);
    while has_connection(&server) {}
    fixture.event(1, SessionEvent::LoggedIn, cx);
    wire.find(&two(), cx);
    fixture.look_twice(cx);
    assert_eq!(fixture.offered(cx)[..2], ["billing, open", "invoices"]);
    let_time_pass();
    fixture.pick("billing, open", cx);
    assert_eq!((fixture.tabs(cx), fixture.active(cx)), (1, Some(0)));
    assert_eq!(fixture.titles(cx), ["billing"]);
    assert!(wire.closed.get() && !first.closed.get());
    assert_eq!((wire.programs(), wire.polls()), (0, 0));
    assert!(!has_connection(&server) && !fixture.has_dialog(cx));
}
