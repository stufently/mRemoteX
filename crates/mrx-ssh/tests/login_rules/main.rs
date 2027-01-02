//! How a login goes with servers that sshd cannot play. They run in the test.

#[path = "../common/mod.rs"]
mod common;
mod groups;
mod host_key;
mod key_files;
mod questions;
mod server;
mod shell_exit;
mod unusable_keys;
mod waiting;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{TestSession, TrustAll, new_store, request};
use mrx_ssh::{AuthMethod, ConnectRequest, SessionEvent, SshError};
use server::{Behavior, serve};
use tokio::net::TcpListener;

const PASSWORD: &str = "open sesame";
fn with_password(port: u16) -> ConnectRequest {
    request(
        "127.0.0.1",
        port,
        AuthMethod::Password(Some(PASSWORD.into())),
    )
}

/// Logs in with PASSWORD. Gives the end of the session, what the server got and
/// the output.
async fn log_in(behavior: Behavior) -> (SessionEvent, Vec<String>, String) {
    let (port, received) = serve(behavior).await;
    let (_file, keys) = new_store();
    let mut session = TestSession::start(with_password(port), keys, Arc::new(TrustAll));
    let event = session.end().await;
    let received = received.lock().unwrap().clone();
    (event, received, session.output().to_owned())
}

#[tokio::test(flavor = "multi_thread")]
async fn stalled_login_times_out() {
    let (port, _) = serve(Behavior::Stalls).await;
    let (_file, keys) = new_store();
    let mut request = with_password(port);
    request.timeouts.auth = Duration::from_millis(200);
    let start = Instant::now();
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    let event = session.end().await;
    // The limit of the key exchange is 15 seconds.
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "not its own limit"
    );
    assert!(
        matches!(event, SessionEvent::Failed(SshError::ConnectTimeout)),
        "{event:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_hidden_password_question_gets_the_password() {
    for prompts in [
        &[("Verification code: ", false)][..],
        &[("Password: ", true)],
        // An empty question list is confirmed, then comes a real question.
        &[("", false), ("New password: ", false)],
    ] {
        let (event, received, _) = log_in(Behavior::Asks(prompts)).await;
        assert!(
            matches!(event, SessionEvent::Failed(SshError::LoginCancelled)),
            "{event:?}"
        );
        assert_eq!(received, [""; 0], "{prompts:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn password_is_not_repeated() {
    let prompts = &[("Password: ", false), ("Password: ", false)];
    let (event, received, _) = log_in(Behavior::Asks(prompts)).await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::LoginCancelled)),
        "{event:?}"
    );
    assert_eq!(received, [PASSWORD]);
}

#[tokio::test(flavor = "multi_thread")]
async fn second_factor_never_gets_the_password() {
    for behavior in [
        Behavior::PasswordIsHalf(&[("Password: ", false)]),
        Behavior::Asks(&[("Password: ", false), ("Verification code: ", false)]),
    ] {
        let (event, received, _) = log_in(behavior).await;
        assert!(
            matches!(event, SessionEvent::Failed(SshError::LoginCancelled)),
            "{event:?}"
        );
        assert_eq!(received, [PASSWORD]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn lost_connection_is_not_a_wrong_password() {
    let (event, ..) = log_in(Behavior::HangsUp).await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::ConnectionLost)),
        "{event:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn output_before_a_broken_connection_is_kept() {
    let (event, _, output) = log_in(Behavior::Drops("last words")).await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::ConnectionLost)),
        "{event:?}"
    );
    assert_eq!(output, "last words");
}

#[tokio::test(flavor = "multi_thread")]
async fn output_before_the_shell_is_bounded() {
    const MOST: usize = 64 * 1024;
    let (event, _, output) = log_in(Behavior::WritesEarly(MOST)).await;
    assert!(matches!(event, SessionEvent::Closed { .. }), "{event:?}");
    assert_eq!(output, "e".repeat(MOST) + " late");

    let (event, _, output) = log_in(Behavior::WritesEarly(MOST + 1)).await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::Protocol(_))),
        "{event:?}"
    );
    assert_eq!(output, "");
}

#[tokio::test(flavor = "multi_thread")]
async fn silent_server_times_out() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (_file, keys) = new_store();
    let mut request = request(
        "127.0.0.1",
        port,
        AuthMethod::Password(Some(PASSWORD.into())),
    );
    request.timeouts.handshake = Duration::from_millis(200);
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::ConnectTimeout)),
        "{event:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn wrong_path_and_wrong_file_are_told_apart() {
    let dir = tempfile::tempdir().unwrap();
    let (_file, keys) = new_store();
    let text = dir.path().join("text");
    std::fs::write(&text, "not a key").unwrap();
    let binary = dir.path().join("binary");
    std::fs::write(&binary, [0xff, 0xfe, 0x00]).unwrap();
    for (path, is_there) in [
        (text, true),
        (binary, true),
        (dir.path().join("missing"), false),
        (dir.path().to_owned(), false),
    ] {
        let auth = AuthMethod::KeyFiles {
            paths: vec![path],
            passphrase: Some(PASSWORD.into()),
        };
        // Port 9 is never reached: the key is read first.
        let request = request("127.0.0.1", 9, auth);
        let mut session = TestSession::start(request, keys.clone(), Arc::new(TrustAll));
        let event = session.end().await;
        match event {
            SessionEvent::Failed(SshError::KeyFileInvalid) => assert!(is_there),
            SessionEvent::Failed(SshError::KeyFileUnreadable) => assert!(!is_there),
            event => panic!("{event:?}"),
        }
    }
}
