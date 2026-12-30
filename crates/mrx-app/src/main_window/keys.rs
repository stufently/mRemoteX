//! The keys of the whole window.

use gpui_kit::{App, KeyBinding, actions};

use crate::settings;

actions!(mremotex, [NextTab, PreviousTab, NextAgent]);

/// Call it once, after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    settings::init(cx);
    cx.bind_keys([
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
        KeyBinding::new("ctrl-shift-j", NextAgent, None),
        // The same key, if the system names it by a Russian layout.
        KeyBinding::new("ctrl-shift-о", NextAgent, None),
    ]);
}
