use std::io::{self, Read as _};
use std::mem;
use std::os::windows::io::{
    AsRawHandle as _, BorrowedHandle, FromRawHandle, IntoRawHandle as _, OwnedHandle,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use alacritty_terminal::tty::{EventedReadWrite, Pty};
use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
use windows_sys::Win32::System::Threading::{TerminateProcess, WaitForSingleObject};

type Output = <Pty as EventedReadWrite>::Reader;

/// How long the closed console may stay silent before its output counts as complete.
/// Since Windows 11 24H2 the console closes in the background, and the library does not
/// tell the end of the pipe from an empty one.
const SILENCE: Duration = Duration::from_millis(250);
/// The same while the console is being closed.
const CLOSE_LIMIT: Duration = Duration::from_secs(5);

/// A pseudo console that another thread closes.
///
/// Closing (`ClosePseudoConsole`, when `Pty` is dropped) sends CTRL_CLOSE_EVENT to all
/// programs in the console. Before Windows 11 24H2 it waits until they have ended and the
/// last output is read. So the output has to be read meanwhile, or both wait for ever.
///
/// Dropping this gives the output up: the console then cannot write and ends.
pub(in crate::session) struct Ending {
    /// Missing only if the system has no handles left.
    output: Option<Output>,
    closed: Arc<AtomicBool>,
    /// Without it nobody can see the end of the shell or kill it.
    shell: Option<OwnedHandle>,
}

impl Ending {
    pub(in crate::session) fn of_an_ended_shell(pty: Pty) -> Self {
        Self::new(pty)
    }

    pub(in crate::session) fn of_a_running_shell(pty: Pty) -> Self {
        Self::new(pty)
    }

    fn new(mut pty: Pty) -> Self {
        // SAFETY: the library never closes this handle.
        let shell = unsafe { BorrowedHandle::borrow_raw(pty.child_watcher().raw_handle()) };
        let shell = shell.try_clone_to_owned().ok();
        let output = no_output().ok();
        let output = output.map(|empty| mem::replace(pty.reader(), empty));
        let closed = Arc::new(AtomicBool::new(false));
        let done = closed.clone();
        let thread = thread::Builder::new().name("close-console".to_owned());
        let _ = thread.spawn(move || {
            drop(pty);
            done.store(true, Ordering::Release);
        });
        Self {
            output,
            closed,
            shell,
        }
    }

    pub(in crate::session) fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.output
            .as_mut()
            .map_or(Ok(0), |output| output.read(buffer))
    }

    /// How long to wait for more output of an ended shell.
    pub(in crate::session) fn patience(&self) -> Duration {
        match self.closed.load(Ordering::Acquire) {
            true => SILENCE,
            false => CLOSE_LIMIT,
        }
    }

    /// The console is closed and the shell has gone.
    pub(in crate::session) fn is_over(&mut self) -> bool {
        // SAFETY: the handle is ours and open.
        let ended = |shell: &OwnedHandle| unsafe {
            WaitForSingleObject(shell.as_raw_handle(), 0) == WAIT_OBJECT_0
        };
        self.closed.load(Ordering::Acquire) && self.shell.as_ref().is_none_or(ended)
    }

    pub(in crate::session) fn kill(&self) {
        if let Some(shell) = &self.shell {
            // SAFETY: the handle is ours and open. It fails if the shell has just ended.
            unsafe { TerminateProcess(shell.as_raw_handle(), 1) };
        }
    }
}

/// Stands in for the output that is taken out of the terminal.
fn no_output() -> io::Result<Output> {
    let (read, _) = io::pipe()?;
    // SAFETY: the handle is open and has no other owner.
    let read = unsafe { FromRawHandle::from_raw_handle(read.into_raw_handle()) };
    Ok(Output::new(read, 1))
}
