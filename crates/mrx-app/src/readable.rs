//! Texts that a screen reader finds. What the kit draws from a plain text it does not.

use gpui_kit::component::dialog::AlertDialog;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyView, App, Div, Role, SharedString, Stateful, TestSupportExt as _, Window, div, px, rems,
};

/// A text in the window itself. It is not read aloud when it changes, as a countdown does.
pub fn text(id: &'static str, text: impl Into<SharedString>) -> Stateful<Div> {
    let text = text.into();
    div()
        .id(id)
        .role(Role::Label)
        .aria_value(text.clone())
        .child(text)
}

/// The same in one line whatever its length. All of it is under the pointer.
pub fn line(id: &'static str, text: impl Into<SharedString>) -> Stateful<Div> {
    let text = text.into();
    line_with_hint(id, text.clone(), text)
}

/// The same with another text under the pointer. What is there does not change while it is open.
pub fn line_with_hint(
    id: &'static str,
    text: impl Into<SharedString>,
    hint: impl Into<SharedString>,
) -> Stateful<Div> {
    let (all, hint) = (text.into(), hint.into());
    // A line break in it would make another line.
    self::text(id, all.replace(['\r', '\n'], " "))
        .aria_value(all)
        .min_w_0()
        .truncate()
        .tooltip(whole_text(hint))
}

/// A short text in one line that is read aloud when it appears or changes, for what a person has to
/// hear who is somewhere else in the window. With another `turn` the same text is read once more. All
/// of it is under the pointer.
pub fn spoken_line(id: &'static str, turn: usize, text: impl Into<SharedString>) -> Stateful<Div> {
    let text = text.into();
    // This one has no role, so a screen reader finds the text only once.
    div()
        .id(id)
        .min_w_0()
        .tooltip(whole_text(text.clone()))
        .child(LiveRegion::new(("spoken", turn), text).truncate())
}

/// For a tooltip.
pub fn whole_text(text: SharedString) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| {
        let text = text.clone();
        Tooltip::element(move |_, _| self::text("whole-text", text.clone()).test_support())
            .max_w(px(480.))
            .build(window, cx)
    }
}

/// The explanation under the title of a dialog. The kit draws it and gives it to the dialog, so
/// that it is read when the dialog opens, but there is no element with it inside. So one lies over
/// the title and the text, and draws nothing. The place of the icon is the only one there.
pub fn explain(dialog: AlertDialog, text: impl Into<SharedString>) -> AlertDialog {
    let text = text.into();
    let element = div()
        .id("description")
        .test_support()
        .role(Role::Label)
        .aria_value(text.clone())
        .absolute()
        .inset_0();
    dialog.description(text).icon(element)
}

/// A short message over the window. It is read aloud when it appears. The text must be safe to
/// show, as in every other place.
pub fn notice(text: impl Into<SharedString>) -> Notification {
    let text = text.into();
    Notification::new().content(move |_, _, _| {
        // As the kit draws its own messages.
        LiveRegion::new("notice", text.clone())
            .text_sm()
            .line_height(rems(1.25))
            .into_any_element()
    })
}

pub fn error(text: impl Into<SharedString>) -> Notification {
    notice(text).with_type(NotificationType::Error)
}

pub fn info(text: impl Into<SharedString>) -> Notification {
    notice(text).with_type(NotificationType::Info)
}

pub fn success(text: impl Into<SharedString>) -> Notification {
    notice(text).with_type(NotificationType::Success)
}
