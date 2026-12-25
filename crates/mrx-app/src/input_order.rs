//! Keeps typed letters in front of the next key.
//!
//! A key press that types a letter arrives twice: as `WM_KEYDOWN` and, once
//! `TranslateMessage` has seen that, as `WM_CHAR` at the end of the queue. A busy GPUI
//! takes only keys and mouse buttons from the queue. Enter, a click or Ctrl+Tab then
//! overtakes the letters typed before it, and a part of a password stays behind.
//!
//! A hook sees every message that leaves the queue. Before a key or a mouse button it
//! gives the window of the previous key the waiting letters of that key, even if the new
//! message is for another window. It knows them by the scan code, which
//! `TranslateMessage` copies from the key: a letter that another program has put into the
//! queue keeps its place. A program can also type without scan codes. Such a key has one
//! letter, with the same `lParam`.

use std::io;

#[cfg(windows)]
use hook::Hook;

/// Holds the protection of the thread that installed it. Dropping it ends it.
pub struct InputOrder {
    #[cfg(windows)]
    _hook: Hook,
}

/// Protects the windows of this thread. Call it before the first one opens.
pub fn install() -> io::Result<InputOrder> {
    Ok(InputOrder {
        #[cfg(windows)]
        _hook: Hook::install()?,
    })
}

/// The scan code of the key whose press is being handled, with bit 8 set for an
/// extended key. `None` if it is not known.
#[cfg(windows)]
pub fn last_scan_code() -> Option<u16> {
    hook::last_key()
}

#[cfg(not(windows))]
pub fn last_scan_code() -> Option<u16> {
    None
}

#[cfg(windows)]
mod hook;

#[cfg(all(test, windows))]
mod tests;
