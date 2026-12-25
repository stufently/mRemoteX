//! Finds the window of another copy.

use std::ptr::null_mut;
#[cfg(test)]
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetWindow, GetWindowThreadProcessId, IsWindowVisible,
};
use windows_sys::core::BOOL;

#[cfg(test)]
pub(super) const WAIT_FOR_WINDOW: Duration = Duration::from_secs(5);

/// Not written yet.
pub fn show_running_copy(_pid: u32) -> bool {
    false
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
