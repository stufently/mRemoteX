//! Where Windows looks for a DLL that the program loads by its name.

use std::io;

/// Only in `System32`, no longer next to the exe or in `PATH`. Otherwise a foreign
/// `conpty.dll`, which the terminal library looks for, would run in the process that has the
/// passwords. Call it before anything else: DLLs that are already loaded stay.
#[cfg(windows)]
pub fn only_system_dlls() -> io::Result<()> {
    use windows_sys::Win32::System::LibraryLoader::{
        LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
    };

    // SAFETY: the function only takes a number.
    match unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) } {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    }
}

#[cfg(not(windows))]
pub fn only_system_dlls() -> io::Result<()> {
    Ok(())
}

#[cfg(all(test, windows))]
pub mod tests;
