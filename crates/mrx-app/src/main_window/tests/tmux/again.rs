//! A tab whose connection is lost comes back by itself.

use super::super::line::has_connection;
use super::*;

pub const SECOND: Duration = Duration::from_secs(1);
/// Longer than each of the first three pauses. The connections are real and give up after 15 real
/// seconds, and a busy computer needs almost half a second for each one of these.
pub const LONG: Duration = Duration::from_secs(6);

pub fn invoices(port: u16) -> SavedSession {
    SavedSession {
        id: 7,
        name: "invoices".into(),
        ..billing(port)
    }
}

impl Fixture {
    pub fn lose(&self, index: usize, cx: &mut TestAppContext) {
        self.event(index, SessionEvent::Failed(SshError::ConnectionLost), cx);
    }

    /// The line over the terminal of this tab.
    pub fn says(&self, index: usize, cx: &TestAppContext) -> String {
        self.main.read_with(cx, |main, cx| {
            let tab = main.tabs.iter().nth(index).unwrap();
            let now = cx.background_executor().now();
            main.state_text(tab, now).to_string()
        })
    }

    pub fn states(&self, cx: &TestAppContext) -> Vec<&'static str> {
        let tabs = 0..self.tabs(cx);
        tabs.map(|index| self.state(index, cx)).collect()
    }
}

#[gpui_kit::test]
async fn a_lost_tab_connects_again(cx: &mut TestAppContext) {
    let (fixture, _, server, _) = shown(cx).await;
    has_connection(&server);
    fixture.lose(0, cx);
    assert_eq!(fixture.says(0, cx), "Trying again in 1 s. Connection lost.");
    assert!(!has_connection(&server));
    fixture.wait(SECOND, cx);
    assert!(has_connection(&server));

    for seconds in [2, 5, 10, 30, 30] {
        let refused = SshError::Network("refused".into());
        fixture.event(0, SessionEvent::Failed(refused), cx);
        let text = format!("Trying again in {seconds} s. Not connected: refused.");
        assert_eq!(fixture.says(0, cx), text);
        fixture.wait(SECOND * (seconds - 1), cx);
        let text = "Trying again in 1 s. Not connected: refused.";
        assert_eq!(fixture.says(0, cx), text, "{seconds}");
        assert_eq!(fixture.state(0, cx), "ended");
        fixture.wait(SECOND, cx);
        assert_eq!(fixture.state(0, cx), "connecting");
    }

    let tmux = Tmux::new(&[(0, "other"), (3, "billing")]);
    // The pause is short again only after a good minute.
    for (lived, pause) in [(59, 30), (60, 1)] {
        let wire = fixture.wire(0, cx);
        fixture.event(0, SessionEvent::LoggedIn, cx);
        wire.find(&tmux, cx);
        let program = wire.programs.borrow()[0].clone();
        for part in ["attach-session -t $3'", "812", "1798300000", "1798300100"] {
            assert!(program.contains(part), "{part}: {program}");
        }
        fixture.event(0, SessionEvent::Connected, cx);
        fixture.wait(SECOND * lived, cx);
        fixture.lose(0, cx);
        let text = format!("Trying again in {pause} s. Connection lost.");
        assert_eq!(fixture.says(0, cx), text, "{lived}");
        fixture.wait(SECOND * pause, cx);
    }
}

/// Only the time with a connection makes the pause short again.
#[gpui_kit::test]
async fn a_minute_without_a_connection_is_no_good_one(cx: &mut TestAppContext) {
    let tmux = Tmux::new(&[(3, "billing")]);
    let (fixture, _, _server, _) = shown(cx).await;
    for pause in [1, 2] {
        fixture.lose(0, cx);
        fixture.wait(SECOND * pause, cx);
    }
    let connect = |cx: &mut TestAppContext| {
        let wire = fixture.wire(0, cx);
        fixture.event(0, SessionEvent::LoggedIn, cx);
        wire.find(&tmux, cx);
        fixture.event(0, SessionEvent::Connected, cx);
        wire
    };
    let wire = connect(cx);
    wire.find(&tmux, cx);
    let exit_status = Some(0);
    fixture.event(0, SessionEvent::Exited { exit_status }, cx);
    wire.find(&tmux, cx);
    assert_eq!(fixture.reasons(cx), ["Detached."]);
    fixture.wait(SECOND * 60, cx);
    fixture.press_enter_later(cx);
    connect(cx);
    fixture.lose(0, cx);
    assert_eq!(fixture.says(0, cx), "Trying again in 5 s. Connection lost.");
}

#[gpui_kit::test]
async fn a_loss_counts_at_every_step(cx: &mut TestAppContext) {
    let asks = Tmux {
        destroy_unattached: "on",
        ..Tmux::new(&[(3, "billing")])
    };
    for step in ["login", "looking", "too slow", "asking", "checking"] {
        let (fixture, _, server, wire) = match step {
            "checking" => shown(cx).await,
            _ => opened(cx).await,
        };
        match step {
            "login" => {}
            "checking" => {
                let exit_status = Some(0);
                fixture.event(0, SessionEvent::Exited { exit_status }, cx);
            }
            _ => fixture.event(0, SessionEvent::LoggedIn, cx),
        }
        let mut reason = "Connection lost";
        match step {
            "too slow" => {
                // Nobody can tell a dead connection from a slow server.
                wire.answer(Err(ExecError::Timeout), cx);
                reason = "The server did not list its sessions in time";
            }
            _ => {
                if step == "asking" {
                    wire.find(&asks, cx);
                    assert!(fixture.has_dialog(cx));
                }
                fixture.lose(0, cx);
            }
        }
        let text = format!("Trying again in 1 s. {reason}.");
        assert_eq!(fixture.says(0, cx), text, "{step}");
        assert!(!fixture.has_dialog(cx) && wire.closed.get(), "{step}");
        has_connection(&server);
        fixture.wait(SECOND, cx);
        assert!(has_connection(&server), "{step}");
    }
}

#[gpui_kit::test]
async fn what_does_not_come_back(cx: &mut TestAppContext) {
    let lost = "Disconnected: the connection was lost";
    for (what, reason) in [
        ("a closed tab", None),
        ("a shell", Some(lost)),
        ("a deleted server", Some(strings::SERVER_IS_GONE)),
        ("another user", Some(strings::ACCOUNT_CHANGED)),
    ] {
        let fixture = Fixture::new(cx).await;
        let (server, port) = silent_server();
        let id = fixture.here(None, "web-01", port, cx);
        fixture.save_password(id, "s3cret", cx);
        match what {
            "a shell" => drop(fixture.shell(id, cx)),
            _ => fixture.open_session(id, billing(port), cx),
        }
        fixture.lose(0, cx);
        has_connection(&server);
        match what {
            "a closed tab" => fixture.close_tab(0, cx),
            "a deleted server" => drop(fixture.run(mrx_core::Command::Remove { id }, cx)),
            "another user" => fixture.set(id, cx, |own| own.user = Some("root".into())),
            _ => {}
        }
        fixture.wait(SECOND, cx);
        fixture.wait(LONG, cx);
        assert!(!has_connection(&server), "{what}");
        assert_eq!(fixture.reasons(cx), Vec::from_iter(reason), "{what}");
    }
}
