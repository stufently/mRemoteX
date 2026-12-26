//! How a session ends, and what must not end it.

use std::io::ErrorKind;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mrx_ssh::{SessionEvent, SshError};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::time::{sleep, timeout};

use super::common::relay::Relay;
use super::common::{
    AskTest, KEYS_AND_PASSWORD, TestSession, TrustAll, new_store, password, request, to_fixture,
};

/// A local port that does not answer at all: Linux drops connection requests to
/// a listener with a full queue.
struct MuteAddress {
    port: u16,
    _listener: TcpListener,
    _queue: Vec<TcpStream>,
}

impl MuteAddress {
    async fn new() -> Self {
        let socket = TcpSocket::new_v4().unwrap();
        socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let listener = socket.listen(1).unwrap();
        let address = listener.local_addr().unwrap();
        let mut queue = Vec::new();
        let limit = Duration::from_millis(500);
        while let Ok(stream) = timeout(limit, TcpStream::connect(address)).await {
            queue.push(stream.unwrap());
        }
        Self {
            port: address.port(),
            _listener: listener,
            _queue: queue,
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn mute_address_times_out() {
    let mute = MuteAddress::new().await;
    let (_dir, keys) = new_store();
    let mut request = request("127.0.0.1", mute.port, password());
    request.timeouts.tcp = Duration::from_millis(300);
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::ConnectTimeout)),
        "{event:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn session_outlives_the_login_timeout() {
    let (_dir, keys) = new_store();
    let mut request = to_fixture(KEYS_AND_PASSWORD, password());
    request.timeouts.auth = Duration::from_secs(2);
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    session.connected().await;
    sleep(Duration::from_secs(3)).await;
    session.run("echo o''k", "ok").await;
}

async fn assert_close_is_quick(mut session: TestSession, phase: &str) {
    session.assert_quiet();
    let start = Instant::now();
    session.handle.close();
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Closed { exit_status: None }),
        "{phase}: {event:?}"
    );
    assert!(start.elapsed() < Duration::from_secs(1), "{phase}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn close_cancels_every_phase() {
    let (_dir, keys) = new_store();
    let pause = Duration::from_millis(500);

    let mute = MuteAddress::new().await;
    let silent = request("127.0.0.1", mute.port, password());
    let session = TestSession::start(silent, keys.clone(), Arc::new(TrustAll));
    sleep(pause).await;
    assert_close_is_quick(session, "TCP connection").await;

    let relay = Relay::start(KEYS_AND_PASSWORD).await;
    let (prompt, mut questions) = AskTest::new();
    let asking = request("127.0.0.1", relay.port, password());
    let session = TestSession::start(asking, keys.clone(), prompt);
    let (_, mut answer) = questions.recv().await.unwrap();
    assert_close_is_quick(session, "host key question").await;
    timeout(pause, answer.closed())
        .await
        .expect("the question is withdrawn");
    relay.log(KEYS_AND_PASSWORD).await.wait_for_end().await;

    // russh continues in a task of its own once it knows the server's version.
    for (version, phase) in [("", "greeting"), ("SSH-2.0-mute\r\n", "key exchange")] {
        let mute = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = mute.local_addr().unwrap().port();
        let handshake = request("127.0.0.1", port, password());
        let session = TestSession::start(handshake, keys.clone(), Arc::new(TrustAll));
        let (mut server_side, _) = mute.accept().await.unwrap();
        server_side.write_all(version.as_bytes()).await.unwrap();
        sleep(pause).await;
        assert_close_is_quick(session, phase).await;
        let mut sent = Vec::new();
        match timeout(pause, server_side.read_to_end(&mut sent)).await {
            Ok(Ok(_)) => {}
            Ok(Err(error)) if error.kind() == ErrorKind::ConnectionReset => {}
            other => panic!("{phase}: the connection stays open: {other:?}"),
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn server_close_keeps_last_output() {
    let (_dir, keys) = new_store();
    let request = to_fixture(KEYS_AND_PASSWORD, password());
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    session.connected().await;
    session.handle.send(b"printf 'la''st'; exit 3\n".to_vec());
    let event = session.end().await;
    assert!(
        matches!(
            event,
            SessionEvent::Closed {
                exit_status: Some(3)
            }
        ),
        "{event:?}"
    );
    assert!(session.output().contains("last"), "{:?}", session.output());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn close_ends_session() {
    let (_dir, keys) = new_store();
    let relay = Relay::start(KEYS_AND_PASSWORD).await;
    let request = request("127.0.0.1", relay.port, password());
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    session.connected().await;
    let start = Instant::now();
    session.handle.close();
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Closed { exit_status: None }),
        "{event:?}"
    );
    assert!(start.elapsed() < Duration::from_secs(5));
    // The server side ends too: no shell stays behind.
    let log = relay.log(KEYS_AND_PASSWORD).await;
    log.wait_for_end().await;
}
