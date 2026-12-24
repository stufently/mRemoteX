//! Input, replies and close() while the server floods the client.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use common::flood::FloodSession;
use common::{KEYS_AND_PASSWORD, password, to_fixture};
use tokio::time::sleep;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn ctrl_c_works_during_flood() {
    let request = to_fixture(KEYS_AND_PASSWORD, password());
    let slow = |_: &[u8]| {
        thread::sleep(Duration::from_millis(5));
        Vec::new()
    };
    let session = FloodSession::start(request, Box::new(slow)).await;
    session.handle.send(b"yes\n".to_vec());
    sleep(Duration::from_secs(3)).await;
    let bytes = session.bytes();
    assert!(bytes > 1024 * 1024, "only {bytes} bytes in 3 s");

    session.handle.send(vec![0x03]);
    session.handle.send(b"echo done-$((40+2))\n".to_vec());
    let took = session.wait_for("done-42", Duration::from_secs(10)).await;
    println!("Ctrl+C took {took:?} after {bytes} bytes of output");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn replies_do_not_block_reading() {
    const QUERY: &[u8] = b"\x1b[c";
    const REPLY: &[u8] = b"\x1b[?6c";
    let request = to_fixture(KEYS_AND_PASSWORD, password());
    let replied = Arc::new(AtomicUsize::new(0));
    let counter = replied.clone();
    let answer = move |bytes: &[u8]| {
        let queries = bytes.windows(QUERY.len()).filter(|w| *w == QUERY).count();
        let reply = REPLY.repeat(queries);
        counter.fetch_add(reply.len(), Ordering::Relaxed);
        reply
    };
    let session = FloodSession::start(request, Box::new(answer)).await;
    // In raw mode the terminal keeps the unread replies. Otherwise it would drop
    // them, and the server would never stop taking more.
    session
        .handle
        .send(b"stty raw -echo; yes $'\\e[c'\n".to_vec());
    session.wait_for("\x1b[c", Duration::from_secs(10)).await;

    let mut bytes = session.bytes();
    for _ in 0..10 {
        sleep(Duration::from_millis(500)).await;
        let now = session.bytes();
        assert!(now > bytes, "reading stopped after {now} bytes");
        bytes = now;
    }
    // Far more than fits in the window of the server (2 MB) and the queue.
    let replied = replied.load(Ordering::Relaxed);
    assert!(replied > 4 * 1024 * 1024, "only {replied} bytes of replies");
    let took = session.close().await;
    println!("{bytes} bytes read, {replied} bytes of replies, close() took {took:?}");
    assert!(took < Duration::from_secs(1), "close() took {took:?}");
}
