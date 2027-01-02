//! Which notifications of Windows somebody wants.

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div};
use mrx_store::Settings;

use super::change;
use super::view::note;
use crate::alerts::permission;
use crate::check_box::with_enter;
use crate::strings;

pub(super) fn show(settings: &Settings, cx: &App) -> Div {
    let is_on = settings.notifications;
    let refused = strings::windows_refuses(permission(cx)).filter(|_| is_on);
    let refused = refused.map(|text| {
        Label::new(text)
            .id("notifications-refused")
            .text_xs()
            .text_color(cx.theme().danger)
    });
    let main = check_box("notifications", strings::NOTIFICATIONS, is_on, |settings| {
        &mut settings.notifications
    });
    let ended = check_box(
        "notify-ended",
        strings::NOTIFY_ENDED,
        settings.notify_ended,
        |settings| &mut settings.notify_ended,
    );
    let messages = check_box(
        "notify-messages",
        strings::NOTIFY_MESSAGES,
        settings.notify_messages,
        |settings| &mut settings.notify_messages,
    );
    let text = check_box(
        "notify-text",
        strings::NOTIFY_TEXT,
        settings.notify_text,
        |settings| &mut settings.notify_text,
    );
    let answer = check_box(
        "notify-answer",
        strings::NOTIFY_ANSWER,
        settings.notify_answer,
        |settings| &mut settings.notify_answer,
    );
    v_flex()
        .gap_1()
        .child(main)
        .child(note("notifications", strings::NOTIFICATIONS_NOTE, cx))
        .children(refused)
        .child(
            v_flex()
                .pl_6()
                .gap_1()
                .child(ended.disabled(!is_on))
                .child(messages.disabled(!is_on))
                .child(text.disabled(!is_on))
                .child(answer.disabled(!is_on || !settings.notify_text)),
        )
}

fn check_box(
    id: &'static str,
    label: &'static str,
    is_on: bool,
    field: fn(&mut Settings) -> &mut bool,
) -> Checkbox {
    let check_box =
        Checkbox::new(id)
            .label(label)
            .checked(is_on)
            .on_click(move |checked, _, cx| {
                change(cx, |settings| *field(settings) = *checked);
            });
    with_enter(check_box, |_, _, _| {})
}
