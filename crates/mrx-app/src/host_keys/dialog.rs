//! The dialog about the key of a server.

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, SharedString, Window, px};

use super::Notice;
use crate::double_click::{Guarded, Typing};
use crate::readable;
use crate::strings;

/// Shows the notice. `answer` gets `true` only from the button that says so; Enter, Escape
/// and the other button mean "no".
pub fn open(
    notice: &Notice,
    window: &mut Window,
    cx: &mut App,
    answer: impl Fn(bool, &mut Window, &mut App) + 'static,
) -> Guarded {
    let Content {
        title,
        text,
        rows,
        advice,
        agree,
    } = content(notice);
    let typing = Typing::unexpected(window, cx);
    let (answered, shown) = (typing.clone(), typing.clone());
    let answer = Rc::new(move |agreed, window: &mut Window, cx: &mut App| {
        answered.stop();
        answer(agreed, window, cx);
    });

    // The dialog gives the focus to its first control: the refusal.
    let dialog = window.open_alert_dialog(cx, move |alert, _, cx| {
        let muted = cx.theme().muted_foreground;
        let rows = rows.iter().map(|(name, value)| {
            v_flex()
                .child(Label::new(*name).id(*name).text_xs().text_color(muted))
                .child(Label::new(value.clone()).id((*name, 1_usize)).w_full())
        });
        let (closed, refused, trusted) = (answer.clone(), answer.clone(), answer.clone());
        let refusal = match agree {
            Some(_) => strings::CANCEL,
            None => strings::CLOSE,
        };
        readable::explain(alert, text)
            .width(px(560.))
            .title(title)
            .child(v_flex().gap_2().text_sm().children(rows))
            .children(advice.map(|advice| Label::new(advice).id("key-advice").text_sm()))
            .on_close(move |_, window, cx| closed(false, window, cx))
            .footer(
                typing.around(
                    DialogFooter::new()
                        .child(
                            Button::new("key-refuse")
                                .primary()
                                .label(refusal)
                                .on_click(move |_, window, cx| refused(false, window, cx)),
                        )
                        .children(agree.map(|(id, label)| {
                            let button = Button::new(id).label(label);
                            typing.yes(
                                button.on_click(move |_, window, cx| trusted(true, window, cx)),
                            )
                        })),
                ),
            )
    });
    Guarded {
        dialog,
        typing: shown,
    }
}

struct Content {
    title: &'static str,
    text: &'static str,
    rows: Vec<(&'static str, SharedString)>,
    advice: Option<&'static str>,
    /// The id and the label of the button that says "yes".
    agree: Option<(&'static str, &'static str)>,
}

fn content(notice: &Notice) -> Content {
    let changed = |host, old: &String, new: &String| {
        vec![
            (strings::SERVER, strings::address(host).into()),
            (strings::OLD_FINGERPRINT, old.into()),
            (strings::NEW_FINGERPRINT, new.into()),
        ]
    };
    match notice {
        Notice::Unknown {
            host,
            algorithm,
            fingerprint,
        } => Content {
            title: strings::UNKNOWN_KEY,
            text: strings::UNKNOWN_KEY_TEXT,
            rows: vec![
                (strings::SERVER, strings::address(host).into()),
                (strings::ALGORITHM, algorithm.into()),
                (strings::FINGERPRINT, fingerprint.into()),
            ],
            advice: None,
            agree: Some(("key-trust", strings::TRUST)),
        },
        Notice::Changed { host, old, new } => Content {
            title: strings::CHANGED_KEY,
            text: strings::CHANGED_KEY_TEXT,
            rows: changed(host, old, new),
            advice: Some(strings::CHANGED_KEY_ADVICE),
            agree: None,
        },
        Notice::Replace { host, old, new } => Content {
            title: strings::REPLACE_KEY,
            text: strings::REPLACE_KEY_TEXT,
            rows: changed(host, old, new),
            advice: None,
            agree: Some(("key-replace", strings::REPLACE)),
        },
    }
}
