//! Whether the window really comes to the front depends on the desktop, so a person checks
//! that. Here a minimized window must be restored.

use std::cell::Cell;
use std::env;
use std::io;
use std::process::{self, Stdio};
use std::ptr::{null, null_mut};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DispatchMessageW, IsIconic, MSG, PM_REMOVE, PeekMessageW, WS_MINIMIZE,
    WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};
use windows_sys::w;

use super::windows::{WAIT_FOR_WINDOW, find_window};
use super::*;
use crate::test_program::{self, Running, TestProgram, is_started_by_a_test};

/// How long the other program waits before it opens its window. Not set: it has none.
const WINDOW_AFTER_MS: &str = "MRX_WINDOW_AFTER_MS";

fn start(program: &TestProgram, window_after_ms: Option<u32>) -> Running {
    let mut command = program.command("instance::tests::another_program");
    if let Some(time) = window_after_ms {
        command.env(WINDOW_AFTER_MS, time.to_string());
    }
    Running(command.stdout(Stdio::null()).spawn().unwrap())
}

#[test]
#[ignore = "the other tests start it"]
fn another_program() {
    if !is_started_by_a_test() {
        return;
    }
    let Ok(time) = env::var(WINDOW_AFTER_MS) else {
        sleep(Duration::from_millis(500));
        return;
    };
    sleep(Duration::from_millis(time.parse().unwrap()));
    let window = window(WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_MINIMIZE);
    assert!(is_minimized(window));
    // In front of it, as GPUI has one.
    let hidden = self::window(WS_POPUP);
    assert!(!is_minimized(hidden));
    // Another computer can have given its copy the same number.
    assert!(!show_running_copy(process::id()));
    assert!(is_minimized(window));
    let start = Instant::now();
    while is_minimized(window) {
        assert!(start.elapsed().as_secs() < 30, "nobody has restored it");
        let mut message = MSG::default();
        // SAFETY: the pointer is valid, and the message is from the queue of this thread.
        unsafe {
            while PeekMessageW(&raw mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&raw const message);
            }
        }
        sleep(Duration::from_millis(5));
    }
}

fn window(style: u32) -> HWND {
    // SAFETY: the class belongs to the system, and the strings end with NUL.
    let window = unsafe {
        CreateWindowExW(
            0,
            w!("STATIC"),
            w!("mRemoteX test"),
            style,
            0,
            0,
            200,
            100,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        )
    };
    assert!(!window.is_null(), "{}", io::Error::last_os_error());
    window
}

fn is_minimized(window: HWND) -> bool {
    // SAFETY: a window that is gone is not minimized.
    unsafe { IsIconic(window) != 0 }
}

fn wait_for_window(pid: u32) -> HWND {
    let start = Instant::now();
    loop {
        if let Some(window) = find_window(pid) {
            return window;
        }
        assert!(start.elapsed().as_secs() < 30, "no window");
        sleep(Duration::from_millis(10));
    }
}

#[test]
fn the_running_copy_is_shown() {
    let program = TestProgram::copy_as(test_program::NAME);
    let mut copy = start(&program, Some(0));
    wait_for_window(copy.0.id());
    let code = second_copy(Some(copy.0.id()), |text| panic!("{text}"));
    assert_eq!(code, 0);
    assert!(copy.0.wait().unwrap().success());
}

/// Two quick double clicks on the icon.
#[test]
fn a_copy_that_is_still_starting_gets_time() {
    let program = TestProgram::copy_as(test_program::NAME);
    let mut copy = start(&program, Some(700));
    assert!(show_running_copy(copy.0.id()));
    assert!(copy.0.wait().unwrap().success());
}

#[test]
fn a_copy_that_ends_is_not_waited_for() {
    let program = TestProgram::copy_as(test_program::NAME);
    // Its window is not the one to look for.
    let another = TestProgram::copy_as("other.exe");
    let another = start(&another, Some(0));
    wait_for_window(another.0.id());
    let copy = start(&program, None);
    let time = Instant::now();
    assert!(!show_running_copy(copy.0.id()));
    assert!(time.elapsed() < WAIT_FOR_WINDOW);
}

/// The number is an old one, or from another computer.
#[test]
fn another_program_is_left_alone() {
    let program = TestProgram::copy_as("other.exe");
    let other = start(&program, Some(0));
    let window = wait_for_window(other.0.id());
    assert!(!show_running_copy(other.0.id()));
    sleep(Duration::from_millis(200));
    assert!(is_minimized(window));
}

#[test]
fn without_a_window_there_is_a_message() {
    for pid in [None, Some(0), Some(u32::MAX), Some(process::id())] {
        let shown = Cell::new(false);
        let code = second_copy(pid, |text| {
            let expected = "This data folder is in use by another copy of mRemoteX";
            assert_eq!(text, expected);
            shown.set(true);
        });
        assert_eq!(code, 1);
        assert!(shown.get());
    }
}
