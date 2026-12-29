//! What a command gives back, and how it ends.

use std::time::{Duration, Instant};

use mrx_ssh::{ExecError, ExecLimits};
use tokio::time::sleep;

use super::common::{KEYS_AND_PASSWORD, TestSession, password, to_fixture};
use super::{MB, PLENTY, assert_exec_works, exec, no_longer_than, start};

/// A session with a shell that runs.
async fn with_terminal() -> TestSession {
    let mut session = start(to_fixture(KEYS_AND_PASSWORD, password()));
    session.connected().await;
    session
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn output_errors_and_status_come_apart() {
    let session = with_terminal().await;
    let stdin: Vec<u8> = (0..64 * 1024).map(|i| (i % 251) as u8).collect();
    let command = "cat; echo wrong >&2; exit 7";
    let answer = session.handle.exec(command, stdin.clone(), PLENTY);
    let output = answer.await.unwrap().unwrap();
    assert!(output.stdout == stdin, "{} bytes", output.stdout.len());
    assert_eq!(output.stderr, b"wrong\n");
    assert_eq!(output.status, Some(7));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_command_out_of_time_is_ended_and_the_terminal_goes_on() {
    let mut session = with_terminal().await;
    let start = Instant::now();
    let command = "echo $$ >/tmp/mrx-exec.pid; exec sleep 60";
    let result = exec(
        &session.handle,
        command,
        no_longer_than(Duration::from_secs(1)),
    )
    .await;
    assert_eq!(result.unwrap_err(), ExecError::Timeout);
    assert!(start.elapsed() < Duration::from_secs(4), "too late");

    let command = "kill -0 $(cat /tmp/mrx-exec.pid)";
    let alive = exec(&session.handle, command, PLENTY).await.unwrap();
    assert_eq!(alive.status, Some(1), "the command still runs");
    session.run("echo o''k", "ok").await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn output_has_a_limit() {
    let mut session = with_terminal().await;
    for (command, bytes, fits) in [
        ("yes", MB, false),
        ("printf 12345; printf 678 >&2", 8, true),
        ("printf 12345; printf 678 >&2", 7, false),
        // In two parts, and each of them fits.
        ("printf 1234 >&2; sleep 0.3; printf 5678 >&2", 7, false),
    ] {
        let limits = ExecLimits { bytes, ..PLENTY };
        match exec(&session.handle, command, limits).await {
            Ok(output) => assert!(fits, "{command}: {output:?}"),
            Err(error) => {
                assert!(!fits, "{command}: {error}");
                assert_eq!(error, ExecError::TooLong);
            }
        }
    }
    session.run("echo o''k", "ok").await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_command_of_a_closed_session_is_lost() {
    let mut session = with_terminal().await;
    let running = session.handle.exec("sleep 60", Vec::new(), PLENTY);
    sleep(Duration::from_millis(500)).await;
    let start = Instant::now();
    session.handle.close();
    assert_eq!(running.await.unwrap().unwrap_err(), ExecError::Lost);
    assert!(start.elapsed() < Duration::from_secs(1));

    session.end().await;
    let late = exec(&session.handle, "true", PLENTY).await;
    assert_eq!(late.unwrap_err(), ExecError::Lost);
}

/// More than MaxSessions of sshd, which is 10: every channel must be closed.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_hundred_commands_one_after_another() {
    let session = with_terminal().await;
    for _ in 0..100 {
        assert_exec_works(&session.handle).await;
    }
}
