//! The error itself, with real input. Needs an interactive desktop.

use std::io;
use std::ptr::null_mut;
use std::sync::Mutex;
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
    SendInput, VK_A, VK_B, VK_PACKET, VK_RETURN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, MSG, PM_QS_INPUT, PM_REMOVE, SetForegroundWindow, TranslateMessage,
    WM_CHAR, WM_KEYDOWN, WS_POPUP, WS_VISIBLE,
};

use super::install;
use super::window::{RecordingWindow, key_lparam, peek, process};

const TIMEOUT: Duration = Duration::from_secs(5);

/// There is one keyboard for all tests.
static KEYBOARD: Mutex<()> = Mutex::new(());

/// Presses and releases a key.
fn press(key: u16, scan_code: u16, flags: u32) -> [INPUT; 2] {
    [0, KEYEVENTF_KEYUP].map(|up| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: scan_code,
                dwFlags: flags | up,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    })
}

fn keys(keys: &[u16]) -> Vec<INPUT> {
    let scan_code = |key| (key_lparam(key) >> 16) as u16;
    let presses = keys.iter().map(|&key| press(key, scan_code(key), 0));
    presses.flatten().collect()
}

/// Like a password manager that does not look for keys.
fn text(text: &str) -> Vec<INPUT> {
    let units = text.encode_utf16();
    units
        .flat_map(|unit| press(0, unit, KEYEVENTF_UNICODE))
        .collect()
}

impl RecordingWindow {
    fn with_keyboard() -> Self {
        Self::open(WS_POPUP | WS_VISIBLE, null_mut())
    }

    fn send_input(&self, input: &[INPUT]) {
        // Whatever has the keyboard gets the keys, so ask at the last moment.
        self.wait_for_keyboard();
        // SAFETY: the pointer, the number and the size describe `input`.
        let sent = unsafe {
            SendInput(
                input.len() as u32,
                input.as_ptr(),
                size_of::<INPUT>() as i32,
            )
        };
        assert_eq!(sent as usize, input.len(), "{}", io::Error::last_os_error());
    }

    /// Sends this and Enter while the thread is busy, then does what GPUI does after
    /// 10 ms of work: takes only input, then everything else.
    fn type_line_under_load(&self, mut input: Vec<INPUT>) -> Vec<String> {
        let before = self.seen().len();
        input.extend(keys(&[VK_RETURN]));
        self.send_input(&input);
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

    /// The next message of this kind, which can take a moment.
    fn wait_for(&self, message: u32) -> MSG {
        let start = Instant::now();
        loop {
            if let Some(message) = peek(self.0, (message, message), PM_REMOVE) {
                return message;
            }
            assert!(
                start.elapsed() < TIMEOUT,
                "message {message:#x} did not come"
            );
            sleep(Duration::from_millis(5));
        }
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

#[test]
fn typed_line_keeps_its_order_under_load() {
    let _keyboard = KEYBOARD.lock();
    let window = RecordingWindow::with_keyboard();
    // Otherwise the test would show nothing.
    let unprotected = window.type_line_under_load(keys(&[VK_A, VK_B]));
    assert_eq!(unprotected, ["key enter", "char a", "char b"]);
    let _order = install().unwrap();
    let typed = window.type_line_under_load(keys(&[VK_A, VK_B]));
    assert_eq!(typed, ["char a", "char b", "key enter"]);
}

#[test]
fn text_without_scan_codes_keeps_its_order_under_load() {
    let _keyboard = KEYBOARD.lock();
    let window = RecordingWindow::with_keyboard();
    let letters = ["char a", "char щ", "char щ", "char d83d", "char de42"];
    let unprotected = window.type_line_under_load(text("aщщ🙂"));
    assert_eq!(unprotected[0], "key enter");
    assert_eq!(unprotected[1..], letters);
    let _order = install().unwrap();
    let typed = window.type_line_under_load(text("aщщ🙂"));
    assert_eq!(typed[..5], letters);
    assert_eq!(typed[5..], ["key enter"]);
}

/// The protection knows a letter without a scan code by this. Each half of a pair is a
/// key of its own.
#[test]
fn a_packet_key_has_one_letter() {
    let _keyboard = KEYBOARD.lock();
    let window = RecordingWindow::with_keyboard();
    window.send_input(&text("щ🙂"));
    let mut messages = Vec::new();
    for _ in 0..3 {
        let key = window.wait_for(WM_KEYDOWN);
        // SAFETY: the message came from the queue of this thread.
        assert_ne!(unsafe { TranslateMessage(&raw const key) }, 0);
        let letter = window.wait_for(WM_CHAR);
        assert!(peek(window.0, (WM_CHAR, WM_CHAR), PM_REMOVE).is_none());
        messages.push([(key.wParam, key.lParam), (letter.wParam, letter.lParam)]);
    }
    let packet = usize::from(VK_PACKET);
    let expected = [0x449, 0xd83d, 0xde42].map(|unit| [(packet, 1), (unit, 1)]);
    assert_eq!(messages, expected, "{messages:#x?}");
}
