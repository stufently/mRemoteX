//! Pasting, with a question before what a shell would run at once.

mod preview;

use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::prelude::*;
use gpui_kit::{App, ClipboardItem, Context, Window, div};
use mrx_term::{encode_paste, paste_needs_confirmation};

use super::TerminalView;
use crate::readable;
use crate::strings;
use preview::preview;

/// A paste above this is confirmed, whatever it is: it can take minutes.
const LARGE_PASTE: usize = 1024 * 1024;
/// A paste above this is refused: it waits in memory until the server takes it.
const MAX_PASTE: usize = 16 * 1024 * 1024;

impl TerminalView {
    pub(super) fn paste_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = cx.read_from_clipboard() {
            self.paste_item(item, window, cx);
        }
    }

    pub(super) fn paste_item(
        &mut self,
        item: ClipboardItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match item.text() {
            Some(text) => self.paste_text(text, window, cx),
            None => {
                self.paste_picture(item, false, cx);
            }
        }
    }

    pub fn paste_text(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        if text.is_empty() || !self.takes_input {
            return;
        }
        if text.len() > MAX_PASTE {
            window.defer(cx, refuse);
            return;
        }
        let mode = self.model_for_input().input_mode();
        let runs_at_once = paste_needs_confirmation(&text, mode);
        let large = text.len() > LARGE_PASTE;
        if !runs_at_once && !large {
            self.send(encode_paste(&text, mode), cx);
            return;
        }
        self.ask(text.into(), runs_at_once, window, cx);
    }

    /// `runs_at_once`: a shell would run the text without waiting for Enter.
    fn ask(
        &mut self,
        text: Rc<str>,
        runs_at_once: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let question = Question::new(&text, runs_at_once);
        let view = cx.weak_entity();
        // The view is in use here, and the dialog has to look at the window.
        window.defer(cx, move |window, cx| {
            confirm(question, window, cx, move |window, cx| {
                // An error means that the tab is closed.
                let _ = view.update(cx, |view, cx| {
                    view.paste_confirmed(text.clone(), runs_at_once, window, cx);
                });
            });
        });
    }

    /// The program may have changed the mode while the question was open. `warned`: the
    /// question said that the text would run. It is asked again at most once.
    pub(super) fn paste_confirmed(
        &mut self,
        text: Rc<str>,
        warned: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mode = self.model_for_input().input_mode();
        if paste_needs_confirmation(&text, mode) && !warned {
            self.ask(text, true, window, cx);
        } else {
            self.send(encode_paste(&text, mode), cx);
        }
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

impl Question {
    fn new(text: &str, runs_at_once: bool) -> Self {
        let unified = unify_line_ends(text);
        Self {
            title: if text.len() > LARGE_PASTE {
                strings::large_paste_title(text.len() as u64)
            } else {
                strings::paste_title(unified.lines().count())
            },
            warning: if runs_at_once {
                strings::PASTE_WARNING
            } else {
                strings::LARGE_PASTE_WARNING
            },
            preview: preview(&unified),
        }
    }
}

fn refuse(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |alert, _, _| {
        readable::explain(alert, strings::PASTE_TOO_LARGE_ADVICE)
            .title(strings::PASTE_TOO_LARGE)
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
        readable::explain(alert, warning)
            .title(title.clone())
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

#[cfg(test)]
mod tests;
