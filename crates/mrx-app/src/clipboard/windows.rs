//! The clipboard of Windows.

use gpui_kit::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{GlobalFree, HGLOBAL, HWND};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardOwner, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};

use super::Attempt;

/// `windows-sys` has it among the functions of OLE, which nothing here needs.
pub const CF_UNICODETEXT: u32 = 13;

pub fn handle(window: &Window) -> Option<HWND> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as HWND),
        _ => None,
    }
}

/// A text on its way to the clipboard. There is no `Debug`: it can be a secret.
pub struct SystemClipboard {
    /// Without a window, Windows does not promise to take anything.
    owner: HWND,
    text: Vec<u16>,
    /// The state of the clipboard that this copy may replace.
    sequence: u32,
}

impl SystemClipboard {
    /// `owner` is a window of this thread.
    pub fn new(owner: HWND, text: &str) -> Self {
        // Before the work on the text, which can be long: another program may copy meanwhile.
        // SAFETY: the function takes nothing.
        let sequence = unsafe { GetClipboardSequenceNumber() };
        // The first zero would end the text, and other programs expect these line ends.
        let text = text.replace('\0', " ").replace("\r\n", "\n");
        let text = text.replace('\n', "\r\n");
        Self {
            owner,
            text: text.encode_utf16().chain([0]).collect(),
            sequence,
        }
    }

    pub fn attempt(&mut self) -> Attempt {
        let Some(open) = OpenedClipboard::open(self.owner) else {
            return Attempt::Busy;
        };
        // Nobody else can change it from here on.
        if open.sequence() != self.sequence {
            return Attempt::Changed;
        }
        let done = Memory::with(&self.text).is_some_and(|text| open.replace(text, self.owner));
        // If only the old text went away, that was not another program.
        self.sequence = open.sequence();
        if done { Attempt::Done } else { Attempt::Busy }
    }
}

/// This program has the clipboard until it drops this.
struct OpenedClipboard;

impl OpenedClipboard {
    fn open(owner: HWND) -> Option<Self> {
        // SAFETY: a window that is gone makes this fail.
        // Not `then_some`: a value that is only built and dropped closes the clipboard too.
        (unsafe { OpenClipboard(owner) } != 0).then(|| Self)
    }

    fn sequence(&self) -> u32 {
        // SAFETY: the function takes nothing.
        unsafe { GetClipboardSequenceNumber() }
    }

    /// Tells if the text is there now.
    fn replace(&self, text: Memory, owner: HWND) -> bool {
        // SAFETY: the clipboard is open. It owns the memory if it has taken it, and only
        // then nothing else frees it.
        unsafe {
            if EmptyClipboard() == 0 || SetClipboardData(CF_UNICODETEXT, text.0).is_null() {
                return false;
            }
            std::mem::forget(text);
            GetClipboardOwner() == owner && IsClipboardFormatAvailable(CF_UNICODETEXT) != 0
        }
    }
}

impl Drop for OpenedClipboard {
    fn drop(&mut self) {
        // SAFETY: this thread has opened it.
        unsafe { CloseClipboard() };
    }
}

/// Memory in the form that the clipboard takes.
struct Memory(HGLOBAL);

impl Memory {
    fn with(text: &[u16]) -> Option<Self> {
        // SAFETY: the new memory has the size of `text` and is written while it is locked.
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, size_of_val(text));
            if memory.is_null() {
                return None;
            }
            let memory = Self(memory);
            let start = GlobalLock(memory.0);
            if start.is_null() {
                return None;
            }
            start
                .cast::<u16>()
                .copy_from_nonoverlapping(text.as_ptr(), text.len());
            GlobalUnlock(memory.0);
            Some(memory)
        }
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        // SAFETY: the clipboard has not taken it.
        unsafe { GlobalFree(self.0) };
    }
}
