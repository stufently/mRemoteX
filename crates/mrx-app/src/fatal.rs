//! Tells the user about failures that the window itself cannot show.

use std::{
    panic,
    sync::atomic::{AtomicBool, Ordering},
};

use crate::strings;

/// Shows a panic to the user: a release build has no console to print it to.
pub fn install_panic_hook() {
    install_panic_hook_with(show_error);
}

/// Reports only the first panic, and only where it happened: the panic message
/// may contain data that must not be shown, and later panics are usually
/// consequences of the first one.
fn install_panic_hook_with(report: impl Fn(&str) + Send + Sync + 'static) {
    let previous = panic::take_hook();
    let reported = AtomicBool::new(false);
    panic::set_hook(Box::new(move |info| {
        previous(info);
        if !reported.swap(true, Ordering::Relaxed)
            && let Some(location) = info.location()
        {
            report(&strings::internal_error(location));
        }
    }));
}

/// Shows the message and returns when the user has closed it.
#[cfg(windows)]
pub fn show_error(message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MessageBoxW,
    };

    let text = wide(message);
    let title = wide(strings::APP_TITLE);
    // A message box runs its own message loop. On the main thread that loop would
    // re-enter GPUI, which may be in the middle of an update or a panic.
    let message_box = std::thread::Builder::new().spawn(move || {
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
    if let Ok(message_box) = message_box {
        // The thread only shows the box; if it failed, nothing else can be shown.
        let _ = message_box.join();
    }
}

/// Shows the message on stderr.
#[cfg(not(windows))]
pub fn show_error(message: &str) {
    eprintln!("{}: {message}", strings::APP_TITLE);
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn panic_hook_reports_first_location_without_the_message() {
        let reports = Arc::new(Mutex::new(Vec::new()));
        let sink = reports.clone();
        let previous = panic::take_hook();
        install_panic_hook_with(move |text| sink.lock().unwrap().push(text.to_owned()));

        for _ in 0..2 {
            let result = std::thread::spawn(|| panic!("password=hunter2")).join();
            assert!(result.is_err());
        }
        panic::set_hook(previous);

        let reports = reports.lock().unwrap();
        assert_eq!(reports.len(), 1);
        assert!(reports[0].contains("fatal.rs:"), "{}", reports[0]);
        assert!(!reports[0].contains("hunter2"), "{}", reports[0]);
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
