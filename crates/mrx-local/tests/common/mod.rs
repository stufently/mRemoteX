//! A session of a local shell for tests.

// Each file in `tests` is a program of its own and uses a part of this.
#![allow(dead_code)]

#[cfg(windows)]
pub mod windows;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use mrx_local::{LocalEnd, LocalHandle, LocalShell, LocalSink, spawn_local};

/// Long enough for a busy computer.
pub const PATIENCE: Duration = Duration::from_secs(30);

/// Takes one piece of output, gives the reply of the terminal.
pub type OnOutput = Box<dyn FnMut(&[u8]) -> Vec<u8> + Send>;

enum Seen {
    Output(Vec<u8>),
    End(LocalEnd),
}

struct TestSink {
    on_output: OnOutput,
    seen: Sender<Seen>,
}

impl LocalSink for TestSink {
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8> {
        assert!(!bytes.is_empty() && bytes.len() <= 16 * 1024);
        let _ = self.seen.send(Seen::Output(bytes.to_vec()));
        (self.on_output)(bytes)
    }

    fn on_end(&mut self, end: LocalEnd) {
        let _ = self.seen.send(Seen::End(end));
    }
}

pub struct TestSession {
    pub handle: LocalHandle,
    /// Everything that the shell has printed.
    pub output: String,
    /// The first bytes of a letter whose rest has not come yet.
    cut: Vec<u8>,
    seen: Receiver<Seen>,
}

impl TestSession {
    pub fn start(program: impl Into<PathBuf>, args: &[&str]) -> Self {
        Self::with_sink(program, args, Box::new(|_| Vec::new()))
    }

    pub fn with_sink(program: impl Into<PathBuf>, args: &[&str], on_output: OnOutput) -> Self {
        let shell = LocalShell {
            id: "test".to_owned(),
            name: "Test".to_owned(),
            program: program.into(),
            args: args.iter().map(|arg| arg.to_string()).collect(),
        };
        let (sender, seen) = channel();
        let sink = TestSink {
            on_output,
            seen: sender,
        };
        Self {
            handle: spawn_local(&shell, 100, 30, Box::new(sink)),
            output: String::new(),
            cut: Vec::new(),
            seen,
        }
    }

    pub fn send(&self, text: &str) {
        self.handle.send(text.as_bytes().to_vec());
    }

    /// Waits until the shell has printed the text.
    pub fn wait_for(&mut self, text: &str) {
        let deadline = Instant::now() + PATIENCE;
        while !self.output.contains(text) {
            if let Some(end) = self.next(deadline) {
                panic!("no {text:?} before {end:?} in {:?}", self.output);
            }
        }
    }

    /// Waits for the end. Nothing may come after it.
    pub fn end(&mut self) -> LocalEnd {
        let deadline = Instant::now() + PATIENCE;
        let end = loop {
            if let Some(end) = self.next(deadline) {
                break end;
            }
        };
        let after = self.seen.recv_timeout(PATIENCE);
        assert!(matches!(after, Err(RecvTimeoutError::Disconnected)));
        end
    }

    /// Closes the session. Gives how it ended and how long that took.
    pub fn close(&mut self) -> (LocalEnd, Duration) {
        let start = Instant::now();
        self.handle.close();
        assert!(
            start.elapsed() < Duration::from_millis(500),
            "close() waited"
        );
        let end = self.end();
        (end, start.elapsed())
    }

    fn next(&mut self, deadline: Instant) -> Option<LocalEnd> {
        let left = deadline.saturating_duration_since(Instant::now());
        match self.seen.recv_timeout(left) {
            Ok(Seen::Output(bytes)) => {
                self.decode(&bytes);
                None
            }
            Ok(Seen::End(end)) => Some(end),
            Err(error) => panic!("{error} after {:?}", self.output),
        }
    }

    /// A piece of output can end inside a letter.
    fn decode(&mut self, bytes: &[u8]) {
        self.cut.extend_from_slice(bytes);
        let whole = match std::str::from_utf8(&self.cut) {
            Err(error) if error.error_len().is_none() => error.valid_up_to(),
            _ => self.cut.len(),
        };
        let bytes: Vec<u8> = self.cut.drain(..whole).collect();
        self.output.push_str(&String::from_utf8_lossy(&bytes));
    }
}
