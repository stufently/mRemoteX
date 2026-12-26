//! How a session ends after its shell.

use std::time::Instant;

use mrx_ssh::SessionEvent;

use super::log_in;
use super::server::{Behavior, EXIT_SILENCE, SLOW_OUTPUT};

#[tokio::test(flavor = "multi_thread")]
async fn output_after_the_exit_status_is_kept() {
    let start = Instant::now();
    let (event, _, output) = log_in(Behavior::StatusFirst("last words")).await;
    assert!(
        matches!(
            event,
            SessionEvent::Closed {
                exit_status: Some(7)
            }
        ),
        "{event:?}"
    );
    assert_eq!(output, "last words");
    assert!(
        start.elapsed() < EXIT_SILENCE,
        "a normal exit does not wait"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shell_that_has_ended_does_not_wait_for_close_forever() {
    // Together the output takes longer than the longest silence.
    let texts = &["one ", "two ", "three ", "four"];
    let start = Instant::now();
    let (event, _, output) = log_in(Behavior::StatusWithoutClose(texts)).await;
    assert!(
        matches!(
            event,
            SessionEvent::Closed {
                exit_status: Some(7)
            }
        ),
        "{event:?}"
    );
    assert_eq!(output, "one two three four");
    assert!(start.elapsed() >= SLOW_OUTPUT * 4 + EXIT_SILENCE);

    let (event, ..) = log_in(Behavior::SignalWithoutClose).await;
    assert!(
        matches!(event, SessionEvent::Closed { exit_status: None }),
        "{event:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_exit_before_the_shell_is_confirmed_is_kept() {
    for status in [Some(7), None] {
        let (event, _, output) = log_in(Behavior::EndsEarly("last words", status)).await;
        match event {
            SessionEvent::Closed { exit_status } => assert_eq!(exit_status, status),
            event => panic!("{status:?}: {event:?}"),
        }
        assert_eq!(output, "last words");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn only_output_extends_the_wait_after_the_exit() {
    let (event, ..) = log_in(Behavior::StatusThenNoise).await;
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
