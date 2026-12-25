use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC,
    MapVirtualKeyW, SendInput, VK_A, VK_B, VK_RETURN, VK_X,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_WNDPROC,
    GetForegroundWindow, MSG, PEEK_MESSAGE_REMOVE_TYPE, PM_NOREMOVE, PM_QS_INPUT,
    PM_QS_POSTMESSAGE, PM_REMOVE, PeekMessageW, PostMessageW, PostQuitMessage, SetForegroundWindow,
    SetWindowLongPtrW, TranslateMessage, WM_CHAR, WM_KEYDOWN, WM_LBUTTONDOWN, WM_QUIT, WS_POPUP,
    WS_VISIBLE,
};
use windows_sys::w;

use super::*;

const TIMEOUT: Duration = Duration::from_secs(5);

thread_local! {
    static SEEN: RefCell<Vec<(HWND, String)>> = const { RefCell::new(Vec::new()) };
}

/// Notes keys and letters like GPUI, which drops control characters.
unsafe extern "system" fn record(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let letter = char::from_u32(wparam as u32).filter(|c| !c.is_control());
    let event = match (message, letter) {
        (WM_KEYDOWN, _) if wparam == usize::from(VK_RETURN) => Some("key enter".to_owned()),
        (WM_CHAR, Some(letter)) => Some(format!("char {letter}")),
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
fn key_lparam(key: u16) -> LPARAM {
    // SAFETY: the function only takes numbers.
    let scan_code = unsafe { MapVirtualKeyW(key.into(), MAPVK_VK_TO_VSC) };
    assert_ne!(scan_code, 0);
    1 | (scan_code as LPARAM) << 16
}

fn scan_bits(lparam: LPARAM) -> LPARAM {
    lparam >> 16 & 0x1ff
}

fn peek(window: HWND, range: (u32, u32), flags: PEEK_MESSAGE_REMOVE_TYPE) -> Option<MSG> {
    let mut message = MSG::default();
    // SAFETY: the pointer is valid.
    let found = unsafe { PeekMessageW(&raw mut message, window, range.0, range.1, flags) } != 0;
    found.then_some(message)
}

/// Like the loops of GPUI.
fn process(message: &MSG) {
    // SAFETY: the message came from the queue of this thread.
    unsafe {
        TranslateMessage(message);
        DispatchMessageW(message);
    }
}

struct RecordingWindow(HWND);

impl RecordingWindow {
    fn new() -> Self {
        Self::open(WS_POPUP)
    }

    fn open(style: u32) -> Self {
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
                null_mut(),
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

    fn post(&self, message: u32, wparam: WPARAM, lparam: LPARAM) {
        // SAFETY: none of the messages here carries a pointer.
        let posted = unsafe { PostMessageW(self.0, message, wparam, lparam) };
        assert_ne!(posted, 0, "{}", io::Error::last_os_error());
    }

    fn post_key(&self, key: u16) {
        self.post(WM_KEYDOWN, key.into(), key_lparam(key));
    }

    /// A letter as if `key` had typed it.
    fn post_letter(&self, letter: char, key: u16) {
        self.post(WM_CHAR, letter as usize, key_lparam(key));
    }

    /// The window handles the A key. The letter is left in the queue, as Windows made it.
    fn press_and_translate_a(&self) {
        self.post_key(VK_A);
        let key = self.peek_only(WM_KEYDOWN);
        assert_eq!(key.wParam, usize::from(VK_A));
        // SAFETY: the message came from the queue of this thread.
        assert_ne!(unsafe { TranslateMessage(&raw const key) }, 0);
    }

    fn peek_only(&self, message: u32) -> MSG {
        peek(self.0, (message, message), PM_REMOVE).expect("no such message")
    }

    fn seen(&self) -> Vec<String> {
        SEEN.with_borrow(|seen| {
            let own = seen.iter().filter(|(window, _)| *window == self.0);
            own.map(|(_, event)| event.clone()).collect()
        })
    }

    fn run_loop(&self) {
        while let Some(message) = peek(self.0, (0, 0), PM_REMOVE) {
            assert_ne!(message.message, WM_QUIT);
            process(&message);
        }
    }

    /// The exit code, if the program was told to quit.
    fn quit_code(&self) -> Option<usize> {
        while let Some(message) = peek(null_mut(), (0, 0), PM_REMOVE) {
            if message.message == WM_QUIT {
                return Some(message.wParam);
            }
        }
        None
    }

    /// Types "ab" and Enter while the thread is busy, then does what GPUI does after
    /// 10 ms of work: takes only input, then everything else.
    fn type_line_under_load(&self) -> Vec<String> {
        let before = self.seen().len();
        let input = [VK_A, VK_B, VK_RETURN]
            .into_iter()
            .flat_map(|key| [(key, 0), (key, KEYEVENTF_KEYUP)])
            .map(|(key, flags)| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: key,
                        wScan: (key_lparam(key) >> 16) as u16,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            })
            .collect::<Vec<_>>();
        // SAFETY: the pointer, the number and the size describe `input`.
        let sent = unsafe {
            SendInput(
                input.len() as u32,
                input.as_ptr(),
                size_of::<INPUT>() as i32,
            )
        };
        assert_eq!(sent as usize, input.len(), "{}", io::Error::last_os_error());

        let start = Instant::now();
        while !self.seen()[before..]
            .iter()
            .any(|event| event == "key enter")
        {
            assert!(start.elapsed() < TIMEOUT, "the keys did not arrive");
            sleep(Duration::from_millis(20));
            while let Some(message) = peek(null_mut(), (0, 0), PM_REMOVE | PM_QS_INPUT) {
                process(&message);
            }
        }
        self.run_loop();
        self.seen().split_off(before)
    }

    fn wait_for_keyboard(&self) {
        let start = Instant::now();
        // SAFETY: the window belongs to this thread; the others take nothing.
        while unsafe { GetForegroundWindow() != self.0 || GetFocus() != self.0 } {
            assert!(start.elapsed() < TIMEOUT, "needs an interactive desktop");
            unsafe { SetForegroundWindow(self.0) };
            self.run_loop();
            sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for RecordingWindow {
    fn drop(&mut self) {
        // SAFETY: the window belongs to this thread.
        unsafe { DestroyWindow(self.0) };
    }
}

#[test]
fn typed_line_keeps_its_order_under_load() {
    let window = RecordingWindow::open(WS_POPUP | WS_VISIBLE);
    window.wait_for_keyboard();
    let unprotected = window.type_line_under_load();
    println!("without protection: {unprotected:?}");
    let _order = install().unwrap();
    let typed = window.type_line_under_load();
    assert_eq!(
        typed,
        ["char a", "char b", "key enter"],
        "without protection: {unprotected:?}"
    );
}

/// The protection knows a letter by this.
#[test]
fn a_letter_has_the_scan_code_of_its_key() {
    let window = RecordingWindow::new();
    window.press_and_translate_a();
    let letter = window.peek_only(WM_CHAR);
    assert_eq!(letter.wParam, 'a' as usize);
    assert_eq!(scan_bits(letter.lParam), scan_bits(key_lparam(VK_A)));
}

#[test]
fn letters_in_the_queue_come_before_the_next_key() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.press_and_translate_a();
    window.post_key(VK_RETURN);
    // The filter takes the key before the letters, like PM_QS_INPUT in GPUI.
    let key = window.peek_only(WM_KEYDOWN);
    assert_eq!(key.wParam, usize::from(VK_RETURN));
    assert_eq!(window.seen(), ["char a"]);
}

/// GPUI adds flags like these to `PM_REMOVE`.
#[test]
fn queue_flags_do_not_turn_the_protection_off() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.press_and_translate_a();
    window.post_key(VK_RETURN);
    let flags = PM_REMOVE | PM_QS_POSTMESSAGE;
    assert!(peek(window.0, (WM_KEYDOWN, WM_KEYDOWN), flags).is_some());
    assert_eq!(window.seen(), ["char a"]);
}

/// An emoji comes as two messages of one key.
#[test]
fn all_letters_of_a_key_come_before_the_next_key() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.press_and_translate_a();
    window.post_letter('b', VK_A);
    window.post_key(VK_RETURN);
    window.peek_only(WM_KEYDOWN);
    assert_eq!(window.seen(), ["char a", "char b"]);
}

#[test]
fn a_letter_queued_after_enter_stays_after_it() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.post_key(VK_RETURN);
    window.post_letter('x', VK_X);
    window.run_loop();
    assert_eq!(window.seen(), ["key enter", "char x"]);
}

#[test]
fn a_letter_of_another_key_stops_the_search() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.press_and_translate_a();
    window.post_key(VK_RETURN);
    window.post_letter('x', VK_X);
    window.post_letter('a', VK_A);
    process(&window.peek_only(WM_KEYDOWN));
    assert_eq!(window.seen(), ["char a", "key enter"]);
    window.run_loop();
    assert_eq!(window.seen(), ["char a", "key enter", "char x", "char a"]);
}

