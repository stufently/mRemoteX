//! Programs whose end is not a normal one.

use mrx_ssh::{Begin, ExecError, Program, SessionEvent, SshError};

use super::server::{self, Behavior, connect, log_in};
use super::{PLENTY, exec};

const fn with(program: server::Program) -> Behavior {
    Behavior {
        program,
        opens_after: std::time::Duration::ZERO,
        refusals: 0,
    }
}

/// After the exit status more output could have come.
#[tokio::test(flavor = "multi_thread")]
async fn a_connection_that_goes_after_the_exit_status_is_lost() {
    let cut = with(server::Program::Cut);
    let (session, _seen) = log_in(cut).await;
    let result = exec(&session.handle, "true", PLENTY).await;
    assert_eq!(result.unwrap_err(), ExecError::Lost);

    for program in [Program::Shell, Program::Command("true".to_owned())] {
        let (mut session, _seen) = log_in(cut).await;
        session.handle.start(program);
        session.connected().await;
        let event = session.end().await;
        assert!(
            matches!(event, SessionEvent::Failed(SshError::ConnectionLost)),
            "{event:?}"
        );
        assert_eq!(session.output(), "half");
    }

    // The session ends with these shells anyway, so the status counts.
    let (last, _seen) = log_in(cut).await;
    last.handle.start(Program::LastShell);
    let (first, _seen) = connect(cut, Begin::Shell);
    for mut session in [last, first] {
        session.connected().await;
        let event = session.end().await;
        assert!(
            matches!(
                event,
                SessionEvent::Closed {
                    exit_status: Some(7)
                }
            ),
            "{event:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_command_that_never_started_is_no_success() {
    for (program, error) in [
        (server::Program::Closed, ExecError::Lost),
        (server::Program::Refused, ExecError::NoChannel),
    ] {
        let (session, _seen) = log_in(with(program)).await;
        let result = exec(&session.handle, "true", PLENTY).await;
        assert_eq!(result.unwrap_err(), error);
    }
}
