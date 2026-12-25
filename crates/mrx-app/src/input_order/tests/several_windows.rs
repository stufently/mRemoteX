use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_RETURN, VK_X};
use windows_sys::Win32::UI::WindowsAndMessaging::{PM_REMOVE, WM_CHAR, WM_KEYDOWN, WM_LBUTTONDOWN};

use super::window::{RecordingWindow, peek, process};
use super::{install, last_scan_code};

#[test]
fn a_letter_reaches_its_window_before_a_key_of_another_one() {
    let (first, second) = (RecordingWindow::new(), RecordingWindow::new());
    let _order = install().unwrap();
    first.press_and_translate_a();
    second.post_key(VK_RETURN);
    let key = second.peek_only(WM_KEYDOWN);
    assert_eq!(first.seen(), ["char a"]);
    assert!(second.seen().is_empty());
    process(&key);
    second.run_loop();
    assert_eq!(first.seen(), ["char a"]);
    assert_eq!(second.seen(), ["key enter"]);
}

#[test]
fn a_letter_reaches_its_window_before_a_click_in_another_one() {
    let (first, second) = (RecordingWindow::new(), RecordingWindow::new());
    let _order = install().unwrap();
    first.press_and_translate_a();
    second.post(WM_LBUTTONDOWN, 0, 0);
    second.peek_only(WM_LBUTTONDOWN);
    assert_eq!(first.seen(), ["char a"]);
    assert!(second.seen().is_empty());
}

#[test]
fn an_earlier_letter_of_another_window_is_not_in_the_way() {
    let (first, second) = (RecordingWindow::new(), RecordingWindow::new());
    let _order = install().unwrap();
    second.post_letter('x', VK_X);
    first.press_and_translate_a();
    first.post_key(VK_RETURN);
    first.peek_only(WM_KEYDOWN);
    assert_eq!(first.seen(), ["char a"]);
    assert!(second.seen().is_empty());
}

/// Windows finds the messages of children together with those of their parent.
#[test]
fn a_letter_of_a_child_window_stays_in_the_queue() {
    let parent = RecordingWindow::new();
    let child = parent.child();
    let _order = install().unwrap();
    parent.press_and_translate_a();
    parent.peek_only(WM_CHAR);
    child.post_letter('x', VK_A);
    parent.post_key(VK_RETURN);
    parent.peek_only(WM_KEYDOWN);
    assert!(child.seen().is_empty());
    child.run_loop();
    assert_eq!(child.seen(), ["char x"]);
}

#[test]
fn a_destroyed_window_does_no_harm() {
    let (first, second) = (RecordingWindow::new(), RecordingWindow::new());
    let _order = install().unwrap();
    first.press_and_translate_a();
    let gone = first.0;
    drop(first);
    // Windows does not take the old handle for "any window".
    second.post_letter('x', VK_A);
    assert!(peek(gone, (0, 0), PM_REMOVE).is_none());

    second.post_key(VK_RETURN);
    process(&second.peek_only(WM_KEYDOWN));
    assert_eq!(last_scan_code(), Some(0x1c));
    second.run_loop();
    assert_eq!(second.seen(), ["key enter", "char x"]);
    // The protection goes on for the other window.
    second.press_and_translate_a();
    second.post_key(VK_RETURN);
    second.peek_only(WM_KEYDOWN);
    assert_eq!(second.seen(), ["key enter", "char x", "char a"]);
}
