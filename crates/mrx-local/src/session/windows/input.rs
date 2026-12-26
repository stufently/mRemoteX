//! The thread that writes to the console.

use std::collections::VecDeque;
use std::io::{PipeWriter, Write as _};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

use super::super::MAX_OUTPUT;
use super::super::outgoing::Outgoing;

/// What waits for the console.
#[derive(Default)]
pub(super) struct Input {
    waiting: Mutex<Waiting>,
    changed: Condvar,
}

#[derive(Default)]
struct Waiting {
    outgoing: Outgoing,
    over: bool,
}

impl Input {
    pub(super) fn keys(&self, input: VecDeque<Vec<u8>>) {
        self.change(|waiting| waiting.outgoing.input(input));
    }

    pub(super) fn reply(&self, bytes: Vec<u8>) {
        self.change(|waiting| waiting.outgoing.reply(bytes));
    }

    /// Ends the thread.
    pub(super) fn end(&self) {
        self.change(|waiting| {
            waiting.over = true;
            waiting.outgoing = Outgoing::default();
        });
    }

    fn change(&self, change: impl FnOnce(&mut Waiting)) {
        let mut waiting = self.lock();
        if !waiting.over {
            change(&mut waiting);
            self.changed.notify_one();
        }
    }

    fn lock(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes until `end`, or until the console has gone.
    pub(super) fn write_to(&self, mut pipe: PipeWriter) {
        while let Some(bytes) = self.next() {
            if pipe.write_all(&bytes).is_err() {
                self.end();
                return;
            }
        }
    }

    /// Waits for the next bytes. Nothing after `end`.
    fn next(&self) -> Option<Vec<u8>> {
        let mut waiting = self.lock();
        loop {
            if waiting.over {
                return None;
            }
            let next = waiting.outgoing.next();
            if !next.is_empty() {
                let bytes = next[..next.len().min(MAX_OUTPUT)].to_vec();
                waiting.outgoing.wrote(bytes.len());
                return Some(bytes);
            }
            waiting = self
                .changed
                .wait(waiting)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}
