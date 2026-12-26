//! The clipboard of Windows. There is one for all programs, so its tests wait for each other.
//!
//! It overwrites and clears the clipboard of the desktop that it runs on. A failure must
//! not print what is there: it can be a password that somebody has copied.

pub mod holder;

use std::ptr::null_mut;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::{self, sleep};
use std::time::Instant;

use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

use self::holder::{Holder, TestWindow};
use super::*;
use crate::clipboard::windows::{CF_UNICODETEXT, SystemClipboard};

/// Every test that uses the clipboard of Windows holds this.
pub fn only_one() -> MutexGuard<'static, ()> {
    static ONLY_ONE: Mutex<()> = Mutex::new(());
    ONLY_ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Tells if the clipboard has this text, or none. The text stays in here.
pub fn clipboard_has(expected: Option<&str>) -> bool {
    let window = TestWindow::new();
    window.open_clipboard();
    // SAFETY: the clipboard is open. The memory has `size` bytes and is read while it is
    // locked.
    let (found, readable) = unsafe {
        let data = GetClipboardData(CF_UNICODETEXT);
        let start = if data.is_null() {
            null_mut()
        } else {
            GlobalLock(data)
        };
        let found = (!start.is_null()).then(|| {
            let size = GlobalSize(data);
            let units = std::slice::from_raw_parts(start.cast::<u16>(), size / 2);
            let text: Vec<u16> = units
                .iter()
                .copied()
                .take_while(|unit| *unit != 0)
                .collect();
            GlobalUnlock(data);
            text
        });
        CloseClipboard();
        (found, data.is_null() || !start.is_null())
    };
    assert!(readable, "the text cannot be read");
    found == expected.map(|text| text.encode_utf16().collect())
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
    let _only_one = only_one();
    let owner = TestWindow::new();
    use_system_clipboard(&owner, cx);

    // The time of the test stands still here, so the first try has to do it.
    copy_in(window, "a\nb\r\nc\0d", &done, cx);
    run(cx, |_, _| done.get() == 1);
    assert!(clipboard_has(Some("a\r\nb\r\nc d")), "another text");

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
    assert!(clipboard_has(Some("held щ🙂")), "another text");
    assert_eq!(notices(window, cx), 0);

    // Held for too long.
    let holder = Holder::open();
    copy_in(window, "too late", &done, cx);
    run(cx, |cx, _| notices(window, cx) == 1);
    holder.close(false);
    wait(2000, cx);
    assert!(clipboard_has(Some("held щ🙂")), "another text");

    // The other program has put something else there.
    drop(owner);
    let owner = TestWindow::new();
    use_system_clipboard(&owner, cx);
    let holder = Holder::open();
    copy_in(window, "older", &done, cx);
    holder.close(true);
    wait(2000, cx);
    assert!(clipboard_has(None), "there is a text");
    assert_eq!(done.get(), 2);

    // It does so while this copy still converts a long text. A round counts only if the other
    // program was done before the text was ready: until then the clipboard is only busy. A
    // busy computer can also start the copy after the change, but not every time.
    drop(owner);
    let long = "x".repeat(16 << 20);
    let kept = (0..20).any(|_| {
        // A new one every time, because of the message to the owner.
        let owner = TestWindow::new();
        let holder = Holder::open();
        let change = thread::spawn(move || {
            sleep(Duration::from_millis(10));
            holder.close(true);
        });
        let mut clipboard = SystemClipboard::new(owner.0, &long);
        let in_time = change.is_finished();
        let attempt = clipboard.attempt();
        change.join().unwrap();
        in_time && matches!(attempt, Attempt::Changed)
    });
    assert!(kept, "it replaced newer text or did not notice it");
    assert!(clipboard_has(None), "there is a text");
}
