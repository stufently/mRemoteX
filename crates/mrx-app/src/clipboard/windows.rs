//! The clipboard of Windows.

use gpui_kit::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{GlobalFree, HGLOBAL, HWND};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardOwner, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};

use super::Attempt;

/// `windows-sys` has it among the functions of OLE, which nothing here needs.
pub const CF_UNICODETEXT: u32 = 13;

pub type Handle = HWND;

pub fn handle(window: &Window) -> Option<Handle> {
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
pub struct OpenedClipboard;

impl OpenedClipboard {
    pub fn open(owner: HWND) -> Option<Self> {
        // SAFETY: a window that is gone makes this fail.
        // Not `then_some`: a value that is only built and dropped closes the clipboard too.
        (unsafe { OpenClipboard(owner) } != 0).then(|| Self)
    }

    pub fn sequence(&self) -> u32 {
        sequence()
    }

    pub fn empty(&self) -> bool {
        // SAFETY: the clipboard is open.
        unsafe { EmptyClipboard() != 0 }
    }

    /// Adds one format to what is there. Tells if the clipboard has taken it.
    pub fn set(&self, format: u32, data: Memory) -> bool {
        // SAFETY: the clipboard is open. It owns the memory if it has taken it, and only
        // then nothing else frees it.
        let taken = unsafe { !SetClipboardData(format, data.0).is_null() };
        if taken {
            std::mem::forget(data);
        }
        taken
    }

    /// Tells if the text is there now.
    fn replace(&self, text: Memory, wanted: HWND) -> bool {
        // SAFETY: the function takes a number.
        let is_there = || unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) != 0 };
        self.empty() && self.set(CF_UNICODETEXT, text) && owner() == wanted && is_there()
    }
}

/// Another number after every change of the clipboard.
pub fn sequence() -> u32 {
    // SAFETY: the function takes nothing.
    unsafe { GetClipboardSequenceNumber() }
}

/// The window that has put there what is there.
pub fn owner() -> HWND {
    // SAFETY: the function takes nothing.
    unsafe { GetClipboardOwner() }
}

impl Drop for OpenedClipboard {
    fn drop(&mut self) {
        // SAFETY: this thread has opened it.
        unsafe { CloseClipboard() };
    }
}

/// Memory in the form that the clipboard takes.
pub struct Memory(HGLOBAL);

impl Memory {
    pub fn with<T: Copy>(data: &[T]) -> Option<Self> {
        // SAFETY: the new memory has the size of `data` and is written while it is locked.
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, size_of_val(data));
            if memory.is_null() {
                return None;
            }
            let memory = Self(memory);
            let start = GlobalLock(memory.0);
            if start.is_null() {
                return None;
            }
            start
                .cast::<T>()
                .copy_from_nonoverlapping(data.as_ptr(), data.len());
            GlobalUnlock(memory.0);
            Some(memory)
        }
    }

    /// Windows can give more than was asked for, and nobody has written to the rest: it must
    /// not become a slice. The compiler may not leave out these writes.
    fn wipe(&self) {
        // SAFETY: the memory has the size that Windows tells and is written while it is locked.
        unsafe {
            let start = GlobalLock(self.0).cast::<u8>();
            if !start.is_null() {
                for offset in 0..GlobalSize(self.0) {
                    start.add(offset).write_volatile(0);
                }
                GlobalUnlock(self.0);
            }
        }
    }
}

impl Drop for Memory {
    /// It can be a password, so nothing of it stays.
    fn drop(&mut self) {
        // SAFETY: the clipboard has not taken it.
        unsafe {
            self.wipe();
            GlobalFree(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_can_be_wiped() {
        let memory = Memory::with(&[7_u8; 5]).unwrap();
        let read = || {
            // SAFETY: `with` has written five bytes, which are read while they are locked.
            unsafe {
                let start = GlobalLock(memory.0).cast::<[u8; 5]>();
                assert!(!start.is_null());
                let bytes = start.read();
                GlobalUnlock(memory.0);
                bytes
            }
        };
        assert_eq!(read(), [7; 5]);
        memory.wipe();
        assert_eq!(read(), [0; 5]);
    }
}
