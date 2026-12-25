//! Pasting, with a question before what a shell would run at once.

use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Window, div};
use mrx_term::{encode_paste, paste_needs_confirmation};

use super::TerminalView;
use crate::strings;

/// A paste above this is confirmed, whatever it is: it can take minutes.
const LARGE_PASTE: usize = 1024 * 1024;
/// A paste above this is refused: it waits in memory until the server takes it.
const MAX_PASTE: usize = 16 * 1024 * 1024;

const PREVIEW_LINES: usize = 5;
const PREVIEW_CHARS: usize = 60;

impl TerminalView {
    pub(super) fn paste_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.paste_text(text, window, cx);
        }
    }

    pub(super) fn paste_text(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        if text.is_empty() {
            return;
        }
        if text.len() > MAX_PASTE {
            window.defer(cx, refuse);
            return;
        }
        let mode = self.current_mode();
        let runs_at_once = paste_needs_confirmation(&text, mode);
        let large = text.len() > LARGE_PASTE;
        if !runs_at_once && !large {
            self.send(encode_paste(&text, mode));
            return;
        }
        let question = Question {
            title: if large {
                strings::large_paste_title(text.len() as u64)
            } else {
                strings::paste_title(unify_line_ends(&text).lines().count())
            },
            warning: if runs_at_once {
                strings::PASTE_WARNING
            } else {
                strings::LARGE_PASTE_WARNING
            },
            preview: preview(&unify_line_ends(&text)),
        };
        let view = cx.weak_entity();
        // The view is in use here, and the dialog has to look at the window.
        window.defer(cx, move |window, cx| {
            confirm(question, window, cx, move |_, cx| {
                // An error means that the tab is closed.
                let _ = view.update(cx, |view, _| {
                    view.send(encode_paste(&text, view.current_mode()));
                });
            });
        });
    }
}

/// As the terminal gets it: `\r\n`, `\r` and `\n` all end a line.
fn unify_line_ends(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

struct Question {
    title: String,
    warning: &'static str,
    preview: Vec<String>,
}

fn refuse(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |alert, _, _| {
        alert
            .title(strings::PASTE_TOO_LARGE)
            .description(strings::PASTE_TOO_LARGE_ADVICE)
            .footer(
                DialogFooter::new().child(
                    Button::new("paste-close")
                        .primary()
                        .label(strings::CLOSE)
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                ),
            )
    });
}

/// Calls `paste` only if the user presses the paste button. Enter and Escape
/// mean "Cancel".
fn confirm(
    question: Question,
    window: &mut Window,
    cx: &mut App,
    paste: impl Fn(&mut Window, &mut App) + 'static,
) {
    let Question {
        title,
        warning,
        preview,
    } = question;
    let family = super::paint::font_family(cx.text_system());
    let paste = Rc::new(paste);
    // The dialog gives the focus to its first control: "Cancel". Its own OK action,
    // which Enter runs when no button has the focus, closes it without a paste.
    window.open_alert_dialog(cx, move |alert, _, _| {
        let paste = paste.clone();
        let lines = preview.iter().map(|line| div().child(line.clone()));
        alert
            .title(title.clone())
            .description(warning)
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
        '\u{ad}' | '\u{61c}' | '\u{feff}' => '\u{fffd}',
        '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' => '\u{fffd}',
        // Tags: copies of ASCII that nobody sees.
        '\u{e0000}'..='\u{e007f}' => '\u{fffd}',
        c if c.is_control() => '\u{fffd}',
        c => c,
    }
}

#[cfg(test)]
mod tests;