#[test]
fn quit_is_not_swallowed() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.press_and_translate_a();
    window.post_key(VK_RETURN);
    // SAFETY: the function only takes a number.
    unsafe { PostQuitMessage(7) };
    window.peek_only(WM_KEYDOWN);
    assert_eq!(window.seen(), ["char a"]);
    assert_eq!(window.quit_code(), Some(7));
}

#[test]
fn quit_with_no_letters_is_kept() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.press_and_translate_a();
    window.peek_only(WM_CHAR);
    window.post_key(VK_RETURN);
    // SAFETY: the function only takes a number.
    unsafe { PostQuitMessage(7) };
    window.peek_only(WM_KEYDOWN);
    assert!(window.seen().is_empty());
    assert_eq!(window.quit_code(), Some(7));
}

#[test]
fn letters_come_before_a_click() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.press_and_translate_a();
    window.post(WM_LBUTTONDOWN, 0, 0);
    window.peek_only(WM_LBUTTONDOWN);
    assert_eq!(window.seen(), ["char a"]);
}

#[test]
fn looking_without_removing_changes_nothing() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.press_and_translate_a();
    window.post_key(VK_RETURN);
    assert!(peek(window.0, (WM_KEYDOWN, WM_KEYDOWN), PM_NOREMOVE).is_some());
    assert!(window.seen().is_empty());
    // The A key is still the last one: its letter is recognized.
    window.peek_only(WM_KEYDOWN);
    assert_eq!(window.seen(), ["char a"]);
}

#[test]
fn letters_of_another_window_stay_in_the_queue() {
    let (first, second) = (RecordingWindow::new(), RecordingWindow::new());
    let _order = install().unwrap();
    first.press_and_translate_a();
    second.post_key(VK_RETURN);
    second.peek_only(WM_KEYDOWN);
    assert!(first.seen().is_empty());
    first.run_loop();
    assert_eq!(first.seen(), ["char a"]);
}

#[test]
fn the_last_scan_code_is_that_of_the_last_key() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    assert_eq!(last_scan_code(), None);
    window.press_and_translate_a();
    assert_eq!(last_scan_code(), Some(0x1e));
    window.post_key(VK_RETURN);
    window.peek_only(WM_KEYDOWN);
    assert_eq!(last_scan_code(), Some(0x1c));
}

#[test]
fn dropping_the_guard_removes_the_hook() {
    let window = RecordingWindow::new();
    drop(install().unwrap());
    window.press_and_translate_a();
    window.post_key(VK_RETURN);
    window.peek_only(WM_KEYDOWN);
    assert!(window.seen().is_empty());
    assert_eq!(last_scan_code(), None);
}
