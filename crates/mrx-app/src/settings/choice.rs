//! Settings with a few values to choose from.

use gpui_kit::component::radio::RadioGroup;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{App, Div};
use mrx_store::{DoubleClick, Settings, ThemeChoice};

use super::change;
use super::view::note;
use crate::strings;

const THEMES: [ThemeChoice; 3] = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark];
const DOUBLE_CLICKS: [DoubleClick; 2] = [DoubleClick::Shell, DoubleClick::Sessions];

pub(super) fn theme(settings: &Settings, cx: &App) -> Div {
    let chosen = THEMES.iter().position(|theme| *theme == settings.theme);
    let themes = RadioGroup::horizontal("theme")
        .selected_index(chosen)
        .on_click(|index, _, cx| {
            if let Some(theme) = THEMES.get(*index) {
                change(cx, |settings| settings.theme = *theme);
            }
        })
        .children(THEMES.map(strings::theme));
    v_flex()
        .gap_2()
        .child(strings::THEME)
        .child(themes)
        .child(note("theme-note", strings::TERMINAL_IS_DARK, cx))
}

pub(super) fn double_click(settings: &Settings) -> Div {
    let mut all = DOUBLE_CLICKS.iter();
    let chosen = all.position(|choice| *choice == settings.double_click);
    let choices = RadioGroup::horizontal("double-click")
        .selected_index(chosen)
        .on_click(|index, _, cx| {
            if let Some(choice) = DOUBLE_CLICKS.get(*index) {
                change(cx, |settings| settings.double_click = *choice);
            }
        })
        .children(DOUBLE_CLICKS.map(strings::double_click));
    v_flex().gap_2().child(strings::DOUBLE_CLICK).child(choices)
}
