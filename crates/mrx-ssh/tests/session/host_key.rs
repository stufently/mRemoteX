//! The question about the key of the server.

use std::time::Duration;

use mrx_ssh::{HostId, HostKeyStatus, SessionEvent, SshError, fingerprint};
use russh::keys::PublicKey;
use tokio::time::sleep;

use super::common::relay::Relay;
use super::common::{
    AskTest, KEYS_AND_PASSWORD, TestSession, new_store, password, request, to_fixture,
};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn unknown_host_waits_for_answer() {
    let (_dir, keys) = new_store();

    let relay = Relay::start(KEYS_AND_PASSWORD).await;
    let (prompt, mut questions) = AskTest::new();
    let refused = request("127.0.0.1", relay.port, password());
    let mut session = TestSession::start(refused, keys.clone(), prompt);
    let (question, answer) = questions.recv().await.unwrap();
    assert_eq!(question.host, HostId::new("127.0.0.1", relay.port));
    assert_eq!(question.algorithm, "ssh-ed25519");
    assert!(question.fingerprint.starts_with("SHA256:"));

    let log = relay.log(KEYS_AND_PASSWORD).await;
    log.wait_for(&["Connection from"]).await;
    sleep(Duration::from_millis(500)).await;
    assert_eq!(log.login_attempts(), [""; 0]);
    session.assert_quiet();

    answer.send(false).unwrap();
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::HostKeyRejected)),
        "{event:?}"
    );
    log.wait_for_end().await;
    assert_eq!(log.login_attempts(), [""; 0]);

    // The refused key was not saved, so the same store asks again.
    let (prompt, mut questions) = AskTest::new();
    let accepted = to_fixture(KEYS_AND_PASSWORD, password());
    let mut session = TestSession::start(accepted, keys.clone(), prompt);
    let (_, answer) = questions.recv().await.unwrap();
    answer.send(true).unwrap();
    session.connected().await;

    let (prompt, mut questions) = AskTest::new();
    let known = to_fixture(KEYS_AND_PASSWORD, password());
    let mut session = TestSession::start(known, keys, prompt);
    session.connected().await;
    assert!(
        questions.try_recv().is_err(),
        "a known host was asked about"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn human_may_think_longer_than_timeout() {
    let (_dir, keys) = new_store();
    let (prompt, mut questions) = AskTest::new();
    let mut request = to_fixture(KEYS_AND_PASSWORD, password());
    request.timeouts.handshake = Duration::from_secs(1);
    let mut session = TestSession::start(request, keys, prompt);
    let (_, answer) = questions.recv().await.unwrap();
    sleep(Duration::from_secs(3)).await;
    session.assert_quiet();
    answer.send(true).unwrap();
    session.connected().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn changed_host_key_never_asks() {
    const OTHER_KEY: &str =
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJAckPazMzT6hc299XPKLXOStNomSMtsT42VyFAsb3NX";
    let other_key = PublicKey::from_openssh(OTHER_KEY).unwrap();
    let (_dir, keys) = new_store();
    let relay = Relay::start(KEYS_AND_PASSWORD).await;
    let host = HostId::new("127.0.0.1", relay.port);
    keys.trust(&host, &other_key).unwrap();

    let (prompt, mut questions) = AskTest::new();
    let request = request("127.0.0.1", relay.port, password());
    let mut session = TestSession::start(request, keys.clone(), prompt);
    match session.end().await {
        SessionEvent::Failed(SshError::HostKeyChanged { old, new }) => {
            assert_eq!(old, fingerprint(&other_key));
            assert!(new.starts_with("SHA256:") && new != old);
        }
        event => panic!("{event:?}"),
    }
    assert!(questions.try_recv().is_err(), "the user was asked");
    assert_eq!(keys.check(&host, &other_key), HostKeyStatus::Trusted);

    let log = relay.log(KEYS_AND_PASSWORD).await;
    log.wait_for_end().await;
    assert_eq!(log.login_attempts(), [""; 0]);
}
