//! The pseudo console and the thread that owns it.

use std::io::{self, PipeReader, PipeWriter};
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::ptr;
use std::sync::mpsc::SyncSender;

use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
use windows_sys::Win32::System::Console::{
    COORD, ClosePseudoConsole, CreatePseudoConsole, HPCON, ResizePseudoConsole,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects,
};

use super::super::{Shared, options};
use super::Event;
use super::input::Input;
use super::process::{Process, Program};

/// Wakes the thread of the console.
pub(in crate::session) struct Waker(OwnedHandle);

impl Waker {
    pub(super) fn new() -> io::Result<Self> {
        // SAFETY: no pointer is given. The event resets itself after one wait.
        let event = unsafe { CreateEventW(ptr::null(), 0, 0, ptr::null()) };
        if event.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the handle is new and has no other owner.
        Ok(Self(unsafe { OwnedHandle::from_raw_handle(event) }))
    }

    pub(in crate::session) fn wake(&self) {
        // SAFETY: the event is open. It cannot fail then.
        unsafe { SetEvent(self.0.as_raw_handle()) };
    }
}

/// What the thread of the console needs to start a shell.
pub(super) struct Start {
    pub(super) program: Program,
    pub(super) size: (u16, u16),
    pub(super) input: PipeReader,
    pub(super) output: PipeWriter,
}

impl Start {
    /// Runs the shell to its end and closes the console.
    pub(super) fn run(self, shared: &Shared, input: &Input, events: &SyncSender<Event>) {
        let (console, shell) = match self.start() {
            Ok(started) => started,
            Err(error) => {
                let _ = events.send(Event::Failed(error));
                return;
            }
        };
        let code = watch(&console, &shell, shared, input);
        // Tells about the end first: before Windows 11 24H2 closing takes as long as the
        // slowest program in the console.
        let _ = events.send(Event::Ending { code, shell });
        drop(console);
    }

    /// Closes our copies of the console's ends of the pipes. With them the output would
    /// never end.
    fn start(self) -> io::Result<(Console, Process)> {
        let console = Console::new(self.size, &self.input, &self.output)?;
        let shell = self.program.start(&console)?;
        Ok((console, shell))
    }
}

/// Passes the commands on until the shell has ended or the session is closed. Gives the
/// exit code of the shell.
fn watch(console: &Console, shell: &Process, shared: &Shared, input: &Input) -> Option<i32> {
    let waker = shared.waker.get()?;
    let handles = [shell.handle(), waker.0.as_raw_handle()];
    loop {
        let commands = shared.take();
        if commands.closed {
            return None;
        }
        if let Some(size) = commands.size {
            console.resize(size);
        }
        input.keys(commands.input);
        // SAFETY: both handles are open, and their number is right.
        let woken = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE) };
        match woken.wrapping_sub(WAIT_OBJECT_0) {
            0 => return shell.exit_code(),
            1 => {}
            // The system has refused to wait. There is no way to go on.
            _ => return None,
        }
    }
}

/// Dropping it sends CTRL_CLOSE_EVENT to every program in the console. Before Windows 11
/// 24H2 it then waits until they have ended and the output is read, so never do this on a
/// thread that has to read.
pub(super) struct Console(HPCON);

impl Console {
    fn new(size: (u16, u16), input: &PipeReader, output: &PipeWriter) -> io::Result<Self> {
        let mut console = 0;
        // SAFETY: the pipes are open, and the console makes copies of them.
        let result = unsafe {
            CreatePseudoConsole(
                coord(size),
                input.as_raw_handle(),
                output.as_raw_handle(),
                0,
                &mut console,
            )
        };
        match result {
            0.. => Ok(Self(console)),
            error => Err(io::Error::from_raw_os_error(error)),
        }
    }

    pub(super) fn raw(&self) -> HPCON {
        self.0
    }

    /// It fails if the process of the console has gone. Then the shell goes too, and the
    /// session ends by that.
    fn resize(&self, size: (u16, u16)) {
        // SAFETY: the console is open.
        unsafe { ResizePseudoConsole(self.0, coord(size)) };
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        // SAFETY: the console is open and is not used after this.
        unsafe { ClosePseudoConsole(self.0) };
    }
}

fn coord(size: (u16, u16)) -> COORD {
    let (cols, rows) = options::possible(size);
    COORD {
        X: cols as i16,
        Y: rows as i16,
    }
}

#[cfg(test)]
mod tests;
