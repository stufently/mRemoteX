use std::ptr::null;

use log::Level;
use tokio::sync::mpsc::unbounded_channel;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, HWND_MESSAGE, PeekMessageW, PostMessageW, SendMessageW, WM_NULL,
};

use super::*;

#[test]
fn a_new_button_is_heard_on_both_ways() {
    let (events, mut heard) = unbounded_channel();
    let hooks = watch(events);
    let mut posted = || match heard.try_recv() {
        Ok(Heard::ButtonCreated { posted }) => Some(posted),
        _ => None,
    };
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
        assert_eq!(posted(), None);
        SendMessageW(window, message, 0, 0);
        assert_eq!(posted(), Some(false));
        PostMessageW(window, message, 0, 0);
        assert_eq!(posted(), None);
        take_from_queue();
        assert_eq!(posted(), Some(true));
        drop(hooks);
        SendMessageW(window, message, 0, 0);
        assert_eq!(posted(), None);
        DestroyWindow(window);
    }
}

/// Only what can be about an alert. GPUI from crates.io does not name itself in every message.
#[test]
fn only_problems_of_the_window_library_are_heard() {
    for (target, level, expected) in [
        ("", Level::Error, true),
        (
            "gpui_platform_windows::system_notifications",
            Level::Warn,
            true,
        ),
        (
            "gpui_platform_windows::system_notifications",
            Level::Info,
            false,
        ),
        ("russh::client", Level::Error, false),
    ] {
        let (events, mut heard) = unbounded_channel();
        let record = Record::builder()
            .target(target)
            .level(level)
            .args(format_args!("denied"))
            .build();
        Problems(events).log(&record);
        let is_heard =
            matches!(heard.try_recv(), Ok(Heard::Problem(text)) if text.to_string() == "denied");
        assert_eq!(is_heard, expected, "{target} {level}");
    }
}
