//! Another program that has the clipboard.

use std::io;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle, sleep};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP};
use windows_sys::w;

pub struct TestWindow(pub HWND);

impl TestWindow {
    pub fn new() -> Self {
        // SAFETY: the class belongs to the system, and the strings end with NUL.
        let window = unsafe {
            CreateWindowExW(
                0,
                w!("STATIC"),
                w!("mRemoteX test"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            )
        };
        assert!(!window.is_null(), "{}", io::Error::last_os_error());
        Self(window)
    }

    /// Another program, such as a clipboard manager, can be faster.
    pub fn open_clipboard(&self) {
        let start = Instant::now();
        // SAFETY: the window belongs to this thread.
        while unsafe { OpenClipboard(self.0) } == 0 {
            assert!(start.elapsed().as_secs() < 5, "the clipboard stays busy");
            sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        // SAFETY: the window belongs to this thread.
        unsafe { DestroyWindow(self.0) };
    }
}

/// Another program: a thread with a window that has the clipboard open.
pub struct Holder {
    /// `true`: empty the clipboard before closing it.
    close: Sender<bool>,
    thread: JoinHandle<()>,
}

impl Holder {
    pub fn open() -> Self {
        let (close, wait) = channel();
        let (opened, is_open): (_, Receiver<()>) = channel();
        let thread = thread::spawn(move || {
            let window = TestWindow::new();
            window.open_clipboard();
            opened.send(()).unwrap();
            if wait.recv().unwrap() {
                // SAFETY: this thread has the clipboard open.
                unsafe { EmptyClipboard() };
            }
            // SAFETY: as above.
            unsafe { CloseClipboard() };
        });
        is_open.recv().unwrap();
        Self { close, thread }
    }

    pub fn close(self, empty: bool) {
        self.close.send(empty).unwrap();
        self.thread.join().unwrap();
    }
}
