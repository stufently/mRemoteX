//! Tells the user about failures that the window itself cannot show.

use std::io::Write as _;
use std::panic::{self, PanicHookInfo};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, ThreadId};

use crate::strings;

type Hook = Box<dyn Fn(&PanicHookInfo<'_>) + Send + Sync>;

/// Shows a panic to the user: a release build has no console to print it to. Call
/// it on the main thread.
pub fn install_panic_hook() {
    // The usual hook prints the panic message, which may contain data.
    let verbose = cfg!(debug_assertions).then(panic::take_hook);
    let main = thread::current().id();
    panic::set_hook(panic_hook(main, verbose, log, show));
}

/// Reports only the first panic, and only where it happened: the panic message
/// may contain data that must not be shown, and later panics are usually
/// consequences of the first one.
///
/// `report` gets `true` if it has to wait for the user. After a panic of the main
/// thread the program ends. Another thread may hold a lock that the window needs,
/// so it must go on.
fn panic_hook(
    main: ThreadId,
    verbose: Option<Hook>,
    log: impl Fn(&str) + Send + Sync + 'static,
    report: impl Fn(&str, bool) + Send + Sync + 'static,
) -> Hook {
    let reported = AtomicBool::new(false);
    Box::new(move |info| {
        let text = info.location().map(strings::internal_error);
        match (&verbose, &text) {
            (Some(verbose), _) => verbose(info),
            (None, Some(text)) => log(text),
            (None, None) => {}
        }
        if let Some(text) = text
            && !reported.swap(true, Ordering::Relaxed)
        {
            report(&text, thread::current().id() == main);
        }
    })
}

/// Unlike `eprintln!`, this does not panic if nobody can read it.
fn log(text: &str) {
    let _ = writeln!(std::io::stderr(), "{}: {text}", strings::APP_TITLE);
}

/// Shows the message and returns when the user has closed it.
pub fn show_error(message: &str) {
    show(message, true);
}

#[cfg(windows)]
fn show(message: &str, wait: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MessageBoxW,
    };

    let text = wide(message);
    let title = wide(strings::APP_TITLE);
    // A message box runs its own message loop. On the main thread that loop would
    // re-enter GPUI, which may be in the middle of an update or a panic.
    let message_box = thread::Builder::new().spawn(move || {
        // SAFETY: both strings end with NUL and outlive the call; a null owner is allowed.
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
            );
        }
    });
    if wait && let Ok(message_box) = message_box {
        // The thread only shows the box; if it failed, nothing else can be shown.
        let _ = message_box.join();
    }
}

/// Shows the message on stderr.
#[cfg(not(windows))]
fn show(message: &str, _wait: bool) {
    log(message);
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// Two panics on a thread with the hook. Gives what was logged and reported.
    fn panic_twice(on_main: bool) -> (Vec<String>, Vec<(String, bool)>) {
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
                None,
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
                assert!(text.contains("fatal.rs:"), "{text}");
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
}
