//! A paste of a picture. The window sends it and types its path.

use std::cell::Cell;

use gpui_kit::{ClipboardEntry, ClipboardItem, Context, EventEmitter, Image, KeyDownEvent};

use super::TerminalView;

/// What Ctrl+V sends. Agents look at the clipboard of their own computer then.
pub(super) const CTRL_V: &[u8] = b"\x16";
const PASTE_BEGINS: &[u8] = b"\x1b[200~";

/// A person has pasted a picture.
pub struct Pictured {
    pub image: Image,
    /// With Ctrl+V, which means something else to most programs.
    pub by_ctrl_v: bool,
}

impl EventEmitter<Pictured> for TerminalView {}

/// What went out to the session.
#[derive(Default)]
pub(super) struct Inputs {
    all: Cell<usize>,
    /// Without text: a key such as Enter or Ctrl+B, or the mouse.
    keys: Cell<usize>,
}

impl Inputs {
    pub(super) fn note(&self, bytes: &[u8]) {
        self.all.set(self.all.get() + 1);
        let is_text = bytes.starts_with(PASTE_BEGINS)
            || bytes
                .iter()
                .all(|byte| *byte >= b' ' || matches!(byte, b'\t' | 0x08));
        if !is_text {
            self.keys.set(self.keys.get() + 1);
        }
    }
}

/// Text before a picture wins: a spreadsheet copies both.
pub(super) fn picture_in(item: ClipboardItem) -> Option<Image> {
    if item.text().is_some() {
        return None;
    }
    item.into_entries().find_map(|entry| match entry {
        ClipboardEntry::Image(image) => Some(image),
        _ => None,
    })
}

impl TerminalView {
    /// `false`: there is no picture, or nobody could take it.
    pub(super) fn paste_picture(
        &self,
        item: ClipboardItem,
        by_ctrl_v: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let image = picture_in(item).filter(|_| self.takes_input);
        let is_there = image.is_some();
        if let Some(image) = image {
            cx.emit(Pictured { image, by_ctrl_v });
        }
        is_there
    }

    /// `true`: the window decides what becomes of this Ctrl+V.
    pub(super) fn ctrl_v(&self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        if event.is_held {
            return false;
        }
        let item = cx.read_from_clipboard();
        item.is_some_and(|item| self.paste_picture(item, true, cx))
    }

    /// The program gets the key after all.
    pub fn send_ctrl_v(&mut self, cx: &mut Context<Self>) {
        self.send(CTRL_V.to_vec(), cx);
    }

    /// Another number after all that a person has sent.
    pub fn inputs(&self) -> usize {
        self.inputs.all.get()
    }

    /// Another number after what can bring something else to the screen.
    pub fn keys_sent(&self) -> usize {
        self.inputs.keys.get()
    }

    /// Whether the program looks like a line to type into. Both agents take a paste as one piece and
    /// leave the cursor keys as they are; an editor changes them.
    pub fn is_line(&self) -> bool {
        let mode = self.current_mode();
        mode.bracketed_paste && !mode.app_cursor
    }
}
