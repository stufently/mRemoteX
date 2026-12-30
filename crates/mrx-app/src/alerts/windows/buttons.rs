//! Hears that the taskbar has made the button of a window anew, as after a restart of the Explorer.
//! The number is gone then. Nothing in a hook may panic, as in `input_order/hook.rs`.

use std::cell::OnceCell;
use std::ptr::null_mut;

use tokio::sync::mpsc::UnboundedSender;
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CWPSTRUCT, CallNextHookEx, HC_ACTION, HHOOK, HOOKPROC, MSG, PEEK_MESSAGE_REMOVE_TYPE,
    PM_REMOVE, RegisterWindowMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_CALLWNDPROC,
    WH_GETMESSAGE, WINDOWS_HOOK_ID,
};
use windows_sys::w;

struct Watch {
    message: u32,
    events: UnboundedSender<()>,
}

thread_local! {
    static WATCH: OnceCell<Watch> = const { OnceCell::new() };
}

/// Works until it is dropped, for the windows of this thread. Nothing says if the message comes
/// through the queue or straight to the window, so there is a hook for each way.
pub struct Hooks([HHOOK; 2]);

/// Call it once in a thread.
pub fn watch(events: UnboundedSender<()>) -> Hooks {
    // SAFETY: the name ends with NUL.
    let message = unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) };
    WATCH.with(|watch| {
        let _ = watch.set(Watch { message, events });
    });
    Hooks([
        hook(WH_GETMESSAGE, Some(on_posted)),
        hook(WH_CALLWNDPROC, Some(on_sent)),
    ])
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
        look_at(unsafe { (*(message as *const MSG)).message });
    }
    // SAFETY: the values go on as they came. Windows ignores the first one.
    unsafe { CallNextHookEx(null_mut(), code, removal, message) }
}

unsafe extern "system" fn on_sent(code: i32, from: WPARAM, message: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: with this code Windows passes a pointer to this structure.
        look_at(unsafe { (*(message as *const CWPSTRUCT)).message });
    }
    // SAFETY: as above.
    unsafe { CallNextHookEx(null_mut(), code, from, message) }
}

fn look_at(message: u32) {
    let _ = WATCH.try_with(|watch| {
        // Zero: Windows has given the name no number.
        if let Some(watch) = watch.get()
            && message != 0
            && message == watch.message
        {
            let _ = watch.events.send(());
        }
    });
}

#[cfg(test)]
mod tests;
