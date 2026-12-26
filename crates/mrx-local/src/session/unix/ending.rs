//! The end of a pseudo terminal. It must not block for ever, whatever the shell does.

use std::io::{self, Read as _};

use alacritty_terminal::tty::{EventedPty as _, EventedReadWrite as _, Pty};
use rustix::process::{Pid, Signal, kill_process};

/// Dropping it hangs up the terminal and collects the shell.
pub(super) struct Ending {
    pty: Pty,
}

impl Ending {
    pub(super) fn new(pty: Pty) -> Self {
        Self { pty }
    }

    pub(super) fn hang_up(&self) {
        self.send(Signal::HUP);
    }

    pub(super) fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.pty.reader().read(buffer)
    }

    pub(super) fn is_over(&mut self) -> bool {
        self.pty.next_child_event().is_some()
    }

    pub(super) fn kill(&self) {
        self.send(Signal::KILL);
    }

    /// Only while the shell is not collected: later its number may belong to another process.
    fn send(&self, signal: Signal) {
        if let Some(shell) = Pid::from_raw(self.pty.child().id() as i32) {
            let _ = kill_process(shell, signal);
        }
    }
}
