//! Everything that can move the focus or open something waits for the letters before it.

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_MENU, VK_PACKET};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    WM_CHAR, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_MBUTTONDBLCLK, WM_MBUTTONDOWN,
    WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCMBUTTONDBLCLK, WM_NCMBUTTONDOWN, WM_NCRBUTTONDBLCLK,
    WM_NCRBUTTONDOWN, WM_NCXBUTTONDBLCLK, WM_NCXBUTTONDOWN, WM_RBUTTONDBLCLK, WM_RBUTTONDOWN,
    WM_SYSKEYDOWN, WM_XBUTTONDBLCLK, WM_XBUTTONDOWN,
};

use super::install;
use super::window::{RecordingWindow, key_lparam};

/// A click with another button pastes or opens a menu, one on the title bar closes the window.
#[test]
fn letters_come_before_every_click() {
    let _order = install().unwrap();
    for click in [
        WM_LBUTTONDOWN,
        WM_LBUTTONDBLCLK,
        WM_RBUTTONDOWN,
        WM_RBUTTONDBLCLK,
        WM_MBUTTONDOWN,
        WM_MBUTTONDBLCLK,
        WM_XBUTTONDOWN,
        WM_XBUTTONDBLCLK,
        WM_NCLBUTTONDOWN,
        WM_NCLBUTTONDBLCLK,
        WM_NCRBUTTONDOWN,
        WM_NCRBUTTONDBLCLK,
        WM_NCMBUTTONDOWN,
        WM_NCMBUTTONDBLCLK,
        WM_NCXBUTTONDOWN,
        WM_NCXBUTTONDBLCLK,
    ] {
        let window = RecordingWindow::new();
        window.press_and_translate_a();
        window.post(click, 0, 0);
        window.peek_only(click);
        assert_eq!(window.seen(), ["char a"], "{click:#x}");
    }
}

#[test]
fn letters_come_before_a_key_with_alt() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.press_and_translate_a();
    window.post(WM_SYSKEYDOWN, VK_MENU.into(), key_lparam(VK_MENU));
    window.peek_only(WM_SYSKEYDOWN);
    assert_eq!(window.seen(), ["char a"]);
}

/// The click has brought the only letter of the key. The next one is from somewhere else.
#[test]
fn a_letter_that_went_before_a_click_was_the_only_one() {
    let window = RecordingWindow::new();
    let _order = install().unwrap();
    window.post(WM_KEYDOWN, VK_PACKET.into(), 1);
    window.peek_only(WM_KEYDOWN);
    for letter in ['a', 'x'] {
        window.post(WM_CHAR, letter as usize, 1);
        window.post(WM_LBUTTONDOWN, 0, 0);
        window.peek_only(WM_LBUTTONDOWN);
        assert_eq!(window.seen(), ["char a"]);
    }
}
