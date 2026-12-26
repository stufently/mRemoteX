mod load;
mod no_scan_code;
mod presses;
mod several_windows;
mod window;

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_RETURN, VK_X};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    PM_NOREMOVE, PM_QS_POSTMESSAGE, PM_REMOVE, PostQuitMessage, WM_CHAR, WM_KEYDOWN, WM_LBUTTONDOWN,
};

use super::*;
use window::{RecordingWindow, key_lparam, peek, process, scan_bits};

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
