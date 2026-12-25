//! The `WH_GETMESSAGE` hook. Nothing here may panic: a panic cannot leave a function
//! that Windows calls, so it would end the program.

mod key;

use std::cell::Cell;
use std::io;
use std::ptr::null_mut;

use key::{Key, Letters};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, HC_ACTION, HHOOK, MSG, PEEK_MESSAGE_REMOVE_TYPE, PM_NOREMOVE,
    PM_QS_POSTMESSAGE, PM_REMOVE, PeekMessageW, PostQuitMessage, SetWindowsHookExW,
    UnhookWindowsHookEx, WH_GETMESSAGE, WM_CHAR, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_MBUTTONDBLCLK, WM_MBUTTONDOWN, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCMBUTTONDBLCLK,
    WM_NCMBUTTONDOWN, WM_NCRBUTTONDBLCLK, WM_NCRBUTTONDOWN, WM_NCXBUTTONDBLCLK, WM_NCXBUTTONDOWN,
    WM_QUIT, WM_RBUTTONDBLCLK, WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_XBUTTONDBLCLK, WM_XBUTTONDOWN,
};

thread_local! {
    /// One key is enough: the letters of earlier ones went out before it.
    static LAST_KEY: Cell<Option<Key>> = const { Cell::new(None) };
}

pub(super) fn last_key() -> Option<u16> {
    LAST_KEY.get()?.scan_code()
}

/// The handle is a raw pointer, so the hook stays on the thread that it works for.
pub(super) struct Hook(HHOOK);

impl Hook {
    pub(super) fn install() -> io::Result<Self> {
        // SAFETY: `on_message` has the signature of this kind of hook. A hook for one
        // thread of this process needs no module.
        let hook = unsafe {
            SetWindowsHookExW(
                WH_GETMESSAGE,
                Some(on_message),
                null_mut(),
                GetCurrentThreadId(),
            )
        };
        if hook.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(hook))
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: the handle is from `SetWindowsHookExW` and is given back once.
        unsafe { UnhookWindowsHookEx(self.0) };
        LAST_KEY.set(None);
    }
}

unsafe extern "system" fn on_message(code: i32, removal: WPARAM, message: LPARAM) -> LRESULT {
    // A program that only looks at a message will take it later.
    if code == HC_ACTION as i32 && removal as PEEK_MESSAGE_REMOVE_TYPE & PM_REMOVE != 0 {
        // SAFETY: with this code Windows passes a pointer to a message. The copy stays
        // the same whatever the window does with the letters.
        before_message(unsafe { *(message as *const MSG) });
    }
    // SAFETY: the values go on as they came. Windows ignores the first one.
    unsafe { CallNextHookEx(null_mut(), code, removal, message) }
}

fn before_message(message: MSG) {
    if message.message == WM_CHAR {
        took_letter(&message);
        return;
    }
    let is_key = matches!(message.message, WM_KEYDOWN | WM_SYSKEYDOWN);
    if !is_key && !is_mouse_press(message.message) {
        return;
    }
    // The message may be for another window: its letters still come first.
    if let Some(last_key) = LAST_KEY.get() {
        send_letters(last_key);
    }
    if is_key {
        LAST_KEY.set(Key::new(&message));
    }
}

/// The next letter without a scan code is not from the same key.
fn took_letter(letter: &MSG) {
    if let Some(key) = LAST_KEY.get()
        && matches!(key.letters, Letters::One { .. })
        && key.has_typed(letter)
    {
        LAST_KEY.set(None);
    }
}

/// Gives the window of `key` its letters from the start of the queue.
fn send_letters(key: Key) {
    // Every search finds WM_QUIT too, so look first and leave it where it is. It also
    // finds letters of child windows, which a dialog may want to see first.
    while let Some(letter) = find_letter(key.window, PM_NOREMOVE)
        && key.has_typed(&letter)
        && let Some(letter) = find_letter(key.window, PM_REMOVE)
    {
        if letter.message == WM_QUIT {
            // SAFETY: the function only takes a number.
            unsafe { PostQuitMessage(letter.wParam as i32) };
            return;
        }
        // Before the window gets it: it could take the next key meanwhile.
        took_letter(&letter);
        // SAFETY: the message came from the queue of this thread.
        unsafe { DispatchMessageW(&raw const letter) };
        if matches!(key.letters, Letters::One { .. }) {
            return;
        }
    }
}

fn find_letter(window: HWND, removal: PEEK_MESSAGE_REMOVE_TYPE) -> Option<MSG> {
    let mut message = MSG::default();
    let flags = removal | PM_QS_POSTMESSAGE;
    // SAFETY: the pointer is valid.
    let found = unsafe { PeekMessageW(&raw mut message, window, WM_CHAR, WM_CHAR, flags) };
    (found != 0).then_some(message)
}

fn is_mouse_press(message: u32) -> bool {
    matches!(
        message,
        WM_LBUTTONDOWN
            | WM_LBUTTONDBLCLK
            | WM_RBUTTONDOWN
            | WM_RBUTTONDBLCLK
            | WM_MBUTTONDOWN
            | WM_MBUTTONDBLCLK
            | WM_XBUTTONDOWN
            | WM_XBUTTONDBLCLK
            | WM_NCLBUTTONDOWN
            | WM_NCLBUTTONDBLCLK
            | WM_NCRBUTTONDOWN
            | WM_NCRBUTTONDBLCLK
            | WM_NCMBUTTONDOWN
            | WM_NCMBUTTONDBLCLK
            | WM_NCXBUTTONDOWN
            | WM_NCXBUTTONDBLCLK
    )
}
