//! A window that notes what it gets, and the queue of its thread.

use std::cell::RefCell;
use std::io;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MAPVK_VK_TO_VSC, MapVirtualKeyW, VK_A, VK_RETURN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_WNDPROC, MSG,
    PEEK_MESSAGE_REMOVE_TYPE, PM_REMOVE, PeekMessageW, PostMessageW, SetWindowLongPtrW,
    TranslateMessage, WM_CHAR, WM_KEYDOWN, WM_QUIT, WS_CHILD, WS_POPUP,
};
use windows_sys::w;

thread_local! {
    static SEEN: RefCell<Vec<(HWND, String)>> = const { RefCell::new(Vec::new()) };
}

/// Notes keys and letters like GPUI, which drops control characters. Half of a pair is
/// noted as a number.
unsafe extern "system" fn record(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let letter = char::from_u32(wparam as u32);
    let event = match (message, letter) {
        (WM_KEYDOWN, _) if wparam == usize::from(VK_RETURN) => Some("key enter".to_owned()),
        (WM_CHAR, None) => Some(format!("char {wparam:x}")),
        (WM_CHAR, Some(letter)) if !letter.is_control() => Some(format!("char {letter}")),
        _ => None,
    };
    if let Some(event) = event {
        SEEN.with_borrow_mut(|seen| seen.push((window, event)));
        return 0;
    }
    // SAFETY: Windows gave these values to this window procedure.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// What a key message says about its key.
pub fn key_lparam(key: u16) -> LPARAM {
    // SAFETY: the function only takes numbers.
    let scan_code = unsafe { MapVirtualKeyW(key.into(), MAPVK_VK_TO_VSC) };
    assert_ne!(scan_code, 0);
    1 | (scan_code as LPARAM) << 16
}

pub fn scan_bits(lparam: LPARAM) -> LPARAM {
    lparam >> 16 & 0x1ff
}

pub fn peek(window: HWND, range: (u32, u32), flags: PEEK_MESSAGE_REMOVE_TYPE) -> Option<MSG> {
    let mut message = MSG::default();
    // SAFETY: the pointer is valid.
    let found = unsafe { PeekMessageW(&raw mut message, window, range.0, range.1, flags) } != 0;
    found.then_some(message)
}

/// Like the loops of GPUI.
pub fn process(message: &MSG) {
    // SAFETY: the message came from the queue of this thread.
    unsafe {
        TranslateMessage(message);
        DispatchMessageW(message);
    }
}

pub struct RecordingWindow(pub HWND);

impl RecordingWindow {
    pub fn new() -> Self {
        Self::open(WS_POPUP, null_mut())
    }

    pub fn child(&self) -> Self {
        Self::open(WS_CHILD, self.0)
    }

    pub fn open(style: u32, parent: HWND) -> Self {
        // SAFETY: the class belongs to the system, the strings end with NUL, and
        // `record` has the signature of a window procedure.
        unsafe {
            let window = CreateWindowExW(
                0,
                w!("STATIC"),
                w!("mRemoteX test"),
                style,
                0,
                0,
                100,
                100,
                parent,
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!window.is_null(), "{}", io::Error::last_os_error());
            let record = record as unsafe extern "system" fn(_, _, _, _) -> _;
            SetWindowLongPtrW(window, GWLP_WNDPROC, record as usize as isize);
            Self(window)
        }
    }

    pub fn post(&self, message: u32, wparam: WPARAM, lparam: LPARAM) {
        // SAFETY: none of the messages here carries a pointer.
        let posted = unsafe { PostMessageW(self.0, message, wparam, lparam) };
        assert_ne!(posted, 0, "{}", io::Error::last_os_error());
    }

    pub fn post_key(&self, key: u16) {
        self.post(WM_KEYDOWN, key.into(), key_lparam(key));
    }

    /// A letter as if `key` had typed it.
    pub fn post_letter(&self, letter: char, key: u16) {
        self.post(WM_CHAR, letter as usize, key_lparam(key));
    }

    /// The window handles the A key. The letter is left in the queue, as Windows made it.
    pub fn press_and_translate_a(&self) {
        self.post_key(VK_A);
        let key = self.peek_only(WM_KEYDOWN);
        assert_eq!(key.wParam, usize::from(VK_A));
        // SAFETY: the message came from the queue of this thread.
        assert_ne!(unsafe { TranslateMessage(&raw const key) }, 0);
    }

    pub fn peek_only(&self, message: u32) -> MSG {
        peek(self.0, (message, message), PM_REMOVE).expect("no such message")
    }

    pub fn seen(&self) -> Vec<String> {
        SEEN.with_borrow(|seen| {
            let own = seen.iter().filter(|(window, _)| *window == self.0);
            own.map(|(_, event)| event.clone()).collect()
        })
    }

    pub fn run_loop(&self) {
        while let Some(message) = peek(self.0, (0, 0), PM_REMOVE) {
            assert_ne!(message.message, WM_QUIT);
            process(&message);
        }
    }

    /// The exit code, if the program was told to quit.
    pub fn quit_code(&self) -> Option<usize> {
        while let Some(message) = peek(null_mut(), (0, 0), PM_REMOVE) {
            if message.message == WM_QUIT {
                return Some(message.wParam);
            }
        }
        None
    }
}

impl Drop for RecordingWindow {
    fn drop(&mut self) {
        // SAFETY: the window belongs to this thread.
        unsafe { DestroyWindow(self.0) };
    }
}
