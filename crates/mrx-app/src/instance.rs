//! Only one copy of the program uses a data folder. The second one shows the window of the
//! first and ends.

#[cfg(windows)]
mod windows;

use crate::strings;
#[cfg(all(test, windows))]
pub use windows::find_window;
#[cfg(windows)]
pub use windows::show_running_copy;

/// What to do when the data folder is in use, with the process that the folder names.
/// `show_error` gets a message if there is no window to show. Gives the exit code.
pub fn second_copy(pid: Option<u32>, show_error: impl FnOnce(&str)) -> i32 {
    if pid.is_some_and(show_running_copy) {
        return 0;
    }
    show_error(strings::DATA_FOLDER_IN_USE);
    1
}

/// The program is for Windows. Elsewhere it only has to build.
#[cfg(not(windows))]
pub fn show_running_copy(_pid: u32) -> bool {
    false
}

#[cfg(all(test, windows))]
mod tests;
