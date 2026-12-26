//! Texts that a screen reader finds. What the kit draws from a plain text it does not.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::label::Label;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::prelude::*;
use gpui_kit::{App, SharedString, rems};

/// The explanation under the title of a dialog.
pub fn description(text: impl Into<SharedString>, cx: &App) -> Label {
    Label::new(text)
        .id("description")
        .text_color(cx.theme().muted_foreground)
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
