//! Finds the window of another copy and brings it to the front.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::process;
use std::ptr::null_mut;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_TIMEOUT};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetLastActivePopup, GetWindow, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, SW_RESTORE, SetForegroundWindow, ShowWindowAsync,
};
use windows_sys::core::BOOL;

const PROGRAM: &str = "mRemoteX.exe";
/// The first copy may have been started a moment ago and have no window yet.
pub(super) const WAIT_FOR_WINDOW: Duration = Duration::from_secs(5);
const LOOK_AGAIN_MS: u32 = 100;

/// Shows the window of the running copy. `false`: no window was found. The number can be
/// from another computer or account, or belong to another program by now.
pub fn show_running_copy(pid: u32) -> bool {
    if pid == process::id() {
        return false;
    }
    let Some(copy) = Process::open(pid).filter(Process::is_mremotex) else {
        return false;
    };
    let start = Instant::now();
    loop {
        if let Some(window) = find_window(pid) {
            show(window);
            return true;
        }
        if start.elapsed() >= WAIT_FOR_WINDOW || copy.ends_within(LOOK_AGAIN_MS) {
            return false;
        }
    }
}

/// While this is open, no other process gets the number.
struct Process(HANDLE);

impl Process {
    fn open(pid: u32) -> Option<Self> {
        let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
        // SAFETY: the function only takes numbers.
        let handle = unsafe { OpenProcess(access, 0, pid) };
        // Not `then_some`: it would build a value for no handle too, and drop it.
        (!handle.is_null()).then(|| Self(handle))
    }

    fn is_mremotex(&self) -> bool {
        // The longest path that Windows knows.
        let mut path = vec![0_u16; 1 << 15];
        let mut length = path.len() as u32;
        // SAFETY: the handle is open, and `length` is the size of `path`.
        let found = unsafe {
            QueryFullProcessImageNameW(
                self.0,
                PROCESS_NAME_WIN32,
                path.as_mut_ptr(),
                &raw mut length,
            )
        };
        let path = PathBuf::from(OsString::from_wide(&path[..length as usize]));
        let name = path.file_name();
        found != 0 && name.is_some_and(|name| name.eq_ignore_ascii_case(PROGRAM))
    }

    /// Waits that long, or until the process ends.
    fn ends_within(&self, milliseconds: u32) -> bool {
        // SAFETY: the handle is open.
        unsafe { WaitForSingleObject(self.0, milliseconds) != WAIT_TIMEOUT }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and is closed once.
        unsafe { CloseHandle(self.0) };
    }
}

struct Search {
    pid: u32,
    window: HWND,
}

/// The front one of the visible windows that belong to no other window. GPUI also has a
/// hidden one.
pub fn find_window(pid: u32) -> Option<HWND> {
    let mut search = Search {
        pid,
        window: null_mut(),
    };
    // SAFETY: `look_at` has the signature that Windows wants, and it is called only until
    // this returns.
    unsafe { EnumWindows(Some(look_at), &raw mut search as LPARAM) };
    (!search.window.is_null()).then_some(search.window)
}

/// Gives 0 to end the search.
unsafe extern "system" fn look_at(window: HWND, search: LPARAM) -> BOOL {
    // SAFETY: the pointer is from `find_window`, which waits and does not use it meanwhile.
    let search = unsafe { &mut *(search as *mut Search) };
    let mut pid = 0;
    // SAFETY: the pointer is valid. A window that is gone is an error and nothing more.
    let is_main = unsafe {
        GetWindowThreadProcessId(window, &raw mut pid);
        pid == search.pid && IsWindowVisible(window) != 0 && GetWindow(window, GW_OWNER).is_null()
    };
    if is_main {
        search.window = window;
    }
    (!is_main).into()
}

/// Windows lets a program that the user has just started change the front window. If it
/// refuses, the button on the taskbar flashes.
fn show(window: HWND) {
    // SAFETY: a window that is gone is an error and nothing more. None of these calls waits
    // for the other copy, which may be busy.
    unsafe {
        if IsIconic(window) != 0 {
            ShowWindowAsync(window, SW_RESTORE);
        }
        // An open dialog, such as the choice of a file, gets the keys and not the window
        // behind it.
        SetForegroundWindow(GetLastActivePopup(window));
    }
}
