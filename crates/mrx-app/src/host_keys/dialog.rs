//! The dialog about the key of a server.

use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogFooter, DialogId};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, SharedString, Window, div, px};

use super::Notice;
use crate::strings;

/// The second click of a double click must not agree to a question that has just
/// appeared under the pointer.
const TOO_FAST: Duration = Duration::from_millis(500);

/// Shows the notice. `answer` gets `true` only from the button "Trust and
/// connect"; Enter, Escape and the other button mean "no".
pub fn open(
    notice: &Notice,
    known_hosts: &Path,
    window: &mut Window,
    cx: &mut App,
    answer: impl Fn(bool, &mut Window, &mut App) + 'static,
) -> DialogId {
    let (title, text, rows, advice) = match notice {
        Notice::Unknown {
            host,
            algorithm,
            fingerprint,
        } => (
            strings::UNKNOWN_KEY,
            strings::UNKNOWN_KEY_TEXT,
            vec![
                (strings::SERVER, strings::address(host)),
                (strings::ALGORITHM, algorithm.clone()),
                (strings::FINGERPRINT, fingerprint.clone()),
            ],
            None,
        ),
        Notice::Changed { host, old, new } => (
            strings::CHANGED_KEY,
            strings::CHANGED_KEY_TEXT,
            vec![
                (strings::SERVER, strings::address(host)),
                (strings::OLD_FINGERPRINT, old.clone()),
                (strings::NEW_FINGERPRINT, new.clone()),
            ],
            Some(strings::changed_key_advice(known_hosts)),
        ),
    };
    let rows: Vec<_> = rows
        .into_iter()
        .map(|(name, value)| (name, SharedString::from(value)))
        .collect();
    let advice = advice.map(SharedString::from);
    let can_trust = matches!(notice, Notice::Unknown { .. });
    let answer = Rc::new(answer);
    let opened = Instant::now();

    // The dialog gives the focus to its first control: the refusal.
    window.open_alert_dialog(cx, move |alert, _, cx| {
        let muted = cx.theme().muted_foreground;
        let rows = rows.iter().map(|(name, value)| {
            v_flex()
                .child(Label::new(*name).id(*name).text_xs().text_color(muted))
                .child(div().w_full().child(value.clone()))
        });
        let (closed, refused, trusted) = (answer.clone(), answer.clone(), answer.clone());
        let refusal = match can_trust {
            true => strings::CANCEL,
            false => strings::CLOSE,
        };
        alert
            .width(px(560.))
            .title(title)
            .description(text)
            .child(v_flex().gap_2().text_sm().children(rows))
            .children(advice.clone().map(|advice| div().text_sm().child(advice)))
            .on_close(move |_, window, cx| closed(false, window, cx))
            .footer(
                DialogFooter::new()
                    .child(
                        Button::new("key-refuse")
                            .primary()
                            .label(refusal)
                            .on_click(move |_, window, cx| refused(false, window, cx)),
                    )
                    .when(can_trust, |footer| {
                        footer.child(Button::new("key-trust").label(strings::TRUST).on_click(
                            move |_, window, cx| {
                                if opened.elapsed() >= TOO_FAST {
                                    trusted(true, window, cx);
                                }
                            },
                        ))
                    }),
            )
    })
}
