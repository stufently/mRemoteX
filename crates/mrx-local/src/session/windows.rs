//! A shell in a pseudo console of Windows.
//!
//! Pipes of a console block, and closing the console waits until its output is read. So a
//! session has four threads, all there before the console:
//! - the thread of the session calls the sink;
//! - `output` reads what the console prints, one piece ahead of the sink;
//! - `input` writes to the console;
//! - `console` starts the shell, waits for its end and closes the console. Only this one
//!   may wait for the console.
//!
//! The output ends when the console has closed its pipe.

use std::io;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::thread;
use std::time::Instant;

use super::{CLOSE_LIMIT, KILL_AFTER, LocalEnd, LocalSink, MAX_REST, Shared};
use crate::shells::LocalShell;

mod command_line;
mod console;
mod input;
mod output;
mod process;

pub(super) use console::Waker;
use input::Input;
use process::{Process, Program};

enum Event {
    /// At most 16 KB.
    Output(Vec<u8>),
    /// The shell did not start.
    Failed(io::Error),
    /// The shell has ended, or the session was closed. The console is closed next, and the
    /// rest of the output comes.
    Ending { code: Option<i32>, shell: Process },
}

pub(super) fn run(
    shell: &LocalShell,
    size: (u16, u16),
    shared: &Arc<Shared>,
    sink: &mut dyn LocalSink,
) -> LocalEnd {
    match Session::start(shell, size, shared) {
        Ok(session) => session.serve(sink),
        Err(error) => LocalEnd::failed(&error),
    }
}

/// Dropping it, also in a panic of the sink, lets the other threads end.
struct Session {
    /// Closed when neither output nor an end can come any more.
    events: Receiver<Event>,
    input: Arc<Input>,
    shared: Arc<Shared>,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.input.end();
        self.shared.end();
    }
}

impl Session {
    fn start(shell: &LocalShell, size: (u16, u16), shared: &Arc<Shared>) -> io::Result<Self> {
        let program = Program::new(shell)?;
        let _ = shared.waker.set(Waker::new()?);
        let (output, console_output) = io::pipe()?;
        let (console_input, input) = io::pipe()?;
        // A slow sink stops the reading thread, and that stops the programs in the console.
        let (sender, events) = sync_channel(1);
        let session = Self {
            events,
            input: Arc::default(),
            shared: shared.clone(),
        };

        // After an error here the ends of the pipes and the session are dropped, and the
        // threads that have started end.
        let events = sender.clone();
        spawn("local-output", move || output::read(output, &events))?;
        let queue = session.input.clone();
        spawn("local-input", move || queue.write_to(input))?;
        let console = console::Start {
            program,
            size,
            input: console_input,
            output: console_output,
        };
        let (shared, queue) = (shared.clone(), session.input.clone());
        spawn("local-console", move || {
            console.run(&shared, &queue, &sender);
        })?;
        Ok(session)
    }

    fn serve(self, sink: &mut dyn LocalSink) -> LocalEnd {
        while let Ok(event) = self.events.recv() {
            match event {
                Event::Output(_) if self.shared.is_closed() => {}
                Event::Output(bytes) => self.input.reply(sink.on_output(&bytes)),
                Event::Failed(error) => return LocalEnd::failed(&error),
                Event::Ending { code, shell } => {
                    self.finish(&shell, sink);
                    return LocalEnd::Exited(code);
                }
            }
        }
        // Only if the thread of the console has gone in a panic.
        LocalEnd::Exited(None)
    }

    /// Reads the rest of the output while the console closes. After `close()` nobody
    /// needs it, but the console may wait until it is read.
    fn finish(&self, shell: &Process, sink: &mut dyn LocalSink) {
        let mut rest = 0;
        let mut last = Instant::now();
        while rest < MAX_REST && last.elapsed() < CLOSE_LIMIT {
            if last.elapsed() >= KILL_AFTER {
                shell.kill();
            }
            match self.events.recv_timeout(KILL_AFTER) {
                Ok(Event::Output(bytes)) if !self.shared.is_closed() => {
                    // Nobody is there to read the reply.
                    sink.on_output(&bytes);
                    rest += bytes.len();
                    last = Instant::now();
                }
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        // A program leaves the console a moment before it ends.
        if !shell.ends_within(KILL_AFTER) {
            shell.kill();
        }
    }
}

fn spawn(name: &str, run: impl FnOnce() + Send + 'static) -> io::Result<()> {
    let thread = thread::Builder::new().name(name.to_owned());
    thread.spawn(run).map(drop)
}
