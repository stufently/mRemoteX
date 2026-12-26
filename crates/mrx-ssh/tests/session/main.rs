//! Sessions with the real sshd of tests/fixture. scripts/test-linux.sh starts it.

mod closing;
#[path = "../common/mod.rs"]
mod common;
mod host_key;

use std::path::PathBuf;
use std::sync::Arc;

use common::relay::Relay;
use common::{
    KEYS_AND_PASSWORD, TestSession, TrustAll, env, new_store, password, request, to_fixture,
};
use mrx_ssh::{AuthMethod, PtySize, SessionEvent, SshError};
use secrecy::SecretString;

const KEYBOARD_INTERACTIVE: u16 = 2223;
const PASSWORD_BOTH_WAYS: u16 = 2224;

fn key_file(name: &str, passphrase: Option<SecretString>) -> AuthMethod {
    AuthMethod::KeyFiles {
        paths: vec![PathBuf::from(env("MRX_FIXTURE_KEYS")).join(name)],
        passphrase,
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn login_with_each_key_type() {
    let (_dir, keys) = new_store();
    for (name, encrypted) in [
        ("ed25519", false),
        ("rsa", false),
        ("ecdsa", false),
        ("ed25519-phrase", true),
        ("v2.ppk", false),
        ("v2-phrase.ppk", true),
        ("v3.ppk", false),
        ("v3-phrase.ppk", true),
    ] {
        println!("key {name}");
        let passphrase = encrypted.then(|| env("MRX_FIXTURE_PASSPHRASE").into());
        let request = to_fixture(KEYS_AND_PASSWORD, key_file(name, passphrase));
        let mut session = TestSession::start(request, keys.clone(), Arc::new(TrustAll));
        session.connected().await;
        session.run("echo o''k", "ok").await;
        session.handle.close();
        session.end().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn unprotected_key_ignores_a_passphrase() {
    let (_dir, keys) = new_store();
    for name in ["ed25519", "v3.ppk"] {
        let request = to_fixture(KEYS_AND_PASSWORD, key_file(name, Some("".into())));
        let mut session = TestSession::start(request, keys.clone(), Arc::new(TrustAll));
        session.connected().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn login_with_password() {
    let (_dir, keys) = new_store();
    let request = to_fixture(KEYS_AND_PASSWORD, password());
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    session.connected().await;
    session.run("echo o''k", "ok").await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn backspace_removes_a_whole_letter_without_a_line_editor() {
    let (_dir, keys) = new_store();
    let request = to_fixture(KEYS_AND_PASSWORD, password());
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    session.connected().await;
    // "-iutf8" when it is off.
    let mode = r#"case "$(stty -a)" in *" iutf8"*) echo ut''f8-on;; *) echo ut''f8-off;; esac"#;
    session.run(mode, "utf8-o").await;
    session
        .run("echo rea''dy; cat | od -An -tx1", "ready")
        .await;
    session.handle.send("дом\x7f\r\x04".into());
    session.output_with(" 0a").await;
    let output = session.output();
    assert!(output.contains("utf8-on"), "{output}");
    assert!(output.contains(" d0 b4 d0 be 0a"), "{output}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn login_with_keyboard_interactive_password() {
    let (_dir, keys) = new_store();
    let request = to_fixture(KEYBOARD_INTERACTIVE, password());
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    session.connected().await;
    session.run("echo o''k", "ok").await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn wrong_password_fails_once() {
    let (_dir, keys) = new_store();
    let relay = Relay::start(PASSWORD_BOTH_WAYS).await;
    let request = request(
        "127.0.0.1",
        relay.port,
        AuthMethod::Password(Some("not the password".into())),
    );
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));

    // end() checks that there is one final event. Nobody is there to give another password.
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::LoginCancelled)),
        "{event:?}"
    );

    let log = relay.log(PASSWORD_BOTH_WAYS).await;
    log.wait_for_end().await;
    let attempts = log.login_attempts();
    assert_eq!(attempts.len(), 1, "{attempts:?}");
    assert!(
        attempts[0].starts_with("Failed password for mrx"),
        "{attempts:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn wrong_passphrase_ends_without_a_secret_in_the_error() {
    const WRONG: &str = "correct-horse-battery";
    let (_dir, keys) = new_store();
    for name in ["ed25519-phrase", "v2-phrase.ppk", "v3-phrase.ppk"] {
        for passphrase in [Some(WRONG), Some(""), None] {
            let auth = key_file(name, passphrase.map(Into::into));
            let request = to_fixture(KEYS_AND_PASSWORD, auth);
            let mut session = TestSession::start(request, keys.clone(), Arc::new(TrustAll));
            match session.end().await {
                SessionEvent::Failed(error) => {
                    assert!(matches!(error, SshError::LoginCancelled), "{error:?}");
                    let texts = format!("{error} {error:?}");
                    assert!(!texts.contains(WRONG), "the error shows the passphrase");
                }
                event => panic!("{name}: {event:?}"),
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn resize_reaches_remote() {
    let (_dir, keys) = new_store();
    let request = to_fixture(KEYS_AND_PASSWORD, password());
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    session.connected().await;
    session.run("stty size", "24 80").await;
    session.handle.resize(PtySize {
        cols: 100,
        rows: 40,
    });
    session.run("stty size", "40 100").await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn replies_of_the_sink_reach_the_server() {
    let (_dir, keys) = new_store();
    let request = to_fixture(KEYS_AND_PASSWORD, password());
    // The first output is the prompt of the shell, so the reply is a command.
    let reply = Some(b"echo rep''ly\n".to_vec());
    let mut session = TestSession::start_with_reply(request, keys, Arc::new(TrustAll), reply);
    session.connected().await;
    session.output_with("reply").await;
}
