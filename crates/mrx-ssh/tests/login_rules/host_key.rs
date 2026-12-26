//! What the host key does to a login: without a trusted key no password goes out.

use std::sync::Arc;
use std::time::Duration;

use mrx_ssh::{
    HostId, HostKeyPrompt, HostKeyQuestion, HostKeyStatus, HostKeyStore, SaveKeysError,
    SessionEvent, SshError, fingerprint,
};
use russh::keys::key::safe_rng;
use russh::keys::{Algorithm, PrivateKey};
use tokio::sync::oneshot;

use super::common::{AskTest, MemoryFile, TestSession, new_store};
use super::server::{Behavior, serve};
use super::with_password;

fn new_key() -> PrivateKey {
    PrivateKey::random(&mut safe_rng(), Algorithm::Ed25519).unwrap()
}

/// The user agrees to the key, but meanwhile `spoil` has happened. What it returns is kept
/// until the session has ended.
async fn agree_after<T>(
    spoil: impl FnOnce(&MemoryFile, &HostKeyStore, &HostId) -> T,
) -> SessionEvent {
    let (port, received) = serve(Behavior::Drops("")).await;
    let (file, keys) = new_store();
    let (prompt, mut questions) = AskTest::new();
    let mut request = with_password(port);
    request.timeouts.save = Duration::from_secs(2);
    let mut session = TestSession::start(request, keys.clone(), prompt);
    let (question, answer) = questions.recv().await.unwrap();
    let _kept = spoil(&file, &keys, &question.host);
    answer.send(true).unwrap();
    let event = session.end().await;
    assert_eq!(*received.lock().unwrap(), [""; 0], "the password went out");
    event
}

fn reason_not_saved(event: SessionEvent) -> String {
    match event {
        SessionEvent::Failed(SshError::HostKeyNotSaved(reason)) => reason,
        event => panic!("{event:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn key_trusted_in_another_tab_during_the_question_wins() {
    let other = new_key();
    let event = agree_after(|_, keys, host| keys.trust(host, other.public_key()).unwrap()).await;
    match event {
        SessionEvent::Failed(SshError::HostKeyChanged { old, new }) => {
            assert_eq!(old, fingerprint(other.public_key()));
            assert_ne!(new, old);
        }
        event => panic!("{event:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn key_that_cannot_be_saved_is_not_a_refusal_of_the_user() {
    let full = || SaveKeysError::Failed("the disk is full\x1b[2J".to_owned());
    let event = agree_after(|file, _, _| file.next_fails(full())).await;
    assert_eq!(reason_not_saved(event), "the disk is full [2J");
    // Nobody knows what the next start finds.
    let event = agree_after(|file, _, _| file.next_fails_late(full())).await;
    assert_eq!(reason_not_saved(event), "the disk is full [2J");
}

#[tokio::test(flavor = "multi_thread")]
async fn outside_change_ends_the_login() {
    let event = agree_after(|file, _, _| file.next_fails(SaveKeysError::ChangedOutside)).await;
    let reason = reason_not_saved(event);
    assert!(reason.contains("start this program again"), "{reason}");
}

#[tokio::test(flavor = "multi_thread")]
async fn saving_a_key_has_a_time_limit() {
    let event = agree_after(|file, _, _| file.next_hangs()).await;
    let reason = reason_not_saved(event);
    assert!(reason.contains("in time"), "{reason}");
}

/// The window is gone, or a bug has lost the question.
struct NoAnswer;

impl HostKeyPrompt for NoAnswer {
    fn ask(&self, _: HostKeyQuestion) -> oneshot::Receiver<bool> {
        oneshot::channel().1
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_without_an_answer_means_no() {
    let (port, received) = serve(Behavior::Drops("")).await;
    let (file, keys) = new_store();
    let mut session = TestSession::start(with_password(port), keys, Arc::new(NoAnswer));
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::HostKeyRejected)),
        "{event:?}"
    );
    assert_eq!(*received.lock().unwrap(), [""; 0], "the password went out");
    assert_eq!(file.saves(), 0, "the key was saved");
}

/// The way of the window: the refused session gives the fingerprints for `replace`.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_login_gives_what_replace_needs() {
    let (port, received) = serve(Behavior::Drops("")).await;
    let (_file, keys) = new_store();
    let host = HostId::new("127.0.0.1", port);
    let old_key = new_key();
    keys.trust(&host, old_key.public_key()).unwrap();
    let mut session = TestSession::start(with_password(port), keys.clone(), Arc::new(NoAnswer));
    let (old, new) = match session.end().await {
        SessionEvent::Failed(SshError::HostKeyChanged { old, new }) => (old, new),
        event => panic!("{event:?}"),
    };
    assert_eq!(*received.lock().unwrap(), [""; 0], "the password went out");
    keys.replace(&host, &old, &new).unwrap();
    let old_fingerprint = new;
    assert_eq!(
        keys.check(&host, old_key.public_key()),
        HostKeyStatus::Changed { old_fingerprint }
    );
}
