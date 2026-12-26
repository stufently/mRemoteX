//! Light or dark. The terminal is dark in both.

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Context, Window};
use mrx_store::ThemeChoice;

use super::{Preferences, current, note_place, place};

/// The window looks like the settings say, now and after each change of them or of the system,
/// and the settings know where the window is.
pub fn follow<V: 'static>(window: &mut Window, cx: &mut Context<V>) {
    let mut applied = current(cx).theme;
    apply(applied, window, cx);
    cx.observe_global_in::<Preferences>(window, move |_, window, cx| {
        let theme = current(cx).theme;
        // Moving the window changes the settings all the time.
        if theme != applied {
            applied = theme;
            apply(theme, window, cx);
        }
    })
    .detach();
    cx.observe_window_appearance(window, |_, window, cx| {
        if current(cx).theme == ThemeChoice::System {
            apply(ThemeChoice::System, window, cx);
        }
    })
    .detach();
    cx.observe_window_bounds(window, |_, window, cx| {
        note_place(place::of(window.window_bounds()), cx);
    })
    .detach();
}

fn apply(theme: ThemeChoice, window: &mut Window, cx: &mut App) {
    match theme {
        ThemeChoice::System => Theme::sync_system_appearance(Some(window), cx),
        ThemeChoice::Light => Theme::change(ThemeMode::Light, Some(window), cx),
        ThemeChoice::Dark => Theme::change(ThemeMode::Dark, Some(window), cx),
    }
}
