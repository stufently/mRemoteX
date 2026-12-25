//! The clipboard of Windows. There is one for all programs, so this is a single test.

use std::io;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle, sleep};
use std::time::Instant;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard,
};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP};
use windows_sys::w;

use super::*;
use crate::clipboard::windows::{CF_UNICODETEXT, SystemClipboard};

struct TestWindow(HWND);

impl TestWindow {
    fn new() -> Self {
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
    fn open_clipboard(&self) {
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
struct Holder {
    /// `true`: empty the clipboard before closing it.
    close: Sender<bool>,
    thread: JoinHandle<()>,
}

impl Holder {
    fn open() -> Self {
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

    fn close(self, empty: bool) {
        self.close.send(empty).unwrap();
        self.thread.join().unwrap();
    }
}

fn text() -> Option<String> {
    let window = TestWindow::new();
    window.open_clipboard();
    // SAFETY: the clipboard is open, and Windows ends this text with a zero.
    unsafe {
        let data = GetClipboardData(CF_UNICODETEXT);
        let text = (!data.is_null()).then(|| {
            let start = GlobalLock(data).cast::<u16>().cast_const();
            let length = (0..).take_while(|&at| *start.add(at) != 0).count();
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(start, length));
            GlobalUnlock(data);
            text
        });
        CloseClipboard();
        text
    }
}

/// Goes on until `done`, with the time of the test as fast as the real one.
fn run(cx: &mut TestAppContext, mut done: impl FnMut(&mut TestAppContext, Duration) -> bool) {
    let start = Instant::now();
    while !done(cx, start.elapsed()) {
        assert!(start.elapsed().as_secs() < 10, "timed out");
        sleep(Duration::from_millis(10));
        wait(10, cx);
    }
}

/// The owner of the clipboard gets a message when another program empties it, so the
/// window must be gone before a `Holder` does that.
fn use_system_clipboard(owner: &TestWindow, cx: &mut TestAppContext) {
    let owner = owner.0;
    let mut current: Option<(String, SystemClipboard)> = None;
    TestClipboard::install(
        move |text| {
            if current.as_ref().is_none_or(|(known, _)| known != text) {
                current = Some((text.to_owned(), SystemClipboard::new(owner, text)));
            }
            current.as_mut().unwrap().1.attempt()
        },
        cx,
    );
}

#[gpui_kit::test]
async fn copying_survives_another_program_with_the_clipboard(cx: &mut TestAppContext) {
    let (window, done) = (open(cx).await, Rc::default());
    let owner = TestWindow::new();
    use_system_clipboard(&owner, cx);

    // The time of the test stands still here, so the first try has to do it.
    copy_in(window, "a\nb\r\nc\0d", &done, cx);
    run(cx, |_, _| done.get() == 1);
    assert_eq!(text().unwrap(), "a\r\nb\r\nc d");

    // Held for 80 ms.
    let mut holder = Some(Holder::open());
    let busy = SystemClipboard::new(owner.0, "busy").attempt();
    assert!(matches!(busy, Attempt::Busy), "it was not held");
    copy_in(window, "held щ🙂", &done, cx);
    run(cx, |_, time| {
        if time.as_millis() >= 80
            && let Some(holder) = holder.take()
        {
            assert_eq!(done.get(), 1, "it is still held");
            holder.close(false);
        }
        done.get() == 2
    });
    assert_eq!(text().unwrap(), "held щ🙂");
    assert_eq!(notices(window, cx), 0);

    // Held for too long.
    let holder = Holder::open();
    copy_in(window, "too late", &done, cx);
    run(cx, |cx, _| notices(window, cx) == 1);
    holder.close(false);
    wait(2000, cx);
    assert_eq!(text().unwrap(), "held щ🙂");

    // The other program has put something else there.
    drop(owner);
    let owner = TestWindow::new();
    use_system_clipboard(&owner, cx);
    let holder = Holder::open();
    copy_in(window, "older", &done, cx);
    holder.close(true);
    wait(2000, cx);
    assert_eq!(text(), None);
    assert_eq!(done.get(), 2);
}
