//! Commands while the terminal is flooded. Alone in its file: the test measures the memory
//! of its own process.

mod common;

use std::thread;
use std::time::{Duration, Instant};

use common::flood::FloodSession;
use common::{KEYS_AND_PASSWORD, PATIENCE, password, to_fixture};
use mrx_ssh::ExecLimits;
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
async fn commands_pass_a_flooded_terminal() {
    let request = to_fixture(KEYS_AND_PASSWORD, password());
    let slow = |_: &[u8]| {
        thread::sleep(Duration::from_millis(50));
        Vec::new()
    };
    let session = FloodSession::start(request, Box::new(slow)).await;
    session.handle.send(b"yes\n".to_vec());
    // The window of the terminal is full by then.
    sleep(Duration::from_secs(5)).await;
    let (memory, bytes) = (resident_memory(), session.bytes());

    let limits = ExecLimits {
        time: PATIENCE,
        bytes: MB,
    };
    let mut times = Vec::new();
    let mut most = memory;
    for _ in 0..5 {
        let start = Instant::now();
        // As much as the list of many sessions.
        let command = "head -c 100000 /dev/zero";
        let output = session.handle.exec(command, Vec::new(), limits).await;
        assert_eq!(output.unwrap().unwrap().stdout.len(), 100_000);
        times.push(start.elapsed());
        most = most.max(resident_memory());
        sleep(Duration::from_secs(1)).await;
        most = most.max(resident_memory());
    }
    let later = session.bytes() - bytes;
    println!(
        "commands took {times:?}, memory grew by {} KB, output: {bytes} + {later} bytes",
        (most - memory) / 1024
    );
    // Without a flood the times prove nothing.
    assert!(later > MB, "only {later} bytes meanwhile");
    assert!(times.iter().all(|time| *time < Duration::from_secs(10)));
    assert!(
        most - memory <= 16 * MB,
        "memory grew by {} bytes",
        most - memory
    );
}
