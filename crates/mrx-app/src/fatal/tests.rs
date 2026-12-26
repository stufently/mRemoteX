use std::sync::{Arc, Mutex};

use super::*;
use crate::test_program::{self, TestProgram, is_started_by_a_test};

/// There is one hook for the whole process, so one test at a time changes it.
static HOOK: Mutex<()> = Mutex::new(());

/// Two panics on a thread with the hook. Gives what was logged and reported.
fn panic_twice(on_main: bool) -> (Vec<String>, Vec<(String, bool)>) {
    let _one = HOOK.lock().unwrap();
    let caller = thread::current().id();
    let logged = Arc::new(Mutex::new(Vec::new()));
    let reported = Arc::new(Mutex::new(Vec::new()));
    let (log, report) = (logged.clone(), reported.clone());
    let usual = Arc::new(panic::take_hook());
    let others = usual.clone();
    let panics = thread::spawn(move || {
        let me = thread::current().id();
        let hook = panic_hook(
            if on_main { me } else { caller },
            move |text| log.lock().unwrap().push(text.to_owned()),
            move |text, wait| report.lock().unwrap().push((text.to_owned(), wait)),
        );
        // There is one hook for the process, and other tests may panic too.
        panic::set_hook(Box::new(move |info| match thread::current().id() == me {
            true => hook(info),
            false => others(info),
        }));
        for _ in 0..2 {
            assert!(panic::catch_unwind(|| panic!("password=hunter2")).is_err());
        }
    });
    panics.join().unwrap();
    panic::set_hook(Box::new(move |info| usual(info)));
    let logged = logged.lock().unwrap().clone();
    let reported = reported.lock().unwrap().clone();
    (logged, reported)
}

#[test]
fn panic_hook_reports_first_location_without_the_message() {
    for on_main in [false, true] {
        let (logged, reported) = panic_twice(on_main);
        assert_eq!(logged.len(), 2);
        let [(report, wait)] = &reported[..] else {
            panic!("{reported:?}");
        };
        // Only the main thread waits for the user.
        assert_eq!(*wait, on_main);
        for text in logged.iter().chain([report]) {
            assert!(text.contains("tests.rs:"), "{text}");
            assert!(!text.contains("hunter2"), "{text}");
        }
    }
}

#[test]
fn window_error_text_names_the_cause() {
    let text = strings::window_open_failed("no graphics device");
    assert!(text.contains("could not open its window"));
    assert!(text.ends_with("no graphics device"));
}

#[cfg(windows)]
#[test]
fn wide_strings_end_with_nul() {
    assert_eq!(wide("Aж"), [0x41, 0x436, 0]);
}

/// The program ends after a panic of its main thread. Somebody who has closed the message
/// about another thread must learn why.
#[test]
fn second_main_thread_panic_is_shown() {
    let _one = HOOK.lock().unwrap();
    let reported = Arc::new(Mutex::new(Vec::new()));
    let report = reported.clone();
    let usual = Arc::new(panic::take_hook());
    let others = usual.clone();
    let main = thread::spawn(move || {
        let me = thread::current().id();
        let report = move |text: &str, wait| report.lock().unwrap().push((text.to_owned(), wait));
        let hook = panic_hook(me, |_| {}, report);
        panic::set_hook(Box::new(move |info| {
            match thread::current().name() == Some("mrx-other") || thread::current().id() == me {
                true => hook(info),
                false => others(info),
            }
        }));
        for _ in 0..2 {
            let other = thread::Builder::new().name("mrx-other".into());
            let other = other.spawn(|| panic!("hunter2")).unwrap();
            assert!(other.join().is_err());
        }
        for _ in 0..2 {
            assert!(panic::catch_unwind(|| panic!("hunter2")).is_err());
        }
    });
    main.join().unwrap();
    panic::set_hook(Box::new(move |info| usual(info)));
    let reported = reported.lock().unwrap();
    let waits: Vec<bool> = reported.iter().map(|(_, wait)| *wait).collect();
    assert_eq!(waits, [false, true], "{reported:?}");
    assert_ne!(reported[0].0, reported[1].0);
}

const SECRET: &str = "hunter2-Щука";

/// The real hook, in a debug build too: nothing of the message goes anywhere.
#[test]
fn panic_text_reaches_nobody() {
    let program = TestProgram::copy_as(test_program::NAME);
    let mut command = program.command("fatal::tests::a_program_that_panics");
    let output = command.output().unwrap();
    let text = [output.stdout, output.stderr].concat();
    let has = |part: &[u8]| text.windows(part.len()).any(|window| window == part);
    let shown = String::from_utf8_lossy(&text);
    assert!(output.status.success() && has(b"1 passed"), "{shown}");
    let wide: Vec<u8> = SECRET.encode_utf16().flat_map(u16::to_le_bytes).collect();
    for part in [b"hunter2", "Щука".as_bytes(), &wide] {
        assert!(!has(part), "{shown}");
    }
    let places = shown.matches("tests.rs:").count();
    assert!(places >= 2, "one for each thread: {shown}");
}

#[test]
#[ignore = "panic_text_reaches_nobody starts it"]
fn a_program_that_panics() {
    if !is_started_by_a_test() {
        return;
    }
    // On Windows each message is a box that waits for its button.
    #[cfg(windows)]
    crate::start_tests::close_all_messages();
    install_panic_hook();
    let other = thread::spawn(|| panic!("{SECRET}"));
    assert!(other.join().is_err());
    assert!(panic::catch_unwind(|| panic!("{SECRET}")).is_err());
}
