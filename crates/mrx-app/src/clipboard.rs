//! Copying text.

use gpui_kit::{App, ClipboardItem, Window};

/// What has become of one try to copy.
#[cfg(test)]
pub enum Attempt {
    Done,
    /// Another program has the clipboard open.
    Busy,
    /// The clipboard has something newer than this copy.
    Changed,
}

/// Puts the text on the clipboard and calls `copied` once it is there.
pub fn copy(
    text: String,
    window: &mut Window,
    cx: &mut App,
    copied: impl FnOnce(&mut Window, &mut App) + 'static,
) {
    #[cfg(test)]
    if let Some(clipboard) = cx.try_global::<tests::TestClipboard>() {
        let _ = clipboard.attempt(&text);
        return copied(window, cx);
    }
    cx.write_to_clipboard(ClipboardItem::new_string(text));
    copied(window, cx);
}

#[cfg(all(test, windows))]
mod windows;

#[cfg(test)]
pub mod tests;
