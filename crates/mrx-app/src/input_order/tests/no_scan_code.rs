//! Keys that a program has sent without a scan code: `VK_PACKET`, which has only text, and
//! usual keys.

use windows_sys::Win32::Foundation::LPARAM;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_PACKET, VK_RETURN};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    TranslateMessage, WM_CHAR, WM_KEYDOWN, WM_LBUTTONDOWN,
};

use super::window::RecordingWindow;
use super::{install, last_scan_code};

/// What both messages say if there is no scan code: pressed once.
const ONCE: LPARAM = 1;
/// The same key again. Windows sets this for the second letter of a text.
const AGAIN: LPARAM = 0x4000_0001;

impl RecordingWindow {
    /// The window takes a key that has only text. Its letter is not there yet.
    fn take_packet(&self) {
        self.post(WM_KEYDOWN, VK_PACKET.into(), ONCE);
        self.peek_only(WM_KEYDOWN);
    }

    fn post_unit(&self, unit: u16) {
        self.post(WM_CHAR, unit.into(), ONCE);
    }

    /// Takes Enter before everything else, like GPUI under load.
    fn take_enter(&self) {
        self.post_key(VK_RETURN);
        self.peek_only(WM_KEYDOWN);
    }
}

#[test]
fn a_letter_without_a_scan_code_comes_before_the_next_key() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.take_packet();
    window.post_unit(0x449);
    window.take_enter();
    assert_eq!(window.seen(), ["char щ"]);
}

#[test]
fn a_letter_without_a_scan_code_comes_before_a_click() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.take_packet();
    window.post_unit(0x449);
    window.post(WM_LBUTTONDOWN, 0, 0);
    window.peek_only(WM_LBUTTONDOWN);
    assert_eq!(window.seen(), ["char щ"]);
}

#[test]
fn both_halves_of_a_pair_come_before_the_next_key() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.take_packet();
    window.post_unit(0xd83d);
    window.post(WM_KEYDOWN, VK_PACKET.into(), AGAIN);
    window.peek_only(WM_KEYDOWN);
    window.post(WM_CHAR, 0xde42, AGAIN);
    window.take_enter();
    assert_eq!(window.seen(), ["char d83d", "char de42"]);
}

/// Some programs send usual keys without a scan code.
#[test]
fn a_usual_key_does_not_need_a_scan_code() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.post(WM_KEYDOWN, VK_A.into(), ONCE);
    let key = window.peek_only(WM_KEYDOWN);
    // SAFETY: the message came from the queue of this thread.
    assert_ne!(unsafe { TranslateMessage(&raw const key) }, 0);
    window.take_enter();
    assert_eq!(window.seen(), ["char a"]);
}

/// Another program has put the second letter into the queue.
#[test]
fn a_packet_key_has_no_second_letter() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.take_packet();
    window.post_unit(0x61);
    window.post_unit(0x78);
    window.take_enter();
    assert_eq!(window.seen(), ["char a"]);

    // The same if the window has taken the letter itself.
    window.run_loop();
    window.take_packet();
    window.post_unit(0x62);
    window.peek_only(WM_CHAR);
    window.post_unit(0x79);
    window.take_enter();
    assert_eq!(window.seen(), ["char a", "char x"]);
}

#[test]
fn a_letter_that_no_key_has_typed_keeps_its_place() {
    let _order = install().unwrap();
    for (key, letter) in [(ONCE, 0), (ONCE, AGAIN), (AGAIN, ONCE)] {
        let window = RecordingWindow::new();
        window.post(WM_KEYDOWN, VK_PACKET.into(), key);
        window.peek_only(WM_KEYDOWN);
        window.post(WM_CHAR, 'x' as usize, letter);
        window.take_enter();
        assert!(window.seen().is_empty());
        window.run_loop();
        assert_eq!(window.seen(), ["char x"]);
    }
}

/// Enter types no letter, so this one is from somewhere else.
#[test]
fn enter_without_a_scan_code_has_no_letter() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.post(WM_KEYDOWN, VK_RETURN.into(), ONCE);
    window.peek_only(WM_KEYDOWN);
    window.post_unit(0x78);
    window.take_enter();
    assert!(window.seen().is_empty());
}

/// Only `VK_PACKET` has its letter there. This key was down before, which is one bit.
#[test]
fn a_usual_key_has_no_letter_in_the_place_of_the_scan_code() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.post(WM_KEYDOWN, VK_A.into(), AGAIN);
    window.peek_only(WM_KEYDOWN);
    window.post_unit(0x4000);
    window.take_enter();
    assert!(window.seen().is_empty());
}

/// Wine puts the letter where the scan code of other keys is.
#[test]
fn a_letter_in_the_place_of_the_scan_code_is_not_one() {
    let _order = install().unwrap();
    for (typed, seen) in [('a', &["char a"][..]), ('x', &[])] {
        let window = RecordingWindow::new();
        window.post(WM_KEYDOWN, VK_PACKET.into(), ('a' as LPARAM) << 16 | ONCE);
        window.peek_only(WM_KEYDOWN);
        assert_eq!(last_scan_code(), None);
        window.post_unit(typed as u16);
        window.take_enter();
        assert_eq!(window.seen(), seen, "{typed}");
    }
}
