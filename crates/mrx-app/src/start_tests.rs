//! The real program and the real file dialog, with the rule for DLLs. Both need a desktop
//! and a Direct3D device; the CI runner has one without a graphics card.

use std::env;
use std::path::PathBuf;
use std::process;
use std::thread::{self, sleep};
use std::time::Duration;

use windows::core::GUID;
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GetWindowTextW, IDCANCEL, PostMessageW, WM_CLOSE, WM_COMMAND,
};
use windows_sys::core::BOOL;

use crate::choose_file::windows::open;
use crate::instance::find_window;
use crate::system::{self, dll_tests};
use crate::test_program::{self, TestProgram, is_started_by_a_test};
use crate::{main, strings};

/// A program that shows an error or does not close its window would never end.
fn end_after(minutes: u64) {
    thread::spawn(move || {
        sleep(Duration::from_secs(60 * minutes));
        eprintln!("the program still runs");
        process::exit(3);
    });
}

fn with_window<T>(is_it: impl Fn(HWND) -> bool, act: impl FnOnce(HWND) -> T) -> T {
    loop {
        if let Some(window) = find_window(process::id())
            && is_it(window)
        {
            return act(window);
        }
        sleep(Duration::from_millis(50));
    }
}

/// Agrees to every message of this process, until it ends. The program that needs it does a lot:
/// a slow CI runner has taken a minute.
pub fn close_all_messages() {
    end_after(3);
    thread::spawn(|| {
        loop {
            // The only button of a message has the id of "Cancel".
            with_window(
                |_| true,
                |window| {
                    post(window, WM_COMMAND, IDCANCEL as usize);
                    post(window, WM_CLOSE, 0);
                },
            );
            sleep(Duration::from_millis(50));
        }
    });
}

fn title(window: HWND) -> String {
    let mut text = [0; 200];
    // SAFETY: the size is that of the buffer.
    let length = unsafe { GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32) };
    String::from_utf16_lossy(&text[..length as usize])
}

fn post(window: HWND, message: u32, value: usize) {
    // SAFETY: none of the messages here carries a pointer.
    unsafe { PostMessageW(window, message, value, 0) };
}

#[test]
fn the_window_opens_and_foreign_dlls_stay_out() {
    let program = TestProgram::copy_as(test_program::NAME);
    dll_tests::plant(program.folder(), dll_tests::NEXT_TO_EXE);
    test_program::run(program.command("start_tests::the_whole_program"));
}

#[test]
#[ignore = "the_window_opens_and_foreign_dlls_stay_out starts it"]
fn the_whole_program() {
    if !is_started_by_a_test() {
        return;
    }
    end_after(1);
    let user = thread::spawn(|| {
        // A message about an error has another title.
        with_window(
            |window| title(window) == strings::window_title(),
            |window| {
                let foreign = dll_tests::loads(dll_tests::NEXT_TO_EXE);
                post(window, WM_CLOSE, 0);
                foreign
            },
        )
    });
    main();
    let data = PathBuf::from(env::var_os("APPDATA").unwrap()).join("mRemoteX");
    assert!(data.is_dir(), "main opens the data folder");
    assert!(!user.join().unwrap(), "main lets foreign DLLs in");
}

#[test]
fn the_file_dialog_opens() {
    let program = TestProgram::copy_as(test_program::NAME);
    test_program::run(program.command("start_tests::a_program_with_a_file_dialog"));
}

#[test]
#[ignore = "the_file_dialog_opens starts it"]
fn a_program_with_a_file_dialog() {
    if !is_started_by_a_test() {
        return;
    }
    system::only_system_dlls().unwrap();
    end_after(1);
    // No other window has this name in it.
    let folder = tempfile::Builder::new()
        .prefix("mrx-keys-")
        .tempdir()
        .unwrap();
    let name = folder
        .path()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    // Without the folder on the screen this waits until the program is ended.
    let user = thread::spawn(move || {
        with_window(
            |window| parts(window).iter().any(|text| text.contains(&name)),
            |window| post(window, WM_COMMAND, IDCANCEL as usize),
        );
    });
    // Windows remembers nothing for it: the test chooses no file.
    let memory = GUID::from_u128(0x3151b0f1_4aa3_4657_aecc_4824470075bd);
    let answer = open(None, memory, Some(folder.path()));
    // Before the other thread: without a dialog that one would wait for a minute.
    assert_eq!(answer, Ok(None));
    user.join().unwrap();
}

/// The texts of everything in a window. The address of a file dialog is one.
fn parts(window: HWND) -> Vec<String> {
    unsafe extern "system" fn add(part: HWND, texts: LPARAM) -> BOOL {
        // SAFETY: the pointer is from `parts`, which waits and does not use it meanwhile.
        let texts = unsafe { &mut *(texts as *mut Vec<String>) };
        texts.push(title(part));
        1
    }
    let mut texts = Vec::new();
    // SAFETY: `add` has the signature that Windows wants, and it is called only until this returns.
    unsafe { EnumChildWindows(window, Some(add), &raw mut texts as LPARAM) };
    texts
}
