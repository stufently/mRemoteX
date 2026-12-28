//! How it can end, and what the tab says then. Nothing connects again by itself yet.

use super::super::line::has_connection;
use super::*;

const GONE: &str = "The session \"billing\" has ended.";

impl Fixture {
    /// The tab is over for this reason, and time alone changes nothing.
    fn is_over(&self, reason: &str, server: &TcpListener, wire: &Wire, cx: &mut TestAppContext) {
        assert_eq!(self.reasons(cx), [reason]);
        assert!(wire.closed.get(), "{reason}");
        // The one before the end.
        has_connection(server);
        for _ in 0..60 {
            cx.executor().advance_clock(TICK);
            cx.run_until_parked();
        }
        assert_eq!(self.state(0, cx), "ended");
        assert!(!has_connection(server), "{reason}");
        self.press_enter_later(cx);
        assert_eq!(self.state(0, cx), "connecting", "{reason}");
        assert!(has_connection(server), "{reason}");
    }
}

/// After the end of the client one poll tells what has become of the session.
#[gpui_kit::test]
async fn a_client_that_ends_is_looked_after_once(cx: &mut TestAppContext) {
    let billing = Tmux::new(&[(3, "billing")]);
    let timeout = Err(ExecError::Timeout);
    let unknown = "tmux has ended. It is not known whether the session is still there.";
    for (answer, reason) in [
        (Ok(billing), "Detached."),
        (Ok(Tmux::new(&[(0, "billing")])), "The session has ended."),
        (Ok(Tmux::new(&[])), "The session has ended."),
        (Err(timeout), unknown),
    ] {
        let (fixture, _, server, wire) = shown(cx).await;
        let exited = SessionEvent::Exited {
            exit_status: Some(0),
        };
        fixture.event(0, exited, cx);
        assert_eq!((wire.polls(), wire.programs()), (1, 1));
        assert!(!wire.closed.get(), "over the same connection");
        // Enter was meant for the program.
        fixture.press_enter_later(cx);
        assert_eq!(wire.sent(), "");
        match answer {
            Ok(tmux) => wire.find(&tmux, cx),
            Err(error) => wire.answer(error, cx),
        }
        assert_eq!((wire.polls(), wire.programs()), (0, 1));
        let line = fixture.last_line(0, cx);
        assert!(
            line.starts_with(reason) && line.contains("Press Enter"),
            "{line}"
        );
        fixture.is_over(reason, &server, &wire, cx);
    }
}

#[gpui_kit::test]
async fn a_session_that_is_gone_is_not_opened(cx: &mut TestAppContext) {
    // tmux was started anew, and another session has the number.
    let anew = Tmux {
        start: 1_798_300_777,
        ..Tmux::new(&[(3, "billing")])
    };
    let (fixture, _, server, wire) = opened(cx).await;
    fixture.event(0, SessionEvent::LoggedIn, cx);
    wire.find(&anew, cx);
    assert_eq!(wire.programs(), 0);
    assert!(fixture.texts(cx).contains("New session…"));
    fixture.is_over(GONE, &server, &wire, cx);
    assert!(!fixture.texts(cx).contains("New session…"));
}

/// Nobody knows the sessions, so nothing may be said about this one.
#[gpui_kit::test]
async fn without_an_answer_nothing_starts(cx: &mut TestAppContext) {
    let says = |stdout: &'static str, error: &'static str| {
        move |n: &str| {
            let output = |text: &str| text.replace('~', n).into_bytes();
            Ok(ExecOutput {
                stdout: output(stdout),
                stderr: output(error),
                status: Some(0),
            })
        }
    };
    type Say = Box<dyn Fn(&str) -> Answer>;
    let cases: [(Say, &str); 7] = [
        (
            Box::new(says("~BEGIN\n~NOTMUX\n", "")),
            "tmux is not installed on this server.",
        ),
        (
            Box::new(says("~BEGIN\n~Vtmux 2.9a\n", "")),
            "tmux on this server is older than 3.0.",
        ),
        (
            Box::new(says(
                "~BEGIN\n~Vtmux 3.4\n~P1\n~C1\n~X\n~END\n",
                "~P\nerror connecting to /tmp/x (Permission denied)\n~C\n~X\n",
            )),
            "This user may not use tmux on this server.",
        ),
        (
            Box::new(says("hunter2", "hunter2")),
            "The answer of the server about its sessions makes no sense.",
        ),
        (
            Box::new(|_| Err(ExecError::Timeout)),
            "The server did not list its sessions in time.",
        ),
        (
            Box::new(|_| Err(ExecError::TooLong)),
            "The answer of the server about its sessions makes no sense.",
        ),
        (
            Box::new(|_| Err(ExecError::NoChannel)),
            "The server runs no command that lists its sessions.",
        ),
    ];
    for (say, reason) in cases {
        let (fixture, _, server, wire) = opened(cx).await;
        fixture.event(0, SessionEvent::LoggedIn, cx);
        let mark = wire.polls.borrow()[0].mark.clone();
        wire.answer(say(&mark), cx);
        assert_eq!(wire.programs(), 0);
        fixture.is_over(reason, &server, &wire, cx);
    }
}

/// The lost command comes first, and then the word that the connection is gone.
#[gpui_kit::test]
async fn a_lost_answer_waits_for_the_reason(cx: &mut TestAppContext) {
    for connection_goes in [true, false] {
        let (fixture, _, server, wire) = opened(cx).await;
        fixture.event(0, SessionEvent::LoggedIn, cx);
        wire.answer(Err(ExecError::Lost), cx);
        assert_eq!(fixture.state(0, cx), "connecting");
        let reason = if connection_goes {
            fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
            "Disconnected: the connection was lost"
        } else {
            cx.executor().advance_clock(Duration::from_secs(3));
            cx.run_until_parked();
            "The server runs no command that lists its sessions."
        };
        fixture.is_over(reason, &server, &wire, cx);
    }
}

#[gpui_kit::test]
async fn errors_are_told_and_wait_for_a_person(cx: &mut TestAppContext) {
    for (error, reason) in [
        (
            SshError::AuthFailed,
            "Not connected: the server refused the login",
        ),
        (
            SshError::HostKeyRejected,
            "Not connected: the host key was not accepted",
        ),
        (
            SshError::LoginCancelled,
            "Not connected: the login was cancelled",
        ),
    ] {
        let (fixture, _, server, wire) = opened(cx).await;
        fixture.event(0, SessionEvent::Failed(error), cx);
        fixture.is_over(reason, &server, &wire, cx);
    }
    let (fixture, _, server, wire) = shown(cx).await;
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    let reason = "Disconnected: the connection was lost";
    fixture.is_over(reason, &server, &wire, cx);
}
