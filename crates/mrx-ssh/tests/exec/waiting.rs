//! A connection that waits for its programs.

use std::time::Duration;

use mrx_ssh::{Begin, ConnectRequest, Program, PtySize, SessionEvent, SshError};

use super::common::relay::Relay;
use super::common::{KEYS_AND_PASSWORD, TestSession, password, request, to_fixture};
use super::{assert_exec_works, start};

async fn logged_in(mut request: ConnectRequest) -> TestSession {
    request.begin = Begin::Wait;
    let mut session = start(request);
    let event = session.event().await;
    assert!(matches!(event, SessionEvent::LoggedIn), "{event:?}");
    session
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn programs_and_commands_take_turns() {
    let mut session = logged_in(to_fixture(KEYS_AND_PASSWORD, password())).await;
    assert_exec_works(&session.handle).await;
    session.assert_quiet();

    session.handle.send(b"typed too early\n".to_vec());
    session.handle.resize(PtySize {
        cols: 100,
        rows: 40,
    });
    // It would show what waits for it.
    let command = "stty size; read -t 1 line; echo \"got <$line>\"; exit 3";
    session.handle.start(Program::Command(command.to_owned()));
    // One program at a time: this one never runs.
    let second = "echo second program";
    session.handle.start(Program::Command(second.to_owned()));
    session.connected().await;
    let event = session.event().await;
    assert!(
        matches!(
            event,
            SessionEvent::Exited {
                exit_status: Some(3)
            }
        ),
        "{event:?}"
    );
    let output = session.output();
    assert!(output.contains("40 100"), "{output}");
    assert!(output.contains("got <>"), "{output}");
    assert_exec_works(&session.handle).await;

    session.handle.send(b"echo between-$((1+1))\n".to_vec());
    session.handle.start(Program::Shell);
    session.connected().await;
    session.run("echo o''k", "ok").await;
    session.handle.close();
    let event = session.end().await;
    let output = session.output();
    assert!(!output.contains("between"), "{output}");
    assert!(!output.contains("second program"), "{output}");
    assert!(
        matches!(event, SessionEvent::Closed { exit_status: None }),
        "{event:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_session_ends_with_the_last_shell() {
    let mut session = logged_in(to_fixture(KEYS_AND_PASSWORD, password())).await;
    assert_exec_works(&session.handle).await;
    session.handle.start(Program::LastShell);
    session.connected().await;
    session.handle.send(b"exit 3\n".to_vec());
    let event = session.event().await;
    assert!(
        matches!(
            event,
            SessionEvent::Closed {
                exit_status: Some(3)
            }
        ),
        "{event:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_lost_connection_is_no_exit() {
    for runs in [true, false] {
        let relay = Relay::start(KEYS_AND_PASSWORD).await;
        let mut request = request("127.0.0.1", relay.port, password());
        request.keepalive = Some(Duration::from_millis(500));
        let mut session = logged_in(request).await;
        if runs {
            session.handle.start(Program::Shell);
            session.connected().await;
        }
        relay.go_mute();
        // The first event after this is the last one.
        let event = session.end().await;
        assert!(
            matches!(event, SessionEvent::Failed(SshError::ConnectionLost)),
            "runs: {runs}, {event:?}"
        );
    }
}
