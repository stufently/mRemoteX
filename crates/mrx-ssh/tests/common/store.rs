//! Trusted keys without a disk, for the tests in `tests/` and in `src/`.
#![allow(dead_code)] // Every test program uses only a part of it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mrx_core::HostRecord;
use mrx_ssh::{HostKeyStore, KnownHostsFile, SaveKeysError};

/// A failed test must end too, and it can wait for the thread that saves.
const LONGEST_HANG: Duration = Duration::from_secs(20);

/// What happens to the next save.
enum Trouble {
    Error(SaveKeysError),
    /// The list is there all the same: the error came after the last step.
    LateError(SaveKeysError),
    /// Until somebody sends something or drops the sender, or the test has failed.
    Hangs(Receiver<()>),
}

#[derive(Default)]
pub struct MemoryFile {
    /// Every list that was saved.
    saved: Mutex<Vec<Vec<HostRecord>>>,
    trouble: Mutex<Option<Trouble>>,
    hanging: AtomicBool,
}

impl MemoryFile {
    pub fn next_fails(&self, error: SaveKeysError) {
        *self.trouble.lock().unwrap() = Some(Trouble::Error(error));
    }

    pub fn next_fails_late(&self, error: SaveKeysError) {
        *self.trouble.lock().unwrap() = Some(Trouble::LateError(error));
    }

    pub fn next_hangs(&self) -> Sender<()> {
        let (go_on, wait) = channel();
        *self.trouble.lock().unwrap() = Some(Trouble::Hangs(wait));
        go_on
    }

    pub fn wait_until_it_hangs(&self) {
        let start = Instant::now();
        while !self.hanging.load(Ordering::SeqCst) {
            assert!(start.elapsed() < LONGEST_HANG, "nobody saves");
            std::thread::yield_now();
        }
    }

    pub fn saves(&self) -> usize {
        self.saved.lock().unwrap().len()
    }

    /// What the next start of the program finds.
    pub fn content(&self) -> Vec<HostRecord> {
        self.saved
            .lock()
            .unwrap()
            .last()
            .cloned()
            .unwrap_or_default()
    }
}

impl KnownHostsFile for MemoryFile {
    fn save(&self, records: &[HostRecord]) -> Result<(), SaveKeysError> {
        let trouble = self.trouble.lock().unwrap().take();
        let mut late = Ok(());
        match trouble {
            Some(Trouble::Error(error)) => return Err(error),
            Some(Trouble::LateError(error)) => late = Err(error),
            Some(Trouble::Hangs(wait)) => {
                self.hanging.store(true, Ordering::SeqCst);
                let _ = wait.recv_timeout(LONGEST_HANG);
                self.hanging.store(false, Ordering::SeqCst);
            }
            None => {}
        }
        self.saved.lock().unwrap().push(records.to_vec());
        late
    }
}

/// An empty store and what it saves.
pub fn new_store() -> (Arc<MemoryFile>, Arc<HostKeyStore>) {
    let file = Arc::new(MemoryFile::default());
    let store = HostKeyStore::new(Vec::new(), file.clone());
    (file, Arc::new(store.expect("an empty list is good")))
}
