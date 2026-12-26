//! Alone in its file: the test measures the memory of its own process.
#![cfg(target_os = "linux")]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Duration;

use mrx_local::{LocalEnd, LocalShell, LocalSink, spawn_local};

const MB: usize = 1024 * 1024;

fn resident_memory() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").expect("/proc");
    let line = status.lines().find(|line| line.starts_with("VmRSS:"));
    let kilobytes = line.and_then(|line| line.split_whitespace().nth(1));
    kilobytes.expect("VmRSS").parse::<usize>().unwrap() * 1024
}

/// A window that is busy most of the time. It does not keep the output: that would hide
/// who uses the memory.
struct SlowSink {
    bytes: Arc<AtomicUsize>,
    end: Sender<LocalEnd>,
}

impl LocalSink for SlowSink {
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8> {
        thread::sleep(Duration::from_millis(10));
        self.bytes.fetch_add(bytes.len(), Ordering::Relaxed);
        Vec::new()
    }

    fn on_end(&mut self, end: LocalEnd) {
        self.end.send(end).unwrap();
    }
}

#[test]
fn slow_window_stops_the_flood() {
    let shell = LocalShell {
        id: "sh".to_owned(),
        name: "sh".to_owned(),
        program: "/bin/sh".into(),
        args: vec!["-c".to_owned(), "yes".to_owned()],
    };
    let bytes = Arc::new(AtomicUsize::new(0));
    let (end, ended) = channel();
    let sink = SlowSink {
        bytes: bytes.clone(),
        end,
    };
    let handle = spawn_local(&shell, 120, 30, Box::new(sink));

    thread::sleep(Duration::from_secs(1));
    let (memory, before) = (resident_memory(), bytes.load(Ordering::Relaxed));
    let mut most = memory;
    for _ in 0..20 {
        thread::sleep(Duration::from_millis(250));
        most = most.max(resident_memory());
        let growth = most - memory;
        assert!(growth <= 8 * MB, "memory grew by {growth} bytes");
    }
    // Without a flood the memory proves nothing.
    let later = bytes.load(Ordering::Relaxed) - before;
    assert!(later > MB / 2, "only {later} bytes in 5 s");
    handle.close();
    let end = ended.recv_timeout(Duration::from_secs(2));
    assert_eq!(end, Ok(LocalEnd::Exited(None)));
}
