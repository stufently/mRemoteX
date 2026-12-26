//! A password on the clipboard of Windows. A failure must not print what is there.

use std::ptr::null_mut;

use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, RegisterClipboardFormatW,
};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows_sys::w;

use super::super::windows::{WindowsClipboard, formats};
use super::super::{CopyError, PasswordClipboard as _};
use crate::clipboard::Attempt;
use crate::clipboard::tests::system::holder::{Holder, TestWindow};
use crate::clipboard::tests::system::{clipboard_has, only_one};
use crate::clipboard::windows::{SystemClipboard, sequence};

const PASSWORD: &str = "pässwörd 🙂\r\n1";
/// Windows makes it from the text for old programs.
const CF_TEXT: u32 = 1;

fn is_there(format: u32) -> bool {
    // SAFETY: the function takes a number.
    unsafe { IsClipboardFormatAvailable(format) != 0 }
}

/// The first four bytes of a format, as a number.
fn number(format: u32) -> Option<u32> {
    let window = TestWindow::new();
    window.open_clipboard();
    // SAFETY: the clipboard is open. Each of these formats has at least four bytes, which are
    // read while the memory is locked.
    unsafe {
        let data = GetClipboardData(format);
        let start = if data.is_null() {
            null_mut()
        } else {
            GlobalLock(data)
        };
        let number = (!start.is_null()).then(|| {
            let number = start.cast::<u32>().read_unaligned();
            GlobalUnlock(data);
            number
        });
        CloseClipboard();
        number
    }
}

#[test]
fn password_formats_are_set() {
    let _only_one = only_one();
    let owner = TestWindow::new();
    let clipboard = WindowsClipboard::new(owner.0);
    let Ok(ticket) = clipboard.put(&PASSWORD.into(), clipboard.state()) else {
        panic!("not copied");
    };
    assert_eq!(ticket.0, sequence());
    assert!(clipboard_has(Some(PASSWORD)), "another text");
    // By the names that Windows knows, whatever the program has asked for.
    let names = [
        w!("ExcludeClipboardContentFromMonitorProcessing"),
        w!("CanIncludeInClipboardHistory"),
        w!("CanUploadToCloudClipboard"),
    ];
    for name in names {
        // SAFETY: the names end with NUL.
        let format = unsafe { RegisterClipboardFormatW(name) };
        assert!(format != 0 && is_there(format), "a format is missing");
        assert_eq!(number(format), Some(0));
    }
    // A program that reads the text in an old format does not keep it there.
    assert!(number(CF_TEXT).is_some());
    assert!(clipboard.clear(ticket).is_ok());
    assert!(clipboard_has(None), "there is a text");

    // Without one of the formats the password would get into the history.
    for index in 0..3 {
        let mut formats = formats();
        formats[index] = 0;
        let result = clipboard.put_with(&formats, &PASSWORD.into(), sequence());
        assert!(matches!(result, Err(CopyError::Failed)));
        assert!(clipboard_has(None), "there is a text");
    }
}

#[test]
fn foreign_clipboard_is_not_cleared() {
    let _only_one = only_one();
    let (owner, other) = (TestWindow::new(), TestWindow::new());
    let clipboard = WindowsClipboard::new(owner.0);
    let Ok(ticket) = clipboard.put(&PASSWORD.into(), sequence()) else {
        panic!("not copied");
    };
    let copied = SystemClipboard::new(other.0, "foreign").attempt();
    assert!(matches!(copied, Attempt::Done));
    assert!(clipboard.clear(ticket).is_ok());
    assert!(clipboard_has(Some("foreign")), "another text");

    // The same window has copied something else, such as a report.
    let copied = SystemClipboard::new(owner.0, "report").attempt();
    assert!(matches!(copied, Attempt::Done));
    assert!(clipboard.clear(ticket).is_ok());
    assert!(clipboard_has(Some("report")), "another text");

    let holder = Holder::open();
    let result = clipboard.put(&PASSWORD.into(), sequence());
    assert!(matches!(result, Err(CopyError::Busy)));
    assert!(matches!(clipboard.clear(ticket), Err(CopyError::Busy)));
    holder.close(false);
    assert!(clipboard_has(Some("report")), "another text");
}

/// Another program copies something between the wish to copy and the copy.
#[test]
fn a_newer_text_is_not_replaced() {
    let _only_one = only_one();
    let (owner, other) = (TestWindow::new(), TestWindow::new());
    let clipboard = WindowsClipboard::new(owner.0);
    let state = clipboard.state();
    let copied = SystemClipboard::new(other.0, "newer").attempt();
    assert!(matches!(copied, Attempt::Done));
    let result = clipboard.put(&PASSWORD.into(), state);
    assert!(matches!(result, Err(CopyError::Changed)));
    assert!(clipboard_has(Some("newer")), "another text");
}
