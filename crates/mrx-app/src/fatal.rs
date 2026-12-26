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
    // It takes the place of the usual hook, which prints the panic message.
    panic::set_hook(panic_hook(thread::current().id(), log, show));
}

/// Reports only the first panic, and only where it happened: the panic message
/// may contain data that must not be shown, and later panics are usually
/// consequences of the first one. The first of the main thread is always reported: the
/// program ends with it, and nobody may wonder why.
///
/// `report` gets `true` if it has to wait for the user. After a panic of the main
/// thread the program ends. Another thread may hold a lock that the window needs,
/// so it must go on.
fn panic_hook(
    main: ThreadId,
    log: impl Fn(&str) + Send + Sync + 'static,
    report: impl Fn(&str, bool) + Send + Sync + 'static,
) -> Hook {
    let (reported, reported_on_main) = (AtomicBool::new(false), AtomicBool::new(false));
    Box::new(move |info| {
        let Some(text) = info.location().map(strings::internal_error) else {
            return;
        };
        log(&text);
        let on_main = thread::current().id() == main;
        let first = !reported.swap(true, Ordering::Relaxed);
        let first_on_main = on_main && !reported_on_main.swap(true, Ordering::Relaxed);
        if first || first_on_main {
            report(&text, on_main);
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
mod tests;
