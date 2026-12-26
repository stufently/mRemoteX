//! Logins that need the user, with the real sshd of tests/fixture.

mod common;

use std::path::PathBuf;
use std::time::Duration;

use common::login::answer;
use common::relay::Relay;
use common::{KEYS_AND_PASSWORD, TestSession, env, new_store, password, request, to_fixture};
use mrx_ssh::{AuthMethod, LoginQuestion, SessionEvent, SshError};
use russh::keys::key::safe_rng;
use russh::keys::ssh_key::LineEnding;
use russh::keys::{Algorithm, PrivateKey};
use tokio::time::Instant;

const KEYBOARD_INTERACTIVE: u16 = 2223;
const PASSWORD_BOTH_WAYS: u16 = 2224;
/// Wants the password and then a code. The code is good for one login: one test only.
const PASSWORD_AND_CODE: u16 = 2225;

fn key(name: &str) -> PathBuf {
    PathBuf::from(env("MRX_FIXTURE_KEYS")).join(name)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn one_time_code_is_asked_and_never_filled_in() {
    let request = to_fixture(PASSWORD_AND_CODE, password());
    let (mut session, mut questions) = TestSession::start_asking(request, new_store().1);
    // The saved password went out by itself: this is the first question.
    match questions.next().await {
        (LoginQuestion::Server { prompts, .. }, sender) => {
            assert_eq!(prompts.len(), 1);
            assert_eq!(prompts[0].text, "Verification code: ");
            session.assert_quiet();
            answer(sender, &[&env("MRX_FIXTURE_CODE")]);
        }
        (question, _) => panic!("{question:?}"),
    }
    session.connected().await;
    session.run("echo o''k", "ok").await;
    questions.assert_none();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn no_saved_password_asks() {
    for port in [KEYS_AND_PASSWORD, KEYBOARD_INTERACTIVE, PASSWORD_BOTH_WAYS] {
        let request = to_fixture(port, AuthMethod::Password(None));
        let (mut session, mut questions) = TestSession::start_asking(request, new_store().1);
        let (retry, sender) = questions.password().await;
        assert!(!retry);
        answer(sender, &[&env("MRX_FIXTURE_PASSWORD")]);
        session.connected().await;
        questions.assert_none();
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn wrong_password_asks_again_twice() {
    for port in [KEYS_AND_PASSWORD, KEYBOARD_INTERACTIVE, PASSWORD_BOTH_WAYS] {
        let relay = Relay::start(port).await;
        let auth = AuthMethod::Password(Some("not the password".into()));
        let wrong = request("127.0.0.1", relay.port, auth);
        let (mut session, mut questions) = TestSession::start_asking(wrong, new_store().1);
        for _ in 0..2 {
            let (retry, sender) = questions.password().await;
            assert!(retry);
            answer(sender, &["also wrong"]);
        }
        let event = session.end().await;
        assert!(
            matches!(event, SessionEvent::Failed(SshError::AuthFailed)),
            "{port}: {event:?}"
        );
        questions.assert_none();
        let log = relay.log(port).await;
        log.wait_for_end().await;
        let attempts = log.login_attempts();
        assert_eq!(attempts.len(), 3, "{port}: {attempts:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_last_try_is_a_good_one() {
    let auth = AuthMethod::Password(Some("not the password".into()));
    let request = to_fixture(PASSWORD_BOTH_WAYS, auth);
    let (mut session, mut questions) = TestSession::start_asking(request, new_store().1);
    let (_, sender) = questions.password().await;
    answer(sender, &["also wrong"]);
    let (_, sender) = questions.password().await;
    answer(sender, &[&env("MRX_FIXTURE_PASSWORD")]);
    session.connected().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn wrong_passphrase_asks_before_connecting() {
    let relay = Relay::start(KEYS_AND_PASSWORD).await;
    let path = key("ed25519-phrase");
    let auth = AuthMethod::KeyFiles {
        paths: vec![path.clone()],
        passphrase: Some("wrong".into()),
    };
    let request = request("127.0.0.1", relay.port, auth);
    let (mut session, mut questions) = TestSession::start_asking(request, new_store().1);
    match questions.next().await {
        (LoginQuestion::Passphrase { path: asked, retry }, sender) => {
            assert_eq!((asked, retry), (path, true));
            assert!(!relay.is_used(), "connected before the key was open");
            answer(sender, &[&env("MRX_FIXTURE_PASSPHRASE")]);
        }
        (question, _) => panic!("{question:?}"),
    }
    session.connected().await;
    questions.assert_none();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn second_key_is_tried() {
    let dir = tempfile::tempdir().unwrap();
    let unknown = dir.path().join("unknown");
    let new_key = PrivateKey::random(&mut safe_rng(), Algorithm::Ed25519).unwrap();
    let text = new_key.to_openssh(LineEnding::LF).unwrap();
    std::fs::write(&unknown, text.as_bytes()).unwrap();
    let missing = dir.path().join("missing");
    for (paths, works) in [
        (vec![unknown.clone(), key("ed25519")], true),
        (vec![missing.clone(), key("ed25519")], true),
        (vec![unknown, missing], false),
    ] {
        let auth = AuthMethod::KeyFiles {
            paths,
            passphrase: None,
        };
        let request = to_fixture(KEYS_AND_PASSWORD, auth);
        let (mut session, mut questions) = TestSession::start_asking(request, new_store().1);
        if works {
            session.connected().await;
        } else {
            let event = session.end().await;
            // The missing file can be the reason.
            assert!(
                matches!(event, SessionEvent::Failed(SshError::KeyFileUnreadable)),
                "{event:?}"
            );
        }
        questions.assert_none();
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn silent_server_is_noticed() {
    let relay = Relay::start(KEYS_AND_PASSWORD).await;
    let mut request = request("127.0.0.1", relay.port, password());
    request.keepalive = Some(Duration::from_secs(1));
    let (mut session, _questions) = TestSession::start_asking(request, new_store().1);
    session.connected().await;
    session.run("echo o''k", "ok").await;
    // The answers of the server count as signs of life.
    tokio::time::sleep(Duration::from_secs(6)).await;
    session.run("echo ye''s", "yes").await;

    relay.go_mute();
    let start = Instant::now();
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::ConnectionLost)),
        "{event:?}"
    );
    let took = start.elapsed();
    assert!(took < Duration::from_secs(5), "{took:?}");
}
