//! Copying text, also while another program has the clipboard open.
//!
//! GPUI tries once and does not say if it worked. Clipboard managers and remote desktops
//! open the clipboard after every change, so a failed try is nothing unusual.

#[cfg(windows)]
pub mod windows;

use std::time::Duration;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::{App, ClipboardItem, Global, Task, Window};

use crate::strings;

/// How long to go on trying, and how long to wait between two tries.
pub const LIMIT: Duration = Duration::from_secs(1);
pub const PAUSE: Duration = Duration::from_millis(25);

/// What has become of one try to copy.
pub enum Attempt {
    Done,
    /// Another program has the clipboard open.
    Busy,
    /// The clipboard has something newer than this copy, or does not take it.
    Changed,
}

/// The tries of the last copy, from any part of the program. Dropping them ends them.
#[derive(Default)]
struct Tries {
    _task: Option<Task<Option<()>>>,
}

impl Global for Tries {}

/// The notice that the last copy has failed. There is never more than one.
struct CopyFailed;

/// Puts the text on the clipboard and calls `copied` once it is there. If another program
/// has the clipboard, this goes on for a second and then tells the user. The window does
/// not wait. Another copy takes the place of this one.
pub fn copy(
    text: String,
    window: &mut Window,
    cx: &mut App,
    copied: impl FnOnce(&mut Window, &mut App) + 'static,
) {
    let attempts = |window: &Window, cx: &mut App| attempts(text, window, cx);
    keep_trying(attempts, strings::COPY_FAILED, window, cx, copied);
}

/// The same for anything that goes to the clipboard. `attempts` makes the function that is one
/// try, `failure` is what the user reads if none has worked.
pub fn keep_trying(
    attempts: impl FnOnce(&Window, &mut App) -> Box<dyn FnMut(&mut App) -> Attempt>,
    failure: &'static str,
    window: &mut Window,
    cx: &mut App,
    copied: impl FnOnce(&mut Window, &mut App) + 'static,
) {
    let tell_failure = move |window: &mut Window, cx: &mut App| {
        let notice = Notification::error(failure).id::<CopyFailed>();
        window.push_notification(notice, cx);
    };
    let clock = cx.background_executor().clone();
    let start = clock.now();
    // Before the first try: the old text must never come over the new one.
    cx.set_global(Tries::default());
    let mut attempt = attempts(window, cx);
    match attempt(cx) {
        Attempt::Done => return copied(window, cx),
        Attempt::Changed => return tell_failure(window, cx),
        Attempt::Busy => {}
    }
    // Ends without a result if the window closes.
    let task = window.spawn(cx, async move |cx| {
        loop {
            clock.timer(PAUSE).await;
            // The window can be blocked for longer than that. Nobody expects the text then.
            if clock.now() - start >= LIMIT {
                return cx.update(tell_failure).ok();
            }
            match cx.update(|_, cx| attempt(cx)).ok()? {
                Attempt::Done => return cx.update(copied).ok(),
                Attempt::Busy => {}
                Attempt::Changed => return cx.update(tell_failure).ok(),
            }
        }
    });
    cx.set_global(Tries { _task: Some(task) });
}

/// Every call is one try to copy this text.
fn attempts(text: String, window: &Window, cx: &App) -> Box<dyn FnMut(&mut App) -> Attempt> {
    #[cfg(test)]
    if let Some(clipboard) = cx.try_global::<tests::TestClipboard>().cloned() {
        return Box::new(move |_| clipboard.attempt(&text));
    }
    // The windows of tests have no handle and use the clipboard of GPUI, which is not
    // the real one there.
    #[cfg(windows)]
    if let Some(owner) = windows::handle(window) {
        let mut clipboard = windows::SystemClipboard::new(owner, &text);
        return Box::new(move |_| clipboard.attempt());
    }
    let _ = (window, cx);
    Box::new(move |cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        Attempt::Done
    })
}

#[cfg(test)]
pub mod tests;
