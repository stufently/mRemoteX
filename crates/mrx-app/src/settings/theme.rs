//! Light or dark. The terminal is dark in both.

mod dark;
mod light;

use gpui_kit::component::{Theme, ThemeMode, ThemeRegistry};
use gpui_kit::{App, Context, Window};
use mrx_store::ThemeChoice;

use super::{Preferences, current, note_place, place};

/// The window looks like the settings say, now and after each change of them or of the system,
/// and the settings know where the window is.
pub fn follow<V: 'static>(window: &mut Window, cx: &mut Context<V>) {
    apply(current(cx).theme, window, cx);
    let changed = |_: &mut V, window: &mut Window, cx: &mut Context<V>| {
        apply(current(cx).theme, window, cx);
    };
    follow_value(|cx| current(cx).theme, changed, window, cx);
    cx.observe_window_appearance(window, |_, window, cx| {
        if current(cx).theme == ThemeChoice::System {
            apply(ThemeChoice::System, window, cx);
        }
    })
    .detach();
    cx.observe_window_bounds(window, |_, window, cx| {
        // The next start is an ordinary one, at the place from before.
        if !window.is_fullscreen() {
            note_place(place::of(window.window_bounds()), cx);
        }
    })
    .detach();
}

/// Calls `changed` each time when this value of the settings is another one.
pub fn follow_value<V: 'static, T: PartialEq + 'static>(
    value: fn(&App) -> T,
    changed: fn(&mut V, &mut Window, &mut Context<V>),
    window: &mut Window,
    cx: &mut Context<V>,
) {
    let mut last = value(cx);
    cx.observe_global_in::<Preferences>(window, move |view, window, cx| {
        let now = value(cx);
        // Moving the window changes the settings all the time.
        if now != last {
            last = now;
            changed(view, window, cx);
        }
    })
    .detach();
}

fn apply(theme: ThemeChoice, window: &mut Window, cx: &mut App) {
    // The kit takes the colors from here at each change, also at one of the system.
    let kit = ThemeRegistry::global(cx);
    let dark = dark::softer(kit.default_dark_theme());
    let light = light::with_quiet_tabs(kit.default_light_theme());
    let colors = Theme::global_mut(cx);
    (colors.dark_theme, colors.light_theme) = (dark, light);
    match theme {
        ThemeChoice::System => Theme::sync_system_appearance(Some(window), cx),
        ThemeChoice::Light => Theme::change(ThemeMode::Light, Some(window), cx),
        ThemeChoice::Dark => Theme::change(ThemeMode::Dark, Some(window), cx),
    }
}
