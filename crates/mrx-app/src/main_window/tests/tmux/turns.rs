//! Tabs that connect by themselves wait for each other.

use super::super::super::closing::CLOSE_LIMIT;
use super::super::asking::password;
use super::super::files::folder;
use super::super::line::has_connection;
use super::again::{LONG, SECOND, invoices};
use super::own::forget_connection;
use super::*;
use crate::double_click::let_time_pass;
use crate::saver::ExtraInfo;
use crate::settings::{self, Kind};

pub const TURN: &str = "Waiting for another login. Connection lost.";
const STOPPED: &str = "Not connected: another login to this server has failed.";

/// Two tabs of the first server and one of the second, all of them lost.
pub async fn lost(cx: &mut TestAppContext) -> (Fixture, [TcpListener; 2]) {
    let fixture = Fixture::new(cx).await;
    let servers = ["web-01", "web-02"].map(|name| {
        let (server, port) = silent_server();
        let id = fixture.here(None, name, port, cx);
        fixture.open_session(id, billing(port), cx);
        if name == "web-01" {
            fixture.open_session(id, invoices(port), cx);
        }
        server
    });
    // The first one a moment before the others.
    let moment = SECOND / 10;
    fixture.lose(0, cx);
    fixture.wait(moment, cx);
    fixture.lose(1, cx);
    fixture.lose(2, cx);
    for _ in 0..2 {
        servers.iter().for_each(forget_connection);
    }
    fixture.wait(SECOND - moment, cx);
    fixture.wait(moment, cx);
    assert_eq!(fixture.states(cx), ["connecting", "ended", "connecting"]);
    assert_eq!(fixture.says(1, cx), TURN);
    (fixture, servers)
}

#[gpui_kit::test]
async fn a_failed_login_stops_the_tabs_of_its_server(cx: &mut TestAppContext) {
    let errors: [fn() -> SshError; 3] = [
        || SshError::AuthFailed,
        || SshError::LoginCancelled,
        || SshError::HostKeyRejected,
    ];
    for error in errors {
        let (fixture, [first, _second]) = lost(cx).await;
        assert!(has_connection(&first));
        fixture.event(0, SessionEvent::Failed(error()), cx);
        assert_eq!(fixture.says(1, cx), STOPPED);
        fixture.event(2, SessionEvent::Failed(SshError::ConnectionLost), cx);
        fixture.wait(LONG, cx);
        assert_eq!(fixture.states(cx), ["ended", "ended", "connecting"]);
        assert!(!has_connection(&first));
        assert_eq!(fixture.reasons(cx)[1], STOPPED);
        fixture.update(cx, |main, window, cx| main.select_tab(1, window, cx));
        fixture.press_enter_later(cx);
        assert_eq!(fixture.state(1, cx), "connecting", "a person may");
    }
}

#[gpui_kit::test]
async fn an_open_question_holds_the_others(cx: &mut TestAppContext) {
    for what in ["answered", "answered and lost", "cancelled"] {
        let (fixture, [first, _second]) = lost(cx).await;
        assert!(has_connection(&first));
        fixture.update(cx, |main, window, cx| main.select_tab(0, window, cx));
        let _answer = fixture.login_asks(0, password(false), cx);
        fixture.wait(LONG, cx);
        let is_answered = what != "cancelled";
        assert_eq!(fixture.state(1, cx), "ended");
        assert!(!has_connection(&first));
        if is_answered {
            let_time_pass();
            fixture.type_into("login-answer", "s3cret", cx);
            fixture.choose("login-submit", cx);
            if what == "answered" {
                fixture.wire(0, cx);
                fixture.event(0, SessionEvent::LoggedIn, cx);
            } else {
                fixture.lose(0, cx);
                let says = fixture.says(0, cx);
                assert!(says.contains("Trying again in"), "{says}");
            }
            assert_eq!(fixture.state(1, cx), "connecting");
        } else {
            let_time_pass();
            fixture.press("escape", cx);
            assert!(!fixture.has_dialog(cx));
            // The word of the loss can be quicker than the one of the user.
            fixture.lose(0, cx);
            fixture.wait(LONG, cx);
            assert_eq!(fixture.states(cx)[..2], ["ended", "ended"], "{what}");
        }
        assert_eq!(has_connection(&first), is_answered, "{what}");
    }
}

