//! Logins without a server.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::{Semaphore, mpsc, oneshot};
use tokio::time::{sleep, timeout};

use super::credentials::{DECRYPTING, one_at_a_time};
use super::keyboard::is_password_prompt;
use super::*;
use crate::test_store::new_store;
use crate::{
    Begin, ConnectRequest, HostKeyPrompt, HostKeyQuestion, HostKeyStore, NoLogin, PtySize,
    SessionEvent, SessionHandle, SessionSink, Timeouts, spawn_session,
};

const PATIENCE: Duration = Duration::from_secs(20);

#[tokio::test(flavor = "multi_thread")]
async fn only_one_key_is_decrypted_at_a_time() {
    static TURNS: Semaphore = Semaphore::const_new(1);
    let running = Arc::new(AtomicUsize::new(0));
    let tabs = [(); 10].map(|()| {
        let running = running.clone();
        tokio::spawn(one_at_a_time(&TURNS, move || {
            let others = running.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(20));
            running.fetch_sub(1, Ordering::SeqCst);
            others
        }))
    });
    for tab in tabs {
        assert_eq!(tab.await.unwrap().unwrap(), 0);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn closed_and_broken_tabs_give_their_turn_away() {
    static TURNS: Semaphore = Semaphore::const_new(1);
    let (started, has_started) = oneshot::channel();
    let (finish, may_finish) = std::sync::mpsc::channel::<()>();
    let closed = tokio::spawn(one_at_a_time(&TURNS, move || {
        started.send(()).unwrap();
        let _ = may_finish.recv();
    }));
    has_started.await.unwrap();
    let closed_in_the_queue = tokio::spawn(one_at_a_time(&TURNS, || ()));
    let next = tokio::spawn(one_at_a_time(&TURNS, || 7));
    sleep(Duration::from_millis(100)).await;
    closed.abort();
    closed_in_the_queue.abort();
    sleep(Duration::from_millis(100)).await;
    assert!(!next.is_finished(), "the work of the closed tab still runs");
    finish.send(()).unwrap();
    assert_eq!(timeout(PATIENCE, next).await.unwrap().unwrap().unwrap(), 7);

    let broken = one_at_a_time(&TURNS, || panic!("a bug in the decoder")).await;
    assert!(broken.is_err());
    let next = timeout(PATIENCE, one_at_a_time(&TURNS, || 8)).await;
    assert_eq!(next.unwrap().unwrap(), 8);
}

struct Events(mpsc::UnboundedSender<SessionEvent>);

impl SessionSink for Events {
    fn on_output(&mut self, _: &[u8]) -> Vec<u8> {
        Vec::new()
    }

    fn on_event(&mut self, event: SessionEvent) {
        let _ = self.0.send(event);
    }
}

struct NoAnswer;

impl HostKeyPrompt for NoAnswer {
    fn ask(&self, _: HostKeyQuestion) -> oneshot::Receiver<bool> {
        oneshot::channel().1
    }
}

/// Opens a tab with a key file. The server is never reached.
fn open_tab(
    path: &Path,
    keys: &Arc<HostKeyStore>,
) -> (SessionHandle, mpsc::UnboundedReceiver<SessionEvent>) {
    let limit = Duration::from_millis(50);
    let request = ConnectRequest {
        host: "127.0.0.1".to_owned(),
        port: 9,
        user: "mrx".to_owned(),
        auth: AuthMethod::KeyFiles {
            paths: vec![path.to_owned()],
            passphrase: Some("open sesame".into()),
        },
        size: PtySize { cols: 80, rows: 24 },
        timeouts: Timeouts {
            tcp: limit,
            handshake: limit,
            // Reading the file is a job for the disk of a busy computer.
            save: PATIENCE,
            auth: limit,
        },
        keepalive: None,
        begin: Begin::Shell,
    };
    let (sender, events) = mpsc::unbounded_channel();
    let sink = Box::new(Events(sender));
    let prompt = Arc::new(NoAnswer);
    let login = Arc::new(NoLogin);
    let handle = spawn_session(
        &Handle::current(),
        request,
        keys.clone(),
        prompt,
        login,
        sink,
    );
    (handle, events)
}

#[tokio::test(flavor = "multi_thread")]
async fn waiting_for_the_key_of_another_tab_is_no_timeout() {
    let dir = tempfile::tempdir().unwrap();
    let (_file, keys) = new_store();
    let path = dir.path().join("key.ppk");
    // Looks encrypted, and no passphrase opens it.
    std::fs::write(&path, "Encryption: aes256-cbc\n").unwrap();

    let other_tab = DECRYPTING.acquire().await.unwrap();
    let (closed, mut closed_events) = open_tab(&path, &keys);
    let (_waiting, mut events) = open_tab(&path, &keys);
    sleep(Duration::from_millis(500)).await;
    assert!(closed_events.try_recv().is_err() && events.try_recv().is_err());

    closed.close();
    let event = timeout(Duration::from_secs(1), closed_events.recv()).await;
    assert!(
        matches!(event, Ok(Some(SessionEvent::Closed { exit_status: None }))),
        "{event:?}"
    );
    // A file is read without waiting.
    let (_unreadable, mut unreadable_events) = open_tab(&dir.path().join("missing"), &keys);
    let event = timeout(PATIENCE, unreadable_events.recv()).await;
    assert!(
        matches!(
            event,
            Ok(Some(SessionEvent::Failed(SshError::KeyFileUnreadable)))
        ),
        "{event:?}"
    );
    assert!(events.try_recv().is_err());

    drop(other_tab);
    let event = timeout(PATIENCE, events.recv()).await;
    assert!(
        matches!(
            event,
            // The passphrase is wrong, and nobody is there to give another one.
            Ok(Some(SessionEvent::Failed(SshError::LoginCancelled)))
        ),
        "{event:?}"
    );
}

#[test]
fn password_prompt_rules() {
    for prompt in [
        "Password: ",
        "Password:",
        "mrx@host's password:",
        "Password for mrx@host:",
        "Пароль:",
    ] {
        assert!(is_password_prompt(prompt), "{prompt:?}");
    }
    for prompt in [
        "Verification code:",
        "One-time password (OATH):",
        "New password:",
        "Current password:",
        "Password + token:",
        "New user@host's password:",
        "Password for the token:",
        "",
        ":",
    ] {
        assert!(!is_password_prompt(prompt), "{prompt:?}");
    }
}
