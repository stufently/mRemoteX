//! A session is chosen whose former tab has no connection any more.

use mrx_core::{SavedTab, SessionState};

use super::super::line::has_connection;
use super::super::restoring::folder_with;
use super::again::LONG;
use super::choosing::two;
use super::*;
use crate::double_click::let_time_pass;

/// The tab with this number logs in and shows the list, and the session is chosen there.
fn choose(
    fixture: &Fixture,
    index: usize,
    server: &TcpListener,
    leave: impl FnOnce(&mut TestAppContext),
    cx: &mut TestAppContext,
) -> Wire {
    fixture.show_sessions_first(cx);
    fixture.double_click_row("web-01", cx);
    let wire = fixture.wire(index, cx);
    while has_connection(server) {}
    leave(cx);
    fixture.event(index, SessionEvent::LoggedIn, cx);
    wire.find(&two(), cx);
    fixture.look_twice(cx);
    let_time_pass();
    fixture.pick("billing", cx);
    wire
}

/// Another login could need another code.
fn is_shown_there(fixture: &Fixture, index: usize, wire: &Wire, cx: &mut TestAppContext) {
    assert!(!wire.closed.get());
    assert_eq!(fixture.active(cx), Some(index));
    wire.find(&two(), cx);
    fixture.event(index, SessionEvent::Connected, cx);
    assert_eq!(wire.programs(), 1);
    fixture.press("x", cx);
    assert_eq!(wire.sent(), "x");
}

#[gpui_kit::test]
async fn a_tab_that_is_over_makes_room(cx: &mut TestAppContext) {
    for what in ["detached", "lost"] {
        let (fixture, id, server, first) = shown(cx).await;
        let leave = |cx: &mut TestAppContext| match what {
            "lost" => fixture.lose(0, cx),
            _ => {
                let exit_status = Some(0);
                fixture.event(0, SessionEvent::Exited { exit_status }, cx);
                first.find(&two(), cx);
            }
        };
        let wire = choose(&fixture, 1, &server, leave, cx);
        assert_eq!(fixture.titles(cx), ["billing"], "{what}");
        is_shown_there(&fixture, 0, &wire, cx);
        let session = billing(server.local_addr().unwrap().port());
        let tab = SavedTab::Tmux {
            server: id,
            session,
        };
        assert!(fixture.saved_tabs(cx) == (vec![tab], Some(0)), "{what}");
        fixture.wait(LONG, cx);
        assert!(!has_connection(&server), "{what}");
        assert_eq!(fixture.states(cx), ["connected"], "{what}");
    }
}

/// The tabs of the last time wait for the login of another one.
#[gpui_kit::test]
async fn all_tabs_that_wait_make_room(cx: &mut TestAppContext) {
    let (server, port) = silent_server();
    let dir = folder_with(port, |[_, first, _]| {
        let tab = |session| SavedTab::Tmux {
            server: *first,
            session,
        };
        SessionState {
            tabs: vec![
                tab(billing(port)),
                tab(super::again::invoices(port)),
                tab(billing(port)),
            ],
            active: Some(1),
            ..SessionState::default()
        }
    });
    let fixture = Fixture::with_folder(dir, cx).await;
    assert_eq!(fixture.states(cx), ["waiting", "connecting", "waiting"]);
    fixture.double_click_row("EU", cx);
    let wire = choose(&fixture, 3, &server, |_| (), cx);
    assert_eq!(fixture.titles(cx), ["invoices", "billing"]);
    is_shown_there(&fixture, 1, &wire, cx);
    assert_eq!(fixture.saved_tabs(cx).0.len(), 2);
    // Its turn would have come now.
    fixture.wire(0, cx);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    fixture.wait(LONG, cx);
    assert!(!has_connection(&server));
}

#[gpui_kit::test]
async fn a_tab_that_logs_in_shows_the_session(cx: &mut TestAppContext) {
    let (fixture, _, server, first) = opened(cx).await;
    let wire = choose(&fixture, 1, &server, |_| (), cx);
    assert!(wire.closed.get() && !first.closed.get());
    assert_eq!(fixture.titles(cx), ["billing"]);
    assert_eq!(fixture.states(cx), ["connecting"]);
    assert_eq!(wire.polls(), 0);
    assert!(!has_connection(&server));
}
