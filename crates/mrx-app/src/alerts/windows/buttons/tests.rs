use std::ptr::null;

use tokio::sync::mpsc::unbounded_channel;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, HWND_MESSAGE, PeekMessageW, PostMessageW, SendMessageW, WM_NULL,
};

use super::*;

#[test]
fn a_new_button_is_heard_on_both_ways() {
    let (events, mut heard) = unbounded_channel();
    let hooks = watch(events);
    let mut is_heard = || heard.try_recv().is_ok();
    // SAFETY: the class belongs to the system, the strings end with NUL, and the window is one of
    // this thread until the end.
    unsafe {
        let message = RegisterWindowMessageW(w!("TaskbarButtonCreated"));
        let (class, none) = (w!("STATIC"), null_mut());
        let window = CreateWindowExW(
            0,
            class,
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            none,
            none,
            null(),
        );
        assert!(!window.is_null());
        let take_from_queue = || {
            let mut taken = MSG::default();
            while PeekMessageW(&raw mut taken, window, 0, 0, PM_REMOVE) != 0 {}
        };
        take_from_queue();
        SendMessageW(window, WM_NULL, 0, 0);
        assert!(!is_heard());
        SendMessageW(window, message, 0, 0);
        assert!(is_heard() && !is_heard());
        PostMessageW(window, message, 0, 0);
        assert!(!is_heard());
        take_from_queue();
        assert!(is_heard() && !is_heard());
        drop(hooks);
        SendMessageW(window, message, 0, 0);
        assert!(!is_heard());
        DestroyWindow(window);
    }
}
