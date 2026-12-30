//! The real program and the real file dialog, with the rule for DLLs. Both need a desktop
//! and a Direct3D device; the CI runner has one without a graphics card.

use std::cell::Cell;
use std::env;
use std::path::PathBuf;
use std::process;
use std::rc::Rc;
use std::thread::{self, sleep};
use std::time::Duration;

use gpui_kit::PathPromptOptions;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowTextW, IDCANCEL, PostMessageW, WM_CLOSE, WM_COMMAND,
};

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
fn the_probe_opens_without_the_data() {
    let program = TestProgram::copy_as(test_program::NAME);
    let mut command = program.command("start_tests::the_whole_probe");
    // After the dashes the test program does not take it for an argument of its own.
    command.args(["--", "--probe-alerts"]);
    test_program::run(command);
}

#[test]
#[ignore = "the_probe_opens_without_the_data starts it"]
fn the_whole_probe() {
    if !is_started_by_a_test() {
        return;
    }
    end_after(1);
    let user = thread::spawn(|| {
        with_window(
            |window| title(window) == strings::probe_title(),
            |window| post(window, WM_CLOSE, 0),
        );
    });
    main();
    user.join().unwrap();
    let data = PathBuf::from(env::var_os("APPDATA").unwrap()).join("mRemoteX");
    assert!(!data.exists(), "the probe opens the data folder");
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
    let user = thread::spawn(|| {
        with_window(
            |_| true,
            |window| post(window, WM_COMMAND, IDCANCEL as usize),
        );
    });
    let cancelled = Rc::new(Cell::new(false));
    let result = cancelled.clone();
    gpui_kit::application().run(move |cx| {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |cx| {
            let answer = answer.await;
            result.set(matches!(answer, Ok(Ok(None))));
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    user.join().unwrap();
    assert!(cancelled.get(), "the dialog did not open");
}