#[gpui_kit::test]
async fn a_tab_closed_during_its_login_makes_room(cx: &mut TestAppContext) {
    let (fixture, _servers) = lost(cx).await;
    fixture.close_tab(0, cx);
    assert_eq!(fixture.states(cx), ["connecting", "connecting"]);
}

/// It has the same account, so with a wrong password both would fail.
#[gpui_kit::test]
async fn a_quick_connection_takes_its_turn(cx: &mut TestAppContext) {
    let (fixture, _, server, _wire) = opened(cx).await;
    let port = server.local_addr().unwrap().port();
    fixture.quick("connect", port, cx);
    (0..2).for_each(|_| forget_connection(&server));
    fixture.lose(0, cx);
    fixture.wait(LONG, cx);
    assert_eq!(fixture.states(cx), ["ended", "connecting"]);
    assert_eq!(fixture.says(0, cx), TURN);
    assert!(!has_connection(&server));
    fixture.wire(1, cx);
    fixture.event(1, SessionEvent::Connected, cx);
    assert_eq!(fixture.states(cx), ["connecting", "connected"]);
}

/// All pauses are over at once.
#[gpui_kit::test]
async fn after_a_sleep_only_four_connect(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let servers = [0; 6].map(|_| {
        let (server, port) = silent_server();
        let id = fixture.here(None, "web", port, cx);
        fixture.open_session(id, billing(port), cx);
        server
    });
    let connecting = |cx: &TestAppContext| {
        let states = fixture.states(cx);
        (0..6)
            .filter(|index| states[*index] == "connecting")
            .collect::<Vec<_>>()
    };
    (0..6).for_each(|index| fixture.lose(index, cx));
    servers.iter().for_each(forget_connection);
    fixture.wait(LONG, cx);
    let first = connecting(cx);
    assert_eq!(first.len(), 4);
    fixture.wire(first[0], cx);
    fixture.event(first[0], SessionEvent::LoggedIn, cx);
    assert_eq!(connecting(cx).len(), 5);
    let used = servers.iter().filter(|server| has_connection(server));
    assert_eq!(used.count(), 5);
}

#[gpui_kit::test]
async fn dialogs_of_the_program_hold_nothing(cx: &mut TestAppContext) {
    for what in ["master password", "closing"] {
        let (fixture, jobs, _news) = Fixture::with_jobs(folder(), cx).await;
        let (_server, port) = silent_server();
        let id = fixture.here(None, "web-09", port, cx);
        fixture.open_session(id, billing(port), cx);
        while let Some(job) = jobs.next() {
            job.send(Ok(())).unwrap();
            fixture.wait(SECOND, cx);
        }
        let mut waits = None;
        if what == "master password" {
            let workspace = fixture.workspace(cx).unwrap();
            fixture.window(cx, |window, cx| {
                settings::open_master(Kind::TurnOn, workspace, window, cx)
            });
            let extra = jobs.extra_files().unwrap();
            extra.send(Ok(ExtraInfo::default())).unwrap();
            cx.run_until_parked();
            fixture.agree(cx);
            for field in ["master-new", "master-again"] {
                fixture.type_into(field, "another long password", cx);
            }
            fixture.press("enter", cx);
            waits = Some(jobs.master().expect("no change"));
        } else {
            fixture.add_server("unsaved", cx);
            assert!(!fixture.close(cx));
        }
        fixture.lose(0, cx);
        assert_eq!(fixture.state(0, cx), "ended");
        fixture.wait(CLOSE_LIMIT + SECOND, cx);
        assert_eq!(fixture.state(0, cx), "connecting", "{what}");
        assert!(fixture.has_dialog(cx), "{what}");
        drop(waits);
    }
}
