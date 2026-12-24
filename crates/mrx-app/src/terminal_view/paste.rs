//! The question before a paste that a shell would run at once.

use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::prelude::*;
use gpui_kit::{App, Window, div};

use crate::strings;

const PREVIEW_LINES: usize = 5;
const PREVIEW_CHARS: usize = 60;

/// Calls `paste` only if the user presses the paste button. Enter and Escape
/// mean "Cancel".
pub(super) fn confirm(
    text: &str,
    window: &mut Window,
    cx: &mut App,
    paste: impl Fn(&mut Window, &mut App) + 'static,
) {
    // As the terminal gets it: `\r\n`, `\r` and `\n` all end a line.
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let title = strings::paste_title(text.lines().count());
    let preview = preview(&text);
    let family = super::paint::font_family(cx.text_system());
    let paste = Rc::new(paste);
    let cancel_focus = cx.focus_handle();
    let focus = cancel_focus.clone();
    // The dialog's own OK action closes it without a paste. Enter runs that
    // action when no button has the focus.
    window.open_alert_dialog(cx, move |alert, _, _| {
        let paste = paste.clone();
        let lines = preview.iter().map(|line| div().child(line.clone()));
        alert
            .title(title.clone())
            .description(strings::PASTE_WARNING)
            .child(
                div()
                    .font_family(family)
                    .text_sm()
                    .overflow_hidden()
                    .children(lines),
            )
            .footer(
                DialogFooter::new()
                    .child(
                        Button::new("paste-cancel")
                            .primary()
                            .label(strings::CANCEL)
                            .track_focus(&focus)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(Button::new("paste-confirm").label(strings::PASTE).on_click(
                        move |_, window, cx| {
                            window.close_dialog(cx);
                            paste(window, cx);
                        },
                    )),
            )
    });
    window.focus(&cancel_focus, cx);
}

/// The start of the text, small enough for the dialog.
fn preview(text: &str) -> Vec<String> {
    let mut lines = text.lines();
    let mut preview: Vec<_> = lines.by_ref().take(PREVIEW_LINES).map(shorten).collect();
    if lines.next().is_some() {
        preview.push("…".into());
    }
    preview
}

fn shorten(line: &str) -> String {
    let mut chars = line.chars();
    let mut short: String = chars.by_ref().take(PREVIEW_CHARS).map(visible).collect();
    if chars.next().is_some() {
        short.push('…');
    }
    short
}

/// Nothing in the preview may hide or reorder the text around it.
fn visible(c: char) -> char {
    match c {
        '\t' => ' ',
        '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' => '\u{fffd}',
        c if c.is_control() => '\u{fffd}',
        c => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_is_short_and_shows_hidden_characters() {
        let long = "ж".repeat(PREVIEW_CHARS + 1);
        let text = format!("a\tb\x1b[31m\u{202e}\n{long}\n3\n4\n5\n6");
        let preview = preview(&text);
        assert_eq!(preview.len(), PREVIEW_LINES + 1);
        assert_eq!(preview[0], "a b\u{fffd}[31m\u{fffd}");
        assert_eq!(preview[1], format!("{}…", "ж".repeat(PREVIEW_CHARS)));
        assert_eq!(preview[5], "…");
        assert_eq!(super::preview("one\ntwo\n"), ["one", "two"]);
    }
}
