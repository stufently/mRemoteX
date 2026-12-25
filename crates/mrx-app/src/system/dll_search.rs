//! Where Windows looks for a DLL that the program loads by its name.

use std::io;

/// Not written yet.
pub fn only_system_dlls() -> io::Result<()> {
    Ok(())
}

#[cfg(all(test, windows))]
pub mod tests;
