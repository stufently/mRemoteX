//! Alone in its file: the test measures the memory of its own process.

mod common;

use std::thread;
use std::time::Duration;

use common::flood::FloodSession;
use common::{KEYS_AND_PASSWORD, password, to_fixture};
use tokio::time::sleep;

const MB: usize = 1024 * 1024;

fn resident_memory() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").expect("/proc");
    let line = status.lines().find(|line| line.starts_with("VmRSS:"));
    let kilobytes = line.and_then(|line| line.split_whitespace().nth(1));
    kilobytes.expect("VmRSS").parse::<usize>().unwrap() * 1024
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn slow_reader_stops_the_server() {
    let request = to_fixture(KEYS_AND_PASSWORD, password());
    let slow = |_: &[u8]| {
        thread::sleep(Duration::from_millis(50));
        Vec::new()
    };
    let session = FloodSession::start(request, Box::new(slow)).await;
    let idle = resident_memory();
    session.handle.send(b"yes\n".to_vec());

    sleep(Duration::from_secs(5)).await;
    let (memory, bytes) = (resident_memory(), session.bytes());
    let mut most = memory;
    for _ in 0..60 {
        sleep(Duration::from_millis(250)).await;
        most = most.max(resident_memory());
        let growth = most - memory;
        assert!(growth <= 32 * MB, "memory grew by {growth} bytes");
    }
    // Without a flood the memory proves nothing.
    let later = session.bytes() - bytes;
    assert!(later > 3 * MB, "only {later} bytes in 15 s");
    println!(
        "memory: {} KB idle, {} KB after 5 s, {} KB at most; output: {bytes} + {later} bytes",
        idle / 1024,
        memory / 1024,
        most / 1024,
    );
}
