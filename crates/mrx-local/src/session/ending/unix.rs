use std::io::{self, Read as _};
use std::time::Duration;

use alacritty_terminal::tty::{EventedPty as _, EventedReadWrite as _, Pty};
use rustix::process::{Pid, Signal, kill_process};

/// Dropping it hangs up the terminal and collects the shell.
pub(in crate::session) struct Ending {
    pty: Pty,
}

impl Ending {
    pub(in crate::session) fn of_an_ended_shell(pty: Pty) -> Self {
        Self { pty }
    }

    pub(in crate::session) fn of_a_running_shell(pty: Pty) -> Self {
        let ending = Self { pty };
        ending.send(Signal::HUP);
        ending
    }

    pub(in crate::session) fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.pty.reader().read(buffer)
    }

    /// How long to wait for more output of an ended shell. The system has all of it.
    pub(in crate::session) fn patience(&self) -> Duration {
        Duration::ZERO
    }

    pub(in crate::session) fn is_over(&mut self) -> bool {
        self.pty.next_child_event().is_some()
    }

    pub(in crate::session) fn kill(&self) {
        self.send(Signal::KILL);
    }

    /// Only while the shell is not collected: later its number may belong to another process.
    fn send(&self, signal: Signal) {
        if let Some(shell) = Pid::from_raw(self.pty.child().id() as i32) {
            let _ = kill_process(shell, signal);
        }
    }
}
