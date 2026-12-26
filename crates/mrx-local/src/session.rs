//! A local shell from its start to its end, on a thread of its own.

use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::Duration;

use crate::shells::LocalShell;

mod options;
mod outgoing;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
use unix as system;
#[cfg(windows)]
use windows as system;

const MAX_DETAIL: usize = 300;
/// The largest piece of output for one call of the sink.
const MAX_OUTPUT: usize = 16 * 1024;
/// How much is read after the end of the shell. More than the pipes can hold, so it comes
/// from a program that the shell has left behind.
const MAX_REST: usize = 4 * 1024 * 1024;
/// How long the shell may take to end before it is killed.
const KILL_AFTER: Duration = Duration::from_secs(1);
/// How long the end of a session may take in all. No tab waits for it, only its thread.
const CLOSE_LIMIT: Duration = Duration::from_secs(5);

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
    /// Wakes the thread that waits for commands, once there is one.
    waker: OnceLock<system::Waker>,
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
        self.wake();
    }

    /// Without a waker nobody has looked at the commands yet.
    fn wake(&self) {
        if let Some(waker) = self.waker.get() {
            waker.wake();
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
        {
            let mut commands = self.commands();
            commands.closed = true;
            commands.input = VecDeque::new();
        }
        self.wake();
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
        let end = match shared.is_closed() {
            true => LocalEnd::Exited(None),
            false => system::run(&shell, (cols, rows), &shared, &mut *sink),
        };
        shared.end();
        sink.on_end(end);
    });
    handle
}

#[cfg(test)]
mod tests;
