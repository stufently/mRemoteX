//! What Windows says by itself: that there is a new taskbar button, and errors that GPUI only
//! writes to the log. Nothing in a hook may panic, as in `input_order/hook.rs`.

use std::cell::OnceCell;
use std::ptr::null_mut;

use log::{LevelFilter, Log, Metadata, Record};
use tokio::sync::mpsc::UnboundedSender;
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CWPSTRUCT, CallNextHookEx, HC_ACTION, HHOOK, HOOKPROC, MSG, PEEK_MESSAGE_REMOVE_TYPE,
    PM_REMOVE, RegisterWindowMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_CALLWNDPROC,
    WH_GETMESSAGE, WINDOWS_HOOK_ID,
};
use windows_sys::w;

use super::journal::safe_problem;
use crate::strings;

pub enum Heard {
    /// The taskbar has made the button anew, and the number is gone.
    ButtonCreated {
        /// Through the queue, and not straight to the window.
        posted: bool,
    },
    /// Safe to show.
    Problem(String),
}

struct Watch {
    message: u32,
    events: UnboundedSender<Heard>,
}

thread_local! {
    static WATCH: OnceCell<Watch> = const { OnceCell::new() };
}

/// Works until it is dropped, for the windows of this thread.
pub struct Hooks([HHOOK; 2]);

/// Call it once, before the first window opens.
pub fn start(events: UnboundedSender<Heard>) -> Hooks {
    if log::set_boxed_logger(Box::new(Problems(events.clone()))).is_ok() {
        log::set_max_level(LevelFilter::Warn);
    }
    watch(events)
}

fn watch(events: UnboundedSender<Heard>) -> Hooks {
    // SAFETY: the name ends with NUL.
    let message = unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) };
    let hooks = [
        hook(WH_GETMESSAGE, Some(on_posted)),
        hook(WH_CALLWNDPROC, Some(on_sent)),
    ];
    // Otherwise it would look as if Windows never says it.
    if message == 0 || hooks.iter().any(|hook| hook.is_null()) {
        let _ = events.send(Heard::Problem(safe_problem(strings::NOT_WATCHING)));
    }
    WATCH.with(|watch| {
        let _ = watch.set(Watch { message, events });
    });
    Hooks(hooks)
}

fn hook(kind: WINDOWS_HOOK_ID, on_message: HOOKPROC) -> HHOOK {
    // SAFETY: both functions have the signature of their kind of hook. A hook for one thread of
    // this process needs no module.
    unsafe { SetWindowsHookExW(kind, on_message, null_mut(), GetCurrentThreadId()) }
}

impl Drop for Hooks {
    fn drop(&mut self) {
        for hook in self.0 {
            // SAFETY: the handle is given back once. Windows refuses one that is null.
            unsafe { UnhookWindowsHookEx(hook) };
        }
    }
}

unsafe extern "system" fn on_posted(code: i32, removal: WPARAM, message: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && removal as PEEK_MESSAGE_REMOVE_TYPE & PM_REMOVE != 0 {
        // SAFETY: with this code Windows passes a pointer to a message.
        look_at(unsafe { (*(message as *const MSG)).message }, true);
    }
    // SAFETY: the values go on as they came. Windows ignores the first one.
    unsafe { CallNextHookEx(null_mut(), code, removal, message) }
}

unsafe extern "system" fn on_sent(code: i32, from: WPARAM, message: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: with this code Windows passes a pointer to this structure.
        look_at(unsafe { (*(message as *const CWPSTRUCT)).message }, false);
    }
    // SAFETY: as above.
    unsafe { CallNextHookEx(null_mut(), code, from, message) }
}

fn look_at(message: u32, posted: bool) {
    let _ = WATCH.try_with(|watch| {
        // Zero: Windows has given the name no number.
        if let Some(watch) = watch.get()
            && message != 0
            && message == watch.message
        {
            let _ = watch.events.send(Heard::ButtonCreated { posted });
        }
    });
}

struct Problems(UnboundedSender<Heard>);

impl Log for Problems {
    /// GPUI finds the name of a crate only in its own source folder: from crates.io it is empty.
    fn enabled(&self, metadata: &Metadata) -> bool {
        let target = metadata.target();
        let is_ours = target.is_empty() || target.starts_with("gpui_platform_windows");
        is_ours && metadata.level() <= LevelFilter::Warn
    }

    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) {
            let text = safe_problem(&record.args().to_string());
            let _ = self.0.send(Heard::Problem(text));
        }
    }

    fn flush(&self) {}
}

#[cfg(test)]
mod tests;
