//! The error itself, with real input. Needs an interactive desktop.

use std::io;
use std::ptr::null_mut;
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_A, VK_B,
    VK_RETURN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, PM_QS_INPUT, PM_REMOVE, SetForegroundWindow, WS_POPUP, WS_VISIBLE,
};

use super::install;
use super::window::{RecordingWindow, key_lparam, peek, process};

const TIMEOUT: Duration = Duration::from_secs(5);

impl RecordingWindow {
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

#[test]
fn typed_line_keeps_its_order_under_load() {
    let window = RecordingWindow::open(WS_POPUP | WS_VISIBLE, null_mut());
    // Otherwise the test would show nothing.
    let unprotected = window.type_line_under_load();
    assert_eq!(unprotected, ["key enter", "char a", "char b"]);
    let _order = install().unwrap();
    let typed = window.type_line_under_load();
    assert_eq!(typed, ["char a", "char b", "key enter"]);
}
