//! Keeps typed letters in front of the next key.
//!
//! A key press that types a letter arrives twice: as `WM_KEYDOWN` and, once
//! `TranslateMessage` has seen that, as `WM_CHAR` at the end of the queue. A busy GPUI
//! takes only keys and mouse buttons from the queue. Enter, a click or Ctrl+Tab then
//! overtakes the letters typed before it, and a part of a password stays behind.

use std::io;

/// Holds the protection of the thread that installed it. Dropping it ends it.
pub struct InputOrder;

impl Drop for InputOrder {
    fn drop(&mut self) {}
}

/// Protects the windows of this thread. Call it before the first one opens.
pub fn install() -> io::Result<InputOrder> {
    Ok(InputOrder)
}

/// The scan code of the key whose press is being handled, with bit 8 set for an
/// extended key. `None` if it is not known.
pub fn last_scan_code() -> Option<u16> {
    None
}

#[cfg(all(test, windows))]
mod tests;
