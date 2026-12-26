//! Fields of the settings that take a number.

use std::ops::RangeInclusive;

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Entity, Window, px};
use mrx_store::Settings;

use super::view::note;
use super::{change, current};
use crate::strings;

/// A field that takes a number. It counts after Enter, or when the field is left.
pub(super) struct Number {
    id: &'static str,
    label: &'static str,
    note: &'static str,
    range: RangeInclusive<u32>,
    get: fn(&Settings) -> u32,
    set: fn(&mut Settings, u32),
    pub(super) field: Entity<InputState>,
    is_wrong: bool,
}

impl Number {
    pub(super) fn all(settings: &Settings, window: &mut Window, cx: &mut App) -> [Self; 2] {
        let mut field =
            |value: u32| cx.new(|cx| InputState::new(window, cx).default_value(value.to_string()));
        let (seconds, lines) = (Settings::CONNECT_TIMEOUT_SECS, Settings::SCROLLBACK);
        [
            Number {
                id: "scrollback",
                label: strings::SCROLLBACK_LINES,
                note: strings::SCROLLBACK_NOTE,
                range: lines,
                get: |settings| settings.scrollback,
                set: |settings, lines| settings.scrollback = lines,
                field: field(settings.scrollback),
                is_wrong: false,
            },
            Number {
                id: "connect-limit",
                label: strings::CONNECT_LIMIT,
                note: strings::CONNECT_LIMIT_NOTE,
                range: u32::from(*seconds.start())..=u32::from(*seconds.end()),
                get: |settings| settings.connect_timeout_secs.into(),
                set: |settings, seconds| {
                    // It is in the range, so it fits.
                    settings.connect_timeout_secs = seconds.try_into().unwrap_or(u16::MAX);
                },
                field: field(settings.connect_timeout_secs.into()),
                is_wrong: false,
            },
        ]
    }

    /// A number that is not possible stays in the field and does not count.
    pub(super) fn take(&mut self, cx: &mut App) {
        let typed = self.field.read(cx).text().to_string();
        let typed = typed.trim().parse().ok();
        let typed = typed.filter(|typed| self.range.contains(typed));
        self.is_wrong = typed.is_none();
        if let Some(typed) = typed
            && typed != (self.get)(&current(cx))
        {
            change(cx, |settings| (self.set)(settings, typed));
        }
    }

    pub(super) fn show(&self, cx: &App) -> Div {
        let danger = cx.theme().danger;
        let error = self.is_wrong.then(|| {
            Label::new(strings::not_in_range(&self.range))
                .id((self.id, 2_usize))
                .text_xs()
                .text_color(danger)
        });
        v_flex()
            .gap_1()
            .child(self.label)
            .child(
                Input::new(&self.field)
                    .id(self.id)
                    .aria_label(self.label)
                    .w(px(120.)),
            )
            .children(error)
            .child(note(self.id, self.note, cx))
    }
}
