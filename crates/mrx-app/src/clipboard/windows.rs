//! The clipboard of Windows.

use windows_sys::Win32::Foundation::HWND;

use super::Attempt;

pub const CF_UNICODETEXT: u32 = 13;

pub struct SystemClipboard;

impl SystemClipboard {
    pub fn new(_: HWND, _: &str) -> Self {
        Self
    }

    pub fn attempt(&mut self) -> Attempt {
        Attempt::Busy
    }
}
