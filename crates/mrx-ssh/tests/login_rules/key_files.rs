//! Key files: which passphrase goes where, and what follows a key.

use std::path::{Path, PathBuf};

use mrx_ssh::{AuthMethod, ConnectRequest, LoginQuestion, SessionEvent, SshError};
use russh::keys::key::safe_rng;
use russh::keys::ssh_key::LineEnding;
use russh::keys::{Algorithm, PrivateKey};
use tempfile::TempDir;

use super::common::login::{Answer, LoginQuestions, answer};
use super::common::{TestSession, new_store, request};
use super::server::{Behavior, serve};

const SAVED: &str = "saved passphrase";

/// Writes a new key, protected by the passphrase if there is one.
fn key(dir: &TempDir, name: &str, passphrase: Option<&str>) -> PathBuf {
    let mut key = PrivateKey::random(&mut safe_rng(), Algorithm::Ed25519).unwrap();
    if let Some(passphrase) = passphrase {
        key = key.encrypt(&mut safe_rng(), passphrase).unwrap();
    }
    let path = dir.path().join(name);
    std::fs::write(&path, key.to_openssh(LineEnding::LF).unwrap().as_bytes()).unwrap();
    path
}

fn with_keys(port: u16, paths: &[&Path], passphrase: Option<&str>) -> ConnectRequest {
    let auth = AuthMethod::KeyFiles {
        paths: paths.iter().map(|path| path.to_path_buf()).collect(),
        passphrase: passphrase.map(Into::into),
    };
    request("127.0.0.1", port, auth)
}

async fn passphrase(questions: &mut LoginQuestions) -> (PathBuf, bool, Answer) {
    match questions.next().await {
        (LoginQuestion::Passphrase { path, retry }, answer) => (path, retry, answer),
        (question, _) => panic!("{question:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_passphrase_belongs_to_one_key() {
    let dir = tempfile::tempdir().unwrap();
    // The same passphrase would open them all: nobody may find that out by trying.
    let encrypted = [
        key(&dir, "one", Some(SAVED)),
        key(&dir, "two", Some(SAVED)),
        key(&dir, "three", Some(SAVED)),
    ];
    let open = key(&dir, "open", None);
    for first in [&encrypted[0], &open] {
        // Nobody listens there: all this comes before the connection.
        let request = with_keys(9, &[first, &encrypted[1], &encrypted[2]], Some(SAVED));
        let (mut session, mut questions) = TestSession::start_asking(request, new_store().1);
        for path in &encrypted[1..] {
            let (asked, retry, sender) = passphrase(&mut questions).await;
            assert_eq!((&asked, retry), (path, false));
            answer(sender, &[SAVED]);
        }
        let event = session.end().await;
        assert!(
            matches!(event, SessionEvent::Failed(SshError::Network(_))),
            "{event:?}"
        );
        questions.assert_none();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_passphrase_is_asked_for_three_times_at_most() {
    let dir = tempfile::tempdir().unwrap();
    let path = key(&dir, "key", Some("right"));
    let (_, keys) = new_store();
    let request = with_keys(9, &[&path], None);
    let (mut session, mut questions) = TestSession::start_asking(request, keys);
    for expected in [false, true, true] {
        let (asked, retry, sender) = passphrase(&mut questions).await;
        assert_eq!((&asked, retry), (&path, expected));
        let refused = questions.refused();
        assert_eq!(refused.len(), usize::from(expected));
        assert!(refused.iter().all(|key| *key == path.display().to_string()));
        answer(sender, &["wrong"]);
    }
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::WrongPassphrase)),
        "{event:?}"
    );
    questions.assert_none();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_password_after_a_key_is_not_its_passphrase() {
    let dir = tempfile::tempdir().unwrap();
    let path = key(&dir, "key", Some(SAVED));
    let (port, received) = serve(Behavior::KeyIsHalf).await;
    let request = with_keys(port, &[&path], Some(SAVED));
    let (mut session, mut questions) = TestSession::start_asking(request, new_store().1);
    let (retry, sender) = questions.password().await;
    assert!(!retry);
    assert_eq!(*received.lock().unwrap(), [""; 0]);
    answer(sender, &["password"]);
    session.connected().await;
    assert_eq!(*received.lock().unwrap(), ["password"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_method_that_nobody_here_knows_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let path = key(&dir, "key", None);
    let (port, _) = serve(Behavior::KeyIsNotEnough).await;
    let request = with_keys(port, &[&path], None);
    let (mut session, _questions) = TestSession::start_asking(request, new_store().1);
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::UnsupportedMethod)),
        "{event:?}"
    );
}

/// Lets the threads go that still wait for the pipe. The end of the test, a failed one
/// too, would wait for them.
#[cfg(target_os = "linux")]
struct OpenAtTheEnd(PathBuf);

#[cfg(target_os = "linux")]
impl Drop for OpenAtTheEnd {
    fn drop(&mut self) {
        use std::os::unix::fs::OpenOptionsExt;
        let mut options = std::fs::OpenOptions::new();
        // O_NONBLOCK: an error, and no waiting, if no thread reads.
        let _ = options.write(true).custom_flags(0o4000).open(&self.0);
    }
}

/// A pipe that nobody writes to is like a disk that does not answer.
#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn key_file_on_a_dead_disk_times_out() {
    use std::time::{Duration, Instant};

    let dir = tempfile::tempdir().unwrap();
    let pipe = dir.path().join("pipe");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success());
    let _open = OpenAtTheEnd(pipe.clone());
    let good = key(&dir, "good", None);

    let start = Instant::now();
    for (paths, stops) in [(&[&*pipe][..], true), (&[&pipe, &good], false)] {
        let mut request = with_keys(9, paths, None);
        request.timeouts.save = Duration::from_millis(300);
        let (mut session, _questions) = TestSession::start_asking(request, new_store().1);
        match session.end().await {
            SessionEvent::Failed(SshError::KeyFileTimeout) => assert!(stops),
            // The other key is used.
            SessionEvent::Failed(SshError::Network(_)) => assert!(!stops),
            event => panic!("{event:?}"),
        }
    }
    let took = start.elapsed();
    assert!(took < Duration::from_secs(5), "{took:?}");
}
