//! A local shell from its start to its end, on a thread of its own.

use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;

use polling::Poller;

use crate::shells::LocalShell;

mod ending;
mod options;
mod outgoing;
mod serve;

const MAX_DETAIL: usize = 300;

/// Receives everything that happens in a session, in order, on the thread of the
/// session. While a call runs, no more output is read, so a slow sink slows the
/// programs in the shell down.
pub trait LocalSink: Send + 'static {
    /// Takes at most 16 KB. Returns the reply of the terminal to the program.
    /// Replies are dropped when the program does not read them.
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8>;
    /// Comes exactly once and is the last call.
    fn on_end(&mut self, end: LocalEnd);
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LocalEnd {
    /// The shell has ended, or `close()` was called: then there is no code.
    Exited(Option<i32>),
    /// The shell did not start, for this reason. The text is safe to show.
    Failed(String),
}

impl LocalEnd {
    /// The text of an error of the system, made safe for a one-line message.
    fn failed(error: &io::Error) -> Self {
        let text = error.to_string();
        let text = text.chars().map(|c| if c.is_control() { ' ' } else { c });
        Self::Failed(text.take(MAX_DETAIL).collect())
    }
}

/// Controls a session. No method blocks. Dropping the handles does not end the
/// session: call `close()`.
#[derive(Clone)]
pub struct LocalHandle {
    shared: Arc<Shared>,
}

impl LocalHandle {
    /// Sends keyboard input. Input that comes before the shell starts waits for it.
    pub fn send(&self, bytes: Vec<u8>) {
        self.shared
            .change(|commands| commands.input.push_back(bytes));
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        self.shared
            .change(|commands| commands.size = Some((cols, rows)));
    }

    /// Ends the shell and what runs in it, also when they do not answer.
    pub fn close(&self) {
        self.shared.change(|commands| commands.closed = true);
    }
}

/// What the owner of the session wants.
#[derive(Default)]
struct Commands {
    input: VecDeque<Vec<u8>>,
    /// Columns and rows, if they have changed.
    size: Option<(u16, u16)>,
    /// `close()` was called, or the shell has ended.
    closed: bool,
}

#[derive(Default)]
struct Shared {
    commands: Mutex<Commands>,
    /// Wakes the thread of the session, once that waits for something.
    poller: OnceLock<Arc<Poller>>,
}

impl Shared {
    fn commands(&self) -> MutexGuard<'_, Commands> {
        self.commands.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// After the end nobody needs the commands, and they must not pile up.
    fn change(&self, change: impl FnOnce(&mut Commands)) {
        {
            let mut commands = self.commands();
            if commands.closed {
                return;
            }
            change(&mut commands);
        }
        // Without a poller the session has not looked at the commands yet.
        if let Some(poller) = self.poller.get() {
            // Fails only if the system refuses to post an event to its own queue.
            let _ = poller.notify();
        }
    }

    /// Takes what is new. The close stays.
    fn take(&self) -> Commands {
        let mut commands = self.commands();
        Commands {
            input: std::mem::take(&mut commands.input),
            size: commands.size.take(),
            closed: commands.closed,
        }
    }

    fn is_closed(&self) -> bool {
        self.commands().closed
    }

    fn end(&self) {
        let mut commands = self.commands();
        commands.closed = true;
        commands.input = VecDeque::new();
    }
}

/// Starts a shell in the home folder of the user and returns at once.
///
/// If the system has no room for one more thread, the sink is dropped without
/// `on_end`, as in a panic.
pub fn spawn_local(
    shell: &LocalShell,
    cols: u16,
    rows: u16,
    mut sink: Box<dyn LocalSink>,
) -> LocalHandle {
    let shared = Arc::new(Shared::default());
    let handle = LocalHandle {
        shared: shared.clone(),
    };
    let shell = shell.clone();
    let thread = thread::Builder::new().name("local-shell".to_owned());
    // Nobody waits for the thread: a tab and the program close without it.
    let _ = thread.spawn(move || {
        let end = serve::run(&shell, (cols, rows), &shared, &mut *sink);
        shared.end();
        sink.on_end(end);
    });
    handle
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_is_one_line_of_text() {
        let error = io::Error::other(format!("no\r\n\x1b[2J{}", "x".repeat(1000)));
        let LocalEnd::Failed(text) = LocalEnd::failed(&error) else {
            panic!("not an error");
        };
        assert!(text.starts_with("no   [2Jx"));
        assert_eq!(text.len(), MAX_DETAIL);
    }

    #[test]
    fn commands_do_not_pile_up_after_the_end() {
        let handle = LocalHandle {
            shared: Arc::default(),
        };
        handle.send(b"before".to_vec());
        handle.shared.end();
        handle.send(b"after".to_vec());
        let commands = handle.shared.take();
        assert!(commands.closed && commands.input.is_empty());
    }
}
