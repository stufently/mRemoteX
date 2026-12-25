//! Which letters a key has typed.

use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MAPVK_VK_TO_CHAR, MapVirtualKeyW, VK_PACKET,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{MSG, WM_CHAR};

/// The last key that the window has got.
#[derive(Clone, Copy)]
pub(super) struct Key {
    /// The window can be gone by now. Windows then finds no messages for it.
    pub(super) window: HWND,
    pub(super) letters: Letters,
}

/// How to know the letters of a key from those that another program has put into the queue.
#[derive(Clone, Copy)]
pub(super) enum Letters {
    /// They have the scan code of the key.
    ScanCode(u16),
    /// The key came from a program that gave no scan code. Such a key types one letter,
    /// and `TranslateMessage` copies `lparam` to it.
    One { lparam: LPARAM, is_packet: bool },
}

impl Key {
    /// `None` if the key types nothing.
    pub(super) fn new(message: &MSG) -> Option<Self> {
        let key = message.wParam as u16;
        let letters = match scan_code(message) {
            Some(scan_code) if key != VK_PACKET => Letters::ScanCode(scan_code),
            _ if key == VK_PACKET || types_letter(key) => Letters::One {
                lparam: message.lParam,
                is_packet: key == VK_PACKET,
            },
            _ => return None,
        };
        Some(Self {
            window: message.hwnd,
            letters,
        })
    }

    pub(super) fn has_typed(&self, letter: &MSG) -> bool {
        letter.message == WM_CHAR
            && letter.hwnd == self.window
            && match self.letters {
                Letters::ScanCode(code) => scan_code(letter) == Some(code),
                Letters::One { lparam, is_packet } => {
                    letter.lParam == lparam || is_packet && is_from_wine(letter, lparam)
                }
            }
    }

    pub(super) fn scan_code(&self) -> Option<u16> {
        match self.letters {
            Letters::ScanCode(code) => Some(code),
            Letters::One { .. } => None,
        }
    }
}

/// `None` for a key that a program has sent without a scan code.
fn scan_code(message: &MSG) -> Option<u16> {
    let code = (message.lParam >> 16 & 0x1ff) as u16;
    (code != 0).then_some(code)
}

/// Wine keeps the letter of `VK_PACKET` where the scan code belongs, and takes it out of
/// there for the message with the letter.
fn is_from_wine(letter: &MSG, key: LPARAM) -> bool {
    letter.wParam == usize::from((key >> 16) as u16) && letter.lParam == key & 0xffff
}

/// Not for Enter and other keys with a control character.
fn types_letter(key: u16) -> bool {
    // SAFETY: the function only takes numbers.
    let letter = unsafe { MapVirtualKeyW(key.into(), MAPVK_VK_TO_CHAR) };
    // The highest bit says that it is a dead key.
    letter & 0xffff >= 0x20
}
