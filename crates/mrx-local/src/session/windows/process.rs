//! The process of the shell.

use std::io;
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle, RawHandle};
use std::path::Path;
use std::ptr;
use std::time::Duration;

use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
use windows_sys::Win32::System::Threading::{
    CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess, InitializeProcThreadAttributeList,
    PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOEXW,
    TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
};

use super::super::options;
use super::command_line::{command_line, environment};
use super::console::Console;
use crate::shells::LocalShell;

/// A program in the form that Windows takes. All texts end with NUL.
pub(super) struct Program {
    path: Vec<u16>,
    command_line: Vec<u16>,
    environment: Vec<u16>,
    folder: Option<Vec<u16>>,
}

impl Program {
    pub(super) fn new(shell: &LocalShell) -> io::Result<Self> {
        options::check(&shell.program)?;
        Ok(Self {
            path: wide(&shell.program),
            command_line: command_line(&shell.program, &shell.args)?,
            environment: environment(std::env::vars_os(), options::TERM),
            folder: options::home().as_deref().map(wide),
        })
    }

    pub(super) fn start(mut self, console: &Console) -> io::Result<Process> {
        let mut attributes = Attributes::new(console)?;
        let mut startup = STARTUPINFOEXW::default();
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        // With no handles in the other fields: otherwise the shell could get the input and
        // output of this program and not the ones of the console.
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        startup.lpAttributeList = attributes.0.as_mut_ptr().cast();
        let folder = self.folder.as_ref();
        let mut started = PROCESS_INFORMATION::default();
        // SAFETY: every text ends with NUL, the environment with two. The structures and
        // the attributes live until the end of the call. No handle is inherited.
        let done = unsafe {
            CreateProcessW(
                self.path.as_ptr(),
                self.command_line.as_mut_ptr(),
                ptr::null(),
                ptr::null(),
                0,
                EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
                self.environment.as_ptr().cast(),
                folder.map_or(ptr::null(), |folder| folder.as_ptr()),
                &startup.StartupInfo,
                &mut started,
            )
        };
        if done == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: both handles are new and have no other owner.
        let (process, _thread) = unsafe {
            (
                OwnedHandle::from_raw_handle(started.hProcess),
                OwnedHandle::from_raw_handle(started.hThread),
            )
        };
        Ok(Process(process))
    }
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

/// A list with one attribute: the console of the new process. In words, because Windows
/// keeps pointers in it.
struct Attributes(Vec<usize>);

impl Attributes {
    fn new(console: &Console) -> io::Result<Self> {
        let mut size = 0;
        // SAFETY: without a list this only gives the size, as a failure.
        unsafe { InitializeProcThreadAttributeList(ptr::null_mut(), 1, 0, &mut size) };
        let mut list = vec![0usize; size.div_ceil(size_of::<usize>())];
        // SAFETY: the list has the size that Windows has asked for.
        let done =
            unsafe { InitializeProcThreadAttributeList(list.as_mut_ptr().cast(), 1, 0, &mut size) };
        if done == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut list = Self(list);
        // SAFETY: the list has room for one attribute. The value is the console itself and
        // not a pointer to it, and the console outlives the list.
        let done = unsafe {
            UpdateProcThreadAttribute(
                list.0.as_mut_ptr().cast(),
                0,
                PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
                console.raw() as *const _,
                size_of_val(&console.raw()),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        match done {
            0 => Err(io::Error::last_os_error()),
            _ => Ok(list),
        }
    }
}

impl Drop for Attributes {
    fn drop(&mut self) {
        // SAFETY: the list was initialized and is not used after this.
        unsafe { DeleteProcThreadAttributeList(self.0.as_mut_ptr().cast()) };
    }
}

/// A process that was started. Dropping it does not end the process.
pub(super) struct Process(OwnedHandle);

impl Process {
    pub(super) fn handle(&self) -> RawHandle {
        self.0.as_raw_handle()
    }

    /// Of a process that has ended.
    pub(super) fn exit_code(&self) -> Option<i32> {
        let mut code = 0;
        // SAFETY: the handle is open.
        let done = unsafe { GetExitCodeProcess(self.handle(), &mut code) };
        (done != 0).then_some(code.cast_signed())
    }

    pub(super) fn ends_within(&self, limit: Duration) -> bool {
        // SAFETY: the handle is open.
        unsafe { WaitForSingleObject(self.handle(), limit.as_millis() as u32) == WAIT_OBJECT_0 }
    }

    /// Does nothing if the process has ended.
    pub(super) fn kill(&self) {
        // SAFETY: the handle is open.
        unsafe { TerminateProcess(self.handle(), 1) };
    }
}
