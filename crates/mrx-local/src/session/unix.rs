//! A shell in a pseudo terminal of Unix. Here only the tests use it.
//!
//! The thread of the session reads the output of the shell and writes to it.

use std::io::{self, ErrorKind, Read, Write as _};
use std::process::ExitStatus;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use alacritty_terminal::event::OnResize as _;
use alacritty_terminal::tty::{self, ChildEvent, EventedPty as _, EventedReadWrite as _, Pty};
use polling::{Event, Events, PollMode, Poller};

use super::outgoing::Outgoing;
use super::{CLOSE_LIMIT, KILL_AFTER, LocalEnd, LocalSink, MAX_OUTPUT, MAX_REST, Shared};
use crate::shells::LocalShell;

/// How often to look again where the system cannot wake the thread.
const PAUSE: Duration = Duration::from_millis(10);

mod ending;
mod start;

use ending::Ending;
use start::{start_options, window_size};

pub(super) struct Waker(Arc<Poller>);

impl Waker {
    pub(super) fn wake(&self) {
        // Fails only if the system refuses to post an event to its own queue.
        let _ = self.0.notify();
    }
}

pub(super) fn run(
    shell: &LocalShell,
    size: (u16, u16),
    shared: &Shared,
    sink: &mut dyn LocalSink,
) -> LocalEnd {
    match Session::start(shell, size, shared) {
        Ok(session) => session.serve(sink),
        Err(error) => LocalEnd::failed(&error),
    }
}

struct Session<'a> {
    pty: Pty,
    poller: Arc<Poller>,
    shared: &'a Shared,
    outgoing: Outgoing,
    /// The poller also tells when the shell can take more input.
    writing: bool,
    buffer: Vec<u8>,
}

impl<'a> Session<'a> {
    fn start(shell: &LocalShell, size: (u16, u16), shared: &'a Shared) -> io::Result<Self> {
        let poller = Arc::new(Poller::new()?);
        let mut pty = tty::new(&start_options(shell)?, window_size(size), 0)?;
        // SAFETY: `finish` and `close` deregister the terminal before it goes away. After
        // an error or a panic it closes its files, and the poller goes with it.
        unsafe { pty.register(&poller, Event::readable(0), PollMode::Level)? };
        // From now on commands wake the poller. Earlier ones are seen before the first wait.
        let _ = shared.waker.set(Waker(poller.clone()));
        Ok(Self {
            pty,
            poller,
            shared,
            outgoing: Outgoing::default(),
            writing: false,
            buffer: vec![0; MAX_OUTPUT],
        })
    }

    fn serve(mut self, sink: &mut dyn LocalSink) -> LocalEnd {
        loop {
            let commands = self.shared.take();
            if commands.closed {
                return self.close();
            }
            if let Some(ChildEvent::Exited(status)) = self.pty.next_child_event() {
                return self.finish(status, sink);
            }
            if let Some(size) = commands.size {
                self.pty.on_resize(window_size(size));
            }
            self.outgoing.input(commands.input);
            let result = match (self.write(), self.read(sink)) {
                (Ok(true), _) | (_, Ok(true)) => Ok(()),
                (Ok(false), Ok(false)) => self.wait(),
                (Err(error), _) | (_, Err(error)) => Err(error),
            };
            if result.is_err() {
                // The shell has closed its terminal. Its end comes next.
                thread::sleep(PAUSE);
            }
        }
    }

    /// Writes once. Gives false if there was nothing to write or no room.
    fn write(&mut self) -> io::Result<bool> {
        let bytes = self.outgoing.next();
        if bytes.is_empty() {
            return Ok(false);
        }
        let written = or_nothing(self.pty.writer().write(bytes))?;
        self.outgoing.wrote(written);
        Ok(written > 0)
    }

    /// Reads once. Gives false if there was no output.
    fn read(&mut self, sink: &mut dyn LocalSink) -> io::Result<bool> {
        let read = or_nothing(self.pty.reader().read(&mut self.buffer))?;
        if read > 0 {
            self.outgoing.reply(sink.on_output(&self.buffer[..read]));
        }
        Ok(read > 0)
    }

    /// Waits for output, a command, the end of the shell or room for input.
    fn wait(&mut self) -> io::Result<()> {
        let writing = !self.outgoing.next().is_empty();
        if writing != self.writing {
            let interest = Event::new(0, true, writing);
            self.pty
                .reregister(&self.poller, interest, PollMode::Level)?;
            self.writing = writing;
        }
        // All sources are looked at after every event, so it does not matter which one.
        self.poller.wait(&mut Events::new(), None)?;
        Ok(())
    }

    /// The shell has ended by itself: reads the rest of the output.
    fn finish(mut self, status: Option<ExitStatus>, sink: &mut dyn LocalSink) -> LocalEnd {
        let _ = self.pty.deregister(&self.poller);
        let mut ending = Ending::new(self.pty);
        let mut rest = 0;
        while rest < MAX_REST && !self.shared.is_closed() {
            match or_nothing(ending.read(&mut self.buffer)) {
                // The system has all of it already.
                Ok(0) | Err(_) => break,
                Ok(read) => {
                    // Nobody is there to read the reply.
                    sink.on_output(&self.buffer[..read]);
                    rest += read;
                }
            }
        }
        LocalEnd::Exited(status.and_then(|status| status.code()))
    }

    /// `close()` was called: ends the shell, nobody needs its output.
    fn close(mut self) -> LocalEnd {
        let _ = self.pty.deregister(&self.poller);
        let mut ending = Ending::new(self.pty);
        ending.hang_up();
        let start = Instant::now();
        let mut killed = false;
        while !ending.is_over() && start.elapsed() < CLOSE_LIMIT {
            if !killed && start.elapsed() >= KILL_AFTER {
                ending.kill();
                killed = true;
            }
            if !matches!(or_nothing(ending.read(&mut self.buffer)), Ok(read) if read > 0) {
                thread::sleep(PAUSE);
            }
        }
        LocalEnd::Exited(None)
    }
}

/// Nothing to read or no room to write is not an error.
fn or_nothing(result: io::Result<usize>) -> io::Result<usize> {
    match result {
        Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {
            Ok(0)
        }
        result => result,
    }
}
